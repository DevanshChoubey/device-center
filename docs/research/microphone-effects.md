# Microphone effects (G HUB's Blue VO!CE): a plan, nothing built

Written 2027-01-01. G HUB processes the microphone's sound on the computer: noise reduction, noise gate, equalizer,
compressor. Nothing of it is a command to the headset, so there is no device source to cite; it is a sound engine of
our own. `desktop/mic.rs` only mutes today.

## What it would take

| System | How | Cost |
|---|---|---|
| Linux | A PipeWire `filter-chain` in a process of our own, as `soundfix` does for playback, with a virtual source that programs then choose | The smallest: the host process and its start and stop exist (`desktop/soundfix/linux.rs`). Equalizer and gate are built-in filters; noise reduction needs an LV2 or LADSPA plugin that is not always installed (rnnoise) |
| Windows | A virtual audio device (a driver, signed) or an APO per endpoint | A driver is out of reach for this project; not planned |
| macOS | An audio server plug-in (a driver) | The same |

## Suggested steps, Linux only

1. A source of our own with a gate and a three-band equalizer, off by default, on the microphone page; the program that records must pick it.
2. Presets, kept like the sound presets.
3. Noise reduction only where the plugin is installed; say so where it is not.

## Open questions for the owner

Whether a Linux-only feature is wanted, and whether the program being told to pick another microphone is acceptable. The microphone is read only by PipeWire inside that chain: nothing is recorded, kept or sent.
