//! Map artwork to the four PWM bitplanes per HUB75 channel.
pub fn rgb(color: u32, native: bool) -> [u8; 3] {
    let [_, r, g, b] = color.to_be_bytes();
    // The indexed demos already use tuned LED intensities for their colors.
    if native && (r != g || g != b) {
        return [r, g, b];
    }
    // Desktop RGB values aren't linear LED duty cycles. Hold the darkest
    // backgrounds at black and give bright colors the full range sooner.
    // 32 input bins, 16 output levels. The driver takes each high nibble.
    const DUTY: [u8; 32] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 6, 6, 7, 8, 9, 10, 11, 12, 13, 14,
        14, 15, 15, 15,
    ];
    let levels = if native {
        [r >> 4; 3]
    } else if r == g && g == b && (32..96).contains(&r) {
        // Keep dim dividers and dial ticks visible.
        [r / 32; 3]
    } else {
        let mut levels = [r, g, b].map(|v| DUTY[usize::from(v >> 3)]);
        // Ease only the first two blue thresholds (normally 64 and 88).
        // Keep deeper shadows black and leave the brighter steps alone.
        if b > r.max(g) {
            levels[2] = match b {
                54..64 => 1,
                84..88 => 2,
                _ => levels[2],
            };
        }
        levels
    };

    // White lights all three LEDs. Compress only the part common to all
    // channels, so saturated colors and differences between channels survive.
    const WHITE: [u8; 16] = [0, 1, 2, 2, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 7];
    let common = levels[0].min(levels[1]).min(levels[2]);
    let reduction = common - WHITE[usize::from(common)];
    levels.map(|v| (v - reduction) * 17)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clock::{Clock, Input, Settings, Turn, matrix::ACCENT};

    #[test]
    fn native_demos_keep_saturated_colors_and_share_the_white_limit() {
        let mut clock = Clock::boot(Settings::default(), None);
        clock.input(Input::Next);
        clock.input(Input::Next);
        clock.input(Input::Next);
        for name in ["Starship", "Crab"] {
            assert_eq!(clock.label(), name);
            for &color in clock.render().0.as_flattened() {
                let [_, r, g, b] = color.to_be_bytes();
                let expected = if color == 0xffffff {
                    [7 * 17; 3]
                } else {
                    [r, g, b]
                };
                assert_eq!(rgb(color, clock.uses_panel_palette()), expected);
            }
            clock.input(Input::ValueTurn(Turn::Right));
        }
        assert!(!clock.uses_panel_palette());
    }

    #[test]
    fn aquarium_keeps_midwater_visible_at_six_but_allows_deeper_shadows_above_it() {
        let next = Input::ValueTurn(Turn::Right);
        let previous = Input::ValueTurn(Turn::Left);
        for level in 1..=10 {
            let mut clock = Clock::boot(Settings::default(), None);
            for key in [Input::Previous, next, next, next, Input::ValuePress] {
                clock.input(key);
            }
            for _ in 1..10 {
                clock.input(previous);
            }
            for _ in 1..level {
                clock.input(next);
            }
            for key in [
                Input::Back,
                Input::Back,
                Input::Next,
                Input::Next,
                Input::Next,
            ] {
                clock.input(key);
            }
            for _ in 0..6 {
                clock.input(next);
            }
            assert_eq!(clock.label(), "Aquarium");
            let water = clock.render();
            let surface = rgb(water.0[2][0], false);
            let middle = rgb(water.0[12][0], false);
            assert_ne!(middle, surface, "contrast {level}");
            assert_eq!(middle[2] > 0, level <= 6, "contrast {level}");
        }
    }

    #[test]
    fn blue_ramp_is_ordered_and_does_not_tint_other_colors() {
        let ramp = (0..=255).map(|b| rgb(b, false)[2]);
        assert!(ramp.is_sorted());
        assert_eq!(rgb(0x0d1133, false), [0; 3]);
        assert_eq!(rgb(0x081d38, false), [0, 0, 17]);
        assert_eq!(rgb(0x000054, false), [0, 0, 34]);
        assert_eq!(rgb(0x00005e, false), [0, 0, 34]);
        assert_eq!(rgb(0x00ff38, false), [0, 255, 0]);
        assert_eq!(rgb(0x0000ff, false), [0, 0, 255]);
    }

    #[test]
    fn whites_stay_neutral_and_ordered_without_dimming_saturated_colors() {
        for native in [false, true] {
            let mut previous = 0;
            for v in 0..=255 {
                let [r, g, b] = rgb(v * 0x010101, native);
                assert_eq!([r, g, b], [r; 3]);
                assert!(r >= previous);
                previous = r;
            }
            assert_eq!(previous, 7 * 17);
            assert_eq!(rgb(0xffff00, native), [255, 255, 0]);
            assert_eq!(rgb(0x00ffff, native), [0, 255, 255]);
        }
        // A warm white retains the original four levels of red above blue.
        assert_eq!(rgb(0xffffc0, false), [9 * 17, 9 * 17, 5 * 17]);
        assert_eq!(rgb(0x080820, false), [0; 3]);
        assert_eq!(rgb(ACCENT, false), [255, 0, 0]);
        assert!(rgb(0x262626, false)[0] > 0);
        assert!(rgb(0x292929, false)[0] < rgb(0x575757, false)[0]);
    }
}
