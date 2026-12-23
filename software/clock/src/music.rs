//! One shared wheel on Time and Music. The offline demo is independent of HA.
use crate::{
    Playback, Turn,
    feeds::{display_text, ticker},
    matrix::{ACCENT, MUTED, Matrix, WHITE},
    sounds::Track,
};
use heapless::{String, format};

struct Remote {
    source: u8,
    title: String<64>,
    artist: String<64>,
    playing: bool,
    transport: Option<&'static str>,
    volume: Option<u8>,
    received: u64,
    changed: u64,
}

impl Remote {
    fn parse(payload: &str, ms: u64) -> Option<Self> {
        let mut fields = payload.split('|');
        let source = fields.next()?.parse().ok()?;
        let playing = match fields.next()? {
            "playing" => true,
            "paused" | "idle" => false,
            _ => return None,
        };
        // Home Assistant MediaPlayerEntityFeature flags. Commands name an
        // absolute action so duplicate packets cannot toggle the player.
        let flags: u32 = fields.next()?.parse().ok()?;
        let transport = match playing {
            true if flags & 1 != 0 => Some("pause"),
            false if flags & 16384 != 0 => Some("play"),
            _ => None,
        };
        let volume = match fields.next()? {
            "-" => None,
            raw => {
                let value: u8 = raw.parse().ok()?;
                if value > 100 {
                    return None;
                }
                (flags & 4 != 0).then_some(value)
            }
        };
        let title = display_text(fields.next()?);
        let artist = display_text(fields.next()?);
        if fields.next().is_some() {
            return None;
        }
        Some(Self {
            source,
            title,
            artist,
            playing,
            transport,
            volume,
            received: ms,
            changed: ms,
        })
    }

    fn fresh(&self, ms: u64) -> bool {
        ms.saturating_sub(self.received) < 135_000
    }
}

enum Source {
    Demo,
    Offline,
    Player(Remote),
}

pub(crate) struct Music {
    source: Source,
    pending_transport: Option<&'static str>,
    pending_volume: Option<u8>,
    requested_volume: Option<u8>,
    next_volume: u64,
    offset_ms: u64,
    started: Option<u64>,
    volume: u8,
    pub notice_until: u64,
}

impl Music {
    pub fn new(volume: u8) -> Self {
        Self {
            source: Source::Demo,
            pending_transport: None,
            pending_volume: None,
            requested_volume: None,
            next_volume: 0,
            offset_ms: 0,
            started: None,
            volume,
            notice_until: 0,
        }
    }

    pub fn reset_demo(&mut self, volume: u8) {
        if matches!(self.source, Source::Demo) {
            *self = Self::new(volume);
        }
    }

    pub fn disconnect(&mut self, ms: u64) {
        self.pause(ms);
        self.source = Source::Offline;
        self.requested_volume = None;
        self.next_volume = 0;
    }

    pub fn update(&mut self, payload: &str, ms: u64) -> bool {
        if payload == "offline" {
            self.disconnect(ms);
            return true;
        }
        let Some(mut next) = Remote::parse(payload, ms) else {
            return false;
        };
        if let Source::Player(old) = &self.source
            && old.source == next.source
            && old.fresh(ms)
        {
            if old.title == next.title && old.artist == next.artist {
                next.changed = old.changed;
            }
            if next.transport != old.transport {
                self.pending_transport = None;
            }
            if next.volume.is_none() || next.volume == self.requested_volume {
                self.requested_volume = None;
            }
            if next.volume.is_none() {
                self.pending_volume = None;
            }
        } else {
            self.disconnect(ms);
        }
        self.source = Source::Player(next);
        true
    }

    pub fn command(&mut self, ms: u64) -> Option<String<64>> {
        let Source::Player(player) = &self.source else {
            return None;
        };
        if !player.fresh(ms) {
            self.disconnect(ms);
            return None;
        }
        if let Some(action) = self.pending_transport.take() {
            return format!("{}|{}", player.source, action).ok();
        }
        if ms >= self.next_volume
            && let Some(level) = self.pending_volume.take()
        {
            self.requested_volume = Some(level);
            self.next_volume = ms + 200;
            return format!("{}|volume|{}", player.source, level).ok();
        }
        None
    }

    // Browsing scenes and ringing alarms only pause audio generated here.
    pub fn pause(&mut self, ms: u64) {
        self.pending_transport = None;
        self.pending_volume = None;
        if let Some(start) = self.started.take() {
            self.offset_ms += ms - start;
        }
    }

    pub fn toggle(&mut self, ms: u64) {
        match &self.source {
            Source::Demo if self.started.is_some() => self.pause(ms),
            Source::Demo => self.started = Some(ms),
            Source::Player(player) if player.fresh(ms) => self.pending_transport = player.transport,
            _ => {}
        }
        self.notice_until = ms + 1400;
    }

    // Keep rapid turns cumulative while HA is still echoing the previous
    // level. Return to confirmed state if a speaker never applies a change.
    fn remote_volume(&self, player: &Remote, ms: u64) -> Option<u8> {
        self.pending_volume
            .or(self
                .requested_volume
                .filter(|_| ms < self.next_volume + 1000))
            .or(player.volume)
    }

    pub fn adjust(&mut self, ms: u64, turn: Turn) {
        match &self.source {
            Source::Demo => {
                self.volume = match turn {
                    Turn::Left => self.volume.saturating_sub(1),
                    Turn::Right => (self.volume + 1).min(10),
                };
            }
            Source::Player(player) if player.fresh(ms) => {
                if let Some(level) = self.remote_volume(player, ms) {
                    self.pending_volume = Some(match turn {
                        Turn::Left => level.saturating_sub(5),
                        Turn::Right => (level + 5).min(100),
                    });
                }
            }
            _ => {}
        }
        self.notice_until = ms + 1400;
    }

    pub fn remote_playing(&self, ms: u64) -> bool {
        matches!(&self.source, Source::Player(p) if p.playing && p.fresh(ms))
    }

    pub fn playback(&self, ms: u64) -> Option<Playback> {
        let started = self.started?;
        Some(Playback {
            track: Track::Music,
            volume: self.volume,
            started,
            offset_ms: self.offset_ms + (ms - started),
            duration: None,
        })
    }

    pub fn label(&self, ms: u64) -> &'static str {
        match &self.source {
            Source::Demo => "Music · Demo",
            Source::Player(p) if p.fresh(ms) => "Music",
            _ => "Music · Offline",
        }
    }

    pub fn hint(&self, ms: u64) -> &'static str {
        match &self.source {
            Source::Player(p) if p.fresh(ms) => match (p.transport, p.volume) {
                (Some(_), Some(_)) => "Turn for speaker volume · Press to play or pause",
                (Some(_), None) => "Press to play or pause",
                (None, Some(_)) => "Turn for speaker volume",
                _ => "Read-only player",
            },
            Source::Demo if self.started.is_some() => "Turn for music volume · Press to pause",
            Source::Demo => "Turn for music volume · Press to play",
            _ => "Waiting for Home Assistant",
        }
    }

    pub fn draw(&self, m: &mut Matrix, ms: u64) {
        let (playing, transport, title, artist, volume, elapsed) = match &self.source {
            Source::Demo => (
                self.started.is_some(),
                true,
                "LOW TIDE",
                "ELBE TRIO",
                Some(self.volume * 10),
                self.offset_ms + self.started.map_or(0, |start| ms - start),
            ),
            Source::Player(p) if p.fresh(ms) => (
                p.playing,
                p.transport.is_some(),
                if p.title.is_empty() {
                    "NO TITLE"
                } else {
                    p.title.as_str()
                },
                p.artist.as_str(),
                self.remote_volume(p, ms),
                ms.saturating_sub(p.changed),
            ),
            _ => {
                m.text(14, 6, b"PLAYER", WHITE);
                m.small(17, 20, b"OFFLINE", ACCENT);
                return;
            }
        };
        let color = if transport { ACCENT } else { MUTED };
        if playing {
            m.rect(3, 4, 3, 7, color);
            m.rect(8, 4, 3, 7, color);
            for x in 0..3 {
                let height = 1 + ((elapsed as usize / 100 + x * 3) % 8).abs_diff(4);
                m.rect(53 + 3 * x, 20 - height, 2, height, ACCENT);
            }
        } else {
            for y in 0..7usize {
                m.rect(4, 4 + y, 7 - 2 * y.abs_diff(3), 1, color);
            }
        }
        m.text(14, 4, ticker(title, 8, elapsed), WHITE);
        m.small(3, 15, ticker(artist, 8, elapsed), 0xcacaca);
        if let Some(percent) = volume {
            m.glyph(4, 22, [1, 3, 31, 31, 31, 3, 1], 1, WHITE);
            for i in 0..10 {
                let on = i * 10 < usize::from(percent);
                m.rect(
                    13 + i * 5,
                    if on { 24 } else { 26 },
                    3,
                    if on { 4 } else { 1 },
                    if on { ACCENT } else { MUTED },
                );
            }
        } else {
            m.small(3, 24, if playing { b"PLAYING" } else { b"PAUSED" }, WHITE);
        }
    }
}
