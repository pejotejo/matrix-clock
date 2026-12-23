//! The main loop and network futures take short, non-overlapping borrows.
//! No flash or UI borrow survives an await.
use crate::config;
use alloc::{
    rc::Rc,
    string::{String, ToString},
};
use clock::Clock;
use clock_link::http::{Result, Storage};
use core::cell::RefCell;
use embedded_storage::nor_flash::NorFlash;
use esp_bootloader_esp_idf::partitions::{FlashStorage, PartitionEntry};
use esp_hal::time::Instant;

pub type Shared = Rc<RefCell<Board>>;
pub struct Board {
    pub clock: Clock,
    pub disk: Disk,
    pub time: Option<i64>,
    pub ha_at: Option<u64>,
    pub id: alloc::string::String,
}
pub struct Diagnostics {
    pub min_internal: usize,
    pub max_gap: u64,
    pub audio_restarts: u32,
}
impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            min_internal: usize::MAX,
            max_gap: 0,
            audio_restarts: 0,
        }
    }
}
pub struct Disk {
    pub stats: Diagnostics,
    pub flash: FlashStorage<'static>,
    pub art: PartitionEntry,
    pub config: PartitionEntry,
    pub journal: Option<config::Journal>,
}
impl Storage for Disk {
    fn art(&mut self) -> Result<impl NorFlash + '_> {
        self.art
            .as_flash_region(&mut self.flash)
            .map_err(|_| "Missing artwork partition")
    }
    fn diagnostics(&self) -> Option<String> {
        Some(serde_json::json!({
            "uptime_ms": ms(),
            "min_internal_heap_bytes": self.stats.min_internal,
            "free_psram_bytes":esp_alloc::HEAP.free_caps(esp_alloc::MemoryCapability::External.into()),
            "max_loop_gap_ms":self.stats.max_gap,
            "audio_restarts":self.stats.audio_restarts
        }).to_string())
    }
}
pub fn ms() -> u64 {
    Instant::now().duration_since_epoch().as_millis()
}
