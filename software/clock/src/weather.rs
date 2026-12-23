//! One immutable snapshot per city. HA sends Celsius, km/h and local event times.
use chrono::{Datelike, NaiveDate};
use heapless::{String, Vec, format};

use crate::{
    faces::digits,
    feeds::{display_text, ticker},
    matrix::{ACCENT, Matrix, WHITE, sprite},
};

const HEADINGS: [&[u8]; 4] = [b"TODAY", b"HOURLY", b"NEXT DAYS", b"SUN MOON"];
pub(crate) const PAGES: usize = HEADINGS.len();
const WARM: u32 = 0xffae41;
const COOL: u32 = 0x54caff;
const SUN: u32 = 0xffdb4d;
const DAYS: [&[u8]; 7] = [b"MO", b"TU", b"WE", b"TH", b"FR", b"SA", b"SU"];

#[derive(Clone, Copy)]
enum Sky {
    Clear,
    Mixed,
    Rain,
    Cloudy,
    Snow,
    Night,
    Unknown,
}

impl Sky {
    fn parse(value: &str) -> Self {
        match value {
            "sunny" => Self::Clear,
            "clear-night" => Self::Night,
            "partlycloudy" => Self::Mixed,
            "cloudy" | "fog" | "windy" | "windy-variant" => Self::Cloudy,
            "rainy" | "pouring" | "lightning" | "lightning-rainy" | "hail" => Self::Rain,
            "snowy" | "snowy-rainy" => Self::Snow,
            _ => Self::Unknown,
        }
    }

    fn draw(self, m: &mut Matrix, x: usize, y: usize, scale: usize) {
        let icon = match self {
            Self::Clear => [".1.1.1.", "..111..", "1111111", "..111..", ".1.1.1."],
            Self::Mixed => [".11....", "111.22.", ".112222", "..22222", ".333333"],
            Self::Rain => ["..222..", ".22222.", "2222222", ".3.3.3.", "3.3.3.."],
            Self::Cloudy => ["...22..", "..2222.", ".222222", "2222222", ".33333."],
            Self::Snow => [".3.3.3.", "..333..", "3322233", "..333..", ".3.3.3."],
            Self::Night => ["..22...", ".22..1.", ".22....", ".222..2", "..2222."],
            Self::Unknown => [".......", ".......", "..222..", ".......", "......."],
        };
        for (dy, row) in icon.iter().enumerate() {
            for (dx, pixel) in row.bytes().enumerate() {
                if pixel != b'.' {
                    m.rect(
                        x + dx * scale,
                        y + dy * scale,
                        scale,
                        scale,
                        [SUN, WHITE, COOL][(pixel - b'1') as usize],
                    );
                }
            }
        }
    }
}

struct Sample {
    index: u8,
    sky: Sky,
    high: Option<i8>,
    low: Option<i8>,
}

struct Forecast {
    timestamp: u64,
    city: String<32>,
    sky: Sky,
    current: Option<i8>,
    high: Option<i8>,
    low: Option<i8>,
    rain: Option<u16>,
    wind: Option<u16>,
    hours: Vec<Sample, 4>,
    days: Vec<Sample, 4>,
    events: [Option<[u8; 5]>; 4],
    phase: String<12>,
}

#[derive(Default)]
pub(crate) struct Weather {
    data: Option<Forecast>,
    received: u64,
    connected: bool,
    configured: bool,
}

fn temp(s: &str) -> Result<Option<i8>, ()> {
    if s == "-" {
        return Ok(None);
    }
    let value = s.parse().map_err(|_| ())?;
    if !(-99..=99).contains(&value) {
        return Err(());
    }
    Ok(Some(value))
}

fn reading(s: &str, max: u16) -> Result<Option<u16>, ()> {
    if s == "-" {
        return Ok(None);
    }
    let value = s.parse().map_err(|_| ())?;
    if value > max {
        return Err(());
    }
    Ok(Some(value))
}

fn samples(s: &str, daily: bool) -> Result<Vec<Sample, 4>, ()> {
    let mut result = Vec::new();
    for item in s.split_whitespace() {
        let mut fields = item.split(',');
        let index = fields.next().ok_or(())?.parse().map_err(|_| ())?;
        if index >= if daily { 7 } else { 24 } {
            return Err(());
        }
        let sky = Sky::parse(fields.next().ok_or(())?);
        let high = temp(fields.next().ok_or(())?)?;
        let low = if daily {
            temp(fields.next().ok_or(())?)?
        } else {
            None
        };
        if fields.next().is_some() {
            return Err(());
        }
        result
            .push(Sample {
                index,
                sky,
                high,
                low,
            })
            .map_err(|_| ())?;
    }
    Ok(result)
}

fn event(s: &str) -> Result<Option<[u8; 5]>, ()> {
    if s == "-" {
        return Ok(None);
    }
    let (h, m) = s.split_once(':').ok_or(())?;
    let h = h.parse().map_err(|_| ())?;
    let m = m.parse().map_err(|_| ())?;
    if h >= 24 || m >= 60 {
        return Err(());
    }
    Ok(Some(digits(h, m)))
}

impl Forecast {
    fn parse(payload: &str) -> Result<Self, ()> {
        let mut parts = payload.split('|');
        let mut part = || parts.next().ok_or(());
        let weather = Self {
            timestamp: part()?.parse().map_err(|_| ())?,
            city: display_text(part()?),
            sky: Sky::parse(part()?),
            current: temp(part()?)?,
            high: temp(part()?)?,
            low: temp(part()?)?,
            rain: reading(part()?, 100)?,
            wind: reading(part()?, 999)?,
            hours: samples(part()?, false)?,
            days: samples(part()?, true)?,
            events: [
                event(part()?)?,
                event(part()?)?,
                event(part()?)?,
                event(part()?)?,
            ],
            phase: display_text(part()?),
        };
        if parts.next().is_some() || weather.city.is_empty() || weather.timestamp == 0 {
            return Err(());
        }
        Ok(weather)
    }

    fn today(&self, m: &mut Matrix) {
        self.sky.draw(m, 4, 9, 2);
        let temp = number(self.current);
        m.text(1, 22, temp.as_bytes(), WHITE);
        m.small(19, 24, b"C", WHITE);
        m.rect(23, 8, 1, 23, 0x555555);
        arrow(m, 25, 9, true, WARM);
        m.small(32, 9, number(self.high).as_bytes(), WARM);
        arrow(m, 45, 9, false, COOL);
        m.small(52, 9, number(self.low).as_bytes(), COOL);
        sprite(
            m,
            25,
            16,
            &[
                "...1...", "..111..", ".11111.", "1111111", "1.1.1..", ".1.1.1.",
            ],
            &[0, COOL],
        );
        m.small(34, 17, number(self.rain).as_bytes(), WHITE);
        sprite(
            m,
            48,
            17,
            &["11..1", "11.1.", "..1..", ".1.11", "1..11"],
            &[0, WHITE],
        );
        sprite(
            m,
            25,
            25,
            &["...11..", "111.1..", "...1.11", "111111.", "....1.."],
            &[0, 0x58ffca],
        );
        m.small(34, 25, number(self.wind).as_bytes(), WHITE);
        m.small(46, 25, b"KM/H", 0x9fe5ce);
    }

    fn outlook(&self, m: &mut Matrix, daily: bool) {
        let items = if daily { &self.days } else { &self.hours };
        if items.is_empty() {
            m.small(16, 16, b"NO DATA", ACCENT);
        }
        for (i, sample) in items.iter().enumerate() {
            let x = i * 16;
            let index = sample.index;
            if daily {
                m.small(x + 3, 8, DAYS[usize::from(index)], WHITE);
                sample.sky.draw(m, x + 4, 14, 1);
                m.small(x + 2, 20, number(sample.high).as_bytes(), WARM);
                m.small(x + 2, 26, number(sample.low).as_bytes(), COOL);
            } else {
                m.small(
                    x + 2,
                    9,
                    &[b'0' + index / 10, b'0' + index % 10, b'H'],
                    COOL,
                );
                sample.sky.draw(m, x + 4, 17, 1);
                m.small(x + 2, 25, number(sample.high).as_bytes(), WHITE);
                m.rect(x + 14, 24, 2, 2, WHITE);
            }
        }
    }

    fn sun_moon(&self, m: &mut Matrix) {
        sprite(
            m,
            1,
            9,
            &[
                "....1....",
                ".1.....1.",
                "...111...",
                "..11111..",
                "1.11111.1",
                "..11111..",
                "...111...",
                ".1.....1.",
                "....1....",
            ],
            &[0, SUN],
        );
        sprite(
            m,
            1,
            21,
            &[
                "...111...",
                ".111.....",
                ".111...2.",
                "1111.....",
                "1111.....",
                "11111...1",
                ".1111111.",
                "..11111.",
                "...111...",
            ],
            &[0, 0xb7bdff, WHITE],
        );
        for (i, pair) in self.events.as_chunks::<2>().0.iter().enumerate() {
            let y = 11 + i * 12;
            if i == 1 && pair.iter().all(Option::is_none) && !self.phase.is_empty() {
                m.small(12, y, ticker(&self.phase, 8, 0), WHITE);
                continue;
            }
            arrow(m, 12, y, true, WARM);
            m.small(18, y, pair[0].as_ref().unwrap_or(b"--:--"), WHITE);
            arrow(m, 39, y, false, COOL);
            m.small(45, y, pair[1].as_ref().unwrap_or(b"--:--"), WHITE);
        }
    }
}

impl Weather {
    pub fn disconnect(&mut self) {
        self.configured = true;
        self.connected = false;
    }

    pub fn update(&mut self, payload: &str, ms: u64) -> bool {
        if payload == "offline" {
            self.disconnect();
            self.data = None;
            return true;
        }
        let Ok(next) = Forecast::parse(payload) else {
            return false;
        };
        if self
            .data
            .as_ref()
            .is_some_and(|old| next.timestamp < old.timestamp)
        {
            return false;
        }
        self.data = Some(next);
        self.received = ms;
        self.connected = true;
        self.configured = true;
        true
    }

    fn fresh(&self, ms: u64) -> bool {
        self.connected && ms.saturating_sub(self.received) < 35 * 60_000
    }

    pub fn label(&self, ms: u64) -> &'static str {
        if !self.configured {
            "Weather · Demo"
        } else if self.fresh(ms) {
            "Weather"
        } else {
            "Weather · Offline"
        }
    }

    pub fn draw(&self, ms: u64, m: &mut Matrix, date: NaiveDate, page: usize) {
        m.small(1, 1, HEADINGS[page], WHITE);
        let demo;
        let data = if let Some(data) = &self.data {
            if !self.fresh(ms) {
                m.small(48, 1, b"OLD", ACCENT);
            } else if page == 3 {
                m.small(44, 1, b"HOME", COOL);
            } else {
                let width = if page == 2 { 4 } else { 6 };
                m.small(64 - width * 6, 1, ticker(&data.city, width, ms), COOL);
            }
            data
        } else if !self.configured {
            m.small(46, 1, b"DEMO", ACCENT);
            demo = demo_data(date);
            &demo
        } else {
            m.small(17, 16, b"OFFLINE", ACCENT);
            return;
        };
        match page {
            0 => data.today(m),
            1 => data.outlook(m, false),
            2 => data.outlook(m, true),
            _ => data.sun_moon(m),
        }
    }
}

fn demo_data(date: NaiveDate) -> Forecast {
    let mut sample = Forecast::parse("1|Demo|partlycloudy|14|17|8|35|12|6,cloudy,8 10,partlycloudy,14 14,sunny,17 18,rainy,12|0,rainy,12,7 1,cloudy,13,8 2,sunny,17,9 3,partlycloudy,16,9|07:12|18:48|15:26|05:32|").unwrap();
    for day in &mut sample.days {
        day.index = (day.index + date.weekday().num_days_from_monday() as u8 + 1) % 7;
    }
    sample
}

fn number(value: Option<impl core::fmt::Display>) -> String<3> {
    value
        .and_then(|n| format!("{n}").ok())
        .unwrap_or_else(|| String::try_from("-").unwrap())
}

fn arrow(m: &mut Matrix, x: usize, y: usize, up: bool, color: u32) {
    m.rect(x + 2, y, 1, 5, color);
    for i in 0..3 {
        m.rect(
            x + 2 - i,
            if up { y + i } else { y + 4 - i },
            2 * i + 1,
            1,
            color,
        );
    }
}
