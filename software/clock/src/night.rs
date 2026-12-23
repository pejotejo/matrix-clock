//! Night scenes are sampled from elapsed time, including the timed sound cues.
use crate::matrix::{Matrix, dot};

fn wave(t: usize, height: usize) -> usize {
    (t % (2 * height)).abs_diff(height)
}

// Keep reflections and faint sparks visible after four-bit panel quantization.
fn dim(color: u32) -> u32 {
    ((color & 0xf8f8f8) >> 3) * 3
}

pub fn fireworks(m: &mut Matrix, ms: u64) {
    let time = (ms % 4000) as i32;
    m.rect(0, 0, 64, 15, 0x080820);
    m.rect(0, 15, 64, 7, 0x1b1049);
    m.rect(0, 22, 64, 6, 0x492256);
    for (x, y) in [
        (2, 5),
        (21, 3),
        (58, 2),
        (36, 4),
        (25, 12),
        (55, 16),
        (4, 19),
    ] {
        m.0[y][x] = 0x7571a8;
    }

    // One quadrant of a burst, rotated through all four quadrants.
    const RAYS: [(i32, i32); 4] = [(10, 0), (9, 4), (7, 7), (4, 9)];
    let shells = [
        (500, 15, 11, 0xff4278),
        (1400, 45, 9, 0x24eeff),
        (2450, 29, 12, 0xffaa34),
        (3250, 53, 13, 0xc164ff),
        (3550, 10, 10, 0x5efc94),
    ];
    for (burst, x, y, color) in shells {
        let age = (time - burst + 450).rem_euclid(4000) - 450;
        if age < 0 {
            let tail = -age * (26 - y) / 450;
            for (i, c) in [0xfff6b8, 0xffac50, 0xe04428, 0x8e2227]
                .into_iter()
                .enumerate()
            {
                dot(m, x + tail / 6, y + tail + i as i32, c);
            }
            continue;
        }
        if age >= 1400 {
            continue;
        }
        let tick = age / 50;
        if tick < 3 {
            m.glyph(
                (x - 2) as usize,
                (y - 2) as usize,
                [4, 4, 31, 4, 4, 0, 0],
                1,
                0xfffccc,
            );
        }
        for (ray, (mut dx, mut dy)) in RAYS.into_iter().enumerate() {
            for quarter in 0..4 {
                // Uneven spokes trail gold sparks as they fall back to earth.
                let speed = [12, 8, 11, 7][(ray + quarter) % 4];
                for trail in (0..=4).rev() {
                    let t = (tick - trail).max(0);
                    let radius = t * (56 - t) * speed / 560;
                    let ink = match trail + tick / 14 {
                        0 if (tick + dx + dy) % 4 == 0 => 0xfffcb1,
                        0 | 1 => color,
                        2 => (color & 0xfefefe) >> 1,
                        _ => dim(color),
                    };
                    dot(
                        m,
                        x + dx * radius / 10,
                        y + dy * radius / 10 + t * t / 85,
                        ink,
                    );
                }
                (dx, dy) = (-dy, dx);
            }
        }
        if (5..21).contains(&tick) {
            for (dx, dy) in [
                (0, 4),
                (3, 3),
                (4, 0),
                (3, -3),
                (0, -4),
                (-3, -3),
                (-4, 0),
                (-3, 3),
            ] {
                dot(
                    m,
                    x + dx * tick / 15,
                    y + dy * tick / 15 + tick * tick / 80,
                    if tick % 3 == 0 { 0xffcc77 } else { 0xbf602e },
                );
            }
        }
        for row in 0..4 {
            let ripple = (tick + row * 3) % 7 - 3;
            for dx in 0..(5 - row) {
                dot(m, x + ripple + dx, 28 + row, dim(color));
            }
        }
    }
    for i in 0..16 {
        let y = 20 + (i * 7 % 5);
        m.rect(i * 4, y, 4, 28 - y, 0x0b0921);
        m.rect(i * 4, y, 1, 7, 0x19174c);
        for j in (y + 1..27).step_by(2) {
            if (i + j) % 3 != 0 {
                m.0[j][i * 4 + 2] = if i % 3 == 0 { 0x5a9ee4 } else { 0xf8a254 };
            }
        }
        m.0[29 + i % 3][i * 4 + 1] = 0x423e7f;
    }
}

pub fn neon_drive(m: &mut Matrix, ms: u64) {
    let t = (ms / 50 % 336) as usize;
    for (i, color) in [0x210b58, 0x441567, 0x81176c, 0xcf286e, 0xff536e]
        .into_iter()
        .enumerate()
    {
        m.rect(0, i * 3, 64, 3, color);
    }
    for (x, y) in [(1, 1), (15, 5), (22, 2), (44, 4), (47, 1), (58, 3)] {
        m.0[y][x] = 0xd591ff;
    }
    for (y, width) in [7, 11, 13, 15, 17, 17, 19, 19, 19, 19, 17, 17, 15, 13]
        .into_iter()
        .enumerate()
    {
        if !matches!(y, 7 | 10 | 12) {
            m.rect(
                32 - width / 2,
                y + 1,
                width,
                1,
                [0xfff894, 0xffbb60, 0xff6558, 0xff2460][y / 4],
            );
        }
    }
    for x in 0..64 {
        let ridge = 7 + wave(x + 8, 10) * 3 / 4;
        m.rect(x, ridge, 1, 16 - ridge, 0x47105d);
        m.0[ridge][x] = 0xc72dba;
        let hill = 10 + wave(x + 7, 7) * 2 / 3;
        m.rect(x, hill, 1, 16 - hill, 0x180d41);
    }
    // Perspective grid and lane markers accelerate toward the viewer.
    m.rect(0, 16, 64, 16, 0x2a0948);
    for d in 0..16 {
        let span = 3 + d * 7 / 4;
        if (120 / (d + 2) + t) % 8 < 2 {
            m.rect(0, d + 16, 64, 1, 0xb825a1);
        }
        m.rect(32 - span, d + 16, 2 * span, 1, 0x190f36);
        for x in [31 - span, 32 + span] {
            m.rect(x, d + 16, 2, 1, 0x2edfff);
        }
        if (110 / (d + 2) + t) % 14 < 7 {
            for x in [31 - span / 2, 32 + span / 2] {
                m.rect(x, d + 16, 1 + d / 10, 1, 0xffb0f5);
            }
        }
    }
    // Roadside palms against the horizon.
    for (x, sign) in [(7, 1), (56, -1)] {
        for h in 0..14 {
            let trunk = x + sign * h * h / 48;
            dot(m, trunk, 17 - h, 0x110b28);
            dot(m, trunk + 1, 17 - h, 0x110b28);
        }
        let crown = (x + sign * 3 - 5) as usize;
        for (j, mask) in [0x204, 0x108, 0x0b2, 0x7ff, 0x16a, 0x221, 0x080]
            .into_iter()
            .enumerate()
        {
            for i in 0..11 {
                if mask & (1 << i) != 0 {
                    m.0[1 + j][crown + i] = 0x110b28;
                }
            }
        }
    }
    // Rear view, with the road lights reflected under the chassis.
    let x = 20 + wave(t / 3, 8);
    m.rect(x - 1, 26, 19, 4, 0x070b21);
    m.rect(x + 2, 29, 13, 1, 0xb31b8d);
    m.rect(x + 4, 20, 9, 1, 0xf360d5);
    for i in 0..3 {
        m.rect(x + 3 - i, 21 + i, 11 + 2 * i, 1, 0xb92abf);
        m.rect(
            x + 4 - i,
            21 + i,
            9 + 2 * i,
            1,
            [0x412b99, 0x2d1f6c, 0x161235][i],
        );
    }
    m.rect(x, 24, 17, 4, 0x891458);
    m.rect(x, 24, 17, 1, 0xff5fb8);
    m.rect(x + 1, 25, 15, 2, 0x200c40);
    for dx in [1, 11] {
        m.rect(x + dx, 25, 5, 2, 0xff174a);
        m.rect(x + dx, 25, 5, 1, 0xff9666);
    }
    m.rect(x + 7, 26, 3, 1, 0x9fe5ff);
}

pub fn storm(m: &mut Matrix, ms: u64) {
    let time = (ms % 6000) as usize;
    let t = time / 50;
    let flash = [(1150, 38), (4200, 18)]
        .into_iter()
        .find(|&(at, _)| (at..at + 200).contains(&time));
    m.rect(
        0,
        0,
        64,
        26,
        if flash.is_some() { 0x6666a8 } else { 0x1a2348 },
    );
    for x in 0..64 {
        let h = 2 + wave(x + t / 5, 12) / 3;
        m.rect(x, 0, 1, h + 2, 0x3c4774);
        m.rect(x, 0, 1, h, 0x151b33);
    }
    if let Some((at, x)) = flash {
        let bright = if time - at < 100 { 0xffffff } else { 0xaca4ff };
        for (y, dx) in [
            0, 0, -1, -2, -2, -3, -4, -1, -2, -3, -4, -5, -6, -3, -4, -5, -6, -7, -7, -8, -9,
        ]
        .into_iter()
        .enumerate()
        {
            dot(m, x + dx, y as i32, bright);
        }
        for (i, dx) in [0, 1, 2, 3, 2, 3, 4, 5].into_iter().enumerate() {
            dot(m, x + dx, 7 + i as i32, 0xc3baff);
        }
    }
    for i in 0..16 {
        let y = 13 + i * 5 % 7;
        m.rect(i * 4, y, 4, 27 - y, 0x273b62);
        m.rect(i * 4, y, 4, 1, 0x485886);
    }
    // High rises and their reflections in the wet street.
    m.rect(0, 27, 64, 5, 0x11223a);
    for (i, y) in [14, 9, 19, 13, 22, 10, 16, 12].into_iter().enumerate() {
        let x = i * 8;
        let color = [0xffae51, 0x58d3f4, 0xe978b6][i % 3];
        m.rect(x + 1, y, 7, 27 - y, 0x0a122d);
        m.rect(x + 1, y, 1, 27 - y, 0x1e355c);
        if y <= 12 {
            m.rect(x + 4, y - 4, 1, 4, 0x0a122d);
            if t % 20 < 12 {
                m.0[y - 4][x + 4] = 0xff424a;
            }
        }
        for h in (y + 2..26).step_by(3) {
            for dx in [3, 5] {
                if (i * 3 + h * dx + t / 30) % 5 != 1 {
                    m.rect(x + dx, h, 1, 2, color);
                }
            }
        }
        for k in 0..4 {
            m.rect(x + (t / 2 + 3 * k + i) % 5, 27 + k, 3, 1, dim(color));
        }
    }
    for i in 0..54 {
        let fall = (i * 17 + i * i / 3 + t * (2 + i % 2)) % 40;
        let x = (i * 37 + 64 - fall / 3) % 64;
        if fall >= 28 {
            if fall == 28 {
                m.rect(x.min(61), 28 + i % 4, 3, 1, 0x81b2dd);
            }
            continue;
        }
        m.0[fall][x] = 0x477aad;
        m.0[fall + 1][x] = 0x81b2dd;
    }
}

pub fn fireflies(m: &mut Matrix, ms: u64) {
    let t = (ms / 100 % 168) as usize;
    m.rect(0, 0, 64, 10, 0x101539);
    m.rect(0, 10, 64, 10, 0x1c3459);
    for (x, y) in [(5, 3), (19, 6), (26, 2), (34, 4), (12, 1), (59, 8)] {
        m.0[y][x] = 0x6493b2;
    }
    for (i, width) in [5, 7, 9, 9, 9, 9, 9, 7, 5].into_iter().enumerate() {
        m.rect(45 - width / 2, i + 2, width, 1, 0xffedb5);
    }
    m.rect(42, 5, 2, 2, 0xe9b58e);
    m.rect(46, 8, 2, 1, 0xe9b58e);
    for x in 0..64 {
        let h = 10 + wave(x, 12) / 2;
        m.rect(x, h, 1, 20 - h, 0x16385a);
        let treeline = 13 + wave(x + 1, 5);
        m.rect(x, treeline, 1, 20 - treeline, 0x092331);
    }
    for y in 20..32 {
        m.rect(0, y, 64, 1, 0x103554);
        let drift = wave(t / 2 + y * 3, 7);
        m.rect(
            39 + drift,
            y,
            6,
            1,
            if y % 2 == 0 { 0xe6b587 } else { 0x7a7f74 },
        );
        m.rect(14 + drift + (y * 3) % 14, y, 4, 1, 0x236887);
    }
    for (x, y) in [(4, 9), (10, 15), (13, 19), (53, 18), (57, 13), (61, 10)] {
        m.rect(x, y, 1, 32 - y, 0x308451);
        m.rect(x - 1, y, 2, 6, 0xb06141);
        for j in 0..9 {
            for sign in [-1, 1] {
                dot(m, x as i32 + sign * j * j / 16, 31 - j, 0x36af61);
                dot(m, x as i32 + sign * j * j / 20, 31 - j, 0x165545);
            }
        }
    }
    for (x, y) in [(21, 26), (31, 29), (47, 24)] {
        m.rect(x - 3, y, 7, 2, 0x23705b);
        m.rect(x - 1, y, 4, 1, 0x46d582);
        m.rect(x + 2, y, 2, 1, 0x103554);
    }
    m.glyph(19, 22, [4, 21, 31, 14, 0, 0, 0], 1, 0xff99ca);
    m.0[24][21] = 0xffdb70;
    for i in 0..15 {
        let x = 2 + i * 11 % 54 + wave(t / 2 + i * 7, 7);
        let y = 3 + i * 7 % 15 + wave(t / 3 + i * 3, 4);
        let glow = wave(t + i * 13, 12);
        if glow >= 8 {
            for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                dot(m, x as i32 + dx, y as i32 + dy, 0x779c32);
            }
        }
        if glow > 2 {
            m.0[y][x] = if glow >= 8 { 0xfffe9c } else { 0xbccc44 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_move_and_remain_visible() {
        for scene in [fireworks, neon_drive, storm, fireflies] {
            let mut first = Matrix::default();
            scene(&mut first, 0);
            let mut next = Matrix::default();
            scene(&mut next, 520);
            assert!(next != first);
            for ms in (0..24_000).step_by(50).chain([u64::MAX]) {
                let mut m = Matrix::default();
                scene(&mut m, ms);
                assert!(m.0.as_flattened().iter().any(|&p| p != 0));
            }
        }
    }
}
