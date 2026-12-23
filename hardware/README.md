# Hardware

The assembled clock uses an ESP32-S3 DevKitC-1 N16R8 with 16 MB flash, a Waveshare P4 64 × 32 HUB75 panel with 1:16 scan, a MAX98357A amplifier, a 4 Ω mono speaker, a KY-040 wheel and three momentary buttons. The enclosure uses the two print sets below.

## Enclosure

- [Original parts](prints/stl/) include the split housing and bezel, chamber lid, wheel, encoder spacer, three caps and jack clamp.
- [Revision 9 retrofit](prints/retrofit-v9/) includes replacement caps, jack clamp, beam ring and front-loading encoder saddle. Print `replacements.stl` once **or** the six separate files. The combined plate already includes all six.

Keep the case, bezel, chamber lid and wheel. Use the revised caps, clamp and encoder mount in place of the original small parts. Print at 100% in the supplied orientation. The saddle fits into the beam ring with an M3 × 14 screw and standard M3 nut. The clamp reuses two M3 × 10 screws. Check the fit before tightening. The retrofit was designed for a 61.2 mm case with 2 mm walls. Verify clearance if using a different housing.

## Power and USB

See [power and speaker wiring](wiring/power.svg). Switch off the supply and unplug USB before changing connections. **Disconnect the external 5 V link to the ESP before connecting USB.** Keep ground common. Unplug USB before restoring the 5 V link. Power the matrix and amplifier directly from their supply. See [Espressif's board power options](https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32s3/esp-dev-kits-en-master-esp32s3.pdf#page=14).

## GPIO map

The [panel diagram](wiring/panel.svg) and [controls diagram](wiring/controls.svg) show the original assembly. The controls diagram labels the earlier demo actions. The table gives the current [firmware assignments](../software/device/src/hardware.rs).

| Connection | ESP32-S3 GPIO |
| --- | --- |
| HUB75 R1, G1, B1 | 4, 5, 6 |
| HUB75 R2, G2, B2 | 7, 8, 9 |
| HUB75 A, B, C, D | 10, 11, 12, 13 |
| HUB75 CLK, LAT, OE | 14, 15, 21 |
| MAX98357A BCLK, LRC / WS, DIN | 16, 17, 18 |
| KY-040 CLK, DT, SW | 42, 41, 40 |
| Buttons 1, 2, 3 (Previous, Back, Next) | 39, 47, 1 |

Leave the panel's E input disconnected. The driver needs a fifth address output, so GPIO2 is reserved and left unwired. GPIO48 is unused. The buttons and wheel switch are active low with internal pull-ups. The wheel runs on 3.3 V.
