//! Logical RGB pixels in row-major order. The panel driver owns wiring and scan order.
pub const WIDTH: usize = 64;
pub const HEIGHT: usize = 32;
pub const ACCENT: u32 = 0xff3838;
pub const WHITE: u32 = 0xffffff;
pub const MUTED: u32 = 0x999999;

// Game artwork uses its own palette.
pub const AMBER: u32 = 0xffaa44;
pub const MINT: u32 = 0x46f6bb;
pub const RED: u32 = 0xff5147;
pub const BLUE: u32 = 0x61bfff;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Matrix(pub [[u32; WIDTH]; HEIGHT]);

impl Default for Matrix {
    fn default() -> Self {
        Self([[0; WIDTH]; HEIGHT])
    }
}

// Clip moving sprites as they cross the panel edges.
pub(crate) fn dot(m: &mut Matrix, x: i32, y: i32, color: u32) {
    if let Some(row) = m.0.get_mut(y as usize)
        && let Some(pixel) = row.get_mut(x as usize)
    {
        *pixel = color;
    }
}

impl Matrix {
    // Stretch the midtones around 128. Anchor black and white so changing
    // contrast doesn't change the panel's maximum brightness.
    pub(crate) fn adjust_contrast(&mut self, offset: i8) {
        if offset == 0 {
            return;
        }
        let channel = |value: u8| {
            let v = i16::from(value);
            let slope = if v < 128 {
                -v.min(128 - v)
            } else {
                (v - 128).min(255 - v)
            };
            (v + slope * i16::from(offset) / 6) as u8
        };
        for pixel in self.0.as_flattened_mut() {
            let [_, r, g, b] = pixel.to_be_bytes();
            if r == g && g == b && r >= 32 {
                // Dim gray details must still light at least one bitplane.
                *pixel = u32::from(channel(r).max(32)) * 0x010101;
            } else {
                // Allow 1/8 darkening, then restore a fifth of any further blue loss.
                let mut blue = channel(b);
                if b > r.max(g) {
                    blue += (b - b / 8).saturating_sub(blue) / 5;
                }
                *pixel = u32::from_be_bytes([0, channel(r), channel(g), blue]);
            }
        }
    }

    pub(crate) fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        for row in &mut self.0[y..y + h] {
            row[x..x + w].fill(color);
        }
    }

    /// The low five bits of each row form one glyph, most significant pixel first.
    pub(crate) fn glyph(&mut self, x: usize, y: usize, rows: [u8; 7], scale: usize, color: u32) {
        for (dy, row) in rows.into_iter().enumerate() {
            for dx in 0..5 {
                if row & (16 >> dx) != 0 {
                    self.rect(x + dx * scale, y + dy * scale, scale, scale, color);
                }
            }
        }
    }

    pub(crate) fn text(&mut self, x: usize, y: usize, text: &[u8], color: u32) {
        for (i, &c) in text.iter().enumerate() {
            self.glyph(x + i * 6, y, glyph(c), 1, color);
        }
    }

    pub(crate) fn time(&mut self, time: Option<(u8, u8)>, y: usize, color: u32) {
        let digits = time.map_or([b'-'; 4], |(h, m)| {
            [b'0' + h / 10, b'0' + h % 10, b'0' + m / 10, b'0' + m % 10]
        });
        for (x, digit) in [5, 17, 37, 49].into_iter().zip(digits) {
            self.glyph(x, y, glyph(digit), 2, color);
        }
        self.rect(31, y + 3, 2, 2, color);
        self.rect(31, y + 9, 2, 2, color);
    }

    pub(crate) fn bell(&mut self, x: usize, color: u32) {
        self.glyph(x, 3, [4, 14, 14, 14, 31, 0, 4], 1, color);
    }
}

// One small 5×7 alphabet for both the large face and the status line.
pub(crate) fn glyph(c: u8) -> [u8; 7] {
    match c {
        b'0' => [14, 17, 17, 17, 17, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b':' => [0, 4, 0, 0, 0, 4, 0],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'.' => [0, 0, 0, 0, 0, 6, 6],
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 14],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'J' => [7, 2, 2, 2, 2, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 25, 21, 19, 19, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 21, 10],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        _ => [0; 7],
    }
}

// Three 5-pixel rows of text fit below a page heading, even at 1:16 scan.
impl Matrix {
    pub(crate) fn small(&mut self, mut x: usize, y: usize, text: &[u8], color: u32) {
        for c in text {
            // Reserve two extra columns for diagonals that would merge at 3px.
            let c = c.to_ascii_uppercase();
            let width = if matches!(c, b'M' | b'N' | b'W') {
                5
            } else {
                3
            };
            let rows = match c {
                b'0' => [7, 5, 5, 5, 7],
                b'1' => [2, 6, 2, 2, 7],
                b'2' => [7, 1, 7, 4, 7],
                b'3' => [7, 1, 7, 1, 7],
                b'4' => [5, 5, 7, 1, 1],
                b'5' => [7, 4, 7, 1, 7],
                b'6' => [7, 4, 7, 5, 7],
                b'7' => [7, 1, 2, 2, 2],
                b'8' => [7, 5, 7, 5, 7],
                b'9' => [7, 5, 7, 1, 7],
                b'A' => [2, 5, 7, 5, 5],
                b'B' => [6, 5, 6, 5, 6],
                b'C' => [3, 4, 4, 4, 3],
                b'D' => [6, 5, 5, 5, 6],
                b'E' => [7, 4, 6, 4, 7],
                b'F' => [7, 4, 6, 4, 4],
                b'G' => [3, 4, 5, 5, 3],
                b'H' => [5, 5, 7, 5, 5],
                b'I' => [7, 2, 2, 2, 7],
                b'J' => [1, 1, 1, 5, 2],
                b'K' => [5, 5, 6, 5, 5],
                b'L' => [4, 4, 4, 4, 7],
                b'M' => [17, 27, 21, 17, 17],
                b'N' => [17, 25, 21, 19, 17],
                b'O' => [2, 5, 5, 5, 2],
                b'P' => [6, 5, 6, 4, 4],
                b'Q' => [2, 5, 5, 7, 3],
                b'R' => [6, 5, 6, 5, 5],
                b'S' => [3, 4, 2, 1, 6],
                b'T' => [7, 2, 2, 2, 2],
                b'U' => [5, 5, 5, 5, 7],
                b'V' => [5, 5, 5, 5, 2],
                b'W' => [17, 17, 21, 27, 17],
                b'X' => [5, 5, 2, 5, 5],
                b'Y' => [5, 5, 2, 2, 2],
                b'Z' => [7, 1, 2, 4, 7],
                b':' => [0, 2, 0, 2, 0],
                b'-' => [0, 0, 7, 0, 0],
                b'>' => [4, 2, 1, 2, 4],
                b'/' => [1, 1, 2, 4, 4],
                b'.' => [0, 0, 0, 0, 2],
                _ => [0; 5],
            };
            for (dy, row) in rows.into_iter().enumerate() {
                for dx in 0..width {
                    if row & (1 << (width - 1 - dx)) != 0 {
                        self.0[y + dy][x + dx] = color;
                    }
                }
            }
            x += width + 1;
        }
    }
}

pub(crate) fn sprite(m: &mut Matrix, x: i32, y: i32, rows: &[&str], palette: &[u32]) {
    for (dy, row) in rows.iter().enumerate() {
        for (dx, pixel) in row.bytes().enumerate() {
            if pixel != b'.' {
                dot(
                    m,
                    x + dx as i32,
                    y + dy as i32,
                    palette[(pixel - b'0') as usize],
                );
            }
        }
    }
}
