//! MQTT 3.1.1 clean sessions. QoS 0 avoids replay of queued knob or alarm actions.
use crate::{Broker, discovery};
use alloc::{format, string::String, vec, vec::Vec};
use clock::{Clock, MAX_ALARMS, Settings};
use mqttrust::encoding::v4::{
    Connect, LastWill, Packet, Protocol, Publish, QoS, Subscribe, SubscribeTopic,
    decoder::read_header, encode_slice,
};
#[cfg(test)]
use serde_json::json;

type Result<T> = core::result::Result<T, &'static str>;
const QOS: QoS = QoS::AtMostOnce;

#[derive(Default)]
pub struct Events {
    pub utc: Option<i64>,
}
#[derive(PartialEq)]
enum Phase {
    Connect,
    AwaitConnect,
    Subscribe,
    AwaitSubscribe,
    Online,
}

pub struct Session {
    id: String,
    base: String,
    url: String,
    phase: Phase,
    rx: Vec<u8>,
    deadline: u64,
    ping: u64,
    catalog: Option<(u8, u32)>,
    index: usize,
    sync: bool,
    next_state: u64,
    last_state: String,
    pending: Option<(String, u64, Settings)>,
    pub events: Events,
}
fn encode(packet: Packet<'_>) -> Result<Vec<u8>> {
    let mut buffer = vec![0; packet.len() + 8];
    let len = encode_slice(&packet, &mut buffer).map_err(|_| "encode")?;
    buffer.truncate(len);
    Ok(buffer)
}
fn publish(topic_name: &str, body: &str, retain: bool) -> Result<Vec<u8>> {
    encode(Packet::Publish(Publish {
        dup: false,
        qos: QOS,
        pid: None,
        retain,
        topic_name,
        payload: body.as_bytes(),
    }))
}

impl Session {
    pub fn new(id: &str, url: &str, ms: u64) -> Result<Self> {
        if id.is_empty()
            || id.len() > 32
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err("invalid device id");
        }
        Ok(Self {
            id: id.into(),
            base: format!("matrix_clock/{id}"),
            url: url.into(),
            phase: Phase::Connect,
            rx: Vec::new(),
            deadline: ms + 15000,
            ping: ms + 20000,
            catalog: None,
            index: 0,
            sync: false,
            next_state: 0,
            last_state: String::new(),
            pending: None,
            events: Events::default(),
        })
    }
    pub fn online(&self) -> bool {
        self.phase == Phase::Online
    }
    pub fn receive(&mut self, clock: &mut Clock, bytes: &[u8], ms: u64) -> Result<()> {
        if self.rx.len() + bytes.len() > 4096 {
            return Err("oversized MQTT input");
        }
        let mut rx = core::mem::take(&mut self.rx);
        rx.extend_from_slice(bytes);
        let mut start = 0;
        while start < rx.len() {
            let frame = &rx[start..];
            let mut off = 0;
            let Some((_, size)) = read_header(frame, &mut off).map_err(|_| "bad MQTT header")?
            else {
                break;
            };
            let body = &frame[off..off + size];
            match (frame[0], body) {
                (0x20, [0, 0]) if self.phase == Phase::AwaitConnect => {
                    self.phase = Phase::Subscribe
                }
                (0x90, [0, 1, 0, 0, 0]) if self.phase == Phase::AwaitSubscribe => {
                    self.phase = Phase::Online;
                    self.deadline = ms + 45000;
                }
                (0xd0, []) => self.deadline = ms + 45000,
                (0x31, _) if !self.online() => {}
                (0x30 | 0x31, [hi, lo, payload @ ..]) if self.online() => {
                    let (topic, payload) = payload
                        .split_at_checked(u16::from_be_bytes([*hi, *lo]) as usize)
                        .ok_or("short topic")?;
                    if let (Ok(topic), Ok(text)) =
                        (core::str::from_utf8(topic), core::str::from_utf8(payload))
                        && (frame[0] == 0x30 || topic == "homeassistant/status")
                    {
                        self.message(clock, topic, text, ms);
                    }
                }
                _ => return Err("MQTT session rejected or malformed"),
            }
            start += off + size;
        }
        rx.drain(..start);
        if rx.len() > 2048 {
            return Err("MQTT input too long");
        }
        self.rx = rx;
        Ok(())
    }
    fn message(&mut self, clock: &mut Clock, topic: &str, text: &str, ms: u64) {
        if topic == "homeassistant/status" {
            if text == "online" {
                self.catalog = None;
            } else {
                clock.media_disconnected();
            }
            return;
        }
        let Some(path) = topic.strip_prefix(&self.base) else {
            return;
        };
        if let Some(key) = path.strip_prefix("/feed/") {
            if key == "utc" {
                self.events.utc = text
                    .trim()
                    .parse()
                    .ok()
                    .filter(|v| (1_577_836_800..4_102_444_800).contains(v));
            } else {
                clock.feed(key, text);
            }
            return;
        }
        let Some(key) = path.strip_prefix("/set/") else {
            return;
        };
        self.next_state = 0;
        self.last_state.clear();
        match (key, text) {
            ("confirm", "PRESS") => {
                if let Some((key, until, prior)) = self.pending.take()
                    && ms < until
                    && &prior == clock.settings()
                {
                    clock.control(&key, "CONFIRM");
                }
            }
            (_, "PRESS")
                if key == "reset" || (key.starts_with("alarm") && key.ends_with("_delete")) =>
            {
                self.pending = Some((key.into(), ms + 15000, clock.settings().clone()));
            }
            ("reset", _) | (_, "CONFIRM") => {}
            _ => {
                clock.control(key, text);
            }
        }
    }

    /// Return at most one frame per poll. The caller must finish writing it before requesting more.
    pub fn next(&mut self, clock: &mut Clock, broker: &Broker, ms: u64) -> Result<Option<Vec<u8>>> {
        if ms >= self.deadline {
            return Err("MQTT timeout");
        }
        let send = |name: &str, text: &str, retain| {
            publish(&format!("{}/{name}", self.base), text, retain).map(Some)
        };
        match self.phase {
            Phase::Connect => {
                self.phase = Phase::AwaitConnect;
                let will = format!("{}/availability", self.base);
                return encode(Packet::Connect(Connect {
                    protocol: Protocol::MQTT311,
                    keep_alive: 40,
                    client_id: &format!("matrix_{}", self.id),
                    clean_session: true,
                    last_will: Some(LastWill {
                        topic: &will,
                        message: b"offline",
                        qos: QOS,
                        retain: true,
                    }),
                    username: (!broker.username.is_empty()).then_some(broker.username.as_str()),
                    password: (!broker.password.is_empty()).then_some(broker.password.as_bytes()),
                }))
                .map(Some);
            }
            Phase::Subscribe => {
                self.phase = Phase::AwaitSubscribe;
                let set = format!("{}/set/+", self.base);
                let feed = format!("{}/feed/+", self.base);
                let topics = [set.as_str(), &feed, "homeassistant/status"].map(|topic_path| {
                    SubscribeTopic {
                        topic_path,
                        qos: QOS,
                    }
                });
                return encode(Packet::Subscribe(Subscribe::new(&topics))).map(Some);
            }
            Phase::Online => {}
            _ => return Ok(None),
        }
        if ms >= self.ping {
            self.ping = ms + 20000;
            return encode(Packet::Pingreq).map(Some);
        }
        let mask =
            (0..MAX_ALARMS).fold(0, |bits, i| bits | (u8::from(clock.slot(i).is_some()) << i));
        let current = (mask, clock.art_revision());
        if self.catalog != Some(current) {
            self.catalog = Some(current);
            self.index = 0;
            self.sync = true;
            self.last_state.clear();
            return send("availability", "online", true);
        }
        if self.sync {
            self.sync = false;
            return send("request", "sync", false);
        }
        if let Some(command) = clock.take_media_command() {
            return send("media", &command, false);
        }
        if ms >= self.next_state {
            self.next_state = ms + 250;
            if self
                .pending
                .as_ref()
                .is_some_and(|(_, until, old)| ms >= *until || old != clock.settings())
            {
                self.pending = None;
            }
            let state = discovery::state(
                clock,
                self.pending.as_ref().map_or("", |(k, _, _)| k.as_str()),
            );
            if state != self.last_state {
                self.last_state = state;
                return send("state", &self.last_state, true);
            }
        }
        if let Some((topic, msg)) = discovery::entity(self.index, &self.id, &self.url, clock) {
            self.index += 1;
            return publish(&topic, &msg, true).map(Some);
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use mqttrust::encoding::v4::decode_slice;
    #[test]
    fn factory_reset_requires_fresh_confirmation() {
        let mut clock = Clock::boot(Settings::default(), None);
        let mut session = Session::new("test", "", 0).unwrap();
        let request = "matrix_clock/test/set/reset";
        let confirm = "matrix_clock/test/set/confirm";
        session.message(&mut clock, request, "CONFIRM", 0);
        session.message(&mut clock, request, "PRESS", 1);
        session.message(&mut clock, confirm, "PRESS", 15001);
        assert!(!clock.factory_reset_requested());
        session.message(&mut clock, request, "PRESS", 16000);
        session.message(&mut clock, "matrix_clock/test/set/volume", "9", 16001);
        session.message(&mut clock, confirm, "PRESS", 16002);
        assert!(!clock.factory_reset_requested());
        session.message(&mut clock, request, "PRESS", 17000);
        assert!(!clock.factory_reset_requested());
        session.message(&mut clock, confirm, "PRESS", 17001);
        assert!(clock.factory_reset_requested());
    }

    #[test]
    fn discovery_and_fragmented_commands() {
        let mut clock = Clock::boot(Settings::default(), None);
        let mut s = Session::new("test", "http://10.0.0.2/art", 0).unwrap();
        let broker = Broker::default();
        let next = |s: &mut Session, clock: &mut Clock| s.next(clock, &broker, 0).unwrap();
        assert_eq!(next(&mut s, &mut clock).unwrap()[0], 0x10);
        s.receive(&mut clock, &[0x20, 2, 0, 0], 0).unwrap();
        assert_eq!(next(&mut s, &mut clock).unwrap()[0], 0x82);
        s.receive(&mut clock, &[0x90, 5, 0, 1, 0, 0, 0], 1).unwrap();
        let mut configs = 0;
        let mut dump = String::new();
        while let Some(bytes) = next(&mut s, &mut clock) {
            let Some(Packet::Publish(p)) = decode_slice(&bytes).unwrap() else {
                panic!()
            };
            if p.topic_name.ends_with("/config") && !p.payload.is_empty() {
                configs += 1;
                let data = serde_json::from_slice::<serde_json::Value>(p.payload).unwrap();
                dump.push_str(&format!("{}\n", json!([p.topic_name, data])));
                assert!(
                    data["unique_id"]
                        .as_str()
                        .unwrap()
                        .starts_with("matrix_clock_test_")
                );
            }
        }
        if let Ok(file) = std::env::var("CLOCK_TEST_DISCOVERY") {
            std::fs::write(file, &dump).unwrap();
        }
        assert_eq!(configs, 49);
        assert!(dump.contains("show_live/config"));
        assert!(dump.contains("alarm_volume/config"));
        s.message(&mut clock, "matrix_clock/test/set/alarm_volume", "9", 2);
        assert!(dump.contains("alarm1_puzzle/config"));
        s.message(&mut clock, "matrix_clock/test/set/alarm1_puzzle", "ON", 2);
        let state: serde_json::Value = serde_json::from_str(&discovery::state(&clock, "")).unwrap();
        assert_eq!(state["alarm_volume"], 9);
        assert_eq!(state["volume"], 4);
        assert_eq!(state["alarm1_puzzle"], "ON");
        assert_eq!(state["alarm2_puzzle"], "OFF");
        for retain in [true, false] {
            let change = publish("matrix_clock/test/set/brightness", "2", retain).unwrap();
            for byte in change {
                s.receive(&mut clock, &[byte], 10).unwrap();
            }
            assert_eq!(clock.brightness(), if retain { 6 } else { 2 });
        }
        s.message(
            &mut clock,
            "matrix_clock/test/set/alarm1_delete",
            "PRESS",
            20,
        );
        s.message(&mut clock, "matrix_clock/test/set/confirm", "PRESS", 16000);
        assert!(clock.slot(0).is_some());
        assert!(s.next(&mut clock, &broker, 50000).is_err());
    }
}
