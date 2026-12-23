//! Indexed frames from the original matrix demos, two pixels per byte.
use crate::matrix::{HEIGHT, Matrix, WIDTH};

const PALETTE: [u32; 16] = [
    0, 0xaa0000, 0xff0000, 0xff5500, 0xffaa00, 0xffffff, 0xff55aa, 0x00ffff, 0xaa00ff, 0x000055,
    0xff00aa, 0x0055ff, 0x005555, 0x00ff55, 0x550055, 0x55aaff,
];

const SIZE: usize = WIDTH * HEIGHT / 2;

fn draw(matrix: &mut Matrix, bytes: &[u8], frame: u64) {
    let start = (frame % (bytes.len() / SIZE) as u64) as usize * SIZE;
    for (pair, &value) in matrix
        .0
        .as_flattened_mut()
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(&bytes[start..start + SIZE])
    {
        pair[0] = PALETTE[usize::from(value >> 4)];
        pair[1] = PALETTE[usize::from(value & 15)];
    }
}

pub fn starship(matrix: &mut Matrix, ms: u64) {
    let frames: &[u8; 32 * SIZE] = include_bytes!("../assets/rocket.bin");
    draw(matrix, frames, ms / 64);
}

pub fn crab(matrix: &mut Matrix, ms: u64) {
    let frames: &[u8; 16 * SIZE] = include_bytes!("../assets/crab.bin");
    draw(matrix, frames, ms / 90);
}

pub(crate) struct Scene {
    pub native_palette: bool,
    pub name: &'static str,
    pub draw: fn(&mut Matrix, u64),
    pub interval_ms: Option<u64>,
    pub audio: &'static [u8],
}

macro_rules! scene {
    ($name:literal, $draw:path, $file:literal) => {
        scene!($name, $draw, $file, false)
    };
    ($name:literal, $draw:path, $file:literal, $native:literal) => {
        Scene {
            native_palette: $native,
            name: $name,
            draw: $draw,
            interval_ms: None,
            audio: include_bytes!(concat!("../assets/scenes/", $file, ".ulaw")),
        }
    };
}

// A single static table keeps the audio assets shared across codegen units.
pub(crate) static SCENES: [Scene; 18] = [
    scene!("Starship", starship, "starship", true),
    scene!("Crab", crab, "crab", true),
    scene!("Flowers", crate::landscapes::flowers, "flowers"),
    scene!("Winter", crate::landscapes::winter, "winter"),
    scene!("Dragon", crate::landscapes::dragon, "dragon"),
    scene!("Cabin fire", crate::landscapes::fireplace, "fire"),
    scene!("Aquarium", crate::motion::aquarium, "aquarium"),
    scene!("Train", crate::motion::train, "train"),
    scene!("Matrix", crate::motion::rain, "matrix"),
    scene!("Lighthouse", crate::coast::lighthouse, "lighthouse"),
    scene!("Fireworks", crate::night::fireworks, "fireworks"),
    scene!("Hamburg", crate::coast::hamburg, "hamburg"),
    scene!("Neon drive", crate::night::neon_drive, "drive"),
    scene!("Unicorn", crate::animals::unicorn, "unicorn"),
    scene!("Thunderstorm", crate::night::storm, "storm"),
    scene!("Fireflies", crate::night::fireflies, "fireflies"),
    scene!("Frogs", crate::animals::frogs, "frogs"),
    Scene {
        interval_ms: Some(crate::animals::BLINK_INTERVAL),
        ..scene!("Eyes", crate::animals::eyes, "eyes")
    },
];
