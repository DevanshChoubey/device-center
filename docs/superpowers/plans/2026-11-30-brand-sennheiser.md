# Sennheiser: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Sennheiser headset or earbud that advertises the vendor service UUID
`a2129ff3-081b-4c45-8afe-469d9c4842ec` gets a running session. `dc` lists it, shows battery
(single, or L/R/case), charging, wear state and firmware on every covered model, and on the
Momentum 4 and HDB 630 shows and sets noise control (ANC on/off, adaptive, anti-wind, noise level),
audio mode, five-band EQ, bass boost, crossfeed (HDB 630), sidetone, comfort call, pause on
transparency, on-head detection, smart pause, auto answer and auto power off, and shows the codec.
Each value carries its freshness; each write is applied only once the device confirms it (A5).
The app lists the device with battery and connection and says "settings are not in the app yet",
as Sony v2 does. No new screen.

**Architecture:**
- `dc-protocol::sennheiser` is a new pure codec: model table and caps (`model.rs`), frame codec
  (`frame.rs`, `FF 03 len vendor cmd payload`, no checksum), messages and requests
  (`message.rs`, `request.rs`), values (`values.rs`) and a scrubber (`scrub.rs`).
- Recognition is by service UUID only (upstream `isSenhBuds`). The model is learned **after
  connect** from the model-id reply (`0x1206 → 0x1306`), so `Kind::Sennheiser { profile }` carries
  no model; the session publishes model, class and parts once the device names itself.
- `dc-api::session::sennheiser` runs the session over `Transport` (one request in flight, as
  upstream's queue), with confirmed writes. `dc-api::sennheiser_snapshot` holds
  `SennheiserReadings` and `SennheiserSetting`, mirroring `galaxy_snapshot.rs`.
- `dc-cli` gains `dc set <id> sennheiser …` (`args_sennheiser.rs`) and a status section
  (`render_sennheiser.rs`).

**Tech Stack:** as Galaxy: Rust 1.100, tokio, clap, thiserror, proptest, cargo-nextest,
cargo-fuzz. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`: §5.2 (protocol crate), §5.4
(writes), §6 (testing), §8 (M6 brands). Rules: `docs/engineering-rules.md`. Templates:
`docs/superpowers/plans/2026-11-30-galaxy-buds.md`, `docs/superpowers/plans/2026-11-30-sony-v2.md`.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Files (paths under
`src/lib/devices/senhBuds/` unless noted):
- `senhBudsConfig.js` (opcodes, vendors, codec map) — cited as `Config.js:<line>`
- `senhBudsSocket.js` (frames, queue, parsers, setters) — cited as `Socket.js:<line>`
- `senhBudsDevice.js` (UUID, UI wiring) — cited as `Device.js:<line>`
- `deviceConfigs/{MomentumWireless5,MomentumWireless4,MomentumTrueWireless4,HDB630,AccentumWireless,AccentumTrueWireless,AccentumPlusWireless,MomentumTrueWireless3}.js`
  — cited as `<Model>.js:<line>`
- `src/lib/devices/deviceUtils.js` (`booleanFromByte`, `isValidByte`)
- `src/lib/widgets/sliderBin.js:60-65` (slider range 0..100)
- `src/preferences/devices/senhBuds/configureWindow.js` (auto-power-off labels, sidetone range)
- `src/lib/socketByProfile.js:40` (RFCOMM by profile UUID, generic)

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `brand-sennheiser` at c9a8ba1 (= `main` after PR #12). Work on branch
`brand-sennheiser` (task branches off it, PRs into it).

## Models covered

Upstream model list: `Config.js:11-19` (`SenhBudsModelList`). Ids are matched as upstream does:
first space-separated token of the ASCII model-id reply, `model.id` contained in it
(`Socket.js:501-518`).

| Model | Id token | Form | Battery | Controls in dc |
| :--- | :--- | :--- | :--- | :--- |
| Momentum Wireless 4 | `M4AEBT` | headband | single | full set (below) |
| HDB 630 | `HDBT` | headband | single | full set + crossfeed + audio mode `peq` read |
| Momentum Wireless 5 | `M5AEBT` | headband | single | none (read-only basics) |
| Momentum True Wireless 4 | `MTW4` | earbuds | L, R, case | none (read-only basics) |
| Accentum Wireless | `ACAEBT` | headband | single | none (read-only basics) |
| Accentum True Wireless | `ATW1` | earbuds | L, R, case | none (read-only basics) |
| Accentum Plus Wireless | `ACPAEBT` | headband | single | none (read-only basics) |

"Read-only basics" = battery, charging, wear state, firmware, codec where reported. Upstream gives
those five models no features beyond battery (their feature blocks are commented out); we do not
invent any (A10).

**Deliberately left out (and why):**
- **Momentum True Wireless 3** (`MomentumTrueWireless3.js`): not in `SenhBudsModelList`
  (`Config.js:11-19`), so upstream never matches it. Listed as a follow-up.
- **PEQ** (parametric EQ: frequency/gain/Q/filter/pre-gain, `Socket.js:885-1041`, HDB 630): five
  coupled values per band and an upstream endianness mismatch on pre-gain (RET big-endian at
  `:1004`, NOTI little-endian at `:1016`). Needs a capture before porting. Follow-up.
- **EQ preset writes**: upstream applies a preset as N single-band writes (`Device.js:828`); that
  is N confirmations and a partially-applied state on failure. dc writes one band at a time and
  shows the matched preset name read-only. Follow-up.
- **Paired-device list, connect, disconnect, remove** (`Socket.js:1250-1378`): remove is a
  sensitive unpair, the list carries other devices' names and addresses (privacy), and upstream
  sends `0x1400` where `0x1401` is meant (`:1295-1299`). Follow-up.
- **Serial number** (QCOM vendor `0x001D`, `0x0003`, `Socket.js:618`): never sent. It is a
  personal identifier and nothing in dc needs it.
- **Ring / find** (`0x2C01`/`0x2C02`): disabled upstream; sensitive (A4). Follow-up.
- **Transparency type 1** noise control: not implemented upstream (`Device.js:542-544`).
- **EQ config** (`0x1004`-family, `Socket.js:810`): upstream only logs it.
- **Comfort state in the ANC-mode payload** (`Socket.js:735-746`, byte 3): decoded, not exposed;
  upstream shows no control for it.

## Shared files (every file outside the brand's own modules)

One-line-ish, additive edits only:
- `crates/dc-core/src/device.rs` — `Brand::Sennheiser` variant (Task 5)
- `crates/dc-app/src/view/device.rs` — `brand_label` arm (Task 5)
- `crates/dc-app/src/view/add.rs` — `ArtKind` / `ToneKind` arms (Task 5)
- `crates/dc-app/src/view/galaxy/page.rs` — `Setting::Sennheiser(_)` compile arm (Task 6)
- `crates/dc-cli/src/pair.rs` — brand label arm (Task 5)
- `crates/dc-protocol/src/lib.rs` — `pub mod sennheiser;` (Task 1)
- `crates/dc-protocol/src/model.rs` — `SENNHEISER_UUID` constant (Task 1)
- `crates/dc-api/src/lib.rs` — `mod sennheiser_snapshot;` + re-exports (Task 6)
- `crates/dc-api/src/manager.rs` — `Kind::Sennheiser` + arms in `of`, `unreadable`, `snapshot`,
  `protocol_header`, `session_of`, `upsert` (Task 6)
- `crates/dc-api/src/manager/supervisor.rs` — `SessionKind::Sennheiser` + arms (Task 6)
- `crates/dc-api/src/snapshot.rs` — `sennheiser` field, `Setting::Sennheiser`, `make_stale` arm,
  `not_connected` literal (Task 6)
- `crates/dc-api/src/session/mod.rs` — `pub(crate) mod sennheiser;` (Task 6)
- `crates/dc-api/src/session/sony_v1/write.rs`, `session/galaxy/write.rs` — `Setting::Sennheiser(_)`
  compile arms (refuse as not on model) (Task 6)
- `crates/dc-api/src/pairing.rs` — `recognise` arm (Task 6)
- `crates/dc-api/src/frames.rs` — `PROTOCOL_SENNHEISER`, `TapScrubber::Sennheiser` (Task 4)
- `crates/dc-api/src/testing.rs` — `protocol: sennheiser` header (Task 6)
- `crates/dc-cli/src/args.rs`, `main.rs`, `render.rs`, `select.rs` — one variant / arm each (Task 9)
- `fuzz/Cargo.toml` — `[[bin]] sennheiser_frame` (Task 2)
- `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`,
  `docs/m1-follow-ups.md`, `CHANGELOG.md` (Task 10)

## Interface requests

Recorded as rows in `docs/interface-requests.md` (format `| Date | From task | Crate | Request |
Decision |`) by the task that makes the change; the owner decides:

1. **dc-core: `Brand::Sennheiser`.** New enum variant. Every brand in M6 adds one; coordinate so
   the eleven variants land in one merge (owner question 5).
2. **dc-api: a session may set `model`, `class` and `parts` after connect.** Today these come from
   recognition before the session starts. For Sennheiser they come from the model-id reply. The
   identity, once read, is kept for the manager's lifetime (across reconnects) so a disconnected
   device still shows its model with `NotConnected` readings.
3. **dc-api: `DeviceSnapshot::sennheiser: Option<SennheiserReadings>`, `Setting::Sennheiser(SennheiserSetting)`**,
   new public types `SennheiserReadings`, `SennheiserSetting`, `SennheiserAudioMode`,
   `AntiWind`, `Crossfeed`, `SennheiserCodec`, `Wear`, `AutoPowerOff` (re-exported from dc-api so
   front ends import only dc-api/dc-core).
4. **dc-protocol: new public module `sennheiser` and `model::SENNHEISER_UUID`.**
5. **dc-api: `frames::PROTOCOL_SENNHEISER = "sennheiser"`** and the matching `protocol:` header in
   replay/record fixtures.

**Transport: no request.** RFCOMM on a vendor service UUID is `LinkProfile::Rfcomm { service }`
through the existing BlueZ Profile1 path; upstream opens it generically (`socketByProfile.js:40`).
Windows/macOS follow whatever the existing RFCOMM-by-UUID path returns today.

## Calls made in this plan (owner to check)

1. **Model after connect.** Upstream recognises by UUID and identifies the model only from the
   model-id reply (`Device.js:19-24`, `Socket.js:496-518`). Before first connect the snapshot is
   `brand: Some(Sennheiser)`, `model: None`, `settings: CliOnly`. The app's home list shows only
   devices with a model (`view/home.rs:183`), so a never-connected Sennheiser is **not** in the app
   list until its first connect. The CLI lists it as "Sennheiser, model not read yet". Owner
   question 1.
2. **Pairing recognition returns `None` (Checking)** for `Kind::Sennheiser`: we cannot name the
   model before connect. Owner question 2 (`Recognition::Brand`?).
3. **Unknown model id** (reply parses but no table entry): every reading `ModelNotRecognised`,
   settings `NotSupported`, the raw token is not logged (it is not personal, but keep logs minimal).
   **No model-id reply in 5 s:** readings `NoReply`; a late reply still starts init.
4. **Momentum Wireless 5 included** although upstream's config keys its id as `modalais` (typo,
   `MomentumWireless5.js`), so upstream never matches it. We match `M5AEBT` as intended. Recorded as
   a deviation. Owner question 3.
5. **Frame resync.** Upstream's extractor re-scans for `FF 03` *inside* a frame (`Socket.js:164-175`).
   We trust the length field: a payload containing `FF 03` (e.g. EQ gains −0.1 dB then +0.3 dB =
   `ff 03`) decodes whole. Bytes before a header are skipped and counted; a length over
   `MAX_PAYLOAD = 1024` is `TooLong` and we resync at the next `FF 03`. Deviation; Review Focus.
6. **Exact lengths (A8).** Upstream checks only minimums. We require exact lengths (Sony v2
   precedent); every one is a hardware-checklist item:

   | Message | Exact payload length |
   | :--- | :--- |
   | battery level / battery status | 1 (single) or 3 (earbuds); protocol accepts 1..=3, dc-api checks per model |
   | in-ear state | 1 (headband) or 2 (earbuds) |
   | firmware | 6 |
   | ANC mode | 6 |
   | audio mode | 2 |
   | EQ bands | 5 |
   | auto power off | 3 |
   | ANC on/off, levels, crossfeed, codec, every boolean | 1 |
   | model id | ≥ 1 ASCII bytes, first token before `0x20` |

7. **Values.**
   - Battery > 100 → `InvalidValue`. On earbuds a bud or case level `0` → `NotReported` (upstream
     treats 0 as absent, `Socket.js:631-650`); a single-battery `0` is 0%.
   - Battery status `1` → charging, `0` → not charging, anything else → `None` (upstream says
     "discharging" for anything ≠ 1, `Socket.js:651`; we do not guess). Charging comes from the
     latest status on this link; the battery reading's freshness is the level's.
   - Noise level `0..=100` (`sliderBin.js:60-65`), > 100 → `InvalidValue`.
   - Sidetone `0..=4` (`MomentumWireless4.js` `sideTone: 5`, `configureWindow.js` range
     `[0, sideTone-1]`).
   - EQ gains: tenths of a dB as `i8`, `-60..=60` (`range: 6`), no floats (A8).
   - Auto power off: exactly 0 / 900 / 1800 / 3600 s → `Never / Min15 / Min30 / Min60`; anything
     else `InvalidValue` (upstream floors to minutes, `Socket.js:1212`).
   - Booleans: `0`/`1` only, else `InvalidValue` (`deviceUtils.js` `booleanFromByte` → null).
   - Open enums carry `Unknown(raw)` (A3): `Wear`, `SennheiserAudioMode`, `AntiWind`, `Crossfeed`,
     `SennheiserCodec`.
8. **Init order** (ours; upstream `Socket.js:520-598`, minus left-out items): model id → register
   notifications → firmware → battery level → battery status → in-ear state → then, per caps: ANC
   status → ANC mode → transparency level → audio mode → EQ band GET `[00]` once → bass boost →
   crossfeed → sidetone → comfort call → pause on transparency → in-ear setting → smart pause →
   auto answer → auto power off → codec.
   - **EQ read is one GET `[00]`** and expects all five gains (`_parseEqBand` decodes the whole
     payload, `Socket.js:845`); upstream sends one GET per index (`:824`). Deviation; checklist
     item "does `[00]` return all five bands?".
   - **Pause on transparency is read**; upstream never reads it because of the `transparencyPause`
     typo (`Socket.js:574`). Deviation.
9. **One SET per write, never retried.** The ANC toggle: dc sets `Anc(bool)` and `Adaptive(bool)`
   as separate settings; upstream's "NC" button sends two frames (`Device.js:749-769`).
10. **No owner hardware task**: the owner has no Sennheiser device. The checklist goes in
    `docs/devices.md`; the brand is "Supported (Untested)".

## Global Constraints

- Rules: `CLAUDE.md` and `docs/engineering-rules.md` bind every task.
- Gates per task: `cargo fmt --check`;
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
  `cargo nextest run --workspace`; `cargo deny check`;
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`. Locally run the targeted crate's
  tests; full gates run on the task PR's CI.
- `dc-protocol` stays pure: no I/O, no tokio, no logging, no floats. Bounded allocation (D5):
  `MAX_PAYLOAD = 1024`; the decoder buffer never exceeds `MAX_PAYLOAD + 8 + 1024`.
- Library crates: no `unwrap`/`expect`/`panic!`/`todo!`, no `unsafe`, `thiserror`, documented
  public items, `#![forbid(unsafe_code)]` unchanged.
- A3: no `_ =>` over domain enums (`Brand`, `Kind`, `SessionKind`, `Setting`, `SennheiserSetting`,
  `Message`, `Request`, and the value enums). Use explicit arms.
- A5: a reading changes on a write only when the device confirms the value; no optimistic state,
  no resend.
- A6: every expected value in a test carries `// derived-upstream: <file>:<lines>, c7d169b` or
  `// derived-doc: …`. Never copy our own output.
- D7: no address or device name in logs or errors; the scrubber masks serial and paired-device
  payloads in `dc record` output.
- E4: never delete, ignore or loosen a test.
- G: every ported file opens with
  `// Ported from BudsLink src/lib/devices/senhBuds/<file>.js (c7d169b), GPL-3.0-or-later.`
  plus any deviation lines; deviations are recorded in `docs/upstream-sync.md`.
- Commits: `git commit -s` as DevanshChoubey <devanshchoubey@gmail.com>, no other trailers.

## Review Focus

- **Length trust vs upstream resync** (Call 5): proptest that arbitrary payloads containing
  `ff 03` round-trip; a test that a garbage prefix is skipped and counted.
- **Error-reply class:** `(cmd & 0x0180) == 0x0180` → `ErrorReply { request: cmd & !0x0180 }`
  (`Socket.js:96-97`). Check it never shadows a NOTI (`cmd | 0x0080`) or RET (`cmd | 0x0100`).
- **Model-after-connect** (Interface request 2): the snapshot never shows a model before the
  reply; a reconnect keeps the model but readings are `NotConnected` until re-read (A1).
- **Exact lengths** (Call 6): short or long payloads are `InvalidValue`/ignored, never partially
  applied. ANC mode 2-byte echoes are `TooShort` and ignored, not mis-read.
- **Write confirmation:** a differing read-back or an error reply is `NotConfirmed`; no second SET.
- **Privacy:** the serial GET is never sent (grep the session); the scrubber masks `0x0103` (QCOM)
  and `0x1501` payloads.

## Wire reference (all in vendor `0x0495`, `Config.js:21-24, 31-209`)

Frame: `ff 03 <len u16 BE> <vendor u16 BE> <cmd u16 BE> <payload>`; total = len + 8
(`Socket.js:19, 113-128, 149-182`). Reply = `cmd | 0x0100`, NOTI = GET `| 0x0080`, error =
`cmd | 0x0180`.

| Item | GET → RET | SET → RET | NOTI |
| :--- | :--- | :--- | :--- |
| model id | `1206 → 1306` | – | – |
| register notifications | – | `0007 [id]` (setup, not confirmed) | – |
| firmware | `1202 → 1302` | – | – |
| battery level | `0603 → 0703` | – | `0683` |
| battery status | `0602 → 0702` | – | `0682` |
| in-ear state | `0402 → 0502` | – | `0482` |
| ANC on/off | `1a05 → 1b05` | `1a04 → 1b04` | `1a85` |
| ANC mode (wind/comfort/adaptive) | `1a01 → 1b01` | `1a00 [mode,val] → 1b00` | `1a81` |
| noise level | `1a03 → 1b03` | `1a02 → 1b02` | `1a83` |
| audio mode | `0804 → 0904` | `0803 [00,mode] → 0903` | `0884` |
| EQ band | `1002 [idx] → 1102` | `1001 [idx,gain] → 1101` | `1082` |
| bass boost | `1009 → 1109` | `1008 → 1108` | `1089` |
| crossfeed | `2e01 → 2f01` | `2e00 → 2f00` | `2e81` |
| sidetone | `0806 → 0906` | `0805 → 0905` | – |
| comfort call | `0815 → 0915` | `0814 → 0914` | – |
| pause on transparency | `1801 → 1901` | `1800 → 1900` | – |
| on-head detection | `0401 → 0501` | `0400 → 0500` | – |
| smart pause | `080d → 090d` | `080c → 090c` | – |
| auto answer | `080b → 090b` | `080a → 090a` | – |
| auto power off | `0601 [00] → 0701` | `0600 [00,hi,lo] → 0700` | – |
| codec | `0800 → 0900` | – | `0880` |

The implementer re-checks every opcode against `Config.js` and cites the line in the code.

---

## Task graph

```
T1 models ─┐
T2 frame ──┼─> T3 messages ─> T4 scrubber ─┐
T5 brand ──┼───────────────────────────────┼─> T6 dc-api wiring ─> T7 session reads ─> T8 writes ─> T9 CLI ─> T10 docs
           └───────────────────────────────┘
```

T1, T2 and T5 run in parallel. T3 needs T1+T2. T4 needs T3. T6 needs T1, T3, T4, T5.

---

### Task 1: model table, caps, presets, UUID (dc-protocol)

**Depends on:** nothing. **Parallel with:** T2, T5.

**Files:**
- Create: `crates/dc-protocol/src/sennheiser/mod.rs`, `crates/dc-protocol/src/sennheiser/model.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod sennheiser;`), `crates/dc-protocol/src/model.rs`
  (`pub const SENNHEISER_UUID: Uuid128`)

**Interfaces:**
```rust
pub const SENNHEISER_UUID: Uuid128; // a2129ff3-081b-4c45-8afe-469d9c4842ec, Device.js:19
pub struct SennheiserModel { pub id: &'static str, pub name: &'static str, pub form: Form, pub caps: Caps, pub notifications: &'static [u8] }
pub enum Form { Headband, Earbuds }
pub struct Caps { pub noise_control: bool, pub adaptive: bool, pub anti_wind: bool, pub audio_modes: &'static [SennheiserAudioMode],
                  pub eq: Option<EqCaps>, pub bass_boost: bool, pub crossfeed: bool, pub sidetone_levels: u8, pub comfort_call: bool,
                  pub pause_on_transparency: bool, pub on_head_detection: bool, pub smart_pause: bool, pub auto_answer: bool,
                  pub auto_power_off: &'static [AutoPowerOff], pub codec: bool }
pub struct EqCaps { pub displayed_hz: [u16; 5], pub range_tenths: i8, pub presets: &'static [(&'static str, [i8; 5])] }
pub static MODELS: [SennheiserModel; 7];
pub fn model_from_id(reply: &[u8]) -> Result<Option<&'static SennheiserModel>, ModelIdError>;
```

**Tests** (`sennheiser/model.rs` `#[cfg(test)]`):
- `uuid_is_the_vendor_service` — `SENNHEISER_UUID` == parse of `a2129ff3-081b-4c45-8afe-469d9c4842ec` (Device.js:19)
- `seven_models_in_upstream_list_order` — ids `[M5AEBT, M4AEBT, MTW4, HDBT, ACAEBT, ATW1, ACPAEBT]` (Config.js:11-19)
- `momentum4_reply_matches` — `b"M4AEBT 02"` → M4AEBT (Socket.js:501-518)
- `first_token_only` — `b"HDBT xyz M4AEBT"` → HDBT
- `unknown_token_is_none` — `b"MTW3"` → `Ok(None)` (MTW3 not in list)
- `non_ascii_reply_is_error` — `[0xff]` → `Err(ModelIdError::NotAscii)`; `[]` → `Err(Empty)`
- `momentum4_caps` / `hdb630_caps` — notification list `[00,02,03,04,08,09,0a,0b,0c,0d]`,
  sidetone 5, auto power off `[Never, Min15, Min30, Min60]`, EQ displayed Hz `[63,250,1000,4000,8000]`
  (M4) / `[50,250,800,3000,8000]` (HDB), crossfeed only on HDB, audio modes incl. `Peq` only on HDB
- `basic_models_have_no_controls` — M5AEBT, MTW4, ACAEBT, ATW1, ACPAEBT: every cap false/empty,
  notifications `[00,02,03]`, MTW4/ATW1 form `Earbuds`
- `presets_in_tenths` — rock `[0,20,25,15,-20]`, pop `[0,-25,0,25,0]`, dance `[35,20,-15,15,30]`,
  hipHop `[30,15,-15,0,-15]`, classical `[-20,-15,0,35,40]`, movie `[0,0,20,20,-20]`,
  jazz `[-32,0,22,22,0]`, flat zeros (MomentumWireless4.js eq presets)

- [ ] Write the failing tests with provenance comments, then the table and parser; header per G.

### Task 2: frame codec + fuzz (dc-protocol)

**Depends on:** nothing. **Parallel with:** T1, T5.

**Files:**
- Create: `crates/dc-protocol/src/sennheiser/frame.rs`, `fuzz/fuzz_targets/sennheiser_frame.rs`
- Modify: `fuzz/Cargo.toml` (`[[bin]] name = "sennheiser_frame"`), `sennheiser/mod.rs` (`pub mod frame;`)

**Interfaces:**
```rust
pub const MAX_PAYLOAD: usize = 1024;
pub struct Frame { pub vendor: u16, pub command: u16, pub payload: Vec<u8> }
pub fn encode(vendor: u16, command: u16, payload: &[u8]) -> Result<Vec<u8>, FrameError>;
pub struct Decoder { /* buf, skipped */ }
impl Decoder { pub fn new() -> Self; pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>; pub fn skipped(&self) -> u64; }
pub enum FrameError { TooLong { len: usize } }
```

**Tests** (exact bytes, `// derived-upstream: senhBudsSocket.js:113-128, c7d169b`):
- `encodes_model_id_get` — `encode(0x0495, 0x1206, &[])` == `ff 03 00 00 04 95 12 06`
- `encodes_register` — `(0x0495, 0x0007, [03])` == `ff 03 00 01 04 95 00 07 03`
- `decodes_model_id_ret` — `ff 03 00 09 04 95 13 06 4d 34 41 45 42 54 20 30 32` → cmd `0x1306`, payload `"M4AEBT 02"`
- `decodes_split_across_pushes` — same bytes pushed 1 byte at a time → one frame
- `two_frames_in_one_push` — battery RET `ff 03 00 01 04 95 07 03 50` twice → two frames
- `skips_garbage_before_header` — `00 11 ff` + battery RET → one frame, `skipped() == 3`
- `payload_containing_ff03_decodes_whole` — EQ RET `ff 03 00 05 04 95 11 02 ff 03 00 00 00` →
  payload `ff 03 00 00 00` (deviation from Socket.js:164-175)
- `too_long_is_error_then_resyncs` — len `04 01` → `TooLong { len: 1025 }`, next valid frame decodes
- proptest `roundtrip` — any vendor, cmd, payload ≤ 1024 → `push(encode(..))` == that frame
- proptest `never_panics_bounded` — arbitrary chunks; buffer length stays ≤ `MAX_PAYLOAD + 2056`
- Fuzz target pushes arbitrary bytes in arbitrary splits (as `galaxy_frame.rs`).

- [ ] Tests first; header per G with the resync deviation line.

### Task 3: messages and requests (dc-protocol)

**Depends on:** T1, T2.

**Files:**
- Create: `crates/dc-protocol/src/sennheiser/{message.rs,request.rs,values.rs}`

**Interfaces:**
```rust
pub const VENDOR_SENH: u16 = 0x0495; pub const VENDOR_QCOM: u16 = 0x001d; // Config.js:21-24
pub enum Request { ModelId, Register(u8), Firmware, BatteryLevel, BatteryStatus, InEarState, AncStatus, AncMode, NoiseLevel,
  AudioMode, EqBands, BassBoost, Crossfeed, Sidetone, ComfortCall, PauseOnTransparency, OnHeadDetection, SmartPause, AutoAnswer,
  AutoPowerOff, Codec, Set(Write) }
pub enum Write { Anc(bool), Adaptive(bool), AntiWind(AntiWind), NoiseLevel(u8), AudioMode(SennheiserAudioMode),
  EqBand { index: u8, gain_tenths: i8 }, BassBoost(bool), Crossfeed(Crossfeed), Sidetone(u8), ComfortCall(bool),
  PauseOnTransparency(bool), OnHeadDetection(bool), SmartPause(bool), AutoAnswer(bool), AutoPowerOff(AutoPowerOff) }
impl Request { pub fn encode(&self) -> Result<Vec<u8>, MessageError>; pub fn reply_command(&self) -> u16; }
pub enum Kind { Reply, Notification }
pub enum Message { ModelId(Vec<u8>), Firmware([u8; 3]), BatteryLevel(Vec<u8>) /* 1..=3 */, BatteryStatus(Vec<u8>),
  InEarState(Vec<Wear>), Anc(bool), AncMode { wind: AntiWind, comfort: bool, adaptive: bool }, NoiseLevel(u8),
  AudioMode(SennheiserAudioMode), EqBands([i8; 5]), BassBoost(bool), Crossfeed(Crossfeed), Sidetone(u8), ComfortCall(bool),
  PauseOnTransparency(bool), OnHeadDetection(bool), SmartPause(bool), AutoAnswer(bool), AutoPowerOff(AutoPowerOff),
  Codec(SennheiserCodec), SetAck { request: u16 }, ErrorReply { vendor: u16, request: u16 }, Unknown { vendor: u16, command: u16 } }
pub fn decode(frame: &Frame) -> Result<(Kind, Message), MessageError>;
pub enum MessageError { WrongLength { command: u16, len: usize }, InvalidValue { what: &'static str, raw: u16 }, TooLong }
// values.rs: Wear {Unknown, InCase, NotOnHead, OnHead, Other(u8)}; AntiWind {Off, Max, Auto, Unknown(u8)};
// Crossfeed {Low, High, Off, Unknown(u8)}; SennheiserAudioMode {Off, Eq, Podcast, Personalized, Peq, Unknown(u8)};
// SennheiserCodec {Sbc, Aac, AptX, AptXLowLatency, Mp3, AptXHd, Faststream, Lhdc, AptXAdaptive, AptXLossless, Lc3, None, Unknown(u8)};
// AutoPowerOff {Never, Min15, Min30, Min60}
```
`Request::Set(_)` refuses before encoding: noise level > 100, sidetone > 4, EQ index > 4, gain
outside `-60..=60` → `InvalidValue`. `Request::Set(Write::AudioMode(Unknown(_)))` and
`AntiWind::Unknown`/`Crossfeed::Unknown` → `InvalidValue`. Unknown commands decode to
`Message::Unknown` (A9), never an error.

**Tests** (`// derived-upstream: senhBudsSocket.js:<lines>, c7d169b` on each):
- Encode: `battery_get` `ff 03 00 00 04 95 06 03` (:631); `anc_off` `ff 03 00 01 04 95 1a 04 00` (:724);
  `wind_max` `ff 03 00 02 04 95 1a 00 01 01` (:748); `adaptive_off` `ff 03 00 02 04 95 1a 00 03 00` (:748);
  `noise_level_70` `ff 03 00 01 04 95 1a 02 46` (:764); `audio_mode_podcast` `ff 03 00 02 04 95 08 03 00 02` (:799);
  `eq_get_first` `ff 03 00 01 04 95 10 02 00` (:824); `eq_band4_minus_2_5db` `ff 03 00 02 04 95 10 01 04 e7` (:856);
  `auto_power_off_get` `ff 03 00 01 04 95 06 01 00` (:1206); `auto_power_off_30` `ff 03 00 03 04 95 06 00 00 07 08` (:1229);
  `auto_power_off_60` payload `00 0e 10`; `noise_level_101_refused`; `sidetone_5_refused` (configureWindow.js ~:683);
  `eq_gain_61_refused` (MomentumWireless4.js `range: 6`)
- Decode: `battery_single_80` `…07 03 50` → `BatteryLevel([80])` Reply; `battery_earbuds` `…07 03 46 41 28` →
  `[70,65,40]` (:631-650); `battery_noti_79` `…06 83 4f` → Notification; `charging` `…07 02 01` (:651);
  `firmware_1_2_3` `ff 03 00 06 04 95 13 02 01 02 03 00 00 00` → `[1,2,3]` (:605); `firmware_len5_wrong_length`;
  `anc_mode` payload `01 02 02 00 03 01` on `0x1b01` → `{ wind: Auto, comfort: false, adaptive: true }` (:735-746);
  `anc_mode_len2_wrong_length`; `audio_mode_peq` `[00, 04]` → `Peq` (HDB630.js audioMode); `audio_mode_9` → `Unknown(9)`;
  `eq_rock` `[00 14 19 0f ec]` on `0x1102` → `[0,20,25,15,-20]` (:845, MomentumWireless4.js rock);
  `auto_power_off_15` `[00 03 84]` on `0x0701` → `Min15` (:1212, configureWindow.js ~:600);
  `auto_power_off_901_invalid` `[00 03 85]` → `InvalidValue`; `crossfeed_off` `[02]` → `Off` (HDB630.js crossfeed);
  `codec_aptx_adaptive` `[08]` (Config.js:211-224); `codec_255_none`; `wear_earbuds` `[03 01]` → `[OnHead, InCase]` (:678);
  `bool_2_invalid` (deviceUtils.js booleanFromByte); `error_reply_to_anc_status` cmd `0x1b85` → `ErrorReply { request: 0x1a05 }` (:96-97);
  `error_reply_to_anc_set` `0x1b84` → `request: 0x1a04`; `unknown_command_skipped` `0x7777` → `Unknown`;
  `qcom_vendor_unknown` vendor `0x001d` → `Unknown` (we never ask for serial)
- proptest `decode_never_panics` over arbitrary frames; proptest `set_roundtrip` — every valid `Write`
  encodes, and its NOTI/RET with the same value decodes back to the same value.

- [ ] Tests first; header per G (exact-length deviation noted).

### Task 4: scrubber and `TapScrubber` arm

**Depends on:** T3. Must land before T6.

**Files:**
- Create: `crates/dc-protocol/src/sennheiser/scrub.rs`
- Modify: `crates/dc-api/src/frames.rs` (`TapScrubber::Sennheiser(SennheiserScrubber)` chosen when
  the service UUID is `SENNHEISER_UUID`; `pub const PROTOCOL_SENNHEISER: &str = "sennheiser";`)

**Interfaces:** `pub struct SennheiserScrubber; impl SennheiserScrubber { pub fn new() -> Self; pub fn scrub(&mut self, bytes: &[u8]) -> Scrubbed; }`
(mirror `galaxy/scrub.rs`; reuse `sony::scrub::Scrubbed`). No checksum, so masking is in place,
length preserved. Rules: QCOM `0x0103` (serial) payload → `*` bytes; SENH `0x1501`
(paired-device info) payload → `*` bytes; any `Message::Unknown` payload → zeros; model id,
battery and settings kept.

**Tests:**
- `serial_reply_masked` — `ff 03 00 04 00 1d 01 03 41 42 43 44` → payload `2a 2a 2a 2a`, header unchanged (Socket.js:618)
- `paired_device_info_masked` — `0x1501` payload → `*` (Socket.js:1250-1378)
- `unknown_payload_zeroed`; `battery_kept`; `model_id_kept`
- `split_frames_scrubbed` — scrubbing chunked input equals scrubbing it whole
- `tap_picks_sennheiser_scrubber` (frames.rs test) — opening a tap with `SENNHEISER_UUID` scrubs a serial reply

- [ ] Tests first.

### Task 5: `Brand::Sennheiser` and compile arms (dc-core)

**Depends on:** nothing. **Parallel with:** T1, T2. Coordinate with the other M6 brands (Interface request 1).

**Files:**
- Modify: `crates/dc-core/src/device.rs:26` (`Sennheiser` variant, documented),
  `crates/dc-app/src/view/device.rs:650` (`brand_label` → `"Sennheiser"`),
  `crates/dc-app/src/view/add.rs:122,137` (`ArtKind::Mic`, `ToneKind::Neutral`; no hint carries it,
  no new art without a mock), `crates/dc-cli/src/pair.rs:184` (`"Sennheiser"`),
  `docs/interface-requests.md` (row 1)

**Tests:** `brand_label_sennheiser` in dc-app device view tests; existing tests unchanged.

- [ ] One commit; explicit arms, no `_ =>`.

### Task 6: dc-api wiring and snapshot

**Depends on:** T1, T3, T4, T5.

**Files:**
- Create: `crates/dc-api/src/sennheiser_snapshot.rs`, `crates/dc-api/src/session/sennheiser.rs` (stub `run_sennheiser`
  that reads the model id only, filled in T7)
- Modify: `manager.rs` (`Kind::Sennheiser { profile: Uuid128 }`; `Kind::of` checks
  `uuids.contains(&SENNHEISER_UUID)` after Galaxy, before `match_device`; arms in `unreadable`, `snapshot`
  (`brand: Some(Brand::Sennheiser)`, `settings: CliOnly`, model from session identity), `protocol_header`
  → `PROTOCOL_SENNHEISER`, `session_of`, `upsert`), `manager/supervisor.rs` (`SessionKind::Sennheiser`
  + `profile`/`run`/`unreadable` arms), `snapshot.rs` (`pub sennheiser: Option<SennheiserReadings>`,
  `Setting::Sennheiser(SennheiserSetting)`, `make_stale` via `visit_sennheiser`, `not_connected` literal),
  `session/mod.rs`, `session/sony_v1/write.rs:49,210` and `session/galaxy/write.rs:388`
  (`Setting::Sennheiser(_)` → `FeatureNotOnModel`), `dc-cli/src/main.rs:366` and
  `dc-app/src/view/galaxy/page.rs:310` compile arms, `pairing.rs:895` (`Kind::Sennheiser` → `None`),
  `testing.rs:191-230` (`protocol: sennheiser` advertises `[SENNHEISER_UUID]`, no `model` header),
  `lib.rs` re-exports, `docs/interface-requests.md` (rows 2-5)

**Interfaces:**
```rust
pub struct SennheiserReadings { pub wear: Reading<Vec<PartReading<Wear>>>, pub anc: Reading<bool>, pub adaptive: Reading<bool>,
  pub anti_wind: Reading<AntiWind>, pub noise_level: Reading<u8>, pub audio_mode: Reading<SennheiserAudioMode>,
  pub eq_bands: Reading<[i8; 5]>, pub eq_preset: Option<&'static str>, pub bass_boost: Reading<bool>, pub crossfeed: Reading<Crossfeed>,
  pub sidetone: Reading<u8>, pub comfort_call: Reading<bool>, pub pause_on_transparency: Reading<bool>,
  pub on_head_detection: Reading<bool>, pub smart_pause: Reading<bool>, pub auto_answer: Reading<bool>,
  pub auto_power_off: Reading<AutoPowerOff>, pub codec: Reading<SennheiserCodec> }
pub enum SennheiserSetting { Anc(bool), Adaptive(bool), AntiWind(AntiWind), NoiseLevel(u8), AudioMode(SennheiserAudioMode),
  EqBand { index: u8, gain_tenths: i8 }, BassBoost(bool), Crossfeed(Crossfeed), Sidetone(u8), ComfortCall(bool),
  PauseOnTransparency(bool), OnHeadDetection(bool), SmartPause(bool), AutoAnswer(bool), AutoPowerOff(AutoPowerOff) }
pub(crate) fn sennheiser_unreadable(why: ReadError) -> SennheiserReadings;
pub(crate) fn readings_for(model: &SennheiserModel) -> SennheiserReadings; // features off-model → Unsupported { reason }
```
Battery and firmware use the generic snapshot fields; Sony/Galaxy fields are `Unsupported`.

**Tests** (`crates/dc-api/tests/manager/sennheiser.rs`, new; `mod sennheiser;` in `tests/manager/main.rs`):
- `uuid_alone_is_sennheiser` — facts with only `SENNHEISER_UUID` → snapshot brand Sennheiser, model `None`, settings `CliOnly`
- `not_connected_readings` — disconnected → every reading `NotConnected`, never last values (A1)
- `pairing_recognise_is_checking` — `recognise(Kind::Sennheiser{..})` == `None`
- `replay_header_sennheiser` — fixture with `# protocol: sennheiser` replays; `# protocol: bogus` errors
- `other_brands_refuse_sennheiser_setting` — `Setting::Sennheiser(_)` on a Sony/Galaxy device → `FeatureNotOnModel`, no bytes sent

- [ ] Tests first; existing manager tests untouched.

### Task 7: session init and reads + fixtures

**Depends on:** T6.

**Files:**
- Modify: `crates/dc-api/src/session/sennheiser.rs`; create `session/sennheiser/{values.rs,pace.rs}`
- Create fixtures (`crates/dc-api/tests/fixtures/`): `sennheiser_momentum4_init_derived.txt`,
  `sennheiser_hdb630_init_derived.txt`, `sennheiser_mtw4_init_derived.txt`,
  `sennheiser_unknown_model_derived.txt`, each with `# provenance: derived-upstream`,
  `# upstream: senhBudsSocket.js:520-598, c7d169b`, `# protocol: sennheiser`, synthetic address and name.

**Interfaces:** `pub(crate) async fn run_sennheiser(link, clock, state, commands) -> SessionEnd`;
`REPLY_WAIT = 5 s`; `PACE = 250 ms` (Socket.js:77): one request in flight, next on its RET/error or
after `PACE`. Readings still unanswered 5 s after the last GET → `NoReply`; late replies still apply.
A reply to our GET is `Freshness::Snapshot`, a NOTI is `Live`. An error reply to a GET → that reading
`Unsupported { reason: "the device rejected the request" }`. `Refresh` re-runs the reads (not model id,
not registration). Serial GET never sent.

**Tests** (`tests/manager/sennheiser.rs`):
- `momentum4_init_order` — bytes sent equal the init order (Call 8), first `ff 03 00 00 04 95 12 06`,
  then registers `[00],[02],[03],[04],[08],[09],[0a],[0b],[0c],[0d]` (MomentumWireless4.js)
- `momentum4_snapshot` — model "Momentum Wireless 4", battery 80% single, charging, wear OnHead,
  firmware "1.2.3", eq rock + preset "rock", auto power off Min15 (values from the fixture, each derived above)
- `mtw4_battery_parts` — `[70,65,40]` → Left 70, Right 65, Case 40; level `[70,65,0]` → Case `NotReported`;
  noise control etc. `Unsupported` (MomentumTrueWireless4.js)
- `hdb630_crossfeed_and_peq_mode` — crossfeed Off, audio mode `Peq` read
- `battery_noti_is_live` — `…06 83 4f` → 79% `Live`
- `wrong_length_battery_on_headband` — 3-byte level on M4 → `InvalidValue`
- `error_reply_marks_unsupported` — `0x1b85` → anc `Unsupported`
- `no_model_reply_is_no_reply` — silence 5 s → readings `NoReply`; late `1306` then starts init
- `unknown_model_id` — `"MTW3"` → `ModelNotRecognised`, settings `NotSupported`, no further GETs
- `serial_never_requested` — no sent frame has vendor `00 1d`
- `reconnect_keeps_model_not_values` — drop link → model kept, readings `NotConnected`

- [ ] Tests first; port header per G with deviations (EQ single GET, pause-on-transparency read).

### Task 8: confirmed writes

**Depends on:** T7.

**Files:** create `crates/dc-api/src/session/sennheiser/write.rs`

Flow: refuse before any byte (`FeatureNotOnModel`, `InvalidValue`, `WritePending`, `NotSupported` for
unknown model) → send one SET → reading `Pending` → after the SET's reply, error reply or `PACE`,
send one GET read-back → `Confirmed` on the first value-carrying report (RET or NOTI) equal to the
target within 5 s → `NotConfirmed` on error reply, a differing value, or timeout. Never resent; one
write at a time. Crossfeed's SET reply `0x2f00` is unhandled upstream; read-back confirms.

**Tests:**
- `anc_off_confirmed` — sends `ff 03 00 01 04 95 1a 04 00`, then GET `1a05`; RET `1b05 [00]` → Confirmed, anc false
- `noise_level_confirmed_by_noti` — SET 70, NOTI `1a83 [46]` → Confirmed
- `eq_band_confirmed` — band 4 −25 → `…10 01 04 e7`; read-back `1102` with band 4 = `e7` → Confirmed, preset name recomputed
- `auto_power_off_60_confirmed` — payload `00 0e 10`; RET `0701 [00 0e 10]`
- `differing_readback_not_confirmed` — read-back value ≠ target → NotConfirmed, reading shows device value, one SET only
- `error_reply_not_confirmed` — `0x1b84` → NotConfirmed, no resend
- `timeout_not_confirmed` — silence 5 s → NotConfirmed
- `crossfeed_on_momentum4_refused` — `FeatureNotOnModel`, no bytes
- `noise_level_101_refused` — `InvalidValue`, no bytes
- `second_write_while_pending_refused` — `WritePending`
- `basic_model_refuses_every_setting` — MTW4: every `SennheiserSetting` → `FeatureNotOnModel`

- [ ] Tests first.

### Task 9: CLI

**Depends on:** T8.

**Files:**
- Create: `crates/dc-cli/src/args_sennheiser.rs`, `crates/dc-cli/src/render_sennheiser.rs`
- Modify: `args.rs` (`Change::Sennheiser(SennheiserChange)`), `main.rs` (map change → `Setting::Sennheiser`),
  `render.rs` (status section when `s.sennheiser.is_some()`; `device()` label "Sennheiser, model not read yet"
  when brand Sennheiser and model `None`), `select.rs` (`sennheiser_settled`)

`dc set <id> sennheiser` subcommands: `anc on|off`, `adaptive on|off`, `anti-wind off|max|auto`,
`noise-level <0-100>`, `audio-mode off|eq|podcast|personalized`, `eq-band <1-5> <dB, one decimal>`
(parsed as tenths, no float), `bass-boost`, `crossfeed off|low|high`, `sidetone <0-4>`, `comfort-call`,
`pause-on-transparency`, `on-head-detection`, `smart-pause`, `auto-answer`, `auto-power-off never|15|30|60`.
None is sensitive (A4); no confirmation prompt.

**Tests** (`crates/dc-cli/tests/cli.rs`, replaying the T7 fixtures):
- `sennheiser_list_shows_model` — `dc list` → "Momentum Wireless 4"
- `sennheiser_status_momentum4` — battery 80% charging, ANC, EQ `+2.0 +2.5 +1.5 -2.0` "rock", auto power off "15 minutes"
- `sennheiser_status_unread_model` — before model reply: "Sennheiser, model not read yet"
- `sennheiser_set_anc_off_confirmed` / `sennheiser_set_not_confirmed_exit_code`
- `sennheiser_eq_band_parses_tenths` — `-2.5` → −25; `-2.55` rejected; `7` rejected
- `sennheiser_set_on_basic_model_refused` — MTW4 → "not on this model"

- [ ] Tests first.

### Task 10: docs

**Depends on:** T9.

- `docs/devices.md` — seven rows (model, id, form, what dc reads/sets, "Untested") and a hardware
  checklist: exact payload lengths (Call 6), EQ GET `[00]` returns all five bands, battery 0 on a
  bud, battery-status values other than 0/1, ANC mode echo length, crossfeed SET reply, MW5 id
  token, codec values.
- `docs/brands.md` — Sennheiser row → "Supported (Untested)", models 7 (MTW3 excluded).
- `docs/upstream-sync.md` — module row `senhBuds` at c7d169b; deviation rows: length-trusting
  resync, exact lengths, single EQ GET, pause-on-transparency read, MW5 id typo fixed, battery
  status ≠ 0/1 → unknown, auto power off exact, serial never read.
- `docs/m1-follow-ups.md` — MTW3, PEQ, EQ preset writes, paired devices, ring, app listing before
  first connect, `Recognition::Brand`.
- `CHANGELOG.md` — add `## Unreleased` above `## 0.1.0` if absent; entry "Sennheiser headphones
  and earbuds in `dc` (seven models, untested on hardware)".

- [ ] Docs only; no code.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **App list before first connect:** not in this plan. A never-connected Sennheiser stays out of the app list (the CLI shows "Sennheiser, model not read yet"); listing it needs mock copy first and is a follow-up.
2. **`Recognition::Brand`:** follow-up, not in this plan.
3. **Models:** include Momentum Wireless 5 with a deviation row naming upstream's `modalais` typo; exclude Momentum True Wireless 3. Fix `docs/brands.md` to say 7 models.
4. **Hardware:** no owner device; guessed payload lengths and the single EQ GET stay on the `docs/devices.md` checklist; Supported (Untested).
5. **`Brand` enum:** no coordinated merge. Each brand adds its variant; merge conflicts are additive and resolved by keeping every variant. **CLI:** `dc set <device> sennheiser …`. Sennheiser wins over Fast Pair.
