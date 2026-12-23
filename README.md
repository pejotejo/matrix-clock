# Matrix alarm clock

The GPUI simulator and ESP32-S3 firmware share a Rust clock, seven pages, a 64 × 32 pixel display and the same controls. Start with the simulator. No ESP toolchain or board is needed for desktop development.

[Connect Wi-Fi](#connect-a-phone) · [Home Assistant](software/home-assistant/README.md) · [Edit artwork](software/clock/ARTWORK.md) · [USB flashing](software/FLASH.md) · [Prints and wiring](hardware/README.md)

## Run the simulator

Install stable Rust with rustup. From the repository root run

```sh
cargo run --locked -p simulator
```

On macOS install Xcode with the Metal build tools. On Linux use a Vulkan-capable desktop with ALSA, fontconfig, XKB, Wayland and X11 development packages. On Debian or Ubuntu start with

```sh
sudo apt install build-essential pkg-config libasound2-dev libfontconfig1-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev libvulkan1
```

On Fedora install the development packages, including the X11 backend for XKB. A missing `libxkbcommon-x11-devel` causes the linker error `unable to find library -lxkbcommon-x11`.

```sh
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel fontconfig-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel libX11-devel libxcb-devel vulkan-loader
```

Click the three buttons or the wheel center. Scroll over the wheel or click − and + to turn it. If audio is unavailable the simulator shows a warning.

| Control | Keyboard | Action |
| --- | --- | --- |
| Button 1 | Left or 1 | Previous page |
| Button 2 | Esc or 2 | Go back one level, or return to the first visible page |
| Button 3 | Right or 3 | Next page |
| Turn wheel | Up / Down | Browse a list, adjust a value or change music volume |
| Push wheel | Enter or Space | Select, confirm, play or pause music, or toggle animation sound |
| Power switch | P | Cut power or restart the simulator |

Buttons 1 and 3 change pages except during games and ringing alarms. Turn clockwise for the next item or a higher value. In the simulator, Down moves to the next item and Up increases a number. The selected row has black text on white with a red stripe.

### Pages

- **Time** uses the saved clock face. Press the wheel to play or pause music and turn it to adjust music volume. The track and volume appear briefly before the time returns.
- **Alarms** supports up to eight daily alarms. Choose **Add alarm** below the list and confirm the hour and minute to enable a new alarm with the Classic tone. Back cancels before saving. At eight alarms, delete one to make room. Select an alarm to change **Time**, **Active** or **Tone**, or choose **Delete alarm** and confirm. Turn to preview each [ringtone](software/clock/assets/audio/README.md). Push to save the one you hear. A red check marks the saved tone.
- **Weather** shows HA forecasts or sample views marked **DEMO** when unconfigured. Turn or press the wheel to cycle through today's conditions, four times of day, the next four days and the rise and set times of the sun and moon. Today shows the current temperature, high and low, rain probability and wind speed in km/h. Orange marks highs and rising times. Blue marks lows and setting times.
- **Animations** plays 18 scenes, each with its own [soundtrack](software/clock/assets/scenes/README.md). Turn the wheel to switch scenes. **Push the wheel to mute or unmute all artwork audio** without restarting the current scene. A speaker icon briefly shows the change. Alarms still ring at the saved volume.
- **Music** shows title, artist, playback and volume for the speaker selected in HA. The wheel on Music and Time controls that player. Alarm volume is independent. Without MQTT, the clock plays a local demo.
- **Games** starts or resumes the selected game. The side buttons stay inside the game. In **Snake**, turn to steer. Buttons 1 and 3 are disabled. The final score counts food eaten. In **Blocks**, turn to move and press 1 or 3 to rotate counterclockwise or clockwise. Clear a row to let loose tiles fall and score bonus clears. In either game, push the wheel to pause, resume or restart after a loss. **Back** pauses play and returns to the game list.
- **Settings** lists Volume, Brightness, Contrast, Clock face, Snooze, Set time, WiFi setup, Pages and Reset settings. Brightness, volume and contrast apply as you turn, from 1 to 10. Volume plays a short preview.

In **Settings → Pages**, turn to a page and push to toggle ON or OFF. The side buttons skip hidden pages in both directions. At least one page stays on. If Settings is hidden, press Back from any other top-level page to reach it. Hiding a page keeps its functions available to Home Assistant. Alarms still ring. On startup the first visible page opens.

In **Settings → Clock face**, turn the wheel to preview each face full-screen. Press to save the visible face. A red check at the top marks the saved face while you browse. Back returns to Settings. Time digits stay at least three pixels from each edge. The artwork can fill the panel. The ten choices are Classic, Split, Orbit, Sunset, Aurora, Lagoon, Neon, Hamburg, Prism and Minimal. Minimal shows only white hours and minutes on black. Alarms still ring normally. Hamburg shows the waterfront with moving reflections. Prism stacks hours above minutes. Its rings fill clockwise from twelve. The inner cream ring shows minutes, the mint ring shows hours on a 12-hour dial and the outer red ring shows seconds. Until the board knows the time, previews show a sample time.

In **Settings → Contrast**, turn the wheel and watch the gray and color strips change. The default is 7. Level 5 keeps the original colors. Lower values reveal shadow detail. Higher values deepen shadows and brighten highlights. Press the wheel or Back to finish.

**Settings → Reset settings** starts with Cancel selected. Choose **Reset all** and press the wheel to restore default preferences, clear snoozes and replace all alarms with three disabled alarms at 07:00, 08:00 and 09:00. **Reset keeps the current time, Wi-Fi credentials, Home Assistant connection (MQTT), artwork library and admin password.** To change network credentials or disconnect Home Assistant, repeat [Wi-Fi setup](#connect-a-phone). Leave **Connect Home Assistant** unchecked to disconnect.

When editing a time, turn to set the hour, push, turn to set the minute and push to save. Back cancels an unconfirmed edit.

Alarms ring on any page. **Press button 1, 2 or 3 to snooze. Push the wheel to dismiss this occurrence.** The daily alarm stays enabled. Set **Settings → Snooze** to 1–30 minutes. The default is 9 minutes. Each alarm has its own snooze timer. Changing the alarm time or disabling the alarm clears its timer. A clock that starts during the alarm minute rings once it knows the time. An alarm missed for the entire minute stays silent.

Power off blanks the panel, stops sound and clears temporary state. The clock remembers alarms, ringtones, clock face, brightness, contrast, volume, snooze duration page visibility and the artwork mute setting. A pending snooze can resume after a restart with automatic time. Setting the time after an offline restart clears pending snoozes. The simulator saves to `~/.alarm-clock/simulator.json` and boots with the computer's local time. The board saves to a dedicated flash partition.

## Install on the clock

Follow the [USB guide](software/FLASH.md) for the ESP32-S3 N16R8. It covers installation, reflashing and recovery from a computer connected by USB. Start at Volume 4. For a dark room try Brightness 1. The physical display limits peak whites and applies a different brightness curve from the simulator.

## Connect a phone

1. Open **Settings → WiFi setup**. The first screen shows the network status, clock ID and MQTT status. Press the wheel again to start setup. Only a physical press opens the access point. Setup stays open until you submit the form, leave the screen or an alarm interrupts it. Press Back to cancel.
2. On the phone join the displayed `CLOCK-xxxx` network with its 12-digit password. The code stays the same for this board and configuration key. Stay connected even if the phone reports no internet. Open `http://10.0.0.1` or press the wheel for its QR code after joining.
3. Enter the home 2.4 GHz WPA2 network and password. Choose a separate nonempty administrator password for the artwork library. Spaces and Unicode work. The complete setup form, including any certificate, must fit in 4,060 bytes. Enable **Connect Home Assistant** only if you have [MQTT broker details](software/home-assistant/README.md). To change settings later, repeat setup and supply all credentials again.
4. Save and watch the clock. If the Wi-Fi test fails, the saved settings stay in effect. After **WiFi saved**, reconnect your phone to home Wi-Fi. Open **WiFi setup** once to see the clock's address. Visit `http://CLOCK_IP/art` to [add animations, faces and sound](software/clock/ARTWORK.md). Use a trusted network. Local HTTP is unencrypted.

### Time and offline use

The clock runs without Home Assistant. It requests UTC from `time.cloudflare.com` over SNTP hourly when connected. Fresh Home Assistant timestamps take priority. Firmware converts UTC to Central European time with daylight saving. The simulator uses the computer's local clock. The ESP has no battery-backed time source. **After an offline restart, use Settings → Set time.** Alarms wait until the clock knows the time.

### Try the integration on desktop

The simulator is offline by default. Configure environment variables before launching it. For automated checks, append `-- --headless` to the simulator command. The headless mode runs the same clock, file storage and network loop without opening a window. Only one instance can own the same artwork file.

| Variable | Purpose |
| --- | --- |
| `CLOCK_MQTT_HOST`, `CLOCK_MQTT_PORT` | Broker host and optional port. Defaults to 8883 with a CA or 1883 for plaintext. |
| `CLOCK_MQTT_USER`, `CLOCK_MQTT_PASSWORD` | Dedicated broker credentials. |
| `CLOCK_MQTT_CA` | Path to a trusted DER CA certificate. Omit only on a trusted isolated network. |
| `CLOCK_ID` | Unique MQTT ID, default `simulator`. Use 1–32 ASCII letters, digits, hyphens or underscores. |
| `CLOCK_HTTP_PORT`, `CLOCK_ADMIN_PASSWORD` | Enable the local artwork manager at `http://127.0.0.1:PORT/art`. The simulator has no firmware installer. |

## Project layout

- [hardware](hardware/) contains the wiring guide and enclosure prints.
- [clock](software/clock/src/) contains the shared `no_std` logic. Local and [Home Assistant controls](software/clock/src/home_assistant.rs) share the same state.
- [link](software/link/src/) contains MQTT discovery and sessions, plus the management HTTP protocol.
- [simulator](software/simulator/src/) provides GPUI controls, matrix rendering, desktop audio and file storage.
- [device](software/device/src/) handles GPIO, HUB75 DMA, I²S, flash storage, network setup and time synchronization.

## Development checks

Keep `Cargo.lock` in Git. The GPUI 0.2.2 dependency tree currently needs the locked libc version on Linux. Check both desktop and firmware when updating dependencies.

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
./software/deploy.sh build
```
