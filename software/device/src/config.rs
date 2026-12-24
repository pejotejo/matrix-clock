//! Two independently authenticated configuration records. New credentials become
//! durable only after the station has obtained a lease and readback succeeds.
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use alloc::{string::String, vec, vec::Vec};
use base64::{Engine, engine::general_purpose::STANDARD};
use clock_link::Broker;
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    ssid: String,
    pass: String,
    admin: String,
    host: String,
    port: u16,
    username: String,
    password: String,
    tls: bool,
    ca: String,
}
pub struct Config {
    pub ssid: String,
    pub pass: String,
    pub admin: String,
    pub broker: Broker,
}
type Result<T> = core::result::Result<T, &'static str>;
// A stable AP secret without storing a second password or exposing the MAC as a key.
pub fn setup_code(key: &str, id: &str) -> Option<u64> {
    use hmac::{Hmac, Mac};
    let mut bytes = [0; 32];
    hex::decode_to_slice(key, &mut bytes).ok()?;
    let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(&bytes).ok()?;
    mac.update(b"clock setup v1:");
    mac.update(id.as_bytes());
    let digest = mac.finalize().into_bytes();
    Some(u64::from_be_bytes(digest[..8].try_into().ok()?) % 1_000_000_000_000)
}

pub fn parse(bytes: &[u8]) -> Result<Config> {
    let f = serde_json::from_slice::<Form>(bytes).map_err(|_| "Invalid form")?;
    if !(1..=32).contains(&f.ssid.len())
        || f.ssid.contains('\0')
        || !(8..=63).contains(&f.pass.len())
        || f.pass.contains('\0')
    {
        return Err("Check Wi-Fi name and WPA2 password");
    }
    if f.admin.is_empty() {
        return Err("Choose a clock password");
    }
    if bytes.len() > LIMIT {
        return Err("Configuration too large for storage");
    }
    let ca = if f.tls && !f.host.is_empty() {
        let bytes = STANDARD
            .decode(f.ca)
            .map_err(|_| "Invalid DER certificate")?;
        if bytes.len() < 100 || bytes.first() != Some(&0x30) {
            return Err("Select a DER CA certificate");
        }
        bytes
    } else {
        Vec::new()
    };
    let broker = Broker {
        host: f.host,
        port: f.port,
        username: f.username,
        password: f.password,
        ca,
    };
    if !broker.valid() {
        return Err("Invalid MQTT settings or CA too large");
    }
    Ok(Config {
        ssid: f.ssid,
        pass: f.pass,
        admin: f.admin,
        broker,
    })
}

const SECTOR: usize = 4096;
const LIMIT: usize = SECTOR - 36;
// Use the inactive credentials slot as a durable request. Never reconnect
// with the fallback credentials if power fails during a factory reset.
const RESET: &[u8; 16] = b"CLOCK-RESET-ALL!";
fn reset_slot(flash: &mut impl ReadNorFlash) -> Result<Option<u32>> {
    let mut tag = [0; RESET.len()];
    for offset in [0, SECTOR as u32] {
        flash.read(offset, &mut tag).map_err(|_| "Reset read")?;
        if &tag == RESET {
            return Ok(Some(offset));
        }
    }
    Ok(None)
}

pub fn request_reset(flash: &mut impl NorFlash, journal: Option<&Journal>) -> Result<()> {
    let offset = journal.map_or(0, |j| (1 - j.sequence % 2) * SECTOR as u32);
    flash
        .erase(offset, offset + SECTOR as u32)
        .map_err(|_| "Reset erase")?;
    flash.write(offset, RESET).map_err(|_| "Reset write")?;
    if reset_slot(flash)? != Some(offset) {
        return Err("Reset readback");
    }
    Ok(())
}

/// Erase the fallback credentials first. Only clear the returned sector
/// after all other user data has been erased.
pub fn resume_reset(flash: &mut impl NorFlash) -> Result<Option<core::ops::Range<u32>>> {
    let Some(marker) = reset_slot(flash)? else {
        return Ok(None);
    };
    let other = SECTOR as u32 - marker;
    flash
        .erase(other, other + SECTOR as u32)
        .map_err(|_| "Credentials erase")?;
    Ok(Some(marker..marker + SECTOR as u32))
}

pub struct Journal {
    sequence: u32,
    cipher: Aes256Gcm,
}
impl Journal {
    pub fn open(flash: &mut impl ReadNorFlash, key: &str) -> Result<(Self, Option<Config>)> {
        let mut bytes = [0; 32];
        hex::decode_to_slice(key, &mut bytes).map_err(|_| "Missing config key")?;
        let mut result = Self {
            sequence: 0,
            cipher: Aes256Gcm::new((&bytes).into()),
        };
        let mut current = None;
        for slot in 0..2 {
            let record = read(flash, slot)?;
            if let Some((seq, form)) = result.decode(&record)
                && seq > result.sequence
                && let Ok(config) = parse(&form)
            {
                result.sequence = seq;
                current = Some(config);
            }
        }
        Ok((result, current))
    }
    fn decode(&self, record: &[u8]) -> Option<(u32, Vec<u8>)> {
        let size = u32::from_le_bytes(record[4..8].try_into().ok()?) as usize;
        if !(16..=LIMIT + 16).contains(&size) {
            return None;
        }
        let nonce = Nonce::from(<[u8; 12]>::try_from(&record[8..20]).ok()?);
        let form = self
            .cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: &record[20..20 + size],
                    aad: &record[..8],
                },
            )
            .ok()?;
        Some((u32::from_le_bytes(record[..4].try_into().ok()?), form))
    }
    pub fn save(&mut self, flash: &mut impl NorFlash, form: &[u8], nonce: [u8; 12]) -> Result<()> {
        parse(form)?;
        if form.len() > LIMIT {
            return Err("Configuration too large");
        }
        let seq = self.sequence.checked_add(1).ok_or("Config counter full")?;
        let slot = seq % 2;
        let mut record = vec![0xff; SECTOR];
        record[..4].copy_from_slice(&seq.to_le_bytes());
        record[4..8].copy_from_slice(&((form.len() + 16) as u32).to_le_bytes());
        record[8..20].copy_from_slice(&nonce);
        let sealed = self
            .cipher
            .encrypt(
                &nonce.into(),
                Payload {
                    msg: form,
                    aad: &record[..8],
                },
            )
            .map_err(|_| "Config encryption")?;
        record[20..20 + sealed.len()].copy_from_slice(&sealed);
        let start = slot * SECTOR as u32;
        flash
            .erase(start, start + SECTOR as u32)
            .map_err(|_| "Config erase")?;
        flash.write(start, &record).map_err(|_| "Config write")?;
        if read(flash, slot)? != record {
            return Err("Config readback");
        }
        self.sequence = seq;
        Ok(())
    }
}
fn read(flash: &mut impl ReadNorFlash, slot: u32) -> Result<Vec<u8>> {
    let mut record = vec![0; SECTOR];
    flash
        .read(slot * SECTOR as u32, &mut record)
        .map_err(|_| "Config read")?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_storage::nor_flash::{ErrorType, NorFlashErrorKind};
    const FORM: &str = r#"{"ssid":"home","pass":"12345678","admin":"a separate password","host":"mqtt.local","username":"clock","password":"example","port":1883,"tls":false,"ca":""}"#;
    struct Memory([u8; 2 * SECTOR]);
    impl ErrorType for Memory {
        type Error = NorFlashErrorKind;
    }
    impl ReadNorFlash for Memory {
        const READ_SIZE: usize = 1;
        fn read(&mut self, offset: u32, bytes: &mut [u8]) -> core::result::Result<(), Self::Error> {
            bytes.copy_from_slice(&self.0[offset as usize..][..bytes.len()]);
            Ok(())
        }
        fn capacity(&self) -> usize {
            self.0.len()
        }
    }
    impl NorFlash for Memory {
        const WRITE_SIZE: usize = 4;
        const ERASE_SIZE: usize = SECTOR;
        fn write(&mut self, offset: u32, bytes: &[u8]) -> core::result::Result<(), Self::Error> {
            self.0[offset as usize..][..bytes.len()].copy_from_slice(bytes);
            Ok(())
        }
        fn erase(&mut self, from: u32, to: u32) -> core::result::Result<(), Self::Error> {
            self.0[from as usize..to as usize].fill(0xff);
            Ok(())
        }
    }

    #[test]
    fn interrupted_factory_reset_never_recovers_either_credentials_slot() {
        let key = "03".repeat(32);
        for saves in [2, 3] {
            let mut flash = Memory([0xff; SECTOR * 2]);
            let (mut journal, _) = Journal::open(&mut flash, &key).unwrap();
            for nonce in 0..saves {
                journal
                    .save(&mut flash, FORM.as_bytes(), [nonce; 12])
                    .unwrap();
            }
            assert!(resume_reset(&mut flash).unwrap().is_none());
            assert!(Journal::open(&mut flash, &key).unwrap().1.is_some());
            request_reset(&mut flash, Some(&journal)).unwrap();
            let marker = resume_reset(&mut flash).unwrap().unwrap();
            assert!(Journal::open(&mut flash, &key).unwrap().1.is_none());
            // A reboot halfway through erasing the other partitions retries the wipe.
            assert_eq!(resume_reset(&mut flash).unwrap().unwrap(), marker);
            flash.erase(marker.start, marker.end).unwrap();
            assert!(resume_reset(&mut flash).unwrap().is_none());
            assert!(flash.0.iter().all(|&b| b == 0xff));
        }
    }

    #[test]
    fn stable_setup_password_is_specific_to_board_and_key() {
        let code = |key: &str, id| setup_code(&key.repeat(32), id).unwrap();
        assert_eq!(code("12", "a"), code("12", "a"));
        assert_ne!(code("12", "a"), code("12", "b"));
        assert_ne!(code("12", "a"), code("13", "a"));
    }

    #[test]
    fn damaged_credentials_recover_last_authenticated_record() {
        let form = FORM;
        assert!(parse(form.as_bytes()).is_ok());
        for password in ["a", "æ 🌕", &"long".repeat(200)] {
            let input = form.replace("a separate password", password);
            assert_eq!(parse(input.as_bytes()).unwrap().admin, password);
        }
        assert!(parse(form.replace("a separate password", "").as_bytes()).is_err());
        let form = form.replace("a separate password", "admin-password");
        let key = "03".repeat(32);
        let mut mem = Memory([0xff; SECTOR * 2]);
        let (mut journal, saved) = Journal::open(&mut mem, &key).unwrap();
        assert!(saved.is_none());
        journal.save(&mut mem, form.as_bytes(), [1; 12]).unwrap();
        let other = form.replace("home", "away");
        journal.save(&mut mem, other.as_bytes(), [2; 12]).unwrap();
        assert!(!mem.0.windows(8).any(|s| s == b"12345678"));
        assert_eq!(
            Journal::open(&mut mem, &key).unwrap().1.unwrap().ssid,
            "away"
        );
        mem.0[50] ^= 1;
        let old = Journal::open(&mut mem, &key).unwrap().1.unwrap();
        assert_eq!(
            (old.ssid.as_str(), old.pass.as_str(), old.admin.as_str()),
            ("home", "12345678", "admin-password")
        );
        assert_eq!(old.broker.host, "mqtt.local");
        assert!(
            Journal::open(&mut mem, &"79".repeat(32))
                .unwrap()
                .1
                .is_none()
        );
        assert!(parse(form.replace("false", "true").as_bytes()).is_err());
    }
}
