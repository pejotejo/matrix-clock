//! ESP32-S3 DevKitC-1 N16R8. Pin assignments match hardware/wiring/.
use crate::{
    board::{Board, Disk},
    config,
};
use alloc::{format, rc::Rc};
use clock::{
    Clock, SAMPLE_RATE,
    matrix::{HEIGHT, Matrix, WIDTH},
};
use clock_link::http::Storage;
use core::cell::RefCell;
use embedded_graphics_core::geometry::Point;
use esp_bootloader_esp_idf::partitions::{
    FlashStorage, PARTITION_TABLE_MAX_LEN, PartitionEntry, read_partition_table,
};
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    dma_tx_stream_buffer,
    flash::Flash,
    gpio::{Input, InputConfig, Pin, Pull},
    i2s::master::{Channels, DataFormat, I2s, TdmConfig},
    pcnt::{
        Unit,
        channel::{CtrlMode, EdgeMode},
    },
    time::{Instant, Rate},
};
use esp_hub75::{
    Color, Hub75, Hub75Config, Hub75Pins16,
    framebuffer::{bitplane::plain::DmaFrameBuffer, compute_rows},
};
use static_cell::ConstStaticCell;

use crate::{
    controls::Controls, network::Network, speaker::Speaker, storage::Journal, time::local,
};

type Frame = DmaFrameBuffer<{ compute_rows(HEIGHT) }, WIDTH, 4>;
static FRONT: ConstStaticCell<Frame> = ConstStaticCell::new(Frame::new());
static BACK: ConstStaticCell<Frame> = ConstStaticCell::new(Frame::new());

fn draw(frame: &mut Frame, matrix: &Matrix, clock: &Clock) {
    let native = clock.uses_panel_palette();
    frame.set_brightness(clock.brightness_duty());
    for (y, row) in matrix.0.iter().enumerate() {
        for (x, color) in row.iter().enumerate() {
            let [r, g, b] = crate::panel::rgb(*color, native);
            frame.set_pixel(Point::new(x as i32, y as i32), Color::new(r, g, b));
        }
    }
}

// Run before loading any settings or starting Wi-Fi, including after a power cut.
// The marker is erased last. A flash error restarts the board and retries the wipe.
fn finish_reset(
    flash: &mut FlashStorage<'_>,
    config: PartitionEntry,
    settings: PartitionEntry,
    art: PartitionEntry,
) {
    let mut region = config.as_flash_region(flash).unwrap();
    let Some(marker) = config::resume_reset(&mut region).unwrap() else {
        return;
    };
    for partition in [settings, art] {
        let mut region = partition.as_flash_region(flash).unwrap();
        region.erase(0, region.capacity() as u32).unwrap();
    }
    config
        .as_flash_region(flash)
        .unwrap()
        .erase(marker.start, marker.end)
        .unwrap();
}

pub fn run() -> ! {
    let p = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    let delay = Delay::new();
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 64 * 1024);
    esp_alloc::heap_allocator!(size: 48 * 1024);
    // N16R8 uses octal PSRAM. All HUB75 and I2S DMA buffers stay in internal SRAM.
    esp_alloc::psram_allocator!(p.PSRAM, esp_hal::psram);
    let _entropy = esp_hal::rng::TrngSource::new(p.RNG, p.ADC1);
    let mut flash = Flash::new(p.FLASH, Default::default()).unwrap();
    let mut table = [0; PARTITION_TABLE_MAX_LEN];
    let table = read_partition_table(&mut flash, &mut table).unwrap();
    let data = |label: &str, size| {
        table
            .iter()
            .find(|e| e.raw_type() == 1 && e.label_as_str() == label && e.len() == size)
            .expect("Use the clock USB migration first")
    };
    let partition = data("clock", 8192);
    let config_partition = data("config", 8192);
    let art = data("art", clock::art::CAPACITY as u32);
    finish_reset(&mut flash, config_partition, partition, art);
    let mut region = partition.as_flash_region(&mut flash).unwrap();
    let mut journal = Journal::load(|at, bytes| region.read(at, bytes)).unwrap();
    let mut clock = Clock::boot(journal.saved.clone(), None);
    let saved = config::Journal::open(
        &mut config_partition.as_flash_region(&mut flash).unwrap(),
        option_env!("CLOCK_CONFIG_KEY").unwrap_or(""),
    )
    .ok();
    let (credentials, config) = saved.map(|(j, c)| (Some(j), c)).unwrap_or_default();
    let mut disk = Disk {
        stats: Default::default(),
        flash,
        config: config_partition,
        art,
        journal: credentials,
    };
    let _ = clock.load_art(&mut disk.art().unwrap());
    let mac = esp_hal::efuse::base_mac_address();
    let id = mac.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let board = Rc::new(RefCell::new(Board {
        clock,
        disk,
        time: None,
        ha_at: None,
        id,
    }));
    let mut network = Network::new(p.WIFI, p.TIMG0, board.clone(), config);
    let mut last_loop = None;
    let mut last_save = 0;

    let input = InputConfig::default().with_pull(Pull::Up);
    let keys = [
        p.GPIO39.degrade(),
        p.GPIO47.degrade(),
        p.GPIO1.degrade(),
        p.GPIO40.degrade(),
    ]
    .map(|pin| Input::new(pin, input));
    let clk = Input::new(p.GPIO42, input);
    let dt = Input::new(p.GPIO41, input);
    let switches = || keys.each_ref().map(Input::is_low);
    // Clockwise is CLK falling while DT is high, then DT falling with CLK low.
    // Count both edges of each contact so a full click always gives four counts.
    let encoder = Unit::new(p.PCNT0_UNIT0);
    encoder.set_filter(Some(800)).unwrap();
    let a = clk.peripheral_input();
    let b = dt.peripheral_input();
    encoder
        .channel0
        .set_edge_signal(a.clone())
        .set_ctrl_signal(b.clone());
    encoder
        .channel0
        .set_ctrl_mode(CtrlMode::Reverse, CtrlMode::Keep);
    encoder
        .channel0
        .set_input_mode(EdgeMode::Increment, EdgeMode::Decrement);
    encoder.channel1.set_edge_signal(b).set_ctrl_signal(a);
    encoder
        .channel1
        .set_ctrl_mode(CtrlMode::Reverse, CtrlMode::Keep);
    encoder
        .channel1
        .set_input_mode(EdgeMode::Decrement, EdgeMode::Increment);
    encoder.clear();
    let mut controls = Controls::new(encoder.counter.get(), switches());

    let pins = Hub75Pins16 {
        red1: p.GPIO4.degrade(),
        grn1: p.GPIO5.degrade(),
        blu1: p.GPIO6.degrade(),
        red2: p.GPIO7.degrade(),
        grn2: p.GPIO8.degrade(),
        blu2: p.GPIO9.degrade(),
        addr0: p.GPIO10.degrade(),
        addr1: p.GPIO11.degrade(),
        addr2: p.GPIO12.degrade(),
        addr3: p.GPIO13.degrade(),
        // The driver requires a fifth output even for 1:16 scan. GPIO2 and panel E stay physically open.
        addr4: p.GPIO2.degrade(),
        clock: p.GPIO14.degrade(),
        latch: p.GPIO15.degrade(),
        blank: p.GPIO21.degrade(),
    };
    let panel = Hub75::new(
        p.LCD_CAM,
        pins,
        p.DMA_CH0,
        esp_hub75::hub75_dma_descriptors!(Frame),
        Hub75Config::new().with_frequency(Rate::from_mhz(5)),
        FRONT.take(),
    )
    .unwrap();
    let mut back = BACK.take();

    let audio = I2s::new(
        p.I2S0,
        p.DMA_CH1,
        TdmConfig::new_tdm_philips()
            .with_sample_rate(Rate::from_hz(SAMPLE_RATE))
            .with_data_format(DataFormat::Data16Channel16)
            .with_channels(Channels::STEREO),
    )
    .unwrap();
    let tx = audio
        .i2s_tx
        .with_bclk(p.GPIO16)
        .with_ws(p.GPIO17)
        .with_dout(p.GPIO18)
        .build();
    // Twelve 8 ms chunks leave time for panel swaps and flash writes.
    let mut speaker = Speaker::new();
    let mut buffer = dma_tx_stream_buffer!(6144, 512);
    buffer.push_with(|buf| speaker.fill(buf));
    let mut stream = tx.write(buffer).map_err(|e| e.0).unwrap();
    let mut refresh = 0;
    let mut utc_anchor = None;
    let mut last_second = None;
    loop {
        let ms = Instant::now().duration_since_epoch().as_millis();
        network.poll();
        let Board {
            clock, disk, time, ..
        } = &mut *board.borrow_mut();
        if let Some(last) = last_loop.replace(ms) {
            disk.stats.max_gap = disk.stats.max_gap.max(ms - last);
        }
        controls.poll(encoder.counter.get(), switches(), ms, |event| {
            clock.input(event)
        });
        if clock.manual_time() {
            utc_anchor = None;
        }
        if let Some(utc) = time.take() {
            utc_anchor = Some((utc, ms));
            last_second = None;
        }
        let sync = utc_anchor.and_then(|(base, start)| {
            let second = base + ((ms - start) / 1000) as i64;
            if last_second.replace(second) == Some(second) {
                None
            } else {
                local(second)
            }
        });
        clock.tick(sync, ms);

        // A stopped stream retains its old bytes. Refill before restarting
        // or a long flash erase can replay the previous block out of order.
        speaker.set(clock.audio());
        if stream.is_done() {
            disk.stats.audio_restarts = disk.stats.audio_restarts.saturating_add(1);
            let (tx, mut buffer) = stream.stop();
            speaker.restart();
            buffer.push_with(|buf| speaker.fill(buf));
            stream = tx.write(buffer).map_err(|e| e.0).unwrap();
        } else {
            // push_with only exposes the contiguous space up to the ring end.
            while stream.push_with(|buf| speaker.fill(buf)) > 0 {}
        }
        if ms >= refresh || clock.factory_reset_requested() {
            refresh = ms + 32;
            disk.stats.min_internal = disk
                .stats
                .min_internal
                .min(esp_alloc::HEAP.free_caps(esp_alloc::MemoryCapability::Internal.into()));
            let _ = clock.refresh_art(&mut disk.art().unwrap());
            draw(back, &clock.render(), clock);
            back = panel
                .swap(back)
                .map_err(|e| e.0)
                .unwrap()
                .wait()
                .map_err(|e| e.0)
                .unwrap();
            clock.matrix_presented();
        }
        if clock.factory_reset_requested() {
            let _ = stream.stop();
            let mut region = disk.config.as_flash_region(&mut disk.flash).unwrap();
            config::request_reset(&mut region, disk.journal.as_ref()).unwrap();
            finish_reset(&mut disk.flash, disk.config, partition, disk.art);
            esp_hal::system::software_reset();
        }
        if ms >= last_save + 350 && clock.settings() != &journal.saved {
            last_save = ms;
            let mut region = partition.as_flash_region(&mut disk.flash).unwrap();
            journal
                .save(clock.settings(), |at, erase, bytes| {
                    if erase {
                        region.erase(at, at + 4096)?;
                    }
                    region.write(at, bytes)
                })
                .unwrap();
        }
        delay.delay_micros(500);
    }
}
