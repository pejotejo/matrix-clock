//! Nonblocking sockets on the simulator tick. Only DNS and connection setup use a worker.
use crate::art_file::ArtFile;
use clock::Clock;
use clock_link::{
    Broker,
    http::{Access, Request, Response, Storage},
    mqtt::Session,
};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::{
    env, fs,
    io::{self, ErrorKind::WouldBlock, Read, Write},
    net::{TcpListener, TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

impl Storage for ArtFile {
    fn art(&mut self) -> clock_link::http::Result<impl embedded_storage::nor_flash::NorFlash + '_> {
        Ok(self)
    }
}
fn var(key: &str) -> String {
    env::var(key).unwrap_or_default()
}
fn connect(config: Broker) -> io::Result<Box<dyn Transport>> {
    let address = (&*config.host, config.port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::other("No broker address"))?;
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(5))?;
    socket.set_nodelay(true)?;
    if config.ca.is_empty() {
        socket.set_nonblocking(true)?;
        return Ok(Box::new(socket));
    }
    let mut roots = RootCertStore::empty();
    roots.add(config.ca.into()).map_err(io::Error::other)?;
    let tls =
        ClientConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into())
            .with_safe_default_protocol_versions()
            .map_err(io::Error::other)?
            .with_root_certificates(roots)
            .with_no_client_auth();
    let mut client = ClientConnection::new(
        tls.into(),
        config.host.try_into().map_err(io::Error::other)?,
    )
    .map_err(io::Error::other)?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    while client.is_handshaking() {
        client.complete_io(&mut socket)?;
    }
    socket.set_nonblocking(true)?;
    Ok(Box::new(StreamOwned::new(client, socket)))
}

trait Transport: Read + Write + Send {}
impl<T: Read + Write + Send> Transport for T {}
type Socket = Box<dyn Transport>;
struct Connected {
    socket: Socket,
    session: Session,
    out: Vec<u8>,
}
struct Remote {
    id: String,
    config: Broker,
    connecting: Option<Receiver<io::Result<Socket>>>,
    connection: Option<Connected>,
    retry: u64,
}
impl Remote {
    fn poll(&mut self, clock: &mut Clock, ms: u64) -> io::Result<Option<i64>> {
        if self.connection.is_none() {
            if ms < self.retry {
                return Ok(None);
            }
            let pending = self.connecting.get_or_insert_with(|| {
                let (tx, rx) = mpsc::channel();
                let config = self.config.clone();
                thread::spawn(move || {
                    let _ = tx.send(connect(config));
                });
                rx
            });
            let Ok(result) = pending.try_recv() else {
                return Ok(None);
            };
            self.connecting = None;
            self.connection = Some(Connected {
                socket: result?,
                session: Session::new(&self.id, "", ms).map_err(io::Error::other)?,
                out: Vec::new(),
            });
        }
        let c = self.connection.as_mut().unwrap();
        let mut bytes = [0; 1536];
        match c.socket.read(&mut bytes) {
            Ok(0) => return Err(io::Error::other("broker disconnected")),
            Ok(n) => c
                .session
                .receive(clock, &bytes[..n], ms)
                .map_err(io::Error::other)?,
            Err(e) if e.kind() == WouldBlock => {}
            Err(e) => return Err(e),
        }
        if c.out.is_empty() {
            c.out = c
                .session
                .next(clock, &self.config, ms)
                .map_err(io::Error::other)?
                .unwrap_or_default();
        }
        if !c.out.is_empty() {
            match c.socket.write(&c.out) {
                Ok(0) => return Err(io::Error::other("socket closed")),
                Ok(n) => {
                    c.out.drain(..n);
                }
                Err(e) if e.kind() == WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        if let Err(e) = c.socket.flush()
            && e.kind() != WouldBlock
        {
            return Err(e);
        }
        Ok(c.session.events.utc.take())
    }
}
struct Exchange {
    socket: TcpStream,
    request: Request,
    deadline: u64,
    response: Option<Vec<u8>>,
}
impl Exchange {
    fn step(
        &mut self,
        clock: &mut Clock,
        art: &mut ArtFile,
        password: &str,
        ms: u64,
    ) -> io::Result<bool> {
        if ms > self.deadline {
            return Ok(true);
        }
        if self.response.is_none() {
            for _ in 0..8 {
                let mut buf = [0; 2048];
                let n = self.socket.read(&mut buf)?;
                if n == 0 {
                    return Ok(true);
                }
                self.deadline = ms + 10000;
                if let Some(reply) = self
                    .request
                    .consume(Access::Admin(password), clock, art, &buf[..n])
                    .unwrap_or_else(|e| Some(Response::error(e)))
                {
                    self.response = Some([reply.header.as_bytes(), reply.body.as_bytes()].concat());
                    break;
                }
            }
        }
        if let Some(data) = &mut self.response {
            let sent = self.socket.write(data)?;
            data.drain(..sent);
            return Ok(data.is_empty() || sent == 0);
        }
        Ok(false)
    }
}
#[derive(Default)]
pub struct Connection {
    mqtt: Option<Remote>,
    http: Option<TcpListener>,
    password: String,
    exchange: Option<Exchange>,
}
impl Connection {
    pub fn open(clock: &mut Clock) -> io::Result<Self> {
        let password = var("CLOCK_ADMIN_PASSWORD");
        let http = if let Ok(port) = env::var("CLOCK_HTTP_PORT") {
            if password.is_empty() {
                return Err(io::Error::other("Set a nonempty CLOCK_ADMIN_PASSWORD"));
            }
            let listener =
                TcpListener::bind(("127.0.0.1", port.parse::<u16>().map_err(io::Error::other)?))?;
            listener.set_nonblocking(true)?;
            Some(listener)
        } else {
            None
        };
        let mqtt = if let Ok(host) = env::var("CLOCK_MQTT_HOST") {
            let id = env::var("CLOCK_ID").unwrap_or_else(|_| "simulator".into());
            Session::new(&id, "", 0).map_err(io::Error::other)?;
            let ca = env::var_os("CLOCK_MQTT_CA")
                .map(fs::read)
                .transpose()?
                .unwrap_or_default();
            let port = env::var("CLOCK_MQTT_PORT")
                .map(|v| v.parse())
                .unwrap_or(Ok(if ca.is_empty() { 1883 } else { 8883 }))
                .map_err(io::Error::other)?;
            let config = Broker {
                host,
                port,
                username: var("CLOCK_MQTT_USER"),
                password: var("CLOCK_MQTT_PASSWORD"),
                ca,
            };
            if !config.valid() || config.host.is_empty() {
                return Err(io::Error::other("Invalid MQTT configuration"));
            }
            clock.media_disconnected();
            Some(Remote {
                id,
                config,
                connection: None,
                connecting: None,
                retry: 0,
            })
        } else {
            None
        };
        Ok(Self {
            mqtt,
            http,
            password,
            exchange: None,
        })
    }
    pub fn poll(&mut self, clock: &mut Clock, art: &mut ArtFile, ms: u64) -> Option<i64> {
        if let Some(server) = &self.http {
            if self.exchange.is_none()
                && let Ok((socket, _)) = server.accept()
                && socket.set_nonblocking(true).is_ok()
            {
                self.exchange = Some(Exchange {
                    socket,
                    request: Request::default(),
                    deadline: ms + 10000,
                    response: None,
                });
            }
            if let Some(x) = &mut self.exchange
                && x.step(clock, art, &self.password, ms)
                    .unwrap_or_else(|e| e.kind() != WouldBlock)
            {
                self.exchange = None;
            }
        }
        let remote = self.mqtt.as_mut()?;
        match remote.poll(clock, ms) {
            Ok(utc) => utc,
            Err(err) => {
                eprintln!("MQTT connection failed ({err}), retrying in five seconds");
                remote.connection = None;
                remote.retry = ms + 5000;
                clock.media_disconnected();
                None
            }
        }
    }
}
