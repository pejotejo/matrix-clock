use crate::{Face, Sound};
use heapless::Vec;
use serde::{Deserialize, Serialize};

// Eight alarms with long snooze timestamps still fit one 128-byte flash record.
pub const MAX_ALARMS: usize = 8;
pub type Alarms = Vec<Alarm, MAX_ALARMS>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alarm {
    pub hour: u8,
    pub minute: u8,
    pub enabled: bool,
    pub sound: Sound,
    #[serde(default)]
    pub puzzle: bool,
    pub(crate) snoozed_until: Option<i64>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(with = "alarm_list")]
    pub(crate) alarms: Alarms,
    // The full journal has no spare byte. Bit 6 hides Live, preserving the
    // Settings visibility bit in the older flags byte.
    #[serde(alias = "brightness")]
    pub(crate) brightness_flags: u8,
    #[serde(with = "volume_record")]
    pub(crate) volume: Volumes,
    pub(crate) dismissed_minute: Option<i64>,
    pub(crate) face: Face,
    // The old postcard boolean occupies exactly one byte. Preserve its low
    // bit for mute and use the other seven for page visibility.
    #[serde(alias = "animations_muted", deserialize_with = "read_flags")]
    pub(crate) flags: u8,
    pub(crate) contrast_offset: i8,
    pub(crate) snooze_offset: i8,
    // Zero is the compact 1..=len order used by all previous flash records.
    #[serde(default)]
    pub(crate) alarm_mask: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Volumes {
    pub artwork: u8,
    pub alarm: u8,
}

impl Volumes {
    fn shared(level: u8) -> Self {
        Self {
            artwork: level,
            alarm: level,
        }
    }
}

// A full journal record has no spare bytes. Keep artwork in the low nibble
// and use the previously empty high nibble for the alarm level.
mod volume_record {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(levels: &Volumes, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            levels.serialize(s)
        } else {
            s.serialize_u8(levels.artwork | (levels.alarm << 4))
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Volumes, D::Error> {
        if d.is_human_readable() {
            #[derive(Deserialize)]
            #[serde(untagged)]
            enum Value {
                Shared(u8),
                Separate(Volumes),
            }
            return Ok(match Value::deserialize(d)? {
                Value::Shared(level) => Volumes::shared(level),
                Value::Separate(levels) => levels,
            });
        }
        let byte = u8::deserialize(d)?;
        Ok(if byte >> 4 == 0 {
            Volumes::shared(byte)
        } else {
            Volumes {
                artwork: byte & 15,
                alarm: byte >> 4,
            }
        })
    }
}

// Keep simulator JSON readable and the flash record the same size. In postcard
// the enabled byte was 0 or 1. Bit 1 now carries the puzzle switch.
mod alarm_list {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};

    type Record = (u8, u8, u8, Sound, Option<i64>);

    pub fn serialize<S: Serializer>(alarms: &Alarms, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            return alarms.serialize(serializer);
        }
        serializer.collect_seq(alarms.iter().map(|a| {
            let flags = u8::from(a.enabled) | (u8::from(a.puzzle) << 1);
            (a.hour, a.minute, flags, a.sound, a.snoozed_until)
        }))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Alarms, D::Error> {
        if d.is_human_readable() {
            return Alarms::deserialize(d);
        }
        let records = Vec::<Record, MAX_ALARMS>::deserialize(d)?;
        records
            .into_iter()
            .map(|(hour, minute, flags, sound, snoozed_until)| {
                if flags > 3 {
                    return Err(D::Error::custom("invalid alarm flags"));
                }
                Ok(Alarm {
                    hour,
                    minute,
                    enabled: flags & 1 != 0,
                    puzzle: flags & 2 != 0,
                    sound,
                    snoozed_until,
                })
            })
            .collect()
    }
}

fn read_flags<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    if !d.is_human_readable() {
        return u8::deserialize(d);
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value {
        Old(bool),
        Flags(u8),
    }
    Ok(match Value::deserialize(d)? {
        Value::Old(muted) => u8::from(muted),
        Value::Flags(flags) => flags,
    })
}

fn default_contrast_offset() -> i8 {
    7 - 5 // Stored relative to the neutral contrast level.
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            alarms: (7..=9)
                .map(|hour| Alarm {
                    hour,
                    ..Alarm::default()
                })
                .collect(),
            brightness_flags: 6,
            volume: Volumes::shared(4),
            dismissed_minute: None,
            face: Face::Classic,
            flags: 0,
            contrast_offset: default_contrast_offset(),
            snooze_offset: 0,
            alarm_mask: 0,
        }
    }
}

impl Settings {
    const ALL_PAGES: u8 = ((1u16 << crate::navigation::PAGES.len()) - 1) as u8;
    const LIVE: u8 = 1 << 6;
    const SETTINGS: u8 = 1 << 7;

    pub(crate) fn brightness(&self) -> u8 {
        self.brightness_flags & !Self::LIVE
    }
    pub(crate) fn set_brightness(&mut self, level: u8) {
        self.brightness_flags = (self.brightness_flags & Self::LIVE) | level;
    }

    pub(crate) fn muted(&self) -> bool {
        self.flags & 1 != 0
    }
    pub(crate) fn set_muted(&mut self, muted: bool) {
        self.flags = (self.flags & !1) | u8::from(muted);
    }
    pub(crate) fn hidden_pages(&self) -> u8 {
        ((self.flags & !Self::SETTINGS) >> 1)
            | (self.brightness_flags & Self::LIVE)
            | (self.flags & Self::SETTINGS)
    }
    pub fn page_visible(&self, index: usize) -> bool {
        index < crate::navigation::PAGES.len() && self.hidden_pages() & (1 << index) == 0
    }

    pub(crate) fn set_visible(&mut self, index: usize, show: bool) -> Option<()> {
        let bit = 1 << index;
        let next = if show {
            self.hidden_pages() & !bit
        } else {
            self.hidden_pages() | bit
        };
        if next == Self::ALL_PAGES {
            return None;
        }
        self.flags = ((next & !Self::LIVE) << 1) | (next & Self::SETTINGS) | (self.flags & 1);
        self.brightness_flags = self.brightness() | (next & Self::LIVE);
        Some(())
    }

    pub(crate) fn alarm_rows(&self) -> usize {
        self.alarms.len() + usize::from(!self.alarms.is_full())
    }

    pub(crate) fn contrast(&self) -> u8 {
        (self.contrast_offset + 5) as u8
    }

    pub(crate) fn snooze_minutes(&self) -> u8 {
        (9 + self.snooze_offset) as u8
    }

    fn occupied(&self) -> u8 {
        if self.alarm_mask == 0 {
            ((1u16 << self.alarms.len()) - 1) as u8
        } else {
            self.alarm_mask
        }
    }

    pub(crate) fn alarm_index(&self, slot: usize) -> Option<usize> {
        if slot >= MAX_ALARMS || self.occupied() & (1 << slot) == 0 {
            return None;
        }
        Some((self.occupied() & ((1 << slot) - 1)).count_ones() as usize)
    }

    pub(crate) fn add_alarm(&mut self, alarm: Alarm) -> Option<usize> {
        let mask = self.occupied();
        if self.alarms.is_full() {
            return None;
        }
        let index = mask.trailing_ones() as usize;
        self.alarms.insert(index, alarm).ok()?;
        self.alarm_mask = mask | (1 << index);
        Some(index)
    }

    pub(crate) fn delete_alarm(&mut self, index: usize) {
        let slot = (0..MAX_ALARMS)
            .find(|&slot| self.alarm_index(slot) == Some(index))
            .unwrap();
        self.alarm_mask = self.occupied() & !(1 << slot);
        self.alarms.remove(index);
    }

    pub fn valid(&self) -> bool {
        if self.alarm_mask != 0 && self.alarm_mask.count_ones() as usize != self.alarms.len() {
            return false;
        }
        self.hidden_pages() < Self::ALL_PAGES
            && self.alarms.iter().all(|a| {
                a.hour < 24
                    && a.minute < 60
                    && a.snoozed_until
                        .is_none_or(|ts| chrono::DateTime::from_timestamp(ts, 0).is_some())
            })
            && (1..=10).contains(&self.brightness())
            && (1..=10).contains(&self.volume.artwork)
            && (1..=10).contains(&self.volume.alarm)
            && (-4..=5).contains(&self.contrast_offset)
            && (-8..=21).contains(&self.snooze_offset)
            && self.dismissed_minute.is_none_or(|m| {
                m.checked_mul(60)
                    .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                    .is_some()
            })
    }
}

// Read the original three-alarm layout from CLK1 flash and simulator JSON.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OldAlarm {
    hour: u8,
    minute: u8,
    enabled: bool,
}

#[derive(Deserialize)]
pub struct LegacySettings {
    alarms: [OldAlarm; 3],
    brightness: u8,
    volume: u8,
    dismissed_minute: Option<i64>,
    #[serde(default)]
    face: Face,
    #[serde(default)]
    sounds: [Sound; 3],
    #[serde(default)]
    animations_muted: bool,
    #[serde(default = "default_contrast_offset")]
    contrast_offset: i8,
    #[serde(default)]
    snooze_offset: i8,
    #[serde(default)]
    snoozed_until: [Option<i64>; 3],
}

impl From<LegacySettings> for Settings {
    fn from(old: LegacySettings) -> Self {
        Self {
            alarms: old
                .alarms
                .into_iter()
                .enumerate()
                .map(|(i, a)| Alarm {
                    hour: a.hour,
                    minute: a.minute,
                    enabled: a.enabled,
                    sound: old.sounds[i],
                    puzzle: false,
                    snoozed_until: old.snoozed_until[i],
                })
                .collect(),
            brightness_flags: old.brightness,
            volume: Volumes::shared(old.volume),
            dismissed_minute: old.dismissed_minute,
            face: old.face,
            flags: u8::from(old.animations_muted),
            contrast_offset: old.contrast_offset,
            snooze_offset: old.snooze_offset,
            alarm_mask: 0,
        }
    }
}
