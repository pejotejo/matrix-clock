use alloc::{sync::Arc, vec::Vec};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Sound {
    #[default]
    Classic,
    Birds,
    Sunrise,
    Chimes,
}

impl Sound {
    pub(crate) const ALL: [Self; 4] = [Self::Classic, Self::Birds, Self::Sunrise, Self::Chimes];

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Birds => "Birds",
            Self::Sunrise => "Sunrise",
            Self::Chimes => "Chimes",
        }
    }

    fn wav(self) -> &'static [u8] {
        match self {
            Self::Classic => include_bytes!("../assets/audio/classic.wav"),
            Self::Birds => include_bytes!("../assets/audio/birds.wav"),
            Self::Sunrise => include_bytes!("../assets/audio/sunrise.wav"),
            Self::Chimes => include_bytes!("../assets/audio/chimes.wav"),
        }
    }

    // Our checked-in WAVs have a canonical 44-byte header and mono signed PCM.
    fn pcm(self) -> &'static [[u8; 2]] {
        self.wav()[44..].as_chunks::<2>().0
    }

    pub(crate) fn duration_ms(self) -> u64 {
        self.pcm().len() as u64 * 1000 / u64::from(SAMPLE_RATE)
    }
}

pub const SAMPLE_RATE: u32 = 16_000;

pub(crate) const SCENE_RATE: u32 = 12_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Track {
    Ringtone(Sound),
    Scene(usize),
    Upload(Arc<Vec<u8>>),
    Music,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playback {
    pub(crate) track: Track,
    pub volume: u8,
    pub(crate) started: u64,
    pub(crate) duration: Option<u64>,
    pub(crate) offset_ms: u64,
}

// Decode just the adjacent samples needed for playback.
enum Samples {
    Pcm(&'static [[u8; 2]]),
    MuLaw(&'static [u8]),
    Upload(Arc<Vec<u8>>),
}

impl Samples {
    fn len(&self) -> usize {
        match self {
            Self::Pcm(data) => data.len(),
            Self::MuLaw(data) => data.len(),
            Self::Upload(data) => data.len(),
        }
    }

    fn at(&self, index: usize) -> i32 {
        match self {
            Self::Pcm(data) => i32::from(i16::from_le_bytes(data[index])),
            Self::MuLaw(data) => decode(data[index]),
            Self::Upload(data) => decode(data[index]),
        }
    }
}

fn decode(byte: u8) -> i32 {
    let code = !byte;
    let mantissa = i32::from(code & 15);
    let exponent = (code >> 4) & 7;
    let magnitude = ((132 + mantissa * 8) << exponent) - 132;
    if code & 128 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

/// Advance from the audio device's sample clock, independently of UI refresh.
pub struct Player {
    active: Option<Playback>,
    samples: Samples,
    input_rate: u32,
    rate: u32,
    index: usize,
    fraction: u32,
}

impl Player {
    pub fn new(rate: u32) -> Self {
        assert!((1..=u32::MAX - SAMPLE_RATE).contains(&rate));
        Self {
            active: None,
            samples: Samples::Pcm(&[]),
            input_rate: SAMPLE_RATE,
            rate,
            index: 0,
            fraction: 0,
        }
    }

    /// Returns true on a start, stop or track change, so the output can ramp.
    pub fn set(&mut self, command: Option<Playback>) -> bool {
        let Some(play) = command else {
            self.samples = Samples::Pcm(&[]);
            return self.active.take().is_some();
        };
        // Seek only on entry or after an interruption. Repeated UI updates
        // carry a newer offset but must not disturb the audio sample clock.
        if self.active.as_ref().is_some_and(|p| {
            let same = match (&p.track, &play.track) {
                (Track::Upload(a), Track::Upload(b)) => Arc::ptr_eq(a, b),
                _ => p.track == play.track,
            };
            same && p.started == play.started && p.duration == play.duration
        }) {
            return false;
        }
        (self.samples, self.input_rate) = match play.track {
            Track::Upload(ref samples) => (Samples::Upload(samples.clone()), SCENE_RATE),
            Track::Ringtone(sound) => (Samples::Pcm(sound.pcm()), SAMPLE_RATE),
            Track::Music => (
                Samples::MuLaw(include_bytes!("../assets/audio/low-tide.ulaw")),
                SCENE_RATE,
            ),
            Track::Scene(index) => (
                Samples::MuLaw(crate::animations::SCENES[index].audio),
                SCENE_RATE,
            ),
        };
        self.index = (play.offset_ms * u64::from(self.input_rate / 1000)
            % self.samples.len() as u64) as usize;
        self.active = Some(play);
        self.fraction = 0;
        true
    }

    /// Full-resolution mono PCM. Each output applies its own volume curve.
    pub fn sample(&mut self) -> i16 {
        let Some(play) = &self.active else { return 0 };
        let len = self.samples.len();
        if self.index >= len {
            return 0;
        }
        let mut value = self.samples.at(self.index);
        if self.fraction != 0 {
            let next = if self.index + 1 == len {
                0
            } else {
                self.index + 1
            };
            let delta = self.samples.at(next) - value;
            value += (i64::from(delta) * i64::from(self.fraction) / i64::from(self.rate)) as i32;
        }
        self.fraction += self.input_rate;
        if self.fraction >= self.rate {
            self.index += (self.fraction / self.rate) as usize;
            self.fraction %= self.rate;
            if self.index >= len && play.duration.is_none() {
                self.index %= len;
            }
        }
        value as i16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_are_canonical_mono_pcm_and_have_distinct_audible_content() {
        let mut clips = std::vec::Vec::new();
        for sound in Sound::ALL {
            let bytes = sound.wav();
            assert_eq!(&bytes[..4], b"RIFF");
            assert_eq!(&bytes[8..24], b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            assert_eq!(&bytes[24..28], &SAMPLE_RATE.to_le_bytes());
            assert_eq!(&bytes[32..40], b"\x02\0\x10\0data");
            assert_eq!(&bytes[40..44], &((bytes.len() - 44) as u32).to_le_bytes());
            let pcm = sound.pcm();
            assert!(pcm.len() > 5 * SAMPLE_RATE as usize);
            // Leave at least 6 dB peak headroom before the speaker volume curve.
            let peak = pcm
                .iter()
                .map(|&p| i16::from_le_bytes(p).unsigned_abs())
                .max()
                .unwrap();
            assert!((8192..=16384).contains(&peak), "{sound:?} peak {peak}");
            assert_eq!(pcm.first(), Some(&[0, 0]));
            assert_eq!(pcm.last(), Some(&[0, 0]));
            assert!(!clips.contains(&pcm));
            clips.push(pcm);
        }
    }

    #[test]
    fn sample_clock_keeps_pitch_loops_alarms_and_stops_previews() {
        for rate in [SAMPLE_RATE, 44_100, 48_000] {
            let mut player = Player::new(rate);
            let mut play = Playback {
                track: Track::Ringtone(Sound::Classic),
                offset_ms: 0,
                volume: 10,
                started: 0,
                duration: None,
            };
            let frames = rate as u64 * Sound::Classic.duration_ms() / 1000;
            player.set(Some(play.clone()));
            let first: std::vec::Vec<_> = (0..frames).map(|_| player.sample()).collect();
            assert!(first.iter().any(|&s| s != 0));
            for &sample in first.iter().take(2000) {
                assert_eq!(player.sample(), sample);
            }
            player.set(None);
            assert_eq!(player.sample(), 0);
            play.duration = Some(Sound::Classic.duration_ms());
            for sample in first {
                player.set(Some(play.clone()));
                assert_eq!(player.sample(), sample);
            }
            for _ in 0..2000 {
                player.set(Some(play.clone()));
                assert_eq!(player.sample(), 0);
            }
        }
    }

    #[test]
    fn scene_tracks_are_distinct_and_loop_at_the_correct_speed() {
        let scenes = &crate::animations::SCENES;
        assert_eq!(scenes.len(), 18);
        for (index, scene) in scenes.iter().enumerate() {
            assert!(
                scenes[..index]
                    .iter()
                    .all(|other| other.audio != scene.audio)
            );
            let play = Playback {
                track: Track::Scene(index),
                volume: 6,
                started: 0,
                offset_ms: 0,
                duration: None,
            };
            let mut player = Player::new(SAMPLE_RATE);
            player.set(Some(play.clone()));
            let frames = scene.audio.len() * SAMPLE_RATE as usize / SCENE_RATE as usize;
            let peak = (0..frames)
                .map(|_| player.sample().unsigned_abs())
                .max()
                .unwrap();
            assert!(peak > 100, "{}", scene.name);
            assert_eq!((player.index, player.fraction), (0, 0));
        }
    }

    #[test]
    fn music_seeks_and_loops_without_restarting_on_volume_changes() {
        let mut player = Player::new(SAMPLE_RATE);
        let mut play = Playback {
            track: Track::Music,
            volume: 4,
            started: 0,
            offset_ms: 0,
            duration: None,
        };
        player.set(Some(play.clone()));
        let intro: std::vec::Vec<_> = (0..1600).map(|_| player.sample()).collect();
        assert!(intro.iter().any(|&s| s != 0));
        play.volume = 6;
        assert!(!player.set(Some(play.clone())));
        assert_eq!(player.index, 1200);
        player.set(None);
        play.offset_ms = 19_100;
        play.started = 20_000;
        player.set(Some(play.clone()));
        for _ in 0..1600 {
            player.sample();
        }
        for sample in intro {
            assert_eq!(player.sample(), sample);
        }
    }

    #[test]
    fn scene_audio_resumes_at_the_current_frame_after_a_mute() {
        let mut play = Playback {
            track: Track::Scene(0),
            volume: 8,
            started: 0,
            offset_ms: 0,
            duration: None,
        };
        let mut live = Player::new(44_100);
        live.set(Some(play.clone()));
        for _ in 0..44_100 {
            live.sample();
        }
        let mut resumed = Player::new(44_100);
        resumed.set(Some(play.clone()));
        resumed.set(None);
        assert_eq!(resumed.sample(), 0);
        play.offset_ms = 1000;
        resumed.set(Some(play.clone()));
        for _ in 0..512 {
            resumed.set(Some(play.clone()));
            assert_eq!(resumed.sample(), live.sample());
        }
    }
}
