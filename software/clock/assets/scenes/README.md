# Animation soundtracks

Turn the wheel to play these scenes in order. Push it to mute or unmute animation audio. The player resumes at the current point in the scene after a mute or an alarm.

Each file contains headerless mono G.711 μ-law audio at 12 kHz. One byte per sample keeps the loops small enough for the existing firmware partition. The [Rust player](../../src/sounds.rs) decodes and resamples directly from the embedded files.

| Scene | Soundtrack |
| --- | --- |
| Starship | Synthesized engine swell and radar pings |
| Crab | Marimba and harp calypso timed to the dance |
| Flowers | Garden birds and harp with a synthesized bee buzz that follows the bee across the panel |
| Winter | Glockenspiel and piano over [wind in trees](https://bigsoundbank.com/forest-wind-in-the-trees-s0904.html) |
| Dragon | Synthesized wing beats and a swell of fire |
| Cabin fire | [Crackling fireplace](https://bigsoundbank.com/fireplace-1-s0030.html) |
| Aquarium | [Water bubbles](https://bigsoundbank.com/water-bubbles-s0150.html) and rising tones |
| Train | [Passing steam locomotive](https://bigsoundbank.com/steam-locomotive-passage-s3009.html), [whistle](https://bigsoundbank.com/train-whistle-foley-2-s3316.html) and rhythmic wheel clatter |
| Matrix | Electronic pulses and falling tones |
| Lighthouse | [Waves and gulls](https://bigsoundbank.com/sea-waves-and-seagulls-s0267.html) with a [ship horn](https://bigsoundbank.com/horn-of-a-ship-1-s0261.html) |
| Fireworks | Rising whistles and [bursts](https://bigsoundbank.com/fireworks-s0831.html) timed to the launches |
| Hamburg | [Gulls and waves](https://bigsoundbank.com/sea-waves-and-seagulls-s0267.html), a pulsing engine and two [horn calls](https://bigsoundbank.com/horn-of-a-ship-1-s0261.html) during the ferry crossing |
| Neon drive | Synth bass, arpeggios and drums |
| Unicorn | Harp arpeggios and glockenspiel notes timed to the gallop |
| Thunderstorm | [Rain](https://bigsoundbank.com/summer-rain-on-terrace-s1019.html) with [thunder](https://bigsoundbank.com/thunder-4-s3115.html) after lightning |
| Fireflies | Glockenspiel, [night forest](https://bigsoundbank.com/forest-at-night-after-rain-s0555.html) and [insects](https://bigsoundbank.com/insect-song-s1052.html) |
| Frogs | Alternating [frog calls](https://bigsoundbank.com/one-frog-s0819.html) over a [pond chorus](https://bigsoundbank.com/frogs-1-s0997.html) |
| Eyes | A soft synthesized click as the eyelids close, once every 10 seconds |

The recordings linked in the table are by Joseph Sardin at BigSoundBank. The garden birds come from [Birds chirping in a garden](https://commons.wikimedia.org/wiki/File:Birds_chirping_in_a_garden.ogg) by Akum20. The original tunes use instrument samples from the [Versilian Community Sample Library](https://github.com/sgossner/VCSL/tree/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e). These source recordings are [CC0](https://creativecommons.org/publicdomain/zero/1.0/).
