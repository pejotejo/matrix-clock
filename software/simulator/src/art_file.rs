//! File-backed partition using the same index, checksums and layout as the ESP.
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};

use clock::art::CAPACITY;
use embedded_storage::nor_flash::{self, ErrorType, NorFlash, NorFlashErrorKind, ReadNorFlash};

pub struct ArtFile(File);

impl ArtFile {
    pub fn clear(&mut self) -> io::Result<()> {
        self.0.set_len(0)?;
        self.0.set_len(CAPACITY as u64)?;
        self.0.sync_all()
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        file.try_lock()?;
        match file.metadata()?.len() {
            0 => file.set_len(CAPACITY as u64)?,
            n if n == CAPACITY as u64 => {}
            _ => return Err(io::Error::other("Wrong artwork partition size")),
        }
        Ok(Self(file))
    }
}

impl ErrorType for ArtFile {
    type Error = NorFlashErrorKind;
}

impl ReadNorFlash for ArtFile {
    const READ_SIZE: usize = 1;

    fn capacity(&self) -> usize {
        CAPACITY
    }

    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> Result<(), Self::Error> {
        nor_flash::check_read(self, offset, bytes.len())?;
        self.0
            .seek(SeekFrom::Start(offset.into()))
            .and_then(|_| self.0.read_exact(bytes))
            .map_err(|_| NorFlashErrorKind::Other)
    }
}

impl NorFlash for ArtFile {
    const WRITE_SIZE: usize = 4;
    const ERASE_SIZE: usize = 4096;

    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        nor_flash::check_erase(self, from, to)?;
        // Persist newly written artwork before publishing a directory pointing to it.
        if from < 8192 {
            self.0.sync_data().map_err(|_| NorFlashErrorKind::Other)?;
        }
        self.0
            .seek(SeekFrom::Start(from.into()))
            .map_err(|_| NorFlashErrorKind::Other)?;
        for _ in (from..to).step_by(Self::ERASE_SIZE) {
            self.0
                .write_all(&[0xff; Self::ERASE_SIZE])
                .map_err(|_| NorFlashErrorKind::Other)?;
        }
        Ok(())
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Self::Error> {
        nor_flash::check_write(self, offset, bytes.len())?;
        self.0
            .seek(SeekFrom::Start(offset.into()))
            .and_then(|_| self.0.write_all(bytes))
            .map_err(|_| NorFlashErrorKind::Other)?;
        if offset < 8192 {
            self.0.sync_data().map_err(|_| NorFlashErrorKind::Other)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clock::{Clock, Settings};
    use clock_link::http::{Access, Request};

    #[test]
    fn library_survives_power_cycle_and_refuses_a_second_writer() {
        let path = std::env::temp_dir().join(format!("alarm-clock-{}.art", std::process::id()));
        let mut clock = Clock::boot(Settings::default(), None);
        {
            let mut flash = ArtFile::open(&path).unwrap();
            assert!(ArtFile::open(&path).is_err());
            clock.change_art(&mut flash, "hide:0:1").unwrap();
        }
        let mut restored = Clock::boot(Settings::default(), None);
        restored
            .load_art(&mut ArtFile::open(&path).unwrap())
            .unwrap();
        assert_eq!(restored.art_revision(), 1);
        assert!(restored.scene_options().all(|(i, _)| i != 1));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn live_http_requires_auth_and_only_replaces_complete_rgb_frames() {
        let path = std::env::temp_dir().join(format!("clock-live-{}.art", std::process::id()));
        let mut flash = ArtFile::open(&path).unwrap();
        let mut clock = Clock::boot(Settings::default(), None);
        assert!(clock.control("contrast", "5"));
        assert!(clock.control("page", "Live"));
        let settings = clock.settings().clone();
        let header =
            b"POST /live HTTP/1.1\r\nAuthorization: Bearer test\r\nContent-Length: 6144\r\n\r\n";
        let denied = Request::default()
            .consume(Access::Admin("other"), &mut clock, &mut flash, header)
            .unwrap()
            .unwrap();
        assert!(denied.header.starts_with("HTTP/1.1 401"));
        assert!(
            Request::default()
                .consume(Access::Portal("setup"), &mut clock, &mut flash, header)
                .is_err()
        );
        for len in [0, 6143, 6145] {
            let bad = format!(
                "POST /live HTTP/1.1\r\nAuthorization: Bearer test\r\nContent-Length: {len}\r\n\r\n"
            );
            assert!(
                Request::default()
                    .consume(
                        Access::Admin("test"),
                        &mut clock,
                        &mut flash,
                        bad.as_bytes()
                    )
                    .is_err()
            );
        }
        let mut pixels = [0; 6144];
        pixels[..3].copy_from_slice(&[0x12, 0x34, 0x56]);
        pixels[192..195].copy_from_slice(&[0, 255, 0]);
        pixels[6141..].copy_from_slice(&[0, 0, 255]);
        let mut req = Request::default();
        for part in [header.as_slice(), &pixels[..6143]].concat().chunks(233) {
            assert!(
                req.consume(Access::Admin("test"), &mut clock, &mut flash, part)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(clock.live_counts(), (0, 0, 0));
        let reply = req
            .consume(
                Access::Admin("test"),
                &mut clock,
                &mut flash,
                &pixels[6143..],
            )
            .unwrap()
            .unwrap();
        assert!(reply.header.starts_with("HTTP/1.1 200"));
        let image = clock.render();
        assert_eq!(image.0[0][0], 0x123456);
        assert_eq!(image.0[1][0], 0x00ff00);
        assert_eq!(image.0[31][63], 0x0000ff);
        clock.matrix_presented();
        let partial = [header.as_slice(), &[0; 3072]].concat();
        assert!(
            Request::default()
                .consume(Access::Admin("test"), &mut clock, &mut flash, &partial)
                .unwrap()
                .is_none()
        );
        assert!(clock.render() == image);
        let status = b"GET /live HTTP/1.1\r\nAuthorization: Bearer test\r\n\r\n";
        let reply = Request::default()
            .consume(Access::Admin("test"), &mut clock, &mut flash, status)
            .unwrap()
            .unwrap();
        let stats: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(stats["received"], 1);
        assert_eq!(stats["displayed"], 1);
        assert_eq!(stats["visible"], true);
        assert!(clock.settings() == &settings);
        assert_eq!(clock.art_revision(), 0);
        drop(flash);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn editor_pack_survives_fragmented_http_upload_and_reload() {
        let path =
            std::env::temp_dir().join(format!("alarm-clock-http-{}.art", std::process::id()));
        let mut clock = Clock::boot(Settings::default(), None);
        // Browser encode() reference output for alternating red and green columns.
        let mut pack = [0; 1124];
        pack[..4].copy_from_slice(b"ART1");
        pack[6..17].copy_from_slice(b"\x05\x09\x40\x00\x01\x00Kites");
        pack[32..38].copy_from_slice(&[0, 255, 0, 255, 0, 0]);
        pack[80..86].copy_from_slice(&[255, 255, 255, 1, 64, 32]);
        pack[92..96].copy_from_slice(&[219, 236, 45, 231]);
        pack[96..1120].fill(0x10);
        pack[1120..].copy_from_slice(&[95, 26, 188, 103]);
        let header=b"POST /art/upload HTTP/1.1\r\nAuthorization: Bearer test-library\r\nContent-Length: 1124\r\n\r\n";
        let mut flash = ArtFile::open(&path).unwrap();
        let reply = Request::default()
            .consume(Access::Admin("other"), &mut clock, &mut flash, header)
            .unwrap()
            .unwrap();
        assert!(reply.header.starts_with("HTTP/1.1 401"));
        let mut req = Request::default();
        let mut reply = None;
        for chunk in [header.as_slice(), &pack].concat().chunks(67) {
            assert!(reply.is_none());
            reply = req
                .consume(Access::Admin("test-library"), &mut clock, &mut flash, chunk)
                .unwrap();
        }
        assert!(reply.unwrap().header.starts_with("HTTP/1.1 200"));
        assert_eq!(clock.label(), "Kites");
        clock.refresh_art(&mut flash).unwrap();
        assert_eq!(clock.render().0[0][..2], [0xff0000, 0x00ff00]);
        drop(flash);

        let mut restored = Clock::boot(Settings::default(), None);
        let mut flash = ArtFile::open(&path).unwrap();
        restored.load_art(&mut flash).unwrap();
        assert!(restored.control("animation", "Kites"));
        restored.refresh_art(&mut flash).unwrap();
        assert_eq!(restored.render().0[0][..2], [0xff0000, 0x00ff00]);
        drop(flash);
        fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod portal_tests {
    use super::*;
    use clock::{Clock, Settings};
    use clock_link::http::{Access, Request};

    #[test]
    fn setup_and_admin_routes_are_isolated() {
        let path = std::env::temp_dir().join(format!("clock-portal-{}.art", std::process::id()));
        let mut flash = ArtFile::open(&path).unwrap();
        let mut clock = Clock::boot(Settings::default(), None);
        let body = b"POST /setup HTTP/1.1\r\nX-Clock-Setup: 1\r\nContent-Length: 2\r\n\r\n{}";
        let mut req = Request::default();
        for piece in body.chunks(3) {
            let _ = req
                .consume(Access::Portal("page"), &mut clock, &mut flash, piece)
                .unwrap();
        }
        assert_eq!(req.setup.as_deref(), Some(b"{}".as_slice()));
        let mut req = Request::default();
        let rejected = req
            .consume(Access::Admin("private"), &mut clock, &mut flash, body)
            .unwrap()
            .unwrap();
        assert!(rejected.header.starts_with("HTTP/1.1 401"));
        assert!(req.setup.is_none());
        for path in ["firmware", "install"] {
            let packet = format!(
                "POST /{path} HTTP/1.1\r\nAuthorization: Bearer private\r\nContent-Length: 0\r\n\r\n"
            );
            assert!(
                Request::default()
                    .consume(
                        Access::Admin("private"),
                        &mut clock,
                        &mut flash,
                        packet.as_bytes()
                    )
                    .is_err()
            );
        }
        let packet = b"GET /art/list HTTP/1.1\r\nAuthorization: Basic Y2xvY2s6eA==\r\n\r\n";
        let reply = Request::default()
            .consume(Access::Admin("x"), &mut clock, &mut flash, packet)
            .unwrap()
            .unwrap();
        assert!(reply.header.starts_with("HTTP/1.1 200"));
        for packet in [
            &b"POST /install HTTP/1.1\r\nContent-Length: 0\r\n\r\n"[..],
            b"POST /setup HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}",
            b"POST /setup HTTP/1.1\r\nX-Clock-Setup: 1\r\nContent-Length: 4097\r\n\r\n",
            b"POST /setup HTTP/1.1\r\nX-Clock-Setup: 1\r\nContent-Length: 2\r\nContent-Length: 1\r\n\r\n{}"
        ]{
            assert!(Request::default().consume(Access::Portal("page"),&mut clock,&mut flash,packet).is_err());
        }
        drop(flash);
        fs::remove_file(path).unwrap();
    }
}
