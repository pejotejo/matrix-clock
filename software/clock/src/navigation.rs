use crate::{Alarm, Clock, Face, Input, Sound, Turn, minute_id};
use chrono::Timelike;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Time,
    Weather,
    Alarms,
    Alarm(AlarmRow),
    Confirm(Action, bool),
    AlarmTime(EditTime),
    Sounds(Sound),
    Animations,
    Music,
    Games,
    Live,
    Snake,
    Blocks,
    Settings,
    Pages(usize),
    Brightness,
    Contrast,
    Volume,
    AlarmVolume,
    Snooze,
    Faces(Face),
    SetTime(EditTime),
    Network,
    Connect,
}

pub(crate) const PAGES: [Screen; 8] = [
    Screen::Time,
    Screen::Alarms,
    Screen::Weather,
    Screen::Animations,
    Screen::Music,
    Screen::Games,
    Screen::Live,
    Screen::Settings,
];

pub(crate) const SETTINGS: [&str; 10] = [
    "Volume",
    "Alarm volume",
    "Brightness",
    "Contrast",
    "Clock face",
    "Snooze",
    "Set time",
    "WiFi setup",
    "Pages",
    "Factory reset",
];
pub(crate) const GAMES: [&str; 2] = ["Snake", "Blocks"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlarmRow {
    Time,
    Enabled,
    Sound,
    Puzzle,
    Delete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Delete,
    Reset,
}

impl AlarmRow {
    pub(crate) const ALL: [Self; 5] = [
        Self::Time,
        Self::Enabled,
        Self::Sound,
        Self::Puzzle,
        Self::Delete,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct EditTime {
    pub hour: u8,
    pub minute: u8,
    pub editing_minutes: bool,
}

impl EditTime {
    fn new(hour: u8, minute: u8) -> Self {
        Self {
            hour,
            minute,
            editing_minutes: false,
        }
    }

    fn turn(&mut self, turn: Turn) {
        if self.editing_minutes {
            self.minute = turn.step(self.minute as usize, 60) as u8;
        } else {
            self.hour = turn.step(self.hour as usize, 24) as u8;
        }
    }
}

impl Screen {
    pub(crate) fn root(self) -> Self {
        match self {
            Self::Confirm(Action::Delete, _)
            | Self::Alarm(_)
            | Self::AlarmTime(_)
            | Self::Sounds(_) => Self::Alarms,
            Self::Snake | Self::Blocks => Self::Games,
            Self::Confirm(Action::Reset, _)
            | Self::Faces(_)
            | Self::Brightness
            | Self::Contrast
            | Self::Snooze
            | Self::Pages(_)
            | Self::Volume
            | Self::AlarmVolume
            | Self::Network
            | Self::Connect
            | Self::SetTime(_) => Self::Settings,
            page => page,
        }
    }
}

impl Clock {
    pub(crate) fn first_page(&self) -> Screen {
        PAGES[self.settings.hidden_pages().trailing_ones() as usize]
    }

    pub fn wheel_label(&self) -> &'static str {
        if self.puzzle().is_some() {
            "Lock"
        } else if self.ringing() {
            "Dismiss"
        } else {
            "Press"
        }
    }

    pub fn side_buttons(&self) -> Option<(&'static str, &'static str)> {
        if self.ringing() {
            return Some(("Snooze", "Snooze"));
        }
        match self.screen {
            Screen::Snake => None,
            Screen::Blocks => Some(("Rotate ↶", "Rotate ↷")),
            _ => Some(("Previous", "Next")),
        }
    }

    // Desktop arrows follow the visible list direction. Up increases a number.
    pub fn browsing_list(&self) -> bool {
        if self.ringing() {
            return false;
        }
        matches!(
            self.screen,
            Screen::Weather
                | Screen::Alarms
                | Screen::Confirm(_, _)
                | Screen::Alarm(_)
                | Screen::Sounds(_)
                | Screen::Games
                | Screen::Animations
                | Screen::Pages(_)
                | Screen::Settings
                | Screen::Faces(_)
        )
    }

    pub fn input(&mut self, input: Input) {
        if self.reset_requested {
            return;
        }
        self.snooze_notice_until = 0;
        if let Some(active) = &mut self.active_alarm {
            let snooze = match input {
                Input::ValueTurn(turn) => {
                    if let Some(puzzle) = &mut active.puzzle {
                        puzzle.turn(turn);
                    }
                    return;
                }
                Input::Previous | Input::Back | Input::Next => true,
                Input::ValuePress => {
                    if let Some(puzzle) = &mut active.puzzle
                        && !puzzle.confirm()
                    {
                        return;
                    }
                    false
                }
            };
            let slot = active.index;
            self.active_alarm = None;
            let now = self.wall_time.unwrap();
            self.settings.dismissed_minute = Some(minute_id(now));
            self.settings.alarms[slot].snoozed_until = snooze.then(|| {
                self.snooze_notice_until = self.ms + 1800;
                now.and_utc().timestamp() + 60 * i64::from(self.settings.snooze_minutes())
            });
            self.playback = None;
            return;
        }
        match input {
            Input::Previous | Input::Next => {
                let turn = if matches!(input, Input::Previous) {
                    Turn::Left
                } else {
                    Turn::Right
                };
                match self.screen {
                    Screen::Snake => return,
                    Screen::Blocks => return self.blocks.rotate(turn),
                    _ => {}
                }
                let mut page = PAGES.iter().position(|&p| p == self.screen.root()).unwrap();
                self.leave();
                loop {
                    page = turn.step(page, PAGES.len());
                    if self.settings.page_visible(page) {
                        break;
                    }
                }
                self.screen = PAGES[page];
                self.cursor = 0;
                self.scene_started = self.ms;
                if self.screen == Screen::Animations {
                    self.music.pause(self.ms);
                }
            }
            Input::Back => self.back(),
            Input::ValueTurn(turn) => self.turn(turn),
            Input::ValuePress => self.select(),
        }
    }

    pub(crate) fn leave(&mut self) {
        self.music.notice_until = 0;
        self.playback = None;
        self.speaker_icon_until = 0;
        self.snake.pause();
        self.blocks.pause();
    }

    pub(super) fn back(&mut self) {
        self.leave();
        self.screen = match self.screen {
            Screen::Confirm(Action::Delete, _) => Screen::Alarm(AlarmRow::Delete),
            Screen::AlarmTime(_) if self.cursor == self.settings.alarms.len() => Screen::Alarms,
            Screen::AlarmTime(_) => Screen::Alarm(AlarmRow::Time),
            Screen::Sounds(_) => Screen::Alarm(AlarmRow::Sound),
            screen if screen == screen.root() => {
                self.cursor = 0;
                if screen != Screen::Settings && !self.settings.page_visible(PAGES.len() - 1) {
                    Screen::Settings
                } else {
                    self.first_page()
                }
            }
            screen => screen.root(),
        };
        if self.screen == Screen::Animations {
            self.scene_started = self.ms;
            self.music.pause(self.ms);
        }
    }

    fn turn(&mut self, turn: Turn) {
        match &mut self.screen {
            Screen::Network | Screen::Connect | Screen::Live => {}
            Screen::Time | Screen::Music => self.music.adjust(self.ms, turn),
            Screen::Weather => self.cursor = turn.step(self.cursor, crate::weather::PAGES),
            Screen::Confirm(_, yes) => *yes = !*yes,
            Screen::Snooze => {
                let offset = &mut self.settings.snooze_offset;
                *offset = (*offset + if turn == Turn::Right { 1 } else { -1 }).clamp(-8, 21);
            }
            Screen::Alarms => self.cursor = turn.step(self.cursor, self.settings.alarm_rows()),
            Screen::Alarm(row) => {
                *row = AlarmRow::ALL[turn.step(*row as usize, AlarmRow::ALL.len())]
            }
            Screen::AlarmTime(edit) | Screen::SetTime(edit) => edit.turn(turn),
            Screen::Sounds(sound) => {
                let next = Sound::ALL[turn.step(*sound as usize, Sound::ALL.len())];
                *sound = next;
                self.preview(next, next.duration_ms(), self.settings.volume.alarm);
            }
            Screen::Animations => {
                self.scene = self.art.turn_scene(self.scene, turn);
                self.speaker_icon_until = 0;
                self.scene_started = self.ms;
            }
            Screen::Games => self.cursor = turn.step(self.cursor, GAMES.len()),
            Screen::Snake => self.snake.turn(turn),
            Screen::Blocks => self.blocks.turn(turn),
            Screen::Pages(page) => *page = turn.step(*page, PAGES.len()),
            Screen::Settings => self.cursor = turn.step(self.cursor, SETTINGS.len()),
            Screen::Contrast => {
                self.settings.contrast_offset = turn.level(self.settings.contrast()) as i8 - 5
            }
            Screen::Brightness => self
                .settings
                .set_brightness(turn.level(self.settings.brightness())),
            Screen::Volume | Screen::AlarmVolume => {
                let level = if self.screen == Screen::AlarmVolume {
                    &mut self.settings.volume.alarm
                } else {
                    &mut self.settings.volume.artwork
                };
                *level = turn.level(*level);
                let volume = *level;
                self.preview(Sound::Classic, 220, volume);
            }
            Screen::Faces(face) => {
                *face = self.art.turn_face(*face, turn);
            }
        }
    }

    pub(crate) fn select(&mut self) {
        match self.screen {
            Screen::Network => self.screen = Screen::Connect,
            Screen::Connect | Screen::Live => {}
            Screen::Weather => self.turn(Turn::Right),
            Screen::Confirm(_, false) => self.back(),
            Screen::Confirm(Action::Reset, true) => self.reset_requested = true,
            Screen::Confirm(Action::Delete, true) => {
                self.settings.delete_alarm(self.cursor);
                self.cursor = self
                    .cursor
                    .min(self.settings.alarms.len().saturating_sub(1));
                self.screen = Screen::Alarms;
            }
            Screen::Time | Screen::Music => self.music.toggle(self.ms),
            Screen::Alarms if self.cursor == self.settings.alarms.len() => {
                self.screen = Screen::AlarmTime(EditTime::new(7, 0));
            }
            Screen::Alarms => self.screen = Screen::Alarm(AlarmRow::Time),
            Screen::Alarm(row) => {
                let alarm = &mut self.settings.alarms[self.cursor];
                match row {
                    AlarmRow::Time => {
                        self.screen = Screen::AlarmTime(EditTime::new(alarm.hour, alarm.minute))
                    }
                    AlarmRow::Enabled => {
                        alarm.enabled = !alarm.enabled;
                        alarm.snoozed_until = None;
                    }
                    AlarmRow::Puzzle => alarm.puzzle = !alarm.puzzle,
                    AlarmRow::Delete => self.screen = Screen::Confirm(Action::Delete, false),
                    AlarmRow::Sound => {
                        let sound = alarm.sound;
                        self.screen = Screen::Sounds(sound);
                        self.preview(sound, sound.duration_ms(), self.settings.volume.alarm);
                    }
                }
            }
            Screen::AlarmTime(ref mut edit) | Screen::SetTime(ref mut edit)
                if !edit.editing_minutes =>
            {
                edit.editing_minutes = true;
            }
            Screen::AlarmTime(edit) if self.cursor == self.settings.alarms.len() => {
                // Add only after confirming minutes. Back leaves the list untouched.
                self.cursor = self
                    .settings
                    .add_alarm(Alarm {
                        hour: edit.hour,
                        minute: edit.minute,
                        enabled: true,
                        ..Alarm::default()
                    })
                    .expect("Add alarm is hidden at capacity");
                self.screen = Screen::Alarm(AlarmRow::Time);
            }
            Screen::AlarmTime(edit) => {
                let alarm = &mut self.settings.alarms[self.cursor];
                (alarm.hour, alarm.minute) = (edit.hour, edit.minute);
                alarm.snoozed_until = None;
                self.back();
            }
            Screen::Sounds(sound) => {
                self.settings.alarms[self.cursor].sound = sound;
                self.back();
            }
            Screen::Animations => {
                self.settings.set_muted(!self.settings.muted());
                self.speaker_icon_until = self.ms + 850;
            }
            Screen::Games => {
                self.screen = if self.cursor == 0 {
                    self.snake.press(self.ms);
                    Screen::Snake
                } else {
                    self.blocks.press(self.ms);
                    Screen::Blocks
                };
            }
            Screen::Snake => self.snake.press(self.ms),
            Screen::Blocks => self.blocks.press(self.ms),
            Screen::Pages(page) => {
                let _ = self
                    .settings
                    .set_visible(page, !self.settings.page_visible(page));
            }
            Screen::Settings => {
                self.screen = match self.cursor {
                    0 => Screen::Volume,
                    1 => Screen::AlarmVolume,
                    2 => Screen::Brightness,
                    3 => Screen::Contrast,
                    4 => Screen::Faces(self.settings.face),
                    5 => Screen::Snooze,
                    7 => Screen::Network,
                    8 => Screen::Pages(0),
                    9 => Screen::Confirm(Action::Reset, false),
                    _ => {
                        let now = self.wall_time.unwrap_or_default();
                        Screen::SetTime(EditTime::new(now.hour() as u8, now.minute() as u8))
                    }
                };
            }
            Screen::Brightness
            | Screen::Contrast
            | Screen::Volume
            | Screen::AlarmVolume
            | Screen::Snooze => self.back(),
            Screen::Faces(face) => {
                self.settings.face = face;
            }
            Screen::SetTime(edit) => {
                // A manual boot has no date to compare with the last dismissal.
                if self.wall_time.is_none() {
                    self.settings.dismissed_minute = None;
                    for alarm in &mut self.settings.alarms {
                        alarm.snoozed_until = None;
                    }
                }
                self.wall_time = self.wall_time.unwrap_or_default().date().and_hms_opt(
                    edit.hour.into(),
                    edit.minute.into(),
                    0,
                );
                self.manual_time = true;
                self.back();
            }
        }
    }
}
