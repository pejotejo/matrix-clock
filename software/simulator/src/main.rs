mod art_file;
mod audio;
mod connection;
mod panel;
mod runtime;

use std::time::Duration;

use crate::{audio::Speaker, runtime::Runtime};
use clock::{Input, Turn, matrix::Matrix};
use gpui::{
    App, Application, Bounds, Context, FocusHandle, KeyDownEvent, Timer, Window, WindowBounds,
    WindowOptions, prelude::*, px, size,
};

#[derive(PartialEq, Eq)]
struct Panel {
    matrix: Matrix,
    brightness_duty: u8,
    label: String,
    hint: &'static str,
    sounding: bool,
    ringing: bool,
    sides: Option<(&'static str, &'static str)>,
}

impl Panel {
    fn off() -> Self {
        Self {
            matrix: Matrix::default(),
            brightness_duty: 0,
            label: "Power off".into(),
            hint: "Press P to start",
            sounding: false,
            ringing: false,
            sides: Some(("Previous", "Next")),
        }
    }
}

struct Simulator {
    panel: Panel,
    runtime: Option<Runtime>,
    speaker: Option<Speaker>,
    error: Option<String>,
    focus: FocusHandle,
    scroll: f32,
    wheel_step: i8,
}

impl Simulator {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        let speaker = Speaker::open()
            .map_err(|e| eprintln!("Speaker unavailable: {e}"))
            .ok();
        let mut sim = Self {
            panel: Panel::off(),
            runtime: None,
            speaker,
            error: None,
            focus,
            scroll: 0.,
            wheel_step: 0,
        };
        sim.power(cx);
        cx.spawn(async move |view, cx| {
            loop {
                Timer::after(Duration::from_millis(16)).await;
                if view.update(cx, |sim, cx| sim.update(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        sim
    }

    fn power(&mut self, cx: &mut Context<Self>) {
        self.scroll = 0.;
        self.error = None;
        if self.runtime.take().is_some() {
            self.panel = Panel::off();
            if let Some(s) = &self.speaker {
                s.play(None);
            }
        } else {
            match Runtime::open("simulator") {
                Ok(runtime) => self.runtime = Some(runtime),
                Err(e) => self.error = Some(format!("Cannot load settings · {e}")),
            }
            self.update(cx);
        }
        cx.notify();
    }

    fn update(&mut self, cx: &mut Context<Self>) {
        let Some(runtime) = &mut self.runtime else {
            return;
        };
        let error = runtime
            .update()
            .err()
            .map(|e| format!("Cannot save settings · {e}"));
        let audio = runtime.clock.audio();
        if let Some(s) = &self.speaker {
            s.play(audio.clone());
        }
        let panel = Panel {
            matrix: runtime.clock.render(),
            brightness_duty: runtime.clock.brightness_duty(),
            label: runtime.clock.label().into(),
            hint: runtime.clock.hint(),
            sounding: audio.is_some(),
            ringing: runtime.clock.ringing(),
            sides: runtime.clock.side_buttons(),
        };
        if self.panel != panel || self.error != error {
            self.panel = panel;
            self.error = error;
            cx.notify();
        }
    }

    fn input(&mut self, input: Input, cx: &mut Context<Self>) {
        if let Some(runtime) = &mut self.runtime {
            if let Input::ValueTurn(turn) = input {
                let step = match turn {
                    Turn::Left => -1,
                    Turn::Right => 1,
                };
                self.wheel_step = (self.wheel_step + step).rem_euclid(20);
                cx.notify();
            }
            runtime.clock.input(input);
            self.update(cx);
        }
    }

    fn scroll_turn(&self, up: bool) -> Turn {
        let list = self
            .runtime
            .as_ref()
            .is_some_and(|rt| rt.clock.browsing_list());
        if list == up { Turn::Left } else { Turn::Right }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "left" | "1" if !event.is_held => self.input(Input::Previous, cx),
            "escape" | "2" if !event.is_held => self.input(Input::Back, cx),
            "right" | "3" if !event.is_held => self.input(Input::Next, cx),
            "down" | "up" => {
                let turn = self.scroll_turn(event.keystroke.key == "up");
                self.input(Input::ValueTurn(turn), cx);
            }
            "enter" | "space" if !event.is_held => self.input(Input::ValuePress, cx),
            "p" if !event.is_held => self.power(cx),
            _ => {}
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--headless") {
        let mut runtime =
            Runtime::open("simulator").expect("open simulator storage and connection");
        loop {
            runtime.update().expect("update simulator");
            std::thread::sleep(Duration::from_millis(8));
        }
    }
    Application::new().run(|cx: &mut App| {
        let size = size(px(740.), px(640.));
        let bounds = Bounds::centered(None, size, cx);
        cx.on_window_closed(|cx| cx.quit()).detach();
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Alarm clock simulator");
                cx.new(|cx| Simulator::new(window, cx))
            },
        );
        if let Err(e) = result {
            eprintln!("Cannot open the simulator: {e}");
            std::process::exit(1);
        }
        cx.activate(true);
    });
}
