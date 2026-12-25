use super::*;
use crate::{Input, Settings};
use embedded_storage::nor_flash::{ErrorType, NorFlashErrorKind};
use std::{format, string::String, vec, vec::Vec};

struct Flash {
    data: Vec<u8>,
    reads: usize,
    tear: bool,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            data: vec![0xff; CAPACITY],
            reads: 0,
            tear: false,
        }
    }
}

impl ErrorType for Flash {
    type Error = NorFlashErrorKind;
}

impl ReadNorFlash for Flash {
    const READ_SIZE: usize = 1;

    fn capacity(&self) -> usize {
        self.data.len()
    }

    fn read(&mut self, offset: u32, block: &mut [u8]) -> Result<(), Self::Error> {
        self.reads += 1;
        block.copy_from_slice(&self.data[offset as usize..][..block.len()]);
        Ok(())
    }
}

impl NorFlash for Flash {
    const ERASE_SIZE: usize = 4096;
    const WRITE_SIZE: usize = 4;
    fn erase(&mut self, from: u32, to: u32) -> Result<(), Self::Error> {
        assert_eq!(from % 4096, 0);
        assert_eq!(to - from, 4096);
        self.data[from as usize..to as usize].fill(0xff);
        Ok(())
    }

    fn write(&mut self, offset: u32, block: &[u8]) -> Result<(), Self::Error> {
        assert!(offset.is_multiple_of(4) && block.len().is_multiple_of(4));
        let target = &mut self.data[offset as usize..][..block.len()];
        assert!(target.iter().all(|&b| b == 0xff));
        if self.tear {
            target[..10].copy_from_slice(&block[..10]);
            return Err(NorFlashErrorKind::Other);
        }
        target.copy_from_slice(block);
        Ok(())
    }
}

fn seal(block: &mut [u8]) {
    let (data, crc) = block.split_at_mut(block.len() - 4);
    crc.copy_from_slice(&crc32fast::hash(data).to_le_bytes());
}

fn pack(face: bool, name: &str) -> Vec<u8> {
    let mut bytes = vec![0; HEADER + FRAME * 8];
    let h = &mut bytes[..HEADER];
    h[..4].copy_from_slice(b"ART1");
    h[4..12].copy_from_slice(&[u8::from(face), 6, 5, 9, 64, 0, 8, 0]);
    h[12..12 + name.len()].copy_from_slice(name.as_bytes());
    h[32..38].copy_from_slice(&[255, 0, 0, 0, 255, 0]);
    h[80..86].copy_from_slice(&[255, 255, 255, u8::from(!face), 64, 32]);
    seal(h);
    for (i, frame) in bytes[HEADER..]
        .as_chunks_mut::<FRAME>()
        .0
        .iter_mut()
        .enumerate()
    {
        frame.fill(if i % 2 == 0 { 0x01 } else { 0x10 });
        seal(frame);
    }
    bytes
}

fn upload(clock: &mut Clock, flash: &mut Flash, data: &[u8]) -> IoResult {
    let mut upload = Upload::new(clock, data.len())?;
    for chunk in data.chunks(263) {
        upload.push(flash, chunk)?;
    }
    upload.finish(flash, clock).map(|_| ())
}

#[test]
fn animation_can_be_selected_locally_and_remotely_and_reads_only_changed_frames() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), None);
    upload(&mut clock, &mut flash, &pack(false, "Kites")).unwrap();
    assert_eq!(clock.page(), "Animations");
    assert_eq!(clock.label(), "Kites");
    clock.input(Input::Next);
    clock.input(Input::Previous);
    assert_eq!(clock.label(), "Kites");
    assert!(clock.audio().is_some());
    clock.refresh_art(&mut flash).unwrap();
    assert_eq!(clock.render().0[0][..2], [0xff0000, 0x00ff00]);
    let reads = flash.reads;
    clock.tick(None, 63);
    clock.refresh_art(&mut flash).unwrap();
    assert_eq!(reads, flash.reads);
    clock.tick(None, 64);
    clock.refresh_art(&mut flash).unwrap();
    assert_eq!(clock.render().0[0][..2], [0x00ff00, 0xff0000]);
    assert_eq!(reads + 1, flash.reads);
    clock.input(Input::ValueTurn(Turn::Right));
    assert_eq!(clock.label(), "Starship");
    assert!(clock.control("animation", "Kites"));
    clock.input(Input::Back);
    clock.change_art(&mut flash, "delete:1:32").unwrap();
    assert!(clock.control("page", "Animations"));
    assert_eq!(clock.label(), "Starship");
    assert!(!clock.control("animation", "Kites"));
}

#[test]
fn saved_face_survives_replacement_and_reboot_but_never_selects_a_reused_slot() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), Some(NaiveDateTime::default()));
    let data = pack(true, "Water");
    upload(&mut clock, &mut flash, &data).unwrap();
    assert_eq!(clock.page(), "Time");
    assert_eq!(clock.face_name(clock.settings.face), "Water");
    assert!(clock.control("settings", "Clock face"));
    assert_eq!(clock.label(), "Water");
    clock.input(Input::ValuePress);
    let saved = clock.settings().clone();
    upload(&mut clock, &mut flash, &data).unwrap();
    let mut reboot = Clock::boot(saved.clone(), Some(NaiveDateTime::default()));
    reboot.load_art(&mut flash).unwrap();
    assert_eq!(reboot.face_name(reboot.settings.face), "Water");
    reboot.refresh_art(&mut flash).unwrap();
    assert_eq!(reboot.render().0[0][0], 0xff0000);
    reboot.tick(NaiveDateTime::default().date().and_hms_opt(14, 32, 1), 1);
    assert!(
        reboot.render().0[9..23]
            .iter()
            .flatten()
            .any(|&v| v == 0xffffff)
    );
    assert!(reboot.change_art(&mut flash, "delete:1:32").is_err());
    reboot.change_art(&mut flash, "delete:2:32").unwrap();
    assert_eq!(reboot.settings.face, Face::Classic);
    upload(&mut reboot, &mut flash, &pack(true, "Coast")).unwrap();
    let mut stale = Clock::boot(saved, None);
    stale.load_art(&mut flash).unwrap();
    assert_eq!(stale.settings.face, Face::Classic);
}

#[test]
fn failed_upload_and_torn_index_leave_previous_version_visible() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), None);
    let data = pack(false, "Wind");
    upload(&mut clock, &mut flash, &data).unwrap();
    let mut upload = Upload::new(&clock, data.len()).unwrap();
    upload.push(&mut flash, &data[..2000]).unwrap();
    assert!(upload.finish(&mut flash, &mut clock).is_err());
    let mut replacement = Upload::new(&clock, data.len()).unwrap();
    replacement.push(&mut flash, &data).unwrap();
    flash.tear = true;
    assert!(replacement.finish(&mut flash, &mut clock).is_err());
    let mut reboot = Clock::boot(Settings::default(), None);
    reboot.load_art(&mut flash).unwrap();
    assert_eq!(reboot.art_revision(), 1);
    assert!(reboot.control("animation", "Wind"));
    reboot.refresh_art(&mut flash).unwrap();
    assert_eq!(reboot.render().0[0][0], 0xff0000);
    flash.data[8192 + HEADER] ^= 0x11;
    reboot.art.loaded = None;
    assert!(reboot.refresh_art(&mut flash).is_err());
    assert!(reboot.render().0[0][0] != 0xff0000);
}

#[test]
fn invalid_packs_are_rejected_before_publication() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), None);
    for (i, value) in [
        (0, 1),
        (4, 2),
        (5, 8),
        (6, 2),
        (7, 16),
        (8, 31),
        (10, 9),
        (83, 99),
        (84, 65),
    ] {
        let mut data = pack(true, "Test");
        data[i] = value;
        seal(&mut data[..HEADER]);
        assert!(upload(&mut clock, &mut flash, &data).is_err());
    }
    for bad in ["", "\0abc", "Classic", "Unsafe\"JSON"] {
        assert!(upload(&mut clock, &mut flash, &pack(true, bad)).is_err());
    }
    let mut data = pack(false, "Test");
    data[HEADER + 5] ^= 1;
    assert!(upload(&mut clock, &mut flash, &data).is_err());
    assert!(Upload::new(&clock, usize::MAX).is_err());
    assert_eq!(clock.art_revision(), 0);
}

#[test]
fn full_catalog_fits_one_response_and_keeps_builtin_fallbacks() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), None);
    for i in 0..SLOTS {
        upload(
            &mut clock,
            &mut flash,
            &pack(true, &format!("Artwork-{i:012}")),
        )
        .unwrap();
    }
    assert!(upload(&mut clock, &mut flash, &pack(false, "Extra")).is_err());
    let mut json = String::new();
    clock.art_json(&mut json).unwrap();
    assert!(json.len() < 3200);
    assert!(json.contains("Artwork-000000000015"));
    for id in 0..SCENES.len() - 1 {
        clock
            .change_art(&mut flash, &format!("hide:{}:{id}", clock.art_revision()))
            .unwrap();
    }
    assert!(
        clock
            .change_art(&mut flash, &format!("hide:{}:17", clock.art_revision()))
            .is_err()
    );
    clock.control("page", "Animations");
    assert_eq!(clock.label(), "Eyes");
    clock
        .change_art(&mut flash, &format!("show:{}:0", clock.art_revision()))
        .unwrap();
    clock.input(Input::ValueTurn(Turn::Right));
    assert_eq!(clock.label(), "Starship");
}

#[test]
fn full_alarm_journal_still_fits_a_saved_uploaded_face() {
    // The device journal reserves 12 of its 128 bytes for its tag, sequence and CRC.
    let epoch = NaiveDateTime::MAX.and_utc().timestamp();
    let mut settings = Settings {
        face: Face::Upload(u32::MAX),
        dismissed_minute: Some(epoch / 60),
        ..Settings::default()
    };
    while settings.alarms.len() < crate::MAX_ALARMS {
        settings.add_alarm(crate::Alarm::default()).unwrap();
    }
    for alarm in &mut settings.alarms {
        alarm.enabled = true;
        alarm.puzzle = true;
        alarm.snoozed_until = Some(epoch);
    }
    assert!(settings.valid());
    let mut bytes = [0; 116];
    let encoded = postcard::to_slice(&settings, &mut bytes).unwrap();
    assert!(postcard::from_bytes::<Settings>(encoded).unwrap() == settings);
}

#[test]
fn web_actions_preserve_drafts_and_accept_only_visible_items() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), None);
    clock.control("settings", "Set time");
    upload(&mut clock, &mut flash, &pack(true, "Dusk")).unwrap();
    assert_eq!(clock.settings.face, Face::Classic);
    assert!(clock.change_art(&mut flash, "select:1:32").is_err());
    assert_eq!(clock.label(), "Set time");
    clock.input(Input::Back);
    clock.change_art(&mut flash, "select:1:32").unwrap();
    assert_eq!(clock.page(), "Time");
    assert_eq!(clock.face_name(clock.settings.face), "Dusk");
    clock.change_art(&mut flash, "hide:1:1").unwrap();
    assert!(clock.change_art(&mut flash, "select:2:1").is_err());
    clock.change_art(&mut flash, "select:2:0").unwrap();
    assert_eq!(clock.label(), "Starship");
}

#[test]
fn face_soundtracks_load_incrementally_loop_and_yield_to_music() {
    let mut flash = Flash::default();
    let mut clock = Clock::boot(Settings::default(), Some(NaiveDateTime::default()));
    let mut data = pack(true, "Radio");
    data[83] = 1;
    seal(&mut data[..HEADER]);
    upload(&mut clock, &mut flash, &data).unwrap();
    clock.change_art(&mut flash, "select:1:32").unwrap();
    assert_eq!(clock.audio().unwrap().track, Track::Scene(0));
    data[83] = FILE_AUDIO;
    data[86..90].copy_from_slice(&8193_u32.to_le_bytes());
    seal(&mut data[..HEADER]);
    assert!(upload(&mut clock, &mut flash, &data).is_err());
    for i in 0..9 {
        let mut block = [0xff; FRAME];
        if i == 0 {
            block[0] = 0x90;
        }
        seal(&mut block);
        data.extend_from_slice(&block);
    }
    upload(&mut clock, &mut flash, &data).unwrap();
    clock.refresh_art(&mut flash).unwrap();
    assert!(clock.audio().is_none());
    clock.refresh_art(&mut flash).unwrap();
    let mut player = crate::Player::new(crate::sounds::SCENE_RATE);
    assert!(player.set(clock.audio()));
    let first = player.sample();
    assert_ne!(first, 0);
    for _ in 1..8193 {
        assert_eq!(player.sample(), 0);
    }
    assert_eq!(player.sample(), first);
    clock.control("mute", "ON");
    assert!(clock.audio().is_none());
    clock.control("mute", "OFF");
    assert!(clock.feed("player", "0|playing|16389|40|Title|Band"));
    assert!(clock.audio().is_none());
    clock.feed("player", "0|paused|16389|40|Title|Band");
    assert!(clock.audio().is_some());
    data[86..90].copy_from_slice(&u32::MAX.to_le_bytes());
    seal(&mut data[..HEADER]);
    assert!(upload(&mut clock, &mut flash, &data).is_err());
}
