# Simulator and development

The simulator runs the same Rust clock, pages, alarms and artwork as the ESP32-S3. It displays the 64 × 32 matrix in GPUI and uses the computer’s audio output and local time. It’s useful for testing controls and content. Final brightness, color and speaker levels depend on the physical hardware.

**Only flashing the clock?** Go straight to [USB flashing](../FLASH.md). The firmware build skips GPUI, desktop audio and all display libraries. The simulator also runs without an ESP toolchain.

## Run the desktop simulator

Install [stable Rust with rustup](https://rustup.rs/). On macOS, use Xcode with the Metal build tools. On Linux, run from a Wayland session with a working Vulkan driver. From the repository root, run

```sh
cargo run --locked -p simulator
```

### Linux dependencies

A working desktop typically already has the Wayland, Vulkan and fontconfig runtime libraries. Rust builds also need a compiler, linker, pkg-config, ALSA for sound and the xkbcommon keyboard libraries. Development packages can be missing even when desktop apps run normally.

If these build dependencies are missing on Debian or Ubuntu, install them with

```sh
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev
```

On Fedora, use

```sh
sudo dnf install gcc-c++ pkgconf-pkg-config alsa-lib-devel libxkbcommon-devel libxkbcommon-x11-devel
```

**Why does the linker ask for `-lxkbcommon-x11` on Wayland?** [GPUI 0.2.2](https://docs.rs/crate/gpui/0.2.2/source/Cargo.toml) enables both keyboard bindings in its Linux dependency on xkbcommon. The linker looks for the X11 helper even in a Wayland build. Install the matching xkbcommon-x11 development package above. The default simulator runs natively on Wayland without an X server or XWayland.

For an X11 session, enable the optional X11 backend with `cargo run --locked -p simulator --features x11`. This also requires the XCB development library (`libxcb1-dev` or `libxcb-devel`).

## Controls

Click the buttons or the wheel center. Scroll over the wheel or click − and + to turn it. The [clock controls](../../README.md#buttons-and-wheel) also work from the keyboard.

| Key | Action |
| --- | --- |
| Left or 1 | Button 1 |
| Esc or 2 | Back |
| Right or 3 | Button 3 |
| Up / Down | Turn the wheel. Down advances a list and Up increases a number. |
| Enter or Space | Press the wheel |
| P | Cut power or restart |

Power off blanks the panel and stops audio. On restart the simulator loads `~/.alarm-clock/simulator.json` and `~/.alarm-clock/simulator.art`. Only one instance can use the artwork file. **Factory reset** clears both stores, closes MQTT and the artwork server, and returns to the computer’s time. Environment variables remain in the launching shell and apply again on the next power cycle.

## Headless testing

For a server or a machine without desktop development packages, build just the clock, storage and network loop. This command omits GPUI and audio entirely. Stop it with Ctrl+C.

```sh
cargo run --locked -p simulator --no-default-features
```

An already-built desktop binary also accepts `--headless` to skip opening the window. It still needs its linked libraries.

## Optional network features

The simulator starts offline. Set environment variables before launching it in either mode. The simulated Wi-Fi page does not create an access point. Use a distinct ID and broker permissions for the simulator so it cannot take over a physical clock’s MQTT session.

| Variable | Purpose |
| --- | --- |
| `CLOCK_MQTT_HOST`, `CLOCK_MQTT_PORT` | [MQTT broker](../home-assistant/README.md) host and port. The port defaults to 8883 with a CA or 1883 for plaintext. |
| `CLOCK_MQTT_USER`, `CLOCK_MQTT_PASSWORD` | Dedicated broker credentials |
| `CLOCK_MQTT_CA` | Path to a trusted DER CA certificate. Omit only on a trusted isolated network. |
| `CLOCK_ID` | MQTT ID. Defaults to `simulator`. Use 1–32 ASCII letters, digits, hyphens or underscores. |
| `CLOCK_HTTP_PORT`, `CLOCK_ADMIN_PASSWORD` | Port and nonempty password for the [artwork library](../clock/ARTWORK.md) at `http://127.0.0.1:PORT/art` and the [live image API](../LIVE.md) at `http://127.0.0.1:PORT/live` |

## Source and checks

- [clock](../clock/src/) contains the shared `no_std` logic, including controls, graphics, alarms and games.
- [link](../link/src/) handles MQTT discovery and sessions and the HTTP management protocol.
- [simulator](src/) provides the desktop window, audio, local storage and network connections.
- [device](../device/src/) drives GPIO, HUB75 DMA, I²S, flash, Wi-Fi and time synchronization on the ESP32-S3.

Keep the workspace lockfile in Git. From the repository root, run

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

For tests without desktop libraries, use `cargo test --locked --workspace --no-default-features`. Verify firmware changes with `./software/deploy.sh build` after installing the [ESP tools](../FLASH.md#prepare-the-computer).
