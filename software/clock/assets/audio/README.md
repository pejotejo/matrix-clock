# Ringtones

The simulator and board read the same four WAVs directly. A preview plays once. An alarm loops until dismissed. Audio stays in flash on the device. Each clip uses mono signed 16-bit little-endian PCM at 16 kHz with a standard 44-byte WAV header. The desktop player resamples to the output device rate.

| Clip | Length | Source and processing |
| --- | --- | --- |
| [Classic](classic.wav) | 6.8 s | [Mechanical alarm clock, ring #4](https://bigsoundbank.com/mechanical-alarm-clock-ring-4-s2660.html) by Joseph Sardin, BigSoundBank. A wind-up alarm slowed to two-thirds speed to soften its high metallic ring. |
| [Birds](birds.wav) | 12 s | [Birds chirping in a garden](https://commons.wikimedia.org/wiki/File:Birds_chirping_in_a_garden.ogg) by Akum20. Short high whistles from several parts of the recording over a quiet garden bed. Filtering reduces the lower rasp and steady background noise. |
| [Sunrise](sunrise.wav) | 13.45 s | An original piano waltz over broken concert harp chords. |
| [Chimes](chimes.wav) | 10.24 s | An original melody for glockenspiel and marimba with plucked harp accompaniment. |

The two tunes use acoustic instrument recordings from the [Versilian Community Sample Library](https://github.com/sgossner/VCSL/tree/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e). The source recordings for all four clips are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). The mixes roll off deep bass and sharp treble, use smooth gain changes to control peaks and fade to silence at both ends. Each WAV leaves at least 6 dB of peak headroom before the volume control. No network, external codec, or separate sound bank is required at runtime.

## Music demo

[Low Tide](low-tide.ulaw) is an original 19.2-second loop of piano, bass and brushed percussion. The piano uses the same CC0 sample library as Sunrise. Elbe Trio is a fictional artist name for the demo. The player decodes the same 12 kHz mono G.711 μ-law format used for [animation soundtracks](../scenes/README.md).
