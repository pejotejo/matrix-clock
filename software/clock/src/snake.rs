use crate::{
    Turn,
    matrix::{AMBER, HEIGHT, MINT, Matrix, RED, WIDTH},
};

const INITIAL_LEN: usize = 3;
const PITCH: usize = 4;
const COLS: usize = WIDTH / PITCH;
const ROWS: usize = HEIGHT / PITCH;
const CELLS: usize = COLS * ROWS;
const STEP_MS: u64 = 240;

// A 16×8 grid allows the entire body to fit in 128 bytes.
const _: () = assert!(CELLS <= 256);

pub struct Snake {
    cells: [u8; CELLS],
    len: usize,
    food: u8,
    direction: usize,
    turns: heapless::Deque<Turn, 3>,
    next_move: Option<u64>,
    finished: bool,
}

impl Default for Snake {
    fn default() -> Self {
        let mut cells = [0; CELLS];
        let head = (COLS * (ROWS / 2) + COLS / 4) as u8;
        cells[..3].copy_from_slice(&[head, head - 1, head - 2]);
        Self {
            cells,
            len: INITIAL_LEN,
            food: head + 4,
            direction: 0,
            turns: heapless::Deque::new(),
            next_move: None,
            finished: false,
        }
    }
}

impl Snake {
    pub fn press(&mut self, ms: u64) {
        if self.finished {
            *self = Self::default();
        }
        if self.next_move.is_some() {
            self.pause();
        } else {
            self.next_move = Some(ms + STEP_MS);
        }
    }

    pub fn pause(&mut self) {
        self.next_move = None;
        self.turns.clear();
    }

    pub fn turn(&mut self, turn: Turn) {
        // Apply rapid clicks on successive cells. Limit how far a fast spin can steer ahead.
        if !self.finished {
            let _ = self.turns.push_back(turn);
        }
    }

    pub fn tick(&mut self, ms: u64) {
        if self.next_move.is_none_or(|due| ms < due) {
            return;
        }
        if let Some(turn) = self.turns.pop_front() {
            self.direction = turn.step(self.direction, 4);
        }
        let current = usize::from(self.cells[0]);
        let (x, y) = (current % COLS, current / COLS);
        let head = match self.direction {
            0 => y * COLS + (x + 1) % COLS,
            1 => ((y + 1) % ROWS) * COLS + x,
            2 => y * COLS + (x + COLS - 1) % COLS,
            _ => ((y + ROWS - 1) % ROWS) * COLS + x,
        } as u8;
        let grow = head == self.food;
        // A non-growing snake can move into the departing tail's cell.
        let retained = self.len - usize::from(!grow);
        if self.cells[..retained].contains(&head) {
            self.finished = true;
            self.pause();
            return;
        }
        self.cells.copy_within(..retained, 1);
        self.cells[0] = head;
        self.len = retained + 1;
        if self.len == CELLS {
            self.finished = true;
            self.pause();
            return;
        }
        if grow {
            let mut food = (usize::from(head) * 37 + ms as usize % CELLS) % CELLS;
            while self.cells[..self.len].contains(&(food as u8)) {
                food = (food + 1) % CELLS;
            }
            self.food = food as u8;
        }
        self.next_move = Some(ms + STEP_MS);
    }

    pub fn draw(&self, matrix: &mut Matrix, ms: u64) {
        if self.finished {
            let score = (self.len - INITIAL_LEN) as u8;
            let digits = [
                b'0' + score / 100,
                b'0' + score / 10 % 10,
                b'0' + score % 10,
            ];
            let skip = if score < 10 {
                2
            } else if score < 100 {
                1
            } else {
                0
            };
            matrix.small(13, 4, b"GAME OVER", RED);
            matrix.small(8, 18, b"SCORE", MINT);
            matrix.text(36 + 3 * skip, 17, &digits[skip..], AMBER);
            return;
        }
        let mut paint = |cell: u8, color| {
            let i = usize::from(cell);
            matrix.rect((i % COLS) * PITCH, (i / COLS) * PITCH, 3, 3, color);
        };
        paint(self.food, RED);
        for &cell in &self.cells[..self.len] {
            paint(cell, MINT);
        }
        if self.next_move.is_some() || ms % 800 < 400 {
            paint(self.cells[0], AMBER);
        }
    }

    pub fn hint(&self) -> &'static str {
        if self.finished {
            "Press to restart"
        } else if self.next_move.is_some() {
            "Turn to steer · Press to pause"
        } else {
            "Press to play · Turn to steer"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_turns_each_get_a_cell_even_after_a_late_tick() {
        let mut game = Snake::default();
        game.press(0);
        let head = game.cells[0];
        game.turn(Turn::Right);
        game.turn(Turn::Left);
        game.tick(STEP_MS + 80);
        assert_eq!(game.cells[0], head + COLS as u8);
        game.tick(STEP_MS * 2 + 80);
        assert_eq!(game.cells[0], head + COLS as u8 + 1);
        game.turn(Turn::Left);
        game.turn(Turn::Left);
        game.tick(STEP_MS * 3 + 80);
        game.tick(STEP_MS * 4 + 80);
        assert_eq!(game.cells[0], head);
        assert!(!game.finished);
    }

    #[test]
    fn score_counts_food_and_resets_after_a_collision() {
        let mut game = Snake::default();
        game.press(0);
        for i in 1..=4 {
            game.tick(STEP_MS * i);
        }
        // Grow once more, then curl into the body in three distinct moves.
        game.food = game.cells[0] + 1;
        game.tick(STEP_MS * 5);
        for i in 6..=8 {
            game.turn(Turn::Right);
            game.tick(STEP_MS * i);
        }
        assert!(game.finished);
        let mut frame = Matrix::default();
        game.draw(&mut frame, STEP_MS * 8);
        let mut score = Matrix::default();
        score.text(42, 17, b"2", AMBER);
        for y in 17..24 {
            assert_eq!(frame.0[y][36..53], score.0[y][36..53]);
        }
        game.press(STEP_MS * 9);
        assert!(!game.finished);
        assert_eq!(game.len, INITIAL_LEN);
    }
}
