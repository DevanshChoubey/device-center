# Bose: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises the seven Bose models upstream lists. On every one it shows battery (single,
or left, right and case), charging and firmware; on the earbuds it also shows in-ear state. On the
three models whose upstream config enables settings (QuietComfort 35, QuietComfort 35 II and
QuietComfort Ultra Earbuds) it shows and sets the core settings: noise cancelling (ANR on the QC35
family; noise-cancelling level, current audio mode and spatial audio on the QC Ultra Earbuds),
the three-band equalizer, sidetone, auto answer, auto pause, auto transparency, multipoint,
voice prompts and the auto-power-off timer, each as far as the model's table lists it. Every
value carries its freshness, and a write counts as applied only when the device reports the new
value. The app lists a Bose device with its battery and link and says its settings are not in
the app yet (use `dc`), as it does for Sony v2.

**Architecture:** Bose follows the Galaxy path, with its own module at each layer.
- `dc-protocol::bose` is pure: the model table and detection (`models.rs`), the frame codec
  (`frame.rs`: a 4-byte header, no checksum), the messages (`messages.rs`) and a `dc record`
  scrubber (`scrub.rs`).
- `dc-transport` does not change. Bose opens `LinkProfile::Rfcomm` on the generic SPP UUID
  through the existing BlueZ Profile1 path, as Galaxy does (boseBudsDevice.js:161).
- `dc-api` gets a Bose session (`session/bose*`), `Kind::Bose`, `SessionKind::Bose`, one new
  snapshot field (`bose: Option<BoseReadings>`) and one new `Setting` variant.
- `dc-cli` gets a nested `dc set <device> bose …` subcommand group and Bose status lines, in new
  files.
- `dc-core` gets `Brand::Bose`; the app gets the arms that variant needs and nothing else.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md` §5.2 (one module per family,
`encode` plus a streaming `Decoder`, model tables as data, `Unknown` for unknown messages), §5.4
(writes), §6 (unit, proptest and fuzz tests), §8 M6 (Bose is the fifth family). Rules:
`docs/engineering-rules.md`. Templates: `2026-11-30-galaxy-buds.md` (structure),
`2026-11-30-sony-v2.md` (a brand in `dc` only).

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/boseBuds/{boseBudsSocket,boseBudsConfig,boseBudsDevice}.js`
- `src/lib/devices/boseBuds/deviceConfigs/*.js` (7 files)
- `src/lib/devices/deviceUtils.js` (`SppUUid`, :7)
- `src/preferences/devices/boseBuds/configureWindow.js` (labels and value sets only)

Line numbers below are in `boseBudsSocket.js` unless another file is named. Clone the commit into a
scratch directory outside the repo before writing protocol code:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `c9a8ba1` (v0.1.0). Work on branch `brand-bose` (integration branch);
each task's PR targets it.

## Models covered

All seven upstream models (`boseBudsConfig.js:11-19`) are recognised and run a session. What each
reads depends on its upstream config, and four configs have every setting commented out upstream:

| Model | Product id | Config file | Class | Parts | What upstream enables (and so do we) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| QuietComfort 35 | `400C` | `QC35.js` | Headphones | Single | legacy init and battery; ANR off/low/high; multipoint; voice prompts; auto-off timer |
| QuietComfort 35 II | `4020` | `QC35SE.js` | Headphones | Single | as QC35, plus sidetone (and buttons, not ported) |
| QuietComfort Earbuds II | `4064` | `QCEarbuds2.js` | Earbuds | Left, Right, Case | battery, charging, in-ear (settings commented out upstream, :10-126) |
| QuietComfort Ultra Earbuds (2nd Gen) | `4062` | `QCUltra2Earbuds.js` | Earbuds | Left, Right, Case | battery, charging, in-ear (settings commented out upstream, :10-144) |
| QuietComfort Ultra Headphones (2nd Gen) | `4082` | `QCUltra2Headphones.js` | Headphones | Single | battery, charging (settings commented out upstream, :9-135) |
| QuietComfort Ultra Earbuds | `4072` | `QCUltraEarbuds.js` | Earbuds | Left, Right, Case | battery, charging, in-ear; EQ; current audio mode; noise-cancelling level; spatial audio; sidetone; auto answer, pause, transparency; multipoint; voice prompts (and buttons, not ported) |
| QuietComfort Ultra Headphones | `4066` | `QCUltraHeadphones.js` | Headphones | Single | battery, charging (settings commented out upstream, :9-124) |

The file named `QC35SE.js` holds the QuietComfort 35 II (`name: 'QuietComfort 35 II'`, id `4020`).
We follow the names and ids, not the file names.

## Not in this plan (deliberately left out, each a follow-up in Task 11)

- **Audio-mode editing and lists:** get-all (`1F01`), mode config (`1F06`, names, per-mode CNC,
  wind, ANC), favourites (`1F08`), restore (`1F05`), capability (`1F02`). Current-mode read and
  select are in. Why: mode configs carry user-typed names (personal data in recordings) and a
  list we cannot tell is complete (rule A1); editing is a second write protocol. The current
  mode's name comes from the model's presets (Quiet, Aware, Immersion) and is "not read" for a
  user mode.
- **Buttons / gestures** (`0109`, QC35 II and QC Ultra Earbuds): per-model action tables; no CLI
  design yet.
- **Device management** (`0401`-`040C`: list, info, connect, disconnect, remove, routing,
  pairing mode). Remove is an unpair (sensitive, rule A4) and there is no confirmation design;
  the list and info replies carry host addresses and names. Multipoint on/off (`010A`) is in.
- **Serial number** (`0007`): never asked (privacy, as Galaxy's debug serial).
- **Product name** (`0102`): upstream never asks it; we do not either.
- **In-ear settings** (`0110`): every upstream config has `// inEarSettings: true` commented
  out, so no model uses it; auto answer, pause and transparency go through their own functions
  (:409-416).
- **The four models whose settings are commented out upstream:** battery, charging, in-ear and
  firmware only, as upstream. Each gets its settings when upstream enables them.
- **App screens** (mock first), Windows and macOS transports.

## Calls made in this plan (owner rulings 2026-11-30 folded in)

1. **Lengths are minimums, as upstream, except where upstream checks an exact length**
   (owner ruling: accepted, each recorded as a deviation row pending observed captures).
   - Bose frames have no checksum; the only length is header byte 3, and every frame is cut to
     exactly that length (rule A8).
   - Inside a payload, upstream reads fixed offsets and checks only a minimum (`< 1`, `< 2`, `< 3`,
     `< 5`). The BMAP payloads carry more bytes than upstream reads, and no capture exists to say
     which, so being exact would fail on real devices. We take upstream's minimum and ignore
     trailing bytes. A payload shorter than the minimum is `MessageError::TooShort`, never
     partly applied.
   - Exact where upstream is exact or the layout repeats: EQ is exactly `bands * 4` (:600);
     a non-legacy battery payload is a whole number of 4-byte records (ours; upstream drops a
     trailing partial record, :525).
2. **Values upstream drops, clamps or misreads are typed.**
   - Battery: a record with a bud id outside 0..=3 is `BudId::Unknown(raw)` and ignored with a log
     line. Upstream maps it to battery 1, the left bud (:542-545).
   - Battery level 0 is `Error(NotReported)` for every part (upstream treats 0 as "no reading":
     `_startConfiguration` boseBudsDevice.js:776-784, `isBatteryValid` :827-829). Above 100 is
     `Error(InvalidValue)`.
   - Charging byte: `01` charging, `00` not, anything else `charging: None`. Upstream reads
     anything but `01` as discharging (:563).
   - CNC: an inverted level above the model's maximum is `InvalidValue`. Upstream clamps
     (boseBudsDevice.js:1030).
   - Auto pause and auto transparency: `00`/`01` only, else `InvalidValue`. Upstream reads
     anything but `01` as off (:982, :1002).
   - Spatial audio above 2 is `SpatialMode::Unknown(raw)`. Upstream ignores it (:1096-1097).
   - ANR, sidetone and the voice-prompt language keep `Unknown(raw)`.
   - Firmware that is not UTF-8 is `InvalidValue`. Upstream's `TextDecoder` substitutes.
   - Voice-prompt language above `0x1F` is refused on write. Upstream masks it silently
     (:1061).
3. **Operators.** A reply is read only on the operators upstream reads it on (STATUS; STATUS or
   RESULT for the current audio mode, :224-228). Two deviations:
   - ANR is read on STATUS only. Upstream reads it on any operator (:212-216), so an ERROR frame
     would set the mode.
   - An ERROR (`04`) frame for a function we asked is `Message::DeviceError`: a pending write is
     `NotConfirmed`, and a GET answered with an error reads
     `Unsupported { reason: "the device reported an error for this request" }`. Upstream ignores
     ERROR for every function but the device-management ones.
   - The high nibble of byte 2 is kept in `Frame::flags` and never read, as upstream masks it
     (`& 0x0F`, :108, :153). We send it as 0, as upstream does.
4. **The request queue is upstream's.** One request in flight. It is released by the first frame
   with the same function id, on any operator, or after 250 ms (`_processQueue` :60-87,
   `_completePendingRequest` :89-102).
   - A GET with no reply within 250 ms leaves its reading `Error(NoReply)`. A late reply still
     applies (upstream handles every frame, :116-127).
   - A STATUS or RESULT for the function of the request in flight is `Snapshot`; every other one
     is `Live` (pushed through the notification blocks).
5. **Init order is upstream's, minus what is not ported** (`_getConfiguration` :370-431):
   - INIT (`0001` GET) first on `legacy` models (QC35, QC35 II), reply ignored (:48-53).
   - Notifications by block (`0902` SETGET): blocks 0, 1, 5, 9, plus 31 with audio modes. This
     is protocol setup, sent once, not a user setting, and not confirmed (as Galaxy's 0x88).
   - **Block 4 is not subscribed (owner ruling; deviation).** Upstream adds block 4 on models
     with `dualConnection` (:433-455). Nothing ported reads it, and its pushes carry other
     devices' identities (host addresses and names). Deviation row: "add back with a test if
     the buds need it". If a device pushes those frames anyway, they decode as `Unknown` and the
     scrubber masks them.
   - Then firmware, battery, charging, in-ear, EQ, ANR, current audio mode, CNC, spatial,
     multipoint, sidetone, auto answer, auto pause, auto transparency, voice prompts, auto-off,
     each only if the model lists it.
   - Not sent: serial (`0007`), audio-mode capability, get-all, restore and favourites, buttons,
     routing and pairing mode. Deviation row.
6. **How a write is confirmed.** Every core write is a SETGET (or START for the audio mode), so
   the device answers with the value it now holds.
   - `Confirmed` when a STATUS (or RESULT for the audio mode) for that function reports exactly
     the requested value within 5 s (`WRITE_WAIT`, as the Sony and Galaxy sessions).
   - `NotConfirmed` on an ERROR frame, a report of another value (shown as the last confirmed
     value), or 5 s of silence. Never re-sent. One write at a time (`WritePending` for another).
   - The queue still releases after 250 ms (call 4); only the confirmation waits 5 s.
   - Upstream sets its UI optimistically and confirms nothing.
7. **EQ writes go band by band, as upstream** (`_setCustomEq` boseBudsDevice.js:1137-1142,
   `setEq` :635-639). Only bands that differ from the current reading are sent, in band order,
   each waiting for its STATUS. The write is `Confirmed` when the last STATUS shows all three
   target gains; the first STATUS that differs stops the sequence (`NotConfirmed`, later bands
   not sent). A write equal to the current value sends one EQ GET and confirms from its reply.
   - The band id sent is the record index, as upstream (`setEq(newGains[i], i)`); `decode`
     rejects an EQ reply whose band ids are not `0, 1, 2` in order, so the assumption is checked.
   - Each gain is checked against that band's reported `min..=max`, not only the model's ±8.
8. **A part of a setting the user did not give is taken from a `Live` or `Snapshot` value only**
   (CNC level/enabled, EQ bands, voice-prompt fields); otherwise `StateUnknown`, as Galaxy's
   touch-and-hold.
9. **Charging goes to the single battery or the case, as upstream** (:557-571). The buds'
   charging stays `None`. A charging report that arrives before the level is held until the
   level arrives.
10. **The audio mode's name comes from the model's presets only.** Index 0 Quiet, 1 Aware,
    2 Immersion on the QC Ultra Earbuds (`QCUltraEarbuds.js` :40-73). Any other index has
    `name: None`, and the CLI says "name not read". `set` accepts any index below `totalModes`
    (10); the device decides (a refusal is an ERROR → `NotConfirmed`).

## Shared files (every edit additive: a variant, field, arm, `mod` line or table row)

- `crates/dc-core/src/device.rs` (`Brand::Bose`), Task 1
- `crates/dc-app/src/view/device.rs` (`brand_label` arm), `crates/dc-app/src/view/add.rs` (two
  arms), Task 1
- `crates/dc-cli/src/pair.rs` (brand label arm), Task 1
- `crates/dc-protocol/src/lib.rs` (`pub mod bose;`), `crates/dc-protocol/src/model.rs`
  (`BOSE_UUID`), Task 2
- `fuzz/Cargo.toml` (one `[[bin]]`), Task 3
- `crates/dc-api/src/lib.rs` (one `mod`, re-exports), `snapshot.rs` (field, `not_connected`,
  `make_stale`, `Setting::Bose`), `manager.rs` (`Kind::Bose` and one arm per `Kind` match),
  `manager/supervisor.rs` (`SessionKind::Bose`, one arm in each of `profile`/`run`/`unreadable`),
  `pairing.rs` (`recognise` arm), `session/mod.rs` (`mod bose;`), `session/sony_v1/write.rs`
  and `session/galaxy/write.rs` (one refusal arm each), Task 6
- `crates/dc-api/src/frames.rs` (Bose address set, one `TapScrubber` arm), `testing.rs` (Bose
  `model` header), `crates/dc-api/tests/manager/main.rs` (`mod bose;`), Task 7
- `crates/dc-cli/src/args.rs` (one variant), `render.rs` (one branch per function), `select.rs`
  (one call), `main.rs` (`mod` lines, one arm each in `setting()` and the confirmed-value match),
  Task 10
- `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`,
  `docs/interface-requests.md`, `CHANGELOG.md`, Tasks 1, 2, 6, 11

## Interface requests

- **Transport: none.** RFCOMM on `SPP_UUID` through the existing BlueZ Profile1 path (Galaxy
  uses the same). Windows and macOS stay as they are today.
- `dc-core`: `Brand::Bose` (closed enum, rule A3: every exhaustive match gets an arm). Task 1.
- `dc-protocol`: module `bose` and `model::BOSE_UUID`. Task 2.
- `dc-api`: `DeviceSnapshot::bose`, `Setting::Bose`, `BoseReadings`, `BoseSetting` and the
  re-exported value types. Task 6.

Each gets a `docs/interface-requests.md` row in the task that makes it (rule C8).

## Global Constraints

- **Library crates:** no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every
  public item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep
  `Unknown(raw)`.
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates. Every `bose/*.rs` starts with a port
  header naming its upstream files and `c7d169b`, with the upstream copyright line, as
  `galaxy/*.rs` do. Note in `frame.rs`'s header that upstream credits based-connect, bosectl and
  libreqc as reference material (:10-17); we port from BudsLink only.
- **No new dependencies.** No change to `dc-transport`. The only `dc-core` change is Task 1.
- **Privacy:** only `dc-transport` and `dc-api` see a Bluetooth address. Logs use
  `DeviceId::short()`, never an address or a name. An unknown or ignored frame is logged by
  function id, operator and length only. No raw frames in logs unless `--trace-frames`.
- **Provenance:** every expected value in a test carries a comment:
  `// derived-upstream: <file>:<function> (:<lines>), c7d169b` (add ", computed by hand from the
  algorithm" for hand-computed bytes), `// derived-doc: …`, or `// observed: …`. Never our own
  output.
- **Synthetic inputs:** battery levels, firmware text, setting values and the bytes upstream does
  not read (battery record bytes 1-2, CNC byte 0, the INIT and notification replies) are inputs
  chosen by us, not observed. Each fixture header says so.
- **Test data:** addresses `02:00:00:xx:xx:xx`; names "Studio Cans" (headphones), "Pocket Buds"
  (earbuds), "Desk Laptop", "Pocket Phone".
- **Writes:** applied only on device confirmation (call 6), never re-sent, never built from a
  stale or unknown value (call 8).
- **Gates before every commit:** `cargo fmt --check`;
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
  `cargo nextest run --workspace`; `cargo deny check`;
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`. Run the targeted crate's tests
  locally; the full gates run on CI through the task's PR.
- **Tests:** new behaviour starts with a failing test, committed with the code that makes it pass.
  Never delete, ignore or loosen a test. Existing Sony and Galaxy tests pass unedited.
- **Commits:** `git commit -s` as DevanshChoubey, no co-author trailer.

## Execution order and parallelism

| Wave | Tasks | Depends on |
| :--- | :--- | :--- |
| 1 | 1, 2, 3 (in parallel) | nothing |
| 2 | 4, 5 (in parallel) | 4: 2 and 3; 5: 3 |
| 3 | 6 | 1, 2, 4 |
| 4 | 7 | 5, 6 |
| 5 | 8 | 4, 6, 7 |
| 6 | 9 | 8 |
| 7 | 10 | 9 (the status half may start after 8) |
| 8 | 11, then 12 | 10 |

## Review Focus

1. **A Bose device with the Bose UUID and SPP but no modalias yet:** it is `Kind::NeedsModalias`
   (re-checked on every event), never `NotRecognised` and never opened. With modalias
   `…v054Cp4072d…` (another vendor) it is not Bose. Owner: Task 2
   `missing_modalias_needs_modalias`, `other_vendor_is_none`; Task 6 `bose_waits_for_modalias`.
2. **A GET the device never answers, or answers late:** the queue moves on after 250 ms, the
   reading is `NoReply`, and a late reply still lands as `Snapshot`/`Live` (never dropped, never
   shown before it arrives). Owner: Task 8 `unanswered_get_is_no_reply_and_next_is_sent`,
   `late_reply_still_applies`.
3. **A write answered with ERROR, with another value, or not at all:** `NotConfirmed`, the last
   confirmed value shown, exactly one SET on the wire. For EQ, a band that does not confirm stops
   the sequence. Owner: Task 9 `error_reply_is_not_confirmed`,
   `other_value_is_not_confirmed_and_not_resent`, `eq_stops_at_first_unconfirmed_band`.
4. **A recording of a device that pushes its host list (unsubscribed block 4) or a mode name:** host
   addresses, host names and mode names are masked; battery and firmware are kept; the address
   and name inside a kept payload are still masked. Owner: Task 5
   `device_list_and_info_are_masked`, `address_inside_kept_payload_is_masked`; Task 7
   `bose_link_uses_the_bose_scrubber`.
5. **Battery records with id 0 on an earbud model, an unknown id, level 0 or 101:** no guessed
   part, no 0%. Owner: Task 8 `battery_edge_values`.

---

### Task 1: dc-core `Brand::Bose` and its front-end arms

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`/// Bose.` `Bose,` after `Samsung`)
- Modify: `crates/dc-app/src/view/device.rs` (`brand_label`: `Brand::Bose => "Bose"`)
- Modify: `crates/dc-app/src/view/add.rs`:
  - `art()`: `Brand::Bose if h.model.contains("Earbuds") => ArtKind::Earbuds`,
    `Brand::Bose => ArtKind::Headphones`
  - `tone()`: `Brand::Bose => ToneKind::Neutral` (the mock has no Bose tone)
- Modify: `crates/dc-cli/src/pair.rs` (brand label arm `"Bose"`)
- Modify: `docs/interface-requests.md` (one row)
- Test: `crates/dc-app/src/view/device.rs` tests, `crates/dc-core` unit test

**Interfaces:** `Brand::Bose`. Nothing produces it until Task 6.

The label "Bose" is a factual compatibility label (rule F5), not mock copy; the mock has no Bose
device. No screen, layout or copy changes: a Bose device's page uses the existing
`SettingsSupport::CliOnly` path, which already shows `NOT_IN_APP_YET`.

- [ ] **Step 1: Write the failing tests:**
  - `brand_label_bose`: `brand_label(Brand::Bose) == "Bose"`.
  - `bose_cli_only_device_shows_not_in_app_yet`: a hand-built `DeviceSnapshot` (brand `Bose`,
    model "QuietComfort Ultra Earbuds", class `Earbuds`, `settings: CliOnly`, battery L70/R65/case
    50 `Snapshot`). `settings_in_app` is false, `settings_notice` is `Some(NOT_IN_APP_YET)`, and
    `model_label` is "Bose QuietComfort Ultra Earbuds".
  - `brand_order_is_stable` in `dc-core`: `Sony < Samsung < Bose` (the derive order; new brands
    append).
- [ ] **Step 2:** FAIL (no variant). **Step 3:** implement; every exhaustive `Brand` match in the
  workspace gets an arm (`cargo build --workspace` lists them).
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-core: Brand::Bose, with its app and CLI labels`.

### Task 2: dc-protocol: Bose model table and detection

**Files:**
- Create: `crates/dc-protocol/src/bose/mod.rs`, `crates/dc-protocol/src/bose/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod bose;`)
- Modify: `crates/dc-protocol/src/model.rs` (`BOSE_UUID`, additive)
- Modify: `docs/interface-requests.md` (one row)
- Test: `models.rs` tests

**Interfaces:**
- `model.rs`: `pub const BOSE_UUID: Uuid128` = `00000000-deca-fade-deca-deafdecacaff`
  (boseBudsDevice.js:20 `BoseBudsUUID`).
- `bose::models`:
  - `pub enum BoseModelId { Qc35, Qc35Ii, QcEarbudsIi, QcUltraEarbuds2, QcUltraHeadphones2, QcUltraEarbuds, QcUltraHeadphones }`,
    in upstream list order (boseBudsConfig.js:11-19).
  - `pub struct AnrValues { pub off: u8, pub low: u8, pub high: u8 }` (QC35.js:11-15).
  - `pub struct SidetoneValues { pub off: u8, pub low: u8, pub mid: u8, pub high: u8 }`
    (QC35SE.js:41-46).
  - `pub struct EqCaps { pub bands: u8, pub range: u8, pub presets: &'static [(EqPreset, [i8; 3])] }`
    and `pub enum EqPreset { Flat, BassBoost, BassReducer, TrebleBoost, TrebleReducer }`
    (QCUltraEarbuds.js:11-22). Presets are client-side band sets, never sent as such.
  - `pub struct ModePreset { pub index: u8, pub id: u8, pub name: &'static str }` and
    `pub struct AudioModeCaps { pub presets: &'static [ModePreset], pub total_modes: u8, pub cnc_max: u8, pub cnc_step: u8, pub show_cnc: bool, pub spatial: bool }`
    (QCUltraEarbuds.js:24-88: `nc: {level: 10, steps: 1}`, `showNCInterface`, `spatialMode`,
    `totalModes: 10`). `ancToggle`, `windToggle` and `autoNc` matter only to mode editing (not
    ported) and are not in the table; a doc line says so.
  - `pub struct BoseCaps { pub legacy: bool, pub anr: Option<AnrValues>, pub eq: Option<EqCaps>, pub audio_modes: Option<AudioModeCaps>, pub sidetone: Option<SidetoneValues>, pub auto_answer: bool, pub auto_pause: bool, pub auto_transparency: bool, pub dual_connection: bool, pub voice_prompt: bool, pub auto_power_off: Option<&'static [u8]>, pub buttons: bool }`.
    Each field documented with its upstream key. `buttons` records `gestureOptions` only.
  - `pub struct BoseModel { pub id: BoseModelId, pub name: &'static str, pub product_id: u16, pub class: DeviceClass, pub parts: &'static [Part], pub caps: BoseCaps }`.
    `parts` is `[Single]` for `batterySingle`, `[Left, Right, Case]` for
    `batteryMultiple` + `batteryCase`. `class` is `Headphones` for `type: 'headband'`, `Earbuds`
    for `'earbuds'`.
  - `pub static BOSE_MODELS: [BoseModel; 7]`.
  - `pub enum BoseMatch { Model(&'static BoseModel), NeedsModalias }`.
  - `pub fn match_bose(facts: &DeviceFacts<'_>) -> Option<BoseMatch>` (`isBoseBuds` :21-44,
    constructor :108-123):
    - `None` unless `uuids` holds both `BOSE_UUID` and `SPP_UUID`.
    - `Some(NeedsModalias)` when the modalias is `None` or empty (upstream `'pending'`).
    - Otherwise the first `v009Ep` (case-sensitive literal, as the regex) followed by four hex
      digits (either case) and a `d`; the digits, upper-cased, pick the model by `product_id`.
      No such substring, or an id not in the table → `None`.
  - `pub fn model_by_id(id: BoseModelId) -> &'static BoseModel`.

- [ ] **Step 1: Write the failing tests**, each with a provenance comment:
  - `every_model_matches_upstream_config`: one row per model citing its file: name, product id,
    class, parts, `legacy`, which of `anr`/`eq`/`audio_modes`/`sidetone`/`auto_*`/
    `dual_connection`/`voice_prompt`/`auto_power_off`/`buttons` are set. The four commented-out
    configs have every setting `None`/`false`.
  - `qc_ultra_earbuds_caps_are_translated`: EQ 3 bands, range 8, presets flat `[0,0,0]`, bass
    boost `[8,0,0]`, bass reducer `[-8,-2,0]`, treble boost `[0,0,6]`, treble reducer
    `[0,-2,-6]`; mode presets `(0, 1, "Quiet")`, `(1, 2, "Aware")`, `(2, 34, "Immersion")`;
    `total_modes` 10, `cnc_max` 10, `cnc_step` 1, `show_cnc`, `spatial`; sidetone off 0, low 3,
    mid 2, high 1; no `anr`, no `auto_power_off`.
  - `qc35_family_caps_are_translated`: ANR off 0, low 3, high 1; auto-off
    `[0, 5, 20, 40, 60, 180]`; QC35 has no sidetone, QC35 II has it.
  - `modalias_picks_the_model`: `bluetooth:v009Ep4072d0100` → QC Ultra Earbuds;
    `bluetooth:v009Ep400cd0001` → QuietComfort 35 (lower-case hex accepted, upper-cased).
  - `modalias_needs_the_d`: `bluetooth:v009Ep4072` → `None`.
  - `vendor_literal_is_case_sensitive`: `bluetooth:V009EP4072D0100` → `None`.
  - `other_vendor_is_none`: `bluetooth:v054Cp4072d0100` → `None`.
  - `unknown_product_is_none`: `bluetooth:v009Ep9999d0100` → `None`.
  - `missing_modalias_needs_modalias`: both UUIDs, modalias `None` and `Some("")` →
    `Some(NeedsModalias)`.
  - `needs_both_uuids`: Bose UUID alone, SPP alone → `None`.
  - `bose_uuid_parses`: `Uuid128::parse("00000000-deca-fade-deca-deafdecacaff") == Some(BOSE_UUID)`.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol bose` → FAIL (module missing).
- [ ] **Step 3:** Implement, with the port header.
- [ ] **Step 4:** PASS; gates; interface-requests row.
- [ ] **Step 5:** Commit `dc-protocol: Bose model table and detection`.

### Task 3: dc-protocol: Bose frame codec and fuzz target

**Files:**
- Create: `crates/dc-protocol/src/bose/frame.rs`
- Create: `fuzz/fuzz_targets/bose_frame.rs` (+ one `[[bin]]` in `fuzz/Cargo.toml`)
- Test: `frame.rs` tests and proptests

**Interfaces:**
- `pub enum Operator { Set, Get, SetGet, Status, Error, Start, Result, Processing, Unknown(u8) }`,
  codes `00..=07` (boseBudsConfig.js:21-30); `Operator::from_nibble(u8)`, `Operator::code() -> u8`.
- `pub struct Frame { pub function: u16, pub operator: Operator, pub flags: u8, pub payload: Vec<u8> }`.
  `function` is bytes 0-1 big-endian (:152); `operator` is byte 2 `& 0x0F`; `flags` is byte 2
  `>> 4` (call 3).
- `pub fn encode(function: u16, operator: Operator, payload: &[u8]) -> Result<Vec<u8>, FrameError>`:
  `[fn_hi, fn_lo, op, len, payload…]` (`_encodeBose` :104-114). Payload over 255 bytes →
  `PayloadTooLong` (upstream truncates the length with `& 0xFF`). `Operator::Unknown` →
  `UnknownOperator(raw)`.
- `pub struct Decoder` with `Decoder::new()` and `push(&mut self, bytes: &[u8]) -> Vec<Frame>`
  (same shape as the Sony and Galaxy decoders; no `next`). A frame is complete once 4 bytes and
  then `byte[3]` payload bytes are in (`_extractMessage` :129-148). It holds at most 258 bytes,
  so upstream's 2048-byte overflow clear (:132-136) cannot happen; a doc line says so. It never
  panics.
- `pub enum FrameError { PayloadTooLong { len: usize }, UnknownOperator(u8) }`.
- Module doc: the format has no start byte and no checksum, so a lost byte desyncs the stream
  until the link reopens (as upstream). The hardware check watches for it.

- [ ] **Step 1: Write failing tests.** Provenance: `// derived-upstream: boseBudsSocket.js _encodeBose (:104-114), _extractMessage (:129-148), _parseMessage (:150-156), c7d169b, computed by hand`.
  - `encodes_reference_frames`:

    | Frame | Bytes |
    | --- | --- |
    | firmware GET (`0005`, op 1) | `00 05 01 00` |
    | battery GET (`0202`) | `02 02 01 00` |
    | ANR SETGET high (`0106`, `[01]`) | `01 06 02 01 01` |
    | audio mode START index 1 (`1F03`, `[01 00]`) | `1f 03 05 02 01 00` |
    | notifications SETGET (`0902`, `[01 80 00 02 23]`) | `09 02 02 05 01 80 00 02 23` |

  - `decodes_status`: `02 02 03 04 3c 00 00 00` → function `0x0202`, `Status`, flags 0, payload
    `3c 00 00 00`.
  - `high_nibble_is_flags`: `00 05 13 01 31` → `Status`, flags 1.
  - `unknown_operator_is_kept`: `00 05 0a 00` → `Operator::Unknown(0x0a)`.
  - `empty_payload_frame`: `00 01 03 00` → one frame, empty payload.
  - `split_across_pushes`: the 16-byte battery status of Task 8, pushed one byte at a time, gives
    one frame; two frames in one push give two.
  - `payload_too_long_is_an_error`: 256 bytes → `PayloadTooLong`.
  - proptest `round_trip`: any function, known operator and payload up to 255 bytes decodes to
    itself, split at any point.
  - proptest `never_panics`: arbitrary bytes, arbitrary splits.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the port header.
- [ ] **Step 4:** PASS; gates; `cargo +nightly fuzz build bose_frame`; run 60 s with no crash.
  The target feeds `Decoder::push` and then Task 4's `decode` once it exists (Task 4 extends the
  target by one line).
- [ ] **Step 5:** Commit `dc-protocol: Bose frame codec and fuzz target`.

### Task 4: dc-protocol: Bose messages

**Files:**
- Create: `crates/dc-protocol/src/bose/messages.rs`
- Modify: `fuzz/fuzz_targets/bose_frame.rs` (decode each frame)
- Test: `messages.rs` tests

**Interfaces (consumes Task 2 `BoseModel`/`BoseCaps`, Task 3 `Frame`/`encode`):**
- `pub mod function`: `pub const` ids from boseBudsConfig.js:38-77 for every function this plan
  sends, decodes or scrubs (`INIT 0x0001`, `FIRMWARE 0x0005`, `SERIAL 0x0007`,
  `PRODUCT_NAME 0x0102`, `VOICE_PROMPTS 0x0103`, `AUTO_POWER_OFF 0x0104`, `CNC 0x0105`,
  `ANR 0x0106`, `EQ 0x0107`, `BUTTONS 0x0109`, `DUAL_CONNECTION 0x010A`, `SIDETONE 0x010B`,
  `IN_EAR_SETTINGS 0x0110`, `AUTO_PAUSE 0x0118`, `AUTO_ANSWER 0x011B`, `AUTO_TRANSPARENCY 0x011D`,
  `BATTERY 0x0202`, `CHARGING 0x0205`, `IN_EAR 0x0209`, `0x0401..=0x040C` device management,
  `SPATIAL 0x050F`, `NOTIFICATIONS 0x0902`, `0x1F01..=0x1F0A` audio modes).
- Value types (re-exported by `dc-api` in Task 6):
  - `pub enum BudId { Single, Right, Left, Case, Unknown(u8) }`, codes 0, 1, 2, 3
    (boseBudsConfig.js:79-84). `pub struct BatteryRecord { pub bud: BudId, pub level: u8 }`.
  - `pub enum ChargeState { Charging, NotCharging, Unknown(u8) }` (call 2).
  - `pub enum AnrMode { Off, Low, High, Unknown(u8) }`, mapped through the model's `AnrValues`.
  - `pub struct Cnc { pub level: u8, pub enabled: bool }`.
  - `pub struct EqBand { pub min: i8, pub max: i8, pub gain: i8 }`.
  - `pub enum SpatialMode { Off, Still, Motion, Unknown(u8) }`, 0/1/2
    (boseBudsDevice.js:763-774, :1095-1108).
  - `pub enum Sidetone { Off, Low, Medium, High, Unknown(u8) }`, through `SidetoneValues`.
  - `pub struct VoicePrompts { pub enabled: bool, pub language: Language, pub supported: u32, pub battery_announce: Option<bool> }`,
    `battery_announce` `None` when the device does not report support.
  - `pub enum Language` for codes `0x00..=0x16` (boseBudsConfig.js:103-127, named in English:
    `EnglishUk`, `EnglishUs`, `French`, …, `Hindi`) plus `Unknown(u8)`; `Language::code()`.
- `pub enum Request`, one variant per GET and SET in the table below.
- `pub fn encode_request(request: &Request, caps: &BoseCaps) -> Result<Vec<u8>, MessageError>`
  (the framed bytes). Refusals: a feature the caps lack → `NotOnModel { what }`; a value outside
  its set → `OutOfRange { what, raw }`.
- `pub fn request_function(request: &Request) -> u16` (what releases the queue, call 4).
- `pub fn notification_blocks(caps: &BoseCaps) -> [u8; 4]` (:433-455).
- `pub enum Message { Firmware(String), Battery(Vec<BatteryRecord>), Charging(ChargeState), InEar { left: bool, right: bool }, Eq(Vec<EqBand>), Anr(AnrMode), AudioMode(u8), Cnc(Cnc), Spatial(SpatialMode), DualConnection(bool), Sidetone(Sidetone), AutoAnswer(bool), AutoPause(bool), AutoTransparency(bool), VoicePrompts(VoicePrompts), AutoPowerOff(u8), Notifications([u8; 4]), DeviceError { function: u16, code: Option<u8> }, Ignored { function: u16, operator: Operator, len: usize }, Unknown { function: u16, operator: Operator, len: usize } }`.
- `pub fn decode(frame: &Frame, model: &BoseModel) -> Result<Message, MessageError>`. In order:
  1. `Error` operator on any function → `DeviceError { function, code: payload.first() }`.
  2. A function in the table on an operator upstream does not read it on, a feature the model
     lacks (`_handleMessage` :169-358 gates by model), or an empty payload (:162-163) →
     `Ignored`.
  3. A function not in the table (device management, buttons, audio-mode lists, serial,
     product name) → `Unknown`.
  4. Otherwise the layout below.
- `pub enum MessageError { TooShort { what, len }, BadLength { what, len }, OutOfRange { what, raw }, BadUtf8 { what }, NotOnModel { what } }`.

**Bytes.** Payload layouts; framing is Task 3. Minimum lengths and trailing bytes per call 1.

| Function | GET | SET (operator) | Reply decoded (STATUS unless noted) |
| --- | --- | --- | --- |
| init `0001` (:365-368) | `00 01 01 00` | | never decoded (`Ignored` / `Unknown`) |
| notifications `0902` (:433-473) | | `09 02 02 05 01 m0 m1 m2 m3` (SETGET) | len ≥4 → `Notifications([p0..p3])`, logged only |
| firmware `0005` (:475-489) | `00 05 01 00` | | len ≥1, UTF-8 |
| battery `0202` (:505-550) | `02 02 01 00` | | legacy: len ≥1 → `[Single, p0]`; else len multiple of 4 → records `[lvl, _, _, id]` |
| charging `0205` (:552-571) | `02 05 01 00` | | len ≥1, p0 (call 2) |
| in-ear `0209` (:573-588) | `02 09 01 00` | | len ≥1, left = bit 0, right = bit 1 |
| EQ `0107` (:590-639) | `01 07 01 00` | `01 07 02 02 gain band` (SETGET) | len == 4·bands, `[min max gain id]` per band, i8; ids must be 0,1,2 in order |
| ANR `0106` (:641-659) | `01 06 01 00` | `01 06 02 01 code` (SETGET) | len ≥1, p0 via `AnrValues` |
| audio mode `1F03` (:692-710) | `1f 03 01 00` | `1f 03 05 02 index 00` (START) | STATUS or RESULT, len ≥1, p0 |
| CNC `0105` (:835-855) | `01 05 01 00` | `01 05 02 02 (max−level) (en)` (SETGET) | len ≥3, level = `cnc_max − p1` (p1 > max → `OutOfRange`), enabled = `p2 & 1` |
| spatial `050F` (:857-874) | `05 0f 01 00` | `05 0f 02 01 m` (SETGET) | len ≥1, p0 |
| multipoint `010A` (:876-894) | `01 0a 01 00` | `01 0a 02 01 b` (SETGET) | len ≥1, `p0 & 1` |
| sidetone `010B` (:897-915) | `01 0b 01 00` | `01 0b 02 02 01 code` (SETGET) | len ≥2, p1 via `SidetoneValues` |
| auto answer `011B` (:952-970) | `01 1b 01 00` | `01 1b 02 01 b` (SETGET) | len ≥1, `p0 & 1` |
| auto pause `0118` (:972-990) | `01 18 01 00` | `01 18 02 01 b` (SETGET) | len ≥1, p0 ∈ {0,1} (call 2) |
| auto transparency `011D` (:992-1010) | `01 1d 01 00` | `01 1d 02 01 b` (SETGET) | len ≥1, p0 ∈ {0,1} (call 2) |
| voice prompts `0103` (:1032-1067) | `01 03 01 00` | `01 03 02 n (en<<5 \| lang) [bat]` (SETGET), `bat` only when supported | len ≥5: enabled = bit 5 of p0, language = `p0 & 0x1F`, supported = BE u32 p1..p4; len ≥7: battery announce `Some(p6 == 1)` if `p5 == 1`, else `None` |
| auto-off `0104` (:1012-1030) | `01 04 01 00` | `01 04 02 01 minutes` (SETGET) | len ≥1, p0 minutes |

- `SetCnc`: `level` ≤ `cnc_max` and a multiple of `cnc_step`, else `OutOfRange`.
- `SelectAudioMode(index)`: `index < total_modes`, else `OutOfRange`.
- `SetEqBand { band, gain }`: `band < bands` and `|gain| ≤ range`, else `OutOfRange`.
- `SetAutoPowerOff(m)`: `m` in the model's table, else `OutOfRange`.
- `SetVoicePrompts`: language code ≤ `0x1F`, else `OutOfRange`; `battery_announce: Some` on a
  device that reported no support → `NotOnModel`.
- `notification_blocks`: blocks 0, 1, 5, 9, plus 31 if `audio_modes`; block b sets bit `b % 8`
  of byte `3 − b / 8`. Upstream's block 4 (with `dual_connection`) is left out (call 5).

- [ ] **Step 1: Write the failing tests.** Provenance as in Task 3, naming the function's lines.
  - `notification_blocks_per_model`: QC Ultra Earbuds → `80 00 02 23`; QC35, QC35 II and the
    four battery-only models → `00 00 02 23`.
  - `block_4_is_never_subscribed`: for every model, bit 4 of byte 3 is clear (`& 0x10 == 0`),
    including the models with `dual_connection` (owner ruling, call 5).
  - `get_requests_match_upstream`: every GET in the table, byte for byte.
  - `set_requests_match_upstream`:
    - `SetAnr(High)` on QC35 → `01 06 02 01 01`; `Low` → `… 01 03`; `Off` → `… 01 00`.
    - `SetCnc { level: 7, enabled: true }` → `01 05 02 02 03 01`; level 10 off → `… 02 00 00`.
    - `SetEqBand { band: 2, gain: -2 }` → `01 07 02 02 fe 02`.
    - `SelectAudioMode(1)` → `1f 03 05 02 01 00`.
    - `SetSpatial(Motion)` → `05 0f 02 01 02`.
    - `SetSidetone(Low)` → `01 0b 02 02 01 03`.
    - `SetVoicePrompts { enabled: true, language: EnglishUs, battery_announce: None }` →
      `01 03 02 01 21`; with `Some(false)` → `01 03 02 02 21 00`.
    - `SetAutoPowerOff(20)` → `01 04 02 01 14`.
    - `SetAutoPause(true)` → `01 18 02 01 01`.
  - `set_refusals`: ANR on QC Ultra Earbuds → `NotOnModel`; CNC level 11 → `OutOfRange`; mode
    index 10 → `OutOfRange`; EQ gain 9 → `OutOfRange`; auto-off 30 → `OutOfRange`; language
    `0x20` → `OutOfRange`; `AnrMode::Unknown(5)` → `OutOfRange`.
  - `battery_records`: QC Ultra Earbuds
    `02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03` → Left 70, Right 65, Case 50; QC35
    `02 02 03 01 50` → Single 80; QC Ultra Headphones `02 02 03 04 3c 00 00 00` → Single 60;
    a record with id `07` → `BudId::Unknown(7)`; a 6-byte non-legacy payload → `BadLength`.
  - `charging_bytes`: `01` → `Charging`, `00` → `NotCharging`, `02` → `Unknown(2)`.
  - `in_ear_bits`: `03` → both; `01` → left only; `02` → right only.
  - `eq_layout`: `01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02` → `[(−8, 8, 0), (−8, 8, 2), (−8, 8, −2)]`;
    11 bytes → `BadLength`; band ids `00 02 01` → `OutOfRange { what: "eq band id" }`.
  - `cnc_layout`: `0a 00 01` → level 10 on; `0a 03 00` → level 7 off; `0a 0b 01` → `OutOfRange`;
    len 2 → `TooShort`.
  - `voice_prompts_layout`: `21 00 00 00 03 01 00` → on, `EnglishUs`, supported `0x3`, announce
    `Some(false)`; `01 00 00 00 03` → off, `None`; `21 00 00 00 03 00 01` → `None`; len 4 →
    `TooShort`; language `0x1f` → `Language::Unknown(0x1f)`.
  - `sidetone_and_anr_values`: sidetone `01 02` → Medium, `01 07` → `Unknown(7)`; ANR `03` → Low,
    `02` → `Unknown(2)`; ANR `01 0b` → High (trailing byte ignored, call 1).
  - `auto_pause_out_of_set_is_an_error`: `02` → `OutOfRange`; auto answer `03` → true (`& 1`).
  - `spatial_values`: `00 01 02` → Off/Still/Motion; `03` → `Unknown(3)`.
  - `audio_mode_on_status_and_result`: `1f 03 03 01 02` and `1f 03 06 01 02` → `AudioMode(2)`;
    on `Processing` → `Ignored`.
  - `operators_and_gating`: ANR on `Result` → `Ignored`; any function on `Error` →
    `DeviceError { code: Some(p0) }` (empty payload → `code: None`); EQ on QC35 → `Ignored`;
    in-ear on QC35 → `Ignored`; empty payload → `Ignored`; `04 04 03 …` and `1f 06 03 …` →
    `Unknown`.
  - `firmware_text`: `31 2e 32 2e 33` → "1.2.3"; `ff` → `BadUtf8`.
  - proptest `decode_never_panics` over every model and arbitrary frames.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the port header.
- [ ] **Step 4:** PASS; gates; fuzz 60 s.
- [ ] **Step 5:** Commit `dc-protocol: Bose messages`.

### Task 5: dc-protocol: Bose recording scrubber

**Files:**
- Create: `crates/dc-protocol/src/bose/scrub.rs`
- Test: `scrub.rs` tests

**Interfaces:**
- `pub struct BoseScrubber` with `pub fn new(rules: ScrubRules) -> Self`,
  `pub fn push(&mut self, bytes: &[u8]) -> Scrubbed`, `pub fn finish(&mut self) -> Scrubbed`.
  It reuses `sony::scrub::{ScrubRules, Scrubbed}`, as `GalaxyScrubber` does.
- It walks frames with Task 3's length rule.
  - **Kept payloads** (the functions whose layout Task 4 decodes and which carry no personal
    data): `0005`, `0202`, `0205`, `0209`, `0107`, `0106`, `1F03`, `0105`, `050F`, `010A`,
    `010B`, `011B`, `0118`, `011D`, `0103`, `0104`, `0902`. The address (both byte orders) and
    every name in the rules are still masked inside them, as the Sony scrubber's search does.
  - **Every other function's payload** (device management `04xx`, serial `0007`, product name
    `0102`, audio-mode configs `1F06`, buttons, anything unknown) has every payload byte set to
    `00`; the header is kept, so the stream still frames. Each such frame counts `masked += 1`.
  - A partial frame left at `finish` is masked whole and counts `unmasked += 1` (as Galaxy's
    unframed runs).

- [ ] **Step 1: Write the failing tests** (frames built from Task 3/4 layouts; provenance
  `boseBudsSocket.js _parseAllBTDevices (:1098-1123), _parseBTDeviceInfo (:1130-1142)`, computed
  by hand):
  - `device_list_and_info_are_masked`: `04 04 03 0d 02` + `02 00 00 aa 00 01` + `02 00 00 aa 00 02`
    and `04 05 03 13 02 00 00 aa 00 01 01 00 00` + "Desk Laptop" → payloads all `00`, headers
    unchanged, `masked == 2`.
  - `serial_product_name_and_mode_config_are_masked`: `00 07`, `01 02`, `1f 06` frames.
  - `battery_and_firmware_are_kept`: the Task 4 battery frame and firmware "1.2.3" come out
    unchanged, `masked == 0`.
  - `address_inside_kept_payload_is_masked`: a firmware payload holding `02 00 00 00 00 01` and,
    in another frame, `01 00 00 00 00 02` (reversed), with rules address `02:00:00:00:00:01` →
    both masked; a firmware payload holding "Pocket Buds" with that name in the rules → masked.
  - `frames_split_across_pushes`: the device-list frame one byte at a time → the same output.
  - `partial_frame_at_finish_is_unmasked`: three header bytes left → masked, `unmasked == 1`.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the port header.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Bose recording scrubber`.

### Task 6: dc-api: Bose kind, snapshot readings and setting variant

**Files:**
- Create: `crates/dc-api/src/bose_snapshot.rs` (`BoseReadings`, `BoseSetting`,
  `bose_unreadable`, `bose_parts`)
- Modify: `crates/dc-api/src/snapshot.rs`: field `pub bose: Option<BoseReadings>` (`None` in
  `not_connected`), the `make_stale` visit, `Setting::Bose(BoseSetting)`, re-exports
- Modify: `crates/dc-api/src/manager.rs`: `Kind::Bose(&'static BoseModel)`; `Kind::of` tries
  `match_bose` after Galaxy and before Sony (`NeedsModalias` maps to `Kind::NeedsModalias`); one
  arm in `unreadable`, `snapshot`, the protocol-header match (`None`), `session_of` and the
  upsert match
- Modify: `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Bose { model }`; `profile()` →
  `LinkProfile::Rfcomm { service: SPP_UUID }`; `run()` → a stub that Task 8 replaces (it idles
  until `Close`, with every reading `NotReadYet`); `unreadable()` → `bose_unreadable`
- Modify: `crates/dc-api/src/pairing.rs` (`recognise`: `Kind::Bose(m)` →
  `Recognition::Model { name, brand: Bose, support: Support::CliOnly }`)
- Modify: `crates/dc-api/src/session/sony_v1/write.rs`, `session/galaxy/write.rs`: one arm each,
  `Setting::Bose(_)` → `FeatureNotOnModel`
- Modify: `crates/dc-api/src/lib.rs` (`mod bose_snapshot;`, re-exports)
- Modify: `crates/dc-cli/src/main.rs`: `Setting::Bose(_)` arm in the confirmed-value match that
  renders nothing yet (Task 10 fills it), so the workspace builds
- Modify: `docs/interface-requests.md` (rows)
- Test: `crates/dc-api/src/manager/bose_tests.rs` (new; `mod bose_tests;` in `manager.rs`
  `#[cfg(test)]`), `bose_snapshot.rs` tests

**Interfaces:**
- `pub struct BoseReadings`, each documented; a feature the model lacks is
  `Unsupported { reason: "not available on <model name>" }`:
  - `in_ear: Vec<PartReading<bool>>` (Left, Right; empty on single-battery models, whose field
    doc says so)
  - `anr: Reading<WriteState<AnrMode>>`
  - `noise_cancelling: Reading<WriteState<Cnc>>`
  - `audio_mode: Reading<WriteState<AudioMode>>`, `pub struct AudioMode { pub index: u8, pub name: Option<&'static str> }`
    (call 10)
  - `eq: Reading<WriteState<Vec<EqBand>>>`
  - `spatial: Reading<WriteState<SpatialMode>>`
  - `multipoint`, `auto_answer`, `auto_pause`, `auto_transparency`: `Reading<WriteState<bool>>`
  - `sidetone: Reading<WriteState<Sidetone>>`
  - `voice_prompts: Reading<WriteState<VoicePrompts>>`
  - `auto_power_off: Reading<WriteState<u8>>` (minutes; 0 is never)
- `pub enum BoseSetting`: `Anr(AnrMode)`, `NoiseCancelling { level: Option<u8>, enabled: Option<bool> }`,
  `AudioMode(u8)`, `Eq([Option<i8>; 3])`, `Spatial(SpatialMode)`, `Multipoint(bool)`,
  `Sidetone(Sidetone)`, `AutoAnswer(bool)`, `AutoPause(bool)`, `AutoTransparency(bool)`,
  `VoicePrompts { enabled: Option<bool>, language: Option<Language>, battery_announce: Option<bool> }`,
  `AutoPowerOff(u8)`. `None` parts follow call 8.
- `pub(crate) fn bose_unreadable(s: &mut DeviceSnapshot, model: &BoseModel, error: &ReadError)`.
- Snapshot rules for a Bose device:
  - `model = Some(name)`, `class`, `brand = Some(Bose)`, `parts = model.parts`,
    `settings = SettingsSupport::CliOnly`, `bose = Some(..)`.
  - Every Sony-only field: `Unsupported { reason: "not available on <model>" }`. `firmware` and
    `battery` are the generic fields.
  - Disconnected: last values `Stale`, never `Live` (the `make_stale` visit).
  - On every non-Bose device `bose` is `None`.

- [ ] **Step 1: Write failing tests:**
  - `bose_kind_by_uuid_and_modalias`: UUIDs `[BOSE_UUID, SPP_UUID]`, modalias
    `bluetooth:v009Ep4072d0100`, name "Pocket Buds" → `Kind::Bose(QC Ultra Earbuds)`; the
    snapshot model is "QuietComfort Ultra Earbuds", brand `Bose`, parts `[Left, Right, Case]`,
    `CliOnly`.
  - `bose_waits_for_modalias`: the same without modalias → `Kind::NeedsModalias`; nothing opened.
  - `bose_device_opens_on_spp`: the recorded transport sees `open(addr, Rfcomm { SPP_UUID })`.
  - `bose_sony_fields_are_unsupported`, `bose_features_not_on_model_are_unsupported` (QC Ultra
    Headphones: every `BoseReadings` field but none is `Unsupported`, `in_ear` empty).
  - `other_devices_have_no_bose_readings`: the XM4 and Buds Pro fixture snapshots have
    `bose == None`; their other fields unchanged.
  - `make_stale_marks_bose_readings`.
  - `sony_and_galaxy_sessions_refuse_bose_setting`.
  - `pairing_recognises_bose_as_cli_only`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; every existing test unedited;
  gates; interface-requests rows.
- [ ] **Step 5:** Commit `dc-api: Bose kind, snapshot readings and setting variant`.

### Task 7: dc-api: frame tap and replay header for Bose

**Files:**
- Modify: `crates/dc-api/src/frames.rs`:
  - `pub(crate) fn bose_of(device: &PairedDevice) -> Option<BoseMatch>`, the one place the facts
    become the Bose decision (as `galaxy_of`); `Kind::of` calls it (replacing Task 6's direct
    call).
  - `Tap` gains `bose: Arc<Mutex<BTreeSet<BtAddr>>>`, filled in `paired_devices` for every
    `BoseMatch::Model`, never removed (same reasoning as the Galaxy map).
  - `TapScrubber::Bose(BoseScrubber)`, chosen in `open` before the UUID arms when the address is
    in the set.
- Modify: `crates/dc-api/src/testing.rs`: a fixture `model` header naming a Bose model presents
  the device with `[BOSE_UUID, SPP_UUID]` and modalias `bluetooth:v009Ep<id>d0000` (the `modalias`
  header still overrides). Doc line added to the header list.
- Modify: `crates/dc-api/tests/manager/main.rs` (`mod bose;`)
- Create: `crates/dc-api/tests/manager/bose.rs`
- Test: `crates/dc-api/tests/frames.rs` (new test only), `testing.rs` tests

- [ ] **Step 1: Write failing tests:**
  - `bose_link_uses_the_bose_scrubber` (`tests/frames.rs`): a tap over a Bose device masks a
    pushed `04 04` device list, keeps the battery frame, and reports `masked == 1`.
  - `galaxy_and_sony_taps_unchanged`: the existing tap tests pass unedited (no new test needed;
    named in the commit).
  - `replay_model_header_resolves_bose` (`testing.rs`): `# model: QuietComfort 35 II` → UUIDs
    `[BOSE_UUID, SPP_UUID]`, modalias `bluetooth:v009Ep4020d0000`; `Kind::of` is Bose QC35 II.
  - `bose_device_is_listed_with_its_model` (`tests/manager/bose.rs`): a replayed Bose fixture
    header (no frames yet) lists the device with model, brand and `CliOnly`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Bose frame tap and replay model header`.

### Task 8: dc-api: Bose session init and reads, with derived fixtures

**Files:**
- Create: `crates/dc-api/src/session/bose.rs` (the task loop), `session/bose/queue.rs` (call 4),
  `session/bose/values.rs` (pure `Message` → `BoseReadings`/battery mapping),
  `session/bose/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (`pub(crate) mod bose;`)
- Modify: `crates/dc-api/src/manager/supervisor.rs` (replace the Task 6 stub with `run_bose`)
- Create: `crates/dc-api/tests/fixtures/qc_ultra_earbuds_init_derived.txt`,
  `qc35_ii_init_derived.txt`, `qc_ultra_headphones_init_derived.txt`

**Interfaces:**
- `pub(crate) async fn run_bose(link, model: &'static BoseModel, clock, state, commands) -> SessionEnd`,
  the signature of `run_galaxy`.
- `queue.rs`: `pub(crate) const QUEUE_RELEASE: Duration = Duration::from_millis(250)` (:80);
  a FIFO of `Request`s; `on_frame(function)` releases the head when it matches.
- Init per call 5. `Refresh` re-runs the GET list (not INIT, not notifications), never while
  another refresh is queued.
- Mapping (`values.rs`):
  - Battery per call 2 and call 9; a record for a part the model lacks is ignored and logged.
  - In-ear: Left and Right `PartReading<bool>`.
  - EQ, CNC, ANR, mode (name per call 10), spatial, multipoint, sidetone, auto *, voice prompts,
    auto-off: `Confirmed(value)` with the frame's freshness.
  - `DeviceError` for a GET → `Unsupported { reason: "the device reported an error for this request" }`.
  - `Ignored`/`Unknown`: logged (function, operator, length) and dropped.
  - `Notifications`: logged as the block list only.
- Disconnect makes every value `Stale` (Task 6 `make_stale`).

**Fixture rules:**
- Header: `provenance: derived-upstream`;
  `upstream: boseBudsSocket.js (postConnectInitialization :48-53, _getConfiguration :370-431, _setNotificationByBlock :433-455, _encodeBose :104-114, _extractMessage :129-148, the _parse* functions named in Task 4), boseBudsDevice.js isBoseBuds :21-44, deviceConfigs/<file>.js, commit c7d169b`;
  `model`; `address: 02:00:00:00:00:01`; `name` ("Pocket Buds" or "Studio Cans");
  `note`: values and the bytes upstream does not read are synthetic, not observed; reply
  layouts follow the parse functions; our init omits serial, audio-mode lists, buttons, routing
  and pairing mode, and does not subscribe notification block 4 (call 5).
- Timing: request at `t`, its reply at `t + 20`, the next request at `t + 21`, starting at 0.

**Fixture frames** (out → in). Meanings derived-upstream from Task 4's table.

| Step | `qc_ultra_earbuds_init_derived.txt` (4072) | `qc35_ii_init_derived.txt` (4020) |
| --- | --- | --- |
| init | (not legacy) | `00 01 01 00` → `00 01 03 00` (empty, ignored) |
| notifications | `09 02 02 05 01 80 00 02 23` → `09 02 03 04 80 00 02 23` | `09 02 02 05 01 00 00 02 23` → `09 02 03 04 00 00 02 23` |
| firmware | `00 05 01 00` → `00 05 03 05 31 2e 32 2e 33` ("1.2.3") | → `00 05 03 05 34 2e 35 2e 36` ("4.5.6") |
| battery | `02 02 01 00` → `02 02 03 0c 46 00 00 02 41 00 00 01 32 00 00 03` (L70 R65 case 50) | → `02 02 03 01 50` (80) |
| charging | `02 05 01 00` → `02 05 03 01 01` (case charging) | → `02 05 03 01 00` (not charging) |
| in-ear | `02 09 01 00` → `02 09 03 01 03` (both in) | (single: not sent) |
| EQ | `01 07 01 00` → `01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 fe 02` (0, 2, −2) | (not sent) |
| ANR | (not sent) | `01 06 01 00` → `01 06 03 02 01 0b` (High; trailing byte ignored) |
| audio mode | `1f 03 01 00` → `1f 03 03 01 00` (index 0, Quiet) | (not sent) |
| CNC | `01 05 01 00` → `01 05 03 03 0a 00 01` (level 10, on) | (not sent) |
| spatial | `05 0f 01 00` → `05 0f 03 01 00` (Off) | (not sent) |
| multipoint | `01 0a 01 00` → `01 0a 03 01 01` (on) | → `01 0a 03 01 00` (off) |
| sidetone | `01 0b 01 00` → `01 0b 03 02 01 03` (Low) | → `01 0b 03 02 01 02` (Medium) |
| auto answer | `01 1b 01 00` → `01 1b 03 01 00` (off) | (not sent) |
| auto pause | `01 18 01 00` → `01 18 03 01 01` (on) | (not sent) |
| auto transparency | `01 1d 01 00` → `01 1d 03 01 01` (on) | (not sent) |
| voice prompts | `01 03 01 00` → `01 03 03 07 21 00 00 00 03 01 00` (on, English US, UK+US, announce off) | → `01 03 03 05 01 00 00 00 03` (off, English US, no announce) |
| auto-off | (not sent) | `01 04 01 00` → `01 04 03 01 14` (20 min) |

`qc_ultra_headphones_init_derived.txt` (4066): notifications `09 02 02 05 01 00 00 02 23` →
`09 02 03 04 00 00 02 23`; firmware → "7.8.9" (`37 2e 38 2e 39`); battery →
`02 02 03 04 3c 00 00 00` (Single 60); charging → `02 05 03 01 01` (charging). Nothing else.

- [ ] **Step 1: Write the fixtures**, each line checked with a scratch encoder that is never
  committed (first proving it reproduces the Task 3 reference frames).
- [ ] **Step 2: Write failing tests in `tests/reads.rs`:**
  - `bose_streams_parse_and_render_canonically` (as the Galaxy fixture test).
  - `qc_ultra_earbuds_init_reads_every_value`: firmware "1.2.3"; Left 70, Right 65 (charging
    `None`), Case 50 charging; in-ear both; EQ `[0, 2, −2]` with ±8; mode `{0, Some("Quiet")}`;
    CNC 10 on; spatial Off; multipoint on; sidetone Low; auto answer off, pause on, transparency
    on; voice prompts on, `EnglishUs`, announce `Some(false)`; ANR and auto-off `Unsupported`.
    Every value `Snapshot` at its fixture time.
  - `qc35_ii_init_reads_every_value`: INIT is the first frame out; Single 80 not charging; ANR
    High; multipoint off; sidetone Medium; voice off, announce `None`; auto-off 20; in-ear empty;
    EQ, CNC, mode, spatial, auto * `Unsupported`.
  - `qc_ultra_headphones_reads_battery_and_firmware_only`: Single 60 charging, "7.8.9"; every
    setting `Unsupported`.
  - `init_never_asks_serial_or_lists`: no frame out with function `0007`, `0102`, `0109`,
    `0404`, `040C`, `0408`, `1F01`, `1F02`, `1F05`, `1F08`.
  - `unanswered_get_is_no_reply_and_next_is_sent`: the QCUE stream with the sidetone reply
    removed. 250 ms after the sidetone GET the auto-answer GET goes out; sidetone is
    `Error(NoReply)`; everything else as above.
  - `late_reply_still_applies`: the sidetone reply arriving 400 ms after its GET → sidetone Low
    (`Live`, as it is no longer the request in flight).
  - `push_is_live`: after init, `01 05 03 03 0a 03 01` → CNC 7 on, `Live`; `02 09 03 01 01` →
    left in, right out, `Live`.
  - `battery_edge_values`: records `00 00 00 02` (left 0) → Left `Error(NotReported)`;
    `65 00 00 01` (101) → Right `Error(InvalidValue)`; id `00` on QCUE → ignored (no Single part);
    id `07` → ignored.
  - `charging_before_level_is_held`: charging push before any battery → no battery part yet;
    the next battery record for the case carries `charging: Some(true)`.
  - `device_error_on_get_is_unsupported`: sidetone answered `01 0b 04 01 05` → sidetone
    `Unsupported` with the call 3 reason; the queue moves on at once.
  - `disconnect_makes_values_stale`, `refresh_rereads_without_init`.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the port header naming `boseBudsSocket.js`
  (queue, init, parse) and `boseBudsDevice.js` (battery and charging use).
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: Bose session init and reads (derived fixtures)`.

### Task 9: dc-api: Bose writes confirmed by the device

**Files:**
- Create: `crates/dc-api/src/session/bose/write.rs`, `session/bose/tests/writes.rs`

**Interfaces:**
- `pub(crate) fn plan_write(setting: &BoseSetting, current: &BoseReadings, model: &BoseModel) -> Result<Vec<Request>, ApiError>`:
  the SET (or, for EQ, the per-band SETs, call 7) to send. Refusals, before any byte:
  - the model lacks the feature → `FeatureNotOnModel`;
  - the reading is `Unsupported` (the device errored its GET) → `NotSupported { reason }`;
  - a missing part without a `Live`/`Snapshot` value → `StateUnknown` (call 8);
  - out of range (Task 4 refusals; EQ also against the band's reported `min..=max`; a voice
    language not in the reported `supported` mask; battery announce on a device that reported
    no support) → `InvalidValue`;
  - another write pending → `WritePending`.
- The session matches `Setting` exhaustively and refuses every non-`Bose` variant with
  `FeatureNotOnModel`.
- Flow per call 6: mark `Pending`, send, confirm on the matching STATUS (RESULT or STATUS for the
  mode), `NotConfirmed` on ERROR, another value, or `WRITE_WAIT` (5 s). Never re-sent.

Worked bytes (derived-upstream: the SET functions in Task 4; the confirmation is ours, rule A5).
All over the QCUE stream unless named.

- [ ] **Step 1: Write the failing tests:**
  - `cnc_write_confirmed`: `NoiseCancelling { level: Some(7), enabled: None }` → out
    `01 05 02 02 03 01`, in `01 05 03 03 0a 03 01` → `Confirmed(Cnc { 7, true })`; one SET.
  - `audio_mode_write_confirmed_by_result`: `AudioMode(1)` → out `1f 03 05 02 01 00`, in
    `1f 03 06 01 01` → `Confirmed({1, Some("Aware")})`.
  - `anr_write_confirmed` (QC35 II stream): `Anr(Low)` → `01 06 02 01 03`, in `01 06 03 01 03`.
  - `eq_writes_only_changed_bands`: `Eq([None, Some(2), Some(4)])` from `[0, 2, −2]` → exactly one
    SET `01 07 02 02 04 02`; in `01 07 03 0c f8 08 00 00 f8 08 02 01 f8 08 04 02` → `Confirmed`.
  - `eq_stops_at_first_unconfirmed_band`: `Eq([Some(3), None, Some(4)])` → `01 07 02 02 03 00`;
    the reply still shows bass 0 → `NotConfirmed`, and no treble SET is sent.
  - `eq_unchanged_sends_a_get`: `Eq([Some(0), None, None])` → out `01 07 01 00`, reply as init →
    `Confirmed`.
  - `error_reply_is_not_confirmed`: `Sidetone(High)` → `01 0b 02 02 01 01`, in `01 0b 04 01 05` →
    `NotConfirmed`, sidetone shows Low.
  - `other_value_is_not_confirmed_and_not_resent`: `AutoPause(false)` → `01 18 02 01 00`, in
    `01 18 03 01 01` → `NotConfirmed`; one SET.
  - `silence_is_not_confirmed_after_5s`: `Spatial(Still)` → `05 0f 02 01 01`, nothing for 5 s →
    `NotConfirmed`; one SET.
  - `voice_prompts_write_keeps_given_parts`: `VoicePrompts { enabled: Some(false), language: None, battery_announce: None }`
    → `01 03 02 02 01 00` (language and announce from the `Snapshot`), in
    `01 03 03 07 01 00 00 00 03 01 00` → `Confirmed`.
  - `auto_off_write_confirmed` (QC35 II): `AutoPowerOff(60)` → `01 04 02 01 3c`, in
    `01 04 03 01 3c`.
  - `refusals_send_nothing`: ANR on QCUE (`FeatureNotOnModel`); EQ gain 9 (`InvalidValue`); a
    language not in mask `0x3` (`InvalidValue`); CNC with the CNC reading `Stale` and level
    missing (`StateUnknown`); a second write while one is pending (`WritePending`); a Galaxy
    setting (`FeatureNotOnModel`). The recorded transport sees no frame out for any.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Bose writes confirmed by the device`.

### Task 10: dc-cli: Bose status lines and `dc set <device> bose …`

**Files:**
- Create: `crates/dc-cli/src/args_bose.rs` (`BoseChange`), `crates/dc-cli/src/render_bose.rs`
- Modify: `crates/dc-cli/src/args.rs` (one variant: `/// Bose settings.` `#[command(subcommand)] Bose(BoseChange)`),
  `render.rs` (one branch in each function that branches on `s.galaxy`, for `s.bose`),
  `select.rs` (`bose_settled`, one call), `main.rs` (`mod` lines; the `setting()` arm; the
  confirmed-value arm from Task 6 now renders)
- Create: `crates/dc-cli/tests/bose.rs` (its own small helpers, so `tests/cli.rs` is untouched)

The group is nested, not flattened as Galaxy's is, so Bose names never collide with Sony, Galaxy
or the other brands landing in parallel (`sidetone` and `auto-power-off` already exist with other
values). Owner ruling: accepted, and now the convention for every brand ported after Galaxy.

**Interfaces:**
- Subcommands (each says on which models it exists; a model without it is refused by `dc-api`):
  - `anr off|low|high`
  - `noise-cancelling [--level 0..=10] [--enabled on|off]` (at least one)
  - `mode <0..=9>`
  - `eq [--bass n] [--mid n] [--treble n]` (at least one) and
    `eq-preset flat|bass-boost|bass-reducer|treble-boost|treble-reducer` (expands to the three
    bands from the model table, call 7)
  - `spatial off|still|motion`
  - `sidetone off|low|medium|high`
  - `auto-answer on|off`, `auto-pause on|off`, `auto-transparency on|off`, `multipoint on|off`
  - `voice-prompts [--enabled on|off] [--language <name>] [--battery-announce on|off]` (at least
    one); language names kebab-case (`english-us`, `french`, …)
  - `auto-power-off never|5m|20m|40m|1h|3h` (configureWindow.js:566-573)
- Status labels, stable for `watch`: `In ear`, `Noise cancelling` (ANR), `Noise cancelling level`,
  `Mode`, `Equalizer`, `Spatial audio`, `Sidetone`, `Auto answer`, `Auto pause`,
  `Auto transparency`, `Multipoint`, `Voice prompts`, `Auto power off`. Battery and firmware keep
  their lines. Lines for `Unsupported` "not available on" readings are omitted, as Galaxy's.
- Value copy: in ear `Left in ear, right out`; mode `Quiet (mode 0)` or `mode 4 (name not read)`;
  EQ `bass 0, mid +2, treble -2`; voice prompts `on, English (US), battery announce off`; auto
  power off `never` / `after 20 minutes`; unknown values `unrecognised value 0xNN`; not
  confirmed: the existing `Not confirmed: still on <value>`, exit 3.

- [ ] **Step 1: Write the failing tests (`tests/bose.rs`):**
  - `bose_status_shows_every_reading_with_freshness`: `--replay qc_ultra_earbuds_init_derived.txt`
    → every label above that the model has, with the fixture values and `read …`.
  - `qc35_ii_status`: the QC35 II replay → `Noise cancelling: high`, `Auto power off: after 20 minutes`.
  - `set_cnc_confirmed`: a replay extended with Task 9's CNC exchange → `Confirmed`, exit 0.
  - `set_refused_feature_exits_1`: `bose anr high` on the QCUE replay → the refusal text, exit 1,
    no frame out.
  - `set_not_confirmed_exits_3`: the error-reply exchange.
  - `eq_preset_expands_to_bands`: `bose eq-preset bass-boost` on the QCUE replay sends
    `01 07 02 02 08 00` first.
  - `sony_and_galaxy_status_unchanged`: the existing XM4 and Buds Pro golden outputs, byte for
    byte.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Bose status and settings`.

### Task 11: docs

**Files:**
- Modify: `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`,
  `CHANGELOG.md`

- [ ] **Step 1: `docs/devices.md`:** seven Bose rows, 🟡 Untested:
  - QC Ultra Earbuds, QC35, QC35 II: "not tested on hardware; settings in `dc`, not in the app".
  - The other four: "not tested on hardware; battery, charging, in-ear and firmware only
    (settings are off upstream)".
  - A Bose hardware checklist (the Task 12 steps).
- [ ] **Step 2: `docs/brands.md`:** the Bose row → **Supported (Untested)**, source "BudsLink
  `boseBuds/` at `c7d169b`", transport "RFCOMM (serial UUID)", models "7 models,
  [devices.md](devices.md). **Settings in `dc`:** QC Ultra Earbuds, QC35, QC35 II. **Battery and
  firmware only:** QC Earbuds II, QC Ultra Earbuds (2nd Gen), QC Ultra Headphones and (2nd Gen).
  Nothing is tested on Bose hardware"; update the 0.1.0/next-release sentence if the integration
  branch has one.
- [ ] **Step 3: `docs/upstream-sync.md`:** a `boseBuds` row in Brand modules at `c7d169b` (files
  as in this plan's Architecture); deviation rows for call 1 (one row per minimum-length read,
  "pending observed captures"; EQ exact and battery whole records named), calls 2, 3, 5 (what
  is not sent, and block 4 not subscribed: "add back with a test if the buds need it"), 6, 7
  (the EQ get-when-unchanged and the band-id check) and 9's held charging; a note row that four
  configs have every setting commented out upstream and that `QC35SE.js` is the QC35 II.
- [ ] **Step 4: `docs/m1-follow-ups.md`:** a "Bose" section with each item under **Not in this
  plan**, plus "observed fixtures replace the derived ones".
- [ ] **Step 5: `CHANGELOG.md`:** under `## Unreleased` (add the heading if the integration
  branch has none) → `### Added`: one bullet "Bose: seven QuietComfort models recognised;
  battery, charging, in-ear and firmware on all; settings on the QC Ultra Earbuds, QC35 and QC35
  II in `dc` (`dc set <device> bose …`). Not tested on Bose hardware."
- [ ] **Step 6:** Commit `docs: Bose models untested, deviations and follow-ups`.

### Task 12: hardware check (a person with a Bose device)

The owner has no Bose hardware (test devices: Windows, Mac, WH-1000XM4), so this task waits for
a contributor or a borrowed device (owner ruling: every model ships Supported (Untested); this
is the owner/contributor check). Until then every Bose row stays 🟡 Untested. Linux, the device
paired.

- [ ] **Step 1: Recognition.** `dc list` shows the model. Note the modalias BlueZ reports and
  whether the Bose UUID is listed before or only after the first connect (`NeedsModalias`).
- [ ] **Step 2: Transport.** The SPP channel opens while a phone is connected; note what a busy
  channel looks like.
- [ ] **Step 3: Reads.** `dc --trace-frames record <id> --out <scratch>/bose.txt`, then
  `dc status`. Note for each GET whether it is answered within 250 ms (call 4), the real
  payload lengths (call 1: battery record bytes 1-2, CNC byte 0, ANR trailing bytes, voice
  prompt length), what the notification reply holds, what INIT returns on a QC35, and whether a
  lost byte ever desyncs the stream.
- [ ] **Step 4: Writes.** Toggle each setting with `dc set <id> bose …` and see `Confirmed`. Note
  whether each SETGET is answered by a STATUS carrying the value (call 6), and whether a refused
  write comes back as ERROR.
- [ ] **Step 5: Privacy check** on the recording: grep for the device and phone addresses (text and
  both byte orders) and names; nothing is found and `dc record` reports `unmasked 0`.
- [ ] **Step 6: Observed fixture.** Commit the scrubbed recording as
  `crates/dc-api/tests/fixtures/<model>_observed.txt` with `provenance: observed`, model,
  firmware, OS and date; add one replay test; mark the model ✅ Verified (Linux) in
  `docs/devices.md`.
