//! Procedural scenes, driven by elapsed time so no previous frame is needed.
use crate::matrix::{Matrix, WIDTH, dot};

fn sway(phase: i32) -> i32 {
    [0, 1, 1, 2, 2, 2, 1, 1, 0, -1, -1, -2, -2, -2, -1, -1][phase as usize % 16]
}

pub fn aquarium(m: &mut Matrix, ms: u64) {
    // Common period of the 13, 32, 48 and 80 tick cycles.
    let t = (ms / 100 % 6_240) as i32;
    // Slanting shafts of light fade into deeper water.
    for (y, row) in m.0.iter_mut().enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            let beam = (x as i32 + y as i32 / 2 + sway(t / 3)) % 23;
            *pixel = match y {
                1 if (x + t as usize) % 13 < 5 => 0x54d8ee,
                0..=9 if (5..=8).contains(&beam) => 0x075485,
                0..=5 => 0x02385e,
                6..=15 => 0x021c40,
                16..=27 => 0x000c24,
                _ if (x * 7 + y * 13) % 19 < 3 => 0xe6a765,
                _ => 0x844949,
            };
        }
    }

    for (base, height) in [(2, 8), (7, 16), (12, 10), (40, 6), (57, 13), (62, 9)] {
        for i in 0..height {
            let x = base + sway(t / 2 + base + i / 2) * i / height;
            dot(m, x, 28 - i, 0x14ac75);
            let side = if i % 6 < 3 { 1 } else { -1 };
            dot(m, x + side, 27 - i, 0x51e588);
            dot(m, x + side * 2, 26 - i, 0x0d895d);
        }
    }
    for (x, start) in [(4, 0), (33, 12), (53, 24), (35, 29), (6, 18)] {
        let y = 27 - (t + start) % 32;
        let x = x + sway((t + start) / 2);
        for (dx, dy) in [(-1, 0), (0, 1), (1, 0)] {
            dot(m, x + dx, y + dy, 0x36aed2);
        }
        dot(m, x, y - 1, 0xb7ffff);
    }

    // Stagger the fish so one is always visible as the other swims offscreen.
    for (left, x, y, body, fin) in [
        (
            false,
            (t + 43) % 80 - 16,
            5 + sway(t / 2),
            0xff6131,
            0xffbc28,
        ),
        (
            true,
            63 - (t + 13) % 80,
            16 + sway(t / 3 + 9),
            0x4980ff,
            0x51f3ff,
        ),
    ] {
        let fish = [
            b"......FFF.....",
            b"F...BWWBBWB...",
            b"FF.BBWWBBWWB..",
            b"FFFBBWWBBWWEB.",
            b"FFFBBWWFFWWBBB",
            b"FF.BBWWBBWWB..",
            b"F...BWWBBWB...",
            b".......FF.....",
        ];
        for (dy, row) in fish.iter().enumerate() {
            for (dx, p) in row.iter().enumerate() {
                let color = match p {
                    b'F' => fin,
                    b'W' => 0xfffce4,
                    b'B' => body,
                    b'E' => 0,
                    _ => continue,
                };
                if dx == 0 && t % 4 < 2 {
                    continue;
                }
                let dx = if left { 13 - dx } else { dx };
                dot(m, x + dx as i32, y + dy as i32, color);
            }
        }
    }
}

const TRAIN_STEP_MS: u64 = 56;
const TRAIN_STEPS: u64 = 168;

pub fn train(m: &mut Matrix, ms: u64) {
    // The hills, treeline and sleepers stay fixed throughout the crossing.
    m.rect(0, 0, WIDTH, 9, 0x171437);
    m.rect(0, 9, WIDTH, 4, 0x653a76);
    m.rect(0, 13, WIDTH, 7, 0xec7950);
    for (x, y) in [(2, 4), (7, 1), (20, 6), (27, 2), (36, 4), (50, 2), (62, 7)] {
        m.0[y][x] = 0xffcdaa;
    }
    m.glyph(54, 2, [14, 31, 31, 31, 31, 14, 0], 1, 0xffdfa0);
    for x in 0..WIDTH {
        let hill = 10 + (x % 32).abs_diff(16) / 2;
        m.rect(x, hill, 1, 21 - hill, 0x543661);
        let tree = 15 + (x % 12).abs_diff(6);
        m.rect(x, tree, 1, 26 - tree, 0x102e41);
        m.0[29][x] = if x % 6 < 3 { 0x924637 } else { 0x291e34 };
    }
    m.rect(0, 26, WIDTH, 1, 0x0a1525);
    m.rect(0, 27, WIDTH, 1, 0x9593bb);
    m.rect(0, 28, WIDTH, 1, 0x513453);
    m.rect(0, 30, WIDTH, 2, 0x110e1a);

    // In train coordinates the headlight beam ends at 63 and the last
    // carriage starts at -23. Clip directly to the visible columns.
    let tick = (ms / TRAIN_STEP_MS % TRAIN_STEPS) as i32;
    let offset = tick - 64;
    let mut rect = |x: i32, y, w: i32, h, color| {
        let left = (offset + x).max(0);
        let right = (offset + x + w).min(WIDTH as i32);
        if left < right {
            m.rect(left as usize, y, (right - left) as usize, h, color);
        }
    };

    // Puffs linger above the tracks as the locomotive moves ahead.
    for i in 0..6 {
        let age = (tick + i * 7) % 42;
        let w = 3 + age / 6;
        let y = (11 - age.min(24) / 3 + i % 2) as usize;
        let x = 48 - age - age / 5;
        let smoke = [0xffe6d1, 0xbaadcb, 0x877b9e, 0x69597c, 0x46365f, 0x33244b][age as usize / 7];
        rect(x, y, w, 2, smoke);
        rect(x + 1, y - 1, w - 2, 4, smoke);
    }

    // Lit passenger cars, cab, brass-trimmed boiler and lantern.
    for (x, paint) in [(-23, 0x364b9f), (0, 0x007e86)] {
        rect(x, 15, 20, 9, paint);
        rect(x, 14, 21, 2, 0x201c35);
        rect(x, 22, 20, 1, 0xfcba53);
        for window in [1, 6, 11, 16] {
            rect(x + window, 17, 3, 3, 0xffb937);
            rect(x + window, 17, 3, 1, 0xffef99);
        }
    }
    rect(-23, 21, 2, 2, 0xff2943);
    rect(24, 14, 11, 10, 0xe44036);
    rect(23, 13, 13, 2, 0x822040);
    for x in [25, 30] {
        rect(x, 17, 3, 3, 0xffb937);
        rect(x, 17, 3, 1, 0xffef99);
    }
    rect(39, 15, 4, 4, 0xe08838);
    rect(47, 13, 4, 5, 0x231635);
    rect(46, 12, 6, 2, 0x99314a);
    rect(35, 17, 20, 7, 0x182444);
    rect(35, 18, 19, 1, 0x56628d);
    for x in [36, 44, 52] {
        rect(x, 17, 1, 6, 0xe79748);
    }
    for x in 55..64 {
        let spread = (x - 55) as usize / 3;
        rect(x, 20 - spread, 1, 1 + 2 * spread, 0xa26435);
    }
    rect(55, 19, 2, 3, 0xffffac);
    rect(-23, 24, 80, 1, 0xdf4430);
    let (dx, y) = [
        (0, 23),
        (1, 23),
        (1, 24),
        (1, 25),
        (0, 25),
        (-1, 25),
        (-1, 24),
        (-1, 23),
    ][tick as usize / 2 % 8];
    for x in [-19, -8, 4, 15, 29, 39, 49] {
        rect(x - 1, 22, 3, 5, 0xb6b8ce);
        rect(x - 2, 23, 5, 3, 0xb6b8ce);
        rect(x - 1, 23, 3, 3, 0x1d1530);
        rect(x, 24, 1, 1, 0xe64439);
        rect(x + dx, y, 1, 1, 0xffbc68);
    }
    rect(29 + dx, y, 21, 1, 0xffbc68);
}

pub fn rain(m: &mut Matrix, ms: u64) {
    // Tiny 3×4 runes with bright leading strokes and fading, changing tails.
    const RUNES: [u16; 12] = [
        0x7575, 0x2725, 0x7257, 0x5252, 0x5371, 0x2744, 0x5747, 0x1713, 0x6327, 0x6536, 0x4272,
        0x5775,
    ];
    const INK: [u32; 7] = [
        0xcaffda, 0x39ff96, 0x00d660, 0x00a644, 0x007431, 0x00492d, 0x002817,
    ];
    for column in 0..16 {
        let t = (ms / (65 + column * 23 % 66)) as usize;
        let head = (t % 55 + column as usize * 17) % 55;
        for (i, &color) in INK.iter().enumerate() {
            let y = head as i32 - (i * 5) as i32;
            let index = t / 7 + 7 * i + column as usize * 5;
            let rune = RUNES[index % RUNES.len()];
            for dy in 0..4 {
                for dx in 0..3 {
                    if rune & (1 << (4 * dy + dx)) != 0 {
                        dot(m, column as i32 * 4 + dx, y + dy, color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn train_crosses_fixed_tracks_then_leaves_the_scene_empty() {
        let mut empty = Matrix::default();
        train(&mut empty, 0);
        for tick in 1..=TRAIN_STEPS {
            let mut frame = Matrix::default();
            train(&mut frame, tick * TRAIN_STEP_MS);
            assert_eq!(frame.0[27..], empty.0[27..]);
            // Scenery ahead of the headlight and behind the tail stays put.
            for x in 0..WIDTH {
                if !(tick.saturating_sub(87)..tick).contains(&(x as u64)) {
                    for (actual, background) in frame.0.iter().zip(&empty.0) {
                        assert_eq!(actual[x], background[x]);
                    }
                }
            }
            // The front lamp moves right by one column per step.
            if (9..73).contains(&tick) {
                assert_eq!(frame.0[20][tick as usize - 9], 0xffffac);
            }
            if tick < 151 {
                assert!(frame != empty);
            } else {
                assert!(frame == empty);
            }
        }
    }

    #[test]
    fn scenes_move_and_clip_at_the_edges() {
        for draw in [aquarium, train, rain] {
            let mut first = Matrix::default();
            draw(&mut first, 0);
            let mut next = Matrix::default();
            draw(&mut next, 500);
            assert!(next != first);
            for ms in (0..16_000).step_by(50).chain([u64::MAX]) {
                let mut m = Matrix::default();
                draw(&mut m, ms);
                assert!(m.0.as_flattened().iter().any(|&pixel| pixel != 0));
            }
        }
    }
}
