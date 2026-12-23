use clock::{Input, Turn};

pub struct Controls {
    decoder: Decoder,
    buttons: [Button; 4],
}

impl Controls {
    pub fn new(phase: u8, down: [bool; 4]) -> Self {
        Self {
            decoder: Decoder { phase, steps: 0 },
            buttons: down.map(|pressed| Button {
                pressed,
                sample: pressed,
                changed_at: 0,
            }),
        }
    }

    pub fn poll(&mut self, phase: u8, down: [bool; 4], ms: u64, mut send: impl FnMut(Input)) {
        if let Some(turn) = self.decoder.turn(phase) {
            send(Input::ValueTurn(turn));
        }
        for (i, key) in self.buttons.iter_mut().enumerate() {
            if key.press(down[i], ms) {
                send([Input::Previous, Input::Back, Input::Next, Input::ValuePress][i]);
            }
        }
    }
}

#[derive(Default)]
struct Decoder {
    phase: u8,
    steps: i8,
}
#[derive(Default)]
struct Button {
    pressed: bool,
    sample: bool,
    changed_at: u64,
}

impl Decoder {
    fn turn(&mut self, next: u8) -> Option<Turn> {
        let previous = core::mem::replace(&mut self.phase, next);
        match (previous, next) {
            (3, 1) | (1, 0) | (0, 2) | (2, 3) => self.steps += 1,
            (3, 2) | (2, 0) | (0, 1) | (1, 3) => self.steps -= 1,
            // Both contacts changed between samples. Discard the partial step.
            (a, b) if a != b => self.steps = 0,
            _ => {}
        }
        let turn = match self.steps {
            4 => Turn::Right,
            -4 => Turn::Left,
            _ => return None,
        };
        self.steps = 0;
        Some(turn)
    }
}
impl Button {
    fn press(&mut self, down: bool, now_ms: u64) -> bool {
        if self.sample != down {
            self.sample = down;
            self.changed_at = now_ms;
        }
        if self.pressed != down && now_ms - self.changed_at >= 20 {
            self.pressed = down;
            return down;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_transitions_per_detent_and_contact_bounce_cancels() {
        let mut d = Decoder::default();
        for phase in [2, 0, 2, 2, 3, 1] {
            assert!(d.turn(phase).is_none());
        }
        assert!(matches!(d.turn(0), Some(Turn::Right)));
        for phase in [1, 3, 2] {
            assert!(d.turn(phase).is_none());
        }
        assert!(matches!(d.turn(0), Some(Turn::Left)));
        for phase in [2, 1, 0, 2, 3] {
            assert!(d.turn(phase).is_none());
        }
    }

    #[test]
    fn button_and_wheel_mapping_matches_the_four_switches() {
        let mut controls = Controls::new(3, [false; 4]);
        let mut events = Vec::new();
        for (ms, down) in [(0, true), (21, true), (25, false), (50, false)] {
            controls.poll(3, [down; 4], ms, |event| events.push(event));
        }
        for phase in [1, 0, 2, 3] {
            controls.poll(phase, [false; 4], 51, |event| events.push(event));
        }
        assert!(matches!(
            events.as_slice(),
            [
                Input::Previous,
                Input::Back,
                Input::Next,
                Input::ValuePress,
                Input::ValueTurn(Turn::Right)
            ]
        ));
    }

    #[test]
    fn held_switch_emits_once_until_stable_release() {
        let mut d = Button::default();
        assert!(!d.press(true, 0));
        assert!(!d.press(false, 5));
        assert!(!d.press(true, 10));
        assert!(!d.press(true, 29));
        assert!(d.press(true, 30));
        assert!(!d.press(true, 60));
        assert!(!d.press(false, 70));
        assert!(!d.press(false, 90));
        assert!(!d.press(true, 95));
        assert!(d.press(true, 115));
    }
}
