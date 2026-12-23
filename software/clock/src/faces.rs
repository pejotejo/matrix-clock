use chrono::{NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::matrix::{ACCENT, MUTED, Matrix, WHITE};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Face {
    #[default]
    Classic,
    Split,
    Orbit,
    Sunset,
    Aurora,
    // Keep postcard slot 5 so existing Lagoon through Prism saves keep their face.
    #[doc(hidden)]
    #[serde(rename = "Jewel")]
    Retired,
    Lagoon,
    Neon,
    Hamburg,
    Prism,
    Minimal,
    Upload(u32),
}

impl Face {
    pub(crate) const ALL: [Self; 10] = [
        Self::Classic,
        Self::Split,
        Self::Orbit,
        Self::Sunset,
        Self::Aurora,
        Self::Lagoon,
        Self::Neon,
        Self::Hamburg,
        Self::Prism,
        Self::Minimal,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Split => "Split",
            Self::Orbit => "Orbit",
            Self::Sunset => "Sunset",
            Self::Aurora | Self::Retired => "Aurora",
            Self::Lagoon => "Lagoon",
            Self::Neon => "Neon",
            Self::Hamburg => "Hamburg",
            Self::Prism => "Prism",
            Self::Minimal => "Minimal",
            Self::Upload(_) => "Custom",
        }
    }

    pub(crate) fn draw(self, m: &mut Matrix, now: NaiveDateTime, alarm: Option<(u8, u8)>) {
        let hm = (now.hour() as u8, now.minute() as u8);
        let second = now.second() as usize;
        match self {
            Self::Classic => {
                if let Some((h, min)) = alarm {
                    m.bell(13, ACCENT);
                    m.text(22, 3, &digits(h, min), ACCENT);
                }
                m.time(Some(hm), if alarm.is_some() { 11 } else { 8 }, WHITE);
                for i in 0..60 {
                    m.0[31][i + 2] = match i.cmp(&second) {
                        core::cmp::Ordering::Less => 0x737373,
                        core::cmp::Ordering::Equal => ACCENT,
                        core::cmp::Ordering::Greater => 0,
                    };
                    if i.is_multiple_of(5) {
                        m.0[30][i + 2] = 0x444444;
                    }
                }
            }
            Self::Split => {
                // A black split-flap dial with red corners and a central hinge.
                for x in [0, 34] {
                    for side in [x, x + 29] {
                        for y in [6, 19] {
                            m.rect(side, y, 1, 4, ACCENT);
                        }
                    }
                    for y in [6, 22] {
                        m.rect(x, y, 3, 1, ACCENT);
                        m.rect(x + 27, y, 3, 1, ACCENT);
                    }
                }
                m.time(Some(hm), 7, WHITE);
                m.rect(4, 13, 56, 1, 0);
                for i in 0..12 {
                    m.rect(
                        3 + i * 5,
                        30,
                        3,
                        2,
                        if i <= second / 5 { ACCENT } else { 0x505050 },
                    );
                }
                if alarm.is_some() {
                    m.rect(29, 3, 6, 2, ACCENT);
                }
            }
            Self::Orbit => {
                for i in 0..60 {
                    let (x, y) = dial(i, 12);
                    m.0[y][x] = if i % 5 == 0 { WHITE } else { 0x383838 };
                }
                for (index, radius, color) in [
                    ((hm.0 as usize % 12) * 5 + hm.1 as usize / 12, 7, ACCENT),
                    (hm.1 as usize, 10, WHITE),
                ] {
                    for r in 1..=radius {
                        let (x, y) = dial(index, r);
                        m.0[y][x] = color;
                    }
                }
                let (x, y) = dial(second, 12);
                m.0[y][x] = ACCENT;
                m.rect(15, 15, 2, 2, WHITE);
                m.text(32, 8, &digits(hm.0, hm.1), WHITE);
                if let Some((h, min)) = alarm {
                    m.small(37, 20, &digits(h, min), ACCENT);
                } else {
                    m.small(43, 20, &digits(0, second as u8)[3..], MUTED);
                }
            }
            Self::Sunset => {
                for (y, width) in [5, 9, 13, 15, 17, 17, 19, 19, 19, 19]
                    .into_iter()
                    .enumerate()
                {
                    let color = [0xffaaaa, 0xff7777, ACCENT, 0xe82b2b, 0xb51e1e][y / 2];
                    if y != 5 && y != 8 {
                        m.rect(32 - width / 2, 18 + y, width, 1, color);
                    }
                }
                for x in 0..64usize {
                    let ridge = (x.abs_diff(32) / 4 + ((x + 5) % 13).abs_diff(6) / 2).min(9);
                    m.rect(x, 27 - ridge, 1, ridge + 1, 0x713559);
                    let edge = (x.abs_diff(32) / 6 + x.abs_diff(14) % 5).min(8);
                    m.rect(x, 29 - edge, 1, edge + 3, 0x29184e);
                }
                for y in 0..4 {
                    let x = 25 + (second + y * 3) % 6;
                    m.rect(x, 28 + y, 10 - y * 2, 1, 0xff4040);
                }
                m.time(Some(hm), 3, WHITE);
            }
            Self::Aurora | Self::Retired => aurora(m, hm, second),
            Self::Lagoon => lagoon(m, hm, second),
            Self::Neon => neon(m, hm, second),
            Self::Hamburg => {
                crate::coast::skyline(m, 29);
                crate::coast::elbe(m, 29, second);
                compact_time(m, hm, 3, 0xfff1cc, 0xff6a45);
            }
            Self::Prism => prism(m, hm, second),
            Self::Minimal | Self::Upload(_) => m.time(Some(hm), 9, WHITE),
        }
        if alarm.is_some()
            && !matches!(
                self,
                Self::Classic | Self::Split | Self::Orbit | Self::Minimal
            )
        {
            m.rect(1, 1, 3, 3, ACCENT);
        }
    }
}

// Shorten the two straight strokes to fit two rows of digits or a landscape
// while keeping time digits three pixels from every edge.
fn compact_digit(m: &mut Matrix, x: usize, mut y: usize, digit: u8, ink: u32) {
    for (row, height) in crate::matrix::glyph(digit)
        .into_iter()
        .zip([2, 1, 2, 2, 2, 1, 2])
    {
        for col in 0..5 {
            if row & (16 >> col) != 0 {
                m.rect(x + 2 * col, y, 2, height, ink);
            }
        }
        y += height;
    }
}

fn compact_time(m: &mut Matrix, hm: (u8, u8), y: usize, ink: u32, colon: u32) {
    let [h1, h2, _, m1, m2] = digits(hm.0, hm.1);
    for (x, d) in [(9, h1), (20, h2), (34, m1), (45, m2)] {
        compact_digit(m, x, y, d, ink);
    }
    for dy in [2, 8] {
        m.rect(31, y + dy, 2, 2, colon);
    }
}

fn aurora(m: &mut Matrix, hm: (u8, u8), second: usize) {
    // A ribbon of northern lights behind a dark spruce forest.
    m.time(Some(hm), 4, WHITE);
    for x in 0..64 {
        let phase = (x + second) % 60;
        let y = 19 + (phase.abs_diff(30) / 6) + ((x + 2 * second) % 20).abs_diff(10) / 4;
        for (dy, ink) in [0x5640d4, 0x278eff, 0x28ffd3, 0x6fff93, 0x1aba9e, 0x116c89]
            .into_iter()
            .enumerate()
        {
            m.0[y + dy][x] = ink;
        }
        m.rect(x, y + 6, 1, 26 - y, 0x363486);
        for row in 4..18 {
            if m.0[row][x] != 0 {
                m.0[row][x] = [0xffffff, 0xb8fff7, 0x61ffdc, 0x43caff][(row - 4) / 4];
            }
        }
    }
    for (x, height) in [
        (3, 12),
        (9, 7),
        (15, 9),
        (24, 5),
        (34, 6),
        (42, 9),
        (48, 6),
        (55, 10),
        (60, 14),
    ] {
        for row in 0..height {
            let w = (row + 1) / 4;
            m.rect(x - w, 32 - height + row, 2 * w + 1, 1, 0);
        }
    }
}

fn lagoon(m: &mut Matrix, hm: (u8, u8), second: usize) {
    // A palm silhouette and a low sun over the sea.
    for (i, width) in [5, 9, 11, 13, 13, 13, 13, 13, 13, 13]
        .into_iter()
        .enumerate()
    {
        m.rect(
            21 - width / 2,
            10 + i,
            width,
            1,
            [0xffed86, 0xffae51, 0xff6a69, 0xe75187][i / 3],
        );
    }
    for y in 20..32 {
        m.rect(
            0,
            y,
            64,
            1,
            [0x1094b3, 0x086590, 0x154272, 0x162f5a][(y - 20) / 3],
        );
        let drift = (second + y * 7) % 10;
        if y % 2 == 0 {
            m.rect(14 + drift, y, 7, 1, 0xff9f58);
            m.rect(35 + drift, y, 6, 1, 0x52d3de);
            m.rect(52 + drift, y, 3, 1, 0x52d3de);
        }
    }
    for y in 0..3 {
        m.rect(0, 21 + y, 14 + y * 2, 1, 0x302147);
    }
    for y in 0..12 {
        m.rect(10 - y * y / 22, 10 + y, 2, 1, 0x643451);
    }
    for (y, row) in [0x0308, 0x019c, 0x38b3, 0x0ff0, 0x016e, 0x0613, 0x0801]
        .into_iter()
        .enumerate()
    {
        for x in 0..14 {
            if row & (1 << (13 - x)) != 0 {
                m.0[6 + y][4 + x] = if y < 4 { 0x5fe595 } else { 0x20ae86 };
            }
        }
    }
    for (x, y) in [(23, 4), (30, 3), (36, 5)] {
        let wings = y + second % 2;
        m.0[wings][x - 1] = 0xff91b2;
        m.0[y + 1][x] = 0xff91b2;
        m.0[wings][x + 1] = 0xff91b2;
    }
    m.text(32, 9, &digits(hm.0, hm.1), 0xffcf9a);
}

fn neon(m: &mut Matrix, hm: (u8, u8), second: usize) {
    // A cyan highlight and a magenta drop shadow over a spectrum display.
    m.time(Some(hm), 9, 0xe42dba);
    m.time(Some(hm), 7, 0x46efff);
    for column in 0..16 {
        let bars = 1 + ((second + column * 7) % 10).abs_diff(5) * 2 / 3;
        for (step, color) in [0x7742df, 0xd839ed, 0xff528f, 0xff9d55]
            .into_iter()
            .take(bars)
            .enumerate()
        {
            m.rect(
                4 * column + usize::from(column >= 8),
                31 - step * 2,
                3,
                1,
                color,
            );
        }
    }
}

// Each ring sweeps clockwise from twelve to its matching time value.
fn prism(m: &mut Matrix, (hour, minute): (u8, u8), second: usize) {
    let aqua = 0x40ffcf;
    let cream = 0xffefd4;
    for (number, y, ink) in [(hour, 3, aqua), (minute, 17, cream)] {
        for (x, digit) in [(7, number / 10), (19, number % 10)] {
            compact_digit(m, x, y, b'0' + digit, ink);
        }
    }
    let hour_tick = usize::from(hour % 12) * 5 + usize::from(minute / 12);
    // Twice-pixel coordinates put the centre between rows 15 and 16.
    for (diameter, tick, ink, track) in [
        (29, second, 0xff405d, 0x822746),
        (19, hour_tick, aqua, 0x115e63),
        (9, usize::from(minute), cream, 0x665549),
    ] {
        let (x, y) = dial(tick, 14);
        let (dx, dy) = (x as i32 - 16, y as i32 - 16);
        let band = (diameter - 2) * (diameter - 2)..(diameter + 2) * (diameter + 2);
        for row in 0..32 {
            for col in 31..63 {
                let (x, y) = (2 * col - 93, 2 * row - 31);
                if band.contains(&(x * x + y * y)) {
                    let before_hand = x * dy >= y * dx;
                    let first_half = x > 0;
                    let lit = if tick < 30 {
                        first_half && before_hand
                    } else {
                        first_half || before_hand
                    };
                    m.0[row as usize][col as usize] = if lit { ink } else { track };
                }
            }
        }
        let (x, y) = dial(tick, (diameter + 1) / 2);
        m.rect(x + 30, y - 1, 2, 2, WHITE);
    }
}

pub(crate) fn digits(h: u8, m: u8) -> [u8; 5] {
    [
        b'0' + h / 10,
        b'0' + h % 10,
        b':',
        b'0' + m / 10,
        b'0' + m % 10,
    ]
}

// First-quadrant coordinates, scaled to 100. Rotate without floating point.
fn dial(index: usize, radius: i32) -> (usize, usize) {
    const SIN: [i32; 16] = [
        0, 10, 21, 31, 41, 50, 59, 67, 74, 81, 87, 91, 95, 98, 99, 100,
    ];
    let x = (SIN[index % 15] * radius + 50) / 100;
    let y = (SIN[15 - index % 15] * radius + 50) / 100;
    let (dx, dy) = match index / 15 {
        0 => (x, -y),
        1 => (y, x),
        2 => (-x, y),
        _ => (-y, -x),
    };
    ((16 + dx) as usize, (16 + dy) as usize)
}
