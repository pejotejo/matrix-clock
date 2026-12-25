//! Render a moving test pattern for ten seconds and measure the clock's counters.
use base64::{Engine, engine::general_purpose::STANDARD};
use clock::{live::FRAME_BYTES, matrix::WIDTH};
use std::{
    env,
    error::Error,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn request(addr: SocketAddr, auth: &str, frame: Option<&[u8; FRAME_BYTES]>) -> Result<String> {
    let timeout = Duration::from_secs(5);
    let mut socket = TcpStream::connect_timeout(&addr, timeout)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    let (method, body): (_, &[u8]) = match frame {
        Some(pixels) => ("POST", pixels),
        None => ("GET", &[]),
    };
    let mut packet = format!(
        "{method} /live HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Basic {auth}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    ).into_bytes();
    packet.extend_from_slice(body);
    socket.write_all(&packet)?;
    let mut reply = String::new();
    socket.take(4096).read_to_string(&mut reply)?;
    let (head, text) = reply.split_once("\r\n\r\n").ok_or("Incomplete response")?;
    if !head.starts_with("HTTP/1.1 200 ") {
        return Err(format!("{} {text}", head.lines().next().unwrap_or_default()).into());
    }
    Ok(text.to_owned())
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let addr: SocketAddr = args.next().ok_or("Expected IP:port [fps]")?.parse()?;
    let fps: u32 = args.next().as_deref().unwrap_or("20").parse()?;
    if !(1..=31).contains(&fps) {
        return Err("Choose a frame rate from 1 to 31".into());
    }
    let auth = STANDARD.encode(format!("clock:{}", env::var("CLOCK_ADMIN_PASSWORD")?));
    let stats = || -> Result<serde_json::Value> {
        serde_json::from_str(&request(addr, &auth, None)?).map_err(Into::into)
    };
    let before = stats()?;
    if before["visible"] != true {
        eprintln!("Select Live to see the test pattern.");
    }
    let mut image = [0; FRAME_BYTES];
    let start = Instant::now();
    let period = Duration::from_secs(1) / fps;
    let mut sent = 0;
    while start.elapsed() < Duration::from_secs(10) {
        let next = Instant::now() + period;
        let phase = (start.elapsed().as_millis() / 20) as usize;
        for (i, pixel) in image.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let (x, y) = (i % WIDTH, i / WIDTH);
            *pixel = if (x + WIDTH - phase % WIDTH) % WIDTH < 2 {
                [255, 255, 255]
            } else {
                [(x * 4) as u8, (y * 8) as u8, 128]
            };
        }
        request(addr, &auth, Some(&image))?;
        sent += 1;
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let after = stats()?;
    let delta = |key: &str| -> Result<f64> {
        let a = after[key].as_u64().ok_or("Missing counter")?;
        let b = before[key].as_u64().ok_or("Missing counter")?;
        Ok(a.checked_sub(b).ok_or("Clock restarted")? as f64)
    };
    let seconds = delta("uptime_ms")? / 1000.;
    println!(
        "Sent {sent} frames. Clock received {:.1} fps and displayed {:.1} fps.",
        delta("received")? / seconds,
        delta("displayed")? / seconds
    );
    Ok(())
}
