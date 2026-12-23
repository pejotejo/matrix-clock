//! Pixel scenes for the 64 × 32 panel. Clipping lets sprites enter and leave at the edges.
use crate::matrix::{Matrix, dot, sprite};

// Integer triangle wave from zero to height and back.
fn wave(step: i32, height: i32) -> i32 {
    height - (step.rem_euclid(2 * height) - height).abs()
}

pub fn flowers(m: &mut Matrix, ms: u64) {
    let t = (ms / 100 % 100_000) as i32 + 11;
    let garden = [
        (8, 15, 0xff4987, 0xff99bb),
        (24, 10, 0x8570ff, 0xc3baff),
        (40, 16, 0xff673a, 0xffbc76),
        (55, 12, 0x51c4ec, 0xc0fbff),
    ];
    for (i, (x, y, petal, edge)) in garden.into_iter().enumerate() {
        let phase = t + 13 * i as i32;
        let bend = wave(phase / 3, 4) - 2;
        for row in y..32 {
            let stem = x + bend * (32 - row) / (32 - y);
            dot(m, stem, row, 0x25a651);
            dot(m, stem + 1, row, 0x155537);
        }
        sprite(
            m,
            x - 6,
            21,
            &[
                "11...........",
                ".121.........",
                "..121.....111",
                "...122...121.",
                ".....1..21...",
                ".......11....",
            ],
            &[0, 0x20b053, 0x93f647],
        );

        // Each bloom closes into a bud at a different point in the breeze.
        let radius = 1 + wave(phase, 28).min(12) / 4;
        let head = x + bend;
        if radius == 4 {
            sprite(
                m,
                head - 3,
                y - 3,
                &[
                    ".11111.", "1111111", "1111111", "1111111", "1111111", "1111111", ".11111.",
                ],
                &[0, petal],
            );
        }
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
        ] {
            let distance = if dx != 0 && dy != 0 {
                radius * 3 / 4
            } else {
                radius
            };
            sprite(
                m,
                head + dx * distance - 1,
                y + dy * distance - 1,
                &[".2.", "211", ".1."],
                &[0, petal, edge],
            );
        }
        sprite(
            m,
            head - 2,
            y - 2,
            &[".111.", "12221", "12221", "11111", ".333."],
            &[0, 0xffbb23, 0xfff573, 0xbd5221],
        );
    }
    for x in 0..64 {
        for i in 0..(x * x * 7 + x * 3) % 5 + 1 {
            dot(
                m,
                x + i * (wave(t / 2 + x / 9, 2) - 1) / 3,
                31 - i,
                if i == 0 { 0x0b502a } else { 0x218d40 },
            );
        }
    }
    // One crossing per 7.6 second audio loop.
    let bee_x = ((ms / 100 + 11) % 76) as i32 - 8;
    let bee_y = wave(t / 2, 4);
    if t % 2 == 0 {
        sprite(m, bee_x, bee_y, &[".11.11.", ".1111.."], &[0, 0xa7eeff]);
    }
    sprite(
        m,
        bee_x,
        bee_y + 2,
        &[".12113.", "2122121", ".12111."],
        &[0, 0xffbe13, 0x602554, 0xffffff],
    );
}

fn moon(m: &mut Matrix, x: i32, y: i32) {
    for dy in -4i32..=4 {
        for dx in -4i32..=4 {
            if dx * dx + dy * dy <= 19 && (dx - 2).pow(2) + (dy + 2).pow(2) > 13 {
                dot(m, x + dx, y + dy, 0xffefb5);
            }
        }
    }
}

pub fn winter(m: &mut Matrix, ms: u64) {
    let t = (ms / 90 % 100_000) as i32;
    moon(m, 55, 6);
    for x in 0..64 {
        let horizon = 16 + wave(x + 5, 12) / 2;
        let snow = 25 + wave(x, 15) / 5;
        for y in horizon..32 {
            let ink = match y - snow {
                ..0 => 0x1f376c,
                0 => 0xf1fcff,
                1..=2 => 0x92dafb,
                _ => 0x467acd,
            };
            dot(m, x, y, ink);
        }
    }
    // A snow-capped cabin with warm windows and curling chimney smoke.
    for i in 0..4 {
        let age = (t / 2 + 3 * i) % 12;
        dot(m, 49 + wave(age + t / 3, 3), 11 - age, 0x506491);
    }
    m.rect(49, 10, 3, 7, 0xa55d49);
    m.rect(48, 10, 5, 1, 0xf1fcff);
    m.rect(36, 18, 19, 10, 0x803547);
    for row in (20..28).step_by(2) {
        m.rect(36, row, 19, 1, 0xb75c3a);
    }
    for i in 0..10 {
        m.rect(44 - i, 10 + i, 3 + 2 * i, 1, 0xe6faff);
        if i >= 3 {
            m.rect(47 - i, 10 + i, 2 * i - 3, 1, 0x60253f);
        }
    }
    m.rect(44, 22, 4, 6, 0x3c2147);
    for x in [38, 50] {
        let glow = if (t / 3 + x as i32) % 5 == 0 {
            0xffaa43
        } else {
            0xffdd66
        };
        m.rect(x, 21, 4, 4, glow);
        m.rect(x + 2, 21, 1, 4, 0x9b4432);
        m.rect(x, 23, 4, 1, 0x9b4432);
    }
    // Three tiers of branches, a twinkling star and changing strings of lights.
    m.rect(15, 24, 3, 5, 0xa86534);
    for (top, half) in [(5, 6), (10, 9), (15, 12)] {
        for row in 0i32..=half {
            for dx in -row..=row {
                let ink = if dx.abs() == row && row % 3 != 0 {
                    0xbdfbff
                } else if row == half {
                    0x0b5b4b
                } else if dx < 0 {
                    0x24ad78
                } else {
                    0x11855f
                };
                dot(m, 16 + dx, top + row, ink);
            }
        }
        for i in 0..half / 2 {
            let color = [0xff3a4b, 0xffdc38, 0x53baff, 0xff67ba][((i + top + t / 6) % 4) as usize];
            dot(m, 18 - half + 4 * i, top + half - 2 + i % 2, color);
        }
    }
    sprite(
        m,
        14,
        1,
        &["..1..", ".121.", "11211", ".1.1."],
        &[0, if t % 8 < 4 { 0xffcf21 } else { 0xff9653 }, 0xffffff],
    );
    for i in 0..36 {
        let x = (i * 17 + wave(i + t / 3, 3)) % 64;
        let y = (i * i * 3 + i * 11 + t / (1 + i % 3)) % 32;
        dot(m, x, y, if i % 3 == 0 { 0x648bcb } else { 0xe9ffff });
    }
}

pub fn dragon(m: &mut Matrix, ms: u64) {
    let t = (ms / 85 % 100_000) as i32;
    for i in 0..21 {
        dot(
            m,
            (i * 19 - t / 4).rem_euclid(64),
            (i * i + 3 * i) % 19,
            0x684aba,
        );
    }
    for x in 0..64 {
        // Silhouette of the two passing ridges.
        for y in 23 + wave(x + t / 3, 11) / 2..32 {
            let ridge = if y >= 27 + wave(x + t, 7) / 2 {
                0x211f58
            } else {
                0x57377b
            };
            dot(m, x, y, ridge);
        }
    }

    moon(m, 7, 6);
    // The wing strokes compress vertically as they fold down over the back.
    let y = 14 + wave(t / 2, 4);
    let flap = wave(t, 8);
    let wing = [
        "11111.............",
        ".2111111..........",
        "..231111111.......",
        "...2333311111.....",
        "...233333311111...",
        "....233333331111..",
        "....2333333331111.",
        ".....233333333111.",
        "....23333333333111",
        "...211123333333111",
        "..11....1233312311",
        "..........121..211",
        "...........1.....1",
    ];
    for (i, row) in wing.iter().enumerate() {
        let v = y - (13 - i as i32) * (12 - flap) / 12;
        sprite(m, 14, v, &[row], &[0, 0x7affc9, 0x15b398, 0x3773bf]);
    }
    // A tapering tail with moving wave and golden spines.
    for x in 3..25 {
        let top = y + 1 + wave(t + x, 7) / 2;
        for dy in 0..=x / 5 {
            dot(m, x, top + dy, if dy == 0 { 0x42eb93 } else { 0x11916d });
        }
        if x % 4 == 0 {
            dot(m, x, top - 1, 0xffac20);
        }
    }
    sprite(
        m,
        21,
        y - 8,
        &[
            "...............5...5....",
            "...............45.45....",
            "...............11111....",
            "..............1111111...",
            ".............11166011111",
            "............111266021101",
            "..........51112222222222",
            "........51111224........",
            "....111111112244.222222.",
            "..1111111112244.........",
            ".1111111112244..........",
            "11111222222244..........",
            "22222222444222..........",
            ".22224444..22...........",
            "..22.......255..........",
            ".2255...................",
        ],
        &[
            0x041529, 0x42ec99, 0x10936d, 0, 0xffba39, 0xffeb78, 0xffffff,
        ],
    );

    // Periodic breath fans out from the open jaw.
    let reach = (wave(t, 28) - 5).clamp(0, 19);
    for i in 0..reach {
        let width = (1 + i / 3).min(reach - i + wave(t + i, 3));
        let center = y - 1 + (wave(t - i / 2, 4) - 2) * i.min(3) / 3;
        for dy in -width..=width {
            let ink = match width - dy.abs() {
                0 => 0xfa3423,
                1..=2 => 0xff7c14,
                _ => 0xffed57,
            };
            dot(m, 44 + i, center + dy, ink);
        }
    }
}

pub fn fireplace(m: &mut Matrix, ms: u64) {
    let t = (ms / 75 % 100_000) as i32;
    // Stagger the masonry on either side of the firebox.
    for y in 0..30 {
        for x in 0..64 {
            let brick = x + 5 * (y / 4 % 2);
            if brick % 10 != 0 && y % 4 != 3 {
                let ink = [0x495680, 0x617699, 0x354565][((brick / 10 + y / 4) % 3) as usize];
                dot(m, x, y, ink);
            }
        }
    }
    m.rect(0, 1, 64, 2, 0x93abc9);
    m.rect(0, 3, 64, 2, 0x394765);
    m.rect(9, 6, 46, 23, 0x200f14);
    m.rect(11, 7, 42, 21, 0x100008);
    m.rect(3, 29, 58, 1, 0x7387a6);
    // Fan the tongues of flame independently, tapering and swaying near the tips.
    for (i, x) in [17, 46, 24, 39, 31].into_iter().enumerate() {
        let phase = t + 13 * i as i32;
        let height = 8 + i as i32 * 2 + wave(phase, 5);
        for h in 0..height {
            let center = x + (wave(phase - h / 2, 6) - 3) * h / height;
            let width = (height - h) * 7 / height;
            for dx in -width..=width {
                let ink = match width - dx.abs() {
                    0 => 0xc32714,
                    1..=2 => 0xff5315,
                    3..=4 => 0xffb415,
                    _ => 0xffed87,
                };
                dot(m, center + dx, 26 - h, ink);
            }
        }
    }
    for i in 0..8 {
        let age = (t + i * 7) % 17;
        let x = 14 + (i * 11) % 34 + wave(age / 2 + i, 3);
        dot(m, x, 24 - age, if age < 12 { 0xffdf53 } else { 0xff6a12 });
    }
    for (x, y) in [(15, 24), (30, 24), (22, 26)] {
        sprite(
            m,
            x,
            y,
            &[
                ".111111111111111.",
                "21123333323333211",
                "21323323333333311",
                ".222222222222222.",
            ],
            &[0, 0xdb6330, 0x822430, 0x441423],
        );
    }
    for i in 0..9 {
        dot(
            m,
            13 + i * 5,
            28 + i % 2,
            if (i + t / 2) % 4 == 0 {
                0xffcb38
            } else {
                0xee3510
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_move_and_stay_inside_the_panel() {
        for scene in [flowers, winter, dragon, fireplace] {
            let mut first = Matrix::default();
            scene(&mut first, 0);
            let mut moved = false;
            for ms in (1..=160).map(|i| i * 95).chain([u64::MAX]) {
                let mut frame = Matrix::default();
                scene(&mut frame, ms);
                assert!(frame != Matrix::default());
                moved |= frame != first;
            }
            assert!(moved);
        }
    }
}
