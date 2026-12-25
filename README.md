# Matrix alarm clock

An ESP32-S3 alarm clock with a 64 × 32 RGB LED matrix, a speaker, three buttons and a rotary wheel. It runs offline with daily alarms, ten clock faces, animated scenes and two games. Wi-Fi adds automatic time, a local artwork library and live images from an external renderer. Home Assistant adds forecasts, music controls and remote access to the clock’s settings and alarms.

## Buttons and wheel

| Control | Normal use | While an alarm rings |
| --- | --- | --- |
| 1 | Previous page | Snooze |
| 2 | Back one level or return to the first visible page | Snooze |
| 3 | Next page | Snooze |
| Turn the wheel | Browse, adjust a value or change music volume | Rotate the active dial on a puzzle alarm |
| Press the wheel | Select, confirm or toggle playback | Dismiss a regular alarm or lock an aligned dial |

Games take over the side buttons during play. Alarms take priority on every page, including hidden pages.

## Pages

| Page | What’s on the clock |
| --- | --- |
| **Time** | The selected clock face, with a brief track or volume display when the wheel controls music. |
| **Alarms** | Up to eight daily alarms. The list includes **Add alarm** when space is available. Each alarm has a time, on/off switch, optional puzzle, delete option and [ringtone](software/clock/assets/audio/README.md). Classic, Birds, Sunrise and Chimes have audible previews. |
| **Weather** | Today’s temperature, high and low, rain probability and wind speed. The wheel cycles through today, four times of day, the next four days and sun and moon times. Sample forecasts are marked **DEMO**. |
| **Animations** | 18 built-in scenes and [soundtracks](software/clock/assets/scenes/README.md), plus uploaded artwork. Turning the wheel changes the scene. Returning to the page reopens the last scene. Pressing it mutes or unmutes artwork, including clock faces. Alarms stay audible. |
| **Music** | Track, artist, playback and volume for a Home Assistant media player. The wheel controls play, pause and volume here and on Time. Audio stays on the selected speaker. A local demo is available without MQTT. |
| **Games** | Snake and Blocks. The wheel steers Snake or moves blocks. Buttons 1 and 3 rotate blocks and have no effect in Snake. Pressing the wheel pauses, resumes or restarts a finished game. Back returns to the game list. |
| **Live** | The latest image from an [external renderer](software/LIVE.md). It stays on screen until replaced or the clock restarts. |
| **Settings** | Separate artwork and alarm volumes, brightness, contrast, clock face, snooze duration, manual time, Wi-Fi, page visibility and factory reset. |

### Alarms and time

**Puzzle** adds a three-dial safe to an individual alarm. It’s off by default. A lock marks puzzle alarms in the list. Each dial has a different white target on its rim. Turn the wheel to point at the target. When the dial fills red, press the wheel to lock it. Each locked dial shows a checkmark. The third lock dismisses the alarm. Buttons 1–3 still snooze it, and the next ring starts a fresh puzzle.

Snooze lasts 9 minutes by default, adjustable from 1 to 30 minutes. Each alarm has its own snooze timer. Dismissing an alarm leaves it enabled for the next day. Changing its time or disabling it clears its snooze.

The clock remembers settings, alarms and artwork across power cuts. It has no battery-backed time source. After an offline restart, alarms wait for **Set time** or automatic synchronization. A pending snooze can resume with automatic time. Setting the time manually clears snoozes. The clock skips alarms whose entire minute passed while it was off.

### Display and settings

- **Clock face** offers full-screen previews of Classic, Split, Orbit, Sunset, Aurora, Lagoon, Neon, Hamburg, Prism, Minimal and uploaded faces. A red check marks the saved face. Minimal shows only hours and minutes. Prism’s inner ring shows minutes, the middle ring shows hours and the outer ring shows seconds.
- **Volume** controls animations and clock faces. **Alarm vol** controls all alarms, including snoozes and ringtone previews. Both range from 1 to 10 and default to 4. The remote music player has its own volume.
- **Brightness and contrast** range from 1 to 10. Contrast defaults to 7. Level 5 preserves the artwork’s colors and lower levels reveal shadow detail.
- **Pages** controls which pages the side buttons visit. At least one stays visible. When Settings is hidden, Back from a top-level page still opens it. Home Assistant can open hidden pages.
- **Factory reset** erases all user data on the clock, including alarms, preferences, Wi-Fi, Home Assistant credentials, the administrator password and uploaded artwork and audio. It restarts offline with three disabled alarms at 07:00, 08:00 and 09:00. Built-in artwork and the clock’s setup code remain.

## Documentation

| Guide | Covers |
| --- | --- |
| [Hardware](hardware/README.md) | Parts, enclosure prints, power, wiring and GPIO assignments |
| [USB flashing](software/FLASH.md) | Firmware installation and recovery on Linux and macOS |
| [Wi-Fi and time](software/WIFI.md) | Network setup, local administration, time synchronization and reset |
| [Home Assistant](software/home-assistant/README.md) | MQTT, local or remote installation, the automation blueprint, weather and music |
| [Artwork and audio](software/clock/ARTWORK.md) | Creating, uploading and managing animations and faces, plus the ART1 file format |
| [Live image API](software/LIVE.md) | Sending RGB images, measuring frame rates and running the sample renderer |
| [Simulator and development](software/simulator/README.md) | Desktop controls, Wayland, headless testing, dependencies and project layout |
