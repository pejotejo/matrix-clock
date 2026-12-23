use std::f32::consts::TAU;

use clock::{
    Input, Turn,
    matrix::{ACCENT, HEIGHT, Matrix, WIDTH},
};
use gpui::{
    Bounds, ClickEvent, Context, FontWeight, ScrollDelta, ScrollWheelEvent, Window, canvas, div,
    fill, point, prelude::*, px, rgb, size,
};

use super::Simulator;

const INK: u32 = 0xfafafa;
const MUTED: u32 = 0xababab;
const SHELL: u32 = 0x0c0c0c;

fn display(matrix: Matrix, duty: u8) -> impl IntoElement {
    let pitch = 640. / WIDTH as f32;
    let gain = (f32::from(duty) / 255.).sqrt();
    let dot = pitch * 0.76;
    let inset = (pitch - dot) / 2.;
    div()
        .flex()
        .justify_center()
        .items_center()
        .h(px(HEIGHT as f32 * pitch + 36.))
        .w_full()
        .rounded_xl()
        .bg(rgb(0x000000))
        .border_1()
        .border_color(rgb(0x333333))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    for (y, row) in matrix.0.iter().enumerate() {
                        for (x, &color) in row.iter().enumerate() {
                            let origin = bounds.origin
                                + point(px(x as f32 * pitch + inset), px(y as f32 * pitch + inset));
                            let rect = Bounds::new(origin, size(px(dot), px(dot)));
                            let mut led = rgb(if color == 0 { 0x171717 } else { color });
                            if color != 0 {
                                // Keep dim pixels distinguishable from the unlit LED surface.
                                let ambient = (1. - gain) * 23. / 255.;
                                led.r = ambient + led.r * gain;
                                led.g = ambient + led.g * gain;
                                led.b = ambient + led.b * gain;
                                window.paint_quad(
                                    fill(rect.dilate(px(inset)), gpui::Rgba { a: 0.13, ..led })
                                        .corner_radii(px(pitch / 2.)),
                                );
                            }
                            window.paint_quad(fill(rect, led).corner_radii(px(dot / 2.)));
                        }
                    }
                },
            )
            .w(px(pitch * WIDTH as f32))
            .h(px(pitch * HEIGHT as f32)),
        )
}

impl Simulator {
    fn button(
        &self,
        id: &'static str,
        text: &'static str,
        input: Input,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let button = div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(rgb(0x242424))
            .border_1()
            .border_color(rgb(0x393939))
            .text_color(rgb(INK))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(|s| s.bg(rgb(ACCENT)).text_color(rgb(SHELL)))
            .active(|s| s.bg(rgb(0xb31f1f)).text_color(rgb(INK)))
            .on_click(cx.listener(move |sim, _: &ClickEvent, _, cx| sim.input(input, cx)))
            .child(text);
        match input {
            Input::ValuePress => {
                let angle = TAU * f32::from(self.wheel_step) / 20.;
                button
                    .size(px(72.))
                    .rounded_full()
                    .bg(rgb(0xf2f2f2))
                    .text_color(rgb(SHELL))
                    .text_sm()
                    .child(
                        div()
                            .absolute()
                            .size(px(7.))
                            .rounded_full()
                            .bg(rgb(ACCENT))
                            .left(px(33. + 27. * angle.sin()))
                            .top(px(33. - 27. * angle.cos())),
                    )
            }
            Input::ValueTurn(_) => button.size(px(42.)).rounded_full().text_size(px(23.)),
            _ => button.w(px(104.)).h(px(50.)).rounded_lg(),
        }
    }

    fn buttons(&self, cx: &Context<Self>) -> impl IntoElement {
        let (left, right) = self.panel.sides.unwrap_or(("Previous", "Next"));
        let actions = [
            ("prev", left, "1   /   ←", Input::Previous),
            (
                "back",
                if self.panel.ringing { "Snooze" } else { "Back" },
                "2   /   Esc",
                Input::Back,
            ),
            ("next", right, "3   /   →", Input::Next),
        ];
        div()
            .flex()
            .gap_3()
            .children(actions.into_iter().map(|(id, name, keys, input)| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .when(
                        self.panel.sides.is_none() && !matches!(input, Input::Back),
                        |button| button.opacity(0.35),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(72.))
                            .child(self.button(id, name, input, cx)),
                    )
                    .child(div().text_sm().text_color(rgb(MUTED)).child(keys))
            }))
    }

    fn wheel(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .on_scroll_wheel(cx.listener(|sim, ev: &ScrollWheelEvent, _, cx| {
                let delta = match ev.delta {
                    ScrollDelta::Lines(p) if p.y == 0. => return,
                    ScrollDelta::Lines(p) => p.y.signum(),
                    ScrollDelta::Pixels(p) => f32::from(p.y) / 36.,
                };
                sim.scroll += delta;
                let steps = sim.scroll.trunc();
                sim.scroll -= steps;
                let turn = sim.scroll_turn(steps > 0.);
                for _ in 0..(steps.abs() as usize).min(5) {
                    sim.input(Input::ValueTurn(turn), cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(self.button("less", "−", Input::ValueTurn(Turn::Left), cx))
                    .child(self.button(
                        "select",
                        if self.panel.ringing {
                            "Dismiss"
                        } else {
                            "Press"
                        },
                        Input::ValuePress,
                        cx,
                    ))
                    .child(self.button("more", "+", Input::ValueTurn(Turn::Right), cx)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child("Scroll or ↓ ↑   /   Enter"),
            )
    }
}

impl Render for Simulator {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let powered = self.runtime.is_some();
        let panel = &self.panel;
        let status = if self.speaker.is_none() {
            "Audio unavailable"
        } else if panel.sounding {
            "Playing"
        } else {
            "Audio ready"
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(SHELL))
            .text_color(rgb(INK))
            .child(
                div()
                    .w(px(680.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Alarm clock"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .text_sm()
                                    .text_color(rgb(if panel.sounding { ACCENT } else { MUTED }))
                                    .child(status)
                                    .child(
                                        div()
                                            .id("power")
                                            .rounded_lg()
                                            .bg(rgb(0x242424))
                                            .px_4()
                                            .py_2()
                                            .cursor_pointer()
                                            .text_color(rgb(if powered { ACCENT } else { INK }))
                                            .hover(|s| s.bg(rgb(0x363636)))
                                            .on_click(cx.listener(|sim, _, _, cx| sim.power(cx)))
                                            .child(if powered {
                                                "Cut power   P"
                                            } else {
                                                "Power on   P"
                                            }),
                                    ),
                            ),
                    )
                    .child(display(panel.matrix, panel.brightness_duty))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(ACCENT))
                                    .child(panel.label.clone()),
                            )
                            .child(div().text_sm().child(
                                self.error.clone().unwrap_or_else(|| panel.hint.to_string()),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_around()
                            .border_t_1()
                            .border_color(rgb(0x303030))
                            .pt_4()
                            .when(!powered, |d| d.opacity(0.35))
                            .child(self.buttons(cx))
                            .child(self.wheel(cx)),
                    ),
            )
    }
}
