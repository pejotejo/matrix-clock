//! Clear a row to let loose tiles fall into gaps and trigger chain bonuses.
use crate::{
    Turn,
    matrix::{AMBER, BLUE, MINT, Matrix, RED},
};

const COLS: usize = 11;
const ROWS: usize = 10;

#[derive(Clone, Copy)]
struct Shape {
    color: u32,
    offsets: &'static [(i8, i8)],
}

const SHAPES: [Shape; 5] = [
    Shape {
        color: MINT,
        offsets: &[(0, 0), (1, 0), (0, 1)],
    },
    Shape {
        color: 0xff809c,
        offsets: &[(0, 0), (1, 0)],
    },
    Shape {
        color: AMBER,
        offsets: &[(-1, 0), (0, 0), (1, 0)],
    },
    Shape {
        color: 0xbc84ff,
        offsets: &[(-1, 0), (0, 0), (1, 0), (0, -1), (0, 1)],
    },
    Shape {
        color: BLUE,
        offsets: &[(-1, 1), (-1, 0), (0, 0), (1, 0), (1, 1)],
    },
];

#[derive(Clone, Copy)]
struct Piece {
    shape: Shape,
    x: i8,
    y: i8,
    rotation: u8,
}

impl Piece {
    fn spawn(shape: Shape) -> Self {
        Self {
            shape,
            x: (COLS / 2) as i8,
            y: 1,
            rotation: 0,
        }
    }

    fn cells(self) -> impl Iterator<Item = (i8, i8)> {
        self.shape.offsets.iter().map(move |&(mut dx, mut dy)| {
            for _ in 0..self.rotation {
                (dx, dy) = (-dy, dx);
            }
            (self.x + dx, self.y + dy)
        })
    }

    fn below(self) -> Self {
        Self {
            y: self.y + 1,
            ..self
        }
    }
}

#[derive(PartialEq, Eq)]
enum Play {
    Paused,
    Falling(u64),
    Over,
}

pub struct Blocks {
    board: [[u32; COLS]; ROWS],
    piece: Piece,
    next: Shape,
    play: Play,
    score: u16,
    seed: u32,
}

impl Default for Blocks {
    fn default() -> Self {
        Self {
            board: [[0; COLS]; ROWS],
            piece: Piece::spawn(SHAPES[0]),
            next: SHAPES[1],
            play: Play::Paused,
            score: 0,
            seed: 0,
        }
    }
}

impl Blocks {
    fn fits(&self, piece: Piece) -> bool {
        piece.cells().all(|(x, y)| {
            (x as usize) < COLS && (y as usize) < ROWS && self.board[y as usize][x as usize] == 0
        })
    }

    pub fn turn(&mut self, turn: Turn) {
        let dx = match turn {
            Turn::Left => -1,
            Turn::Right => 1,
        };
        let shifted = Piece {
            x: self.piece.x + dx,
            ..self.piece
        };
        if matches!(self.play, Play::Falling(_)) && self.fits(shifted) {
            self.piece = shifted;
        }
    }

    pub fn press(&mut self, ms: u64) {
        if self.play == Play::Over {
            *self = Self::default();
        }
        if self.play == Play::Paused {
            self.seed ^= ms as u32;
            self.schedule(ms);
        } else {
            self.pause();
        }
    }

    pub fn rotate(&mut self, turn: Turn) {
        if !matches!(self.play, Play::Falling(_)) {
            return;
        }
        // A sideways nudge allows rotation against either wall.
        for dx in [0, -1, 1] {
            let rotated = Piece {
                rotation: turn.step(self.piece.rotation as usize, 4) as u8,
                x: self.piece.x + dx,
                ..self.piece
            };
            if self.fits(rotated) {
                self.piece = rotated;
                return;
            }
        }
    }

    pub fn pause(&mut self) {
        if self.play != Play::Over {
            self.play = Play::Paused;
        }
    }

    fn schedule(&mut self, ms: u64) {
        self.play = Play::Falling(ms + 340 - u64::from(self.score / 2).min(180));
    }

    pub fn tick(&mut self, ms: u64) {
        if !matches!(self.play, Play::Falling(due) if ms >= due) {
            return;
        }
        let below = self.piece.below();
        if self.fits(below) {
            self.piece = below;
        } else {
            for (x, y) in self.piece.cells() {
                self.board[y as usize][x as usize] = self.piece.shape.color;
            }
            self.score = self.score.saturating_add(1);
            self.clear_rows();
            self.piece = Piece::spawn(self.next);
            if !self.fits(self.piece) {
                self.play = Play::Over;
                return;
            }
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            self.next = SHAPES[(self.seed >> 16) as usize % SHAPES.len()];
        }
        self.schedule(ms);
    }

    fn clear_rows(&mut self) {
        let mut bonus = 25;
        while let Some(row) = self.board.iter().position(|row| !row.contains(&0)) {
            self.board[row].fill(0);
            self.score = self.score.saturating_add(bonus);
            bonus += 25;
            // Each column settles independently. Newly completed rows also score.
            for x in 0..COLS {
                let mut dst = ROWS;
                for y in (0..ROWS).rev() {
                    if self.board[y][x] != 0 {
                        dst -= 1;
                        self.board[dst][x] = self.board[y][x];
                    }
                }
                for row in &mut self.board[..dst] {
                    row[x] = 0;
                }
            }
        }
    }

    pub fn draw(&self, m: &mut Matrix, ms: u64) {
        let border = if self.play == Play::Over {
            RED
        } else {
            0x37658a
        };
        m.rect(2, 0, COLS * 3 + 2, ROWS * 3 + 2, border);
        m.rect(3, 1, COLS * 3, ROWS * 3, 0);
        for (y, row) in self.board.iter().enumerate() {
            for (x, &color) in row.iter().enumerate() {
                if color != 0 {
                    tile(m, 3 + 3 * x, 1 + 3 * y, color);
                }
            }
        }
        if self.play == Play::Over {
            m.rect(4, 8, 31, 16, 0);
            m.small(11, 10, b"GAME", RED);
            m.small(12, 17, b"OVER", RED);
        } else if self.play == Play::Paused {
            m.rect(4, 11, 31, 9, 0);
            m.small(10, 13, b"PAUSE", AMBER);
        } else {
            let mut landing = self.piece;
            while self.fits(landing.below()) {
                landing = landing.below();
            }
            for (x, y) in landing.cells() {
                m.0[2 + 3 * y as usize][4 + 3 * x as usize] =
                    if ms % 800 < 400 { BLUE } else { 0x306394 };
            }
            for (x, y) in self.piece.cells() {
                tile(
                    m,
                    3 + 3 * x as usize,
                    1 + 3 * y as usize,
                    self.piece.shape.color,
                );
            }
        }
        let mut digits = [b'0'; 5];
        let mut score = self.score;
        for digit in digits.iter_mut().rev() {
            *digit += (score % 10) as u8;
            score /= 10;
        }
        m.small(41, 1, b"SCORE", BLUE);
        m.small(41, 8, &digits, AMBER);
        m.small(43, 16, b"NEXT", BLUE);
        for &(x, y) in self.next.offsets {
            tile(
                m,
                (49 + x * 3) as usize,
                (25 + y * 3) as usize,
                self.next.color,
            );
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.play {
            Play::Paused => "Press to resume · Back to games",
            Play::Falling(_) => "Turn to move · 1 / 3 rotate · Press to pause",
            Play::Over => "Press to restart",
        }
    }
}

fn tile(m: &mut Matrix, x: usize, y: usize, color: u32) {
    m.rect(x, y, 3, 3, (color & 0xfcfcfc) >> 2);
    m.rect(x, y, 2, 2, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_rotation_stays_inside_and_pause_freezes_gravity() {
        let mut game = Blocks {
            piece: Piece::spawn(SHAPES[2]),
            ..Default::default()
        };
        game.press(0);
        game.rotate(Turn::Right);
        for _ in 0..COLS {
            game.turn(Turn::Left);
        }
        assert_eq!(game.piece.x, 0);
        game.rotate(Turn::Right);
        assert_eq!(game.piece.x, 1);
        assert_eq!(game.piece.rotation, 2);
        game.pause();
        game.tick(5000);
        assert_eq!(game.piece.y, 1);
        game.press(5000);
        game.tick(5340);
        assert_eq!(game.piece.y, 2);
        assert_eq!(game.piece.rotation, 2);
    }

    #[test]
    fn loose_tiles_fill_gaps_for_a_second_clear() {
        let mut game = Blocks::default();
        game.board[ROWS - 1].fill(MINT);
        for x in 0..COLS {
            game.board[ROWS - 2 - x % 2][x] = BLUE;
        }
        game.board[0][3] = RED;
        game.clear_rows();
        assert_eq!(game.score, 25 + 50);
        assert_eq!(game.board[ROWS - 1][3], RED);
        assert_eq!(game.board.iter().flatten().filter(|&&c| c != 0).count(), 1);
    }

    #[test]
    fn locked_piece_can_block_spawn_and_restart_resets_the_board() {
        let mut game = Blocks::default();
        game.press(0);
        game.board[3][COLS / 2] = RED;
        game.tick(340);
        assert!(game.play == Play::Over);
        game.draw(&mut Matrix::default(), 340);
        game.pause();
        game.press(500);
        assert_eq!(game.score, 0);
        assert_eq!(game.board, [[0; COLS]; ROWS]);
        assert!(matches!(game.play, Play::Falling(_)));
    }
}
