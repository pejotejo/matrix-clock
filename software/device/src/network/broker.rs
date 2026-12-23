use super::{Board, Credentials, Shared, ms};
use alloc::{format, vec};
use clock_link::{Broker, mqtt::Session};
use core::{
    cell::RefCell,
    future::poll_fn,
    pin::pin,
    sync::atomic::{AtomicU32, Ordering},
};
use embassy_futures::select::select;
use embassy_net::{
    Stack,
    dns::DnsQueryType,
    tcp::{Error, TcpSocket},
};
use embassy_time::{Duration, Timer, with_timeout};
use embedded_io_async::{ErrorType, Read, Write};
use embedded_tls::{
    Aes128GcmSha256, Certificate, CryptoProvider, CryptoRngCore, TlsClock, TlsConfig,
    TlsConnection, TlsContext, TlsError, TlsVerifier, pki::CertVerifier,
};
use esp_hal::rng::Trng;

// The TLS verifier needs a UTC clock even while the user sets a manual local time.
static EPOCH: AtomicU32 = AtomicU32::new(0);
pub fn set_epoch(seconds: i64) {
    if let Ok(base) = u32::try_from(seconds - (ms() / 1000) as i64) {
        EPOCH.store(base, Ordering::Relaxed);
    }
}
struct Utc;
impl TlsClock for Utc {
    fn now() -> Option<u64> {
        let base = EPOCH.load(Ordering::Relaxed);
        (base != 0).then_some(u64::from(base) + ms() / 1000)
    }
}
struct Provider<'a> {
    rng: Trng,
    verifier: CertVerifier<'a, Aes128GcmSha256, Utc, 4096>,
}
impl CryptoProvider for Provider<'_> {
    type CipherSuite = Aes128GcmSha256;
    type Signature = &'static [u8];
    fn rng(&mut self) -> impl CryptoRngCore {
        &mut self.rng
    }
    fn verifier(&mut self) -> Result<&mut impl TlsVerifier<Aes128GcmSha256>, TlsError> {
        Ok(&mut self.verifier)
    }
}

// embedded-tls splits a connection by cloning its transport. Embassy sockets
// are exclusive, so reborrow one only for the duration of a single I/O poll.
#[derive(Clone, Copy)]
struct Adapter<'a, 's>(&'a RefCell<TcpSocket<'s>>);
impl ErrorType for Adapter<'_, '_> {
    type Error = Error;
}
impl Read for Adapter<'_, '_> {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Error> {
        poll_fn(|cx| pin!(self.0.borrow_mut().read(buf)).poll(cx)).await
    }
}
impl Write for Adapter<'_, '_> {
    async fn write(&mut self, buf: &[u8]) -> Result<usize, Error> {
        poll_fn(|cx| pin!(self.0.borrow_mut().write(buf)).poll(cx)).await
    }
    async fn flush(&mut self) -> Result<(), Error> {
        poll_fn(|cx| pin!(self.0.borrow_mut().flush()).poll(cx)).await
    }
}

pub async fn run(stack: Stack<'_>, board: &Shared, cfg: &Credentials) {
    if cfg.broker.host.is_empty() {
        core::future::pending::<()>().await;
    }
    loop {
        stack.wait_config_up().await;
        if cfg.broker.ca.is_empty() || Utc::now().is_some() {
            board.borrow_mut().clock.broker_status("MQTT JOIN");
            let _ = connect(stack, board, &cfg.broker).await;
            board.borrow_mut().clock.broker_status("MQTT FAILED");
            board.borrow_mut().clock.media_disconnected();
        } else {
            board.borrow_mut().clock.broker_status("WAIT FOR TIME");
        }
        Timer::after_secs(5).await;
    }
}
async fn connect(stack: Stack<'_>, board: &Shared, broker: &Broker) -> Option<()> {
    let ips = stack.dns_query(&broker.host, DnsQueryType::A).await.ok()?;
    let mut rx = vec![0; 4096];
    let mut tx = vec![0; 4096];
    let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
    socket.set_timeout(Some(Duration::from_secs(50)));
    with_timeout(
        Duration::from_secs(10),
        socket.connect((*ips.first()?, broker.port)),
    )
    .await
    .ok()?
    .ok()?;
    let url = format!("http://{}/art", stack.config_v4()?.address.address());
    if broker.ca.is_empty() {
        let (reader, writer) = socket.split();
        return pump(board, broker, &url, reader, writer).await;
    }
    let socket = RefCell::new(socket);
    let mut records = vec![0; 16640];
    let mut outgoing = vec![0; 4096];
    let mut tls = TlsConnection::new(Adapter(&socket), &mut records, &mut outgoing);
    let config = TlsConfig::new().with_server_name(&broker.host);
    let provider = Provider {
        rng: Trng::try_new().ok()?,
        verifier: CertVerifier::new(Certificate::X509(&broker.ca)),
    };
    with_timeout(
        Duration::from_secs(20),
        tls.open(TlsContext::new(&config, provider)),
    )
    .await
    .ok()?
    .ok()?;
    let (reader, writer) = tls.split();
    pump(board, broker, &url, reader, writer).await
}

async fn pump(
    board: &Shared,
    broker: &Broker,
    url: &str,
    mut reader: impl Read,
    mut writer: impl Write,
) -> Option<()> {
    let session = RefCell::new(Session::new(&board.borrow().id, url, ms()).ok()?);
    let rx = async {
        let mut bytes = vec![0; 1536];
        loop {
            let n = reader.read(&mut bytes).await.ok()?;
            if n == 0 {
                return None::<()>;
            }
            {
                let mut client = session.borrow_mut();
                let mut b = board.borrow_mut();
                client.receive(&mut b.clock, &bytes[..n], ms()).ok()?;
                if client.online() {
                    b.clock.broker_status("MQTT ONLINE");
                }
                if let Some(utc) = client.events.utc.take() {
                    set_epoch(utc);
                    b.ha_at = Some(ms());
                    b.time = Some(utc);
                }
            }
            Timer::after_millis(1).await;
        }
    };
    let tx = async {
        loop {
            let next = {
                let Board { clock, .. } = &mut *board.borrow_mut();
                session.borrow_mut().next(clock, broker, ms()).ok()?
            };
            if let Some(frame) = next {
                if writer.write_all(&frame).await.is_err() || writer.flush().await.is_err() {
                    return None::<()>;
                }
                Timer::after_millis(2).await;
            } else {
                Timer::after_millis(20).await;
            }
        }
    };
    select(rx, tx).await;
    None
}
