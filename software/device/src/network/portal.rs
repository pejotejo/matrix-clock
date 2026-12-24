use super::{Shared, random_u64, serve_one};
use alloc::{format, vec, vec::Vec};
use clock::home_assistant::NetworkView;
use core::{future::poll_fn, net::Ipv4Addr, pin::pin, task::Poll};
use edge_dhcp::{
    Options, Packet,
    server::{Server, ServerOptions},
};
use embassy_net::{
    Config, Ipv4Cidr, Stack, StackResources, StaticConfigV4,
    udp::{PacketMetadata, UdpSocket},
};
use embassy_time::Instant;
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as Mode, Interface, WifiController, ap::AccessPointConfig,
};

const IP: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 1);

pub async fn serve(controller: &mut WifiController<'static>, board: &Shared) -> Option<Vec<u8>> {
    let name = format!("CLOCK-{}", board.borrow().id[8..].to_ascii_uppercase());
    let code = crate::config::setup_code(option_env!("CLOCK_CONFIG_KEY")?, &board.borrow().id)?;
    let pass = format!("{code:012}");
    let config = AccessPointConfig::default()
        .with_ssid(name.as_str().try_into().ok()?)
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            pass.as_str().try_into().ok()?,
        ));
    controller.set_config(&Mode::AccessPoint(config)).ok()?;
    board.borrow_mut().clock.wifi_view(NetworkView {
        name: name.as_str().try_into().ok()?,
        pass: pass.as_str().try_into().ok()?,
        status: "BACK TO CANCEL".try_into().ok()?,
        ..Default::default()
    });
    let mut resources = StackResources::<4>::new();
    let (stack, mut runner) = embassy_net::new(
        Interface::access_point(),
        Config::ipv4_static(StaticConfigV4 {
            address: Ipv4Cidr::new(IP, 24),
            gateway: None,
            dns_servers: Default::default(),
        }),
        &mut resources,
        random_u64(),
    );
    let mut net = pin!(runner.run());
    let mut leases = pin!(dhcp(stack));
    let mut names = pin!(dns(stack));
    let mut web = pin!(async {
        loop {
            if let Some(form) = serve_one(stack, board, None).await {
                return form;
            }
        }
    });
    poll_fn(|cx| {
        let _ = net.as_mut().poll(cx);
        if leases.as_mut().poll(cx).is_ready() || names.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        web.as_mut().poll(cx).map(Some)
    })
    .await
}

async fn dhcp(stack: Stack<'_>) -> Option<()> {
    let mut server = Server::<_, 4>::new(|| Instant::now().as_secs(), IP);
    let mut gateway = [IP];
    let mut options = ServerOptions::new(IP, Some(&mut gateway));
    options.dns = &[IP];
    options.lease_duration_secs = 300;
    let mut rx = vec![0; 1536];
    let mut tx = vec![0; 1536];
    let mut a = [PacketMetadata::EMPTY; 2];
    let mut b = [PacketMetadata::EMPTY; 2];
    let mut socket = UdpSocket::new(stack, &mut a, &mut rx, &mut b, &mut tx);
    socket.bind(67).ok()?;
    let mut buf = vec![0; 1536];
    let mut reply = vec![0; 1536];
    loop {
        let Ok((n, _)) = socket.recv_from(&mut buf).await else {
            continue;
        };
        let Ok(packet) = Packet::decode(&buf[..n]) else {
            continue;
        };
        let mut opts = Options::buf();
        if let Some(answer) = server.handle_request(&mut opts, &options, &packet)
            && let Ok(data) = answer.encode(&mut reply)
        {
            let _ = socket.send_to(data, (Ipv4Addr::BROADCAST, 68)).await;
        }
    }
}

/// Captive DNS answers only one uncompressed IN question per packet.
async fn dns(stack: Stack<'_>) -> Option<()> {
    let mut rx = vec![0; 1024];
    let mut tx = vec![0; 1024];
    let mut a = [PacketMetadata::EMPTY; 2];
    let mut b = [PacketMetadata::EMPTY; 2];
    let mut socket = UdpSocket::new(stack, &mut a, &mut rx, &mut b, &mut tx);
    socket.bind(53).ok()?;
    let mut buf = vec![0; 544];
    loop {
        let Ok((n, peer)) = socket.recv_from(&mut buf[..512]).await else {
            continue;
        };
        if n < 17 || buf[2] & 0xF8 != 0 || buf[4..6] != [0, 1] {
            continue;
        }
        let mut i = 12;
        while i < n && (1..=63).contains(&buf[i]) {
            i += 1 + buf[i] as usize
        }
        if i + 5 > n || buf[i] != 0 || buf[i + 3..i + 5] != [0, 1] {
            continue;
        }
        let ipv4 = buf[i + 1..i + 3] == [0, 1];
        buf[2..12].copy_from_slice(&[0x81, 0x80, 0, 1, 0, ipv4 as u8, 0, 0, 0, 0]);
        i += 5;
        if ipv4 {
            buf[i..i + 16].copy_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 10, 0, 4, 10, 0, 0, 1]);
            i += 16;
        }
        let _ = socket.send_to(&buf[..i], peer).await;
    }
}
