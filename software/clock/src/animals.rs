//! Small animated vignettes for the 64 × 32 matrix.
use crate::matrix::{Matrix, dot, sprite};

pub fn unicorn(m: &mut Matrix, ms: u64) {
    let t = (ms / 80 % 960) as usize;
    let stride = t % 8;
    let x = 17 + [0, 1, 2, 1, 0, -1, -2, -1][t / 6 % 8];
    let y = [0, 1, 2, 2, 1, 0, 0, 0][stride];
    // Two depths of moving hills under a scattering of stars.
    m.rect(0, 0, 64, 32, 0x100b37);
    for i in 0..22 {
        let sx = 63 - ((i * 21 + t / 3) % 64) as i32;
        let sy = (i * 13 % 22) as i32;
        dot(m, sx, sy, 0x8866e8);
        if (i * 7 + t) % 48 < 4 {
            dot(m, sx, sy, 0xffffff);
            for d in [-1, 1] {
                dot(m, sx + d, sy, 0xff99ec);
                dot(m, sx, sy + d, 0xff99ec);
            }
        }
    }
    for i in 0..64 {
        let hill = 22 + ((i + t) % 32).abs_diff(16) / 4;
        m.rect(i, hill, 1, 32 - hill, 0x44318a);
        let edge = 27 + ((i + 2 * t) % 24).abs_diff(12) / 6;
        m.rect(i, edge, 1, 32 - edge, 0x201344);
        m.0[edge][i] = 0x8550cf;
        if (i + 4 * t) % 16 < 3 {
            m.0[31][i] = 0xe585ec;
        }
    }

    // Silver tail streaming back from the croup.
    for d in 0..17 {
        let curl = [0, 1, 2, 1, 0, -1, -2, -1][(t + 8 - d / 3) % 8];
        let top = 13 + y + curl * (d as i32).min(5) / 5 + (d as i32 - 3).max(0) / 3;
        for (i, c) in [0xf8efff, 0x7af6ff, 0x699eff, 0xb07fff, 0xff7ac9]
            .into_iter()
            .enumerate()
        {
            if d + i < 17 {
                dot(m, x + 3 - d as i32, top + i as i32, c);
            }
        }
    }

    gallop(m, x, y, stride);
    // Arched neck, tucked flank, hindquarters, and a long tapered muzzle.
    let coat = [
        0x181139, 0xffffff, 0xcedbff, 0xa595e8, 0xffacda, 0x7bdeff, 0x7488ed, 0xe89eff,
    ];
    sprite(
        m,
        x,
        y + 2,
        &[
            "........................1..2",
            "........................11.2",
            ".......................5111121",
            ".....................5511111111",
            "...................5561111110011",
            "..................567111112110111",
            ".................56671111121111112",
            "................5677111111221111112",
            "....11111......56711111112..22111200",
            "..111111111111571111111112.....22242",
            ".111111111111111111111112.......232",
            ".111122111111111111111112",
            "1111221111111111111111112",
            "1111211111111111111111122",
            "111121111111111111211112",
            "211112111111111112211112",
            ".2111122211111222221112",
            "..21112..2222222...2112",
            "...2112.............212",
        ],
        &coat,
    );
    // Flowing strands behind the poll.
    for d in 0..13 {
        let curl = [0, 0, 1, 1, 0, 0, -1, -1][(t + 8 - d / 2) % 8];
        for (strand, c) in [0x89faff, 0x8e92ff, 0xeb87fb].into_iter().enumerate() {
            if d + strand < 13 {
                dot(
                    m,
                    x + 23 - d as i32,
                    y + 4 + d as i32 / 4 + curl + strand as i32,
                    c,
                );
            }
        }
    }
    for i in 0..9 {
        let hx = x + 38 - i;
        let hy = y + i * 2 / 3;
        dot(m, hx, hy, 0xfff9ad);
        if i >= 3 {
            dot(m, hx, hy + 1, if i % 2 == 0 { 0xffae38 } else { 0xffe66e });
        }
    }
    if stride < 3 {
        for d in -1..=1 {
            dot(m, x + 38 + d, y, 0xffffff);
            dot(m, x + 38, y + d, 0xffffff);
        }
    }
}

fn gallop(m: &mut Matrix, x: i32, y: i32, stride: usize) {
    // Knee/hock and hoof positions relative to the shoulder and hip.
    // The hooves travel backward along the ground during the planted phase.
    let front = [
        (6, 4, 12, 8),
        (5, 5, 9, 11),
        (2, 6, 4, 12),
        (-1, 6, -1, 12),
        (-3, 5, -6, 11),
        (0, 5, -5, 8),
        (4, 4, 0, 7),
        (6, 3, 7, 6),
    ];
    let rear = [
        (-5, 3, -12, 7),
        (-5, 5, -9, 9),
        (-2, 6, -4, 10),
        (1, 5, 3, 9),
        (3, 5, 8, 11),
        (1, 6, 4, 13),
        (-3, 6, -2, 13),
        (-5, 5, -8, 11),
    ];
    for (hip, pose, coat, hoof) in [
        (5, rear[(stride + 1) % 8], 0x9489dc, 0xbc7183),
        (21, front[(stride + 1) % 8], 0x9489dc, 0xbc7183),
        (5, rear[stride], 0xe4eaff, 0xffbf57),
        (21, front[stride], 0xffffff, 0xffd26a),
    ] {
        let (kx, ky, fx, fy) = pose;
        let origin = (x + hip, 17 + y);
        let joint = (origin.0 + kx, origin.1 + ky);
        let foot = (origin.0 + fx, origin.1 + fy);
        for ((ax, ay), (bx, by), width) in [(origin, joint, 3), (joint, foot, 2)] {
            let n = i32::max(i32::abs(bx - ax), i32::abs(by - ay));
            for i in 0..=n {
                for w in 0..width {
                    dot(m, ax + (bx - ax) * i / n + w, ay + (by - ay) * i / n, coat);
                }
            }
        }
        for i in 0..3 {
            dot(m, foot.0 + i, foot.1, hoof);
        }
    }
}

pub const BLINK_INTERVAL: u64 = 10_000;

pub fn eyes(m: &mut Matrix, ms: u64) {
    let phase = ms % BLINK_INTERVAL;
    let blink = (phase.abs_diff(520).saturating_sub(36) / 11).min(9) as usize + 1;
    // Mostly watch one side. Change focus under closed lids and briefly
    // glance up, widening the eyes a pixel before settling again.
    let cycle = ms % (2 * BLINK_INTERVAL);
    let side = if (520..BLINK_INTERVAL + 520).contains(&cycle) {
        -1
    } else {
        1
    };
    let glance = match phase {
        3800..3950 | 5250..5400 => 1,
        3950..5250 => 2,
        _ => 0,
    };
    let dx = side * (3 - glance);
    let half_height = blink + usize::from(glance == 2);
    for x in [9, 37] {
        m.rect(x, 16 - half_height, 18, 2 * half_height, 0xffffff);
        if blink > 1 {
            let pupil = blink / 2;
            let center = 16 - glance as usize;
            m.rect(
                (x as i32 + 5 + dx) as usize,
                center - pupil,
                8,
                2 * pupil,
                0,
            );
        }
    }
}

pub fn frogs(m: &mut Matrix, ms: u64) {
    let t = (ms / 100 % 192) as i32;
    m.rect(0, 0, 64, 32, 0x081d38);
    for i in 0..25 {
        let x = (i * 27 + t / 3) % 64;
        for dx in 0..4 {
            dot(
                m,
                x + dx,
                2 + i * 11 % 30,
                if i % 3 == 0 { 0x197e95 } else { 0x0d455d },
            );
        }
    }
    for x in [2, 6, 55, 60] {
        let y = 2 + x % 5;
        m.rect(x, y + 3, 1, 11, 0x228061);
        m.rect(x - 1, y, 2, 5, 0xd96036);
        m.rect(x - 1, y, 1, 3, 0xffac41);
    }
    // The pair trade calls every 1.2 s, puffing out their throat sacs.
    for (i, x) in [16, 45].into_iter().enumerate() {
        let age = (t + i as i32 * 12) % 24;
        let y = if i == 0 { 9 } else { 5 } + [0, 1, 1, 0, 0, -1, -1, 0][age as usize / 3];
        let green = if i == 0 { 0x94ec48 } else { 0x39e5af };
        let ink = [
            0x081526, green, 0x229648, 0xfffbb7, 0xff8577, 0xffffff, 0x14794c,
        ];
        for (dy, w) in [15, 21, 25, 27, 27, 25, 21, 15].into_iter().enumerate() {
            for dx in -(w / 2)..=w / 2 {
                if dx + (dy as i32) < 14 || dy > 5 {
                    dot(
                        m,
                        x + dx,
                        y + 12 + dy as i32,
                        if dy == 7 { 0x116643 } else { 0x279c61 },
                    );
                }
            }
        }
        sprite(
            m,
            x - 10,
            y,
            &[
                "....11111...11111....",
                "...155555111555551...",
                "...150055111500551...",
                "...150055111500551...",
                "..11111111111111111..",
                ".1111111101011111111.",
                ".1144000000000004411.",
                "..11111111111111111..",
                "...222233333332222...",
                ".1111223333333221111.",
                "111112333333333211111",
                "112222333333333222211",
                "122111223333322111221",
                ".26111126666662111162",
                "...1.1.1.....1.1.1...",
            ],
            &ink,
        );
        if age == 17 {
            for dx in [4, 12] {
                m.rect((x - 10 + dx) as usize, (y + 1) as usize, 5, 3, green);
                m.rect((x - 10 + dx) as usize, (y + 3) as usize, 5, 1, 0x081526);
            }
        }
        if age < 9 {
            let swell = 4 - (4 - age).abs();
            for dy in 0..5 + swell {
                let w = 3 + swell / 2 - (dy - 2 - swell / 2).abs() / 2;
                for dx in -w..=w {
                    dot(m, x + dx, y + 8 + dy, 0xffeb89);
                }
            }
            sprite(
                m,
                x + 8 + age / 3,
                y - 2 - age / 2,
                &[".333", ".3..", ".3..", "33..", "33.."],
                &ink,
            );
        }
    }
    for (x, y) in [(31, 24), (52, 27), (10, 3)] {
        sprite(
            m,
            x,
            y,
            &["...1...", ".2.1.2.", "1221221", ".23332.", "..444.."],
            &[0, 0xffb2cc, 0xed5292, 0xffca46, 0x0da16d],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animal_scenes_move_and_stay_on_panel() {
        for draw in [unicorn, eyes, frogs] {
            let mut first = Matrix::default();
            draw(&mut first, 0);
            let mut next = Matrix::default();
            draw(&mut next, 520);
            assert!(next != first);
            for ms in (0..64000).step_by(80).chain([u64::MAX]) {
                let mut m = Matrix::default();
                draw(&mut m, ms);
                assert!(m.0.as_flattened().iter().any(|&p| p != 0));
            }
        }
    }
}
