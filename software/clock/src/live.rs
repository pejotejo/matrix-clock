//! Latest complete RGB image from a renderer. No frames enter the flash journal.
use crate::{
    Clock,
    matrix::{ACCENT, HEIGHT, Matrix, WHITE, WIDTH},
    navigation::Screen,
};
use alloc::boxed::Box;

pub const FRAME_BYTES: usize = WIDTH * HEIGHT * 3;

#[derive(Default)]
pub(crate) struct Live {
    frame: Option<Box<[u8; FRAME_BYTES]>>,
    received: u64,
    displayed: u64,
    pending: bool,
}

impl Live {
    pub(crate) fn draw(&self, m: &mut Matrix) {
        let Some(frame) = &self.frame else {
            m.small(24, 3, b"LIVE", ACCENT);
            m.small(8, 14, b"WAITING FOR", WHITE);
            m.small(21, 22, b"FRAME", WHITE);
            return;
        };
        for (pixel, &[r, g, b]) in
            m.0.as_flattened_mut()
                .iter_mut()
                .zip(frame.as_chunks::<3>().0)
        {
            *pixel = u32::from_be_bytes([0, r, g, b]);
        }
    }
}

impl Clock {
    pub fn receive_live(&mut self, frame: Box<[u8; FRAME_BYTES]>) {
        self.live.frame = Some(frame);
        self.live.received += 1;
        self.live.pending = true;
    }

    /// The host calls this after presenting a matrix. Repeated refreshes of
    /// the same submission and frames overwritten before a swap do not count.
    pub fn matrix_presented(&mut self) {
        if self.live.pending && self.live_visible() {
            self.live.displayed += 1;
            self.live.pending = false;
        }
    }

    pub fn live_visible(&self) -> bool {
        self.screen == Screen::Live
            && !self.ringing()
            && !self.reset_requested
            && self.ms >= self.snooze_notice_until
    }

    pub fn live_counts(&self) -> (u64, u64, u64) {
        (self.live.received, self.live.displayed, self.ms)
    }
}
