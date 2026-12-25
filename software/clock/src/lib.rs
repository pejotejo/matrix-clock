#![no_std]
extern crate alloc;
#[cfg(test)]
extern crate std;

mod animals;
mod animations;
pub mod art;
mod blocks;
mod coast;
mod faces;
mod feeds;
pub mod home_assistant;
mod landscapes;
pub mod live;
pub mod matrix;
mod motion;
mod music;
mod navigation;
mod night;
mod pages;
mod safe;
mod settings;
mod snake;
mod sounds;
#[cfg(test)]
mod tests;
mod weather;

use blocks::Blocks;
use chrono::{NaiveDateTime, TimeDelta, Timelike};
pub use faces::Face;
use navigation::Screen;
pub use settings::{Alarm, Alarms, LegacySettings, MAX_ALARMS, Settings};
use snake::Snake;
use sounds::Track;
pub use sounds::{Playback, Player, SAMPLE_RATE, Sound};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
}

impl Turn {
    fn step(self, current: usize, count: usize) -> usize {
        match self {
            Self::Left => (current + count - 1) % count,
            Self::Right => (current + 1) % count,
        }
    }

    fn level(self, current: u8) -> u8 {
        match self {
            Self::Left => (current - 1).max(1),
            Self::Right => (current + 1).min(10),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Input {
    Previous,
    Back,
    Next,
    ValueTurn(Turn),
    ValuePress,
}

struct ActiveAlarm {
    index: usize,
    puzzle: Option<safe::Safe>,
}

pub struct Clock {
    reset_requested: bool,
    art: art::Library,
    live: live::Live,
    settings: Settings,
    network: home_assistant::NetworkView,
    ms: u64,
    wall_time: Option<NaiveDateTime>,
    manual_time: bool,
    playback: Option<Playback>,
    music: music::Music,
    weather: weather::Weather,
    active_alarm: Option<ActiveAlarm>,
    screen: Screen,
    // Preserve the selected row while exploring a submenu.
    cursor: usize,
    scene: usize,
    scene_started: u64,
    speaker_icon_until: u64,
    snooze_notice_until: u64,
    snake: Snake,
    blocks: Blocks,
}

impl Clock {
    pub fn boot(mut settings: Settings, now: Option<NaiveDateTime>) -> Self {
        assert!(settings.valid());
        if settings.face == Face::Retired {
            settings.face = Face::Aurora;
        }
        let mut clock = Self {
            reset_requested: false,
            art: art::Library::default(),
            live: live::Live::default(),
            music: music::Music::new(settings.volume.artwork),
            weather: weather::Weather::default(),
            settings,
            wall_time: now,
            manual_time: false,
            network: Default::default(),
            ms: 0,
            playback: None,
            active_alarm: None,
            screen: Screen::Time,
            cursor: 0,
            scene: 0,
            scene_started: 0,
            speaker_icon_until: 0,
            snooze_notice_until: 0,
            snake: Snake::default(),
            blocks: Blocks::default(),
        };
        clock.screen = clock.first_page();
        clock.tick(now, 0);
        clock
    }

    // Use local wall time for daily alarms, elapsed time for motion and sound.
    pub fn tick(&mut self, sync: Option<NaiveDateTime>, ms: u64) {
        let elapsed = TimeDelta::milliseconds(ms.saturating_sub(self.ms) as i64);
        self.ms = ms;
        let expected = self.wall_time.map(|t| t + elapsed);
        if let Some(now) = sync {
            self.manual_time = false;
            // Keep a live snooze on elapsed time across a DST change or clock
            // correction. After power loss only the stored wall deadline exists.
            if let Some(previous) = expected {
                let jump = (now - previous).num_seconds();
                if jump.abs() >= 2 {
                    for alarm in &mut self.settings.alarms {
                        if let Some(deadline) = alarm.snoozed_until {
                            alarm.snoozed_until = deadline
                                .checked_add(jump)
                                .filter(|s| chrono::DateTime::from_timestamp(*s, 0).is_some());
                        }
                    }
                }
            }
        }
        self.wall_time = sync.or(expected);
        if let Some(now) = self.wall_time
            && !self.ringing()
            && let Some(slot) = self.due_alarm(now)
        {
            if matches!(self.screen, Screen::Snake | Screen::Blocks) {
                self.back();
            }
            self.music.pause(ms);
            self.active_alarm = Some(ActiveAlarm {
                index: slot,
                puzzle: self.settings.alarms[slot].puzzle.then(|| {
                    safe::Safe::new(
                        minute_id(now) as u32 ^ (ms as u32).rotate_left(13) ^ slot as u32,
                    )
                }),
            });
            self.playback = Some(Playback {
                track: Track::Ringtone(self.settings.alarms[slot].sound),
                offset_ms: 0,
                volume: self.settings.volume.alarm,
                started: ms,
                duration: None,
            });
        }
        match self.screen {
            Screen::Snake => self.snake.tick(ms),
            Screen::Blocks => self.blocks.tick(ms),
            _ => {}
        }
    }

    /// Latched until the host erases persistent data and boots a fresh clock.
    pub fn factory_reset_requested(&self) -> bool {
        self.reset_requested
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn manual_time(&self) -> bool {
        self.manual_time
    }

    pub fn ringing(&self) -> bool {
        self.active_alarm.is_some()
    }

    fn puzzle(&self) -> Option<&safe::Safe> {
        self.active_alarm.as_ref()?.puzzle.as_ref()
    }

    fn due_alarm(&mut self, now: NaiveDateTime) -> Option<usize> {
        let seconds = now.and_utc().timestamp();
        for (slot, alarm) in self.settings.alarms.iter_mut().enumerate() {
            if let Some(due) = alarm.snoozed_until
                && seconds >= due
            {
                // A restart during the snoozed minute should resume the alarm.
                // Discard older occurrences just like missed daily alarms.
                if seconds - due < 60 && alarm.enabled {
                    return Some(slot);
                }
                alarm.snoozed_until = None;
            }
        }
        if self.settings.dismissed_minute == Some(minute_id(now)) {
            return None;
        }
        self.settings
            .alarms
            .iter()
            .position(|a| a.enabled && a.hour == now.hour() as u8 && a.minute == now.minute() as u8)
    }

    fn preview(&mut self, sound: Sound, duration: u64, volume: u8) {
        self.playback = Some(Playback {
            track: Track::Ringtone(sound),
            offset_ms: 0,
            volume,
            started: self.ms,
            duration: Some(duration),
        });
    }

    pub fn audio(&self) -> Option<Playback> {
        // Alarms and their previews take priority over scenes and music.
        if let Some(play) = self.playback.clone()
            && play
                .duration
                .is_none_or(|limit| self.ms - play.started < limit)
        {
            return Some(play);
        }
        if self.screen != Screen::Animations
            && let Some(music) = self.music.playback(self.ms)
        {
            return Some(music);
        }
        if self.settings.muted() {
            return None;
        }
        let track = match self.screen {
            Screen::Animations => self.art.scene_sound(self.scene)?,
            Screen::Time if self.wall_time.is_some() && !self.music.remote_playing(self.ms) => {
                self.art.face_sound(self.settings.face)?
            }
            _ => return None,
        };
        let elapsed = self.ms - self.scene_started;
        let mut play = Playback {
            track,
            volume: self.settings.volume.artwork,
            started: self.scene_started,
            offset_ms: elapsed,
            duration: None,
        };
        // Short effects can repeat at long intervals without storing silence.
        if let Track::Scene(sound) = play.track
            && let scene = &animations::SCENES[sound]
            && let Some(period) = scene.interval_ms
        {
            play.offset_ms = elapsed % period;
            let duration = scene.audio.len() as u64 * 1000 / u64::from(sounds::SCENE_RATE);
            if play.offset_ms >= duration {
                return None;
            }
            play.started = self.ms - play.offset_ms;
            play.duration = Some(duration);
        }
        Some(play)
    }

    pub fn brightness(&self) -> u8 {
        self.settings.brightness()
    }

    /// Normalized LED on-time. Give the first few steps more room for night use.
    pub fn brightness_duty(&self) -> u8 {
        const DUTY: [u8; 10] = [4, 9, 22, 48, 91, 153, 178, 204, 229, 255];
        DUTY[usize::from(self.brightness() - 1)]
    }
}

fn minute_id(time: NaiveDateTime) -> i64 {
    time.and_utc().timestamp().div_euclid(60)
}
