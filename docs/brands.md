# Brands

This file lists every brand device-center supports or plans to support, with its status and
roadmap. It is as of 2026-12-05.

How it relates to [devices.md](devices.md):

- `brands.md` is brand-level status and roadmap.
- `devices.md` holds per-model hardware verification (rule E2).

**Rule:** every change that adds device support updates both files.

Release 0.1.0 covers Sony (protocol v1 in the app and `dcx`, protocol v2 in `dcx` only) and Samsung
Galaxy Buds (Buds Pro controls, other models recognised). Adding a device from the app and `dcx
pair` are Linux only.

Upstream means BudsLink (`maniacx/BudsLink`), pinned at `c7d169b`. Paths below are under
`src/lib/devices/`.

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
| Sony (protocol v2) | Supported (Untested) | BudsLink `sonySocketV2.js` at `c7d169b` | RFCOMM (v2 service UUID) | Before M2 (plan `2026-11-30-sony-v2`); hardware check pending | [devices.md](devices.md); ported, derived fixtures, not verified on hardware (Untested); LinkBuds Fit, LinkBuds S, WF-1000XM3, WF-1000XM4, WF-1000XM5, WF-1000XM6, WF-C700N, WH-1000XM5, WH-1000XM6, WH-CH720N; ten-band EQ and noise-adaptation noise-control writes are not ported |
| Samsung Galaxy Buds | Supported in 0.1.0 (Untested) | upstream `galaxyBuds/` | RFCOMM (serial UUID, legacy UUID on old models) | M6 (1st) | 13 models, [devices.md](devices.md). **Controls:** Galaxy Buds Pro only (the app's device page and five sub pages, and `dcx`). **Recognised only:** Galaxy Buds, Buds+, Buds Live, Buds Core, Buds FE, Buds2, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4, Buds4 Pro: detected, no reading or setting, they pair as normal audio devices. Galaxy Buds Pro Verified on Linux (owner, 2026-12-07); the other models are not tested on hardware |
| Apple AirPods and Beats | Supported (Untested) | upstream `airpods/` | L2CAP PSM `0x1001` (see caveats) | M6 (2nd) | 30 models: batteries and charging; noise control (read, and changed in `dcx` only) on the models that have it, [airpods-id-audit.md](airpods-id-audit.md); not tested on hardware |
| Nothing and CMF | Supported (Untested) | upstream `nothingBuds/` | RFCOMM (vendor service UUID) | M6 (3rd) | 19 models (22 ids), [devices.md](devices.md). **Settings in `dcx` only** (`dcx status`, `dcx set <device> nothing …`): noise control, equalizer preset, enhanced bass, low latency, in-ear detection, personalised noise cancelling, spatial audio, multipoint, and battery and firmware. The app lists the device with its battery and link and points at `dcx` (docs/m2-mock-gaps.md, G100). Some features are disabled on some models because sources disagree ([nothing-id-audit.md](nothing-id-audit.md)). No Nothing hardware here, so nothing is Verified |
| Soundcore | Supported (Untested) | upstream `soundcore/` | RFCOMM (per-model vendor service UUID) | M6 (4th) | Liberty 4 NC: controls in `dcx`; the app lists it (device page and battery, no controls: the mock has no Soundcore screens yet). Liberty 5 Pro: recognised only, it uses a newer protocol. Nothing is tested on Soundcore hardware, so nothing is Verified; the volume limiter, LDAC and the host list are shown, never set |
| Bose | Supported (Untested) | BudsLink `boseBuds/` at `c7d169b` | RFCOMM (serial UUID) | M6 (5th) | 7 models, [devices.md](devices.md). **Settings in `dcx`:** QuietComfort Ultra Earbuds, QuietComfort 35, QuietComfort 35 II. **Battery, firmware and what else they report, no settings:** QuietComfort Earbuds II, QuietComfort Ultra Earbuds (2nd Gen), QuietComfort Ultra Headphones and (2nd Gen). Ids and layouts: [bose-id-audit.md](bose-id-audit.md). Nothing is tested on Bose hardware |
| Google Fast Pair (cross-brand) | Supported (Untested) | BudsLink `gfps/` at `c7d169b` | RFCOMM (Fast Pair message stream UUID) | M6 (rest); plan `2026-11-30-brand-gfps` | No model list; matched by service UUID. Any device advertising the Fast Pair message stream that no brand module claims: battery, noise control, firmware and model ID in `dcx`, as far as the device reports them; the app lists battery and link only. Several devices report no noise control, and only Pixel Buds were seen answering it: [gfps-id-audit.md](gfps-id-audit.md). Not tested on hardware. Pixel Buds are excluded (they get their own module) |
| Google Pixel Buds | Supported (Untested) | BudsLink `googleBuds/` at `c7d169b` | RFCOMM (Maestro service UUID) | M6 (rest) | One entry, Pixel Buds, matched by the Maestro UUID; settings in `dcx` only. Listed in the app with battery. Captures exist for the Pro and the Pro 2 only (`pixel-id-audit.md`) |
| OPPO and OnePlus | Supported (Untested) | upstream `opoBuds/`; private protocol notes (owner-held) for the Nord Buds 4 and 4 Pro | RFCOMM (vendor service UUID) | M6 (rest) | 3 OnePlus models: Buds 4 (BudsLink), Nord Buds 4 and Nord Buds 4 Pro (private protocol notes: noise control, equalizer preset, in-ear detection, spatial audio and dynamic bass change; dual connection, high-res audio on the Pro and dynamic bass on the Nord Buds 4 are read only; no game mode or bass level). No OPPO model yet. Settings in `dcx` only, [oppo-id-audit.md](oppo-id-audit.md); not tested on hardware |
| Realme | Supported (Untested) | upstream `opoBuds/` | RFCOMM (same family as OPPO and OnePlus) | M6 (rest) | 5 models: Buds Air 7, Air 7 Pro, Air 8, Wireless 3 (read only), Wireless 5 ANC. Settings in `dcx` only, [oppo-id-audit.md](oppo-id-audit.md); not tested on hardware |
| Xiaomi and Redmi | Supported (Untested) | upstream `redmiBuds/` | RFCOMM (service UUID, challenge handshake) | M6 (rest) | 32 models: battery and firmware; six read settings; the Redmi Buds 6 Play changes its equalizer preset, low latency and gestures, in `dcx` only, [xiaomi-id-audit.md](xiaomi-id-audit.md); not tested on hardware |
| Sennheiser | Supported (Untested) | upstream `senhBuds/` (numbers only) | RFCOMM (vendor service UUID) | M6 (rest) | 6 of 8 models: battery; the Momentum 4 Wireless reads noise cancelling, adaptive and anti-wind and changes the first two, in `dcx` only, [sennheiser-id-audit.md](sennheiser-id-audit.md); HDB 630 and Momentum Wireless 5 have one source and are left out; not tested on hardware |
| Edifier | Supported (Untested) | upstream `edifierBuds/` (numbers only) | GATT on the earbuds' LE address (see caveats) | M6 (rest) | Listed as "Edifier headphones or earbuds" (the model is not known): batteries and firmware; noise control (read, and changed in `dcx` only) on the X5 Pro's mode group, [edifier-id-audit.md](edifier-id-audit.md); not tested on hardware |
| Cambridge Audio | Supported (Untested) | upstream `cambridgeBuds/` | RFCOMM (serial UUID) | M6 (rest) | Melomania A100: battery, and noise control and mono in `dcx` only, [cambridge-id-audit.md](cambridge-id-audit.md); not tested on hardware |
| Jabra | Research needed | None known | Not known | Later | None |
| JBL and Harman | Research needed | None known | Not known | Later | None |
| Bang & Olufsen | Research needed | None known | Not known | Later | None |
| Marshall | Research needed | None known | Not known | Later | None |
| Skullcandy | Research needed | None known | Not known | Later | None |
| Shokz | Research needed | None known | Not known | Later | None |
| Huawei FreeBuds | Research needed | None known | Not known | Later | None |
| Audio-Technica | Research needed | None known | Not known | Later | None |
| Beyerdynamic | Research needed | None known | Not known | Later | None |
| Bowers & Wilkins | Research needed | None known | Not known | Later | None |
| Technics and Panasonic | Research needed | None known | Not known | Later | None |

A device that matches a brand module and Fast Pair is handled by the brand module (plan `2026-11-30-brand-gfps`, Recognition).

No protocol detail is claimed for the Research needed brands. Upstream has no directory for
them.

## Transport caveats

- AirPods and Beats need L2CAP: `Unsupported` on Windows, reason "L2CAP not available on
  Windows" (spec sections 5.3 and 9.2), and on macOS, reason "L2CAP devices are not supported on macOS
  yet" (IOBluetooth has L2CAP; device-center does not use it yet). Upstream connects with L2CAP PSM
  4097 as its fallback (`airpods/airpodsDevice.js`). On Linux, `dc-transport` opens PSM 4097
  (`0x1001`) directly as a packet channel (`LinkProfile::L2cap`), as MagicPodsCore and librepods
  do; not tried on a real device yet.
- Spec section 9.2 also lists "some Bose" as needing L2CAP. Upstream `boseBuds/` uses the
  serial profile only, so this is unconfirmed until the port is read.
- Edifier uses GATT, so it needs the BLE half of each backend, not RFCOMM. On Linux,
  `dc-transport` opens it (`LinkProfile::Gatt`) on the LE peer whose manufacturer data names the
  classic address, after up to 30 s of LE discovery when BlueZ has not seen it in range. Discovery
  runs at most once per connection of the device; without a peer the device shows "no Edifier
  control channel found" until it reconnects. Not tried on a real device yet. The NeoBuds Pro 3 answers the same frames over RFCOMM (marcwgls), which
  this app does not open.
- Windows (WinRT) and macOS (IOBluetooth) have a Bluetooth transport that opens RFCOMM links
  only. Every brand whose transport is RFCOMM is therefore Untested on Windows and macOS as well
  as on Linux (`devices.md`); nothing has been tried there on hardware yet. AirPods and Beats
  (L2CAP) and Edifier (GATT) stay Linux only: on Windows and macOS their readings say why
  ("L2CAP not available on Windows", "Bluetooth LE (GATT) devices are not supported on Windows
  yet", and the macOS equivalents). Adding a device from the app or `dcx pair` is Linux only;
  Connect and Disconnect work on all three, on Windows for Bluetooth audio devices only.
- Transport is read from how each upstream socket class connects (`socketByProfile.js`,
  `socketByGatt.js`). A family marked RFCOMM opens a service UUID through the BlueZ profile
  manager.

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
- Beats Fit Pro, Beats Flex, Beats Solo 3, Beats Solo 4, Beats Solo Buds, Beats Solo Pro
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
<summary>Soundcore (<code>soundcore/</code>, 2)</summary>

- Soundcore Liberty 4 NC
- Soundcore Liberty 5 Pro (recognised only)

</details>

<details>
<summary>Bose (<code>boseBuds/</code>, 7)</summary>

- QuietComfort 35
- QuietComfort 35 II
- QuietComfort Earbuds II
- QuietComfort Ultra Earbuds
- QuietComfort Ultra Earbuds (2nd Gen)
- QuietComfort Ultra Headphones
- QuietComfort Ultra Headphones (2nd Gen)

</details>

<details>
<summary>OPPO, OnePlus and Realme (<code>opoBuds/</code>, 6; private protocol notes, 2)</summary>

- OnePlus Buds 4
- OnePlus Nord Buds 4, OnePlus Nord Buds 4 Pro (from private protocol notes, owner-held)
- Realme Buds Air 7, Realme Buds Air 7 Pro, Realme Buds Air 8
- Realme Buds Wireless 3, Realme Buds Wireless 5 ANC

Upstream has no OPPO-named model. The family name `opoBuds` and the README disclaimer name OPPO.
The private protocol notes list 143 entries of the family; only these two are taken so far.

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

</details>

<details>
<summary>Sennheiser (<code>senhBuds/</code>, 8)</summary>

- Accentum Wireless, Accentum Plus Wireless, Accentum True Wireless
- HDB 630 (not supported: one source)
- Momentum True Wireless 3, Momentum True Wireless 4
- Momentum 4 Wireless, Momentum Wireless 5 (not supported: one source)

</details>

<details>
<summary>Edifier (<code>edifierBuds/</code>, 1)</summary>

- X5 Pro

</details>

<details>
<summary>Cambridge Audio (<code>cambridgeBuds/</code>, 1)</summary>

- Melomania A100

</details>

Sony models are in [devices.md](devices.md). Google Fast Pair and Pixel Buds have no
`deviceConfigs/` folder upstream, so there is no model list for them. Pixel Buds are one generic
entry until captures show per-model differences.
