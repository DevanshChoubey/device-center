# What the makers' apps do, and what ours does not

**Today nobody can uninstall a maker's app and miss nothing.** For headphones we are close on the everyday settings: noise control,
equalizer presets, battery, often touch controls. For mice and keyboards we change what is stored in the device: DPI, polling rate,
simple lights, what a button does.

**What is missing most is everything the maker's app does while it runs:** another profile for each program, macros, buttons that
open programs, gestures, lights that move together. A scene for each game, macros and opening programs are there since; gestures and lights that
move together are not.

**Three brands are hardly covered:** Corsair (almost everything is read only), Logitech office devices over Bluetooth or, on Linux, on a Unifying
receiver (no settings), and AirPods (noise control, and on some models conversational awareness, personalized volume, volume swipe and press settings).

**Most of what we have was never tried on the real device.** We have tried four models ourselves.
**Three things will always need the maker:** firmware updates, accounts, and hearing tests. The honest promise is: "you need the maker's app
only now and then, for the firmware or a hearing test, never on a normal day".

As of version 0.1.25, 2026-12-24. The tables of Logitech and Razer: 2026-12-28.

## How to read this

- **Daily use** is a guess by the writer: how many owners of such a device probably use it on a normal day. No numbers were found.
- **Ours** was looked up in the code. *yes*: on the models we support. *partly*: some models, or a part of it. *read only*: shown, not changed.
  *no*: not there. A "yes" does not mean that it was tried on hardware: only [devices.md](devices.md) says that, and there nearly every model is Untested.
- **Proof** is a file below `crates/`. `protocol/` stands for `dc-protocol/src/`, `api/` for `dc-api/src/`, `desktop/` for `dc-desktop/src/`,
  `app/` for `dc-app/src/`. For a "no" it is the list where it would have to be, or the list that forbids it.
- **Where** it lives: *device* (it stays when the app is closed), *app* (only while the maker's app runs), *cloud*. Where no source says it, it
  is our conclusion, marked `?`.
- **Sources** are the short names in brackets, listed [at the end](#sources). The makers' sites cannot be opened from here. All of them are
  **search extracts, not read**: a search tool gave a summary with quotes, not the page. "Not verified" means that no extract said it, and it is from memory.
- **In work** in other sessions, so not counted as gaps: popular mice, battery in the tray, "Keep music quality", sound presets of the WH-1000XM4,
  "Report that it works".

What was tried by us (`docs/devices.md`): WH-1000XM4 and Galaxy Buds Pro (Verified on Linux); battery, settings, profiles and lights of a Razer Basilisk V3 Pro; lights of a
MonsGeek M1 V5 TMR. A Logitech G502 X Lightspeed was seen by a user, reading only.

## Mice and keyboards

### Logitech G HUB

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI and up to 5 DPI steps [GH1] | high | yes, on mice with profiles in memory and on newer mice; `protocol/input/logitech/stored.rs`, `dialog.rs` | device | hardly tried; formats 6 to 8 are unknown |
| Polling rate | medium | yes, the same mice; `protocol/input/logitech/stored.rs` | device | hardly tried |
| Simple button changes: key, mouse button, media key [GH1] | high | partly: mice with profiles in memory; not left and right; `protocol/input/logitech/buttons.rs` | device | not left and right click; DPI, the profile and tilt can be chosen, too; hardly tried |
| Another profile for each game or program, by itself [GH1, GH3] | high | partly: a scene for each game; only what is not written to the device's memory each time; `api/scenes/game.rs`, `switch.rs` | app | the memory of a mouse wears with every change |
| Macros, text blocks, opening programs [GH1] | medium | yes. While the app runs, on every device whose keys can be changed: `desktop/typing.rs`, `api/actions/`, `docs/actions.md`. Stored in the mouse, since 2026-12-25: `protocol/input/logitech/macros.rs` | app; a simple macro also device | not tried with a real mouse; no mouse clicks in an action; endless repeat only in a macro of the mouse |
| G-Shift, a second set of buttons [GH3: only the name was seen] | medium | yes, on mice with profiles in memory; `protocol/input/logitech/buttons.rs` | device | not tried by us |
| Lua scripts [GH6] | low | no | app | left out on purpose, see below |
| Lights: effects per device, following the screen or the sound [GH2] | medium | partly: off, one colour, breathing, all colours, on devices without profiles in memory; following the sound (Linux), the screen (X11, Windows) or own colours where the device does not keep the change; keyboards only brightness; `protocol/input/logitech/dialog.rs`, `api/live_lights.rs` | device; screen and sound: app | newer lights (8071) cannot be read back |
| Headset: equalizer, lights | medium | partly: equalizer on the G933, G935 and PRO X 2, lights on the G733, G933 and G935; `protocol/headsets/guard/logitech.rs`, `pro_x_2.rs` | device | G HUB's list has the equalizer in the headset for no other model; there the app does it |
| Headset: sidetone, power-off time | low | yes: both on six models; `protocol/headsets/models.rs` | device | G HUB's side not verified |
| Microphone effects (Blue VO!CE): noise reduction, gate, equalizer [GH4] | medium | no; `desktop/mic.rs` only mutes | app | not built; a sound engine of its own |
| Store a profile in the mouse [GH5] | medium | partly: the profile in use is changed; no new one is made; `protocol/input/logitech/sector.rs` | device | writing the list of profiles is not allowed |
| Share profiles, take over others' [GH1, GH3] | low | no | cloud | network rule; export to a file would do |
| Firmware updates | low | no; `protocol/input/logitech/never.rs` | device, file from cloud | left out on purpose |

### Logitech Options+

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Works over Bluetooth and on the Unifying receiver (not verified, but widely known) | high | yes over Bluetooth Low Energy, on Linux and Windows; Unifying devices have no settings on Linux; `protocol/input/logitech/mod.rs`, [input-id-audit.md](input-id-audit.md) | device | on Linux what is typed can pass the same interface as the Unifying settings |
| What the buttons do, per program [LO1] | high | partly: actions while the app runs, also per program, Linux and Windows (feature 1B04); `api/input_devices/buttons.rs`, [input-id-audit.md](input-id-audit.md) | app | not tried with a real mouse; not on macOS; play, tracks and volume are not ready choices |
| Gestures: hold a button and move (not verified) | medium | partly: the same way, on buttons that report movement; `api/input_devices/buttons.rs` | app | the same |
| Smart Actions and the Actions Ring [LO1] | medium | partly: several actions one after another on a button; no ring | app | the ring needs a window at the pointer, which Wayland gives no program |
| Pointer speed (DPI) | medium | partly: on a Bolt or Lightspeed receiver; `protocol/input/logitech/dialog.rs` | device; may be lost when switched off | hardly tried |
| Wheel in steps or free, how fast a turn frees it, how strongly it holds | medium | yes; `protocol/input/logitech/office.rs` | device | not tried by us |
| Thumb wheel, scroll direction (not verified) | medium | yes; `protocol/input/logitech/office.rs` | device | the kernel sets the usual scroll direction again when the mouse connects |
| Crown of the Craft: smooth or in steps (not verified) | low | yes; `protocol/input/logitech/office/more.rs` | device | not tried by us; what it does in programs is not built |
| Keyboard: other F keys, Fn lock, light and its duration [LO1] | medium | partly: Fn lock, the light (`1982`, not its duration) and brightness of some G keyboards; `protocol/input/logitech/office.rs` | device; other keys: app | how long the light stays on, the computer the keys are for, and Caps Lock, Num Lock, Scroll Lock, Insert and the Windows key off are there since 2026-12-28; `protocol/input/logitech/office/more.rs`; not tried by us |
| How strongly the mouse shakes (MX Master 4, not verified) | low | yes; `protocol/input/logitech/office/more.rs` | device | not tried by us |
| Easy-Switch: choose the computer [LO1] | high, by the key on the device; low in the app | yes, to a computer that the device knows, after a question ([try-it.md](try-it.md)) | device | not tried by us |
| Flow: one mouse for several computers, with the clipboard [LO1] | low | no | app, over the home network | network rule |
| Copy of the settings in the cloud [LO1, LO2] | low | no | cloud | rule: no accounts; export to a file would do |
| Battery and its warning | high | yes, for all listed devices, and on Linux also those of the system; `api/alerts.rs`, `desktop/power.rs` | device | |

### Razer Synapse and Chroma

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, steps, polling rate, sleep time | high | yes, many models; `protocol/input/razer/has.rs` | device | tried by us on one model |
| Profiles in the mouse [RZ1] | medium | partly: choosing one on the Basilisk V3, V3 Pro and V3 Pro 35K, and on the Huntsman V2, Huntsman V2 Analog and BlackWidow V3 Pro; `protocol/input/razer/settings.rs` | device | one source or none for the other models |
| Another profile for each game (Linked Games) [RZ4]; Synapse 4 is said not to do it for browsers [RZ5] | high | partly: a scene for each game; `api/scenes/game.rs`, `switch.rs` | app | only what is not written to the device's memory each time |
| Simple button changes | high | yes on 83 mouse and 15 keyboard ids; `protocol/input/razer/buttons.rs` | device | not tried by us; DeathAdder V4 Pro and Naga Trinity do not use a change |
| Hypershift, a second set of buttons [RZ1] | medium | yes, on most mice whose buttons can be changed, not on most Vipers and the Naga Trinity; the keys with Fn of two keyboards; `protocol/input/razer/buttons/tables.rs`, `keyboards.rs` | device | one Viper answered with the wrong layer |
| Macros, recorded [RZ3] | medium | yes. While the app runs, keys only: `docs/actions.md`. Stored in the mouse, since 2026-12-25: `protocol/input/razer/buttons/macros.rs` | app, some in the device | not tried with a real mouse; no mouse moves; not stored in keyboards |
| Lights: off, one colour, breathing, all colours, wave, light when pressed | high | yes; the last two on 42 keyboard ids, with two colours and the wave both ways; stars, a ring around a pressed key and speeds on the Huntsman V2, V2 Analog and V3 Pro family and the BlackWidow V3 Pro; `protocol/input/razer/lighting.rs`, `has.rs` | device | on mice the sources have two commands for the last two |
| Rotation of the sensor, dynamic sensitivity (not verified) | low | Viper V3 Pro and V4 Pro; `protocol/input/razer/plain.rs` | device | not tried by us |
| How the wheel turns in fine steps; lamps of the receiver; small screen (not verified) | low | Naga V3 Pro; Viper V4 Pro; brightness on the BlackWidow V4 Pro 75%; `protocol/input/razer/plain.rs` | device | not tried by us; one source or none for other models |
| Chroma Studio: own effects, for each key [RZ6] | medium | no; `dc-core/src/input.rs` has one light for each zone | app | not built |
| Chroma with games, sound, the screen, Hue lamps [RZ6, RZ7] | medium | partly: one colour that follows the sound (Linux) or the screen (X11, Windows) on the Basilisk V3, V3 Pro and V3 Pro 35K; `api/live_lights.rs` | app | not tried; games talk to Razer's own program |
| Lift-off distance, calibration to a mat [RZ2, RZ3] | low | no; `protocol/input/razer/lists.rs` (never sent: calibration `0B 02`, `04`, `05`, `08`, `09`, `0C`, `0D`, and the distance `0B 0B`) | device | the distance waits for the owner; the sources do not agree on its bytes ([input-id-audit.md](input-id-audit.md)) |
| Rapid Trigger, press depth, Snap Tap [RZ8]: stored in the Huntsman V3 Pro, elsewhere Synapse must run | medium, for players | partly: Huntsman V3 Pro family, one key or several, one pair, rapid trigger all the way, until it is unplugged. A click keeps them in the profile in use, but not rapid trigger all the way. Huntsman V2 Analog and Mini Analog: press depth, the same way; `protocol/input/razer/hall.rs` | device or app | never tried by us |
| Headset sound: THX Spatial, equalizer [RZ9] | medium | partly: the stored presets of some models, and the ten bands of the BlackShark V3 X; `protocol/headsets/models.rs` | app, equalizer partly device `?` | not built |
| Settings follow the account; can also be used as a guest [RZ10] | low | no | cloud | rule: no accounts |

Synapse for Mac needs an Apple Silicon Mac and knows few devices; Synapse Web is for Windows 11 [RZ10, RZ11]. No version for Linux turned up in the
search. So on Linux and Macs we compete with little.

### SteelSeries GG

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, polling rate, sleep | high | partly: Aerox 9, Rival Pro, Rival 3 Wireless, Rival 3 Gen 2, Prime Mini (polling rate), Aerox 3 Gen 2 and a few more; `protocol/input/steelseries/models.rs` | device | Aerox 3 and 5, with a cable and without, Prime Wireless and Rival 3 cannot be asked what is set, so theirs can only be sent. Rival 5: the polling rate is read, the DPI sent; on Windows only |
| Buttons and key bindings [SS1] | high | partly: Aerox 9, Rival Pro, Rival 3 Gen 2, Aerox 3 Gen 2; `protocol/input/steelseries/buttons.rs` | device | the same |
| Macros [SS1, SS3] | medium | no | app `?` | not built |
| Another set of settings for each program [SS3] | medium | no | app | not built |
| Lights, on all devices together (PrismSync) [SS2] | medium | partly: one colour or off on the devices of all makers (`api/one_colour`), but these have only brightness here, on two models and one colour, sent and never confirmed, on the Apex Pro, Apex Pro TKL and Apex Pro Gen 3; `protocol/input/steelseries/settings.rs` | app, the last colours in the device `?` | colours cannot be read back |
| Lights that follow a game (GameSense) [SS2] | low | no | app | not built |
| Keyboard: Rapid Trigger, press depth, Protection Mode, Rapid Tap, ready sets for games [SS4] | high on these keyboards | partly: press depth, Rapid Trigger, a second press and Protection Mode on the Apex Pro Gen 3, Apex Pro and Apex Pro TKL, until unplugged, and three ready sets of our own (`api/input_devices/ready.rs`), not those of GG, whose numbers no source has for these models; `protocol/input/steelseries/analog.rs` | device | Rapid Tap needs a command that is never sent to this family; the TKL (2023) and TKL Gen 3 take depths only for all keys at once, Fn among them, which is never written to |
| Text and pictures on the small screen [SS4] | low | [temporary PNGs](input-id-audit.md#temporary-pictures-on-two-apex-screens) on the wired Apex Pro TKL (2023) and Apex Pro Gen 3 with USB version 0416 | device and app | stays on for up to 30 seconds before a release request. No confirmation, saved image or text editor |
| Sonar: equalizer, mixer of five channels, balance of game and chat [SS1] | high for headsets | partly: sound correction from a file, on Linux only, for Bluetooth headphones; `desktop/soundfix.rs` | app | not built; a virtual sound card on Windows |
| Headset: sidetone, power-off time, microphone level, equalizer in the headset, lights, Bluetooth | medium | partly: Nova 7 and 7P (newer firmware), Nova 5, Nova 3, Nova Pro Wireless, Nova Elite and Nova Pro Omni (also their bases), GameBuds, Arctis Pro Wireless, Arctis 9; `protocol/headsets/nova_offers.rs` | device | the other models give no answer after a change |
| GameBuds and GameBuds X buttons | medium | single and double presses on either earbud, verified against the whole table after each change | device | the dongle and Bluetooth share an action. Calls, holds and triple presses stay as read. See [evidence](headset-id-audit.md) |
| Moments: record games [SS1] | medium | no | app | left out on purpose |
| Copy in the cloud (CloudSync; from an old page) [SS5] | low | no | cloud | rule |

### Corsair iCUE

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, polling rate, brightness | high | read only on wireless devices; DPI steps, stage colours and angle snapping changed on two older cabled mice, angle snapping on the Scimitar RGB Elite; `protocol/input/corsair/mod.rs`, `nxp/mod.rs` | device or app | the device takes changes only in "software mode", and then stops doing what it has stored |
| Key assignments, macros, opening programs [CO1] | high | no; `protocol/input/corsair/never.rs` | app, partly device | the same |
| Profiles for games and programs [CO1] | high | no | app | not built |
| Lights: Murals from a picture, a film, sound or the screen [CO1] | high | no; `protocol/input/corsair/never.rs` | app; simple ones in the device | needs software mode |
| Settings stored in the device [CO1] | medium | no; `protocol/input/corsair/never.rs` | device | opened only in software mode |
| Export and import of profiles, also in part [CO2] | medium | no | app | not built |
| FlashTap, Rapid Trigger, press depth | medium | no | device `?` | OpenLinkHub alone has them for the K70 PRO TKL, K70 MAX and Vanguard Pro 96, and only in software mode, which is never sent |
| Fans, pumps, temperatures, the dashboard [CO1] | high for PC builders | no | app | another kind of device: left out |
| Headset: battery, equalizer (the equalizer: not verified) | medium | partly: battery of the Void Elite, Void v2, Virtuoso XT, SE and MAX, HS80 RGB and MAX. The Virtuoso XT receiver also offers stored sidetone gain, power-off timer and light brightness; the SE and HS80 RGB the timer; the Virtuoso MAX, HS80 MAX and Void v2 the sidetone and timer | headset | These changes need a short visit in software mode, allowed for these receivers alone. Void Elite sidetone sources disagree |

### Wootility (magnetic keys)

By cable, on keyboards with the newer firmware, 2.10 or later; `docs/input-id-audit.md`, "Magnetic keys of Wooting".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Press depth, rapid trigger and its two distances, for single keys | high | yes, one key or several at once; `protocol/input/wooting/change.rs` | device | never tried by us |
| The same for all keys at once by one number | high | no: read, and all keys can be changed one by one | device | not built |
| Snap Tap and the other pairs, Rappy Snappy, toggle | medium | yes, but not "Both" and "both on bottom out"; `protocol/input/wooting/change.rs` | device | never tried by us |
| DKS, up to four keys at four points | medium | Wired 60HE+ on 2.13.0, 2.14.1 and 2.14.2 only. The app and `dcx` use `protocol/input/wooting/deep.rs` | device | The unit for a custom second point is unknown. Device Center has not been tested on hardware |
| Mod-tap | medium | yes, a tap key next to the key's own; `protocol/input/wooting/change.rs` | device | nobody is known to have tried it; times are not offered, their unit is unknown |
| Lights | high | the colour of each key and the brightness; `protocol/input/wooting` | device | nobody is known to have tried it; effects not, the sources differ |
| What the keys do, profiles, game controller | high | no: what the keys do is only shown | device | on the never-sent list (`114`, `17`) |
| Live depth of the keys | low | no; `protocol/input/wooting/mod.rs` | device | on the never-sent list: it says what is typed |
| The One, Two and first 60HE (older firmware) | medium | no | device | another protocol |

### MCHOSE M HUB (magnetic keys)

By cable, on the Ace 68 II, Air II, Air III, V2 III and the Mix 87 III; `docs/input-id-audit.md`, "Magnetic keys of MCHOSE".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Press depth, rapid trigger and its two distances | high | yes, one key or several at once; `protocol/input/mchose_he/change.rs` | device | never tried by us |
| Snap Tap, tap and hold, toggle | medium | yes; `protocol/input/mchose_he/change.rs` | device | tried by others on two of the five models, never by us |
| Rapid snap, DKS | medium | no: shown as "other" and left alone | device | the source does not say for certain what they do |
| Dead zones at the top and at the bottom | low | yes, up to 0.5 mm; the top for one key at a time; `protocol/input/mchose_he/values.rs` | device | never tried by us |
| Steps of 0.001 mm | low | no; `protocol/input/mchose_he/values.rs` | device | they stop the keys of one model |
| What the keys do, profile in use | high | yes; `protocol/input/mchose_he/change.rs` | device | tried by others on two models and one model, never by us |
| Lights, polling rate, macros | high | no; `protocol/input/mchose_he/mod.rs` | device | lights and polling rate are in the block `06`, which also holds a debug mode |
| Calibration, live depth, reset, firmware | low | no; `protocol/input/mchose_he/mod.rs` | device | on the never-sent list |

### Keychron Launcher (magnetic keys)

By cable on version 4, plus the five Q1 HE 8K variants on version 5 for travel settings only.
See [Magnetic keys of Keychron and Lemokey](input-id-audit.md#magnetic-keys-of-keychron-and-lemokey).

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Press depth, rapid trigger and its two distances | high | yes, one key or several at once; `protocol/input/via/he.rs` | device | never tried by us |
| Q1 HE 8K profile default and per-key depth, rapid trigger and distances | high | individual keys or a selection, with separate restoration of the default and each key's inherited fields. See `protocol/input/via/he/fine.rs` | device | ordinary magnetic keys in the active profile only. No hardware test by us |
| Snap Tap and the other pairs, toggle | medium | yes, but for the kind with which both count all the way down; `protocol/input/via/he/change.rs` | device | never tried by us |
| DKS ("By depth"): two points, up to four keys | medium | yes, but for the action "press again", and for points of the way up of their own: such a key is shown as "other" and left alone; `protocol/input/via/he/several.rs` | device | never tried by us |
| Game controller | low to medium | no: shown as "other" and left alone | device | not built |
| Calibration, resets, live depth, kind of switch | low | no; `protocol/input/via/never.rs` | device | on the never-sent list |

### MonsGeek and Akko driver

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Changing keys [AK1] | high | yes on more than 150 models, by cable, where the keyboard's own map agrees with ours; `protocol/input/rongyuan/keymap.rs` | device | never tried by us; the Fn layer is not changed |
| Light effects, brightness, speed, colour [AK1] | high | yes on nearly all of 234 boards (169 names), a free colour on 32; `protocol/input/rongyuan/boards.rs` | device | which byte means "one colour" differs per board |
| A colour for each key [AK1] | medium | no; `protocol/input/rongyuan/never.rs` | device | on the never-sent list |
| Lights that follow sound [AK3: named there as missing on Mac] | low | no; `protocol/input/rongyuan/never.rs` | app | not built |
| Press depth [AK1] | high on magnetic keyboards | yes on about 120 models, one key or several at once; `protocol/input/rongyuan/magnetic.rs` | device | never tried by us |
| Rapid Trigger on and off, and how fine [AK1, AK2] | high on magnetic keyboards | yes, with both distances, one key or several at once; `app/screens/input/depth.rs` | device | never tried by us |
| Dead zones [AK1, AK2] | medium | the one at the bottom, one key or several at once; `protocol/input/rongyuan/magnetic.rs` | device | never tried by us, and nobody is known to have; the one at the top only after "Try it", one key at a time |
| Release point [AK1, AK2] | medium | only after "Try it", one key at a time; `protocol/input/rongyuan/keymap/trial.rs` | device | the sources disagree on whether it counts from the top or from the bottom |
| SOCD (Snap Key), mod-tap, toggle keys [AK1, AK2] | medium | yes on 2949, 2307, 4211 and 2268; the first two can be tried on the others; `protocol/input/rongyuan/keymap/jobs.rs` | device | never tried by us; nobody confirmed by hand what they do |
| DKS ("By depth") [AK1, AK2] | medium | partly: the MonsGeek M1 V5 TMR (2949) and the Attack Shark X65HE (2268), up to three keys besides its own; `protocol/input/rongyuan/keymap/deep.rs` | device | never tried by us; on the others the sources differ on its second point (`docs/research/input/remapping.md`) |
| Macros [AK1] | medium | no; `protocol/input/rongyuan/never.rs` | device | would overwrite stored ones; needs a copy first |
| Profiles, debounce, sleep | medium | yes, sleep on newer boards only; `protocol/input/rongyuan/settings.rs` | device | the older boards' sleep command erases pictures on others |
| Polling rate | medium | mice yes; keyboards read only; `protocol/input/rongyuan/mouse.rs` | device | one model stores it and does not use it |
| Mouse buttons (Attack Shark, AJAZZ) | high | no; `protocol/input/rongyuan/never.rs` | device | the same command writes the model number elsewhere: the owner decides |
| Pictures for the small screen (not verified) | low | no; `protocol/input/rongyuan/never.rs` | device | can leave the screen without firmware |
| Firmware updates [AK3] | low | no; `protocol/input/rongyuan/never.rs` | device, file from cloud | left out on purpose |

### ATK HUB (ATK, VXE and VGN)

By cable or receiver on Windows, and on Linux with the helper program of the `.deb`; on macOS only the VXE R1 NK by its cable. Sources: `docs/input-id-audit.md`, "ATK, VXE and VGN".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI stages | high | yes, but for PAW3311 and PAW3315 in the first protocol; `protocol/input/atk/dpi.rs` | device | the sources disagree on those two; not tried by us |
| Polling rate, debounce, sleep, straight lines | high | yes; `protocol/input/atk/settings.rs` | device | not tried by us |
| Lift-off | medium | yes, two or three heights or 0.7 to 1.7 mm; `protocol/input/atk/settings/view.rs` | device | the sources disagree on the PAW3395 Ultra |
| Buttons and keys on them | high | yes, not left and right; `protocol/input/atk/buttons.rs` | device | media keys of the second protocol have one source |
| Light that shows the DPI stage, and its colours | medium | yes in the first protocol; `protocol/input/atk/settings/view.rs` | device | the second protocol's is not certain |
| Motion Sync, ripple control | medium | yes; `protocol/input/atk/settings/view.rs` | device | not tried by us |
| Rotation, performance mode, long range | medium | yes in the first protocol, each where the app has it; `protocol/input/atk/settings/view.rs` | device | not tried by us; the second protocol has no rotation, and one source for the mode |
| Keep current profile settings after power-off | medium | on A9 Ultimate, MAD R+ and VXE R1 Pro on documented links; `protocol/input/atk/keep.rs` | device | original profile read back; verify persistence after power-off |
| Manual profile selection, macros | medium | no; `protocol/input/atk/mod.rs` | device | not built |
| Pairing, firmware, factory reset | low | no; `protocol/input/atk/mod.rs`, `NEVER_SENT` | device, file from cloud | left out on purpose |

### M HUB (MCHOSE mice)

By cable or receiver on Windows and macOS; on Linux most with the helper program of the `.deb`, some without it, and not the A7e. Sources: `docs/input-id-audit.md`, "MCHOSE".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI stages | high | yes on most; `protocol/input/mchose/settings.rs` | device | V3 mice only with the cable; not tried by us |
| Polling rate, debounce, sleep, straight lines | high | yes; `protocol/input/mchose/settings.rs` | device | G3 V2 only with the cable; not tried by us |
| Lift-off | medium | partly; `protocol/input/mchose/models.rs` | device | the sources disagree on several models |
| Buttons and keys on them | high | partly: L7, A7, A7 V2, K7 Ultra and A5 V3, not left and right; `protocol/input/mchose/buttons.rs` | device | on the G3 V2 and V3 one command writes the left and right button too |
| Motion sync, ripple control | medium | yes, not on the G3 V2 and the first A5; `protocol/input/mchose/settings.rs` | device | not tried by us |
| Rotation, performance mode | medium | yes, not on the G3 V2 and the first A5; `protocol/input/mchose/settings.rs` | device | not tried by us |
| Profiles, macros | medium | no; `protocol/input/mchose/mod.rs` | device | not built |
| Lights of the charging dock | low | no | device | the dock is a device of its own |
| Pairing, firmware, factory reset | low | no; `protocol/input/mchose/mod.rs`, `NEVER_SENT` | device, file from cloud | left out on purpose |

### Armoury Crate and Gear Link (ASUS ROG and TUF mice)

By cable or receiver, on Linux, Windows and macOS. Sources: `docs/input-id-audit.md`, "ASUS ROG and TUF".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI stages | high | yes on 21 models; `protocol/input/asus/values.rs` | device | on 9 the sources count the steps differently; not tried by us |
| Choosing the stage in use | medium | on 5 models; `protocol/input/asus/models.rs` | device | one source for the others |
| Polling rate, straight lines | high | yes on 32 and 30 models; `protocol/input/asus/values.rs` | device | the Pugio: the sources disagree |
| Debounce | medium | yes on 23 models; `protocol/input/asus/values.rs` | device | the newest have none in ASUS' app |
| Sleep, with the low battery warning as it was | high | on 5 models; `protocol/input/asus/values.rs` | device | one source for the others |
| Lift-off | medium | no; `protocol/input/asus/mod.rs`, `NEVER_SENT` | device | the command that sets it also calibrates (`setCalibration` in ASUS Gear Link) |
| Choosing or calibrating a surface | low | no; `protocol/input/asus/mod.rs`, `NEVER_SENT` | device | calibration is left out on purpose |
| Lights: steady, breathing, all colours, reacting, brightness | medium | yes on 28 models; `protocol/input/asus/values.rs` | device | rainbow and comet belong to all zones together and have no row |
| Profile in use | medium | yes on 22 models; `protocol/input/asus/values.rs` | device | on some the sources disagree how many there are |
| Buttons and keys on them | high | yes on 17 mice, not the left and right button; `protocol/input/asus/buttons.rs` | device | tried by others on two of them; no media keys, double click or rapid fire; other models have one source or another layout |
| Angle tuning, acceleration, zone mode, motion sync | low | no | device | no row, or one source |
| Pairing, firmware, factory reset | low | no; `protocol/input/asus/mod.rs`, `NEVER_SENT` | device, file from cloud | left out on purpose |

### Rapoo web driver and A HUB (Rapoo mice)

By cable or receiver, on Windows and Linux. Sources: `docs/input-id-audit.md`, "Rapoo".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery, and whether it charges | high | yes on 89 models; `protocol/input/rapoo/battery.rs` | device | macOS hands the keys of the buttons over with it |
| DPI stages, and which one is used | high | yes on 87 models, in steps of 50; `protocol/input/rapoo/settings.rs` | device | the number of stages stays; the finer steps of the newer sensors are not offered |
| Polling rate | high | yes on 87 models, on 15 of them by receiver only; `protocol/input/rapoo/settings.rs` | device | by their cable the sources disagree |
| Motion sync, sleep | medium | yes on 87 models; `protocol/input/rapoo/settings.rs` | device | not tried by us |
| Lift-off | medium | yes on 64 models; `protocol/input/rapoo/models.rs` | device | the sources disagree on the PAW3398 |
| Straight lines, ripple control, debounce | medium | no; `docs/input-id-audit.md` | device | the sources disagree on what the numbers mean |
| Key scan rate, sensor mode, angle, glass mode, radio | medium | no | device | no row in the app |
| Buttons, macros, profiles and their names | high | buttons on 61 mice, not the left and right one; `protocol/input/rapoo/buttons.rs` | device | tried by others on the VT7 MAX only; macros, media keys, the wheel and profiles not built; on the Realtek mice nobody says which profile the buttons belong to |
| Pairing, firmware, factory reset | low | no; `protocol/input/rapoo/mod.rs`, `NEVER_SENT` | device, file from cloud | left out on purpose |

### Lamzu Aurora, WL MOUSE HUB and Pulsar Fusion (Lamzu, WLmouse and Pulsar mice)

By cable or receiver. The newer mice of Lamzu and all of WLmouse on Linux, Windows and macOS; the first ones of Lamzu and Pulsar on Windows and Linux. Sources: `docs/input-id-audit.md`, "Lamzu and WLmouse" and "First Lamzu mice, and Pulsar".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery, and whether it charges | high | yes; `protocol/input/lamzu/battery.rs`, `protocol/input/atk/battery.rs` | device | of the first ones macOS hands the keys over with it |
| DPI stages, and which one is used | high | yes; `protocol/input/lamzu/values.rs`, `protocol/input/atk/settings.rs` | device | on Pulsar the stage in use only by the button |
| Polling rate, lift-off, debounce, sleep | high | yes; the same files | device | not tried by us |
| Straight lines, motion sync, ripple control | medium | yes; the same files | device | not tried by us |
| Profile in use | medium | yes; `protocol/input/lamzu/values.rs`, `protocol/input/atk/settings.rs` | device | not tried |
| Angle, glass mode, frame rate, performance mode, light of the receiver | low | no | device | no row in the app |
| Buttons, macros | high | buttons on 40 Lamzu and WLmouse mice, the first Atlantis and 21 Pulsar, not the left and right one; `protocol/input/lamzu/buttons.rs`, `protocol/input/atk/buttons.rs` | device | tried by others on the Thorn V2 and the Xlite V3 only; macros not built |
| Pairing, firmware, factory reset | low | no; `protocol/input/lamzu/mod.rs`, `protocol/input/atk/mod.rs`, `NEVER_SENT` | device, file from cloud | left out on purpose |

### NinjaForce and Glorious CORE (Ninjutso and Glorious mice)

By cable or receiver. Ninjutso on Windows and Linux, Glorious on Linux, Windows and macOS. Sources: `docs/input-id-audit.md`, "Ninjutso" and "Glorious".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery, and whether it charges | high | yes on 3 Ninjutso and 13 Glorious models; `protocol/input/ninjutso/battery.rs`, `protocol/input/glorious/battery.rs`, `protocol/input/lamzu/battery.rs` | device | not tried by us |
| DPI stages | high | yes on the TEN, the Sora V3 and 2 Glorious models; `protocol/input/ninjutso/settings.rs`, `protocol/input/glorious/settings.rs` | device | the number of stages stays; on Glorious the stage in use only by the button |
| Polling rate | high | yes on the same; the same files | device | the older Glorious mice can not be asked what they have; the settings of the TEN AIR are only shown, from one source |
| Lift-off, sleep | medium | lift-off on the TEN, sleep on the Sora V3, both on 2 Glorious models; the same files | device | the sources name the heights of the Sora V3 differently; one source for the sleep of the TEN |
| Motion sync | medium | yes on the TEN and 2 Glorious models; the same files | device | one source for the Sora V3 |
| Debounce, light, receiver light, angle, system mode | medium | no | device | no row in the app that fits |
| Buttons, macros | high | buttons on the Glorious Model O 3 and D 3, not the left and right one; `protocol/input/glorious/buttons.rs` | device | tried by others on the O 3 only; Ninjutso has one source; macros not built |
| Pairing, firmware, factory reset | low | no; `NEVER_SENT` in both `mod.rs` | device, file from cloud | left out on purpose |

### Redragon's app and AULA HUB (Redragon and AULA mice)

By cable or receiver, on Windows and Linux. Sources: `docs/input-id-audit.md`, "Redragon" and "AULA".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery | high | on the M933-ULT with charging, on the AULA V9 and X9 series without; `protocol/input/atk/battery.rs`, `protocol/input/aula/mod.rs` | device | the sources know no sign for charging |
| DPI, polling rate, lift-off, debounce, sleep, straight lines, motion sync, ripple control | high | on the M933-ULT; `protocol/input/atk/settings.rs` | device | on the AULA V9 and X9 series all but ripple control (`protocol/input/aula/settings.rs`); nobody is known to have tried it |
| Buttons, macros, light | high | buttons on the AULA V9 and X9 series by cable, not the left and right one; `protocol/input/aula/buttons.rs` | device | nobody is known to have tried it; the M933-ULT has one source; macros and light not built |
| Pairing, firmware, factory reset | low | no; the same lists | device, file from cloud | left out on purpose |

### VIA

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Changing keys on every layer [VI1] | high | yes, versions 9 to 13; `protocol/input/via/keymap.rs` | device | never tried by us; on Linux the person must write an access rule first |
| Layer keys, and tap and hold | high | yes, from version 11 and on Vial, always with a way back; `dc-core/src/layers.rs`, `protocol/input/via/keycode.rs` | device | never tried by us |
| Keys for the next key only (one-shot layer and modifiers) | medium | yes, from version 11 and on Vial; `protocol/input/via/keycode.rs` | device | never tried by us |
| Other QMK keys as a new action (to a layer for good, macros) | medium | no: shown only; `dc-core/src/input_keys.rs` | device | not built |
| Macros [VI1] | medium | no; `protocol/input/via/never.rs` | device | reading them can show passwords |
| Lights: backlight and underglow [VI1] | medium | partly: from version 11, not the underglow; `protocol/input/via/light.rs` | device | "not verified" on our never-sent list although two sources agree: the owner decides |
| Layout options [VI1] | low | read only; `protocol/input/via/never.rs` | device | no second source |
| Knobs [VI2] | medium, where there is one | no; `protocol/input/via/never.rs` | device | one source |
| Save to a file and load [VI1] | medium | partly: a copy kept by itself, put back on the same keyboard; `api/input_devices/backups.rs` | file | no export |
| Key tester [VI3] | low | no | app | our promise not to read what is typed |

### Keychron Launcher (Keychron and Lemokey keyboards, any switches)

By cable, on Linux with a rule that the app shows. Which keyboard has what is in the firmware that Keychron published (`protocol/input/via/more.txt`), and the keyboard must say it, too. Sources: `docs/input-id-audit.md`, "What Keychron keyboards have beside VIA".

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Polling rate | medium | yes, on 14 ids (the 8K models); `protocol/input/via/keychron.rs` | device | never tried by us |
| Debounce | medium | yes, 0 to 50 ms, on 258 ids; the same file | device | its kind stays as it is: no row for it |
| Sleep on battery | medium | yes, 1 minute to 4 hours, on 196 ids; the same file | device | the time until the light goes out stays as it is: no row for it |
| Pairs of keys of which one counts (Snap Click) | medium | yes, by letter, where the firmware has it and we know the keys (86 ids); `protocol/input/via/letters.rs` | device | never tried by us |
| Colour for each key | medium | yes, where the firmware has it and we know the keys; `protocol/input/via/colours.rs` | device | never tried by us |
| Zones with an effect each | low | no | device | not built |
| All keys at once (N-key rollover) | low | no | device | the firmware refuses the change on every keyboard: `keychron_common.mk` line 1 sets `APDAPTIVE_NKRO_ENABLE` for all, and all keys always count |
| Factory reset, firmware | low | no; `protocol/input/via/never.rs` | device, file from cloud | left out on purpose |

### Game controllers (Xbox Accessories, PlayStation Accessories, 8BitDo Ultimate Software, GameSir Connect, Flydigi Space Station)

We read the battery and nothing else ([controller-id-audit.md](controller-id-audit.md)). Button assignment, stick and trigger curves, vibration, lights, profiles and
firmware need the maker's app. Untested.

## Headphones

Two things hold for all of them. The makers' apps are mostly phone apps, so on a computer we often compete with nothing: Sony says that it has no
app for computers [SO3]. And a person with a phone keeps the maker's app there anyway.

"In all" below means: battery, connect and disconnect, low-battery warning, firmware version where it is reported.

### Sony Sound Connect

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient Sound and its level | high | yes; `api/noise.rs` | device | 26 of 27 models never tried by us |
| Equalizer presets, own bands [SO1] | high | yes; ten bands on the WH-1000XM6, WF-1000XM6, WH-1000XM4C and LinkBuds Clip, their presets on all but the WH-1000XM4C; `api/sony.rs`, `protocol/sony/v2/ten_band.rs` | device | XM4 presets in work |
| Speak-to-Chat [SO1] | medium | yes; `api/sony.rs` | device | hardly tried on newer models |
| DSEE [SO1] | low, set once | yes; `api/sony.rs` | device | the same |
| Two devices at once: on and off, choose, forget [SO1] | high | read only: the list; `protocol/sony/guard/lists.rs` | device | on the never-sent list, as the change can cut our own link |
| Adaptive Sound Control: by what you do and where you are [SO1] | medium | no | app | needs a phone's sensors and place; noise control by program would be our form |
| Quick Access and touch functions [SO1] | medium | partly: the functions that the earbuds themselves list for each side, and the noise control cycle; `api/touch.rs` | device; the music service on the phone | no service can be chosen |
| Pause when taken off, power-off time, voice messages | medium | yes; the timer is read only on two models, voice messages on eleven of the newer ones; `api/sony.rs` | device | one source for that timer |
| 360 Reality Audio, head tracking, listening mode [SO1] | low | no | device and cloud | not built; needs an ear photo for its best form (not verified) |
| Head gestures, touch panel on and off, own voice in calls, battery care, background music, cinema, voice boost, adaptive volume | medium | yes, on newer models that list them; `protocol/sony/listed.rs` | device | not tried by us |
| Find Your Equalizer, Safe Listening [SO1, SO2] | low | no | app | not built; hearing data |
| Sound quality or stable link (not verified) | medium | partly: the codec is chosen on Linux; `desktop/codec.rs` | device | Windows and macOS let no app choose |
| Firmware updates | low | no; `protocol/sony/guard/lists.rs` | cloud | left out; the WF-C700N needs one before we can help it |

### Samsung Galaxy Buds (Galaxy Wearable)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient, Adaptive [SA1] | high | yes; Adaptive on Buds3 Pro, Buds4, Buds4 Pro; `protocol/galaxy/messages/noise.rs` | device | one model tried |
| Equalizer [SA4] | high | yes, presets, on every model but two, and an own curve; `protocol/galaxy/messages/send_gate.rs`, `more.rs` | device | one source for the Buds3 FE; the own curve on the Buds3 Pro, Buds4, Buds4 Pro and T1, on no real one yet |
| Touch controls [SA4] | medium | yes: touch and hold on every model, each gesture on all but the Buds3 and Buds3 FE; `protocol/galaxy/messages/more.rs` | device | no reading of the app for those two |
| Voice Detect [SA1] | medium | yes where the model has it, not on the Buds3 FE; `api/galaxy_snapshot.rs` | device | hardly tried |
| Siren Detect, Adaptive Equalizer [SA1] | medium | siren yes, on the models that have it; adaptive equalizer as "fit the sound to your ears" on the Buds4 family; `protocol/galaxy/messages/more.rs` | device | on no real one yet; the Buds3 Pro's plays sounds in the ear |
| Pause when taken out, calls when worn, voice boost, even volume, adaptive volume, conversation boost, clearer calls | medium | yes, each where the model's own app has it; `protocol/galaxy/messages/more.rs` | device | mostly on no real one yet |
| 360 Audio [SA6] | medium | no; `api/galaxy_snapshot.rs` | phone | needs the phone's part |
| Fit test [SA2] | low | no | device and app | not built |
| Ring the earbuds; map [SA3] | low | partly: ring on five models; `api/session/galaxy/find.rs` | device; map: cloud | the start that is known also rings earbuds in the ear |
| Gaming mode (low latency) | low | yes on ten models; `api/galaxy_snapshot.rs` | device | one source for the others |
| Change over to the device that plays; translation [SA6: translation] | medium | no | cloud and phone | Samsung account |

Samsung has a small Windows app with battery, noise control, equalizer and touch [SA4, SA5]. Which models it takes today is not verified.

### Apple AirPods and Beats (settings of iPhone and Mac)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery | high | yes, on Linux; of 11 Beats on Windows and macOS too; `protocol/airpods/messages.rs`, `protocol/earbuds/beats.rs` | device | AirPods: no such link (L2CAP) on Windows; on macOS built, once chosen, never tried |
| Noise cancelling, Transparency, Off [AP1] | high | yes, on Linux; Off not on every model; `protocol/airpods/guard.rs` | device | not tried by us |
| Adaptive Audio and its level [AP2] | high | read only; `protocol/airpods/guard.rs` | device | needs a packet whose bytes differ in each source |
| Conversation Awareness [AP2] | medium | yes, on Linux, seven models; `api/session/airpods.rs` | device | allowed by the owner 2026-12-30; not tried by us |
| Personalized Volume [AP2] | medium | yes, on Linux, four models; `api/session/airpods.rs` | device | not tried by us |
| Volume swipe and its time [AP1] | medium | yes, on Linux, four models; `api/session/airpods.rs` | device | not tried by us |
| What pressing and holding does [AP1] | medium | partly: the modes it steps through and press speed, on Linux; `protocol/airpods/send.rs` | device | the modes are sent and never confirmed; the action itself: the sources disagree |
| Pause when taken out [AP7] | high | no: we see it and do not pause; `api/pause.rs` (Galaxy only) | app and device | not built: a small step |
| Spatial Audio, head tracking [AP4] | medium | no | phone or Mac | the sound is made there |
| Equalizer on newer models [AP7] | low | no; on Linux our sound correction | device `?` | not built |
| Hearing test, Hearing Aid [AP3] | low, but vital for some | no; `protocol/airpods/guard.rs` | phone, then device | left out: health |
| Noise cancelling with one earbud, case sounds [AP1, AP7] | low | one earbud: yes on Linux, five models; case sounds: on four Beats, on Windows and macOS only; `protocol/earbuds/models/beats.rs` | device | not tried by us |
| Rename [AP1] | low | no; `protocol/airpods/guard.rs` | device | left out |
| Find My: sound and map [AP6] | low | no | cloud | Apple account |
| Changes over between Apple devices (not verified) | high | no | cloud | Apple account |

An iPhone or Mac owner uninstalls nothing, as this is part of the system. We matter to those who use AirPods with Linux or Windows.

### Bose

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Modes (Quiet, Aware, own ones) | high | yes: choosing one; `api/bose_snapshot.rs` | device | never tried by us |
| Making and changing own modes [BO1, BO2] | medium | no; [bose-id-audit.md](bose-id-audit.md), "Never sent" | device | known in part from BudsLink; not ported |
| Equalizer: bass, middle, treble, presets [BO1] | medium | yes, on every model we read but three open earbuds; `api/bose_offer.rs` | device | |
| Immersive Audio [BO1] | medium | partly; `api/bose_offer.rs` | device | which models: the audit |
| Shortcut on the touch strip or button [BO2] | medium | yes, what the device lists; `protocol/bose/own.rs` | device | never tried by us |
| Two devices at once: on and off [BO2] | high | partly; `api/bose_offer.rs` | device | |
| Choosing or forgetting a paired device | medium | no; the audit, "Never sent" | device | can cut our own link |
| Self voice, in-ear detection, answering, touch controls, adaptive volume, power-off time [BO3, BO4] | low, set once | yes where the device answers for it; `api/bose_offer.rs` | device | per model |
| SimpleSync with a Bose speaker, finding (not verified) | low | no | device | left out: a sound that can hurt; the other for speakers |
| CustomTune [BO4] | high, by itself | needs nothing | device | |

### JBL Headphones

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient Aware, TalkThru [JB1] | high | on 35 models, only shown on 11, on Linux; others by Fast Pair if they have it; `protocol/jbl/models.rs` | device | Bluetooth LE is not built on Windows and macOS; 11 more models have a serial link on all three (`protocol/earbuds/models/jbl.rs`) |
| Equalizer presets | high | partly: 11 models; `protocol/jbl/messages.rs` | device | the same |
| Own equalizer (not verified for the ordinary app) | medium | no; `protocol/jbl/guard.rs` | device | not built |
| Personi-Fi, with a hearing test [JB1, JB2] | low | no | app, then device | left out: hearing |
| Gestures [JB1] | medium | yes on 27 earbuds, a set for each earbud; `protocol/jbl/models.rs` | device | headphones and the newest frames: not built |
| Audio or video mode [JB1] | low | no; `protocol/jbl/guard.rs` | device | drops the link |
| Find My Buds, fit test [JB3] | low | no; `protocol/jbl/guard.rs` | device | never sent: a loud sound |
| Voice messages, power-off time, balance | low | yes, by model, on most of the 65; `protocol/jbl/models.rs` | device | |
| Relax sounds, alarm [JB1, JB3] | low | no | app | left out |

### Jabra Sound+

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, HearThrough [JA2] | high | yes on every model that has it; `protocol/jabra/models.rs`, and `gaia.rs` for the seven that speak another protocol | device | nobody is known to have tried most of them |
| Equalizer: five bands and presets [JA2] | high | yes, where the device reports the five bands we know (`protocol/jabra/messages.rs`), and on the seven with another protocol the five that they report (`bands.rs`) | device | the same |
| Buttons (MyControls) [JA3] | medium | partly: which noise control modes the button goes through; `protocol/jabra/extra.rs` | device | what each press does is known (`9A`) and on the never-sent list: the owner |
| Moments: sets for the way to work, public, private [JA1] | medium | no | app `?` | our profiles would do it |
| MySound hearing test [JA1] | low | no | app, then device | left out: hearing |
| SmartSound: changes by the surroundings [JA2] | low | no | app `?` | needs the phone |
| In-ear detection, sidetone [JA2: sidetone] | low | yes, with the sound of calls, answering and muting by wearing, the sleep timer, announcements and others, each by the model's form; `protocol/jabra/forms.rs` | device | nobody is known to have tried most of them |
| Find my Jabra, soundscapes [JA2, JA3] | low | no | app | left out |

### Sennheiser Smart Control Plus

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, transparency [SE1] | high | yes on every model but transparency on the Momentum 3; `protocol/sennheiser/models.rs`, `nautilus.rs` | device | never tried by us; the Momentum 3 can only be told to turn transparency over |
| Equalizer and presets [SE3] | high | partly: bands on every model but the Momentum True Wireless 3, no presets; the Accentum, Accentum True Wireless and Momentum Sport only when their firmware answers; `protocol/sennheiser/messages.rs` | device | the True Wireless 3 and the HD and CX headphones have an older form that cannot be read back; the Momentum 3 takes raw filters. The five sounds of the PXC 550s: yes, `picks.rs` |
| Sound Check (finds a preset) [SE2] | low | no | app, with an account | not built |
| Sound Zones: settings by place [SE2] | low | no | app | needs the phone's place; profiles would do most |
| Paired devices: choose, disconnect [SE1: only from a review] | high | read only; `api/sennheiser.rs` | device | never sent: can cut our own link |
| Touch controls on and off; what each tap does | medium | on and off: yes, but the HDB 630 and the Momentum Sport; each tap: the Accentum True Wireless, Momentum True Wireless 3 and 4 and Momentum Sport, as in the maker's app; `protocol/sennheiser/taps.rs` | device | nobody is known to have tried it |
| Voice prompts, sound mode, low latency, battery protection, tap sensitivity, codec | low | yes, by model; `protocol/sennheiser/rests_on.rs` | device | |
| Immersive audio, head tracking | medium | yes, Momentum 5; `protocol/sennheiser/models.rs` | device | room effect not built |
| Auto answer, smart pause, power-off time, comfort call, sidetone [SE1: auto answer] | low | yes, by model; `api/sennheiser.rs` | device | |

### Soundcore

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling and its levels [SC2] | high | partly: 15 models change it, 13 have only a name; `protocol/soundcore/guard/lists.rs` | device | no recording of 12 models; a new protocol on the Liberty 5 Pro |
| Equalizer: 22 presets, own [SC3] | high | partly: ten models; `protocol/soundcore/eq.rs` | device | refused on the Space A40 where a hearing test is stored |
| HearID hearing test [SC1] | low | no; `protocol/soundcore/guard/lists.rs` | app, then device | left out: hearing |
| Controls [SC2] | medium | partly: eight models; `protocol/soundcore/messages/buttons.rs` | device | the same |
| Dual Connections [SC2] | high | read only; `api/soundcore.rs` | device | the owner's decision of 2026-11-30 |
| Gaming mode, surround sound, power-off time [SC2] | low | partly; `api/soundcore.rs` | device | per model |
| Volume limit [SC4: a heading] | low | read only; `api/soundcore.rs` | device | protects the hearing: the owner's decision |
| Finding (one review asks for it) [SC3] | low | no; `protocol/soundcore/guard/lists.rs` | device | a loud sound |

### Nothing X

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise control [NO1] | high | yes; `api/nothing.rs` | device | never tried by us |
| Equalizer: presets and three bands | high | yes on most models; `protocol/nothing/custom_eq.rs` | device | the frequencies of some models are disputed |
| Advanced equalizer: eight bands with Q, shared by QR code [NO3, NO4] | medium | no; `protocol/nothing/guard/lists.rs` | device, made in the app | not built |
| Personal Sound: hearing test [NO2] | low | no; `api/nothing.rs` | app, then device | left out: hearing |
| Gestures [NO5] | medium | yes; `protocol/nothing/gesture.rs` | device | |
| Timed power off | low | yes on the CMF Headphone Pro; closed on the two Headphone (a), where the readings disagree; `protocol/nothing/guard/lists.rs` | device | nobody is known to have tried it; whether it also runs while music plays is not known |
| Low lag mode, dual connection [NO4] | medium | yes; not where a change restarts the device; `api/nothing.rs` | device | |
| Choosing a paired device | medium | no; `protocol/nothing/guard/lists.rs` | device | never sent |
| Find My Earbud [NO1] | low | no; `protocol/nothing/guard/lists.rs` | device | a loud sound; the sources disagree |
| Fit test, LDAC on and off (not verified) | low | no; `protocol/nothing/guard/lists.rs` | device | a test sound; a restart |

### HeyMelody (OnePlus and OPPO)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery of earbuds and case [HM1] | high | yes; `api/oppo.rs` | device | 9 of 90 models are read for their battery only |
| Noise control | high | yes on confirmed models; `api/oppo.rs` | device | the same |
| Controls: what two or three taps do [HM1] | medium | yes on confirmed models; `protocol/oppo/gestures.rs` | device | the same |
| Equalizer presets (HeyMelody's side: not verified) | high | yes on confirmed models; `api/oppo.rs` | device | |
| Own equalizer (not verified) | medium | yes, on 66 models with realme's: changing a curve that is already saved, never adding or deleting one; `protocol/oppo/custom_eq.rs`, `api/session/oppo/curve.rs` | device | nobody is known to have tried it |
| Golden Sound, personal noise cancelling [HM1, HM2] | low | partly: a stored profile on and off; `api/oppo.rs` | app, then device | the test is left out: hearing |
| Hi-Res sound [HM2] | medium | read only; `api/oppo.rs` | device | restarts the link, so nothing confirms it |
| Two devices at once [HM2] | high | partly: where an owner named it; `api/oppo.rs` | device | |
| Find My Earbuds [HM2] | low | yes where an owner named it; `api/session/oppo/find.rs` | device | |
| Translation [HM2] | low | no | phone and cloud | left out |

### Google Pixel Buds

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise control, Adaptive [PB1, PB2] | high | yes; `api/pixel.rs` | device | not tried by us; recordings for the Pro and Pro 2 only |
| Equalizer: five bands, presets, balance [PB1] | medium | yes, in steps of 0.5 dB as in Google's app; balance on Pro, Pro 2 and 2a; `protocol/pixel/eq.rs` | device | nobody is known to have tried the 2a |
| Conversation Detection, multipoint, touch [PB2] | medium | yes on Pro, Pro 2 and 2a; `api/pixel_snapshot.rs` | device | the same |
| Spatial Audio [PB3] | low | no; `api/pixel_snapshot.rs` | phone | the sound is made there |
| Fit test, Hearing Wellness [PB1] | low | no; `protocol/pixel/guard/lists.rs` | device and app | hearing data |
| Choosing the assistant, Gemini [PB1] | low | no | phone and cloud | left out |
| Firmware updates [PB2] | low | no | cloud | left out |
| Older ones (A-Series, 2020): Adaptive Sound, bass, in-ear detection, touch, sharing detection, attention alerts | medium | yes; `protocol/earbuds/models/pixel.rs` | device | nobody is known to have tried them |

Google has a web app for Windows, macOS and ChromeOS that also updates the firmware [PB2]. So these owners need no phone, and our gap here is small.

## 1. The ten gaps that keep most people on the maker's app

The order is our judgement: how many people have such a device, times how often they would miss the function. **Effort:** S one place, known commands; M several places or a new
screen, with a mock first; L a new part of the app for several systems, or research and real devices.

Before all ten: **settings that were never tried.** A person uninstalls only what they trust. "Report that it works" (in work) is the way to it; every gap below needs it too.

| # | Gap | Who | Effort | What is needed |
|---|---|---|---|---|
| 1 | Buttons, wheel and gestures of Logitech office mice and keyboards (MX and similar), also over Bluetooth and Unifying | Options+ | L | reading them over Bluetooth; a safe way on Unifying under Linux; taking a button over while we run (1B04) and playing the action ourselves |
| 2 | Another profile for each program, by itself | G HUB, Options+, Synapse, GG, iCUE | L (M without Wayland) | our own profiles; knowing the program in front; choosing a stored profile and not writing the memory each time |
| 3 | Macros that the device stores (macros, text and opening a program are there while the app runs, `docs/actions.md`), DPI and profile buttons | the same, Akko, VIA | L (S for DPI and profile buttons where the device has them) | a copy before stored macros are overwritten |
| 4 | Corsair: change anything at all | iCUE | L | the owner's decision on software mode; if yes, we must play all buttons ourselves while it lasts |
| 5 | Lights: more effects, a colour for each key, effects on all devices together | Synapse and Chroma, iCUE, G HUB, GG, Akko | L | one colour or off on all devices is built (`api/one_colour`, 2026-12-25), with the commands each page has; for live effects a rule for lights that cannot be read back |
| 6 | Headphone equalizer that works everywhere: eleven Galaxy models, Soundcore, JBL, Jabra, Sennheiser, OPPO own bands | most headphone apps | M per brand; L for our own on Windows and macOS | recordings; or our sound correction, which today is Linux only |
| 7 | Rapid Trigger, SOCD, DKS on magnetic keyboards | Akko, GG, Synapse, iCUE | M for Akko and MonsGeek; L for the others | Akko and MonsGeek: Rapid Trigger has its sources and can be built; for SOCD and DKS a real keyboard must show what they do. The others: two sources first |
| 8 | Two devices at once: on and off, choose, forget | Sony, Bose, Sennheiser, Soundcore, Nothing | M | a rule for a change that ends our own link: ask first, reconnect, read, then say it worked |
| 9 | Touch controls and shortcuts on Bose, JBL, Jabra, Sennheiser, AirPods and the newest Galaxy Buds | their apps | M per brand | recordings of real devices; AirPods: proof by connecting again |
| 10 | Game sound: equalizer, balance of game and chat, microphone cleaning | GG Sonar, G HUB, Synapse | L | a sound engine on each system; much of it can be left to the system's tools |

**Small wins on the way (S each, all brands of headphones):** pause when AirPods are taken out (built 2026-12-28); JBL's voice messages, power-off time and balance; Jabra's in-ear detection;
the DPI and profile actions on mice that have them, where two sources agree.

## 2. Pieces that serve all brands if built once

| Piece | What it gives | Builds on | Closes |
|---|---|---|---|
| **A. Our own profiles** | a named set of settings for one or more devices, put on by hand, by shortcut or by B. "Office": noise cancelling on, white light, DPI 1000 | the settings of `api/snapshot.rs` and `dc-core/src/input.rs`, which already confirm each change | 2; also Jabra's Moments and most of Sennheiser's Sound Zones |
| **B. The program in front** | puts on a profile when a program comes to the front | A | 2 |
| **C. Actions and macros** (built but for gestures and taking buttons over, `docs/actions.md`) | a button types text, opens a program, plays a macro, does a gesture | the shortcuts of `desktop/shortcuts.rs`; taking buttons over per brand | 1, 3 |
| **D. Lights together** | one colour, or off, on every device: built 2026-12-25; later live effects | `api/one_colour`, `InputSetting::Light` in `dc-core/src/input.rs` | 5 |
| **E. Export and import** | one file with profiles, keys and equalizer; also for a new computer | `api/input_devices/backups.rs`, `desktop/soundfix/store.rs` | the cloud copies of Options+ and Synapse, without a cloud |
| **F. Equalizer in the computer** | the same equalizer for every headphone, whatever its maker | `desktop/soundfix.rs` | 6, a part of 10 |
| **G. Mice and keyboards over Bluetooth** | settings of devices without a receiver | `dc-transport/src/input/` | 1 |

**Order: A, E, D (one colour), B, C, then F and G.** A and E need nothing from the systems and no new command to a device. G can be done beside them, and Logitech office owners
need it before anything else.

What each needs per system. Where no source is named, it is from memory and **not verified**.

| Piece | Linux, X11 | Linux, Wayland | Windows | macOS |
|---|---|---|---|---|
| A, E | nothing | nothing | nothing | nothing |
| B | the active window can be asked for: Solaar's program rules work there [PL4] | **no common way** [PL1]. Sway and others: `wlr-foreign-toplevel` [PL2]. KDE: a KWin script [PL5]. GNOME: refused it [PL3], so an extension of our own, as Solaar has [PL4] | an event when the front window changes: `SetWinEventHook`, on a thread with a message loop [PL7] | an event of `NSWorkspace` [PL8] |
| C, playing keys | XTest [PL4], or uinput | uinput: needs a udev rule for write access [PL4]. Or the RemoteDesktop portal with libei, where the person agrees; GNOME 46 and KDE 6 have it, Hyprland does not [PL9] | `SendInput`. It does nothing, and gives no reason, when the program in front runs as administrator [PL6] | the Accessibility permission [PL10] |
| C, hearing the button | from the device, by the same interface as today | the same | the same; whether Windows lets us read it on every model is open | the same, with Input Monitoring |
| D, one colour | our own commands | the same | the same; Windows' own Dynamic Lighting can take the lights over, and then G HUB is locked out [GH1, PL11] | the same |
| D, live effects | our own commands, many a second | the same | Dynamic Lighting (LampArray) is open to any app for devices that have it [PL11] | our own commands |
| F | there: PipeWire with WirePlumber 0.5 | there | a sound driver, which has to be signed; or a tool like Equalizer APO | a sound driver of its own; from macOS 14 perhaps process taps |
| G | `hidraw` and new udev rules | the same | the same way as USB | the same, with Input Monitoring |

**Five limits that shape these pieces:**

1. **Memory wear.** Writing keys is held to 100 changes a day (`protocol/input/keys.rs`). A profile per program must *choose* a profile stored in the device, or use a value that
   is not stored. It must never rewrite the memory at each change of window.
2. **Every change is confirmed.** A switch by program sends several changes; each can fail. The app must show "Office: 4 of 5 set", not "Office".
3. **What is typed is never read** (`docs/devices.md`). Buttons that the person gave an action may be heard, nothing else. A macro recorder may hear keys only while it records, and macros can hold
   passwords, so they never go in the log or in a report.
4. **Which program is in front is private.** It is compared with the person's list and then forgotten; never kept or logged.
5. **It works only while we run.** What the device can store goes there first. The page must say which of the two it is. The Flatpak cannot open these devices at all today.

## 3. What to leave out on purpose

| What | Why | What we do instead |
|---|---|---|
| Firmware updates | a mistake can end the device; the files are the makers'; it needs their servers. Those we know are on our never-sent lists | show the version, and say when we know that an old one is the reason for a fault, as with the WF-C700N |
| Accounts, copies in the cloud, shops, prizes, news, usage data | rule: no accounts, no telemetry, no cloud (`docs/engineering-rules.md`, D) | export and import of a file (piece E) |
| Hearing tests, hearing aid, fit tests, heart rate | health, and a wrong result can do harm; the test sounds need a known loudness | keep a stored result as it is, switch it on and off where that is confirmed |
| Raising a volume limit or turning a hearing warning off | protects the person | show it |
| A map of lost earbuds | needs the maker's network and an account | ring them where it is known to be safe |
| Settings by place or movement | a computer has no such sensors, and place is private | profiles by program |
| Assistants, translation, music services | a phone's and a cloud's work | nothing |
| Recording games, fans, temperatures | another kind of program | nothing |
| Scripts such as Lua | too much to keep safe; probably few use them (guess) | macros; `dcx` already serves scripts |
| Flow: one mouse for several computers | needs the network, clipboard included | free tools do this |
| Anything a game forbids | Razer itself says that some games may prohibit Snap Tap [RZ8] | only what the keyboard does itself, with that note |

This leaves one honest hole in the goal: **a person who wants firmware updates installs the maker's app once in a while.** With gaps 1 to 9 closed it need not run on any other day.

## 4. Still closed, and why

Added 2026-12-24 at the owner's request. Most closed things lack **one recording from one real device**, not new research. **Twelve lines need no new recording to start:** by our audits the evidence is there,
and a decision or the building is missing. They come first.

Reasons: **(a)** only one source. **(b)** the sources disagree. **(c)** two sources, but none from real hardware; since 2026-12-25 that is enough for headphones too, and so is one official source, so (c) no longer closes a line (`docs/engineering-rules.md`, H2). **(d)** the sources agree, but the
command is on the never-sent list: the owner decides. **(e)** known harm, or known not to work. **(f)** the device cannot confirm it. **(g)** something else, said in the line.

### Open these first

| # | Feature | Brand, models | Evidence we have | What is missing |
|---|---|---|---|---|
| 1 | Rapid Trigger on and off, and its two depths | MonsGeek, Akko and others, newer magnetic keyboards | the tables 2, 3 and 7 of `65` and `E5`, from several projects with real keyboards (`docs/research/input/rongyuan-settings.md`, section 7) | nothing: built on 2026-12-25, for several keys at once on 2026-12-27. The owner has such a keyboard, an M1 V5 TMR, to try it on |
| 2 | A colour for each key | the same, newer boards | `0C`, two real (the same file, section 5) | the owner (d); reading it back is disputed (`8C`), so it may never be confirmed |
| 3 | What the Fn layer does | the same | `90` and `10`, two real (section 6) | the owner (d). One source says that writing the wrong one of its layers overwrites the other |
| 4 | Mouse buttons | Attack Shark, AJAZZ and others | `50` and `D0`, two projects on real mice ([input-id-audit.md](input-id-audit.md), "Not supported") | the owner (d): the same number writes the model number on keyboards |
| 5 | Light below the keys; LED matrix | VIA, version 11 and up | `07 02` and `07 05`, two programs each, none on a real keyboard (`docs/research/input/via.md`) | the owner (d) |
| 6 | Light up to version 10 | VIA, older Keychron and others | `07 80` to `83`, one real (Keychron K8 Pro) | the owner (d). That it is kept after unplugging has one source |
| 7 | Knobs | **Vial** keyboards | **new second source, see below** | the owner (d) |
| 8 | Voice prompts, power-off time, balance, VoiceAware | JBL Live 770NC | jbl-ctl on a real one, PairFree from the maker's app ([jbl-id-audit.md](jbl-id-audit.md)) | nothing: built on 2026-12-25 |
| 9 | In-ear detection, wind, pause when taken out | Jabra Elite 8 Active | the maker's app recorded switching each on a real one, and read back ([jabra-id-audit.md](jabra-id-audit.md)) | nothing: built on 2026-12-25 and 26 |
| 10 | Two devices at once | Bose QuietComfort 45 | an owner changed it both ways, and it is in the maker's app ([bose-id-audit.md](bose-id-audit.md)) | nothing: built on 2026-12-25 |
| 11 | Noise control | CMF Buds (B168) | YTArmen/cmf-buds-linux `1e4dc03` on a real one; ear-web and the maker's mask give the same `01` | nothing: built on 2026-12-25 |
| 12 | Battery, reading only | SteelSeries Arctis 1, 7, Pro Wireless; Logitech PRO X 2 | proven ([headset-id-audit.md](headset-id-audit.md)) | nothing: built on 2026-12-25, for the PRO X 2 with sidetone and power-off timer. The Arctis 9 is not settled |

**Open point, one colour on all devices (2026-12-25):** a VIA keyboard that shows an effect our lists have no name for cannot be put back to it: the number is offered only while
the keyboard has it. So it starts turned off on that page, and Off dims it instead. Sending back the number that the keyboard itself reported is not in this release (the
coordinator): nobody checked such a value, and the device's own page does not send it.

**The new second source (line 7).** A Vial keyboard changes a knob with `FE 04`, layer, knob, direction, key (two bytes, high first), and reads it with `FE 03`, layer, knob; the answer is
the key for turning left, then the one for turning right. The numbers and the order agree in two projects:

- bskaplou/vitaly, version 0.1.8 as published on crates.io, commit `0c1fe81f` (the package says that it was made with uncommitted changes), `src/protocol/encoder.rs` lines 15 to 55 and
  `src/protocol.rs` lines 100 and 101. `README.md` lines 853 to 875 shows a read and a change on a real Corne v4. It does not show a read after the change.
- HaoboGu/rmk, a firmware of its own, version 0.8.3 on crates.io, commit `8557c8f6`, `rmk/src/host/via/vial.rs` lines 484 to 540: it answers and stores in this layout. The numbers themselves are in its version 0.1.3,
  `src/via/vial.rs` lines 13 and 14.

It is about Vial only. For plain VIA keyboards (`14`, `15`) the same rmk says "not supported" (`rmk/src/host/via/mod.rs` lines 350 to 355), so there it is **not** a second source.
We searched for no others in a systematic way: two more searches (Buds FE equalizer, AirPods Adaptive) found nothing.

### How an owner makes a recording

- **Headphones:** the log of an Android phone's Bluetooth traffic ("HCI snoop log", in the developer settings) while the maker's app changes the one setting, each value once; then disconnect, connect again, and open
  the app once more. Note model, firmware, and what was chosen when. **Such a log holds addresses, names, and perhaps more: do not post it in public.** Send only the frames named below.
- **Mice and keyboards:** on Windows, a USB recording (USBPcap) while the maker's app changes it. **Everything typed on that keyboard meanwhile is in it.** Use another keyboard, type nothing private.
- **For us,** `dcx record <device> --out <file>` masks addresses and names. It shows only what we ask, so it helps to settle a reading, not an unknown change.

"The usual recording" below means: the maker's app changes this setting on this model, each value once, and the value is seen again after a new connection.

### Headphones

"Closed in" is below `crates/dc-protocol/src/`.

| Feature | Brand, models | Why | What opens it | Closed in |
|---|---|---|---|---|
| Equalizer presets | Galaxy Buds3 FE | (a) GalaxyBudsClient | `86` with the values 0 to 5, each answered by `42 86` and the value; byte 9 of the next long status shows the last one | `galaxy/messages/send_gate.rs` |
| Equalizer | Galaxy Buds (2019) | (a) two bytes, with Dolby variants; whether the two projects that have them are independent is not known | the usual recording, with Dolby on and off | the same |
| Own equalizer curve | Galaxy Buds3, Buds3 FE | (b) the choice of it is 6 in Samsung's app for the sister models and 7 in GalaxyBudsClient | Samsung's app saving one curve, and the long status after it | `galaxy/messages/more.rs` |
| The modes touch and hold goes through | Galaxy Buds3 FE; the Buds3 has two modes, so there is nothing to choose | (a) GalaxyBudsClient | in Samsung's app: left ambient and off, right noise cancelling and ambient; the `79` it sends and the long status after it (`59` or `36`) | `galaxy/messages/send_gate.rs` |
| Each touch gesture | Galaxy Buds3, Buds3 FE | (a) programs that follow GalaxyBudsClient: seven bytes | one gesture turned off in Samsung's app: `90` and byte 10 after it | `galaxy/messages/more.rs` |
| Noise cancelling level | Galaxy Buds FE, Core, Buds3 FE | (b) | the usual recording: `83` with each step | the same |
| Ambient level | Galaxy Buds Live, Buds3, Buds3 FE, Buds4 | (b) on the highest step | move the slider in Samsung's app through every step: `84` and its answers | the same |
| Adaptive | Galaxy Buds3, Buds3 FE | (b) | choose Adaptive in Samsung's app, if it is there: `78 03` and `42 78 03` | the same |
| Ambient mode | Galaxy Buds3 | (b); an owner says that it does nothing | the same with `78` for ambient | the same |
| Voice Detect (Buds3 FE); one earbud (Buds2, Buds3); sidetone (Buds3); own ambient sound (Buds2, Buds3, Buds FE, Buds3 FE, Buds4); double tap for volume (Buds FE, Buds4 Pro) | Galaxy | (b); one earbud on the Buds2: (f), a real one changes and never answers; double tap on the Buds4 Pro: (e), the firmware has no such command | the usual recording for each | the same |
| Double tap for volume | Galaxy Buds4 | (b); one source found no such command in the firmware | `95`, byte 32 of the next long status, and the volume really changing on a double tap | the same |
| Low latency | Galaxy Buds4, Buds4 Pro | (a) GalaxyBudsClient | `85` with 1 and 0, and the switch in the next status | the same |
| Ringing the earbuds | Galaxy Buds FE, Core, Buds3, Buds3 Pro, Buds3 FE, Buds4, Buds4 Pro | (e) the start two sources agree on also rings in the ear | what `A0` does while an earbud is worn, and that "worn" is reported at once | `galaxy/guard.rs` |
| The same | Galaxy Buds+ | (a) the sources may come from each other | `A0` and `A1` recorded | `galaxy/messages/find.rs` |
| Voice messages, newer models | Sony WH-1000XM6, WH-XB910N | (b) three bytes or four | the usual recording, in the log as `48 01`, and the list `07` of the device | `sony/models.rs` |
| Power-off timer | Sony WF-C700N, WH-CH720N | (b) the last byte, on the first; (a) mos9527 on the second | Sony's app changing the timer: `28 04` | [sony-id-audit.md](sony-id-audit.md) |
| Choosing a preset of the ten-band equalizer | Sony WH-1000XM4C | (a) PawDD | the usual recording: `58 04` | `sony/models.rs` |
| Wind noise reduction | Sony WH-1000XM4C | (a), and its author has still to try it | one change to it and back: `68 16` | the same |
| Speak-to-Chat, pause when taken off, voice messages | Sony WH-1000XM4C | (a) | the usual recording, or a second program | the same |
| Noise control | Sony WF-C700N, firmware 2.0.5 | (e) confirmed and not done | update to 2.0.7 in Sony's app | `sony/firmware.rs` |
| Older equalizer forms, ambient only on and off | Sony devices that list them | (b) and (a) | a model that lists type `01`, `02` or `31` (`56`, `58`) or `21` (`66`, `68`), and the usual recording | `sony/guard/lists.rs` |
| Two devices at once: on and off, choose, forget | Sony, all | (a) for each command, and on the never-sent list; it can cut our link | Sony's app switching it on a WH-1000XM4: the owner has one. Then the owner decides | the same |
| Adaptive | AirPods | (b) the packet it needs (`4D`) has other bytes in each source. `FF` comes from a Mac's traffic (librepods), and two owners heard Adaptive with it (Pro 3, Pro 2) | an iPhone's or Mac's traffic at connecting and at choosing Adaptive; or the owner's decision that `FF` is settled | `airpods/guard.rs` |
| Ear detection on or off and the cycle of modes, confirmed | AirPods | (b) they are never reported, so "Send" only | a recording of the earbuds saying them | `airpods/guard.rs` |
| Level of Adaptive, press-and-hold time, what pressing and holding does, microphone side | AirPods | (b) sources disagree, or one source only | traffic of an iPhone or Mac choosing each value | the same |
| Rename; case sounds, hearing, head tracking | AirPods | (g) our decision; hearing is health | | the same |
| Anything | AirPods on Windows | (g) Windows gives apps no such link (on macOS built 2026-12-30, once chosen, never tried) | | [brands.md](brands.md) |
| Two devices at once | Bose QC Ultra Earbuds, both generations | (b) on the byte | the Bose app switching it off and on: `01 0A` | the same |
| The same | Bose QC Earbuds (2020), Ultra Open Earbuds | (a) | the same | the same |
| Voice prompts | Bose QC45, QC Headphones | (f), and (e): on a QC45 one bit was lost for good | nothing: leave closed | the same |
| Noise cancelling level | Bose QC Ultra models, QC45, QC Headphones | (e) no effect, or refused without the maker's key | nothing: the mode sets it | the same |
| Power-off time | Bose QC Headphones | (e) two owners changed it; one pair went away 38 seconds later and nobody knows why | the owner, or a second report that nothing happens | the same |
| Making and changing modes | Bose | (g) on the never-sent list with deleting modes; BudsLink changed its way since | a new look at the sources, then the owner | the same |
| VoiceAware; the equalizer | JBL TUNE BUDS and others of its class | (b) two forms in the readings of the app; its own curves are not published | the usual recording | `jbl/models.rs` |
| Equalizer | JBL Wave Buds 2 | (b) a value of -1 or 0 | the JBL app choosing each preset, with the whole answer: in the one log it is cut off | `jbl/guard.rs` |
| Volume limiter | JBL Live 770NC | (g) two sources, but it protects the hearing | the owner | the same |
| Equalizer, strength of noise cancelling and of the own voice | Jabra, the seven models that speak GAIA | (a) the maker's app alone; which end is stronger is not said | one recording of a real pair with each end of the slider | `jabra/gaia.rs` |
| What each press does | Jabra | (g) on the never-sent list; the maker's forms have it | the owner | `jabra/guard.rs` |
| The strength, sound leak compensation, the modes a touch goes through, touch controls | Soundcore Liberty 4 Pro | (b) the sources differ, or the row needs a mock | for each: its command in the maker's app | `soundcore/guard/lists.rs` |
| The level, the type and wind noise | Soundcore Space One Pro, Space 2, Space Q45, Liberty 5 | (a) OpenSCQ30 | the usual recording (`06 81`) | `soundcore/guard/lists.rs` |
| Any change | Soundcore P40i, P31i (but noise control), AeroClip, Liberty 2 Pro, C50i, Q11i, A20i, P20i / P25i / R50i, Life P2 Mini, Sleep A30, Life Tune | (a) OpenSCQ30 | the usual recording: noise control (`06 81`) where the model has it, else one switch and one touch control | `soundcore/guard/lists.rs` |
| Noise control | Soundcore Sport X20 | (b) five bytes or six | the usual recording (`06 81`), all modes | the same |
| Anything | Soundcore, 12 models by name only | (a), no real answer published | one long status (`01 01`) of the model, with the firmware | `soundcore/models/rows.rs` |
| Anything | Soundcore Liberty 5 Pro | (b) | a status with firmware 03.52 or newer, and one change | the same |
| Wind noise | Soundcore Liberty 4 | (c) two readings of the maker's app | one change on a real one, read back | `soundcore/guard.rs` |
| Equalizer with a hearing test stored | Soundcore Space A40 | (b) on one byte (gender) | the app changing the equalizer on earbuds **with** a HearID result | the same |
| Surround sound | Soundcore Space A40 | (f) where it is reported is not known | two statuses, with it on and off | the same |
| Kind and level of noise cancelling, power-off time | Soundcore Space A40 | (a) OpenSCQ30 | the usual recording | the same |
| Preset Rock; touch lock (Liberty 4 NC); 60 minutes (P30i) | Soundcore | (b); (b); (b) | the app choosing each once | the same |
| Two devices at once, LDAC, volume limit | Soundcore | (g) the owner's decision of 2026-11-30 | the owner | `soundcore/guard/lists.rs` |
| Ringing the earbuds | Soundcore P30i | (a) one recording; a loud sound | a second source, and a safe check that they are not worn | the same |
| Noise control | Nothing Ear (Stick) (B157) | (b) | Nothing X: each mode once (`F0 0F`) | `nothing/guard/lists.rs` |
| Enhanced bass | Nothing Headphone (a), CMF Buds Neo | (b) the scale of the levels | the app at each of its levels (`F0 51`) | the same |
| Enhanced bass, in-ear detection | CMF Headphone Pro (B175) | (e) an owner saw the bass command do nothing; in-ear: (b) | nothing for the bass | the same |
| Spatial audio | CMF Buds Pro 2, CMF Buds Neo, Neckband Pro | (b) one byte or two | on and off once (`F0 52`) | the same |
| Personal noise cancelling | Nothing Ear, Ear (3) | (b); a real Ear does not answer | nothing for the Ear | the same |
| Gestures | Nothing Ear (2), Ear, Ear (3a) | (b) on the right earbud; the answer of an Ear; (e) an Ear (3a) keeps the change and does not act on it | the app changing one press, and the table before and after (`C0 18`) | the same |
| Own equalizer | Nothing Headphone (1), Ear, Ear (a), Ear (open), CMF Buds, CMF Buds 2; CMF Buds 2 Plus | (b) on the middle frequencies; on the last, 44 bytes or 53 and the overall gain | one curve saved in the app, and read again (`C0 44`) | the same |
| Ringing the earbuds | Nothing | (b), never sent | the app ringing one side, and what `C0 0A` says when it is worn | the same |
| Case sounds, head gestures | Google Pixel Buds Pro | (e) firmware 575 does not know them | nothing | the same |
| Loud volume notice | Google Pixel Buds | (g) protects the hearing | nothing | `pixel/guard/lists.rs` |
| Every change | OPPO, OnePlus, Realme, DIZO: 22 models read for their battery only | (g) no settings are known for the model | an owner of the model: each setting changed once and seen to work | `oppo/guard.rs` |
| Voice boost, wind, 3D audio, some equalizers | OPPO, OnePlus, Realme, confirmed models | (g) the owner's report does not name that setting | the same, for that one setting | `oppo/guard/lists.rs` |
| Hi-Res sound | the same | (f) it restarts the link | a reading after the restart that shows it, on a real pair | the same |
| Game mode where the capabilities are unclear | the same, Buds 4 among them | (b) which bit counts | the answer to the capabilities question, and what the app sends | `oppo/guard.rs` |
| "Voice assistant" as an action | the same | (b) `03` or `04` | the app choosing it once | `oppo/gestures.rs` |
| Ringing the earbuds | Realme Buds T200 | (e) no sound comes | nothing | `oppo/guard/lists.rs` |
| Any change | Xiaomi Buds 5 Pro; Xiaomi Clip (22 of the 24 models with settings take changes) | (e) a real Buds 5 Pro closes the link on our messages; a real Clip stays silent after the handshake | the Xiaomi app connecting and changing noise control once, with a Buds 5 Pro; for the Clip the same with one gesture | `xiaomi/models.rs` |
| Equalizer presets | Redmi Buds 8, 8 Active, 8 Lite | (b) the maker's list calls the standard one `15`, a real 8 Active has `00` | the app choosing each preset once | the same |
| Equalizer presets | Xiaomi Buds 5, 4 Pro; "Custom" on the Redmi Buds 6 | (g) they depend on the firmware, and the earbuds confirm one that they do not have | building: the choice by firmware version | the same |
| Low latency; gestures | Redmi Buds 5 Pro, 6 Pro; Redmi Buds 3 Pro | (a) not in the maker's list | the usual recording | the same |
| Settings | the other 14 Xiaomi and Redmi models (battery and firmware; the two headphones firmware only) | (a) the maker's list has no entry that we can use | the usual recording | the same |
| Own equalizer curve | Xiaomi and Redmi | (b) what `37` is | the app saving one curve | `xiaomi/guard.rs` |
| Type of transparency | 11 Xiaomi and Redmi models that have it | (d) the change is on the never-sent list; shown only | the owner's yes ([xiaomi-id-audit.md](xiaomi-id-audit.md)) | `xiaomi/levels.rs` |
| Adaptive sound | Xiaomi and Redmi | (b) whether the earbuds measure with a sound in the ear | what one hears when it is turned on | the same |
| Noise control stored by `000B` | Redmi Buds 6 Lite | (e) stored, and the sound stays | nothing: another command does it | the same |
| Noise cancelling level | Huawei FreeBuds Pro 3; Honor X5 Pro, X5s Pro | (b); of the X5s Pro one real pair says something else than Honor's app and another real pair | each level once (`2B 04`) | `huawei/models.rs` |
| Level | Huawei FreeBuds 5i | (e) tried and failed | nothing | the same |
| Low latency | Huawei FreeBuds Pro 4 | (b) one saw head control there | the app switching it once (`2B 6C`) | the same |
| Equalizer presets | Huawei FreeBuds 4 | (b) two readings of the maker's app | the earbuds' own list (`2B 4A`) once | the same |
| Equalizer presets | Huawei FreeBuds SE 2, FreeClip, FreeLace Pro 2 | (a) | the usual recording | the same |
| Noise control | Huawei FreeBuds Pro, Studio | (a) for the layout | the usual recording, with the reading | the same |
| Gestures | Honor, except the Earbuds 3 Pro; Huawei FreeBuds 3, 3i, Pro, Studio and FreeLace Pro; on every Huawei model what a gesture does during a call | (g) not built | which model has which, from the readings of both apps | the same |
| In-ear detection | Honor X5 Pro, X5s Pro | (e) acknowledged, not done | nothing | `huawei/guard.rs` |
| Everything | Huawei FreeLace and 2 Honor models by name only | (a) or none | battery and one change of noise control | `huawei/models.rs` |
| Noise cancelling level, kind of transparency | vivo and iQOO, the 38 models of the maker's list | (b) no source gives the levels of each model that the captures bear out: the one list by noise class has "balanced" where real TWS 4 and 5 use "standard" | the maker's app choosing each level once, on the model | `vivo/models.rs` |
| Battery | vivo Headphones, iQOO Headphones | (g) nothing says which of the four battery bytes is the headphones' own | one answer to the battery question with the charge known | `vivo/models.rs` |
| Touch, spatial audio, preset "immersive audio" (4) | vivo | (b), and (e) on the TWS 4 | the usual recording | `vivo/guard.rs` |
| Preset Master Hi-Fi | vivo TWS 5 | (b) the maker's list does not give it, one project does | the app choosing it once | `vivo/models.rs` |
| Equalizer and sound modes | Edifier W820NB Plus, W830NB, NeoBuds Evo, FitBuds Turbo | (a) | the usual recording (`C4`, `09`) | `edifier/catalog.rs` |
| Noise control | Edifier FitClip Ultra; mode 3 of the W820NB Plus | (e) the question drops the link; (b) two real pairs disagree, wind or a call | nothing for the FitClip; the W820NB Plus: the app choosing wind once | the same |
| Equalizer, sound mode | Edifier, 19 models from the maker's list | (g) no source says which model has which; noise control and touch controls are there since 2027-01-02 where the earbuds name their groups (`D8`) | one owner of each | `edifier/catalog.rs` |
| Everything | Edifier, 9 models by name only | (a) or none | battery and one change of noise control | the same |
| Noise control | Moondrop Pudding, MIRAGE | (b) two projects give two of the values opposite meanings | an owner who listens to each once | `earbuds/models/moondrop.rs` |
| Gestures | Technics, Moondrop, Motorola, Baseus; for both earbuds at once: 1MORE | (g) not built | building | the models' files there |
| Two devices, LDAC, LE Audio | 1MORE, Technics, Moondrop, Motorola, Baseus | (e) a change drops the link, restarts the earbuds or clears pairings | a page that says so first | `earbuds/guard.rs` |
| Equalizer, spatial audio, LDAC | Haylou S40 | (b) for the equalizer and spatial audio; (e) LDAC restarts the headphones | an owner who reads each preset back and says what "dynamic" and "static" do | `earbuds/models/haylou.rs` |
| Everything | QCY, 10 names that products with two kinds of chip share | (g) the advert says which chip it is, and our link does not pass that on | building | `docs/earbuds-id-audit.md` |
| Two devices where LDAC ends it, LDAC, sleep mode, equalizer, gestures of the older JieLi models and of those with ZR's chips, in-ear detection `2C` | QCY | (e) the first two restart the earbuds; (b) for sleep mode; (g) the rest is not built | for sleep mode a listener; else building | `earbuds/models/qcy.rs`, `qcy_items.rs` |
| Everything but the battery | TOZO on Airoha's chips; everything on JuXin's | (b) on Airoha's the reading of noise control contradicts itself; (g) JuXin's is not built | an owner who switches each mode once | `earbuds/models/tozo.rs` |
| Noise control | TOZO NC9 Pro, Open X2 Pro | (g) a mark of theirs is explained nowhere | an owner who says which modes the maker's app shows | the same |
| Spatial audio, LDAC | TOZO | (e) they may restart the earbuds (the own equalizer is there on 37 models since 2027-01-02) | a page that says so first | the same |
| Everything | boAt | (g) two chip families need a key; the third names a service that a real one does not list | a recording of the app with one model | `docs/earbuds-id-audit.md` |
| Equalizer, presets | SOUNDPEATS, TRUEFREE, EarFun | (g) the earbuds cannot be asked for it. Their own curve can be sent since 2027-01-02, without a shown state | nothing: "Send" would do for the presets too | `earbuds/guard.rs` |
| Two devices at once | SOUNDPEATS, TRUEFREE, most EarFun models | (e) the change drops the link and switches the codec, or restarts the earbuds | a page that says so first | the same |
| Kind of noise cancelling | SOUNDPEATS C30 | (b) its firmware takes other values than it tells | the app choosing each once | `earbuds/models/soundpeats.rs` |
| Touch controls | Some older SOUNDPEATS models | (a) that the switch is written the other way round is inferred | the app switching it once | the same |
| Everything | EarFun Air, Air 2, Air Pro 2, Air Pro SV, Free 1S, Free Pro 2, Wave Pro | (a) other chips; nobody has read their protocols | a published reading of them | `earbuds/models/earfun.rs` |
| Mode in use, equalizer, gaming mode | Cambridge Audio A100 | (a), or one origin | `00 0D` answered in all three modes; the usual recording for the others | `cambridge/guard.rs` |
| Noise control | any other device with Fast Pair | (g) the device must list its modes; only Pixel Buds were seen answering | a device's answer to `08 11` | `gfps/guard/lists.rs` |

### Mice, keyboards, gaming headsets

Here one official source is enough (the maker's app, files, papers or firmware, or a published reading that names the place in them), and else two that agree, also without hardware, so (c) does not occur.
What a real device showed to do harm or not to work stays closed whatever the source.

| Feature | Brand, models | Why | What opens it | Closed in |
|---|---|---|---|---|
| Any setting | Logitech on a Unifying receiver, Linux | (g) what is typed can pass the interface we would open | a way through the kernel's driver | `input/logitech/mod.rs` |
| Buttons, gestures | Logitech office mice (`1B04`) | (d); it needs a program that runs all the time | the owner, then piece C above | `input/logitech/never.rs` |
| Lights taken over by a program (`8071`) | newer Logitech G | (e) and (f): they show only without the device's own profiles, and the device then never sleeps ([try-it.md](try-it.md)) | a G915 whose lights followed with its own profiles left on | `input/logitech/never.rs` |
| Profiles of formats 6 to 8 | newest Logitech G mice | (a) and unknown layout; Logitech's published papers leave `8100` out | a whole profile sector, before and after one change in G HUB | the same |
| Switching the mouse's own profiles off | Logitech mice that have some | (e) a mouse then refused them; another lost its buttons | nothing | the same |
| Changing the computer (Easy-Switch) | Logitech | (d) the device leaves this computer | the owner | `input/logitech/never.rs` |
| Low battery threshold | Razer | (b) share of 255 or percent | in Synapse choose 15 % and 30 %, recorded: `07 01` | `input/razer/lists.rs` |
| Lift-off, calibration | Razer | (e) a wrong value spoils the tracking | nothing for now | the same |
| Second set of buttons (Hypershift) | Razer Vipers but the V3 Pro SE and the V4 Pro | (b) a real Viper Mini answered with the layer written last | both layers of one button read on one of them, before and after a change of the second | `input/razer/buttons/tables.rs` |
| New and deleted profiles | Razer | (e) a half-written name damaged a profile | a design of its own | `input/razer/lists.rs` |
| Wave, light when pressed | Razer mice, and nine keyboard ids | (b) mice: `03 0D` or `0F 02`; keyboards: another direction or command, or one source | Synapse choosing each once on a mouse that has it | `input/razer/has.rs`, `lighting.rs` |
| Live effects, a colour for each key | Razer | (b) and (f) | Synapse's custom effect, recorded, on one keyboard | the same |
| Polling rate | Razer Viper Mini SE (009F), DeathAdder V4 Pro, two ids of the DeathAdder V3 Pro (00C2, 00C3) | (b) which command counts | change it in Synapse and measure the real rate with a mouse-rate page | [input-id-audit.md](input-id-audit.md), "Left out" |
| Buttons; DPI steps | Razer DeathAdder V4 Pro, Naga Trinity | (e) accepted and not used | nothing | `input/razer/buttons.rs` |
| Two buttons (`60`, `6A`) and the profile button (`0E`) | Razer Basilisk V3 35K, V3 Pro 35K, V3 Pro and others | (b); a V3 Pro stopped answering after a write to `6A` | press each and note what the map says | `input/razer/buttons/tables.rs` |
| DKS | MonsGeek, Akko, newer magnetic, but for the models 2949 and 2268 | (a) for where its second point is | on a real one: table 0 at 1.00 mm and an action at the second point; it comes at 1.0 or at 3.2 mm | `input/rongyuan/magnetic.rs` |
| Any depth | the same, older magnetic boards | (a), another scale; some cannot be read back | the maker's driver changing one key, recorded | the same |
| Macros | MonsGeek, Akko | (b) on the slots, and (e): a wrong slot can run code on the keyboard | nothing until the firmware checks it | `input/rongyuan/never.rs` |
| Side light | MonsGeek, Akko | (a) | the maker's driver changing it once: `08` | the same |
| Sleep of the older boards | the same | (d) and (e): two sources set it with `12`, which erases pictures on newer boards | the owner, for boards whose set is certain | the same |
| Polling rate | MonsGeek, Akko keyboards | (e) stored and not used on the FUN60 Ultra; older boards: (b) | the rate measured before and after, on another model | the same |
| Keys | 27 boards | (g) no list says where the keys are, or only that of a sister | the board's own map read once, and a picture of the keyboard | `docs/research/input/remapping.md` |
| Keys | Akko 3098B and six more old boards | (e) the firmware drops the command | nothing | the same |
| Pictures on the screen | MonsGeek, Akko | (e) can leave the screen without firmware | nothing | `input/rongyuan/never.rs` |
| Any change | Corsair wireless ("Bragi") | (e) refused in hardware mode; software mode takes the buttons away | with no Corsair program running, send `09 01 02 00 2C 01` and note the status: 0 opens brightness and polling rate. Else the owner decides on software mode | `input/corsair/never.rs` |
| Lights | Corsair, older cabled mice | (g) every source takes the lights over first | nothing | the same |
| Battery | Corsair M75, Scimitar SE, Sabre v3 Pro, VANGUARD 96 | (a) OpenLinkHub; each has users who confirm it | whether a user's record counts as the second source: the owner | [input-id-audit.md](input-id-audit.md) |
| Any change | SteelSeries Aerox 3 and 5 Wireless, Prime Wireless, Prime Mini Wireless | (f) two sources agree on nine changes, nothing reads them | the owner: a "Send" button that shows no state (`docs/research/input/steelseries.md`) | `input/steelseries/models.rs` |
| Everything on Linux and macOS | SteelSeries Rival 5 | no source shows whether its buttons type over the same interface | its report descriptors | the same |
| Everything | SteelSeries Rival 100 to 710, Sensei, Prime with a cable | the usage of their interface is not known | their report descriptors | the same |
| DPI | SteelSeries Rival 3 Wireless Gen 2 | (e) a wrong write made the mouse unusable | nothing | the same |
| Press depth, Rapid Trigger, keys | SteelSeries Apex Pro Mini Wireless, TKL Wireless Gen 3 | (f) | GG changing one key's depth, recorded with every answer | the same |
| Keys, colours | SteelSeries Apex 3 TKL | (a); (f) | a second program that writes one key, and a reading after it | the same |
| Macros | VIA | (g) reading them can show passwords | the owner, with a page that hides them | `input/via/never.rs` |
| Knobs | VIA, not Vial | (a) one program, on a DOIO KB03-01 | read with `14`, set with `15`, read again, turn it, on another keyboard | the same |
| Layout options | VIA | (a) | the VIA app changing one, recorded: `03 02` | the same |
| Changes that stay after the keyboard is unplugged | Razer Huntsman V2 Analog, Huntsman Mini Analog | (a) | Synapse storing one key's depth, recorded | `input/razer/hall.rs` |
| Sidetone, power-off time | SteelSeries Arctis Nova 7, 7X, 7P with their first firmware; Arctis 7+, 7P+, 7X+; Arctis 1, 7; Nova 4 | (f) no answer after a change | `20` or `A0` answered by one of them after a change | `headsets/models.rs` |
| Sidetone | Corsair Void; Logitech G533 | (b), the Void also (f) | the maker's app moving the slider once, recorded | `headsets/guard.rs` |
| Power-off time | Logitech G535, G935; PRO X Wireless | (a); (b) | G HUB changing it once, recorded | `headsets/models.rs` |
| Anything | HyperX Cloud Alpha, Cloud Flight, Cloud III; Corsair Virtuoso, HS80, HS70 | (a), or the interface is not named | the dongle's report descriptor, and one battery answer | [headset-id-audit.md](headset-id-audit.md) |

| Access on Linux | Audeze Maxwell, Xbox dongle | (g) whether typed keys pass its interface is not known | the report descriptor of its interface 0 | `packaging/linux/60-device-center-headsets.rules` |
| Volume limiter, balance of the earcups | Audeze Maxwell | (d) it can raise the volume limit | nothing | `headsets/guard/maxwell.rs` |
| Balance of game and chat; voice prompts | Audeze Maxwell, Maxwell 2 | (b) which end of the balance is game; the voice prompts: nobody was seen to change them on a Maxwell 2 (on the first they are built) | the balance moved once on a real one, and heard | [headset-id-audit.md](headset-id-audit.md) |
| Access on Linux | Sony INZONE H5 | (g) what else passes its interface is not known | the report descriptor of its interface 5 | `headsets/inzone.rs` |
| Settings | Sony INZONE H5 | (a), with guessed ranges | INZONE Hub changing each once, recorded | the same |
| Everything | Sony INZONE H9 and H7 of the first generation | (g) their control channel is a serial port | a way to a serial port | [headset-id-audit.md](headset-id-audit.md) |
| Equalizer preset | Razer BlackShark V3 X | (g) the sources name the presets differently | each preset chosen once in Synapse, recorded | [headset-id-audit.md](headset-id-audit.md) |
| "Never" as a power-off time | Razer BlackShark V3 X | (a) not seen in a capture | Synapse switching the timer off, recorded | the same |
| Everything | Razer BlackShark V2 Pro (2020), Barracuda X with the receiver 054E | (a) | a second source for the states, and a battery answer | the same |
| Settings | Razer BlackShark V2 Pro for PlayStation | (b) no source has any | the maker's app changing one, recorded | `headsets/razer_pa.rs` |
| Settings | Razer Barracuda (053C), Barracuda Pro | (f); no source for the Pro | `19` and `2C` answered by one after a change | the same |
| Access on Linux | Razer receivers with remote mode, but the 0552 | (g) what else passes their interface | their report descriptors | `headsets/razer_pa.rs` |
| Access on Linux | Astro A50 of generation 5, A50 X | (g) what else passes its interface | its report descriptor | [headset-id-audit.md](headset-id-audit.md) |
| Settings | Astro A50 of generation 5, A50 X | (f), and one project reads an A50 X back | sidetone changed and read again on one of each | the same |
| Power-off time, light of the base | Astro A50 of generation 4 | (g) the sources do not agree what the commands do | Astro Command Center changing each once, recorded | the same |
| Keeping a change; bands of the equalizer | Astro A50 of generation 3 and 4 | (d) saving also saves what other programs changed; (g) the range of the bands | a yes to saving on a click | `headsets/guard/astro.rs` |
| Noise gate, equalizer preset | Astro A50 of generation 3 | (g) the gate wants one of four packets that were not noted; no source for changing the preset was noted | the packets, from Astro Command Center | the same |
| Access on Linux | Razer Kraken V4 Pro | (g) what else passes its interface | its report descriptor | `headsets/razer.rs` |
| Sidetone, balance | Razer Kraken V4 Pro | (f) | `18`, `19` or `5C` answered by one after a change | the same |
| Low latency | Razer BlackShark V3, V3 Pro | (e) it restarts the radio link | nothing | `headsets/guard/razer.rs` |
| Power-off time | Audeze Maxwell 2 | (a), and its own source refuses to write it | the maker's app changing it once, recorded | `headsets/maxwell.rs` |

### What this list does not claim

- It was made from our audit files and looked up in the lists named under "Closed in". Models that share a reason are in one line; the audit has each by itself.
- OPPO's reasons rest on private notes that could not be opened here; only what the audit says of them was used.
- Not listed: firmware, factory reset, pairing, serial numbers, test modes. They stay closed for good.
- A line opens only by a change of its own, with the source named beside the command (`docs/engineering-rules.md`, H4). This list opens nothing.

## What could not be verified

- **No page of a maker was read.** Everything about their apps is from search extracts of 2026-12-24. An extract does not always say which of several pages
  a sentence came from: the page named is the one that fits best. Before a screen is built on a line here, read the page.
- **From memory only:** the lines marked "not verified", and where `?` stands behind the place.
- **Conflicts in the extracts:** whether the backup of Options+ holds Flow and the app's own settings; which macOS Synapse needs; what "Auto Switch" means in Sony's app.
- **Old sources:** SteelSeries CloudSync, the Galaxy Buds app for Windows (2021 to 2025).
- **Daily use and the order of the ten gaps** are judgement. A short question to our users would be better than this guess.
- **Our own "yes"** says that the code sends and confirms it. Whether the device obeys is known for very few models.

## Sources

All: search extract, not read, 2026-12-24.

| Key | Page |
|---|---|
| GH1 | https://support.logi.com/hc/articles/4461144061975-Logitech-G-HUB-FAQs, https://www.logitechg.com/en-ca/g-hub-basics.html |
| GH2 | https://www.logitechg.com/en-us/innovation/lightsync-rgb |
| GH3 | G HUB manual, contents: https://images-eu.ssl-images-amazon.com/images/I/B19YbRens5S.pdf |
| GH4 | https://www.logitechg.com/en-gb/software/guides/blue-voice |
| GH5 | https://support.logi.com/hc/en-ca/articles/360057433714-How-to-enable-On-Board-Memory-Mode-to-use-Onboard-Memory-Manager |
| GH6 | A copy, perhaps not official: https://www.scribd.com/document/389841088/G-SeriesLuaAPI |
| LO1 | https://support.logi.com/hc/articles/1500006416522-All-about-Logi-Options |
| LO2 | https://hub.sync.logitech.com/k620/post/backup-device-settings-to-the-cloud-in-logitech-options-B0vjYROUUBfnL5W |
| RZ1 | https://www.razer.com/mena-en/synapse-4 and https://www.razer.com/mena-en/synapse-3 |
| RZ2 | https://www.razer.com/newsroom/product-news/introducing-razer-synapse-4 |
| RZ3 | https://mysupport.razer.com/app/answers/detail/a_id/13814 |
| RZ4 | A user's report: https://insider.razer.com/razer-synapse-4-55/bug-linked-games-doesn-t-switch-for-games-already-running-when-synapse-connects-game-manager-returns-an-all-zero-entry-id-93360 |
| RZ5 | A user retelling Razer's support: https://insider.razer.com/razer-synapse-4-55/razer-synapse-not-switching-profiles-for-some-major-apps-86147 |
| RZ6 | https://www.razer.com/mena-en/chroma |
| RZ7 | https://www.razer.com/blog/see-hear-feel-be-immersed-in-razer-chroma-rgb, https://www.razer.com/gaming-accessories/philips-hue |
| RZ8 | https://mysupport.razer.com/app/answers/detail/a_id/14602 |
| RZ9 | https://insider.razer.com/release-versions-feedback-67/4-june-2026-synapse-chroma-for-windows-88881 |
| RZ10 | https://www.razer.com/mena-en/synapse-4-mac, https://mysupport.razer.com/app/answers/detail/a_id/15479 |
| RZ11 | https://mysupport.razer.com/app/answers/detail/a_id/20619 |
| SS1 | https://steelseries.com/gg/engine/download, https://store.epicgames.com/en-US/p/steelseries-gg |
| SS2 | https://pt.steelseries.com/engine/prism-sync |
| SS3 | By MSI, for its laptops: https://www.msi.com/support/technical_details/NB_KB_SteelSeries |
| SS4 | https://steelseries.com/gaming-keyboards/apex-pro-gen-3 |
| SS5 | https://steelseries.com/engine |
| CO1 | https://www.corsair.com/explorer/diy-builder/blogs/corsair-icue-everything-you-need-to-know/ |
| CO2 | https://help.corsair.com/hc/en-us/articles/9399098258189 |
| AK1 | https://akkogear.eu/products/fun68-he-magnetic-keyboard, https://akkogear.eu/products/verve68-magnetic-keyboard |
| AK2 | https://www.rtings.com/keyboard/reviews/monsgeek/fun60-ultra |
| AK3 | https://sourceforge.net/app/akko-cloud-driver/, https://akkogear.eu/pages/download-center |
| VI1 | https://docs.keeb.io/via |
| VI2 | https://caniusevia.com/docs/configuring_qmk/ |
| VI3 | https://tech-insider.org/ca/?p=2567 |
| SO1 | https://helpguide.sony.net/mdr/2984/v1/en/contents/TP1001856857.html, https://helpguide.sony.net/mdr/2998/v1/en/contents/H002_Using_the_Sound_Connect_app.html |
| SO2 | https://helpguide.sony.net/mdr/3006/v1/en/contents/H002_Using_the_Sound_Connect_app.html |
| SO3 | https://www.sony.co.in/electronics/support/wireless-headphones-bluetooth-headphones/wf-1000xm5/articles/00186711 |
| SA1 | https://www.samsung.com/us/support/answer/ANS10003394 |
| SA2 | https://www.samsung.com/au/support/mobile-devices/earbud-fit-test/ |
| SA3 | https://www.samsung.com/us/support/answer/ANS10003616/ |
| SA4 | https://9to5google.com/2021/05/17/galaxy-buds-app-windows/, https://www.androidcentral.com/samsung-launches-galaxy-buds-app-windows-its-only-compatible-galaxy-buds-pro |
| SA5 | https://windowsreport.com/?p=1223413 |
| SA6 | https://www.soundguys.com/samsung-galaxy-buds3-pro-review-119540 |
| AP1 | https://support.apple.com/en-az/108764 |
| AP2 | https://support.apple.com/guide/airpods/dev6d977ff21/web, https://support.apple.com/104979 |
| AP3 | https://support.apple.com/en-is/120992 |
| AP4 | https://support.apple.com/102469 |
| AP6 | https://support.apple.com/en-gb/airpods |
| AP7 | https://support.apple.com/guide/airpods/dev57e5b7e58/web, https://www.idownloadblog.com/2023/10/12/best-airpods-pro-tips/ |
| BO1 | https://www.tomsguide.com/au/audio/over-ear-headphones/5-bose-headphone-and-earbuds-settings-you-need-to-change-right-now-for-better-sound-and-more-features |
| BO2 | https://engadget.com/2315018/bose-headphone-settings-manually-turn-on |
| BO3 | https://support.bose.co.uk/article/quietcomfort-ultra-earbuds-gen-2-in-ear-detection |
| BO4 | https://www.bose.com/p/headphones/bose-quietcomfort-ultra-headphones/QCUH-HEADPHONEARN-WHTSM-WW.html |
| JB1 | https://mm.jbl.com/app.html |
| JB2 | https://news.jbl.com/en-GB/245553-jbl-introduces-tour-one-m3-the-most-feature-rich-high-performance-headphone-yet-with-a-jbl-first-technology/ |
| JB3 | https://support.jbl.com/gb/en/headphones/headphones-in-ear-grp/headphones-earbuds/LIVEBEAM3.html |
| JA1 | https://www.jabra.com/en-sg/software-and-services/apps/jabra-sound-plus |
| JA2 | https://apps.apple.com/gb/app/jabra-sound/id1320805565 |
| JA3 | https://www.jabra.com/_/media/Jabra_VXi_Product-Documentation/Jabra-Elite-10/Datasheets/RevD/EN-Jabra-Elite-10-Data-sheet-A4-030325_WEB.pdf |
| SE1 | https://apps.apple.com/app/id6448098057 |
| SE2 | https://au.sennheiser-hearing.com/pages/smart-control-plus-app |
| SE3 | https://www.bgr.com/2217538/sennheiser-smart-control-vs-plus-differences-explained/ |
| SC1 | https://www.soundcore.com/hearid |
| SC2 | Manuals of the Liberty 4 NC and others: https://device.report/manual/19587269, https://manuals.plus/m/8dd5d3f1eb705f1ee1c003f27d39b6b2c10464fcaa53a277919dbec1594f0373 |
| SC3 | https://apps.apple.com/us/app/soundcore/id1331876603 |
| SC4 | Contents of the Japanese app guide: https://lp.ankerjapan.com/hubfs/aoos/manual/A3947APPguide.pdf |
| NO1 | https://support.nothing.tech/hc/en-us/articles/10095588065937-What-can-I-do-on-the-NOTHING-X-app |
| NO2 | https://support.nothing.tech/hc/en-us/articles/34147095344529-What-is-Personal-Sound |
| NO3 | https://support.nothing.tech/hc/en-us/articles/23726280844561-How-do-I-use-the-Advanced-Equaliser |
| NO4 | https://www.androidcentral.com/accessories/earbuds/these-5-features-help-me-get-the-best-sound-out-of-the-nothing-ear-3 |
| NO5 | https://apps.apple.com/ca/app/nothing-x/id1568033706 |
| HM1 | https://apps.apple.com/ca/app/heymelody/id1564626893 |
| HM2 | https://www.oneplus.com/us/oneplus-buds-pro-3 |
| PB1 | https://support.google.com/googlepixelbuds/answer/7685360 |
| PB2 | https://support.google.com/googlepixelbuds/answer/15833123, https://www.androidauthority.com/pixel-buds-app-macos-windows-3486086 |
| PB3 | https://support.google.com/googlepixelbuds/answer/12921041 |
| PL1 | https://dev.to/plexescor/how-i-built-native-wayland-window-tracking-across-hyprland-gnome-and-kde-in-c23-2lk8 |
| PL2 | https://www.mankier.com/5/yambar-modules-foreign-toplevel |
| PL3 | https://gitlab.gnome.org/GNOME/mutter/-/issues/2256 |
| PL4 | https://pwr-solaar.github.io/Solaar/rules |
| PL5 | https://discuss.kde.org/t/how-to-get-focused-window-title-in-a-python-or-bash-script-on-wayland/21361, and PL1 |
| PL6 | https://msdn.microsoft.com/en-us/library/windows/desktop/ms646310(v=vs.85).aspx |
| PL7 | https://msdn.microsoft.com/en-us/library/dd373640(v=vs.85).aspx |
| PL8 | https://docs.rs/crate/frontmost/0.1.0/source/README.md |
| PL9 | https://github.com/cushycush/wdotool, https://sources.debian.org/src/libei/1.5.0-2/README.md |
| PL10 | Developers' posts, not Apple's documentation: https://developer.apple.com/forums/thread/828052 |
| PL11 | https://learn.microsoft.com/windows-hardware/design/component-guidelines/dynamic-lighting-devices, https://learn.microsoft.com/windows/uwp/devices-sensors/lighting-dynamic-lamparray |
