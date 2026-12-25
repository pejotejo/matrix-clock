# Wi-Fi and time

Wi-Fi enables automatic time and the [artwork library](clock/ARTWORK.md). The clock can use both without Home Assistant. For remote controls, forecasts or music, prepare the [Home Assistant MQTT broker](home-assistant/README.md) first so you can enter its details in the same form.

## Connect the clock

1. Open **Settings → WiFi setup**. The first screen shows the network status or IP address, the clock ID and the MQTT status. Note the ID if you use Home Assistant.
2. Press the wheel again to start setup. On any Wi-Fi computer, tablet or phone, join the displayed `CLOCK-xxxx` network with its 12-digit password. Stay connected even if the device reports no internet. Only a physical press starts this network. It stays open until you submit the form, leave setup or an alarm interrupts it.
3. Open [http://10.0.0.1](http://10.0.0.1) in a browser. Enter the name and password of your **2.4 GHz WPA2** network. Choose a separate, nonempty **New clock password** for the artwork library. Spaces and Unicode work. The complete form, including any certificate, must fit in 4,060 bytes.
4. For Home Assistant, enable **Connect Home Assistant** and enter the [broker settings](home-assistant/README.md#2-connect-both-clients). Leave it unchecked for Wi-Fi alone.
5. Choose **Save and connect**. Watch the clock for **WiFi saved**. Reconnect your computer or mobile device to your usual network. Open **WiFi setup** once to read the clock’s IP address. The artwork library is at `http://CLOCK_IP/art`. Use a trusted network because local HTTP is unencrypted.

**Join failed** means the clock could not join the network and get an address. Check the Wi-Fi name, password and frequency. **Save failed** means the clock joined but could not store the settings. Check the [firmware configuration key](FLASH.md#prepare-the-computer). A failed setup leaves the saved configuration in place. A successful Wi-Fi test does not verify MQTT. Check for **MQTT ONLINE** separately.

## Automatic reconnection

After **WiFi saved**, the clock reconnects to your home network on every power-up. If the router is offline or the clock cannot get an IP address, it keeps retrying in the background. **Connecting** or **WiFi retry** on the status screen means the clock is still trying. Home Assistant reconnects automatically when the broker is available.

If the clock shows **Offline** after flashing, check that you used the same [configuration key](FLASH.md#prepare-the-computer). A new key or a factory reset requires setup again.

## Time

The ESP requests UTC from `time.cloudflare.com` over SNTP once an hour. Fresh Home Assistant timestamps take priority. The clock displays Central European time with daylight saving. The weather city does not change the time zone.

After an offline restart, use **Settings → Set time**. Turn the wheel to set the hour, press it, then do the same for the minute. Back cancels the edit. Automatic synchronization takes over when available.

## Change credentials or disconnect

Repeat setup and supply all credentials again to change Wi-Fi, replace the administrator password or switch brokers. To disconnect Home Assistant while keeping Wi-Fi and artwork, leave **Connect Home Assistant** unchecked and save.

## Factory reset

**This deletes all user data on the clock.** Keep copies of any uploaded [artwork packs](clock/ARTWORK.md) you want to restore. Open **Settings → Factory reset**. The selection starts on **Cancel**. Turn to **Erase all** and press the wheel. Keep power connected while the clock erases its data and restarts.

The clock starts offline with the default settings, no current time and no saved Wi-Fi, MQTT or administrator credentials. All uploaded faces, animations and audio are gone. Built-in artwork is visible again. The firmware, clock ID and setup password stay the same. The password depends on the board and its firmware configuration key.

The reset affects only the clock. Broker accounts, retained messages, Home Assistant devices and automations, and backups on the flashing computer remain. Repeat [network setup](#connect-the-clock) to reconnect.
