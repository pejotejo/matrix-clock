//! Append to two alternating flash sectors. A torn write fails the checksum,
//! leaving the last complete record in this or the previous sector.
use clock::{LegacySettings, Settings};

const SECTOR: u32 = 4096;
const SIZE: usize = 128;
const CRC: usize = SIZE - 4;
pub type Record = [u8; SIZE];

fn encode(sequence: u32, settings: &Settings) -> Record {
    let mut record = [0; SIZE];
    record[..4].copy_from_slice(b"CLK2");
    record[4..8].copy_from_slice(&sequence.to_le_bytes());
    postcard::to_slice(settings, &mut record[8..CRC]).expect("settings fit in one record");
    let crc = crc32fast::hash(&record[..CRC]);
    record[CRC..].copy_from_slice(&crc.to_le_bytes());
    record
}

fn decode(record: &[u8]) -> Option<(u32, Settings)> {
    let crc = record.len() - 4;
    if crc32fast::hash(&record[..crc]).to_le_bytes() != record[crc..] {
        return None;
    }
    let seq = u32::from_le_bytes(record[4..8].try_into().ok()?);
    let data = &record[8..crc];
    let settings = match (&record[..4], record.len()) {
        (b"CLK2", SIZE) => postcard::from_bytes::<Settings>(data).ok()?,
        (b"CLK1", 64) => postcard::from_bytes::<LegacySettings>(data).ok()?.into(),
        _ => return None,
    };
    settings.valid().then_some((seq, settings))
}

// A new record spans two old slots. Always append on a new-record boundary.
fn latest(record: &Record) -> Option<(u32, Settings)> {
    if record.starts_with(b"CLK2") {
        decode(record)
    } else {
        record
            .as_chunks::<64>()
            .0
            .iter()
            .filter_map(|slot| decode(slot))
            .max_by_key(|(seq, _)| *seq)
    }
}

pub struct Journal {
    seq: u32,
    next: u32,
    pub saved: Settings,
}

impl Journal {
    pub fn load<E>(mut read: impl FnMut(u32, &mut Record) -> Result<(), E>) -> Result<Self, E> {
        let mut current = Self {
            seq: 0,
            next: 0,
            saved: Settings::default(),
        };
        let mut record = [0; SIZE];
        for offset in (0..2 * SECTOR).step_by(SIZE) {
            read(offset, &mut record)?;
            if let Some((seq, saved)) = latest(&record)
                && seq > current.seq
            {
                current = Self {
                    seq,
                    saved,
                    next: offset + SIZE as u32,
                };
            }
        }
        // Never try to program an incompletely written record again.
        while !current.next.is_multiple_of(SECTOR) {
            read(current.next, &mut record)?;
            if record == [0xff; SIZE] {
                break;
            }
            current.next += SIZE as u32;
        }
        current.next %= 2 * SECTOR;
        Ok(current)
    }

    pub fn save<E>(
        &mut self,
        settings: &Settings,
        write: impl FnOnce(u32, bool, &Record) -> Result<(), E>,
    ) -> Result<(), E> {
        let seq = self.seq + 1;
        write(
            self.next,
            self.next.is_multiple_of(SECTOR),
            &encode(seq, settings),
        )?;
        self.saved.clone_from(settings);
        self.seq = seq;
        self.next = (self.next + SIZE as u32) % (2 * SECTOR);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_zero_padded_records_keep_their_alarms_and_default_to_classic() {
        use clock::{Clock, Face, Sound, home_assistant::State};

        const CRC: usize = 60;
        let mut record = [0; 64];
        record[..4].copy_from_slice(b"CLK1");
        record[4..8].copy_from_slice(&12u32.to_le_bytes());
        // Original postcard layout ends with brightness, volume and no dismissal.
        record[8..20].copy_from_slice(&[6, 45, 1, 8, 30, 0, 9, 0, 1, 7, 3, 0]);
        let crc = crc32fast::hash(&record[..CRC]);
        record[CRC..].copy_from_slice(&crc.to_le_bytes());
        let (seq, saved) = decode(&record).unwrap();
        assert_eq!(seq, 12);
        let state = State::from(&Clock::boot(saved, None));
        let mut expected = [(6, 45, true), (8, 30, false), (9, 0, true)].into_iter();
        for a in &state.alarms {
            assert_eq!(expected.next(), Some((a.hour, a.minute, a.enabled)));
            assert_eq!(a.sound, Sound::Classic);
        }
        assert!(expected.next().is_none());
        assert_eq!(
            (state.brightness, state.volume, state.alarm_volume),
            (7, 3, 3)
        );
        assert_eq!(state.face, Face::Classic);
        assert!(!state.animations_muted);
        assert_eq!(state.contrast, 5);
        assert_eq!(state.snooze_minutes, 9);
        let mut pair = [0xff; SIZE];
        pair[..64].copy_from_slice(&record);
        record[4..8].copy_from_slice(&13u32.to_le_bytes());
        record[21..24].copy_from_slice(&[1, 2, 3]);
        let crc = crc32fast::hash(&record[..CRC]);
        record[CRC..].copy_from_slice(&crc.to_le_bytes());
        pair[64..].copy_from_slice(&record);
        let journal = Journal::load(|at, bytes| {
            *bytes = if at == 0 { pair } else { [0xff; SIZE] };
            Ok::<_, ()>(())
        })
        .unwrap();
        assert_eq!((journal.seq, journal.next), (13, 128));
        let state = State::from(&Clock::boot(journal.saved, None));
        assert_eq!(state.alarms[2].sound, Sound::Chimes);
        for (index, expected) in [(5, Face::Aurora), (6, Face::Lagoon), (9, Face::Prism)] {
            record[20] = index;
            let crc = crc32fast::hash(&record[..CRC]);
            record[CRC..].copy_from_slice(&crc.to_le_bytes());
            let (_, saved) = decode(&record).unwrap();
            assert_eq!(State::from(&Clock::boot(saved, None)).face, expected);
        }
    }

    #[test]
    fn shared_volume_migrates_once_then_both_levels_survive_reboot() {
        use clock::{Clock, home_assistant::State};

        let mut record = encode(1, &Settings::default());
        // Three five-byte alarms plus the count and brightness precede volume.
        record[8 + 1 + 3 * 5 + 1] = 7;
        let crc = crc32fast::hash(&record[..CRC]);
        record[CRC..].copy_from_slice(&crc.to_le_bytes());
        let mut clock = Clock::boot(decode(&record).unwrap().1, None);
        let state = State::from(&clock);
        assert_eq!((state.volume, state.alarm_volume), (7, 7));
        assert!(clock.control("volume", "1"));
        assert!(clock.control("alarm_volume", "10"));
        let saved = encode(2, clock.settings());
        let state = State::from(&Clock::boot(decode(&saved).unwrap().1, None));
        assert_eq!((state.volume, state.alarm_volume), (1, 10));
    }

    #[test]
    fn saved_alarm_flags_are_compatible_and_independent() {
        let mut base = encode(5, &Settings::default());
        // The enabled byte of the first alarm follows count, hour and minute.
        base[11] = 1;
        let crc = crc32fast::hash(&base[..CRC]);
        base[CRC..].copy_from_slice(&crc.to_le_bytes());
        let mut clock = clock::Clock::boot(decode(&base).unwrap().1, None);
        assert!(clock.slot(0).unwrap().enabled);
        assert!(!clock.slot(0).unwrap().puzzle);
        assert!(clock.control("alarm1_puzzle", "ON"));
        assert!(clock.control("alarm2_puzzle", "ON"));
        let saved = encode(6, clock.settings());
        let restored = clock::Clock::boot(decode(&saved).unwrap().1, None);
        assert!(restored.slot(0).unwrap().puzzle && restored.slot(0).unwrap().enabled);
        assert!(restored.slot(1).unwrap().puzzle && !restored.slot(1).unwrap().enabled);
        assert!(!restored.slot(2).unwrap().puzzle);
    }

    #[test]
    fn full_alarm_list_with_pending_snoozes_round_trips() {
        use chrono::NaiveDate;
        use clock::{
            Clock,
            Input::*,
            MAX_ALARMS,
            Turn::{Left, Right},
        };
        let mut clock = Clock::boot(Settings::default(), None);
        clock.input(Next);
        let plus = ValueTurn(Right);
        for _ in 0..3 {
            for event in [ValuePress, ValueTurn(Left), ValuePress, plus, ValuePress] {
                clock.input(event);
            }
        }
        // Add alarms a minute apart so they can all be snoozed together.
        for minute in 0..MAX_ALARMS {
            clock.input(ValuePress);
            clock.input(ValuePress);
            for _ in 0..minute {
                clock.input(plus);
            }
            clock.input(ValuePress);
            clock.input(Back);
            clock.input(plus);
        }
        let date = NaiveDate::from_ymd_opt(260000, 1, 1).unwrap();
        for minute in 0..MAX_ALARMS {
            clock.tick(
                date.and_hms_opt(7, minute as u32, 0),
                minute as u64 * 60_000,
            );
            assert!(clock.ringing());
            clock.input(Back);
        }
        let (_, restored) = decode(&encode(12, clock.settings())).unwrap();
        assert!(&restored == clock.settings());
        let mut reboot = Clock::boot(restored, date.and_hms_opt(7, 9, 0));
        for minute in 0..MAX_ALARMS {
            reboot.tick(None, minute as u64 * 60_000);
            assert!(reboot.ringing());
            reboot.input(ValuePress);
        }
    }

    #[test]
    fn live_visibility_preserves_brightness_and_old_page_bits() {
        use clock::{Clock, home_assistant::PAGE_SWITCHES};
        let mut clock = Clock::boot(Settings::default(), None);
        assert!(clock.control("show_settings", "OFF"));
        assert!(clock.control("mute", "ON"));
        for (index, key) in PAGE_SWITCHES.iter().enumerate() {
            assert!(clock.control(key, "OFF"));
            assert!(clock.control("brightness", "10"));
            let (_, restored) = decode(&encode(1, clock.settings())).unwrap();
            clock = Clock::boot(restored, None);
            assert_eq!(clock.brightness(), 10);
            assert!(clock::home_assistant::State::from(&clock).animations_muted);
            for i in 0..PAGE_SWITCHES.len() {
                assert_eq!(clock.settings().page_visible(i), i != index && i != 7);
            }
            assert!(clock.control(key, "ON"));
        }
    }

    #[test]
    fn visibility_and_mute_round_trip_without_changing_alarm_records() {
        let mut clock = clock::Clock::boot(Settings::default(), None);
        for key in ["show_time", "show_settings", "show_weather"] {
            assert!(clock.control(key, "OFF"));
        }
        assert!(clock.control("mute", "ON"));
        let (_, restored) = decode(&encode(1, clock.settings())).unwrap();
        assert!(&restored == clock.settings());
        let clock = clock::Clock::boot(restored, None);
        assert_eq!(clock.page(), "Alarms");
        assert!(clock::home_assistant::State::from(&clock).animations_muted);
    }

    #[test]
    fn torn_write_after_sector_rollover_preserves_previous_record() {
        let mut bytes = [[0xff; SIZE]; 64];
        let restore = |bytes: &[Record; 64]| {
            Journal::load(|at, record| {
                *record = bytes[at as usize / SIZE];
                Ok::<_, ()>(())
            })
            .unwrap()
        };
        let mut journal = restore(&bytes);
        for _ in 0..64 {
            journal
                .save(&Settings::default(), |at, erase, record| {
                    let i = at as usize / SIZE;
                    if erase {
                        bytes[i..i + 32].fill([0xff; SIZE]);
                    }
                    bytes[i] = *record;
                    Ok::<_, ()>(())
                })
                .unwrap();
        }
        assert_eq!(journal.next, 0);
        bytes[..32].fill([0xff; SIZE]);
        bytes[0][..18].copy_from_slice(&encode(65, &Settings::default())[..18]);
        let boot = restore(&bytes);
        assert_eq!(boot.seq, 64);
        assert_eq!(boot.next, 0); // safe to erase the inactive sector again
    }
}
