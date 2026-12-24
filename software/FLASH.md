# Flash over USB

Use an ESP32-S3 DevKitC-1 N16R8 with 16 MiB flash and 8 MiB octal PSRAM. Firmware installation requires USB. The web interface accepts artwork only. The deployment script builds the device package directly. You can flash from a terminal without the simulator, a graphical session or desktop audio libraries.

## Prepare the computer

Run these commands on the Mac or Linux machine connected to the clock. For a remote machine, SSH into it first and run the same steps there. Keep the session open throughout flashing. Install Git, [Rust with rustup](https://rustup.rs/) and the platform build tools (Xcode Command Line Tools on macOS, a C compiler and linker on Linux).

```sh
git clone https://github.com/pejotejo/alarm-clock.git
cd alarm-clock
cargo install --locked espup --version 0.19.0
cargo install --locked espflash --version 4.7.0
espup install -t esp32s3 -v 1.100.0.0
./software/deploy.sh keygen
./software/deploy.sh build
```

For an existing checkout, use `git pull --ff-only` instead of cloning again. The script loads `~/export-esp.sh`. A build alone never touches the board.

**Keep the configuration key.** Back up the file printed by `keygen` privately. The default path is `~/.alarm-clock/config.key`. When switching computers, restore the same key before running `keygen`. Set `CLOCK_KEY_FILE` to choose another path. The key protects the Wi-Fi and broker settings and determines the stable setup code. A different key requires setup again. Keep build artifacts private because the device image contains the key. An unkeyed build is only a compile check.

## Connect and flash

1. Read [Power and USB](../hardware/README.md#power-and-usb). Disconnect the ESP's external 5 V link before connecting a USB data cable. Close any serial monitor. Allow time for a restart away from scheduled alarms.
2. Identify the port using `espflash list-ports`. Compare the list with the board unplugged if needed. Linux ports often look like `/dev/ttyACM0`, macOS ports like `/dev/cu.usbmodem1101`. On Linux ensure your account can access the serial port.
3. Run **one** command below with the actual port. Both build from source, check the board and back up the alarm settings before writing.

For a clock already running this project, use

```sh
./software/deploy.sh flash --port /dev/ttyACM0
```

For a blank board or one you intend to repurpose, use

```sh
./software/deploy.sh provision --port /dev/ttyACM0
```

**Back up the board before provisioning.** On an unknown layout, `provision` overwrites the application and clears the artwork and network regions. Normal `flash` refuses unknown layouts. On the [clock layout](device/partitions.csv), flashing preserves alarms, preferences, artwork and encrypted network settings. Use the same configuration key to keep Wi-Fi and Home Assistant connected.

## After flashing

Wait for **Verified settings. Starting the clock.** Check the time, saved alarms, a ringtone preview and the display. Unplug USB before restoring the external ESP power connection. Follow [Wi-Fi setup](WIFI.md#connect-the-clock) for a new board or a changed configuration key. For remote controls, forecasts and music, see [Home Assistant setup](home-assistant/README.md).

## Recovery

- **Connection failed** — check the cable and port. Hold BOOT, tap RESET and release BOOT, then retry with the detected port.
- **Layout unknown** — verify the board and inspect the saved table before considering provisioning. If the script stopped before writing, tap RESET to return to the existing firmware.
- **Write interrupted** — reconnect by USB and retry the normal flash. Keep the original backup. The script compares two pre-flash reads and one post-flash read of the settings journal under `~/.alarm-clock/backups/`. These backups do not include artwork or credentials. Keep exported artwork packs separately.

The [partition table](device/partitions.csv) places artwork at `0x10000` (4 MiB), settings at `0x410000` (8 KiB), network configuration at `0x412000` (8 KiB) and the single factory application at `0x420000` (10 MiB).
