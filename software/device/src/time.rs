//! Local time in central Europe. EU transitions occur at 01:00 UTC on the last Sunday.
use chrono::{DateTime, Datelike, NaiveDateTime, TimeDelta, Timelike};

pub fn local(utc: i64) -> Option<NaiveDateTime> {
    let t = DateTime::from_timestamp(utc, 0)?.naive_utc();
    let after_transition = t.day() >= 25 + t.weekday().num_days_from_sunday()
        && (t.weekday().num_days_from_sunday() != 0 || t.hour() >= 1);
    let summer = match t.month() {
        3 => after_transition,
        4..=9 => true,
        10 => !after_transition,
        _ => false,
    };
    t.checked_add_signed(TimeDelta::hours(if summer { 2 } else { 1 }))
}

pub fn parse_reply(packet: &[u8; 48], nonce: [u8; 8]) -> Option<i64> {
    if packet[24..32] != nonce
        || packet[0] >> 6 == 3
        || !matches!(packet[0] & 0x3f, 0x1c | 0x24)
        || !(1..=15).contains(&packet[1])
        || packet[40..48] == [0; 8]
    {
        return None;
    }
    let seconds = u32::from_be_bytes(packet[40..44].try_into().ok()?);
    // Convert the 1900 epoch to Unix, including the 2036 NTP rollover.
    Some(i64::from(seconds.wrapping_sub(2_208_988_800)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ntp_checks_the_request_and_handles_the_2036_rollover() {
        let nonce = [3; 8];
        let mut reply = [0; 48];
        reply[0] = 0x24;
        reply[1] = 2;
        reply[24..32].copy_from_slice(&nonce);
        for unix in [1_800_000_000u32, 2_100_000_000] {
            reply[40..44].copy_from_slice(&unix.wrapping_add(2_208_988_800).to_be_bytes());
            assert_eq!(parse_reply(&reply, nonce), Some(i64::from(unix)));
        }
        assert_eq!(parse_reply(&reply, [0; 8]), None);
        reply[0] |= 0xc0; // unsynchronized server
        assert_eq!(parse_reply(&reply, nonce), None);
        reply[0] = 0x24;
        reply[1] = 0; // server declined the request
        assert_eq!(parse_reply(&reply, nonce), None);
    }

    #[test]
    fn daylight_saving_transitions() {
        for (month, day, before, after) in [(3, 29, 1, 3), (10, 25, 2, 2)] {
            let switch = chrono::NaiveDate::from_ymd_opt(2026, month, day)
                .unwrap()
                .and_hms_opt(1, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp();
            assert_eq!(local(switch - 1).unwrap().hour(), before);
            assert_eq!(local(switch).unwrap().hour(), after);
        }
    }
}
