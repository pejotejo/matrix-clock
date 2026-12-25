use clock::{Input, Turn};

pub struct Controls {
    last_detent: i16,
    buttons: [Button; 4],
}

impl Controls {
    pub fn new(edges: i16, down: [bool; 4]) -> Self {
        Self {
            last_detent: edges,
            buttons: down.map(|pressed| Button {
                pressed,
                sample: pressed,
                changed_at: 0,
            }),
        }
    }

    pub fn poll(&mut self, edges: i16, down: [bool; 4], ms: u64, mut send: impl FnMut(Input)) {
        // The hardware counter keeps counting through panel swaps and flash writes.
        // Leave partial detents in the delta so bouncing edges cancel on reversal.
        let turns = edges.wrapping_sub(self.last_detent) / 4;
        self.last_detent = self.last_detent.wrapping_add(turns * 4);
        for _ in 0..turns.unsigned_abs() {
            send(Input::ValueTurn(if turns > 0 {
                Turn::Right
            } else {
                Turn::Left
            }));
        }
        for (i, key) in self.buttons.iter_mut().enumerate() {
            if key.press(down[i], ms) {
                send([Input::Previous, Input::Back, Input::Next, Input::ValuePress][i]);
            }
        }
    }
}

#[derive(Default)]
struct Button {
    pressed: bool,
    sample: bool,
    changed_at: u64,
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
    fn delayed_polls_keep_detents_across_bounce_reversal_and_counter_wrap() {
        let start = i16::MAX - 2;
        let mut controls = Controls::new(start, [false; 4]);
        let mut turns = Vec::new();
        for delta in [1, 2, 1, 0, 3, 9, 8, 7, 8, -4] {
            controls.poll(start.wrapping_add(delta), [false; 4], 0, |event| {
                let Input::ValueTurn(t) = event else { panic!() };
                turns.push(t);
            });
        }
        assert!(matches!(
            turns.as_slice(),
            [Turn::Right, Turn::Right, Turn::Left, Turn::Left, Turn::Left]
        ));
    }

    #[test]
    fn button_and_wheel_mapping_matches_the_four_switches() {
        let mut controls = Controls::new(3, [false; 4]);
        let mut events = Vec::new();
        for (ms, down) in [(0, true), (21, true), (25, false), (50, false)] {
            controls.poll(3, [down; 4], ms, |event| events.push(event));
        }
        controls.poll(7, [false; 4], 51, |event| events.push(event));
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
