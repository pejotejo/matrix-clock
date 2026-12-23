//! Lighthouse and Hamburg waterfront for the 64 × 32 panel.
use crate::matrix::{Matrix, dot};

fn strip(m: &mut Matrix, x: i32, y: i32, width: i32, color: u32) {
    for dx in 0..width {
        dot(m, x + dx, y, color);
    }
}

fn wave(t: i32, height: i32) -> i32 {
    (t % (2 * height) - height).abs()
}

pub fn lighthouse(m: &mut Matrix, ms: u64) {
    let t = (ms / 80 % 14400) as i32;
    m.rect(0, 0, 64, 10, 0x0d1133);
    m.rect(0, 10, 64, 6, 0x252155);
    m.rect(0, 16, 64, 4, 0x633562);
    m.rect(0, 20, 64, 2, 0xe16e69);
    for (x, y) in [
        (3, 6),
        (7, 1),
        (24, 4),
        (27, 11),
        (36, 2),
        (39, 7),
        (58, 3),
        (61, 13),
    ] {
        dot(
            m,
            x,
            y,
            if (x + t / 3) % 9 == 0 {
                0xffffff
            } else {
                0x8db7ec
            },
        );
    }

    // The projected beam shortens as it turns towards the viewer.
    let reach = wave(t, 48) * 2 - 48;
    for d in 1..=reach.abs() {
        let x = 14 + reach.signum() * d;
        let y = 7 + d * (wave(t + 24, 48) - 24) / 120;
        let r = d / 10;
        for dy in -r..=r {
            let ink = if dy == 0 {
                0xf6c868
            } else if dy.abs() == r {
                0x605158
            } else {
                0xb78752
            };
            dot(m, x, y + dy, ink);
        }
    }

    m.glyph(49, 2, [7, 14, 28, 28, 30, 15, 7], 1, 0xfff8ba);

    // Breaking waves and the path of moonlight.
    m.rect(0, 22, 64, 10, 0x0a274f);
    for y in 22..32 {
        let x = (y * 13 + t / 2) % 21;
        for i in -1..3 {
            strip(m, x + i * 21, y, 4, 0x145985);
        }
        strip(
            m,
            47 + wave(t / 2 + y * 7, 5),
            y,
            2 + y % 4,
            if y % 2 == 0 { 0xdba889 } else { 0x3886a6 },
        );
    }
    let ship = 72 - (t / 2 + 30) % 84;
    let base = 26 + wave(t / 3, 2);
    for h in 0..9 {
        strip(m, ship - h / 2, base - 9 + h, 1 + h / 2, 0xffffda);
        strip(m, ship + 2, base - 9 + h, h * 2 / 3, 0xff8167);
    }
    strip(m, ship, base - 10, 3, 0xff2943);
    strip(m, ship - 6, base, 14, 0x76314b);
    strip(m, ship - 5, base + 1, 11, 0x130f32);
    strip(m, ship - 7, base + 2, 14, 0x3fc5d5);

    // Rock shelf and tapered, banded tower.
    for x in 0..29 {
        let y = 22 + (x - 14_i32).abs() / 4 + x % 3 / 2;
        for dy in y..32 {
            dot(m, x, dy, if dy == y { 0x65415d } else { 0x130f26 });
        }
    }
    for y in 10..24 {
        let r = 2 + (y - 10) / 5;
        let (lit, shade) = if (y - 10) / 4 % 2 == 0 {
            (0xffe8cb, 0x9888ab)
        } else {
            (0xff443f, 0x9b2643)
        };
        m.rect(14 - r, y, 2 * r + 1, 1, lit);
        m.rect(14 + r - 1, y, 2, 1, shade);
    }
    m.rect(13, 11, 1, 2, 0x332045);
    m.rect(13, 21, 2, 3, 0x332045);
    m.rect(10, 9, 9, 1, 0x21162f);
    m.rect(11, 6, 7, 3, 0x65253c);
    m.rect(12, 6, 5, 3, 0xffaa29);
    m.rect(13, 6, 3, 3, 0xffffa4);
    for y in 0..4 {
        m.rect(14 - y, 2 + y, 2 * y + 1, 1, 0xff4a3c);
    }
}

// Compact skyline for the clock face, leaving room above for the time.
pub(crate) fn skyline(m: &mut Matrix, base: usize) {
    let gold = 0xffb43d;
    let brick = 0xb83432;
    // St Michael's copper spire and clock.
    m.rect(0, base - 4, 12, 4, 0x76264f);
    m.rect(4, base - 8, 5, 8, brick);
    m.rect(5, base - 11, 3, 4, 0x21b498);
    m.rect(6, base - 13, 1, 3, 0x8cfff3);
    m.rect(4, base - 9, 5, 1, 0x39e5be);
    m.rect(4, base - 7, 5, 4, 0x261650);
    m.rect(5, base - 7, 3, 3, gold);
    m.rect(6, base - 7, 1, 2, 0x290833);
    m.0[base - 6][7] = 0x290833;
    // Speicherstadt gables and lit windows.
    for (x, h) in [(11, 4), (17, 5), (45, 3)] {
        m.rect(x, base - h, 5, h, brick);
        for i in 0..3 {
            m.rect(x + i, base - h - i - 1, 5 - 2 * i, 1, 0xff6951);
        }
        for y in (1..h).step_by(2) {
            for dx in [1, 3] {
                m.0[base - y - 1][x + dx] = gold;
            }
        }
    }
    // Elbphilharmonie wave roof, blue glass and white viewing plaza.
    let roof = [
        10, 9, 8, 8, 7, 7, 7, 8, 9, 9, 8, 7, 7, 7, 7, 8, 8, 9, 10, 11, 12,
    ];
    for (i, h) in roof.into_iter().enumerate() {
        let x = 23 + i;
        m.rect(
            x,
            base - h,
            1,
            h - 4,
            if i % 3 == 0 { 0x1777c1 } else { 0x31cffa },
        );
        m.0[base - h][x] = 0xd4ffff;
        for y in 5..h {
            if (i + y * 3) % 5 == 1 {
                m.0[base - y][x] = 0x21469a;
            }
        }
    }
    m.rect(23, base - 4, 21, 1, 0xfff6df);
    m.rect(23, base - 3, 21, 3, 0x9d2937);
    for x in (24..44).step_by(3) {
        m.0[base - 2][x] = gold;
    }
    // Container crane with a suspended hook.
    m.rect(55, base - 11, 2, 11, 0xff6844);
    m.rect(55, base - 11, 1, 11, 0x752354);
    m.rect(48, base - 9, 15, 1, 0xffb03a);
    m.rect(48, base - 8, 15, 1, 0x752354);
    for i in 0..7 {
        m.0[base - 9 - i / 2][49 + i] = gold;
    }
    m.rect(49, base - 8, 1, 3, 0x9d3a6a);
    m.rect(55, base - 13, 1, 1, 0xff3131);
    for i in 0..4 {
        m.0[base - 4 + i][55 - i] = 0x9d3a6a;
        m.0[base - 4 + i][56 + i] = 0xff5642;
    }
}

pub(crate) fn elbe(m: &mut Matrix, base: usize, tick: usize) {
    m.rect(0, base, 64, 32 - base, 0x091045);
    for y in base..32 {
        for (x, c) in [
            (6, 0xffab37),
            (16, 0xff534a),
            (27, 0x368af8),
            (38, 0x29d9ff),
            (56, 0xff6047),
        ] {
            let ripple = (tick + y * 7 + x) % 5;
            m.rect(x + ripple - 2, y, 1 + (x + y) % 4, 1, c);
        }
    }
}

pub fn hamburg(m: &mut Matrix, ms: u64) {
    let t = (ms / 100 % 7920) as i32;
    for (i, color) in [0x211149, 0x502070, 0xb43773, 0xff6441, 0xff933f]
        .into_iter()
        .enumerate()
    {
        m.rect(0, i * 4, 64, 4, color);
    }
    for (i, w) in [5, 7, 9, 11, 11, 11, 11, 11, 9, 7, 5]
        .into_iter()
        .enumerate()
    {
        m.rect(46 - w / 2, 7 + i, w, 1, 0xffe684);
    }
    // A pair of gulls glides across the open space above the roof.
    for (offset, y) in [(0, 2), (8, 4)] {
        let x = (offset + t / 2) % 72 - 3;
        let flap = wave((t + offset) / 2, 2) - 1;
        for side in [-1, 1] {
            dot(m, x + side, y, 0xffffff);
            dot(m, x + 2 * side, y + flap, 0xffffff);
        }
        dot(m, x, y + 1, 0xffffff);
    }
    // Speicherstadt gables beside the Elbphilharmonie.
    for (x, top) in [(0, 15), (6, 13)] {
        m.rect(x, top, 5, 21 - top, 0x972d4f);
        for i in 0..3 {
            m.rect(x + i, top - 1 - i, 5 - i * 2, 1, 0xff7752);
        }
        for y in (top + 1..20).step_by(2) {
            for dx in [1, 3] {
                m.0[y][x + dx] = 0xffbc40;
            }
        }
    }
    let roof = [
        6, 7, 8, 9, 10, 10, 10, 9, 9, 8, 7, 7, 7, 8, 9, 9, 10, 10, 10, 10, 9, 9, 8, 7, 6, 5, 4, 3,
    ];
    for (i, y) in roof.into_iter().enumerate() {
        let x = 12 + i;
        m.rect(
            x,
            y,
            1,
            16 - y,
            if i % 3 == 0 { 0x2674ca } else { 0x3ecaff },
        );
        for (row, pixels) in m.0[..16].iter_mut().enumerate().skip(y + 1) {
            if (row + x / 2) % 3 == 0 && x % 2 == 1 {
                pixels[x] = 0x16348d;
            }
        }
        m.0[y][x] = 0xf1ffff;
    }
    m.rect(12, 16, 28, 1, 0xffffff);
    m.rect(12, 17, 28, 4, 0xa1273c);
    for x in (13..39).step_by(4) {
        let lit = !(x + t as usize / 4).is_multiple_of(11);
        m.rect(x, 18, 2, 1, if lit { 0xffc445 } else { 0x491430 });
    }
    // A gantry hoists a container against the setting sun.
    let steel = 0x311343;
    m.rect(56, 7, 2, 14, steel);
    m.rect(49, 10, 15, 2, steel);
    for i in 0..7 {
        m.0[10 - i / 2][50 + i] = steel;
        m.0[14 + i][56 - i / 2] = steel;
        m.0[14 + i][57 + i / 2] = steel;
    }
    m.0[6][56] = if t % 12 < 6 { 0xff483a } else { 0xffffff };
    let cable = 1 + wave(t / 4, 5) as usize;
    m.rect(51, 12, 1, cable, steel);
    m.rect(49, 12 + cable, 5, 2, 0x70183c);
    m.rect(0, 20, 64, 1, 0x270f44);
    // Stagger the reflections and scatter whitecaps in the wake.
    m.rect(0, 21, 64, 11, 0x10195c);
    for i in 0..11 {
        let drift = (t as usize / 2 + i * 7) % 5;
        m.rect(
            39 + drift + i / 2,
            21 + i,
            12 - i,
            1,
            if i % 2 == 0 { 0xff9941 } else { 0xff5241 },
        );
        for x in [1, 14, 26, 54] {
            m.rect(
                x + drift,
                21 + i,
                2 + i % 4,
                1,
                if (i + x) % 3 == 0 { 0x4bddff } else { 0x285ebb },
            );
        }
    }
    let x = (t % 88) * 102 / 88 - 27;
    // Keep the red wheelhouse below the brick quay, even at the crest.
    let y = 28 + (t / 5) % 2;
    let navy = 0x0b143e;
    for i in 0..12 {
        dot(m, x - i, y + 1 + (i + t) % 2, 0xb4faff);
    }
    strip(m, x + 10, y - 8, 11, navy);
    strip(m, x + 10, y - 7, 11, navy);
    strip(m, x + 11, y - 7, 9, 0xff3343);
    strip(m, x + 11, y - 6, 9, 0xffffff);
    strip(m, x + 13, y - 6, 5, 0x143775);
    strip(m, x + 2, y - 5, 20, navy);
    strip(m, x + 11, y - 5, 9, 0xffffff);
    for row in 1..5 {
        strip(m, x + 3, y - row, 18, 0xffffff);
    }
    for i in 0..5 {
        for dy in [2, 3] {
            strip(m, x + 5 + i * 3, y - dy, 2, 0x1b488f);
        }
    }
    // A dark waterline separates the hull from the sunset reflection.
    strip(m, x - 1, y - 1, 4, navy);
    strip(m, x + 21, y - 1, 5, navy);
    strip(m, x - 1, y, 27, navy);
    strip(m, x, y + 1, 25, navy);
    strip(m, x + 1, y + 2, 22, navy);
    strip(m, x, y, 25, 0xff2039);
    strip(m, x + 1, y + 1, 22, 0xff2039);
    strip(m, x + 21, y + 2, 4, 0xc3ffff);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_move_and_clip_at_the_edges() {
        for draw in [lighthouse, hamburg] {
            let mut first = Matrix::default();
            draw(&mut first, 0);
            let mut next = Matrix::default();
            draw(&mut next, 520);
            assert!(next != first);
            for ms in (0..20_000).step_by(100).chain([u64::MAX]) {
                let mut m = Matrix::default();
                draw(&mut m, ms);
                assert!(m.0.as_flattened().iter().any(|&pixel| pixel != 0));
            }
        }
    }
}
