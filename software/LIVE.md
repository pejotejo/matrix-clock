# Live image API

An external renderer can send a still image or a sequence of frames over the clock’s local HTTP server. The clock keeps the latest complete frame in RAM. Sending a frame leaves the current page alone. Select **Live** between **Games** and **Settings** to see it, or select **Live** with the Home Assistant **Page** control.

Use the clock IP shown in **Settings → WiFi setup** and the admin password from [Wi-Fi setup](WIFI.md). Home Assistant is optional. Only give the password to a trusted renderer. It also grants access to the artwork library. HTTP sends credentials and images unencrypted, so keep the server on a trusted network.

## Send one image

If your renderer already produces RGB bytes, send them directly. To try a PNG or JPEG with FFmpeg, replace `picture.png` with the input file. This command fits the image into the panel, preserves its proportions and pads unused space with black.

```sh
ffmpeg -v error -i picture.png -vf "scale=64:32:force_original_aspect_ratio=decrease,pad=64:32:(ow-iw)/2:(oh-ih)/2" -frames:v 1 -pix_fmt rgb24 -f rawvideo frame.rgb
```

Replace `CLOCK_IP` with the address. Curl prompts for the admin password.

```sh
curl --fail --user clock -H 'Content-Type: application/octet-stream' --data-binary @frame.rgb http://CLOCK_IP/live
```

The frame remains available when the sender stops or you leave the page. A restart clears it. Alarms and snooze notices take priority while new frames can still arrive. The clock applies its usual brightness, contrast and panel color adjustments.

## Renderer contract

| Field | Value |
| --- | --- |
| Endpoint | `POST /live` with one complete image per request |
| Authorization | HTTP Basic with username `clock` and the admin password, or `Authorization: Bearer <admin password>` |
| Content type | `application/octet-stream` |
| Content length | Exactly 6,144 bytes. Send a fixed `Content-Length` without chunked transfer encoding. |
| Layout | 64 × 32 RGB888. Each pixel has three unsigned bytes in red, green, blue order. No header, alpha, palette or padding. |
| Pixel order | Top left first, then left to right and top to bottom. Pixel `(x, y)` starts at byte `3 * (64 * y + x)`. |
| Response | `200` after the complete frame is accepted, `400` for invalid framing and `401` for invalid credentials |

Send requests sequentially. The clock closes each connection after its response. A partial transfer leaves the previous image intact. If several frames arrive between panel updates, only the newest is shown. No frames are written to flash.

## Frame rate and measurement

The ESP schedules a matrix update every 32 ms, giving an upper limit of **31.25 new images per second**. Start at **20 fps** and measure on your Wi-Fi. At 30 fps the images alone use 184,320 bytes/s. Connection setup, Wi-Fi latency and other clock work can lower the sustained rate. Keep a single request in flight and skip stale frames if the sender falls behind.

The [Rust example](link/examples/live.rs) draws a moving test pattern for ten seconds. Set `CLOCK_ADMIN_PASSWORD` in the sender’s environment, select **Live**, and run this from the repository root with the clock’s IP and a target of 1–31 fps.

```sh
cargo run --locked -p clock-link --example live -- 192.168.1.50:80 20
```

To measure your own renderer, call `GET /live` twice with the same authentication.

```sh
curl --fail --user clock http://CLOCK_IP/live
```

```json
{"visible":true,"received":201,"displayed":198,"uptime_ms":15730}
```

`visible` indicates that Live is on screen. `received` counts complete submissions since boot, including those received on other pages. `displayed` counts submissions that reached a panel swap, once per submission. Divide the change in `displayed` by the elapsed `uptime_ms` and multiply by 1,000 for displayed fps. Use one sender and keep Live visible throughout the measurement.

For the [simulator](simulator/README.md#optional-network-features), enable the HTTP server and use `127.0.0.1:PORT`. The desktop simulator counts frames rendered into its simulated panel. Headless mode accepts frames but has no panel, so `displayed` stays zero.
