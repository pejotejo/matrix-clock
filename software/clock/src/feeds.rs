//! Compact, non-retained snapshots from the companion Home Assistant automation.
use crate::Clock;
use heapless::String;

impl Clock {
    /// Apply one complete snapshot. Malformed packets leave the last good state intact.
    pub fn feed(&mut self, key: &str, payload: &str) -> bool {
        if payload.len() > 1024 {
            return false;
        }
        match key {
            "player" => self.music.update(payload, self.ms),
            "weather" => self.weather.update(payload, self.ms),
            _ => false,
        }
    }

    pub fn take_media_command(&mut self) -> Option<String<64>> {
        self.music.command(self.ms)
    }

    /// Disable the local demo while awaiting the first packet or after a disconnect.
    pub fn media_disconnected(&mut self) {
        self.music.disconnect(self.ms);
        self.weather.disconnect();
    }
}

// Both fonts are indexed by ASCII. Fold common accented letters before scrolling
// so a multibyte character never splits or displaces the next glyph.
pub(crate) fn display_text<const N: usize>(text: &str) -> String<N> {
    text.trim()
        .chars()
        .take(N)
        .map(|c| match c {
            'ä' | 'Ä' | 'á' | 'à' | 'â' | 'å' => 'A',
            'é' | 'è' | 'ê' | 'ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' => 'I',
            'ö' | 'Ö' | 'ó' | 'ò' | 'ô' | 'ø' => 'O',
            'ü' | 'Ü' | 'ú' | 'ù' | 'û' => 'U',
            'ß' => 'S',
            'ç' => 'C',
            'ñ' => 'N',
            c if c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | ':') => {
                c.to_ascii_uppercase()
            }
            _ => '-',
        })
        .collect()
}

pub(crate) fn ticker(text: &str, width: usize, ms: u64) -> &[u8] {
    let extra = text.len().saturating_sub(width);
    let offset = ((ms / 340) as usize % (extra + 8))
        .saturating_sub(4)
        .min(extra);
    &text.as_bytes()[offset..text.len().min(offset + width)]
}

#[cfg(test)]
mod tests {
    use crate::{
        Clock,
        Input::{Next, Previous, ValuePress, ValueTurn},
        Settings,
        Turn::Right,
    };

    const PLAYER: &str = "1|playing|16389|75|Title 2|Artist 2";
    const HAMBURG: &str = "1797977776|Hamburg|rainy|19|6|-2|100|64|22,sunny,6 1,sunny,6 4,sunny,6 7,sunny,6|2,sunny,6,-2 3,sunny,6,-2 4,sunny,6,-2 5,sunny,6,-2|08:08|18:44|-|-|";
    const BERLIN: &str = "1797977777|Berlin|cloudy|18|-|-|-|36|||08:08|18:44|-|-|FULL";

    #[test]
    fn player_controls_are_shared_and_the_alarm_volume_is_independent() {
        let mut clock = Clock::boot(Settings::default(), None);
        clock.input(ValuePress);
        assert!(clock.audio().is_some());
        assert!(clock.feed("player", PLAYER));
        assert!(clock.audio().is_none());
        clock.input(ValuePress);
        assert_eq!(clock.take_media_command().as_deref(), Some("1|pause"));
        let alarm_volume = clock.settings().volume.alarm;
        clock.input(ValueTurn(Right));
        assert_eq!(clock.take_media_command().as_deref(), Some("1|volume|80"));
        for _ in 0..4 {
            clock.input(Previous);
        }
        assert_eq!(clock.label(), "Music");
        for _ in 0..2 {
            clock.input(ValueTurn(Right));
        }
        assert!(clock.take_media_command().is_none());
        clock.tick(None, 200);
        assert_eq!(clock.take_media_command().as_deref(), Some("1|volume|90"));
        assert_eq!(clock.settings().volume.alarm, alarm_volume);
        clock.input(ValuePress);
        assert!(clock.feed("player", "0|paused|16389|25|Title 1|Artist 1"));
        assert!(clock.take_media_command().is_none());
        clock.input(ValuePress);
        assert_eq!(clock.take_media_command().as_deref(), Some("0|play"));
        clock.input(Previous);
        assert!(clock.take_media_command().is_none());
    }

    #[test]
    fn unsupported_actions_expiry_and_disconnect_cannot_replay_commands() {
        let mut clock = Clock::boot(Settings::default(), None);
        assert!(clock.feed("player", "1|playing|0|75|ØÄÜ✨ö|MMMMMMMMMM"));
        assert!(!clock.feed("player", "1|playing|1|101|title|artist"));
        clock.input(ValuePress);
        clock.input(ValueTurn(Right));
        assert!(clock.take_media_command().is_none());
        let _ = clock.render();
        assert!(clock.feed("player", PLAYER));
        clock.input(ValuePress);
        clock.tick(None, 135_000);
        assert!(clock.take_media_command().is_none());
        assert!(clock.feed("player", PLAYER));
        clock.input(ValueTurn(Right));
        clock.media_disconnected();
        clock.input(ValuePress);
        assert!(clock.take_media_command().is_none());
        assert!(clock.audio().is_none());
        assert!(clock.feed("player", PLAYER));
        assert!(clock.take_media_command().is_none());
    }

    #[test]
    fn forecast_swaps_atomically_and_handles_unavailable_fields() {
        let mut clock = Clock::boot(Settings::default(), None);
        clock.input(Next);
        clock.input(Next);
        clock.media_disconnected();
        let offline = clock.render();
        assert!(clock.feed("weather", HAMBURG));
        let full = clock.render();
        assert!(full != offline);
        assert!(!clock.feed("weather", &HAMBURG.replace("|100|", "|101|")));
        assert!(!clock.feed("weather", &HAMBURG.replace("08:08", "24:00")));
        assert!(!clock.feed("weather", &HAMBURG.replace("22,sunny", "24,sunny")));
        assert!(!clock.feed("weather", &HAMBURG.replace("2,sunny,6,-2", "7,sunny,6,-2")));
        assert!(!clock.feed("weather", &HAMBURG.replace("Hamburg", &"M".repeat(1024))));
        assert!(clock.render() == full);
        for sample in [
            &HAMBURG
                .replace("Hamburg", "MMMMMMMMMM")
                .replace(",6,-2", ",-98,-99"),
            BERLIN,
        ] {
            assert!(clock.feed("weather", sample));
            for _ in 0..4 {
                let _ = clock.render();
                clock.input(ValuePress);
            }
        }
        let berlin = clock.render();
        assert!(berlin != full);
        assert!(!clock.feed("weather", HAMBURG));
        assert!(clock.render() == berlin);
        clock.tick(None, 35 * 60_000);
        assert!(clock.render() != berlin);
        assert_eq!(clock.label(), "Weather · Offline");
    }
}
