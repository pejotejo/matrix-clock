use crate::{
    Turn,
    matrix::{ACCENT, MUTED, Matrix, WHITE},
};

// One click per hour mark, clockwise from twelve.
const RIM: [(i32, i32); 12] = [
    (0, -8),
    (4, -7),
    (7, -4),
    (8, 0),
    (7, 4),
    (4, 7),
    (0, 8),
    (-4, 7),
    (-7, 4),
    (-8, 0),
    (-7, -4),
    (-4, -7),
];

pub(crate) struct Safe {
    positions: [usize; 3],
    targets: [usize; 3],
    current: usize,
}

impl Safe {
    pub fn new(mut seed: u32) -> Self {
        let mut pick = |count| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % count
        };
        // Sample three distinct marks from one through eleven without replacement.
        let mut marks: [usize; RIM.len() - 1] = core::array::from_fn(|i| i + 1);
        let targets = core::array::from_fn(|i| {
            let j = i + pick(marks.len() - i);
            marks.swap(i, j);
            marks[i]
        });
        let positions = targets.map(|target| (target + 1 + pick(marks.len())) % RIM.len());
        Self {
            positions,
            targets,
            current: 0,
        }
    }

    pub fn turn(&mut self, turn: Turn) {
        let angle = &mut self.positions[self.current];
        *angle = turn.step(*angle, RIM.len());
    }

    pub fn aligned(&self) -> bool {
        self.positions[self.current] == self.targets[self.current]
    }

    pub fn confirm(&mut self) -> bool {
        if self.aligned() {
            if self.current == self.positions.len() - 1 {
                return true;
            }
            self.current += 1;
        }
        false
    }

    pub fn draw(&self, m: &mut Matrix, time: &[u8]) {
        m.small(2, 1, time, WHITE);
        let mut title = *b"SAFE 1/3";
        title[5] += self.current as u8;
        m.small(31, 1, &title, ACCENT);
        const Y: i32 = 19;
        for (i, x) in [10, 31, 52].into_iter().enumerate() {
            let ink = match i.cmp(&self.current) {
                core::cmp::Ordering::Less => WHITE,
                core::cmp::Ordering::Equal => ACCENT,
                core::cmp::Ordering::Greater => 0x555555,
            };
            let aligned = i == self.current && self.aligned();
            for dy in -8..=8 {
                for dx in -8..=8 {
                    let distance_sq = dx * dx + dy * dy;
                    if distance_sq <= 72 && (distance_sq >= 49 || aligned) {
                        m.0[(Y + dy) as usize][(x + dx) as usize] = ink;
                    }
                }
            }
            if i < self.current {
                m.glyph(
                    x as usize - 2,
                    Y as usize - 3,
                    [0, 0, 1, 2, 20, 8, 0],
                    1,
                    WHITE,
                );
                continue;
            }
            let (tx, ty) = RIM[self.targets[i]];
            m.rect((x + tx - 1) as usize, (Y + ty - 1) as usize, 3, 3, WHITE);
            let pointer = if i == self.current { WHITE } else { MUTED };
            let (dx, dy) = RIM[self.positions[i]];
            let length = if aligned { 8 } else { 5 };
            for step in 0..=length {
                let px = x + dx * step / 8;
                let py = Y + dy * step / 8;
                m.rect(px as usize, py as usize, 2, 2, pointer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ring_has_a_distinct_target_and_starts_unaligned() {
        let mut seen = [false; RIM.len()];
        for seed in 0..128 {
            let mut safe = Safe::new(seed);
            for i in 0..3 {
                let target = safe.targets[i];
                assert_ne!(target, 0);
                assert!(!safe.targets[..i].contains(&target));
                seen[target] = true;
                assert!(!safe.aligned());
                assert!(!safe.confirm());
                for _ in 0..RIM.len() {
                    let mut frame = Matrix::default();
                    safe.draw(&mut frame, b"07:00");
                    assert!(frame.0[29..].as_flattened().iter().all(|&p| p == 0));
                    if safe.aligned() {
                        break;
                    }
                    safe.turn(Turn::Right);
                }
                assert!(safe.aligned());
                assert_eq!(safe.confirm(), i == 2);
            }
        }
        assert!(seen[1..].iter().all(|&used| used));
    }
}
