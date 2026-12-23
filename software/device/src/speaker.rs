//! MAX98357A output at 16 kHz. Keep the two Philips I²S slots identical.
use clock::{Playback, Player, SAMPLE_RATE};

// Gain in 1/1024 units. Keep the quiet end near the old range, then use
// roughly 5 dB steps. Half scale leaves headroom for the amplifier.
const GAIN: [i32; 11] = [0, 3, 5, 8, 13, 22, 38, 73, 140, 268, 512];
const RAMP: i32 = SAMPLE_RATE as i32 / 250; // 4 ms

pub struct Speaker {
    player: Player,
    gain: i32,
    bass: i32,
    last: i32,
    from: i32,
    remaining: i32,
}

impl Speaker {
    pub fn new() -> Self {
        Self {
            player: Player::new(SAMPLE_RATE),
            gain: 0,
            bass: 0,
            last: 0,
            from: 0,
            remaining: 0,
        }
    }

    pub fn set(&mut self, command: Option<Playback>) {
        let gain = command.as_ref().map_or(0, |p| GAIN[usize::from(p.volume)]);
        if self.player.set(command) || gain != self.gain {
            self.bass = 0;
            self.from = self.last;
            self.remaining = RAMP;
            self.gain = gain;
        }
    }

    pub fn restart(&mut self) {
        self.bass = 0;
        self.from = 0;
        self.remaining = RAMP;
    }

    fn sample(&mut self) -> i16 {
        let input = i32::from(self.player.sample()) * self.gain / 1024;
        // One-pole high-pass near 100 Hz at 16 kHz. Reduce low-frequency
        // excursion on the small speaker. Track the low end in Q8.
        self.bass += (input * 256 - self.bass) / 26;
        let mut output = input - self.bass / 256;
        if self.remaining > 0 {
            self.remaining -= 1;
            output += (self.from - output) * self.remaining / RAMP;
        }
        self.last = output;
        output as i16
    }

    pub fn fill(&mut self, bytes: &mut [u8]) -> usize {
        let (frames, _) = bytes.as_chunks_mut::<4>();
        for frame in &mut *frames {
            let [lo, hi] = self.sample().to_le_bytes();
            *frame = [lo, hi, lo, hi];
        }
        frames.len() * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clock::{Clock, Input, Settings};

    fn animation() -> Playback {
        let mut clock = Clock::boot(Settings::default(), None);
        clock.input(Input::Next);
        clock.input(Input::Next);
        clock.input(Input::Next);
        clock.audio().unwrap()
    }

    #[test]
    fn volume_increases_without_restarting_or_clipping() {
        let mut play = animation();
        let mut previous = 0;
        for volume in 1..=10 {
            play.volume = volume;
            let mut speaker = Speaker::new();
            speaker.set(Some(play.clone()));
            let mut peak = 0;
            for _ in 0..SAMPLE_RATE {
                speaker.set(Some(play.clone()));
                peak = peak.max(speaker.sample().unsigned_abs());
            }
            assert!(peak > previous && peak < i16::MAX as u16);
            previous = peak;
        }
        // Even a full-scale input could only reach 819 on the old path.
        assert!(previous > 3000);
    }

    #[test]
    fn stereo_frames_ramp_to_silence_and_overwrite_the_whole_dma_buffer() {
        let mut speaker = Speaker::new();
        speaker.set(Some(animation()));
        let mut bytes = [0xff; 6144];
        assert_eq!(speaker.fill(&mut bytes), bytes.len());
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pair| pair[..2] == pair[2..])
        );
        assert!(bytes.iter().any(|&v| v != 0));
        let tail = bytes.last_chunk::<4>().unwrap();
        let mut previous = i16::from_le_bytes([tail[0], tail[1]]).unsigned_abs();
        assert!(previous > 0);
        let max_step = previous.div_ceil(RAMP as u16);
        speaker.set(None);
        for _ in 0..RAMP {
            let level = speaker.sample().unsigned_abs();
            assert!(level <= previous && previous - level <= max_step);
            previous = level;
        }
        assert_eq!(previous, 0);
        speaker.restart();
        speaker.fill(&mut bytes);
        assert_eq!(bytes, [0; 6144]);
    }
}
