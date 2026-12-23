#![cfg_attr(target_arch = "xtensa", no_std)]
#![cfg_attr(target_arch = "xtensa", no_main)]

extern crate alloc;
#[cfg(target_arch = "xtensa")]
mod board;
#[cfg(any(test, target_arch = "xtensa"))]
mod config;
#[cfg(any(test, target_arch = "xtensa"))]
mod controls;
#[cfg(target_arch = "xtensa")]
mod hardware;
#[cfg(target_arch = "xtensa")]
mod network;
#[cfg(any(test, target_arch = "xtensa"))]
mod panel;
#[cfg(any(test, target_arch = "xtensa"))]
mod speaker;
#[cfg(any(test, target_arch = "xtensa"))]
mod storage;
#[cfg(any(test, target_arch = "xtensa"))]
mod time;

#[cfg(target_arch = "xtensa")]
esp_bootloader_esp_idf::esp_app_desc!(
    env!("CARGO_PKG_VERSION"),
    "matrix-clock",
    esp_bootloader_esp_idf::BUILD_TIME,
    esp_bootloader_esp_idf::BUILD_DATE,
    esp_bootloader_esp_idf::ESP_IDF_COMPATIBLE_VERSION,
    esp_bootloader_esp_idf::MMU_PAGE_SIZE,
    0,
    u16::MAX,
    esp_bootloader_esp_idf::SECURE_VERSION
);

#[cfg(target_arch = "xtensa")]
#[esp_hal::main]
fn main() -> ! {
    hardware::run()
}

#[cfg(target_arch = "xtensa")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    esp_hal::system::software_reset()
}

#[cfg(not(target_arch = "xtensa"))]
fn main() {
    eprintln!(
        "Use ./software/deploy.sh to flash the ESP32-S3, or cargo run -p simulator for desktop."
    );
    std::process::exit(1);
}
