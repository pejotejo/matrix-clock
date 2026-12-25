//! An update only programs unused sectors, then publishes one complete directory.
//! The last valid directory survives power loss at any earlier point.
use super::{Directory, Entry, FRAME, HEADER, IoResult, SLOTS};
use crate::Clock;
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};

const SECTOR: usize = 4096;
const INDEX_BYTES: usize = 768;
const IO: &str = "Artwork storage unavailable";
const BAD: &str = "Invalid artwork or checksum";
pub(super) const CHANGED: &str = "The library changed. Refresh and retry.";
pub const CAPACITY: usize = 4 * 1024 * 1024;

fn checksum_ok(block: &[u8]) -> bool {
    let (data, checksum) = block.split_at(block.len() - 4);
    crc32fast::hash(data).to_le_bytes() == checksum
}

pub(super) fn read_block(
    flash: &mut impl ReadNorFlash,
    offset: usize,
    block: &mut [u8],
) -> IoResult {
    flash.read(offset as u32, block).map_err(|_| IO)?;
    checksum_ok(block).then_some(()).ok_or(BAD)
}

impl Entry {
    pub(super) fn start(&self) -> usize {
        usize::from(self.sector) * SECTOR
    }

    pub(super) fn bytes(&self) -> usize {
        (HEADER + FRAME * usize::from(self.blocks)).next_multiple_of(SECTOR)
    }
}

impl Directory {
    fn valid(&self) -> bool {
        if self.revision == 0 || !self.has_fallbacks() {
            return false;
        }
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(entry) = slot else { continue };
            if entry.start() < 2 * SECTOR
                || entry.start() + entry.bytes() > CAPACITY
                || entry.id == 0
                || entry.id > self.revision
                || !entry.valid()
                || self.slots[..i].iter().flatten().any(|other| {
                    other.id == entry.id
                        || (other.start() < entry.start() + entry.bytes()
                            && entry.start() < other.start() + other.bytes())
                })
            {
                return false;
            }
        }
        true
    }

    pub(super) fn load(flash: &mut impl ReadNorFlash) -> Result<Self, &'static str> {
        if flash.capacity() != CAPACITY {
            return Err(IO);
        }
        let mut current = Self::default();
        for bank in 0..2 {
            let mut record = [0; INDEX_BYTES];
            flash
                .read((bank * SECTOR) as u32, &mut record)
                .map_err(|_| IO)?;
            if record.starts_with(b"LIB1")
                && checksum_ok(&record)
                && let Ok(candidate) = postcard::from_bytes::<Self>(&record[4..INDEX_BYTES - 4])
                && candidate.revision > current.revision
                && candidate.revision as usize % 2 == bank
                && candidate.valid()
            {
                current = candidate;
            }
        }
        Ok(current)
    }

    pub(super) fn save(mut self, flash: &mut impl NorFlash, clock: &mut Clock) -> IoResult {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or("Library revision exhausted")?;
        if !self.valid() {
            return Err("Keep at least one built-in face and animation");
        }
        let mut record = [0; INDEX_BYTES];
        record[..4].copy_from_slice(b"LIB1");
        postcard::to_slice(&self, &mut record[4..INDEX_BYTES - 4]).map_err(|_| IO)?;
        let crc = crc32fast::hash(&record[..INDEX_BYTES - 4]);
        record[INDEX_BYTES - 4..].copy_from_slice(&crc.to_le_bytes());
        let offset = self.revision as usize % 2 * SECTOR;
        flash
            .erase(offset as u32, (offset + SECTOR) as u32)
            .map_err(|_| IO)?;
        flash.write(offset as u32, &record).map_err(|_| IO)?;
        read_block(flash, offset, &mut record)?;
        clock.art.index = self;
        clock.art.loaded = None;
        clock.art.clip = None;
        clock.normalize_art_selection();
        Ok(())
    }

    pub(super) fn free(&self) -> usize {
        CAPACITY - SECTOR * 2 - self.slots.iter().flatten().map(Entry::bytes).sum::<usize>()
    }

    fn allocate(&self, length: usize) -> Option<usize> {
        let mut offset = 2 * SECTOR;
        while offset + length <= CAPACITY {
            let Some(entry) = self.slots.iter().flatten().find(|entry| {
                offset < entry.start() + entry.bytes() && entry.start() < offset + length
            }) else {
                return Some(offset);
            };
            offset = entry.start() + entry.bytes();
        }
        None
    }
}

/// One bounded block per upload. The caller serializes writers and drops an
/// incomplete or failed upload. No rollback operation is needed on disconnect.
pub struct Upload {
    revision: u32,
    start: usize,
    length: usize,
    written: usize,
    entry: Option<Entry>,
    block: [u8; FRAME],
    buffered: usize,
}

impl Upload {
    pub fn new(clock: &Clock, length: usize) -> Result<Self, &'static str> {
        let index = &clock.art.index;
        if !(HEADER + FRAME..=CAPACITY).contains(&length)
            || !(length - HEADER).is_multiple_of(FRAME)
        {
            return Err(BAD);
        }
        let start = index
            .allocate(length)
            .ok_or("No contiguous space. Remove an upload first.")?;
        Ok(Self {
            revision: index.revision,
            start,
            length,
            written: 0,
            entry: None,
            block: [0; FRAME],
            buffered: 0,
        })
    }

    pub fn push(&mut self, flash: &mut impl NorFlash, mut data: &[u8]) -> IoResult {
        if data.len() > self.length - self.written - self.buffered {
            return Err(BAD);
        }
        while !data.is_empty() {
            let size = if self.written == 0 { HEADER } else { FRAME };
            let n = (size - self.buffered).min(data.len());
            self.block[self.buffered..self.buffered + n].copy_from_slice(&data[..n]);
            self.buffered += n;
            data = &data[n..];
            if self.buffered != size {
                break;
            }
            let block = &mut self.block[..size];
            if !checksum_ok(block) {
                return Err(BAD);
            }
            if self.written == 0 {
                let mut entry = Entry::parse(block).ok_or(BAD)?;
                entry.sector = (self.start / SECTOR) as u16;
                if HEADER + usize::from(entry.blocks) * FRAME != self.length {
                    return Err(BAD);
                }
                self.entry = Some(entry);
            }

            // Only erase a sector just before the first block entering it.
            let at = self.start + self.written;
            let next = at.next_multiple_of(SECTOR);
            if next < at + size {
                flash
                    .erase(next as u32, (next + SECTOR) as u32)
                    .map_err(|_| IO)?;
            }
            flash.write(at as u32, block).map_err(|_| IO)?;
            read_block(flash, at, block)?;
            self.written += size;
            self.buffered = 0;
        }
        Ok(())
    }

    /// Commit before selecting. A local game or edit can block playback without losing the upload.
    pub fn finish(
        self,
        flash: &mut impl NorFlash,
        clock: &mut Clock,
    ) -> Result<bool, &'static str> {
        if self.written != self.length {
            return Err(BAD);
        }
        let mut index = clock.art.index;
        if index.revision != self.revision {
            return Err(CHANGED);
        }
        let mut entry = self.entry.ok_or(BAD)?;
        let slot = (0..SLOTS)
            .find(|&i| {
                index.slots[i].is_some_and(|old| {
                    old.face == entry.face && old.name().eq_ignore_ascii_case(entry.name())
                })
            })
            .or_else(|| index.slots.iter().position(Option::is_none))
            .ok_or("Library full")?;
        // Keep a saved face selected through replacement, never through deletion.
        entry.id = index.slots[slot].map_or_else(|| index.revision.saturating_add(1), |old| old.id);
        index.slots[slot] = Some(entry);
        index.save(flash, clock)?;
        Ok(clock.select_art(entry.face, entry.name()))
    }
}
