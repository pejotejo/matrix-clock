//! Single request per connection. Live frames stay in RAM and are published
//! only after the entire body arrives. Artwork goes to the storage backend.
use alloc::{borrow::Cow, boxed::Box, format, string::String, vec::Vec};
use base64::{Engine, engine::general_purpose::STANDARD};
use clock::{
    Clock,
    art::{HTML, Upload},
    live::FRAME_BYTES,
};
use embedded_storage::nor_flash::NorFlash;

use subtle::ConstantTimeEq;

pub type Result<T> = core::result::Result<T, &'static str>;
pub trait Storage {
    fn art(&mut self) -> Result<impl NorFlash + '_>;
    fn diagnostics(&self) -> Option<String> {
        None
    }
}

pub struct Response {
    pub header: String,
    pub body: Cow<'static, str>,
}
impl Response {
    pub fn new(code: &str, mime: &str, body: impl Into<Cow<'static, str>>) -> Self {
        let body = body.into();
        let header = format!(
            "HTTP/1.1 {code}\r\nConnection: close\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; media-src blob:; frame-ancestors 'none'\r\n\r\n",
            body.len()
        );
        Self { header, body }
    }
    pub fn error(msg: &'static str) -> Self {
        Self::new("400 Bad Request", "text/plain", msg)
    }
    pub fn ok(text: &'static str) -> Self {
        Self::new("200 OK", "text/plain", text)
    }
}

enum Body {
    Art(Box<Upload>),
    Live(Vec<u8>),
    Change(Vec<u8>),
    Setup(Vec<u8>),
}
#[derive(Default)]
pub struct Request {
    header: Vec<u8>,
    body: Option<Body>,
    left: usize,
    pub setup: Option<Vec<u8>>,
}
pub enum Access<'a> {
    Portal(&'static str),
    Admin(&'a str),
}
impl Request {
    pub fn consume(
        &mut self,
        access: Access<'_>,
        clock: &mut Clock,
        storage: &mut impl Storage,
        mut chunk: &[u8],
    ) -> Result<Option<Response>> {
        if self.body.is_none() {
            if self.header.len() + chunk.len() > 10240 {
                return Err("Headers too large");
            }
            self.header.extend_from_slice(chunk);
            let mut headers = [httparse::EMPTY_HEADER; 36];
            let mut request = httparse::Request::new(&mut headers);
            let httparse::Status::Complete(n) =
                request.parse(&self.header).map_err(|_| "Invalid request")?
            else {
                return if self.header.len() > 8192 {
                    Err("Headers too large")
                } else {
                    Ok(None)
                };
            };
            let mut auth = &[][..];
            let mut length = None;
            let mut portal_key = false;
            for h in request.headers.iter() {
                if h.name.eq_ignore_ascii_case("Transfer-Encoding") {
                    return Err("Use Content-Length");
                }
                if h.name.eq_ignore_ascii_case("Authorization") {
                    auth = h.value
                }
                if h.name.eq_ignore_ascii_case("X-Clock-Setup") {
                    portal_key = h.value == b"1"
                }
                if h.name.eq_ignore_ascii_case("Content-Length") {
                    if length.is_some() {
                        return Err("Duplicate length");
                    }
                    length = Some(
                        core::str::from_utf8(h.value)
                            .ok()
                            .and_then(|v| v.parse::<usize>().ok())
                            .ok_or("Invalid length")?,
                    );
                }
            }
            self.left = length.unwrap_or_default();
            let route = (
                request.method.unwrap_or_default(),
                request.path.unwrap_or_default(),
            );
            match access {
                Access::Portal(html) => {
                    if route.0 == "GET" {
                        return Ok(Some(Response::new("200 OK", "text/html", html)));
                    }
                    if !portal_key
                        || route != ("POST", "/setup")
                        || !(1..=4096).contains(&self.left)
                    {
                        return Err("Invalid setup request");
                    }
                    self.body = Some(Body::Setup(Vec::new()));
                }
                Access::Admin(password) => {
                    if matches!(route, ("GET", "/" | "/art")) {
                        return Ok(Some(Response::new("200 OK", "text/html", HTML)));
                    }
                    let expected = if auth.starts_with(b"Basic ") {
                        format!("Basic {}", STANDARD.encode(format!("clock:{password}")))
                    } else {
                        format!("Bearer {password}")
                    };
                    if password.is_empty() || !bool::from(auth.ct_eq(expected.as_bytes())) {
                        return Ok(Some(Response::new(
                            "401 Unauthorized",
                            "text/plain",
                            "Invalid management password",
                        )));
                    }
                    match route {
                        ("GET", "/live") => {
                            let (received, displayed, uptime_ms) = clock.live_counts();
                            let stats = serde_json::json!({
                                "visible": clock.live_visible(),
                                "received": received,
                                "displayed": displayed,
                                "uptime_ms": uptime_ms,
                            });
                            return Ok(Some(Response::new(
                                "200 OK",
                                "application/json",
                                format!("{stats}"),
                            )));
                        }
                        ("POST", "/live") => {
                            if self.left != FRAME_BYTES {
                                return Err("Expected 6144 bytes of 64x32 RGB");
                            }
                            self.body = Some(Body::Live(Vec::with_capacity(FRAME_BYTES)));
                        }
                        ("GET", "/health") => {
                            let stats = storage.diagnostics().ok_or("Hardware only")?;
                            return Ok(Some(Response::new("200 OK", "application/json", stats)));
                        }
                        ("GET", "/art/list") => {
                            let mut json = String::new();
                            clock.art_json(&mut json).map_err(|_| "Library error")?;
                            return Ok(Some(Response::new("200 OK", "application/json", json)));
                        }
                        ("POST", "/art/change") if (1..=128).contains(&self.left) => {
                            self.body = Some(Body::Change(Vec::new()))
                        }
                        ("POST", "/art/upload") => {
                            self.body = Some(Body::Art(Box::new(Upload::new(clock, self.left)?)))
                        }
                        _ => return Err("Invalid request"),
                    }
                }
            }
            let remaining = self.header.len() - n;
            chunk = &chunk[chunk.len() - remaining..];
            self.header = Vec::new();
        }
        if chunk.len() > self.left {
            return Err("Excess body");
        }
        if clock.ringing() && !matches!(self.body, Some(Body::Live(_))) {
            return Err("Alarm active");
        }
        match self.body.as_mut().unwrap() {
            Body::Setup(buf) | Body::Change(buf) | Body::Live(buf) => buf.extend_from_slice(chunk),
            Body::Art(upload) => upload.push(&mut storage.art()?, chunk)?,
        }
        self.left -= chunk.len();
        if self.left != 0 {
            return Ok(None);
        }
        match self.body.take().unwrap() {
            Body::Live(bytes) => {
                let frame = bytes
                    .into_boxed_slice()
                    .try_into()
                    .map_err(|_| "Invalid frame")?;
                clock.receive_live(frame);
                return Ok(Some(Response::ok("Frame received")));
            }
            Body::Setup(bytes) => {
                self.setup = Some(bytes);
                return Ok(Some(Response::ok("Testing Wi-Fi. Check the clock.")));
            }
            Body::Art(upload) => {
                let shown = upload.finish(&mut storage.art()?, clock)?;
                return Ok(Some(Response::ok(if shown {
                    "Artwork saved and selected."
                } else {
                    "Artwork saved. Finish the current action, then choose Play or Apply."
                })));
            }
            Body::Change(data) => clock.change_art(
                &mut storage.art()?,
                core::str::from_utf8(&data).map_err(|_| "Invalid action")?,
            )?,
        }
        Ok(Some(Response::ok("Saved")))
    }
}
