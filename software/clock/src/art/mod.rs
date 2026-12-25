//! Compact, data-only artwork. Storage access is explicit and outside render().
mod storage;
#[cfg(test)]
mod tests;

use crate::sounds::Track;
use alloc::{sync::Arc, vec::Vec};
use chrono::{Datelike, NaiveDateTime, Timelike};
use core::fmt::{self, Write};
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};
use serde::{Deserialize, Serialize};

use crate::{
    Clock, Face, Turn,
    animations::SCENES,
    faces::digits,
    matrix::{Matrix, glyph},
    navigation::Screen,
};
pub use storage::{CAPACITY, Upload};

pub const HTML: &str = include_str!("library.html");
const FILE_AUDIO: u8 = 255;
const MAX_SAMPLES: usize = 30 * crate::sounds::SCENE_RATE as usize;

fn sample_count(header: &[u8]) -> usize {
    u32::from_le_bytes(header[86..90].try_into().unwrap()) as usize
}

const SLOTS: usize = 16;
const HEADER: usize = 96;
const FRAME: usize = 1024 + 4;
const FACES: usize = 20;
const CUSTOM: usize = 32;
const _: () = assert!(SCENES.len() <= FACES && FACES + Face::ALL.len() <= CUSTOM);
type IoResult = Result<(), &'static str>;

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Entry {
    id: u32,
    sector: u16,
    blocks: u16, // visual frames followed by any audio blocks
    delay: u16,
    face: bool,
    sound: u8,
    name: [u8; 20],
}

impl Entry {
    fn name(&self) -> &str {
        core::str::from_utf8(&self.name)
            .unwrap_or("")
            .trim_end_matches('\0')
    }

    fn valid(&self) -> bool {
        let name = self.name();
        !name.is_empty()
            && name == name.trim()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
            && self.blocks > 0
            && (self.sound == FILE_AUDIO || usize::from(self.sound) <= SCENES.len())
            && (32..=60000).contains(&self.delay)
            && if self.face {
                !Face::ALL
                    .iter()
                    .any(|f| f.name().eq_ignore_ascii_case(name))
            } else {
                !SCENES.iter().any(|s| s.name.eq_ignore_ascii_case(name))
            }
    }

    fn parse(header: &[u8]) -> Option<Self> {
        if &header[..4] != b"ART1" || header[4] > 1 || header[84..86] != [64, 32] {
            return None;
        }
        let frames = u16::from_le_bytes([header[10], header[11]]);
        let count = sample_count(header);
        if frames == 0 || count > MAX_SAMPLES || (header[83] == FILE_AUDIO) != (count > 0) {
            return None;
        }
        let entry = Self {
            id: 0,
            sector: 0,
            face: header[4] == 1,
            delay: u16::from_le_bytes([header[8], header[9]]),
            blocks: frames.checked_add(count.div_ceil(1024) as u16)?,
            name: header[12..32].try_into().ok()?,
            sound: header[83],
        };
        if entry.face {
            let (flags, x, y) = (header[5], header[6], header[7]);
            let (width, height) = if flags & 1 == 0 { (54, 14) } else { (29, 7) };
            if flags > 7
                || !(3..=61 - width).contains(&x)
                || !(3..=29 - height).contains(&y)
                || header[80..83].iter().all(|&v| v < 128)
            {
                return None;
            }
        }
        entry.valid().then_some(entry)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Directory {
    revision: u32,
    hidden: u32,
    slots: [Option<Entry>; SLOTS],
}

impl Directory {
    fn visible(&self, id: usize) -> bool {
        self.hidden & (1 << id) == 0
    }

    fn has_fallbacks(&self) -> bool {
        (0..SCENES.len()).any(|i| self.visible(i))
            && (0..Face::ALL.len()).any(|i| self.visible(FACES + i))
    }

    fn face(&self, slot: usize) -> Option<Face> {
        let entry = self.slots[slot]?;
        entry.face.then_some(Face::Upload(entry.id))
    }

    fn slot(&self, face: Face) -> Option<usize> {
        (0..SLOTS).find(|&slot| self.face(slot) == Some(face))
    }
}

pub(super) struct Library {
    index: Directory,
    loaded: Option<(usize, usize)>,
    header: [u8; HEADER],
    clip: Option<Arc<Vec<u8>>>,
    pixels: [u8; FRAME],
}

impl Default for Library {
    fn default() -> Self {
        Self {
            index: Directory::default(),
            loaded: None,
            header: [0; HEADER],
            clip: None,
            pixels: [0; FRAME],
        }
    }
}

impl Library {
    fn scenes(&self) -> impl Iterator<Item = (usize, &str)> {
        SCENES
            .iter()
            .enumerate()
            .filter(|(i, _)| self.index.visible(*i))
            .map(|(i, s)| (i, s.name))
            .chain(
                self.index
                    .slots
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, entry)| {
                        let entry = entry.as_ref()?;
                        (!entry.face).then_some((SCENES.len() + slot, entry.name()))
                    }),
            )
    }

    fn faces(&self) -> impl Iterator<Item = (Face, &str)> {
        Face::ALL
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, _)| self.index.visible(FACES + *i))
            .map(|(_, f)| (f, f.name()))
            .chain(
                self.index
                    .slots
                    .iter()
                    .flatten()
                    .filter(|e| e.face)
                    .map(|e| (Face::Upload(e.id), e.name())),
            )
    }

    pub(super) fn turn_face(&self, current: Face, turn: Turn) -> Face {
        let i = self.faces().position(|(f, _)| f == current).unwrap_or(0);
        self.faces()
            .nth(turn.step(i, self.faces().count()))
            .unwrap()
            .0
    }

    pub(super) fn turn_scene(&self, current: usize, turn: Turn) -> usize {
        let i = self.scenes().position(|(id, _)| id == current).unwrap_or(0);
        self.scenes()
            .nth(turn.step(i, self.scenes().count()))
            .unwrap()
            .0
    }

    pub(super) fn first_scene(&self) -> usize {
        self.scenes().next().unwrap().0
    }

    pub(super) fn scene_sound(&self, cursor: usize) -> Option<Track> {
        if cursor < SCENES.len() {
            return Some(Track::Scene(cursor));
        }
        self.upload_sound(cursor - SCENES.len())
    }

    pub(super) fn face_sound(&self, face: Face) -> Option<Track> {
        self.upload_sound(self.index.slot(face)?)
    }

    fn upload_sound(&self, slot: usize) -> Option<Track> {
        let entry = self.index.slots.get(slot)?.as_ref()?;
        match entry.sound {
            0 => None,
            FILE_AUDIO => {
                let clip = self.clip.as_ref()?;
                (self.loaded?.0 == slot && clip.len() == sample_count(&self.header))
                    .then(|| Track::Upload(clip.clone()))
            }
            n => Some(Track::Scene(usize::from(n) - 1)),
        }
    }

    // Bound the work per display refresh. Only the active clip is held in RAM.
    fn load_audio(
        &mut self,
        flash: &mut impl ReadNorFlash,
        entry: Entry,
        frames: usize,
    ) -> IoResult {
        let Some(clip) = self.clip.as_mut() else {
            return Ok(());
        };
        let count = sample_count(&self.header);
        if clip.len() == count {
            return Ok(());
        }
        let data = Arc::get_mut(clip).ok_or("Audio in use")?;
        let mut block = [0; FRAME];
        for _ in 0..8 {
            let at = entry.start() + HEADER + (frames + data.len() / 1024) * FRAME;
            storage::read_block(flash, at, &mut block)?;
            data.extend_from_slice(&block[..1024.min(count - data.len())]);
            if data.len() == count {
                break;
            }
        }
        Ok(())
    }

    fn paint(&self, m: &mut Matrix, slot: usize) -> bool {
        if self.loaded.is_none_or(|(s, _)| s != slot) {
            return false;
        }
        let mut palette = [0; 16];
        for (color, rgb) in palette
            .iter_mut()
            .zip(self.header[32..80].as_chunks::<3>().0)
        {
            *color = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
        }
        for (pair, &byte) in
            m.0.as_flattened_mut()
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(&self.pixels)
        {
            pair[0] = palette[usize::from(byte >> 4)];
            pair[1] = palette[usize::from(byte & 15)];
        }
        true
    }

    pub(super) fn draw_scene(&self, m: &mut Matrix, cursor: usize, elapsed: u64) {
        if let Some(scene) = SCENES.get(cursor) {
            (scene.draw)(m, elapsed)
        } else if !self.paint(m, cursor - SCENES.len()) {
            (SCENES[0].draw)(m, elapsed);
        }
    }

    pub(super) fn draw_face(
        &self,
        m: &mut Matrix,
        face: Face,
        now: NaiveDateTime,
        alarm: Option<(u8, u8)>,
    ) {
        if !matches!(face, Face::Upload(_)) {
            face.draw(m, now, alarm);
            return;
        }
        if !self.index.slot(face).is_some_and(|s| self.paint(m, s)) {
            Face::Classic.draw(m, now, alarm);
            return;
        }
        let h = &self.header;
        let (x, y) = (usize::from(h[6]), usize::from(h[7]));
        let color = u32::from_be_bytes([0, h[80], h[81], h[82]]);
        let time = digits(now.hour() as u8, now.minute() as u8);
        let small = h[5] & 1 != 0;
        let (width, height) = if small { (29, 7) } else { (54, 14) };
        m.rect(x - 1, y - 1, width + 2, height + 2, 0);
        if small {
            m.text(x, y, &time, color);
        } else {
            for (dx, c) in [0, 12, 32, 44]
                .into_iter()
                .zip([time[0], time[1], time[3], time[4]])
            {
                m.glyph(x + dx, y, glyph(c), 2, color);
            }
            m.rect(x + 26, y + 3, 2, 2, color);
            m.rect(x + 26, y + 9, 2, 2, color);
        }
        let row = if y >= 9 { 2 } else { 24 };
        if h[5] & 2 != 0 {
            m.rect(2, row - 1, 21, 7, 0);
            let mut date = digits(now.day() as u8, now.month() as u8);
            date[2] = b'-';
            m.small(3, row, &date, color);
        }
        if h[5] & 4 != 0
            && let Some((hour, minute)) = alarm
        {
            m.rect(36, row - 1, 26, 7, 0);
            m.small(37, row, b"A", crate::matrix::ACCENT);
            m.small(42, row, &digits(hour, minute), color);
        }
    }
}

impl Clock {
    pub fn scene_options(&self) -> impl Iterator<Item = (usize, &str)> {
        self.art.scenes()
    }

    pub fn face_options(&self) -> impl Iterator<Item = (Face, &str)> {
        self.art.faces()
    }

    pub fn scene_name(&self, cursor: usize) -> &str {
        self.scene_options()
            .find(|(i, _)| *i == cursor)
            .map_or("Animation", |(_, s)| s)
    }

    pub fn face_name(&self, face: Face) -> &str {
        self.face_options()
            .find(|(f, _)| *f == face)
            .map_or("Clock face", |(_, s)| s)
    }

    pub fn art_revision(&self) -> u32 {
        self.art.index.revision
    }

    pub fn load_art(&mut self, flash: &mut impl ReadNorFlash) -> IoResult {
        self.art.index = Directory::load(flash)?;
        self.art.loaded = None;
        self.art.clip = None;
        self.normalize_art_selection();
        Ok(())
    }

    pub(crate) fn normalize_art_selection(&mut self) {
        if !self.art.faces().any(|(f, _)| f == self.settings.face) {
            self.settings.face = self.art.faces().next().unwrap().0;
        }
        if let Screen::Faces(face) = self.screen
            && !self.art.faces().any(|(f, _)| f == face)
        {
            self.screen = Screen::Faces(self.settings.face);
        }
        if !self.art.scenes().any(|(i, _)| i == self.scene) {
            self.scene = self.art.first_scene();
            if self.screen == Screen::Animations {
                self.scene_started = self.ms;
            }
        }
    }

    /// Refresh the active frame and load a bounded chunk of its optional audio.
    pub fn refresh_art(&mut self, flash: &mut impl ReadNorFlash) -> IoResult {
        if self.ringing() {
            return Ok(());
        }
        let (slot, elapsed) = match self.screen {
            Screen::Animations => (
                self.scene.checked_sub(SCENES.len()),
                self.ms - self.scene_started,
            ),
            Screen::Time => (self.art.index.slot(self.settings.face), self.ms),
            Screen::Faces(face) => (self.art.index.slot(face), self.ms),
            _ => return Ok(()),
        };
        let Some(slot) = slot else { return Ok(()) };
        let Some(entry) = self.art.index.slots.get(slot).copied().flatten() else {
            return Ok(());
        };
        if self.art.loaded.is_none_or(|(s, _)| s != slot) {
            self.art.loaded = None;
            self.art.clip = None;
            storage::read_block(flash, entry.start(), &mut self.art.header)?;
            if !Entry::parse(&self.art.header).is_some_and(|h| {
                h.face == entry.face
                    && h.blocks == entry.blocks
                    && h.name == entry.name
                    && h.sound == entry.sound
            }) {
                return Err("Invalid artwork header");
            }
            if entry.sound == FILE_AUDIO {
                let mut data = Vec::new();
                data.try_reserve_exact(sample_count(&self.art.header))
                    .map_err(|_| "Audio too large")?;
                self.art.clip = Some(Arc::new(data));
            }
        }
        let frames = u16::from_le_bytes([self.art.header[10], self.art.header[11]]);
        let frame = (elapsed / u64::from(entry.delay) % u64::from(frames)) as usize;
        if let Err(e) = self.art.load_audio(flash, entry, usize::from(frames)) {
            self.art.clip = None;
            if self.art.loaded.is_some() {
                return Err(e);
            }
        }
        if self.art.loaded == Some((slot, frame)) {
            return Ok(());
        }
        self.art.loaded = None;
        storage::read_block(
            flash,
            entry.start() + HEADER + frame * FRAME,
            &mut self.art.pixels,
        )?;
        self.art.loaded = Some((slot, frame));
        Ok(())
    }

    /// Compact rows keep the device response below 3200 bytes even at capacity.
    pub fn art_json(&self, out: &mut impl Write) -> fmt::Result {
        let index = &self.art.index;
        write!(
            out,
            r#"{{"revision":{},"free":{},"items":["#,
            index.revision,
            index.free()
        )?;
        let mut comma = "";
        let mut row = |id: usize, face: bool, name: &str, bytes: usize, hidden: bool| {
            write!(out, r#"{comma}[{id},{face},"{name}",{bytes},{hidden}]"#)?;
            comma = ",";
            Ok(())
        };
        for (i, s) in SCENES.iter().enumerate() {
            row(i, false, s.name, 0, !index.visible(i))?;
        }
        for (i, f) in Face::ALL.iter().enumerate() {
            row(FACES + i, true, f.name(), 0, !index.visible(FACES + i))?;
        }
        for (i, entry) in index.slots.iter().enumerate() {
            if let Some(entry) = entry {
                row(CUSTOM + i, entry.face, entry.name(), entry.bytes(), false)?;
            }
        }
        out.write_str("]}")
    }

    fn select_art(&mut self, face: bool, name: &str) -> bool {
        if face {
            self.control("face", name) && self.control("page", "Time")
        } else {
            self.control("animation", name)
        }
    }

    pub fn change_art(&mut self, flash: &mut impl NorFlash, body: &str) -> IoResult {
        let invalid = "Invalid library action";
        let mut parts = body.split(':');
        let action = parts.next().ok_or(invalid)?;
        let revision: u32 = parts.next().ok_or(invalid)?.parse().map_err(|_| invalid)?;
        let id: usize = parts.next().ok_or(invalid)?.parse().map_err(|_| invalid)?;
        if parts.next().is_some() || self.ringing() {
            return Err(invalid);
        }
        let mut index = self.art.index;
        if revision != index.revision {
            return Err(storage::CHANGED);
        }
        let (face, name) = if id < SCENES.len() {
            (false, SCENES[id].name)
        } else if (FACES..FACES + Face::ALL.len()).contains(&id) {
            (true, Face::ALL[id - FACES].name())
        } else if (CUSTOM..CUSTOM + SLOTS).contains(&id) {
            let item = index.slots[id - CUSTOM].as_ref().ok_or(invalid)?;
            (item.face, item.name())
        } else {
            return Err(invalid);
        };
        match action {
            "hide" if id < CUSTOM => index.hidden |= 1 << id,
            "show" if id < CUSTOM => index.hidden &= !(1 << id),
            "delete" if id >= CUSTOM => index.slots[id - CUSTOM] = None,
            "select" if id >= CUSTOM || index.visible(id) => {
                return self
                    .select_art(face, name)
                    .then_some(())
                    .ok_or("Finish the current action first");
            }
            _ => return Err(invalid),
        }
        index.save(flash, self)
    }
}
