mod art_file;
mod connection;
#[cfg(feature = "desktop")]
mod desktop;
mod runtime;

use std::time::Duration;

fn main() {
    #[cfg(feature = "desktop")]
    if std::env::args().nth(1).as_deref() != Some("--headless") {
        return desktop::run();
    }

    let mut runtime =
        runtime::Runtime::open("simulator").expect("open simulator storage and connection");
    loop {
        runtime.update().expect("update simulator");
        std::thread::sleep(Duration::from_millis(8));
    }
}
