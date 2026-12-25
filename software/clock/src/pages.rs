use chrono::Timelike;

use crate::{
    Clock, Sound,
    animations::SCENES,
    faces::digits,
    matrix::{ACCENT, MUTED, Matrix, WHITE},
    navigation::{Action, AlarmRow, GAMES, SETTINGS, Screen},
};

impl Clock {
    pub fn label(&self) -> &str {
        if self.ringing() {
            return if self.puzzle().is_some() {
                "Unlock the safe"
            } else {
                "Wake up"
            };
        }
        match self.screen {
            Screen::Time if self.wall_time.is_none() => "Time not set",
            Screen::Time => "Local time",
            Screen::Music => self.music.label(self.ms),
            Screen::Weather => self.weather.label(self.ms),
            Screen::Snooze => "Snooze",
            Screen::Alarms => "Daily alarms",
            Screen::Alarm(_) => "Edit alarm",
            Screen::Confirm(Action::Reset, _) => "Factory reset",
            Screen::Confirm(Action::Delete, _) => "Delete alarm",
            Screen::AlarmTime(_) if self.cursor == self.settings.alarms.len() => "Add alarm",
            Screen::AlarmTime(_) => "Alarm time",
            Screen::Sounds(sound) => sound.name(),
            Screen::Animations => self.scene_name(self.scene),
            Screen::Games => "Games",
            Screen::Live => "Live",
            Screen::Snake => "Snake",
            Screen::Blocks => "Blocks",
            Screen::Settings => "Settings",
            Screen::Pages(_) => "Pages",
            Screen::Brightness => "Brightness",
            Screen::Contrast => "Contrast",
            Screen::Volume => "Volume",
            Screen::AlarmVolume => "Alarm volume",
            Screen::Faces(face) => self.face_name(face),
            Screen::Network => "Network status",
            Screen::Connect => "Connect WiFi",
            Screen::SetTime(_) => "Set time",
        }
    }

    pub fn hint(&self) -> &'static str {
        if self.ringing() {
            return if self.puzzle().is_some() {
                "Turn to twelve · Press to lock each dial · Buttons 1–3 snooze"
            } else {
                "Buttons 1–3 snooze · Press the wheel to dismiss"
            };
        }
        match self.screen {
            Screen::Live => "Send a 64 × 32 RGB frame to POST /live",
            Screen::Pages(_) => "Press to show or hide · Keep one page visible",
            Screen::Network => "Press to start setup · Back to cancel",
            Screen::Connect => "Back to stop setup",
            Screen::Time if self.wall_time.is_none() => "Settings → Set time",
            Screen::Time | Screen::Music => self.music.hint(self.ms),
            Screen::Weather => "Turn or press to change view",
            Screen::Confirm(Action::Reset, _) => "Erases alarms, Wi-Fi, Home Assistant and uploads",
            Screen::Confirm(Action::Delete, _) => {
                "Turn to choose · Press to confirm · Back to cancel"
            }
            Screen::Alarms if self.cursor == self.settings.alarms.len() => {
                "Press to set a new daily alarm"
            }
            Screen::Alarms if self.settings.alarms.is_full() => {
                "Eight alarms saved · Select one to edit or delete"
            }
            Screen::AlarmTime(edit) | Screen::SetTime(edit) => {
                if edit.editing_minutes {
                    "Set minutes · Press to save"
                } else {
                    "Set hour · Press for minutes"
                }
            }
            Screen::Alarm(AlarmRow::Enabled) => "Press to turn on or off · Back for alarms",
            Screen::Alarm(AlarmRow::Puzzle) => "Press to require three dials for dismissal",
            Screen::Sounds(_) => "Turn to listen · Press to save · Back to cancel",
            Screen::Animations if self.settings.muted() => "Turn to switch · Press to unmute",
            Screen::Animations => "Turn to switch · Press to mute",
            Screen::Snake => self.snake.hint(),
            Screen::Blocks => self.blocks.hint(),
            Screen::Brightness
            | Screen::Contrast
            | Screen::Volume
            | Screen::AlarmVolume
            | Screen::Snooze => "Turn to adjust · Press to finish",
            Screen::Faces(_) => "Turn to preview · Press to apply · Back to settings",
            _ => "Scroll to browse · Press to select",
        }
    }

    /// The original indexed demos already specify linear panel intensities.
    pub fn uses_panel_palette(&self) -> bool {
        !self.ringing()
            && self.screen == Screen::Animations
            && SCENES.get(self.scene).is_some_and(|s| s.native_palette)
    }

    pub fn render(&self) -> Matrix {
        let mut m = self.draw_page();
        m.adjust_contrast(self.settings.contrast_offset);
        m
    }

    fn draw_page(&self) -> Matrix {
        let mut m = Matrix::default();
        if self.reset_requested {
            m.small(16, 9, b"Erasing", ACCENT);
            m.small(4, 18, b"Keep power on", WHITE);
            return m;
        }
        if let Some(puzzle) = self.puzzle() {
            let now = self.wall_time.unwrap();
            puzzle.draw(&mut m, &digits(now.hour() as u8, now.minute() as u8));
            return m;
        }
        if self.ringing() {
            let pulse = if self.ms % 600 < 300 { ACCENT } else { WHITE };
            m.bell(2, pulse);
            m.bell(57, pulse);
            m.text(12, 1, b"WAKE UP", pulse);
            m.time(
                self.wall_time.map(|t| (t.hour() as u8, t.minute() as u8)),
                10,
                WHITE,
            );
            m.small(1, 26, b"1-3 ZZZ PUSH OFF", WHITE);
            return m;
        }
        if self.ms < self.snooze_notice_until {
            snooze(&mut m, b"Snoozed", self.settings.snooze_minutes());
            return m;
        }
        match self.screen {
            Screen::Live => self.live.draw(&mut m),
            Screen::Network => self.network.info(&mut m),
            Screen::Connect => self.network.draw(&mut m),
            Screen::Time if self.ms < self.music.notice_until => self.music.draw(&mut m, self.ms),
            Screen::Time => self.draw_time(&mut m),
            Screen::Music => self.music.draw(&mut m, self.ms),
            Screen::Weather => self.weather.draw(
                self.ms,
                &mut m,
                self.wall_time.unwrap_or_default().date(),
                self.cursor,
            ),
            Screen::Snooze => snooze(&mut m, b"Snooze", self.settings.snooze_minutes()),
            Screen::Alarms => {
                list(
                    &mut m,
                    b"Alarms",
                    self.cursor,
                    self.settings.alarm_rows(),
                    |m, i, y| {
                        let Some(alarm) = self.settings.alarms.get(i) else {
                            m.small(8, y, b"Add alarm", ACCENT);
                            m.rect(54, y, 1, 5, WHITE);
                            m.rect(52, y + 2, 5, 1, WHITE);
                            return;
                        };
                        m.small(8, y, &[b'1' + i as u8], WHITE);
                        m.small(17, y, &digits(alarm.hour, alarm.minute), MUTED);
                        if alarm.puzzle {
                            m.rect(41, y, 3, 2, ACCENT);
                            m.0[y + 1][42] = 0;
                            m.rect(40, y + 2, 5, 3, ACCENT);
                        }
                        enabled(m, y, alarm.enabled);
                    },
                );
            }
            Screen::Confirm(action, yes) => {
                if action == Action::Reset {
                    m.small(1, 26, b"WiFi Alarms Art", ACCENT);
                }
                list(
                    &mut m,
                    self.label().as_bytes(),
                    usize::from(yes),
                    2,
                    |m, i, y| {
                        if i == 0 {
                            m.small(8, y, b"Cancel", WHITE);
                        } else {
                            let text: &[u8] = match action {
                                Action::Delete => b"Delete alarm",
                                Action::Reset => b"Erase all",
                            };
                            m.small(8, y, text, ACCENT);
                        }
                    },
                );
            }
            Screen::Alarm(row) => {
                let alarm = self.settings.alarms[self.cursor];
                let mut title = *b"Alarm 1";
                title[6] += self.cursor as u8;
                list(
                    &mut m,
                    &title,
                    row as usize,
                    AlarmRow::ALL.len(),
                    |m, i, y| match i {
                        0 => {
                            m.small(8, y, b"Time", MUTED);
                            m.small(40, y, &digits(alarm.hour, alarm.minute), WHITE);
                        }
                        1 => {
                            m.small(8, y, b"Active", MUTED);
                            enabled(m, y, alarm.enabled);
                        }
                        2 => {
                            m.small(8, y, b"Tone", MUTED);
                            m.small(32, y, alarm.sound.name().as_bytes(), ACCENT);
                        }
                        3 => {
                            m.small(8, y, b"Puzzle", MUTED);
                            enabled(m, y, alarm.puzzle);
                        }
                        _ => m.small(8, y, b"Delete alarm", ACCENT),
                    },
                );
            }
            Screen::AlarmTime(edit) | Screen::SetTime(edit) => {
                m.small(2, 1, self.label().as_bytes(), WHITE);
                m.small(
                    46,
                    1,
                    if edit.editing_minutes {
                        b"MIN"
                    } else {
                        b"HOUR"
                    },
                    ACCENT,
                );
                m.time(Some((edit.hour, edit.minute)), 10, WHITE);
                m.rect(if edit.editing_minutes { 37 } else { 5 }, 27, 22, 2, ACCENT);
            }
            Screen::Sounds(sound) => {
                list(
                    &mut m,
                    b"Ringtone",
                    sound as usize,
                    Sound::ALL.len(),
                    |m, i, y| {
                        m.small(8, y, Sound::ALL[i].name().as_bytes(), MUTED);
                        if self.settings.alarms[self.cursor].sound == Sound::ALL[i] {
                            checked(m, 52, y);
                        }
                    },
                );
            }
            Screen::Animations => {
                self.art
                    .draw_scene(&mut m, self.scene, self.ms - self.scene_started);
                if self.ms < self.speaker_icon_until {
                    m.rect(50, 0, 14, 10, 0);
                    m.glyph(51, 1, [1, 3, 31, 31, 31, 3, 1], 1, WHITE);
                    if self.settings.muted() {
                        m.glyph(58, 1, [0, 17, 10, 4, 10, 17, 0], 1, ACCENT);
                    } else {
                        m.glyph(58, 1, [4, 2, 9, 5, 9, 2, 4], 1, WHITE);
                    }
                }
            }
            Screen::Games => {
                list(&mut m, b"Games", self.cursor, GAMES.len(), |m, i, y| {
                    m.small(8, y, GAMES[i].as_bytes(), MUTED);
                    if i == 0 {
                        m.rect(46, y, 6, 2, ACCENT);
                        m.rect(50, y + 2, 2, 2, ACCENT);
                        m.rect(50, y + 3, 5, 2, ACCENT);
                        m.rect(58, y + 2, 2, 2, WHITE);
                    } else {
                        m.rect(46, y, 5, 2, WHITE);
                        m.rect(46, y + 3, 2, 2, WHITE);
                        m.rect(50, y + 3, 8, 2, ACCENT);
                    }
                });
            }
            Screen::Snake => self.snake.draw(&mut m, self.ms),
            Screen::Blocks => self.blocks.draw(&mut m, self.ms),
            Screen::Pages(selected) => {
                let names = crate::home_assistant::PAGES;
                list(&mut m, b"Show pages", selected, names.len(), |m, i, y| {
                    m.small(6, y, names[i].as_bytes(), WHITE);
                    if self.settings.page_visible(i) {
                        m.small(52, y, b"ON", WHITE);
                    } else {
                        m.small(50, y, b"OFF", ACCENT);
                    }
                });
            }
            Screen::Settings => {
                list(
                    &mut m,
                    b"Settings",
                    self.cursor,
                    SETTINGS.len(),
                    |m, i, y| {
                        if i == SETTINGS.len() - 1 {
                            m.small(5, y, SETTINGS[i].as_bytes(), ACCENT);
                            return;
                        }
                        let label = if i == 1 { "Alarm vol" } else { SETTINGS[i] };
                        m.small(8, y, label.as_bytes(), MUTED);
                        match i {
                            0 => level_number(m, y, self.settings.volume.artwork),
                            1 => level_number(m, y, self.settings.volume.alarm),
                            2 => level_number(m, y, self.settings.brightness()),
                            3 => level_number(m, y, self.settings.contrast()),
                            5 => level_number(m, y, self.settings.snooze_minutes()),
                            _ => m.small(56, y, b">", WHITE),
                        }
                    },
                );
            }
            Screen::Faces(face) => {
                // Offer a preview even before the first time sync.
                let now = self.wall_time.unwrap_or_default();
                let preview = if self.wall_time.is_some() {
                    now
                } else {
                    now.date()
                        .and_hms_opt(10, 8, (self.ms / 1000 % 60) as u32)
                        .unwrap()
                };
                self.draw_face(&mut m, face, preview);
                if self.settings.face == face {
                    for (dx, dy) in [(0, 2), (1, 3), (2, 2), (3, 1), (4, 0)] {
                        m.0[dy][59 + dx] = ACCENT;
                    }
                }
            }
            Screen::Brightness | Screen::Contrast | Screen::Volume | Screen::AlarmVolume => {
                let level = match self.screen {
                    Screen::Brightness => self.settings.brightness(),
                    Screen::Contrast => self.settings.contrast(),
                    Screen::AlarmVolume => self.settings.volume.alarm,
                    _ => self.settings.volume.artwork,
                };
                m.small(2, 3, self.label().as_bytes(), WHITE);
                level_number(&mut m, 3, level);
                if self.screen == Screen::Contrast {
                    // Compare shadows, highlights and saturated colors as the wheel turns.
                    for i in 0..10 {
                        let shade = 24 + i as u32 * 24;
                        m.rect(2 + 6 * i, 22, 6, 4, shade * 0x010101);
                        m.rect(2 + 6 * i, 26, 6, 4, (shade << 16) | (255 - shade));
                    }
                }
                for i in 0..10 {
                    m.rect(
                        3 + i * 6,
                        14,
                        4,
                        if self.screen == Screen::Contrast {
                            5
                        } else {
                            10
                        },
                        if i < level as usize { ACCENT } else { 0x303030 },
                    );
                }
            }
        }
        m
    }

    fn draw_time(&self, m: &mut Matrix) {
        let Some(now) = self.wall_time else {
            m.small(3, 1, b"Settings", WHITE);
            m.small(3, 9, b"> Set time", ACCENT);
            m.time(None, 17, WHITE);
            return;
        };
        self.draw_face(m, self.settings.face, now);
    }

    fn draw_face(&self, m: &mut Matrix, face: crate::Face, now: chrono::NaiveDateTime) {
        let hm = (now.hour() as u8, now.minute() as u8);
        let next = self
            .settings
            .alarms
            .iter()
            .filter(|a| a.enabled)
            .map(|a| (a.hour, a.minute))
            .min_by_key(|&time| (time <= hm, time));
        self.art.draw_face(m, face, now, next);
    }
}

fn snooze(m: &mut Matrix, title: &[u8], minutes: u8) {
    m.small(3, 3, title, ACCENT);
    let digits = digits(0, minutes);
    if minutes >= 10 {
        m.glyph(7, 12, crate::matrix::glyph(digits[3]), 2, WHITE);
    }
    m.glyph(19, 12, crate::matrix::glyph(digits[4]), 2, WHITE);
    m.text(35, 18, b"MIN", WHITE);
}

fn enabled(m: &mut Matrix, y: usize, on: bool) {
    if on {
        m.small(50, y, b"ON", ACCENT);
    } else {
        m.small(48, y, b"OFF", MUTED);
    }
}

fn level_number(m: &mut Matrix, y: usize, level: u8) {
    let tens = if level >= 10 { b'0' + level / 10 } else { b' ' };
    m.small(54, y, &[tens, b'0' + level % 10], WHITE);
}

fn checked(m: &mut Matrix, x: usize, y: usize) {
    for (dx, dy) in [(0, 2), (1, 3), (2, 4), (3, 3), (4, 2), (5, 1), (6, 0)] {
        m.0[y + dy][x + dx] = ACCENT;
    }
}

// One heading, then a three-row window that keeps the cursor near the center.
fn list(
    m: &mut Matrix,
    title: &[u8],
    selected: usize,
    count: usize,
    mut draw: impl FnMut(&mut Matrix, usize, usize),
) {
    m.small(2, 1, title, WHITE);
    m.rect(1, 7, 62, 1, 0x414141);
    let first = selected.saturating_sub(1).min(count.saturating_sub(3));
    for i in first..(first + 3).min(count) {
        let y = 10 + (i - first) * 8;
        draw(m, i, y);
        if i == selected {
            for pixel in m.0[y - 1..y + 6].as_flattened_mut() {
                *pixel = match *pixel {
                    0 => WHITE,
                    ACCENT => 0xd00000,
                    _ => 0,
                };
            }
            m.rect(0, y - 1, 4, 7, ACCENT);
        }
    }
}
