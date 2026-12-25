use crate::{
    Turn,
    matrix::{ACCENT, MUTED, Matrix, WHITE},
};

// The wheel advances one hour mark per click. Each dial locks at twelve.
const TIPS: [(i32, i32); 12] = [
    (0, -5),
    (3, -4),
    (4, -3),
    (5, 0),
    (4, 3),
    (3, 4),
    (0, 5),
    (-3, 4),
    (-4, 3),
    (-5, 0),
    (-4, -3),
    (-3, -4),
];

pub(crate) struct Safe {
    positions: [usize; 3],
    current: usize,
}

impl Safe {
    pub fn new(mut seed: u32) -> Self {
        // Vary the starting angles by occurrence, with no dial already aligned.
        let positions = core::array::from_fn(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            1 + (seed >> 16) as usize % (TIPS.len() - 1)
        });
        Self {
            positions,
            current: 0,
        }
    }

    pub fn turn(&mut self, turn: Turn) {
        let angle = &mut self.positions[self.current];
        *angle = turn.step(*angle, TIPS.len());
    }

    pub fn aligned(&self) -> bool {
        self.positions[self.current] == 0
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
        for (i, x) in [10, 31, 52].into_iter().enumerate() {
            let ink = match i.cmp(&self.current) {
                core::cmp::Ordering::Less => WHITE,
                core::cmp::Ordering::Equal => ACCENT,
                core::cmp::Ordering::Greater => 0x555555,
            };
            for dy in -8..=8 {
                for dx in -8..=8 {
                    if (49..=72).contains(&(dx * dx + dy * dy)) {
                        m.0[(16 + dy) as usize][(x + dx) as usize] = ink;
                    }
                }
            }
            if i < self.current {
                m.glyph(x as usize - 2, 13, [0, 0, 1, 2, 20, 8, 0], 1, WHITE);
                continue;
            }
            let pointer = if i == self.current { WHITE } else { MUTED };
            m.rect(x as usize - 1, 8, 3, 2, pointer);
            let (dx, dy) = TIPS[self.positions[i]];
            for step in 0..=5 {
                let px = x + dx * step / 5;
                let py = 16 + dy * step / 5;
                m.rect(px as usize, py as usize, 2, 2, pointer);
            }
        }
        if self.aligned() {
            m.small(8, 26, b"PUSH TO LOCK", WHITE);
        } else {
            m.small(7, 26, b"ALIGN AT TOP", WHITE);
        }
    }
}
