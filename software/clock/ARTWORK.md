# Clock artwork

Open **Settings → WiFi setup** once to read the clock address. Visit `http://CLOCK_IP/art` from the same network or open the clock configuration link in Home Assistant. Enter the admin password set during [Wi-Fi setup](../WIFI.md). Keep access on a trusted network. The management page uses plain HTTP, so the password and uploaded files travel unencrypted. **Lock** clears the page session.

For desktop testing, enable the [simulator artwork server](../simulator/README.md#optional-network-features).

## Add an animation or face

1. Open **Add artwork**. Choose a PNG, JPEG or WebP image. For motion, choose a sequence in filename order or use a horizontal strip with one 64 × 32 frame per tile. The editor fits other sizes onto black. For predictable timing, export animated image files as individual frames.
2. Choose **Animation** or **Clock face**. Use a unique name of up to 20 ASCII letters, digits, spaces, underscores or hyphens. Choose 32–60,000 milliseconds per frame. For example, 100 ms gives 10 frames per second.
3. For either type choose **Silent**, a built-in soundtrack or **My audio file**. Choose a clip your browser decodes, such as a WAV or MP3. The input limit is 16 MiB and 30 seconds. The browser audio control plays the original clip. A face also needs a digit size, position and color. Date and next alarm are optional. The clock draws live digits over a black rectangle with a three-pixel panel margin.
4. Choose **Preview**. The browser converts images on your device to one 16-color palette. It shows a sample time and indicators. The panel applies its own contrast and brightness.
5. Choose **Save pack** to keep an offline copy or **Upload** to install. **Import a saved pack** transfers a saved `.art` file from the simulator to the clock or between clocks. A matching name and type replaces the existing upload, ignoring case.

A successful upload or import starts the animation immediately or saves the face and opens **Time**. An active game or an unfinished edit can block this switch. The library then confirms the upload and offers **Play** or **Apply** for later. Ringing alarms take priority and interrupt uploads.

**Play** opens an animation. Leaving Animations and returning brings back the same scene until the next restart. **Apply** saves a face and opens Time. New artwork appears in the corresponding wheel and Home Assistant selector. Built-ins can be hidden and restored. Keep at least one built-in of each type visible. Deleting a selected upload switches to a built-in fallback. **[Factory reset](../WIFI.md#factory-reset) deletes all uploads and makes all built-ins visible again.** Keep a copy of each pack you want to restore.

### Example

For a two-second animation at 10 fps, export 20 PNGs named `frame-01.png` through `frame-20.png` or one 1280 × 32 strip. Select **Animation**, set **Frame duration** to 100 ms and preview. For a still clock face, use one 64 × 32 PNG and choose **Clock face**. Use **Apply** after uploading it.

Sound loops independently of the picture. The browser downmixes uploaded clips to 12 kHz mono with short edge fades. At 12,000 bytes per second a 30-second clip needs about 353 KiB before sector rounding. A face plays its track on **Time** once the time is set. Browsing faces is silent. Local music and active remote playback take priority over a face soundtrack. Ringing alarms take priority over all artwork. Mute or unmute all artwork from the Animations page with the wheel or in HA with **Mute artwork**.

## Capacity and recovery

The 4 MiB partition holds up to 16 uploads. Two 4 KiB sectors store alternating directory records. An upload needs a contiguous free range rounded up to 4 KiB, including when replacing another item. Delete an unused upload to free space. A ten-second loop at 12 frames per second takes 124 KiB including allocation overhead.

The writer verifies each block on receipt and reads it back after programming. It publishes the new directory only after the entire upload succeeds. If an upload stops early, the installed artwork stays available. The clock reads one frame when the frame number changes and loads the current audio clip in small batches. It falls back to a built-in display if reading the frame fails.

## ART1 binary format

All multi-byte numbers use little-endian order. A file contains a 96-byte header and the stated number of 1,028-byte image blocks, optionally followed by 1,028-byte audio blocks. Every block ends with an IEEE CRC-32 of the preceding bytes in that block.

| Header offset | Size | Meaning |
|---|---:|---|
| 0 | 4 | ASCII `ART1` |
| 4 | 1 | 0 for an animation or 1 for a face |
| 5 | 1 | Face flags, bit 0 compact digits, bit 1 date and bit 2 next alarm |
| 6, 7 | 1 each | Digit origin X and Y. Large digits occupy 54 × 14, compact digits 29 × 7. Leave three pixels on all sides. |
| 8 | 2 | Milliseconds per frame |
| 10 | 2 | Number of frames, at least one |
| 12 | 20 | ASCII name with zero padding |
| 32 | 48 | Sixteen RGB triplets |
| 80 | 3 | Digit RGB, at least one channel at 128 or higher on faces |
| 83 | 1 | 0 for silence, 1–18 for a built-in soundtrack, 255 for embedded audio. Applies to both types. |
| 84, 85 | 1 each | Width 64 and height 32 |
| 86 | 4 | Embedded audio sample count, 1–360,000 for sound 255. Otherwise zero. |
| 90 | 2 | Reserved, set to zero |
| 92 | 4 | Header CRC-32 |

Each frame holds 1,024 pixel bytes in row-major order. The high nibble selects the first pixel's palette entry and the low nibble selects the second. The last four bytes hold that frame's CRC-32.

For embedded audio append one G.711 μ-law byte per sample at 12,000 Hz, mono, without a WAV header. Pack 1,024 samples per block, pad the last block with zeros and append a CRC-32 of the entire padded payload. Padding is excluded from playback. The frame count at offset 10 excludes audio. Total bytes equal `96 + 1028 × (frames + ceil(samples / 1024))`. The CRC at offset 92 covers the first 92 bytes.

Built-in IDs follow [the scene table](src/animations.rs) starting at 1. In order they are Starship, Crab, Flowers, Winter, Dragon, Cabin fire, Aquarium, Train, Matrix, Lighthouse, Fireworks, Hamburg, Neon drive, Unicorn, Thunderstorm, Fireflies, Frogs and Eyes.
