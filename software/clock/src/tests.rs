use super::{
    Clock, Face, Input, Input::*, Sound, Track, Turn::*, home_assistant::State, settings::Settings,
};
use chrono::{NaiveDate, Timelike};

fn time(day: u32, hour: u32, minute: u32) -> chrono::NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, day)
        .unwrap()
        .and_hms_opt(hour, minute, 0)
        .unwrap()
}

const PLUS: Input = ValueTurn(Right);
const MINUS: Input = ValueTurn(Left);

// Pixel comparisons use the unmodified artwork at contrast 5.
fn neutral_settings() -> Settings {
    Settings {
        contrast_offset: 0,
        ..Settings::default()
    }
}

fn drive(clock: &mut Clock, inputs: &[Input]) {
    for &event in inputs {
        clock.input(event);
        let _ = clock.render();
    }
}

#[test]
fn alarm_survives_power_loss_and_dismissal_lasts_through_reboot() {
    let mut clock = Clock::boot(Settings::default(), Some(time(20, 8, 58)));
    drive(
        &mut clock,
        &[
            Next, ValuePress, ValuePress, PLUS, ValuePress, MINUS, ValuePress, PLUS, ValuePress,
        ],
    );
    let alarm = State::from(&clock).alarms[0];
    assert_eq!((alarm.hour, alarm.minute, alarm.enabled), (8, 59, true));

    let mut clock = Clock::boot(clock.settings().clone(), Some(time(20, 8, 59)));
    assert!(clock.audio().is_some());
    clock.input(ValueTurn(Left));
    assert!(State::from(&clock).ringing);
    clock.input(ValuePress);

    let mut clock = Clock::boot(clock.settings().clone(), Some(time(20, 8, 59)));
    assert!(clock.audio().is_none());
    assert_eq!(clock.label(), "Local time");
    clock.tick(Some(time(21, 8, 59)), 100);
    assert!(clock.audio().is_some());
    clock.tick(Some(time(21, 9, 0)), 60100);
    assert!(State::from(&clock).ringing);
    clock.input(ValuePress);
    assert!(!State::from(&clock).ringing);
}

#[test]
fn animation_page_displays_each_scene_directly_and_starts_it_at_zero() {
    let mut clock = Clock::boot(neutral_settings(), None);
    drive(&mut clock, &[Next, Next, Next]);
    for scene in &super::animations::SCENES {
        assert_eq!(clock.label(), scene.name);
        let mut first = super::matrix::Matrix::default();
        (scene.draw)(&mut first, 0);
        assert!(clock.render() == first);
        clock.tick(None, clock.ms + 520);
        assert!(first != clock.render());
        clock.input(PLUS);
    }
    assert_eq!(clock.label(), "Starship");
    drive(&mut clock, &[MINUS, Next]);
    assert_eq!(clock.label(), "Music · Demo");
    clock.input(Previous);
    assert_eq!(clock.label(), "Eyes");
    clock.input(Back);
    assert!(clock.control("page", "Animations"));
    assert_eq!(clock.label(), "Eyes");
    drive(&mut clock, &[Next, Next]);
    assert_eq!(clock.label(), "Games");
}

#[test]
fn game_side_buttons_are_locked_until_back_and_blocks_rotate_both_ways() {
    let mut clock = Clock::boot(Settings::default(), None);
    drive(
        &mut clock,
        &[Previous, Previous, Previous, ValuePress, Next, Previous],
    );
    assert_eq!(clock.label(), "Snake");
    assert!(clock.side_buttons().is_none());
    drive(&mut clock, &[Back, PLUS, ValuePress]);
    assert_eq!(clock.label(), "Blocks");
    let start = clock.render();
    clock.input(Previous);
    let left = clock.render();
    assert!(left != start);
    clock.input(Next);
    assert!(clock.render() == start);
    clock.input(Next);
    assert!(clock.render() != start && clock.render() != left);
    drive(&mut clock, &[ValuePress, Next, Previous]);
    assert_eq!(clock.label(), "Blocks");
    drive(&mut clock, &[Back, Next]);
    assert_eq!(clock.label(), "Live");
    clock.input(Next);
    assert_eq!(clock.label(), "Settings");
}

#[test]
fn game_pauses_on_exit_and_alarm_interrupts_blocks() {
    let now = time(20, 6, 59);
    let mut settings = Settings::default();
    settings.alarms[0].enabled = true;
    let mut clock = Clock::boot(settings, Some(now));
    drive(&mut clock, &[Previous, Previous, Previous, ValuePress]);
    assert_eq!(clock.label(), "Snake");
    let start = clock.render();
    clock.tick(None, 300);
    let moved = clock.render();
    assert!(start != moved);
    clock.input(Back);
    clock.tick(None, 1600);
    clock.input(ValuePress);
    assert!(clock.render() == moved);
    drive(&mut clock, &[Back, PLUS, ValuePress]);
    assert_eq!(clock.label(), "Blocks");
    clock.tick(None, 60000);
    assert!(clock.ringing());
    clock.input(Back);
    assert_eq!(clock.label(), "Games");
}

#[test]
fn settings_are_bounded_and_only_volume_previews_sound() {
    let now = time(1, 0, 0);
    let mut clock = Clock::boot(Settings::default(), Some(now));
    drive(&mut clock, &[Previous, PLUS, PLUS, ValuePress]);
    for _ in 0..15 {
        clock.input(ValueTurn(Left));
    }
    assert_eq!(clock.brightness(), 1);
    assert_eq!(clock.brightness_duty(), 4);
    for level in 2..=10 {
        let previous = clock.brightness_duty();
        clock.input(PLUS);
        assert_eq!(clock.brightness(), level);
        assert!(clock.brightness_duty() > previous);
    }
    assert_eq!(clock.brightness_duty(), 255);
    assert!(clock.audio().is_none());
    drive(&mut clock, &[Back, MINUS, MINUS, ValuePress]);
    for _ in 0..15 {
        clock.input(ValueTurn(Right));
    }
    assert_eq!(clock.audio().unwrap().volume, 10);
    clock.tick(Some(now), 250);
    assert!(clock.audio().is_none());
}

#[test]
fn alarm_level_controls_previews_and_snoozes_independently_of_artwork() {
    let mut clock = Clock::boot(Settings::default(), Some(time(1, 6, 59)));
    assert!(clock.control("alarm1_enabled", "ON"));
    drive(&mut clock, &[Previous, PLUS, ValuePress, PLUS, PLUS]);
    assert_eq!(clock.label(), "Alarm volume");
    assert_eq!(clock.audio().unwrap().volume, 6);
    drive(&mut clock, &[Back, MINUS, ValuePress, MINUS]);
    assert_eq!(clock.audio().unwrap().volume, 3);
    drive(
        &mut clock,
        &[Next, Next, ValuePress, PLUS, PLUS, ValuePress],
    );
    assert_eq!(clock.audio().unwrap().volume, 6);
    clock.input(PLUS);
    assert_eq!(clock.audio().unwrap().volume, 6);
    drive(&mut clock, &[Next, Next]);
    assert_eq!(clock.audio().unwrap().volume, 3);

    let mut clock = Clock::boot(clock.settings().clone(), Some(time(1, 7, 0)));
    assert!(clock.ringing());
    assert_eq!(clock.audio().unwrap().volume, 6);
    clock.input(Back);
    clock.tick(None, 9 * 60_000);
    assert!(clock.ringing());
    assert_eq!(clock.audio().unwrap().volume, 6);
}

#[test]
fn contrast_changes_midtones_live_without_changing_brightness_or_volume() {
    let mut clock = Clock::boot(Settings::default(), None);
    let initial = State::from(&clock);
    drive(&mut clock, &[Previous, PLUS, PLUS, PLUS, ValuePress]);
    assert_eq!(clock.label(), "Contrast");
    assert_eq!(initial.contrast, 7);
    drive(&mut clock, &[MINUS, MINUS]);
    assert_eq!(State::from(&clock).contrast, 5);
    let neutral = clock.render();
    for _ in 0..10 {
        clock.input(MINUS);
    }
    let low = clock.render();
    assert_eq!(State::from(&clock).contrast, 1);
    for _ in 0..12 {
        clock.input(PLUS);
    }
    let high = clock.render();
    assert_eq!(State::from(&clock).contrast, 10);
    // Compare the same shadow and highlight on the calibration strip.
    assert!(low.0[22][14] > neutral.0[22][14] && neutral.0[22][14] > high.0[22][14]);
    assert!(low.0[22][44] < neutral.0[22][44] && neutral.0[22][44] < high.0[22][44]);
    assert!(clock.audio().is_none());
    drive(&mut clock, &[ValuePress, Back]);
    let saved = State::from(&Clock::boot(clock.settings().clone(), None));
    assert_eq!(saved.contrast, 10);
    assert_eq!(
        (saved.brightness, saved.volume),
        (initial.brightness, initial.volume)
    );
}

#[test]
fn contrast_extremes_preserve_black_white_and_channel_order() {
    for offset in -4..=5 {
        let mut ramp = super::matrix::Matrix::default();
        for (i, pixel) in ramp.0.as_flattened_mut()[..256].iter_mut().enumerate() {
            *pixel = i as u32 * 0x010101;
        }
        let original = ramp;
        ramp.adjust_contrast(offset);
        let values = &ramp.0.as_flattened()[..256];
        assert_eq!((values[0], values[255]), (0, 0xffffff));
        assert!(values.is_sorted());
        if offset == 0 {
            assert!(ramp == original);
        }
    }
}

#[test]
fn offline_boot_waits_for_a_time_and_can_run_without_wifi() {
    let mut saved = Settings::default();
    saved.alarms[0].enabled = true;
    saved.alarms[0].hour = 1;
    let mut clock = Clock::boot(saved, None);
    clock.tick(None, 3_600_000);
    assert_eq!(clock.label(), "Time not set");
    assert!(clock.audio().is_none());
    drive(
        &mut clock,
        &[Previous, MINUS, MINUS, MINUS, MINUS, ValuePress],
    );
    clock.input(ValueTurn(Left)); // 23:00
    clock.input(ValuePress);
    clock.input(ValueTurn(Left)); // 23:59
    clock.input(ValuePress);
    assert!(clock.manual_time());
    clock.tick(None, 3_660_000);
    assert_eq!(
        (
            clock.wall_time.unwrap().hour(),
            clock.wall_time.unwrap().minute()
        ),
        (0, 0)
    );
    clock.tick(None, 7_260_000);
    assert!(clock.ringing());
    clock.input(Next);
    assert!(!clock.ringing());
    clock.tick(Some(time(21, 8, 15)), 7_261_000);
    assert!(!clock.manual_time());
    assert_eq!(clock.wall_time.unwrap(), time(21, 8, 15));
}

#[test]
fn animation_loops_keep_the_original_frame_counts_and_timing() {
    for (draw, count, delay) in [
        (
            super::animations::crab as fn(&mut super::matrix::Matrix, u64),
            16,
            90,
        ),
        (super::animations::starship, 32, 64),
    ] {
        let mut first = super::matrix::Matrix::default();
        draw(&mut first, 0);
        let mut frame = super::matrix::Matrix::default();
        draw(&mut frame, delay - 1);
        assert!(frame == first);
        for i in 1..count {
            draw(&mut frame, delay * i);
            assert!(frame != first);
        }
        draw(&mut frame, delay * count);
        assert!(frame == first);
    }
}

#[test]
fn offline_dismissal_does_not_silence_a_new_day_after_power_loss() {
    let mut saved = Settings::default();
    saved.alarms[0].enabled = true;
    saved.alarms[0].hour = 0;
    for _ in 0..2 {
        let mut clock = Clock::boot(saved, None);
        for event in [
            Previous, MINUS, MINUS, MINUS, MINUS, ValuePress, ValuePress, ValuePress,
        ] {
            clock.input(event);
        }
        clock.tick(None, 100);
        assert!(clock.ringing());
        clock.input(Back);
        clock.tick(None, 200);
        assert!(!clock.ringing());
        saved = clock.settings().clone();
    }
}

#[test]
fn alarm_edits_are_local_and_only_saved_on_selection() {
    let mut clock = Clock::boot(Settings::default(), Some(time(1, 7, 59)));
    drive(
        &mut clock,
        &[
            Next, PLUS, ValuePress, ValuePress, PLUS, ValuePress, PLUS, Back,
        ],
    );
    let alarm = State::from(&clock).alarms[1];
    assert_eq!((alarm.hour, alarm.minute, alarm.enabled), (8, 0, false));
    drive(&mut clock, &[PLUS, ValuePress, PLUS, ValuePress, PLUS]);
    assert_eq!(clock.label(), "Birds");
    assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Birds));
    clock.input(Back);
    assert!(clock.audio().is_none());
    assert_eq!(
        clock
            .settings
            .alarms
            .iter()
            .map(|a| a.sound)
            .collect::<std::vec::Vec<_>>(),
        [Sound::Classic; 3]
    );
    drive(&mut clock, &[ValuePress, PLUS, ValuePress]);
    assert_eq!(
        clock
            .settings
            .alarms
            .iter()
            .map(|a| a.sound)
            .collect::<std::vec::Vec<_>>(),
        [Sound::Classic, Sound::Birds, Sound::Classic]
    );
    let mut clock = Clock::boot(clock.settings().clone(), Some(time(1, 8, 0)));
    for ms in [0, 70, 200, 600, 800, 2300] {
        clock.tick(None, ms);
        assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Birds));
    }
}

#[test]
fn full_clips_preview_once_and_stop_on_page_change() {
    let mut clock = Clock::boot(Settings::default(), None);
    drive(&mut clock, &[Next, ValuePress, PLUS, PLUS, ValuePress]);
    for sound in Sound::ALL {
        assert_eq!(clock.audio().unwrap().track, Track::Ringtone(sound));
        assert_eq!(clock.label(), sound.name());
        clock.tick(None, clock.ms + sound.duration_ms() - 1);
        assert!(clock.audio().is_some());
        clock.tick(None, clock.ms + 1);
        assert!(clock.audio().is_none());
        clock.input(PLUS);
    }
    drive(&mut clock, &[Next, Next]);
    assert_eq!(clock.audio().unwrap().track, Track::Scene(0));
    assert_eq!(clock.label(), "Starship");
}

#[test]
fn face_preview_shows_real_time_and_only_marks_the_saved_face() {
    let now = time(1, 8, 24);
    let mut clock = Clock::boot(neutral_settings(), Some(now));
    drive(&mut clock, &[Previous, PLUS, PLUS, PLUS, PLUS, ValuePress]);
    for face in Face::ALL {
        assert_eq!(clock.label(), face.name());
        let mut bare = super::matrix::Matrix::default();
        face.draw(&mut bare, now, None);
        if face != Face::Classic {
            assert!(clock.render() == bare);
            clock.input(ValuePress);
        }
        let selected = clock.render();
        assert_eq!(selected.0[4..], bare.0[4..]);
        assert_eq!(selected.0[0][63], super::matrix::ACCENT, "{face:?}");
        clock.input(PLUS);
    }
    drive(&mut clock, &[Back, Back]);
    assert_eq!(clock.settings.face, Face::Minimal);
    assert_eq!(clock.label(), "Local time");
}

#[test]
fn music_shares_controls_and_position_across_both_pages() {
    let now = time(20, 12, 0);
    let mut clock = Clock::boot(Settings::default(), Some(now));
    let volume = clock.settings.volume.artwork;
    let initial = clock.render();
    drive(&mut clock, &[PLUS, ValuePress]);
    assert!(clock.render() != initial);
    let play = clock.audio().unwrap();
    assert_eq!(play.track, Track::Music);
    assert_eq!(play.volume, volume + 1);
    clock.tick(None, 1500);
    let mut reference = Clock::boot(Settings::default(), Some(now));
    reference.tick(None, 1500);
    assert!(clock.render() == reference.render());
    drive(&mut clock, &[Previous, Previous, Previous, Previous]);
    assert_eq!(clock.label(), "Music · Demo");
    assert_eq!(clock.audio().unwrap().offset_ms, 1500);
    clock.input(ValuePress);
    assert!(clock.audio().is_none());
    clock.tick(None, 4200);
    drive(&mut clock, &[MINUS; 12]);
    clock.input(ValuePress);
    let resumed = clock.audio().unwrap();
    assert_eq!((resumed.offset_ms, resumed.volume), (1500, 0));
    clock.input(Back);
    clock.tick(None, 5000);
    drive(&mut clock, &[PLUS; 12]);
    let playing = clock.audio().unwrap();
    assert_eq!((playing.offset_ms, playing.volume), (2300, 10));
    assert_eq!(playing.started, resumed.started);
    assert_eq!(clock.settings.volume.artwork, volume);
    clock.input(ValuePress);
    assert!(clock.audio().is_none());
}

#[test]
fn animations_and_ringing_alarms_pause_music() {
    let mut settings = Settings::default();
    settings.alarms[0].enabled = true;
    let mut clock = Clock::boot(settings, Some(time(1, 6, 59)));
    drive(&mut clock, &[ValuePress, Next, Next, Next]);
    assert_eq!(clock.audio().unwrap().track, Track::Scene(0));
    clock.input(Back);
    assert!(clock.audio().is_none());
    drive(&mut clock, &[ValuePress, MINUS, MINUS, MINUS, MINUS]);
    clock.tick(None, 60_000);
    let alarm = clock.audio().unwrap();
    assert!(matches!(alarm.track, Track::Ringtone(_)));
    assert_eq!(alarm.volume, clock.settings.volume.alarm);
    clock.input(ValuePress);
    assert!(clock.audio().is_none());
}

#[test]
fn faces_survive_a_reboot() {
    let now = Some(time(20, 23, 59));
    let mut clock = Clock::boot(Settings::default(), now);
    drive(
        &mut clock,
        &[
            Previous, PLUS, PLUS, PLUS, PLUS, ValuePress, PLUS, Back, Back,
        ],
    );
    assert_eq!(clock.settings.face, Face::Classic);
    let mut seen = std::vec::Vec::new();
    for face in Face::ALL {
        drive(&mut clock, &[Previous, PLUS, PLUS, PLUS, PLUS, ValuePress]);
        if face != Face::Classic {
            clock.input(PLUS);
        }
        clock.input(ValuePress);
        clock = Clock::boot(clock.settings().clone(), now);
        assert_eq!(clock.settings.face, face);
        assert!(!seen.contains(&clock.render()));
        seen.push(clock.render());
        for s in 0..60 {
            clock.tick(None, 1000 * s);
            let _ = clock.render();
        }
    }
}

#[test]
fn animation_mute_is_persistent_and_never_silences_a_daily_alarm() {
    let mut settings = Settings::default();
    settings.alarms[0].enabled = true;
    settings.alarms[0].sound = Sound::Chimes;
    let mut clock = Clock::boot(settings.clone(), Some(time(1, 6, 59)));
    drive(&mut clock, &[Next, Next, Next]);
    assert_eq!(clock.audio().unwrap().track, Track::Scene(0));
    clock.input(ValuePress);
    assert!(clock.audio().is_none());
    assert_eq!(clock.settings.volume, settings.volume);
    drive(&mut clock, &[PLUS, Next, Previous]);
    assert!(clock.audio().is_none());

    let mut clock = Clock::boot(clock.settings().clone(), Some(time(1, 6, 59)));
    drive(&mut clock, &[Next, Next, Next, MINUS, MINUS]);
    assert!(State::from(&clock).animations_muted);
    assert!(clock.audio().is_none());
    clock.tick(None, 60_000);
    assert!(clock.ringing());
    assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Chimes));
    clock.input(ValuePress);
    assert!(!clock.ringing());
    assert!(clock.audio().is_none());

    clock.input(ValuePress);
    let play = clock.audio().unwrap();
    assert_eq!(play.offset_ms, 60_000);
    assert_eq!(
        play.track,
        Track::Scene(super::animations::SCENES.len() - 2)
    );
    clock.tick(None, 86_460_000);
    assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Chimes));
    clock.input(Back);
    assert_eq!(clock.audio().unwrap().track, play.track);
    clock.input(Back);
    assert!(clock.audio().is_none());
}

#[test]
fn toggling_audio_does_not_restart_the_animation() {
    let mut clock = Clock::boot(neutral_settings(), None);
    drive(&mut clock, &[Next, Next, Next]);
    clock.tick(None, 1245);
    let frame = clock.render();
    clock.input(ValuePress);
    assert!(clock.render() != frame);
    clock.tick(None, 2222);
    let mut expected = super::matrix::Matrix::default();
    super::animations::starship(&mut expected, 2222);
    assert!(clock.render() == expected);
    clock.input(ValuePress);
    assert_eq!(clock.audio().unwrap().offset_ms, 2222);
    clock.input(PLUS);
    assert_eq!(clock.audio().unwrap().offset_ms, 0);
    assert_eq!(clock.audio().unwrap().track, Track::Scene(1));
}

#[test]
fn weather_sits_between_alarms_and_animations_with_four_views() {
    let mut clock = Clock::boot(Settings::default(), Some(time(3, 10, 0)));
    clock.input(Next);
    assert_eq!(clock.label(), "Daily alarms");
    clock.input(Next);
    assert_eq!(clock.label(), "Weather · Demo");
    let mut seen = std::vec::Vec::new();
    for _ in 0..4 {
        let view = clock.render();
        assert!(!seen.contains(&view));
        seen.push(view);
        clock.input(PLUS);
    }
    assert!(clock.render() == seen[0]);
    clock.input(MINUS);
    assert!(clock.render() == seen[3]);
    clock.input(ValuePress);
    assert!(clock.render() == seen[0]);
    clock.input(Next);
    assert_eq!(clock.label(), "Starship");
    drive(&mut clock, &[Previous, Back]);
    assert_eq!(clock.label(), "Local time");
}

#[test]
fn hour_and_minute_changes_leave_the_outer_three_pixels_for_artwork() {
    for face in Face::ALL {
        let mut reference = super::matrix::Matrix::default();
        face.draw(&mut reference, time(1, 0, 0), None);
        for (h, m) in [(12, 34), (15, 56), (23, 59), (8, 8)] {
            let mut frame = super::matrix::Matrix::default();
            face.draw(&mut frame, time(1, h, m), None);
            for (y, (row, original)) in frame.0.iter().zip(&reference.0).enumerate() {
                if (3..29).contains(&y) {
                    assert_eq!(row[..3], original[..3], "{face:?}");
                    assert_eq!(row[61..], original[61..], "{face:?}");
                } else {
                    assert_eq!(row, original, "{face:?}");
                }
            }
        }
        if matches!(
            face,
            Face::Sunset | Face::Aurora | Face::Hamburg | Face::Lagoon | Face::Neon
        ) {
            assert!(reference.0[31].iter().any(|&p| p != 0), "{face:?}");
            assert!(reference.0.iter().any(|row| row[0] != 0), "{face:?}");
            assert!(reference.0.iter().any(|row| row[63] != 0), "{face:?}");
        }
    }
}

#[test]
fn minimal_face_only_shows_hours_and_minutes() {
    let mut expected = super::matrix::Matrix::default();
    expected.time(Some((10, 38)), 9, super::matrix::WHITE);
    for second in 0..60 {
        let mut frame = super::matrix::Matrix::default();
        Face::Minimal.draw(
            &mut frame,
            time(1, 10, 38) + chrono::TimeDelta::seconds(second),
            Some((11, 0)),
        );
        assert!(frame == expected);
    }
}

#[test]
fn eyes_glance_between_blinks_and_click_only_when_closing() {
    let mut clock = Clock::boot(Settings::default(), None);
    drive(&mut clock, &[Next, Next, Next, MINUS]);
    let open = clock.render();
    assert!(
        open.0
            .as_flattened()
            .iter()
            .all(|&pixel| matches!(pixel, 0 | 0xffffff))
    );
    let mut player = super::Player::new(super::SAMPLE_RATE);
    player.set(clock.audio());
    let peak = (0..super::SAMPLE_RATE)
        .max_by_key(|_| player.sample().unsigned_abs())
        .unwrap();
    assert!((490..550).contains(&(peak * 1000 / super::SAMPLE_RATE)));
    clock.tick(None, 520);
    let closed = clock.render();
    assert!(closed != open);
    assert!(
        closed
            .0
            .as_flattened()
            .iter()
            .all(|&pixel| matches!(pixel, 0 | 0xffffff))
    );
    clock.tick(None, 1000);
    let sideways = clock.render();
    assert!(sideways != open);
    assert_eq!((open.0[16][12], sideways.0[16][12]), (0xffffff, 0));
    for ms in (1000..10_000).step_by(100) {
        clock.tick(None, ms);
        if ms == 4200 {
            assert!(clock.render() != sideways);
        }
        if !(3800..5400).contains(&ms) {
            assert!(clock.render() == sideways);
        }
        assert!(clock.audio().is_none());
    }
    clock.tick(None, 10_520);
    assert!(clock.render() == closed);
    assert_eq!(clock.audio().unwrap().offset_ms, 520);
    clock.input(ValuePress);
    assert!(clock.audio().is_none());
}

#[test]
fn buttons_snooze_across_midnight_and_restart_knob_dismisses_one_occurrence() {
    for button in [Previous, Back, Next] {
        let mut settings = Settings::default();
        settings.alarms[0].enabled = true;
        settings.alarms[0].hour = 23;
        settings.alarms[0].minute = 59;
        settings.alarms[0].sound = Sound::Birds;
        let mut c = Clock::boot(settings, Some(time(1, 23, 59)));
        assert_eq!(State::from(&c).snooze_minutes, 9);
        c.input(button);
        assert!(c.audio().is_none());
        let mut c = Clock::boot(c.settings().clone(), Some(time(2, 0, 7)));
        c.tick(None, 59_999);
        assert!(!c.ringing());
        c.tick(None, 60_000);
        assert_eq!(c.audio().unwrap().track, Track::Ringtone(Sound::Birds));
        c.input(button);
        c.tick(None, 600_000);
        assert!(c.ringing());
        c.input(ValuePress);
        c.tick(None, 1_140_000);
        assert!(!c.ringing());
        c.tick(Some(time(2, 23, 59)), 1_141_000);
        assert!(c.ringing());
    }
}

#[test]
fn snooze_setting_is_bounded_and_each_alarm_has_its_own_deadline() {
    let mut settings = Settings::default();
    settings.alarms[0].enabled = true;
    settings.alarms[1] = settings.alarms[0];
    settings.alarms[1].minute = 1;
    settings.alarms[1].sound = Sound::Chimes;
    let mut c = Clock::boot(settings, Some(time(1, 6, 59)));
    drive(
        &mut c,
        &[Previous, MINUS, MINUS, MINUS, MINUS, MINUS, ValuePress],
    );
    assert_eq!(c.label(), "Snooze");
    for _ in 0..32 {
        c.input(PLUS);
    }
    assert_eq!(State::from(&c).snooze_minutes, 30);
    for _ in 0..32 {
        c.input(MINUS);
    }
    assert_eq!(State::from(&c).snooze_minutes, 1);
    drive(&mut c, &[PLUS, ValuePress, Back]);
    let mut c = Clock::boot(c.settings().clone(), Some(time(1, 7, 0)));
    c.input(Next);
    c.tick(None, 60_000);
    assert_eq!(c.audio().unwrap().track, Track::Ringtone(Sound::Chimes));
    c.input(Previous);
    c.tick(None, 120_000);
    assert_eq!(c.audio().unwrap().track, Track::Ringtone(Sound::Classic));
    c.input(ValuePress);
    c.tick(None, 180_000);
    assert_eq!(c.audio().unwrap().track, Track::Ringtone(Sound::Chimes));
}

#[test]
fn prism_sweeps_clockwise_from_twelve_on_each_ring() {
    let mut m = super::matrix::Matrix::default();
    let now = time(1, 3, 30) + chrono::TimeDelta::seconds(45);
    Face::Prism.draw(&mut m, now, None);
    for (radius, color) in [(10, 0x40ffcf), (5, 0xffefd4), (15, 0xff405d)] {
        assert_eq!(m.0[16 - radius][47], color);
        assert_eq!(m.0[15][46 + radius], color);
    }
    assert_ne!(m.0[25][46], 0x40ffcf);
    assert_eq!(m.0[20][46], 0xffffff);
    assert_eq!(m.0[15][31], 0xffffff);
    assert_eq!(m.0[15][60], 0xff405d);
}

#[test]
fn adding_is_cancelable_and_new_alarm_rings_after_restart() {
    let mut clock = Clock::boot(Settings::default(), Some(time(1, 6, 0)));
    drive(
        &mut clock,
        &[Next, MINUS, ValuePress, PLUS, ValuePress, Back],
    );
    assert_eq!(clock.label(), "Daily alarms");
    assert_eq!(clock.settings.alarms.len(), 3);
    drive(
        &mut clock,
        &[ValuePress, PLUS, ValuePress, PLUS, ValuePress],
    );
    assert_eq!(clock.label(), "Edit alarm");
    drive(
        &mut clock,
        &[PLUS, PLUS, ValuePress, PLUS, ValuePress, Back],
    );
    let alarm = clock.settings.alarms[3];
    assert_eq!(
        (alarm.hour, alarm.minute, alarm.enabled, alarm.sound),
        (8, 1, true, Sound::Birds)
    );
    let clock = Clock::boot(clock.settings().clone(), Some(time(1, 8, 1)));
    assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Birds));
}

#[test]
fn removing_an_alarm_preserves_other_tones_and_snoozes() {
    let mut settings = Settings::default();
    settings.alarms[1].enabled = true;
    settings.alarms[1].sound = Sound::Chimes;
    let mut clock = Clock::boot(settings, Some(time(1, 8, 0)));
    drive(&mut clock, &[Back, Next, ValuePress, MINUS, ValuePress]);
    let original = clock.settings().clone();
    assert_eq!(clock.label(), "Delete alarm");
    clock.input(ValuePress); // Default choice is Cancel.
    assert!(clock.settings() == &original);
    drive(&mut clock, &[ValuePress, PLUS, ValuePress]);
    assert_eq!(clock.settings.alarms.as_slice(), &original.alarms[1..]);
    clock.tick(None, 9 * 60_000);
    assert_eq!(clock.audio().unwrap().track, Track::Ringtone(Sound::Chimes));
}

#[test]
fn empty_and_full_alarm_lists_remain_navigable() {
    let mut clock = Clock::boot(Settings::default(), None);
    clock.input(Next);
    for _ in 0..3 {
        drive(
            &mut clock,
            &[ValuePress, MINUS, ValuePress, PLUS, ValuePress],
        );
    }
    assert!(clock.settings.alarms.is_empty());
    drive(&mut clock, &[PLUS, MINUS]);
    for i in 0..crate::MAX_ALARMS {
        drive(
            &mut clock,
            &[ValuePress, ValuePress, ValuePress, Back, PLUS],
        );
        assert_eq!(clock.settings.alarms.len(), i + 1);
    }
    assert_eq!(clock.cursor, 0);
    drive(&mut clock, &[MINUS, ValuePress]);
    assert_eq!(clock.label(), "Edit alarm");
    drive(&mut clock, &[MINUS, ValuePress, PLUS, ValuePress]);
    assert_eq!(clock.settings.alarms.len(), crate::MAX_ALARMS - 1);
    drive(&mut clock, &[PLUS, ValuePress]);
    assert_eq!(clock.label(), "Add alarm");
}

#[test]
fn factory_reset_requires_explicit_confirmation() {
    let now = time(1, 10, 30);
    let mut clock = Clock::boot(Settings::default(), Some(now));
    drive(
        &mut clock,
        &[
            Next, MINUS, ValuePress, ValuePress, ValuePress, Back, Back, Previous, ValuePress,
            PLUS, Back, MINUS, ValuePress,
        ],
    );
    let prior = clock.settings().clone();
    assert!(prior != Settings::default());
    assert_eq!(clock.label(), "Factory reset");
    drive(&mut clock, &[PLUS, Back, ValuePress, ValuePress]);
    assert!(clock.settings() == &prior);
    assert!(!clock.factory_reset_requested());
    drive(&mut clock, &[ValuePress, PLUS, ValuePress]);
    assert!(clock.factory_reset_requested());
}

#[test]
fn ha_slots_survive_gaps_and_remote_settings_are_validated() {
    let mut c = Clock::boot(Settings::default(), None);
    for (key, value) in [
        ("alarm2_time", "06:42:00"),
        ("alarm2_enabled", "ON"),
        ("alarm2_tone", "Birds"),
        ("alarm1_delete", "CONFIRM"),
    ] {
        assert!(c.control(key, value));
    }
    assert!(c.slot(0).is_none());
    let saved = c.settings().clone();
    let mut c = Clock::boot(saved, None);
    let unchanged = *c.slot(1).unwrap();
    assert_eq!(
        (
            unchanged.hour,
            unchanged.minute,
            unchanged.enabled,
            unchanged.sound
        ),
        (6, 42, true, Sound::Birds)
    );
    for _ in 2..8 {
        assert!(c.control("add", "PRESS"));
    }
    assert!(!c.control("add", "PRESS"));
    assert_eq!(c.slot(1), Some(&unchanged));
    for (key, value) in [
        ("brightness", "0"),
        ("volume", "11"),
        ("alarm_volume", "0"),
        ("alarm_volume", "11"),
        ("snooze", "31"),
        ("alarm3_time", "24:00"),
        ("alarm9_enabled", "ON"),
        ("alarm0_enabled", "ON"),
        ("face", "Unknown"),
    ] {
        assert!(!c.control(key, value));
    }
    assert!(c.settings().valid());
    assert!(c.control("manual_time", "06:38:00"));
    c.tick(Some(time(1, 6, 42)), 1);
    assert!(c.ringing());
    assert!(!c.control("weather", "Today"));
    assert!(c.control("snooze_now", "PRESS"));
    assert!(c.snoozing());
    c.tick(Some(time(1, 6, 51)), 540001);
    assert!(c.control("dismiss", "PRESS"));
    assert!(c.slot(1).unwrap().enabled);
}

#[test]
fn ha_navigation_respects_local_edits_and_game_locks() {
    let mut c = Clock::boot(Settings::default(), None);
    for (key, name, page) in [
        ("weather", "Hourly", "Weather"),
        ("animation", "Hamburg", "Animations"),
        ("game", "Blocks", "Games"),
    ] {
        assert!(c.control(key, name));
        assert_eq!((c.page(), c.destination()), (page, name));
        let _ = c.render();
    }
    c.input(ValuePress);
    assert!(!c.control("page", "Time"));
    c.input(Back);
    assert!(c.control("alarm1_open", "PRESS"));
    c.input(ValuePress);
    assert!(!c.control("alarm1_delete", "CONFIRM"));
    c.input(Back);
    assert!(c.control("page", "Settings"));
    assert!(!c.control("settings", "WiFi setup"));
    assert!(c.control("settings", "Clock face"));
    assert!(c.control("face", "Minimal"));
    assert_eq!(c.settings().face, Face::Minimal);
}

#[test]
fn setup_only_opens_locally_and_keeps_credentials_visible() {
    let mut c = Clock::boot(Settings::default(), None);
    drive(&mut c, &[Previous, MINUS, MINUS, MINUS, ValuePress]);
    assert!(!c.wifi_setup());
    c.input(ValuePress);
    assert!(c.wifi_setup());
    c.wifi_view(crate::home_assistant::NetworkView {
        name: "CLOCK-1234".try_into().unwrap(),
        pass: "012345678901".try_into().unwrap(),
        status: "BACK TO CANCEL".try_into().unwrap(),
        ..Default::default()
    });
    let details = c.render();
    drive(&mut c, &[ValuePress, PLUS, MINUS]);
    assert!(c.render() == details);
    c.input(Back);
    assert!(!c.wifi_setup());
}

#[test]
fn live_snooze_follows_elapsed_time_across_both_dst_changes() {
    for (before, after) in [(1, 3), (2, 2)] {
        let start = time(1, before, 59);
        let mut clock = Clock::boot(Settings::default(), Some(start));
        assert!(clock.control("alarm1_time", &std::format!("{before:02}:59")));
        assert!(clock.control("alarm1_enabled", "ON"));
        clock.tick(Some(start), 0);
        assert!(clock.control("snooze_now", "PRESS"));
        clock.tick(Some(time(1, after, 0)), 60_000);
        assert!(!clock.ringing());
        clock.tick(Some(time(1, after, 8)), 540_000);
        assert!(clock.ringing());
    }
}

#[test]
fn page_visibility_wraps_and_settings_remain_reachable() {
    let mut c = Clock::boot(Settings::default(), None);
    assert!(c.control("settings", "Pages"));
    drive(&mut c, &[PLUS, ValuePress, Back, Back, Next]);
    assert_eq!(c.page(), "Weather");
    c.input(Previous);
    assert_eq!(c.page(), "Time");
    for key in [
        "show_settings",
        "show_live",
        "show_weather",
        "show_animations",
        "show_music",
        "show_time",
    ] {
        assert!(c.control(key, "OFF"));
    }
    assert!(!c.control("show_games", "OFF"));
    let mut c = Clock::boot(c.settings().clone(), None);
    assert_eq!(c.page(), "Games");
    drive(&mut c, &[Previous, Next]);
    assert_eq!(c.page(), "Games");
    c.input(Back);
    assert_eq!(c.page(), "Settings");
    assert!(c.control("show_time", "ON"));
    assert!(c.control("page", "Alarms"));
    c.input(Previous);
    assert_eq!(c.page(), "Time");
}

#[test]
fn puzzle_alarm_requires_all_three_local_confirmations_and_survives_snooze() {
    let mut clock = Clock::boot(Settings::default(), Some(time(1, 6, 59)));
    drive(
        &mut clock,
        &[
            Next, ValuePress, PLUS, ValuePress, PLUS, PLUS, ValuePress, Back,
        ],
    );
    assert!(clock.slot(0).unwrap().puzzle);
    assert!(!clock.slot(1).unwrap().puzzle);
    let mut clock = Clock::boot(clock.settings().clone(), Some(time(1, 7, 0)));
    assert_eq!(clock.label(), "Unlock the safe");
    drive(&mut clock, &[ValuePress, ValuePress]);
    assert!(!clock.control("dismiss", "PRESS"));
    assert!(!clock.control("alarm1_puzzle", "OFF"));
    assert!(clock.ringing());
    clock.input(Next);
    assert!(!clock.ringing());
    assert!(clock.snoozing());
    clock.tick(None, 540_000);
    assert!(clock.ringing());

    for (i, turn) in [PLUS, MINUS, PLUS].into_iter().enumerate() {
        assert!(!clock.puzzle().unwrap().aligned());
        let before = clock.render();
        for _ in 0..11 {
            clock.input(turn);
            if clock.puzzle().unwrap().aligned() {
                break;
            }
        }
        assert!(clock.puzzle().unwrap().aligned());
        assert!(clock.render() != before);
        assert!(!clock.control("dismiss", "PRESS"));
        assert!(matches!(clock.audio().unwrap().track, Track::Ringtone(_)));
        clock.input(ValuePress);
        assert_eq!(clock.ringing(), i != 2);
    }
    assert!(clock.audio().is_none());
    assert!(clock.slot(0).unwrap().enabled);
    assert!(!clock.snoozing());
    clock.tick(None, 540_100);
    assert!(!clock.ringing());
}

#[test]
fn alarm_puzzles_stay_with_their_slots_and_default_to_off() {
    let mut clock = Clock::boot(Settings::default(), Some(time(1, 6, 59)));
    assert!(clock.control("alarm2_puzzle", "ON"));
    assert!(clock.control("alarm1_delete", "CONFIRM"));
    assert!(clock.control("add", "PRESS"));
    assert!(!clock.slot(0).unwrap().puzzle);
    assert!(clock.slot(1).unwrap().puzzle);
    assert!(clock.control("alarm1_enabled", "ON"));
    clock.tick(None, 60_000);
    assert!(clock.control("dismiss", "PRESS"));
    assert!(!clock.ringing());
}

#[test]
fn live_keeps_only_the_latest_frame_and_yields_to_alarms() {
    let mut settings = neutral_settings();
    settings.alarms[0].enabled = true;
    let mut clock = Clock::boot(settings, Some(time(1, 6, 59)));
    let waiting = {
        drive(&mut clock, &[Previous, Previous]);
        assert_eq!(clock.page(), "Live");
        clock.render()
    };
    clock.input(Back);
    let time_page = clock.render();
    let send = |clock: &mut Clock, red| {
        let mut frame = std::boxed::Box::new([0; crate::live::FRAME_BYTES]);
        frame[0] = red;
        clock.receive_live(frame);
    };
    send(&mut clock, 100);
    assert!(clock.render() == time_page);
    clock.matrix_presented();
    assert_eq!(clock.live_counts(), (1, 0, 0));
    assert!(clock.control("page", "Live"));
    send(&mut clock, 200);
    assert_eq!(clock.render().0[0][0], 200 << 16);
    clock.matrix_presented();
    clock.matrix_presented();
    assert_eq!(clock.live_counts(), (2, 1, 0));

    clock.tick(None, 60_000);
    assert!(clock.ringing());
    let alarm = clock.render();
    send(&mut clock, 255);
    assert!(!clock.live_visible());
    assert!(clock.render() == alarm);
    clock.matrix_presented();
    assert_eq!(clock.live_counts(), (3, 1, 60_000));
    clock.input(ValuePress);
    assert_eq!(clock.render().0[0][0], 0xff0000);
    clock.matrix_presented();
    assert_eq!(clock.live_counts(), (3, 2, 60_000));
    let mut reboot = Clock::boot(clock.settings().clone(), None);
    assert!(reboot.control("page", "Live"));
    assert!(reboot.render() == waiting);
}
