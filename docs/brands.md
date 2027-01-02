# Brands

This file lists every brand device-center supports or plans to support, with its status and
roadmap. It is as of 2026-12-18.

How it relates to [devices.md](devices.md):

- `brands.md` is brand-level status and roadmap.
- `devices.md` holds per-model hardware verification (rule E2).

**Rule:** every change that adds device support updates both files.

Release 0.1.0 covers Sony (protocol v1 in the app and `dcx`, protocol v2 in `dcx` only) and Samsung
Galaxy Buds (Buds Pro in the app and `dcx`, the other 12 models in `dcx`; since 0.1.17 those have their pages in the app too). Adding a device from the app and `dcx
pair` are Linux only.

Upstream means BudsLink (`maniacx/BudsLink`), pinned at `c7d169b`. Paths below are under
`src/lib/devices/`.

**Mice and keyboards** are not in the table below; their brands, ids and sources are in [input-id-audit.md](input-id-audit.md) and
[popular-mice.md](popular-mice.md). New on 2026-12-26: **ATK, VXE and VGN** mice (Supported, Untested): battery, settings and buttons by cable and by
receiver on Windows and Linux; on macOS only the VXE R1 NK by its cable, because the others send the keys of their buttons together with their settings. On Linux a helper program
that the `.deb` installs asks them. **MCHOSE** mice (Supported, Untested): battery on all listed ones, settings on most and buttons on some, by cable and by receiver on Windows and macOS. On Linux
the helper program asks most of them and the app itself some; the A7e and two receivers are not opened there ([popular-mice.md](popular-mice.md#mchose)).
New on 2026-12-28: **ASUS ROG and TUF** mice (Supported, Untested), by cable, by their own receiver and by the ROG Omni receiver, on Linux, Windows and macOS: 42 models with their name and, where they have one, their battery; 33 of them with settings, by
model DPI stages, polling rate, debounce, straight lines, sleep, lights and the profile in use ([input-id-audit.md](input-id-audit.md#asus-rog-and-tuf)). On Linux the helper program asks the Omni receiver.
**Rapoo** mice (Supported, Untested), by cable and by their own receiver, on Windows and Linux: 89 models with their battery, 87 of them with DPI stages, polling rate, motion sync and sleep, and 64 with lift-off ([input-id-audit.md](input-id-audit.md#rapoo)).
On Linux the helper program asks them; on macOS they are listed and not opened, because their settings come together with the keys of their buttons.
**Lamzu and WLmouse** mice (Supported, Untested), by cable and by receiver, on Linux, Windows and macOS: 27 Lamzu mice from the Maya X on and 13 of WLmouse with battery, profile, DPI stages, polling rate, lift-off, straight lines, motion sync, ripple control, sleep and debounce
([input-id-audit.md](input-id-audit.md#lamzu-and-wlmouse)). The first Lamzu mice (Atlantis, Thorn, Maya, Paro) and the first wireless **Pulsar** mice (Xlite, X2, X2A, X2H and their variants, 21 models), on Windows and, with the helper program, Linux: the same but for the profile
([input-id-audit.md](input-id-audit.md#first-lamzu-mice-and-pulsar)).
**Ninjutso** TEN, TEN AIR and Sora V3 (Supported, Untested), on Windows and, with the helper program, Linux: battery; DPI stages, polling rate, lift-off and motion sync on the TEN; DPI stages, polling rate and sleep on the Sora V3; on the TEN AIR they are only shown ([input-id-audit.md](input-id-audit.md#ninjutso)). The Sora V2 is missing one
fact about its interface, and the Sora V1 a second source. **Glorious** (Supported, Untested), on Linux, Windows and macOS: Model O 3 and D 3 Wireless with battery, DPI stages, polling rate, lift-off, motion sync and sleep; 11 older wireless ones with their battery
([input-id-audit.md](input-id-audit.md#glorious)). The Model O 2 and I 2 Wireless can not be asked for anything.
**Newer Pulsar** mice (vendor 3710: X2 CrazyLight, X3, Xlite V4, Feinmann) speak three other protocols; [pulsar-mouse-linux](https://github.com/packerlschupfer/pulsar-mouse-linux) and OpenMouse have read them. Not built yet.
**Redragon** M933-ULT (Supported, Untested), on Windows and, with the helper program, Linux: battery, DPI, polling rate, lift-off, debounce, sleep, straight lines, motion sync and ripple control. **AULA** V9 and X9 series (Supported, Untested), the same way: battery, and by the cable what the buttons do. What is missing for the other mice of both
is in [input-id-audit.md](input-id-audit.md#redragon) and [the section after it](input-id-audit.md#aula).

**Game controllers** are not in the table either: only their battery is read. PlayStation, Xbox, Nintendo, 8BitDo and Flydigi, what each system tells and
what stays closed are in [controller-id-audit.md](controller-id-audit.md) (Supported, Untested).

## Status values

- **Supported**: ported, at least Untested. For a brand with several models the Models column
  says which have controls and which are only recognised.
- **In progress**: a branch is open.
- **Planned**: an upstream source exists, not ported yet.
- **Research needed**: no open protocol source is known to this project.

## Brand table

Milestone is from spec section 8 (M6 order: Galaxy Buds, AirPods/Beats, Nothing/CMF, Soundcore,
Bose, then the rest). "Later" means no milestone is set yet.

| Brand | Status | Protocol source | Transport | Milestone | Models |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Sony (protocol v1) | Supported | upstream `sony/` | RFCOMM (v1 service UUID) | M1 | [devices.md](devices.md); WH-1000XM4 Verified on Linux (owner, 2026-12-07) |
| Sony (protocol v2) | Supported (Untested) | BudsLink `sonySocketV2.js` at `c7d169b` | RFCOMM (v2 service UUID) | Before M2 (plan `2026-11-30-sony-v2`); hardware check pending | [devices.md](devices.md); ported, derived fixtures, not verified on hardware (Untested); LinkBuds Clip (settings shown, not changed), LinkBuds Fit, LinkBuds S, WF-1000XM3, WF-1000XM4, WF-1000XM5, WF-1000XM6, WF-C700N, WH-1000XM4C, WH-1000XM5, WH-1000XM6, WH-CH520, WH-CH720N; what each changes: [sony-id-audit.md](sony-id-audit.md) |
| Samsung Galaxy Buds | Supported in 0.1.0 (Untested) | upstream `galaxyBuds/` | RFCOMM (serial UUID, legacy UUID on old models) | M6 (1st) | 13 models, [devices.md](devices.md). **Controls:** Galaxy Buds Pro: the app's device page and five sub pages, and `dcx`. The other 12 models (Buds, Buds+, Buds Live, Buds Core, Buds FE, Buds2, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4, Buds4 Pro): read and changed in `dcx`, and since 0.1.17 on the same pages in the app, with what each model's status carries (the Buds, Buds+ and Live have an on/off form of the noise control, the Buds3 and later show charging only from their battery message). The equalizer preset is changed on every model but the first Buds and the Buds3 FE, low latency on ten and adaptive on three, in the app and `dcx`; find my earbuds on five, in both. What is refused: [devices.md](devices.md); not tested on hardware. Galaxy Buds Pro Verified on Linux (owner, 2026-12-07); the other models are not tested on hardware |
| Apple AirPods and Beats | Supported (Untested) | upstream `airpods/` | L2CAP PSM `0x1001` (see caveats) | M6 (2nd) | 31 models: batteries and charging; ear detection on most earbuds; noise control in the app (G135) and `dcx` on the models that have it, [airpods-id-audit.md](airpods-id-audit.md); 11 Beats on Windows and macOS over the serial port, with fewer settings, [earbuds-id-audit.md](earbuds-id-audit.md); not tested on hardware |
| Nothing and CMF | Supported (Untested) | upstream `nothingBuds/` | RFCOMM (vendor service UUID) | M6 (3rd) | 21 models (24 ids), [devices.md](devices.md). **Settings in the app and `dcx`** (`dcx status`, `dcx set <device> nothing …`): noise control, equalizer preset, own curve, gestures, enhanced bass, low latency, in-ear detection, personalised noise cancelling, spatial audio, multipoint, and battery and firmware. The app's page shows the same settings (docs/m2-mock-gaps.md, G133). Some features are disabled on some models because sources disagree ([nothing-id-audit.md](nothing-id-audit.md)). No Nothing hardware here, so nothing is Verified |
| Soundcore | Supported (Untested) | upstream `soundcore/` (the Liberty 4 NC and Liberty 5 Pro); OpenSCQ30 at `b9d2bab` and PairFree at `46e760b` and `0ebba78`, facts only, for the others | RFCOMM (per-model vendor service UUID) | M6 (4th) | 45 models. **Settings in the app and `dcx`:** Liberty 4 NC, and some settings of the Space A40, Liberty 3 Pro, P30i / R50i NC, A20i, P20i / P25i / R50i, R50i VI, Liberty 4, Liberty 5, Sport X20, Liberty 4 Pro, Life P3, V20i, Liberty Air 2 Pro, Life Dot 2 NC, Life A2 NC, Life Q30 / Q30, Life Tune, Life Q35, Life Tune Pro, Q20i, Space One, Space Q45, Space One Pro, Space 2, P31i and R60i NC. **Display only** (15): P40i, Life P2 Mini, Life Note 3S, Life Note 3, AeroClip, C50i, Liberty 2 Pro, Liberty 2 Pro+, Life Dot 2S, Life 2 Neo, Q11i, Sleep A30, A30i, Life Note C and Life Q20+. **Recognised only, sent nothing** (3): the Liberty 5 Pro uses a newer protocol, and no recording of the other 2 is published. Eight models may never be recognised, as no source shows that they list the vendor UUID. The app has their page (G131). Per model: [devices.md](devices.md); per command: [soundcore-id-audit.md](soundcore-id-audit.md). Nothing is tested on Soundcore hardware, so nothing is Verified; the volume limiter, LDAC and the host list are shown, never set |
| Bose | Supported (Untested) | BudsLink `boseBuds/` at `c7d169b` | RFCOMM (serial UUID) | M6 (5th) | 21 models, [devices.md](devices.md). **Settings changed in the app and `dcx`** (14; which ones differs per model): QuietComfort Ultra Earbuds and Headphones, both generations, QuietComfort 35, 35 II, 45, Headphones (both generations) and Earbuds (2020), Noise Cancelling Headphones 700, Ultra Open Earbuds, QuietComfort Earbuds II, Sport Earbuds. **Battery and firmware only:** 3 models. **Named only, nothing sent:** 4 models. Ids, layouts and evidence: [bose-id-audit.md](bose-id-audit.md). Nothing is tested on Bose hardware |
| Google Fast Pair (cross-brand) | Supported (Untested) | BudsLink `gfps/` at `c7d169b` | RFCOMM (Fast Pair message stream UUID) | M6 (rest); plan `2026-11-30-brand-gfps` | No model list; matched by service UUID. Any device advertising the Fast Pair message stream that no brand module claims: battery, noise control, firmware and model ID in `dcx`, as far as the device reports them; the app has a page with the same readings and the noise control modes the device accepts. Several devices report no noise control, and only Pixel Buds were seen answering it: [gfps-id-audit.md](gfps-id-audit.md). Not tested on hardware. Pixel Buds are excluded (they get their own module) |
| Google Pixel Buds | Supported (Untested) | BudsLink `googleBuds/` at `c7d169b` | RFCOMM (Maestro service UUID) | M6 (rest) | Matched by the Maestro UUID; the product id names the Pro, Pro 2 and 2a. Noise control, Volume EQ and equalizer in the app (G134) and `dcx`; so are more settings of the Pro and Pro 2, the press-and-hold modes on the Pro 2 only (G147). Captures exist for the Pro and the Pro 2 only (`pixel-id-audit.md`). The A-Series and the ones of 2020 have another service and page: [earbuds-id-audit.md](earbuds-id-audit.md) |
| OPPO and OnePlus | Supported (Untested) | upstream `opoBuds/` (the OnePlus Buds 4); private protocol notes (owner-held) for the others | RFCOMM (vendor service UUID) | M6 (rest) | 90 models: OnePlus 32 (18 confirmed, 14 unconfirmed), OPPO 58 (13 confirmed, 45 unconfirmed). **Confirmed** (an owner reported the model's settings working): `dcx` changes the settings that report names, some only where the earbuds list the command in the capabilities they report on the connection; the rest are read. **Unconfirmed**: recognised and read. On both, a setting is also changed where the maker's own app lists it for the model, where two separate public sources agree on it, or where an owner set it on a real pair and read it back ([oppo-id-audit.md](oppo-id-audit.md), "Opened by the maker's own list" and "Opened with two public sources"). Where nobody is known to have tried it on the model, the app and `dcx` say so. The app has a settings page for every confirmed model (G105), and for every unconfirmed one a page of values (G125) where only such a setting has a control. Per model: [devices.md](devices.md); per setting: [oppo-id-audit.md](oppo-id-audit.md); not tested on hardware |
| Realme | Supported (Untested) | upstream `opoBuds/`; private protocol notes (owner-held) for the others | RFCOMM (same family as OPPO and OnePlus) | M6 (rest) | 45 models: 24 confirmed, 21 unconfirmed, as for OPPO and OnePlus. Read only although confirmed: Buds Wireless 3 (`200005`). Per model: [devices.md](devices.md); per setting: [oppo-id-audit.md](oppo-id-audit.md); not tested on hardware |
| DIZO | Supported (Untested) | private protocol notes (owner-held) | RFCOMM (same family as OPPO and OnePlus) | M6 (rest) | 3 models, none confirmed: their entries carry no settings, so the app and `dcx` read the battery only. Per model: [devices.md](devices.md); not tested on hardware |
| Xiaomi and Redmi | Supported (Untested) | upstream `redmiBuds/` | RFCOMM (service UUID, challenge handshake) | M6 (rest) | 38 models: battery and firmware (two headphones: firmware only); 24 read settings; 22 change some of them; in the app and `dcx`, [xiaomi-id-audit.md](xiaomi-id-audit.md); not tested on hardware |
| Sennheiser | Supported (Untested) | upstream `senhBuds/` (numbers only) | RFCOMM (vendor service UUID) | M6 (rest) | All 8 models, the Momentum Sport seven older headphones such as the HD 450BT, the Momentum 3 and the PXC 550 and 550-II: battery and settings, in the app and `dcx`; what each reads and changes is under "Models" in [sennheiser-id-audit.md](sennheiser-id-audit.md). Not tested on hardware |
| Edifier | Supported (Untested) | upstream `edifierBuds/` (numbers only) | GATT on the earbuds' LE address (see caveats) | M6 (rest) | Listed as "Edifier headphones or earbuds" (the model is not known): batteries and firmware; noise control (read and changed) on the X5 Pro's mode group. 13 named models have their own protocol (some over RFCOMM), 19 more are asked for batteries and firmware as the maker's list says (not seen), 9 are named only, [edifier-id-audit.md](edifier-id-audit.md); not tested on hardware |
| Cambridge Audio | Supported (Untested) | upstream `cambridgeBuds/` | RFCOMM (serial UUID) | M6 (rest) | Melomania A100: battery, noise control (changed; the earbuds never say which mode is on) and mono; A100 SE, M100, P100, P100 SE and X100 use Melomania Connect controls with readback. The 1+ and Touch are identified by name only, [cambridge-id-audit.md](cambridge-id-audit.md); not tested on hardware |
| vivo and iQOO | Supported (Untested) | public projects, facts only ([vivo-id-audit.md](vivo-id-audit.md)); not in BudsLink | RFCOMM (vendor service UUID) | M6 (rest) | 43 models. **Settings in the app and `dcx`** (5, each tried on real earbuds by a public project, some settings from the maker's app alone): vivo TWS Air3 Pro, TWS 3e, TWS 4, TWS 5, TWS 5 Hi-Fi. The other 38, every iQOO model among them, are named and not read: no source that can be followed tells which version of the messages they need. Not tested by us on hardware |
| Jabra | Supported (Untested) | public projects, facts only (see the audit) | RFCOMM (serial UUID) | M6 (rest) | 26 models: batteries, firmware, the equalizer, noise control and the smaller settings that the maker's app lists for each, read and changed in the app and `dcx` (the earbuds' own batteries on the Elite 8 Active and Elite 10 only); seven more models with Qualcomm's frames: batteries and the settings that they list themselves, with the equalizer's bands as they report them, [jabra-id-audit.md](jabra-id-audit.md); not tested on hardware by us |
| SOUNDPEATS and TRUEFREE | Supported (Untested) | a public reading of the makers' apps and reports of nine real models, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (serial UUID and the whole Bluetooth name) | None | 69 models: batteries and firmware, and most settings; an own equalizer curve can be sent but not read back; in the app and `dcx`. The H3's and Air5 Pro+'s changes were tried by that project's owner, not by us |
| EarFun | Supported (Untested) | a public reading of the maker's app, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (serial UUID and the whole Bluetooth name) | None | 17 models: batteries and firmware, and most settings; an own equalizer curve can be sent but not read back; in the app and `dcx`. Nobody that we know of has tried a change. 7 more models have chips with other protocols and are not opened |
| 1MORE | Supported (Untested) | a public reading of the maker's apps, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (serial UUID and the whole Bluetooth name) | None | 46 models: batteries, firmware and most settings, equalizer presets among them, in the app and `dcx`. An owner uses the PistonBuds PRO Q30's with that project; not tried by us |
| Technics | Supported (Untested) | a public reading of the maker's app and a recording of a real EAH-AZ100E, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (the serial service of Airoha's chips, the whole name and the model id) | None | 9 models: batteries and settings, in the app and `dcx`; not tried by us |
| Moondrop | Supported (Untested) | five public projects with real earbuds and a reading of the maker's app, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (serial UUID and the whole Bluetooth name) | None | 7 models over the serial port: batteries, and noise control or equalizer presets on four; not tried by us |
| Motorola | Supported (Untested) | a public reading of the maker's app and an owner's report, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (Motorola's service UUID and the whole name) | None | 8 models: batteries with charging, and settings, in the app and `dcx`; nobody that we know of has tried a change |
| Baseus | Supported (Untested) | a public reading of the maker's app and recordings of a real one, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (serial UUID and the whole Bluetooth name) | None | 56 models over the serial port: batteries and firmware, and noise control, game mode or bass boost on 31; recorded with a real Bowie MH1, not tried by us. Not built: 83 models over Bluetooth LE, which do not say whose address they are |
| Haylou | Supported (Untested) | two projects of people who have one, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (the maker's service UUID and the whole name) | None | The S40 alone: battery, noise control, wind noise reduction, game mode and two devices. Not known: which service an S40 lists for its control channel |
| QCY | Supported (Untested) | a public reading of the maker's app and reports of real ones, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | GATT on the LE address whose advert holds the paired address, Linux only; else Google Fast Pair | Names that two products share | 133 models: batteries, firmware and settings; 61 with JieLi's chips, 72 with others. **Missing:** 10 names (among them T5, T7, T8, T13) that a product with each kind of chip has; the chip is in the advert, which our link does not pass on |
| TOZO | Supported (Untested) | a public reading of the maker's app and recordings of a real one, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | GATT on the LE address whose advert holds the paired address, Linux only; else Google Fast Pair | Models on other protocols | 63 models on TOZO's own protocol: batteries, firmware and settings; not reached: earbuds that do not advertise while they are connected (a real NC9 Pro). 9 more on Airoha's SDK, over a serial service: the battery of the leading earbud alone; their noise control is closed |
| JBL | Supported (Untested) | public projects, facts only (no BudsLink module) | GATT on the LE address named after the device, Linux only; else Google Fast Pair | M6 (rest) | **Settings in `dcx` and the app:** 65 models, listed in [jbl-id-audit.md](jbl-id-audit.md); the first of them: Live 770NC (noise control, equalizer presets, spatial sound, low-volume equalizer, balance, VoiceAware, voice prompts, automatic power off), Tune Flex 2 and Tune Buds 2 (noise control and its level, equalizer presets, balance, voice prompts), Wave Buds 2 and TUNE BUDS (noise control, balance, voice prompts). Every other JBL model is read over Fast Pair, if it has it. [jbl-id-audit.md](jbl-id-audit.md); not tested on hardware. 11 more models on Airoha's chips have a serial link on all three systems and another page: [earbuds-id-audit.md](earbuds-id-audit.md) |
| Bang & Olufsen | Research needed | battery alone, see "Searched 2027-01-01" below | Not known for settings | Later | None |
| Marshall | Research needed | three public readings of the maker's apps and measurements on two devices, see "Searched 2027-01-01" below | Bluetooth LE (GATT) on an address of its own, which asks for a second pairing | Later | Not built: each setting is a characteristic of its own, which our link cannot yet read, and most need the second pairing |
| Skullcandy | Supported (Untested) | a public reading of the maker's app and its SDK, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (Airoha's serial service and the whole name) | None | Rail and Rail ANC: battery of the leading earbud and the case, in the app and `dcx`; noise control is closed. Nobody that we know of has tried one. The maker's other models: see "Left out" there |
| Shokz | Supported (Untested) | a public reading of the maker's app, facts only ([earbuds-id-audit.md](earbuds-id-audit.md)); not in BudsLink | RFCOMM (the serial service the app takes for the model, and the whole name) | None | 24 models: batteries and firmware, and on 15 of them settings such as spatial audio, in-ear detection and noise cancelling, in the app and `dcx`. Nobody that we know of has tried one. Not built: button controls, equalizers, automatic power off |
| Huawei | Supported (Untested) | OpenFreebuds, HuaweiPods, LibreBuds and others, facts only | RFCOMM (serial UUID and the whole Bluetooth name) | M6 (rest) | 32 models: 28 change settings, 3 battery and firmware only, 1 known by name only, [huawei-id-audit.md](huawei-id-audit.md); not tested on hardware by us |
| Honor | Supported (Untested) | MFBuds, my-x5s-pro, HyperEars, EarLink, OpenFreebuds and PairFree (Honor's app), facts only | RFCOMM, as Huawei, with its own list of commands | M6 (rest) | 13 models: the CHOICE Earbuds X5 Pro and X5s Pro, Earbuds 2 SE, 2 Lite, S2, 4, X9 and X10 Pro change the noise control mode, the Earbuds 3 Pro also its level, AI awareness, gestures and wearing detection, FlyPods 3 and Magic Earbuds battery and firmware only, 2 known by name only, [huawei-id-audit.md](huawei-id-audit.md); not tested on hardware by us |
| Audeze | Supported (Untested) | audezectl, HeadsetControl and others, facts only ([headset-id-audit.md](headset-id-audit.md)) | USB dongle, not Bluetooth | None | The first Maxwell: battery, sidetone, power-off timer, equalizer preset; Maxwell 2: battery, sidetone, noise filter, equalizer preset |
| Razer | Supported (Untested) | openrazer, HaloBattery and others, facts only ([headset-id-audit.md](headset-id-audit.md)) | USB dongle, not Bluetooth | None | BlackShark V2 HyperSpeed, V3, V3 Pro and V3 X, Barracuda X Chroma: battery, sidetone, power-off timer and more; Kraken V4 Pro: battery and equalizer preset; Barracuda X (2022), Barracuda, Barracuda Pro and BlackShark V2 Pro (2023, and for PlayStation): battery, most with some settings; not tested on hardware by us |
| Astro | Supported (Untested) | eh-fifty, OpenAstroCC, HeadsetControl and others, facts only ([headset-id-audit.md](headset-id-audit.md)) | USB dongle, not Bluetooth | None | A50 of generation 3 and 4: battery, sidetone, microphone and stream levels, on generation 4 also noise gate and equalizer preset; generation 5 and A50 X: battery and balance; not tested on hardware by us |
| Audio-Technica | Research needed | None known | Not known | Later | None |
| Beyerdynamic | Research needed | None known | Not known | Later | None |
| Bowers & Wilkins | Research needed | None known | Not known | Later | None |
| boAt | Research needed | one public reading of the maker's app | five chip families, two of them behind a key | Later | What is missing: [earbuds-id-audit.md](earbuds-id-audit.md), "Looked at and not built" |
| Panasonic (other than Technics) | Research needed | None known | Not known | Later | None |

A device that matches a brand module and Fast Pair is handled by the brand module (plan `2026-11-30-brand-gfps`, Recognition).

No protocol detail is claimed for the Research needed brands. Upstream has no directory for
them.

## Transport caveats

- AirPods and Beats need L2CAP (11 Beats have fewer settings over the serial port, which is used on Windows and macOS): else `Unsupported` on Windows, reason "L2CAP not available on
  Windows" (spec sections 5.3 and 9.2). On macOS `dc-transport-macos` opens it, only once chosen for the device
  ([airpods-id-audit.md](airpods-id-audit.md), "Windows and macOS"); never tried on a Mac. Upstream connects with L2CAP PSM
  4097 as its fallback (`airpods/airpodsDevice.js`). On Linux, `dc-transport` opens PSM 4097
  (`0x1001`) directly as a packet channel (`LinkProfile::L2cap`), as MagicPodsCore and librepods
  do; not tried on a real device yet.
- Spec section 9.2 also lists "some Bose" as needing L2CAP. Upstream `boseBuds/` uses the
  serial profile only, so this is unconfirmed until the port is read.
- Edifier uses GATT, so it needs the BLE half of each backend, not RFCOMM. On Linux,
  `dc-transport` opens it (`LinkProfile::Gatt`) on the LE peer whose manufacturer data names the
  classic address, after up to 30 s of LE discovery when BlueZ has not seen it in range. Discovery
  runs at most once per connection of the device; a dropped link is tried once more on the address it had; without a peer the device shows "no Edifier
  control channel found" until it reconnects. Not tried on a real device yet. The named models with a protocol of their own use
  RFCOMM instead, except the Atom Max.
- QCY and TOZO use GATT too. Their adverts hold the paired address in a way of their own (`dc_protocol::address`); the rest is
  as for Edifier. QCY's models without JieLi's chip have the batteries, the firmware and the gestures on characteristics of their own, which the same link carries (`dc_protocol::address::Aside`). Where no such link is opened, a device that lists Google Fast Pair is read over that.
- JBL uses GATT as well, on an LE peer that is only named after the device (`LinkProfile::GattNamed`), so
  the session checks the address the device reports before it reads anything. Without that link, on
  Windows and macOS always, the device is read over Fast Pair as before, with the reason. Not tried on
  a real device yet.
- Windows (WinRT) and macOS (IOBluetooth) have a Bluetooth transport that opens RFCOMM links
  (macOS also the L2CAP link of AirPods). Every brand whose transport is RFCOMM is therefore Untested on Windows and macOS as well
  as on Linux (`devices.md`); nothing has been tried there on hardware yet. AirPods, the other Beats
  (L2CAP, not on Windows) and the Edifier models on GATT: where they are not opened, their readings say why
  ("L2CAP not available on Windows", "Bluetooth LE (GATT) devices are not supported on Windows
  yet", and the macOS equivalents; the open plan is [low-energy-plan.md](low-energy-plan.md)). Adding a device from the app or `dcx pair` is Linux only;
  Connect and Disconnect work on all three, on Windows for Bluetooth audio devices only.
- Transport is read from how each upstream socket class connects (`socketByProfile.js`,
  `socketByGatt.js`). A family marked RFCOMM opens a service UUID through the BlueZ profile
  manager.

## Searched 2027-01-01: Marshall and Bang & Olufsen

GitHub repositories and code, and the web. Not searched: Gadgetbridge (its host refused the clone) and Reddit (not reachable). Nothing was tried on hardware.

**Marshall.** Sources: marsian83/mars `a623c03`, `src/extensions/marshall/CONTEXT.md` (GPL-3.0; the Android app 3.9.2, and measured on an Emberton II speaker and a MAJOR V);
c0ffee-audio/marshall-protocol `d4fb1f0` (no licence file; the Android app 3.7.1); lakafior/marsmall `604985a`, `docs/PROTOCOL.md` (MPL-2.0; the iOS app and measurements on a MAJOR V).
They agree on the characteristics and on noise control (`0013`: 0 off, 1 noise cancelling, 2 transparency); they disagree on the equalizer presets from 8 up.
The Bluetooth LE side names the classic address in its advert (company `065A`), so the way we find a second address would work. Missing for us: a link that reads
single characteristics (these do not notify reliably), and the second pairing that all but the battery and the device information asks for, which is the owner's decision.
Needed from an owner: the model and firmware, whether BlueZ shows the characteristics without pairing, and what noise control reads in each mode.

**Bang & Olufsen.** One measurement: a Beoplay Portal answers the standard battery characteristic `2A19` without pairing (ferloom/Wireless-Device-Battery-Monitor, pull request 1063, `0b52cbf`).
The maker's published Linux source names a service `52f2589a-3d84-49d8-a8bf-8923caf382c6` and no commands. No public source has noise control or equalizer commands.
Needed from an owner: a recording of the maker's app switching noise control once each way, with the model and firmware.

## Models by family

Names come from the upstream `deviceConfigs/` folders. Where a config has no `name` field
(AirPods and Beats), the name is the comment on line 3 of the file.

<details>
<summary>Samsung Galaxy Buds (<code>galaxyBuds/</code>, 13)</summary>

- Galaxy Buds
- Galaxy Buds+
- Galaxy Buds Live
- Galaxy Buds Pro
- Galaxy Buds Core
- Galaxy Buds FE
- Galaxy Buds2
- Galaxy Buds2 Pro
- Galaxy Buds3
- Galaxy Buds3 Pro
- Galaxy Buds3 FE
- Galaxy Buds4
- Galaxy Buds4 Pro

</details>

<details>
<summary>Apple AirPods and Beats (<code>airpods/</code>, 30)</summary>

- AirPods 1st Gen, 2nd Gen, 3rd Gen
- AirPods 4th Gen, AirPods 4th Gen with ANC
- AirPods 5th Gen, AirPods 5th Gen with Wireless Charging Case
- AirPods Pro, AirPods Pro 2nd Gen, AirPods Pro 2nd Gen USB-C, AirPods Pro 3rd Gen
- AirPods Max, AirPods Max USB-C, AirPods Max 2
- Beats 360 (not in upstream), Beats Fit Pro, Beats Flex, Beats Solo 3, Beats Solo 4, Beats Solo Buds, Beats Solo Pro
- Beats Studio 3, Beats Studio Buds, Beats Studio Buds Plus, Beats Studio Pro, Beats X
- Powerbeats 3, Powerbeats 4, Powerbeats Fit, Powerbeats Pro, Powerbeats Pro 2

</details>

<details>
<summary>Nothing and CMF (<code>nothingBuds/</code>, 19)</summary>

Three pairs of files differ only in letter case (`NothingEara`/`NothingEarA`,
`CMFBudspro2`/`CMFBudsPro2`, `NothingHeadphonea`/`NothingHeadphoneA`). Each pair is listed once.

- Nothing Ear (1), Ear (2), Nothing Ear (3), Nothing Ear (3a), Nothing Ear (a), Nothing Ear
- Nothing Ear (open), Ear (Stick), Buds Pro, Neckband Pro
- Nothing Headphone (1), Nothing Headphone (a)
- CMF Buds, CMF Buds 2, CMF Buds 2a, CMF Buds 2 Plus, CMF Buds Neo, CMF Buds Pro 2
- CMF Headphone Pro

</details>

<details>
<summary>Soundcore (<code>soundcore/</code>, 2; not in BudsLink, 43)</summary>

- Settings (27): Liberty 4 NC, Space A40, Liberty 3 Pro, P30i / R50i NC, A20i, P20i / P25i / R50i, R50i VI, Liberty 4, Liberty 5, Sport X20, Liberty 4 Pro, Life P3, V20i, Liberty Air 2 Pro, Life Dot 2 NC, Life A2 NC, Life Q30 / Q30, Life Tune, Life Q35, Life Tune Pro, Q20i, Space One, Space Q45, Space One Pro, Space 2, P31i, R60i NC
- Display only (15): P40i, Life P2 Mini, Life Note 3S, Life Note 3, AeroClip, C50i, Liberty 2 Pro, Liberty 2 Pro+, Life Dot 2S, Life 2 Neo, Q11i, Sleep A30, A30i, Life Note C, Life Q20+
- Recognised only (3): Liberty 5 Pro, C30i, Vortex

From `soundcore/`: Liberty 4 NC and Liberty 5 Pro. The names and codes of the others are OpenSCQ30's.

</details>

<details>
<summary>Bose (7 in <code>boseBuds/</code>, 21 here)</summary>

- QuietComfort 35
- QuietComfort 35 II
- QuietComfort Earbuds II
- QuietComfort Ultra Earbuds
- QuietComfort Ultra Earbuds (2nd Gen)
- QuietComfort Ultra Headphones
- QuietComfort Ultra Headphones (2nd Gen)
- Not in BudsLink: Noise Cancelling Headphones 700, QuietComfort 45, QuietComfort Headphones and (2nd Gen), QuietComfort
  Earbuds (2020), Sport Earbuds, Ultra Open Earbuds and (2nd Gen), Sport Open Earbuds and (2025), SoundSport, SoundSport
  Pulse, SoundSport Free, QuietControl 30

</details>

<details>
<summary>OPPO, OnePlus, Realme and DIZO (<code>opoBuds/</code>, 6; private protocol notes, 132)</summary>

- OnePlus, confirmed (18): Buds 4, Nord Buds 4 Pro, Nord Buds 4, Buds Pro 2, Buds 3, Buds Pro 3, Nord Buds 3 Pro, Nord Buds 3, Buds Ace, Buds Clip, Buds Pro 4, Buds Pro 2R, Buds Z2, BulletsWireless Z2 ANC, Bullets Wireless Z3, Nord Buds 2, Nord Buds 2r, Nord Buds 3r
- OnePlus, unconfirmed (14): Bullets Wireless Z2, Buds, Buds Z, Buds Pro, Nord Buds, Buds N, Nord Buds CE, Buds Pro 2（轻享版）, Buds V, Buds Ace 2, Open Buds, Buds 3V, Buds Ace 3, Flow Buds
- OPPO, confirmed (13): Enco Air2 Pro, Enco Air3i, Enco Air3 Pro, Enco Air5, Enco Air5 Pro, Enco Buds, Enco Buds2, Enco Buds2 Pro, Enco Buds3 Pro, Enco Free2, Enco Free3, Enco X4, Enco X
- OPPO, unconfirmed (45): Enco Quiet, Enco M31, Enco M32, Enco M33, Enco Free, O-Free, Enco W31, Enco W51, Enco W11, Enco Air, Enco Play, Enco Air Lite, Enco W31 Lite, Enco R, Enco Air2, Enco X2, Enco Free2i, Enco Air2i, Enco Air3, Enco R Pro, Enco R2, Enco X3i, Enco Air2（新声版）, Enco X3, Enco Air3s, Enco Air4 Pro, Enco R3, Enco Air 3i, Enco Free4, Enco Air4, Enco Air4i, Enco R3 Pro, Enco Buds3 Pro+, Enco Buds3, Enco R4, Enco Air4（新声版）, Enco R5, Enco Clip, Enco X3s, Enco Free4 Dynaudio, Enco Air5s, Enco Clip2, Enco Air5s（星光版）, Enco Air4s, Enco Buds3s
- Realme, confirmed (24): Buds Air 7, Buds Air 7 Pro, Buds Air 8, Buds Wireless 3 (`200005`), Buds Wireless 5 ANC, Buds Air 3 Neo, Buds Air 3S, Buds Air 5, Buds Air 5 Pro, Buds Air6, Buds Air6 Pro, Buds Air8 Pro, Buds Clip, Buds T01, Buds T100, Buds T110, Buds T200, Buds T200x, Buds T200 Lite, Buds T300, Buds T310, Buds T500, Buds T500 Pro, Buds Wireless 3 (`050812`)
- Realme, unconfirmed (21): Buds Wireless 2S, Buds Wireless 3 Neo, Buds Wireless 6 Neo, Buds Wireless 6, Buds Wireless 6 ANC, Buds Air 3, Buds Q2s, Buds N1 Pro, Buds N1, TechLife Buds, Buds T500 Pro Harry Potter Edition, TechLife Buds T500 Pro, Buds Air 2 Neo, Buds Air, Buds Q2, Buds Air Pro, Buds Air 2, Buds Wireless 2, Buds Wireless 2 Neo, Buds Wireless Pro, Buds Air Neo
- DIZO, unconfirmed (3): Wireless, GoPods D, GoPods

From `opoBuds/`: OnePlus Buds 4, and Realme Buds Air 7, Buds Air 7 Pro, Buds Air 8, Buds Wireless 3
(`200005`) and Buds Wireless 5 ANC. Upstream has no OPPO-named model; the family name `opoBuds` and
the README disclaimer name OPPO. The others come from the private protocol notes (owner-held), which
also list speakers: they are left out, as no source gives their battery parts.

</details>

<details>
<summary>Xiaomi and Redmi (<code>redmiBuds/</code>, 32)</summary>

`RedmiTemplate.js` is a template, not a model, and is left out. `RedmiBuds8Pro.js` has the name
"Redmi Buds 6 Pro" inside it, which looks like a copy slip; it is listed under its file name.

- FlipBuds Pro
- Redmi AirDots 3 Pro, Redmi Buds SE
- Redmi Buds 3, 3 Pro
- Redmi Buds 4, 4 Active, 4 Pro
- Redmi Buds 5, 5 Pro
- Redmi Buds 6, 6 Active, 6 Lite, 6 Play, 6 Pro, 6s
- Redmi Buds 7s
- Redmi Buds 8, 8 Active, 8 Lite, 8 Pro
- Xiaomi Air SE
- Xiaomi Buds 3, 3 Pro, 3T Pro
- Xiaomi Buds 4, 4 Pro
- Xiaomi Buds 5, 5 Pro
- Xiaomi Buds 6
- Xiaomi Open Wear, Xiaomi Open Wear Pro

Not in BudsLink, named by the vendor's lists (6): Redmi Buds 8S, Xiaomi Air 5, Xiaomi Clip, Redmi Clip
Neo, Redmi Headphones Neo, Xiaomi Bone Conduction Headphones 2.

</details>

<details>
<summary>Sennheiser (<code>senhBuds/</code>, 8)</summary>

- Accentum Wireless, Accentum Plus Wireless, Accentum True Wireless
- HDB 630
- Momentum True Wireless 3, Momentum True Wireless 4
- Momentum 4 Wireless, Momentum Wireless 5 (listed as Momentum 5 Wireless)

</details>

<details>
<summary>Edifier (<code>edifierBuds/</code>, 1)</summary>

- X5 Pro

</details>

<details>
<summary>Cambridge Audio (<code>cambridgeBuds/</code>, 1)</summary>

- Melomania A100

</details>

<details>
<summary>vivo and iQOO (not in BudsLink, 43)</summary>

- Settings: vivo TWS Air3 Pro, TWS 3e, TWS 4, TWS 5, TWS 5 Hi-Fi
- Named only: the 38 other models of `crates/dc-protocol/src/vivo/models.rs`

</details>

<details>
<summary>SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, Shokz, Skullcandy, QCY and TOZO (not in BudsLink, 444)</summary>

- The tables of [earbuds-id-audit.md](earbuds-id-audit.md), which has every model with its settings

</details>

<details>
<summary>Huawei and Honor (not in BudsLink, 45)</summary>

- Settings: HUAWEI FreeBuds 3, 4, 4i, 4E, 5, 5i, 6, 6i, 7, 7i, SE, SE 2, SE 3, SE 4 ANC, SE 5 MAX, Neo, Lipstick, Lipstick 2, Pro 2, Pro 2+, Pro 3, Pro 4, Pro 5, FreeClip, FreeClip 2, FreeArc, FreeLace Pro, FreeLace Pro 2; HONOR CHOICE Earbuds X5 Pro, X5s Pro, HONOR Earbuds 2 SE, 2 Lite, S2, 3 Pro, 4, X9, X10 Pro
- Batteries and firmware: HUAWEI FreeBuds 3i, Pro, Studio; HONOR FlyPods 3, Magic Earbuds
- Named only: the 3 other models of `crates/dc-protocol/src/huawei/models.rs`

</details>

Sony models are in [devices.md](devices.md). Google Fast Pair and Pixel Buds have no
`deviceConfigs/` folder upstream, so there is no model list for them. The Pixel Buds Pro, Pro 2
and 2a are told apart by product id (`docs/pixel-id-audit.md`); any other one is a generic entry. The A-Series and the ones of 2020 are told apart by the device type
they answer (`docs/earbuds-id-audit.md`).
