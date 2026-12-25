//! Poll station and setup futures alongside the display. Setup is only
//! reachable from a physical menu press, never in response to a failed join.
mod broker;
mod portal;

use crate::{
    board::{Board, Shared, ms},
    config::{self, Config as Credentials},
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use clock::home_assistant::NetworkView;
use clock_link::http::{Access, Request, Response};
use core::{
    future::poll_fn,
    pin::{Pin, pin},
    task::{Context, Poll, Waker},
};
use embassy_futures::select::{Either, select};
use embassy_net::{
    Config, IpEndpoint, Stack, StackResources,
    dns::DnsQueryType,
    tcp::TcpSocket,
    udp::{PacketMetadata, UdpSocket},
};
use embassy_time::{Duration, Timer, with_timeout};
use embedded_io_async::Write;
use esp_hal::{
    peripherals::{TIMG0, WIFI},
    rng::Rng,
    timer::timg::TimerGroup,
};
use esp_radio::wifi::{
    self, AuthenticationMethodConfig, Interface, WifiController, sta::StationConfig,
};

pub struct Network {
    task: Pin<Box<dyn Future<Output = ()>>>,
}
impl Network {
    pub fn new(
        mut wifi: WIFI<'static>,
        timer: TIMG0<'static>,
        board: Shared,
        config: Option<Credentials>,
    ) -> Self {
        esp_rtos::start(TimerGroup::new(timer).timer0);
        let task = Box::pin(async move {
            loop {
                match WifiController::new(wifi.reborrow(), Default::default()) {
                    Ok(controller) => return run(controller, board, config).await,
                    Err(_) => {
                        status(&board, "WIFI RETRY");
                        Timer::after_secs(4).await;
                    }
                }
            }
        });
        Self { task }
    }
    pub fn poll(&mut self) {
        let _ = self
            .task
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
    }
}

fn status(board: &Shared, text: &str) {
    let id = board.borrow().id.as_str().try_into().unwrap_or_default();
    board.borrow_mut().clock.wifi_view(NetworkView {
        id,
        status: text.try_into().unwrap_or_default(),
        ..Default::default()
    })
}
async fn wait_setup(board: &Shared, active: bool) {
    while board.borrow().clock.wifi_setup() != active {
        Timer::after_millis(100).await;
    }
}
async fn run(mut controller: WifiController<'_>, board: Shared, mut saved: Option<Credentials>) {
    loop {
        if let Some(config) = &saved {
            if !config.broker.host.is_empty() {
                board.borrow_mut().clock.media_disconnected();
            }
            let _ = select(
                wait_setup(&board, true),
                station(&mut controller, &board, config, false),
            )
            .await;
        } else {
            // Stop the temporary AP even when no previous home network exists.
            let _ = controller.set_config(&wifi::Config::Station(StationConfig::default()));
            status(&board, "OFFLINE");
            wait_setup(&board, true).await;
        }
        if !board.borrow().clock.wifi_setup() {
            status(&board, "WIFI RETRY");
            let _ = with_timeout(Duration::from_secs(2), controller.disconnect_async()).await;
            select(wait_setup(&board, true), Timer::after_secs(4)).await;
            continue;
        }
        let candidate = select(
            wait_setup(&board, false),
            portal::serve(&mut controller, &board),
        )
        .await;
        let _ = controller.set_config(&wifi::Config::Station(StationConfig::default()));
        if let Either::Second(Some(form)) = candidate
            && let Ok(config) = config::parse(&form)
        {
            status(&board, "TESTING WIFI");
            let trial = select(
                wait_setup(&board, false),
                station(&mut controller, &board, &config, true),
            )
            .await;
            let good = matches!(trial, Either::Second(true));
            let _ = with_timeout(Duration::from_secs(2), controller.disconnect_async()).await;
            let stored = good && persist(&board, &form);
            if stored {
                saved = Some(config);
            }
            status(
                &board,
                if stored {
                    "WIFI SAVED"
                } else if good {
                    "SAVE FAILED"
                } else {
                    "JOIN FAILED"
                },
            );
            Timer::after_secs(3).await;
        }
        board.borrow_mut().clock.end_setup();
    }
}

fn persist(board: &Shared, form: &[u8]) -> bool {
    let disk = &mut board.borrow_mut().disk;
    let Some(journal) = &mut disk.journal else {
        return false;
    };
    let Ok(mut region) = disk.config.as_flash_region(&mut disk.flash) else {
        return false;
    };
    let mut nonce = [0; 12];
    Rng::new().read(&mut nonce);
    journal.save(&mut region, form, nonce).is_ok()
}

async fn station(
    controller: &mut WifiController<'_>,
    board: &Shared,
    cfg: &Credentials,
    trial: bool,
) -> bool {
    let (Ok(ssid), Ok(pass)) = (cfg.ssid.as_str().try_into(), cfg.pass.as_str().try_into()) else {
        return false;
    };
    let station = StationConfig::default()
        .with_ssid(ssid)
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(pass));
    if controller
        .set_config(&wifi::Config::Station(station))
        .is_err()
    {
        return false;
    }
    let mut resources = StackResources::<5>::new();
    let (stack, mut runner) = embassy_net::new(
        Interface::station(),
        Config::dhcpv4(Default::default()),
        &mut resources,
        random_u64(),
    );
    let mut network = pin!(runner.run());
    let mut association = pin!(async {
        if !trial {
            status(board, "CONNECTING");
        }
        // An association event or DHCP lease can fail to arrive. Bound a single
        // attempt, never the number of retries with the saved credentials.
        let join = async {
            while controller.connect_async().await.is_err() {
                Timer::after_secs(4).await;
            }
            stack.wait_config_up().await;
        };
        if with_timeout(Duration::from_secs(25), join).await.is_ok() {
            let _ = select(
                controller.wait_for_disconnect_async(),
                stack.wait_config_down(),
            )
            .await;
        }
    });
    let mut sync = pin!(async {
        loop {
            stack.wait_config_up().await;
            match with_timeout(Duration::from_secs(10), request(stack)).await {
                Ok(Some(utc)) => {
                    broker::set_epoch(utc);
                    let mut b = board.borrow_mut();
                    if b.ha_at.is_none_or(|t| ms() - t > 150_000) {
                        b.time = Some(utc)
                    }
                }
                _ => {
                    Timer::after_secs(60).await;
                    continue;
                }
            }
            Timer::after_secs(3600).await;
        }
    });
    let mut mqtt = pin!(broker::run(stack, board, cfg));
    let mut web = pin!(async {
        loop {
            stack.wait_config_up().await;
            let _ = serve_one(stack, board, Some(&cfg.admin)).await;
        }
    });
    let mut previous_ip = None;
    poll_fn(|cx| {
        if association.as_mut().poll(cx).is_ready() {
            // Drop old sockets and start with a fresh DHCP client on the next attempt.
            return Poll::Ready(false);
        }
        let _ = network.as_mut().poll(cx);
        if trial {
            if stack.is_config_up() {
                return Poll::Ready(true);
            }
        } else {
            let ip = stack.config_v4().map(|ip| ip.address.address());
            if previous_ip != ip {
                previous_ip = ip;
                if let Some(ip) = ip {
                    status(board, &format!("{ip}"));
                    if cfg.broker.host.is_empty() {
                        board.borrow_mut().clock.broker_status("HA OFF");
                    }
                } else {
                    status(board, "CONNECTING");
                }
            }
            let _ = sync.as_mut().poll(cx);
            let _ = mqtt.as_mut().poll(cx);
            let _ = web.as_mut().poll(cx);
        }
        Poll::Pending
    })
    .await
}

/// A single TCP listener serializes all artwork writes.
async fn serve_one(stack: Stack<'_>, board: &Shared, admin: Option<&String>) -> Option<Vec<u8>> {
    let mut rx = vec![0; 4096];
    let mut tx = vec![0; 4096];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(15)));
    socket.accept(80).await.ok()?;
    let mut req = Request::default();
    let mut buf = vec![0; 1536];
    let response = loop {
        let n = socket.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        let result = {
            let Board { clock, disk, .. } = &mut *board.borrow_mut();
            let access = match admin {
                Some(p) => Access::Admin(p),
                None => Access::Portal(include_str!("network/setup.html")),
            };
            req.consume(access, clock, disk, &buf[..n])
        };
        match result {
            Ok(Some(reply)) => break reply,
            Ok(None) => Timer::after_millis(1).await,
            Err(e) => {
                break Response::error(e);
            }
        }
    };
    let response = if let Some(form) = &req.setup
        && let Err(e) = config::parse(form)
    {
        req.setup = None;
        Response::error(e)
    } else {
        response
    };
    socket.write_all(response.header.as_bytes()).await.ok()?;
    socket.write_all(response.body.as_bytes()).await.ok()?;
    socket.close();
    let _ = with_timeout(Duration::from_secs(2), socket.flush()).await;
    req.setup
}

fn random_u64() -> u64 {
    let rng = Rng::new();
    (u64::from(rng.random()) << 32) | u64::from(rng.random())
}
async fn request(stack: Stack<'_>) -> Option<i64> {
    let hosts = stack
        .dns_query("time.cloudflare.com", DnsQueryType::A)
        .await
        .ok()?;
    let server = IpEndpoint::new(*hosts.first()?, 123);
    let mut rx_meta = [PacketMetadata::EMPTY];
    let mut tx_meta = [PacketMetadata::EMPTY];
    let mut rx = [0; 128];
    let mut tx = [0; 48];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    socket.bind(0).ok()?;

    let mut packet = [0; 48];
    packet[0] = 0x23; // NTPv4 client
    let nonce = random_u64().to_be_bytes();
    packet[40..48].copy_from_slice(&nonce);
    socket.send_to(&packet, server).await.ok()?;
    let (len, from) = socket.recv_from(&mut packet).await.ok()?;
    if from.endpoint != server || len != packet.len() {
        return None;
    }
    crate::time::parse_reply(&packet, nonce)
}
