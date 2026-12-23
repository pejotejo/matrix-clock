//! Commands shared by the simulator and board. Never synthesize sequences of knob turns.
use crate::{Alarms, Clock, Face};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub ringing: bool,
    pub snooze_minutes: u8,
    pub alarms: Alarms,
    pub face: Face,
    pub contrast: u8,
    pub brightness: u8,
    pub volume: u8,
    pub animations_muted: bool,
}

impl From<&Clock> for State {
    fn from(clock: &Clock) -> Self {
        Self {
            ringing: clock.ringing(),
            snooze_minutes: clock.settings.snooze_minutes(),
            face: clock.settings.face,
            alarms: clock.settings.alarms.clone(),
            contrast: clock.settings.contrast(),
            brightness: clock.settings.brightness,
            volume: clock.settings.volume,
            animations_muted: clock.settings.muted(),
        }
    }
}

use crate::{
    Alarm, Input, MAX_ALARMS, Sound,
    matrix::{ACCENT, Matrix, WHITE},
    navigation::{AlarmRow, GAMES, SETTINGS, Screen},
};
use chrono::{NaiveTime, Timelike};
use heapless::String;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};

pub const PAGES: [&str; 7] = [
    "Time",
    "Alarms",
    "Weather",
    "Animations",
    "Music",
    "Games",
    "Settings",
];
pub const PAGE_SWITCHES: [&str; 7] = [
    "show_time",
    "show_alarms",
    "show_weather",
    "show_animations",
    "show_music",
    "show_games",
    "show_settings",
];
pub const WEATHER: [&str; 4] = ["Today", "Hourly", "Next days", "Sun and moon"];
pub const SETTINGS_PAGES: &[&str] = &[
    "Volume",
    "Brightness",
    "Contrast",
    "Clock face",
    "Snooze",
    "Set time",
    "Pages",
];
pub const GAME_NAMES: &[&str] = &GAMES;

#[derive(Default)]
pub struct NetworkView {
    pub name: String<16>,
    pub pass: String<16>,
    pub status: String<16>,
    pub id: String<12>,
    pub broker: &'static str,
}

impl NetworkView {
    pub(crate) fn info(&self, m: &mut Matrix) {
        m.small(1, 1, self.status.as_bytes(), WHITE);
        m.small(1, 9, self.id.as_bytes(), WHITE);
        m.small(1, 17, self.broker.as_bytes(), WHITE);
        m.small(1, 25, b"> PUSH SETUP", ACCENT);
    }
    pub(crate) fn draw(&self, m: &mut Matrix, qr: bool) {
        if self.name.is_empty() {
            m.small(2, 6, b"WIFI SETUP", WHITE);
            m.small(2, 17, self.status.as_bytes(), ACCENT);
            return;
        }
        if qr {
            const V: Version = Version::new(1);
            let mut work = [0; V.buffer_len()];
            let mut data = [0; V.buffer_len()];
            if let Ok(code) = QrCode::encode_text(
                "http://10.0.0.1",
                &mut work,
                &mut data,
                QrCodeEcc::Low,
                V,
                V,
                None,
                false,
            ) {
                m.rect(17, 1, 29, 29, WHITE);
                for y in 0..21 {
                    for x in 0..21 {
                        if code.get_module(x, y) {
                            m.0[y as usize + 5][x as usize + 21] = 0;
                        }
                    }
                }
                return;
            }
        }
        m.small(1, 1, self.name.as_bytes(), WHITE);
        m.small(1, 9, self.pass.as_bytes(), ACCENT);
        m.small(1, 17, b"10.0.0.1", WHITE);
        m.small(1, 25, self.status.as_bytes(), WHITE);
    }
}

fn time(value: &str) -> Option<(u8, u8)> {
    let t = NaiveTime::parse_from_str(value, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(value, "%H:%M"))
        .ok()?;
    (t.second() == 0).then_some((t.hour() as u8, t.minute() as u8))
}
fn switch(value: &str) -> Option<bool> {
    match value {
        "ON" => Some(true),
        "OFF" => Some(false),
        _ => None,
    }
}

impl Clock {
    pub fn wifi_setup(&self) -> bool {
        matches!(self.screen, Screen::Connect(_)) && !self.ringing()
    }
    pub fn broker_status(&mut self, text: &'static str) {
        self.network.broker = text;
    }
    pub fn wifi_view(&mut self, view: NetworkView) {
        self.network = view;
    }
    pub fn end_setup(&mut self) {
        self.network = NetworkView::default();
        if matches!(self.screen, Screen::Connect(_)) {
            self.screen = Screen::Settings;
        }
    }

    pub fn page(&self) -> &'static str {
        PAGES[crate::navigation::PAGES
            .iter()
            .position(|&s| s == self.screen.root())
            .unwrap()]
    }
    pub fn destination(&self) -> &str {
        match self.screen {
            Screen::Weather => WEATHER[self.cursor],
            Screen::Animations => self.scene_name(self.cursor),
            Screen::Games => GAMES[self.cursor],
            Screen::Settings => SETTINGS[self.cursor],
            Screen::Time | Screen::Music => self.page(),
            _ => self.label(),
        }
    }
    pub fn slot(&self, slot: usize) -> Option<&Alarm> {
        self.settings
            .alarm_index(slot)
            .and_then(|i| self.settings.alarms.get(i))
    }
    pub fn snoozing(&self) -> bool {
        self.settings
            .alarms
            .iter()
            .any(|a| a.snoozed_until.is_some())
            && !self.ringing()
    }
    pub fn next_alarm(&self) -> Option<(u8, u8)> {
        let now = self.wall_time?;
        let today = now.hour() * 60 + now.minute();
        let minutes = self
            .settings
            .alarms
            .iter()
            .filter(|a| a.enabled)
            .flat_map(|a| {
                let daily = u32::from(a.hour) * 60 + u32::from(a.minute);
                let snooze = a
                    .snoozed_until
                    .map(|s| s.div_euclid(60).rem_euclid(1440) as u32);
                [Some(daily), snooze].into_iter().flatten()
            })
            .min_by_key(|m| (m + 1439 - today) % 1440)?;
        Some(((minutes / 60) as u8, (minutes % 60) as u8))
    }
    fn navigate(&mut self, screen: Screen, cursor: usize) {
        self.leave();
        self.screen = screen;
        self.cursor = cursor;
        self.scene_started = self.ms;
        self.snooze_notice_until = 0;
        if screen == Screen::Animations {
            self.music.pause(self.ms);
        }
    }
    /// Reject changes that could interrupt a game, overwrite a draft or silence an alarm.
    pub fn control(&mut self, key: &str, value: &str) -> bool {
        if self.ringing() {
            match (key, value) {
                ("dismiss", "PRESS") => self.input(Input::ValuePress),
                ("snooze_now", "PRESS") => self.input(Input::Back),
                _ => return false,
            }
            return true;
        }
        if matches!(self.screen, Screen::SetTime(_)) && key != "manual_time" {
            return false;
        }
        if matches!(
            self.screen,
            Screen::Connect(_)
                | Screen::AlarmTime(_)
                | Screen::Confirm(..)
                | Screen::Sounds(_)
                | Screen::Snake
                | Screen::Blocks
        ) {
            return false;
        }
        self.apply_control(key, value).is_some()
    }
    fn apply_control(&mut self, key: &str, value: &str) -> Option<()> {
        let level = || value.parse::<u8>().ok().filter(|v| (1..=10).contains(v));
        match key {
            "brightness" => self.settings.brightness = level()?,
            "volume" => self.settings.volume = level()?,
            "contrast" => self.settings.contrast_offset = level()? as i8 - 5,
            "snooze" => {
                self.settings.snooze_offset =
                    value.parse::<u8>().ok().filter(|v| (1..=30).contains(v))? as i8 - 9
            }
            k if k.starts_with("show_") => {
                let page = PAGE_SWITCHES.iter().position(|&s| s == k)?;
                self.settings.set_visible(page, switch(value)?)?;
            }
            "mute" => self.settings.set_muted(switch(value)?),
            "face" => {
                let (face, _) = self.face_options().find(|(_, name)| *name == value)?;
                self.settings.face = face;
                if matches!(self.screen, Screen::Faces(_)) {
                    self.screen = Screen::Faces(face);
                }
            }
            "page" => {
                let page = crate::navigation::PAGES[PAGES.iter().position(|&p| p == value)?];
                let index = if page == Screen::Animations {
                    self.scene_options().next()?.0
                } else {
                    0
                };
                self.navigate(page, index)
            }
            "weather" => self.navigate(Screen::Weather, WEATHER.iter().position(|&v| v == value)?),
            "animation" => {
                let index = self.scene_options().find(|(_, v)| *v == value)?.0;
                self.navigate(Screen::Animations, index)
            }
            "game" => self.navigate(Screen::Games, GAMES.iter().position(|&v| v == value)?),
            "settings" => {
                self.navigate(
                    Screen::Settings,
                    SETTINGS
                        .iter()
                        .position(|&v| v == value && SETTINGS_PAGES.contains(&v))?,
                );
                self.select();
            }
            "manual_time" => {
                let (h, m) = time(value)?;
                self.navigate(
                    Screen::SetTime(crate::navigation::EditTime {
                        hour: h,
                        minute: m,
                        editing_minutes: true,
                    }),
                    5,
                );
                self.select();
            }
            "reset" if value == "CONFIRM" => {
                self.navigate(Screen::Confirm(crate::navigation::Action::Reset, true), 0);
                self.select()
            }
            "add" if value == "PRESS" => {
                let index = self.settings.add_alarm(Alarm {
                    hour: 7,
                    ..Default::default()
                })?;
                if matches!(self.screen, Screen::Alarm(_) | Screen::Alarms) {
                    self.navigate(Screen::Alarms, index);
                }
            }
            _ => {
                let (id, field) = key.strip_prefix("alarm")?.split_once('_')?;
                let slot = id.parse::<usize>().ok()?.checked_sub(1)?;
                if slot >= MAX_ALARMS {
                    return None;
                }
                let index = self.settings.alarm_index(slot)?;
                let a = &mut self.settings.alarms[index];
                match field {
                    "time" => {
                        let (h, m) = time(value)?;
                        if (a.hour, a.minute) != (h, m) {
                            a.hour = h;
                            a.minute = m;
                            a.snoozed_until = None;
                        }
                    }
                    "enabled" => {
                        a.enabled = switch(value)?;
                        if !a.enabled {
                            a.snoozed_until = None;
                        }
                    }
                    "tone" => a.sound = Sound::ALL.into_iter().find(|s| s.name() == value)?,
                    "open" if value == "PRESS" => {
                        self.navigate(Screen::Alarm(AlarmRow::Time), index)
                    }
                    "delete" if value == "CONFIRM" => {
                        self.settings.delete_alarm(index);
                        if matches!(self.screen, Screen::Alarm(_) | Screen::Alarms) {
                            self.navigate(Screen::Alarms, 0);
                        }
                    }
                    _ => return None,
                }
            }
        }
        Some(())
    }
}
