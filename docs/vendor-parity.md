# What the makers' apps do, and what ours does not

**Today nobody can uninstall a maker's app and miss nothing.** For headphones we are close on the everyday settings: noise control,
equalizer presets, battery, often touch controls. For mice and keyboards we change what is stored in the device: DPI, polling rate,
simple lights, what a button does.

**What is missing most is everything the maker's app does while it runs:** another profile for each program, macros, buttons that
open programs, gestures, lights that move together. We have none of it. It is one shared piece of work, not one per brand.

**Three brands are hardly covered:** Corsair (almost everything is read only), Logitech office devices over Bluetooth or, on Linux, on a Unifying
receiver (no settings), and AirPods (only the noise control mode can be changed).

**Most of what we have was never tried on the real device.** We have tried four models ourselves.
**Three things will always need the maker:** firmware updates, accounts, and hearing tests. The honest promise is: "you need the maker's app
only now and then, for the firmware or a hearing test, never on a normal day".

As of version 0.1.25, 2026-12-24.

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
| Simple button changes: key, mouse button, media key [GH1] | high | partly: mice with profiles in memory; not left and right; `protocol/input/logitech/buttons.rs` | device | DPI, profile and tilt cannot be chosen as an action (`dc-core/src/input_keys.rs`) |
| Another profile for each game or program, by itself [GH1, GH3] | high | no; `api/desktop/press.rs` has the only actions there are | app | not built |
| Macros, text blocks, opening programs [GH1] | medium | no; `protocol/input/logitech/never.rs`, `dc-core/src/input_keys.rs` | app; a simple macro also device `?` | not built; stored macros have no second source here |
| G-Shift, a second set of buttons [GH3: only the name was seen] | medium | no; `protocol/input/logitech/buttons.rs` | device or app `?` | not built |
| Lua scripts [GH6] | low | no | app | left out on purpose, see below |
| Lights: effects per device, following the screen or the sound [GH2] | medium | partly: off, one colour, breathing, all colours, on devices without profiles in memory; keyboards only brightness; `protocol/input/logitech/dialog.rs` | device; screen and sound: app | newer lights (8071) cannot be read back |
| Headset: equalizer | medium | no; `protocol/headsets/guard.rs` | device or app `?` | no source checked by us; G HUB's side not verified |
| Headset: sidetone, power-off time | low | yes: sidetone on five models, the time on two; `protocol/headsets/models.rs` | device | G HUB's side not verified |
| Microphone effects (Blue VO!CE): noise reduction, gate, equalizer [GH4] | medium | no; `desktop/mic.rs` only mutes | app | not built; a sound engine of its own |
| Store a profile in the mouse [GH5] | medium | partly: the profile in use is changed; no new one is made; `protocol/input/logitech/sector.rs` | device | writing the list of profiles is not allowed |
| Share profiles, take over others' [GH1, GH3] | low | no | cloud | network rule; export to a file would do |
| Firmware updates | low | no; `protocol/input/logitech/never.rs` | device, file from cloud | left out on purpose |

### Logitech Options+

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Works over Bluetooth and on the Unifying receiver (not verified, but widely known) | high | no: Bluetooth is not read at all; Unifying devices have no settings on Linux; `protocol/input/logitech/mod.rs`, [input-id-audit.md](input-id-audit.md) | device | not built (Bluetooth); on Linux what is typed can pass the same interface as the Unifying settings |
| What the buttons do, per program [LO1] | high | no: these mice have no profiles in memory; `protocol/input/logitech/buttons.rs` | app | needs a program that runs all the time (feature 1B04) |
| Gestures: hold a button and move (not verified) | medium | no | app | the same |
| Smart Actions and the Actions Ring [LO1] | medium | no | app | not built |
| Pointer speed (DPI) | medium | partly: on a Bolt or Lightspeed receiver; `protocol/input/logitech/dialog.rs` | device; may be lost when switched off | hardly tried |
| Wheel in steps or free | medium | yes; the speed at which it frees itself: no; `protocol/input/logitech/dialog.rs` | device | one source for the "never free" value |
| Thumb wheel, scroll direction (not verified) | medium | no | device or app `?` | not built |
| Keyboard: other F keys, Fn lock, light and its duration [LO1] | medium | partly: brightness of some G keyboards; `protocol/input/logitech/dialog.rs` | device; other keys: app | the sources disagree on the light of these keyboards (1982) |
| Easy-Switch: choose the computer [LO1] | high, by the key on the device; low in the app | no; `protocol/input/logitech/never.rs` | device | "change host" is on the never-sent list: the device leaves this computer |
| Flow: one mouse for several computers, with the clipboard [LO1] | low | no | app, over the home network | network rule |
| Copy of the settings in the cloud [LO1, LO2] | low | no | cloud | rule: no accounts; export to a file would do |
| Battery and its warning | high | yes, for all listed devices, and on Linux also those of the system; `api/alerts.rs`, `desktop/power.rs` | device | |

### Razer Synapse and Chroma

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, steps, polling rate, sleep time | high | yes, many models; `protocol/input/razer/has.rs` | device | tried by us on one model |
| Profiles in the mouse [RZ1] | medium | partly: choosing one on the Basilisk V3, V3 Pro and V3 Pro 35K; `protocol/input/razer/settings.rs` | device | one source or none for the other models |
| Another profile for each game (Linked Games) [RZ4]; Synapse 4 is said not to do it for browsers [RZ5] | high | no | app | not built; we could do more than Razer here |
| Simple button changes | high | yes on 83 mouse and 15 keyboard ids; `protocol/input/razer/buttons.rs` | device | not tried by us; DeathAdder V4 Pro and Naga Trinity do not use a change |
| Hypershift, a second set of buttons [RZ1] | medium | no; `protocol/input/razer/buttons.rs` | device or app `?` | not built; the mouse has the layer, we keep it as it is |
| Macros, recorded [RZ3] | medium | no; `protocol/input/razer/lists.rs` (never sent) | app, some in the device `?` | not built |
| Lights: off, one colour, breathing, all colours | high | yes; `protocol/input/razer/lighting.rs` | device | wave and reactive are shown and not offered: one source |
| Chroma Studio: own effects, for each key [RZ6] | medium | no; `dc-core/src/input.rs` has one light for each zone | app | not built |
| Chroma with games, sound, the screen, Hue lamps [RZ6, RZ7] | medium | no | app | not built; games talk to Razer's own program |
| Lift-off distance, calibration to a mat [RZ2, RZ3] | low | no; `protocol/input/razer/lists.rs` (calibration never sent) | device | not built; no second source looked for |
| Rapid Trigger, press depth, Snap Tap [RZ8]: stored in the Huntsman V3 Pro, elsewhere Synapse must run | medium, for players | no; `protocol/input/razer/keyboards.rs` | device or app | not built |
| Headset sound: THX Spatial, equalizer [RZ9] | medium | no: we have no Razer headset; `protocol/headsets/models.rs` | app, equalizer partly device `?` | not built |
| Settings follow the account; can also be used as a guest [RZ10] | low | no | cloud | rule: no accounts |

Synapse for Mac needs an Apple Silicon Mac and knows few devices; Synapse Web is for Windows 11 [RZ10, RZ11]. No version for Linux turned up in the
search. So on Linux and Macs we compete with little.

### SteelSeries GG

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, polling rate, sleep | high | partly: Aerox 9, Rival Pro, Rival 3 Wireless, Aerox 3 Gen 2 and a few more; `protocol/input/steelseries/models.rs` | device | Aerox 3 and 5 and Prime Wireless cannot be asked what is set, so no change can be confirmed |
| Buttons and key bindings [SS1] | high | partly: Aerox 9, Rival Pro, Aerox 3 Gen 2; `protocol/input/steelseries/buttons.rs` | device | the same |
| Macros [SS1, SS3] | medium | no | app `?` | not built |
| Another set of settings for each program [SS3] | medium | no | app | not built |
| Lights, on all devices together (PrismSync) [SS2] | medium | no: brightness only, on two models; `protocol/input/steelseries/settings.rs` | app, the last colours in the device `?` | colours cannot be read back |
| Lights that follow a game (GameSense) [SS2] | low | no | app | not built |
| Keyboard: Rapid Trigger, press depth, Protection Mode, Rapid Tap, ready sets for games [SS4] | high on these keyboards | no; `protocol/input/steelseries/mod.rs` | device | the changes have no question that reads them back |
| Text and pictures on the small screen [SS4] | low | no | device and app | not built |
| Sonar: equalizer, mixer of five channels, balance of game and chat [SS1] | high for headsets | partly: sound correction from a file, on Linux only, for Bluetooth headphones; `desktop/soundfix.rs` | app | not built; a virtual sound card on Windows |
| Headset: sidetone, power-off time | medium | partly: Nova 7 Gen 2; the other models read; `protocol/headsets/models.rs` | device | the other models give no answer after a change |
| Moments: record games [SS1] | medium | no | app | left out on purpose |
| Copy in the cloud (CloudSync; from an old page) [SS5] | low | no | cloud | rule |

### Corsair iCUE

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| DPI, polling rate, brightness | high | read only on wireless devices; DPI steps changed on two older cabled mice; `protocol/input/corsair/mod.rs`, `nxp/mod.rs` | device or app | the device takes changes only in "software mode", and then stops doing what it has stored |
| Key assignments, macros, opening programs [CO1] | high | no; `protocol/input/corsair/never.rs` | app, partly device | the same |
| Profiles for games and programs [CO1] | high | no | app | not built |
| Lights: Murals from a picture, a film, sound or the screen [CO1] | high | no; `protocol/input/corsair/never.rs` | app; simple ones in the device | needs software mode |
| Settings stored in the device [CO1] | medium | no; `protocol/input/corsair/never.rs` | device | opened only in software mode |
| Export and import of profiles, also in part [CO2] | medium | no | app | not built |
| FlashTap, Rapid Trigger (not verified) | medium | no | device `?` | no source |
| Fans, pumps, temperatures, the dashboard [CO1] | high for PC builders | no | app | another kind of device: left out |
| Headset: battery, equalizer (the equalizer: not verified) | medium | partly: battery of the Void Elite; `protocol/headsets/corsair.rs` | app `?` | the sources disagree on sidetone |

### MonsGeek and Akko driver

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Changing keys [AK1] | high | yes on more than 150 models, by cable, where the keyboard's own map agrees with ours; `protocol/input/rongyuan/keymap.rs` | device | never tried by us; the Fn layer is not changed |
| Light effects, brightness, speed, colour [AK1] | high | yes on nearly all of 219 models, a free colour on 32; `protocol/input/rongyuan/boards.rs` | device | which byte means "one colour" differs per board |
| A colour for each key [AK1] | medium | no; `protocol/input/rongyuan/never.rs` | device | on the never-sent list |
| Lights that follow sound [AK3: named there as missing on Mac] | low | no; `protocol/input/rongyuan/never.rs` | app | not built |
| Press depth [AK1] | high on magnetic keyboards | yes on about 120 models; `protocol/input/rongyuan/magnetic.rs` | device | never tried by us |
| Rapid Trigger on and off, and how fine [AK1, AK2] | high on magnetic keyboards | read only (on or off); `app/screens/input/depth.rs` | device | not built |
| SOCD (Snap Key), DKS, mod-tap, toggle keys [AK1, AK2] | medium | no; `protocol/input/rongyuan/never.rs` | device | "set key trigger" is on the never-sent list |
| Macros [AK1] | medium | no; `protocol/input/rongyuan/never.rs` | device | would overwrite stored ones; needs a copy first |
| Profiles, debounce, sleep | medium | yes, sleep on newer boards only; `protocol/input/rongyuan/settings.rs` | device | the older boards' sleep command erases pictures on others |
| Polling rate | medium | mice yes; keyboards read only; `protocol/input/rongyuan/mouse.rs` | device | one model stores it and does not use it |
| Mouse buttons (Attack Shark, AJAZZ) | high | no; `protocol/input/rongyuan/never.rs` | device | the same command writes the model number elsewhere: the owner decides |
| Pictures for the small screen (not verified) | low | no; `protocol/input/rongyuan/never.rs` | device | can leave the screen without firmware |
| Firmware updates [AK3] | low | no; `protocol/input/rongyuan/never.rs` | device, file from cloud | left out on purpose |

### VIA

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Changing keys on every layer [VI1] | high | yes, versions 9 to 13; `protocol/input/via/keymap.rs` | device | never tried by us; on Linux the person must write an access rule first |
| Layer keys and other QMK keys as a new action (not verified) | high | no: shown only; `dc-core/src/input_keys.rs` | device | not built |
| Macros [VI1] | medium | no; `protocol/input/via/never.rs` | device | reading them can show passwords |
| Lights: backlight and underglow [VI1] | medium | partly: from version 11, not the underglow; `protocol/input/via/light.rs` | device | "not verified" on our never-sent list although two sources agree: the owner decides |
| Layout options [VI1] | low | read only; `protocol/input/via/never.rs` | device | no second source |
| Knobs [VI2] | medium, where there is one | no; `protocol/input/via/never.rs` | device | one source |
| Save to a file and load [VI1] | medium | partly: a copy kept by itself, put back on the same keyboard; `api/input_devices/backups.rs` | file | no export |
| Key tester [VI3] | low | no | app | our promise not to read what is typed |

## Headphones

Two things hold for all of them. The makers' apps are mostly phone apps, so on a computer we often compete with nothing: Sony says that it has no
app for computers [SO3]. And a person with a phone keeps the maker's app there anyway.

"In all" below means: battery, connect and disconnect, low-battery warning, firmware version where it is reported.

### Sony Sound Connect

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient Sound and its level | high | yes; `api/noise.rs` | device | 24 of 25 models never tried |
| Equalizer presets, own bands [SO1] | high | yes; ten bands on the WH-1000XM6 only, its presets are not chosen; `api/sony.rs`, `protocol/sony/v2/ten_band.rs` | device | XM4 presets in work |
| Speak-to-Chat [SO1] | medium | yes; `api/sony.rs` | device | hardly tried on newer models |
| DSEE [SO1] | low, set once | yes; `api/sony.rs` | device | the same |
| Two devices at once: on and off, choose, forget [SO1] | high | read only: the list; `protocol/sony/guard/lists.rs` | device | on the never-sent list, as the change can cut our own link |
| Adaptive Sound Control: by what you do and where you are [SO1] | medium | no | app | needs a phone's sensors and place; noise control by program would be our form |
| Quick Access and touch functions [SO1] | medium | partly: function per side and the noise control cycle; `api/touch.rs` | device; the music service on the phone | no service can be chosen |
| Pause when taken off, power-off time, voice messages | medium | yes; the timer is read only on two models; `api/sony.rs` | device | one source for that timer |
| 360 Reality Audio, head tracking, listening mode [SO1] | low | no | device and cloud | not built; needs an ear photo for its best form (not verified) |
| Find Your Equalizer, Safe Listening [SO1, SO2] | low | no | app | not built; hearing data |
| Sound quality or stable link (not verified) | medium | partly: the codec is chosen on Linux; `desktop/codec.rs` | device | Windows and macOS let no app choose |
| Firmware updates | low | no; `protocol/sony/guard/lists.rs` | cloud | left out; the WF-C700N needs one before we can help it |

### Samsung Galaxy Buds (Galaxy Wearable)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient, Adaptive [SA1] | high | yes; Adaptive on Buds3 Pro, Buds4, Buds4 Pro; `protocol/galaxy/messages/noise.rs` | device | one model tried |
| Equalizer [SA4] | high | partly: presets on five models, off on eight; `protocol/galaxy/messages/send_gate.rs` | device | off after the wrong command was once sent; no second source for each model |
| Touch controls [SA4] | medium | partly: not on Buds3, Buds3 FE, Buds4, Buds4 Pro; `protocol/galaxy/messages/send_gate.rs` | device | the sources disagree |
| Voice Detect [SA1] | medium | yes where the model has it, not on the Buds3 FE; `api/galaxy_snapshot.rs` | device | hardly tried |
| Siren Detect, Adaptive Equalizer [SA1] | medium | no; `api/galaxy_snapshot.rs` | device | not built |
| 360 Audio [SA6] | medium | no; `api/galaxy_snapshot.rs` | phone | needs the phone's part |
| Fit test [SA2] | low | no | device and app | not built |
| Ring the earbuds; map [SA3] | low | partly: ring on five models; `api/session/galaxy/find.rs` | device; map: cloud | the start that is known also rings earbuds in the ear |
| Gaming mode (low latency) | low | yes on seven models; `api/galaxy_snapshot.rs` | device | one source for the others |
| Change over to the device that plays; translation [SA6: translation] | medium | no | cloud and phone | Samsung account |

Samsung has a small Windows app with battery, noise control, equalizer and touch [SA4, SA5]. Which models it takes today is not verified.

### Apple AirPods and Beats (settings of iPhone and Mac)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery | high | yes, on Linux only; `protocol/airpods/messages.rs` | device | no such link (L2CAP) on Windows; not built on macOS |
| Noise cancelling, Transparency, Off [AP1] | high | yes, on Linux; Off not on every model; `protocol/airpods/guard.rs` | device | not tried by us |
| Adaptive Audio and its level [AP2] | high | read only; `protocol/airpods/guard.rs` | device | needs a packet whose bytes differ in each source |
| Conversation Awareness, Personalized Volume [AP2] | medium | no; `api/airpods.rs` gives the reason | device | the earbuds do not report the change |
| What pressing and holding does [AP1] | medium | no; `protocol/airpods/guard.rs` | device | the sources disagree, and no report |
| Pause when taken out [AP7] | high | no: we see it and do not pause; `api/pause.rs` (Galaxy only) | app and device | not built: a small step |
| Spatial Audio, head tracking [AP4] | medium | no | phone or Mac | the sound is made there |
| Equalizer on newer models [AP7] | low | no; on Linux our sound correction | device `?` | not built |
| Hearing test, Hearing Aid [AP3] | low, but vital for some | no; `protocol/airpods/guard.rs` | phone, then device | left out: health |
| Rename, noise cancelling with one earbud, case sounds [AP1, AP7] | low | no; `protocol/airpods/guard.rs` | device | no report of the change |
| Find My: sound and map [AP6] | low | no | cloud | Apple account |
| Changes over between Apple devices (not verified) | high | no | cloud | Apple account |

An iPhone or Mac owner uninstalls nothing, as this is part of the system. We matter to those who use AirPods with Linux or Windows.

### Bose

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Modes (Quiet, Aware, own ones) | high | yes: choosing one; `api/bose_snapshot.rs` | device | never tried by us |
| Making and changing own modes [BO1, BO2] | medium | no; [bose-id-audit.md](bose-id-audit.md), "Never sent" | device | known in part from BudsLink; not ported |
| Equalizer: bass, middle, treble, presets [BO1] | medium | yes, on models where it was shown; `api/bose_offer.rs` | device | |
| Immersive Audio [BO1] | medium | partly; `api/bose_offer.rs` | device | which models: the audit |
| Shortcut on the touch strip or button [BO2] | medium | no; `api/bose_snapshot.rs` | device | not built |
| Two devices at once: on and off [BO2] | high | partly; `api/bose_offer.rs` | device | |
| Choosing or forgetting a paired device | medium | no; the audit, "Never sent" | device | can cut our own link |
| Self voice, in-ear detection, answering, power-off time [BO3, BO4] | low, set once | partly; `api/bose_offer.rs` | device | per model |
| SimpleSync with a Bose speaker, finding (not verified) | low | no | device | left out: a sound that can hurt; the other for speakers |
| CustomTune [BO4] | high, by itself | needs nothing | device | |

### JBL Headphones

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, Ambient Aware, TalkThru [JB1] | high | partly: three models, on Linux; others by Fast Pair if they have it; `protocol/jbl/models.rs` | device | three protocols, few recordings; Bluetooth LE is not built on Windows and macOS |
| Equalizer presets | high | partly: two models; `protocol/jbl/messages.rs` | device | the same |
| Own equalizer (not verified for the ordinary app) | medium | no; `protocol/jbl/guard.rs` | device | not built |
| Personi-Fi, with a hearing test [JB1, JB2] | low | no | app, then device | left out: hearing |
| Gestures [JB1] | medium | no; `protocol/jbl/guard.rs` | device | not read yet |
| Audio or video mode [JB1] | low | no; `protocol/jbl/guard.rs` | device | drops the link |
| Find My Buds, fit test [JB3] | low | no; `protocol/jbl/guard.rs` | device | never sent: a loud sound |
| Voice messages, power-off time, balance (not verified for the app) | low | no; [jbl-id-audit.md](jbl-id-audit.md) names two sources | device | not built: small |
| Relax sounds, alarm [JB1, JB3] | low | no | app | left out |

### Jabra Sound+

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, HearThrough [JA2] | high | partly: Elite 8 Active and Elite 10; `protocol/jabra/models.rs` | device | 29 models have a name and nothing else: no recording |
| Equalizer: five bands and presets [JA2] | high | partly: presets on those two; `protocol/jabra/messages.rs` | device | own bands not built |
| Buttons (MyControls) [JA3] | medium | no; `api/jabra.rs` | device | not built |
| Moments: sets for the way to work, public, private [JA1] | medium | no | app `?` | our profiles would do it |
| MySound hearing test [JA1] | low | no | app, then device | left out: hearing |
| SmartSound: changes by the surroundings [JA2] | low | no | app `?` | needs the phone |
| In-ear detection, sidetone [JA2: sidetone] | low | no; [jabra-id-audit.md](jabra-id-audit.md), "Left out" | device | in-ear is proven on the Elite 8 Active: small |
| Find my Jabra, soundscapes [JA2, JA3] | low | no | app | left out |

### Sennheiser Smart Control Plus

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling, transparency [SE1] | high | yes on six models; `protocol/sennheiser/models.rs` | device | never tried by us |
| Equalizer and presets [SE3] | high | partly: five bands on the Momentum 4; `protocol/sennheiser/messages.rs` | device | others cannot be read back, or need a command that changes on old firmware |
| Sound Check (finds a preset) [SE2] | low | no | app, with an account | not built |
| Sound Zones: settings by place [SE2] | low | no | app | needs the phone's place; profiles would do most |
| Paired devices: choose, disconnect [SE1: only from a review] | high | read only; `api/sennheiser.rs` | device | never sent: can cut our own link |
| Touch controls (not verified) | medium | no; `api/sennheiser.rs` | device | not built |
| Auto answer, smart pause, power-off time, comfort call [SE1: auto answer] | low | yes on the Momentum 4 and 5; `api/sennheiser.rs` | device | |

### Soundcore

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise cancelling and its levels [SC2] | high | partly: six models change it, nine show, 26 have only a name; `protocol/soundcore/models/rows.rs` | device | no recording of 25 models; a new protocol on the Liberty 5 Pro |
| Equalizer: 22 presets, own [SC3] | high | partly: four models; `protocol/soundcore/eq.rs` | device | refused on the Space A40 where a hearing test is stored |
| HearID hearing test [SC1] | low | no; `protocol/soundcore/guard/lists.rs` | app, then device | left out: hearing |
| Controls [SC2] | medium | partly: three models; `protocol/soundcore/messages/buttons.rs` | device | the same |
| Dual Connections [SC2] | high | read only; `api/soundcore.rs` | device | the owner's decision of 2026-11-30 |
| Gaming mode, surround sound, power-off time [SC2] | low | partly; `api/soundcore.rs` | device | per model |
| Volume limit [SC4: a heading] | low | read only; `api/soundcore.rs` | device | protects the hearing: the owner's decision |
| Finding (one review asks for it) [SC3] | low | no; `protocol/soundcore/guard/lists.rs` | device | a loud sound |

### Nothing X

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise control [NO1] | high | yes; `api/nothing.rs` | device | never tried by us |
| Equalizer: presets and three bands | high | yes on most models; `protocol/nothing/custom_eq.rs` | device | some numbers are disputed |
| Advanced equalizer: eight bands with Q, shared by QR code [NO3, NO4] | medium | no; `protocol/nothing/guard/lists.rs` | device, made in the app | not built |
| Personal Sound: hearing test [NO2] | low | no; `api/nothing.rs` | app, then device | left out: hearing |
| Gestures [NO5] | medium | yes; `protocol/nothing/gesture.rs` | device | |
| Low lag mode, dual connection [NO4] | medium | yes; not where a change restarts the device; `api/nothing.rs` | device | |
| Choosing a paired device | medium | no; `protocol/nothing/guard/lists.rs` | device | never sent |
| Find My Earbud [NO1] | low | no; `protocol/nothing/guard/lists.rs` | device | a loud sound; the sources disagree |
| Fit test, LDAC on and off (not verified) | low | no; `protocol/nothing/guard/lists.rs` | device | a test sound; a restart |

### HeyMelody (OnePlus and OPPO)

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Battery of earbuds and case [HM1] | high | yes; `api/oppo.rs` | device | 59 of 90 models are read and never changed: no owner has confirmed them |
| Noise control | high | yes on confirmed models; `api/oppo.rs` | device | the same |
| Controls: what two or three taps do [HM1] | medium | yes on confirmed models; `protocol/oppo/gestures.rs` | device | the same |
| Equalizer presets (HeyMelody's side: not verified) | high | yes on confirmed models; `api/oppo.rs` | device | |
| Own equalizer (not verified) | medium | read only; `protocol/oppo/custom_eq.rs` | device | no owner's report names it |
| Golden Sound, personal noise cancelling [HM1, HM2] | low | partly: a stored profile on and off; `api/oppo.rs` | app, then device | the test is left out: hearing |
| Hi-Res sound [HM2] | medium | read only; `api/oppo.rs` | device | restarts the link, so nothing confirms it |
| Two devices at once [HM2] | high | partly: where an owner named it; `api/oppo.rs` | device | |
| Find My Earbuds [HM2] | low | yes where an owner named it; `api/session/oppo/find.rs` | device | |
| Translation [HM2] | low | no | phone and cloud | left out |

### Google Pixel Buds

| Function | Daily use | Ours, with proof | Where | What stops us |
|---|---|---|---|---|
| Noise control, Adaptive [PB1, PB2] | high | yes; `api/pixel.rs` | device | not tried by us; recordings for the Pro and Pro 2 only |
| Equalizer: five bands, presets, balance [PB1] | medium | yes; balance on Pro and Pro 2; `protocol/pixel/eq.rs` | device | nobody has shown writes on the 2a |
| Conversation Detection, multipoint, touch [PB2] | medium | yes on Pro and Pro 2; `api/pixel_snapshot.rs` | device | the same |
| Spatial Audio [PB3] | low | no; `api/pixel_snapshot.rs` | phone | the sound is made there |
| Fit test, Hearing Wellness [PB1] | low | no; `protocol/pixel/guard/lists.rs` | device and app | hearing data |
| Choosing the assistant, Gemini [PB1] | low | no | phone and cloud | left out |
| Firmware updates [PB2] | low | no | cloud | left out |

Google has a web app for Windows, macOS and ChromeOS that also updates the firmware [PB2]. So these owners need no phone, and our gap here is small.

## 1. The ten gaps that keep most people on the maker's app

The order is our judgement: how many people have such a device, times how often they would miss the function. **Effort:** S one place, known commands; M several places or a new
screen, with a mock first; L a new part of the app for several systems, or research and real devices.

Before all ten: **settings that were never tried.** A person uninstalls only what they trust. "Report that it works" (in work) is the way to it; every gap below needs it too.

| # | Gap | Who | Effort | What is needed |
|---|---|---|---|---|
| 1 | Buttons, wheel and gestures of Logitech office mice and keyboards (MX and similar), also over Bluetooth and Unifying | Options+ | L | reading them over Bluetooth; a safe way on Unifying under Linux; taking a button over while we run (1B04) and playing the action ourselves |
| 2 | Another profile for each program, by itself | G HUB, Options+, Synapse, GG, iCUE | L (M without Wayland) | our own profiles; knowing the program in front; choosing a stored profile and not writing the memory each time |
| 3 | Macros, text, opening a program, DPI and profile buttons | the same, Akko, VIA | L (S for DPI and profile buttons where the device has them) | more actions in `dc-core/src/input_keys.rs`; a player of our own; a copy before stored macros are overwritten |
| 4 | Corsair: change anything at all | iCUE | L | the owner's decision on software mode; if yes, we must play all buttons ourselves while it lasts |
| 5 | Lights: more effects, a colour for each key, all devices together | Synapse and Chroma, iCUE, G HUB, GG, Akko | M for one colour everywhere; L for the rest | a colour command for whole devices first; for live effects a rule for lights that cannot be read back |
| 6 | Headphone equalizer that works everywhere: eight Galaxy models, Soundcore, JBL, Jabra, Sennheiser, OPPO own bands | most headphone apps | M per brand; L for our own on Windows and macOS | recordings; or our sound correction, which today is Linux only |
| 7 | Rapid Trigger, SOCD, DKS on magnetic keyboards | Akko, GG, Synapse, iCUE | M for Akko and MonsGeek; L for the others | two sources that agree for the settings of one key; the "set key trigger" command off the never-sent list; a real keyboard |
| 8 | Two devices at once: on and off, choose, forget | Sony, Bose, Sennheiser, Soundcore, Nothing | M | a rule for a change that ends our own link: ask first, reconnect, read, then say it worked |
| 9 | Touch controls and shortcuts on Bose, JBL, Jabra, Sennheiser, AirPods and the newest Galaxy Buds | their apps | M per brand | recordings of real devices; AirPods: proof by connecting again |
| 10 | Game sound: equalizer, balance of game and chat, microphone cleaning | GG Sonar, G HUB, Synapse | L | a sound engine on each system; much of it can be left to the system's tools |

**Small wins on the way (S each, all brands of headphones):** pause when AirPods are taken out (we read it already); JBL's voice messages, power-off time and balance; Jabra's in-ear detection;
the DPI and profile actions on mice that have them, where two sources agree.

## 2. Pieces that serve all brands if built once

| Piece | What it gives | Builds on | Closes |
|---|---|---|---|
| **A. Our own profiles** | a named set of settings for one or more devices, put on by hand, by shortcut or by B. "Office": noise cancelling on, white light, DPI 1000 | the settings of `api/snapshot.rs` and `dc-core/src/input.rs`, which already confirm each change | 2; also Jabra's Moments and most of Sennheiser's Sound Zones |
| **B. The program in front** | puts on a profile when a program comes to the front | A | 2 |
| **C. Actions and macros** | a button types text, opens a program, plays a macro, does a gesture | the shortcuts of `desktop/shortcuts.rs`; taking buttons over per brand | 1, 3 |
| **D. Lights together** | one colour, or off, on every device; later live effects | `InputSetting::Light` in `dc-core/src/input.rs` | 5 |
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
