# Home Assistant setup

The clock and Home Assistant (HA) connect to the same MQTT broker. Discovery adds the clock controls. One [automation](clock.yaml) sends time, forecasts and player information back to each clock. You can use the controls without that automation.

Use HA 2026.5 or later for [MQTT time controls](https://www.home-assistant.io/integrations/time.mqtt/). Open **Settings → WiFi setup** on the clock and note the 12-character ID. Enter it in lowercase without colons. For desktop testing, see the [simulator network settings](../simulator/README.md#optional-network-features).

## 1. Choose a setup

**Already have Home Assistant?** Use your existing broker or set up [Mosquitto](https://www.home-assistant.io/integrations/mqtt/) in HA OS. Create an account for the clock and give it access to the topics in [clock.acl](clock.acl), replacing `CLOCK_ID` and the example usernames. For HA Container, use an external broker. Continue to step 2.

**Starting fresh on a local or remote computer?** The [Compose example](compose.yaml) runs [Home Assistant Container](https://www.home-assistant.io/installation/linux/) and Mosquitto with persistent data. It supports one clock on a trusted private network. MQTT on port 1883 carries passwords and commands in plain text. Limit access to the clock's network. Never forward the port to the internet. For a server outside the LAN, use private routing between networks or an existing TLS broker.

On the server, install Docker with Compose and Git. From an existing checkout, skip the first two commands and start at the repository root. Replace the example address with the **server's LAN IPv4 address** and the ID with the clock's. Reserve this address in DHCP so it stays stable.

```sh
git clone https://github.com/pejotejo/alarm-clock.git
cd alarm-clock
cd software/home-assistant
printf 'MQTT_BIND_IP=192.168.1.20\nCLOCK_ID=001122aabbcc\n' > .env
docker compose run --rm mqtt mosquitto_passwd -c /mosquitto/credentials/users clock
docker compose run --rm mqtt mosquitto_passwd /mosquitto/credentials/users home-assistant
docker compose up -d
```

Choose different passwords at the prompts. Use [`-c`](https://mosquitto.org/man/mosquitto_passwd-1.html) only when creating the password file. It replaces existing accounts. The containers use [Compose networking](https://docs.docker.com/compose/how-tos/networking/) and mount the blueprint automatically. The broker listens on the chosen LAN address. Allow inbound TCP 1883 from the clock in the server firewall. The HA web interface listens only on the server's loopback address.

For a remote server, run this on your computer and leave it open while using the web interface. Replace `user@server` with your SSH destination.

```sh
ssh -N -L 8123:127.0.0.1:8123 user@server
```

Open [Home Assistant](http://127.0.0.1:8123) on your computer. Create the owner account and select your home location and time zone. The tunnel only carries the web interface. The clock must reach the broker itself.

## 2. Connect both clients

1. In HA open **Settings → Devices & services → Add integration → MQTT**. Choose an existing broker. Leave discovery enabled with prefix `homeassistant`.
2. Open **Settings → WiFi setup** on the clock. Press the wheel to start the setup network. Follow [Wi-Fi setup](../WIFI.md#connect-the-clock) from any device with Wi-Fi and a browser. On the form, enable **Connect Home Assistant**. The artwork administrator password is separate from both MQTT passwords.
3. Enter the broker details below for the supplied Compose setup. On the clock, turn off **Verify broker with TLS** for this local example and check that the port changes to 1883. With your own broker use its addresses, credentials and TLS settings. Choose **Save and connect**. The clock needs the broker host, without an HTTP prefix or the Home Assistant web port.

| Field | HA integration | Clock setup |
| --- | --- | --- |
| Broker host | `mqtt` | Server LAN address from `.env` |
| Port | 1883 | 1883 |
| Username | `home-assistant` | `clock` |
| Password | Second prompt | First prompt |
| TLS | Off | Off |

For encrypted MQTT use a broker supporting TLS 1.3, a hostname matching its certificate, P-256 certificates and the clock's **Verify broker with TLS** option. Supply the CA in DER format, up to 2 KiB. Port 8883 is typical. If needed, convert a PEM certificate with `openssl x509 -in ca.pem -outform DER -out ca.der`. The ESP needs an initial internet time sync to verify certificates.

After **WiFi saved**, reopen **WiFi setup** once to check for **MQTT ONLINE**. Find **Matrix clock** under the MQTT integration. Test **Brightness** in HA and check the display.

## 3. Send time, weather and music

**Install the blueprint** if you use your own HA. Download [clock.yaml](clock.yaml) into `blueprints/automation/matrix_clock/clock.yaml` inside the HA configuration directory. Create the folders if needed. For a running container named `homeassistant`, run these commands from the repository root on its host.

```sh
docker exec homeassistant mkdir -p /config/blueprints/automation/matrix_clock
docker cp software/home-assistant/clock.yaml homeassistant:/config/blueprints/automation/matrix_clock/clock.yaml
```

Reload **Automations** under **Developer tools → YAML**. Skip copying and reloading for the supplied Compose setup.

1. For forecasts add [Open-Meteo](https://www.home-assistant.io/integrations/open_meteo/) under **Settings → Devices & services** and choose a zone. For another city create a zone under **Settings → Areas, labels & zones**, then add the integration again. Other providers with daily and hourly forecasts also work.
2. For music add a `media_player` integration for the speaker you use. For [Spotify](https://www.home-assistant.io/integrations/spotify/) use Premium, create a [developer app](https://developer.spotify.com/dashboard/create), choose **Web API** and register `https://my.home-assistant.io/redirect/oauth` exactly. Enter the app credentials in HA's Spotify integration and authorize it. Start a track on the desired playback device.
3. Go to **Settings → Automations & scenes → Blueprints → Matrix clock · time, weather and music**. Create one automation per clock. Enter the clock ID alone. Select your weather entity and music player. Both are optional. Leave dropdown fields empty for a single source. Save and run the automation once.
4. Check **Time**, **Weather** and **Music** on the clock. To change sources later, edit this same automation.

| Feature | Behavior |
| --- | --- |
| Time | HA sends UTC each minute. The ESP displays Central European local time. SNTP provides a fallback. |
| Weather | Today, four hourly samples around three hours apart, up to four upcoming days, and Sun/Moon. Forecasts refresh every 15 minutes. A dash means unavailable. OLD means disconnected or stale for 35 minutes. Temperatures use °C and wind uses km/h. |
| Sun and moon | [Sun](https://www.home-assistant.io/integrations/sun/) uses HA's home location. Choose optional timestamp sensors for moonrise and moonset or a [moon phase](https://www.home-assistant.io/integrations/moon/) sensor. Switching weather cities leaves these and the clock time zone unchanged. |
| Music | The clock shows the artist and title. On Time or Music press the wheel for play/pause and turn for 5% volume steps. Only supported actions are available. Audio stays on the selected player. Controls expire after 135 seconds without updates. |
| Multiple sources | Select multiple weather entities or players in the blueprint. For each group create a **Dropdown** under **Settings → Devices & services → Helpers**. Use exact entity IDs as options. Assign it to **City dropdown** or **Speaker dropdown** and add it to a dashboard. Without a helper the first entity is used. |

## Other controls

- **Page** opens a page directly. **Show …** switches control inclusion in the side-button cycle. One page must stay visible. **Current view** reports the active subpage. **Weather view**, **Animation**, **Game** and **Settings view** select a destination. Selecting a game highlights it. Start it locally. Games, edits and ringing alarms can block navigation.
- **Live** displays images from the [live image API](../LIVE.md). Choose it in **Page** or use **Show live** to include it in the side-button cycle. The renderer sends frames directly to the clock over HTTP.
- **Alarm volume** sets the level for alarms and ringtone previews. **Volume** sets the level for animations and clock faces. Both range from 1 to 10 and leave the music player unchanged.
- **Clock face**, **Brightness**, **Contrast**, **Snooze minutes**, **Set local time** and **Mute artwork** mirror the [physical controls](../../README.md#pages). Automatic time sync supersedes manual time. The device configuration link opens the [artwork library](../clock/ARTWORK.md) from a browser that can reach the clock.
- **Add disabled alarm** fills the first free slot at 07:00. Set time, tone, enabled state and **Puzzle**, or open its editor on the clock. Slots stay stable when another alarm is removed. **Next alarm**, **Ringing** and **Snoozing** report status. **Snooze** works for all ringing alarms. **Dismiss** works only for regular alarms. A puzzle alarm requires all three dials to be aligned and confirmed on the clock. The puzzle switch cannot be changed while an alarm rings.
- **Request deletion** removes one alarm after confirmation. **Request factory reset** erases the entire clock. Both require **Confirm within 15 seconds**. Check **Pending confirmation** first. Changing settings before confirming cancels the request.

## Disconnect or reset

To stop MQTT while keeping alarms and artwork, [repeat Wi-Fi setup](../WIFI.md#change-credentials-or-disconnect) with **Connect Home Assistant** unchecked.

**Factory reset disconnects the clock from Home Assistant and Wi-Fi.** It also deletes alarms, preferences, administrator credentials and uploads. The device may remain listed as unavailable in Home Assistant. The broker and automation keep their settings. To reconnect, repeat [step 2](#2-connect-both-clients) with the same clock ID. See [factory reset](../WIFI.md#factory-reset) for details.

## Troubleshooting

- **No device** — check the broker address from each network, firewall, credentials and clock ID in the ACL. Use `docker compose logs --tail 50 mqtt` in the Compose directory. The HA web port 8123 is separate from MQTT.
- **Controls work but data is missing** — check the automation trace and listen to `matrix_clock/CLOCK_ID/#` in HA's MQTT integration. Replace the ID. Run the automation and look for `feed/utc`, `feed/weather` and `feed/player`. An `offline` payload indicates an unavailable or unselected source.
- **Changing the Compose setup** — run `docker compose down` to stop it and `docker compose up -d` to start again. Keep the named volumes to retain accounts and settings. After changing a password restart the broker and update that client.

The device uses MQTT 3.1.1 clean sessions, retained discovery, state and availability, and an offline last will. Commands use `matrix_clock/CLOCK_ID/set/<field>`. Send commands and feeds without retention. Check the returned state because QoS 0 messages can be lost.
