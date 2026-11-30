# Cambridge Audio (Melomania A100): Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises the Cambridge Audio Melomania A100 and shows:
- battery (left, right, case) and firmware;
- noise control, the seven-band user EQ (with upstream's six named presets), dynamic EQ, gaming
  mode, wear detection, mono, sleep mode, voice prompts, auto power off, the eight touch controls,
  and LDAC (read only).

`dc` also changes every one of those settings except LDAC. Each value carries its freshness. A
change counts as applied only once the buds report the new value in a reply to a read we send.
The app lists the device with battery and link state and says its settings are not in the app yet
(use `dc`), as Sony v2 does.

**Models covered:** Melomania A100 (`deviceConfigs/MelomaniaA100.js`, the only upstream model).

**Upstream supports, deliberately left out:**
- **Writing LDAC** (`setLdac`, cambridgeBudsSocket.js:296-298). Upstream's own UI says "The
  earbuds reconnect when this changes" (configureWindow.js:179). That is disruptive (rule A4),
  and dc-api has no confirmed-write path for a setting yet: only `forget` takes a
  `Confirmation`. Also, the confirmation could never arrive on the link the write was sent on.
  LDAC is read and shown. The encoder is in `dc-protocol`, but no `Setting` sends it. Follow-up.
- **The silent switch to the user EQ bank at connect** (cambridgeBudsSocket.js:166-171). See call 2.
- **A `dc record` scrubber for GAIA frames.** Cambridge connects on the generic SPP UUID, so the
  frame tap uses the existing unframed scrubber. It masks address and name patterns and prints the
  "not masked" warning. No frame upstream reads carries a serial or a host name. Follow-up if an
  observed capture shows one.
- **The model fallback `?? CambridgeBudsModelList[0]`** (cambridgeBudsDevice.js:99). It is a guess.
- **App screens** (mock first). Windows and macOS transports (none exist yet for any brand).

## Shared files (every edit additive: a variant, an arm, a field, a `mod`/`use` line or a row)

| File | Task | Edit |
| :--- | :--- | :--- |
| `crates/dc-core/src/device.rs` | 4 | `Brand::CambridgeAudio` variant |
| `crates/dc-app/src/view/add.rs` (:122, :137) | 4 | one `Brand` arm each in `art()` and `tone()` |
| `crates/dc-app/src/view/device.rs` (:650) | 4 | one `brand_label` arm |
| `crates/dc-cli/src/pair.rs` (:184) | 4 | one `brand_label` arm |
| `crates/dc-protocol/src/lib.rs` | 1 | `pub mod cambridge;` |
| `crates/dc-protocol/src/hint.rs` | 5 | `NameMatch::Cambridge`, one lookup line in `likely_model_by_name` |
| `fuzz/Cargo.toml` | 2 | one `[[bin]]` entry |
| `crates/dc-api/src/lib.rs` | 5 | `mod cambridge_snapshot;`, re-exports |
| `crates/dc-api/src/snapshot.rs` | 5 | field `cambridge`, `None` in `not_connected`, one line in `make_stale`, `Setting::Cambridge` |
| `crates/dc-api/src/manager.rs` | 5 | `Kind::Cambridge`, `Kind::NeedsName`, one line in `Kind::of`, one arm in each `Kind` match (:180, :198, :551, :676-679, :905) |
| `crates/dc-api/src/manager/supervisor.rs` | 5, 6 | `SessionKind::Cambridge`, one arm in `profile`/`run`/`unreadable` |
| `crates/dc-api/src/pairing.rs` (:896) | 5 | `Kind::Cambridge` and `Kind::NeedsName` arms |
| `crates/dc-api/src/scan.rs` (:73) | 5 | `NameMatch::Cambridge` arm |
| `crates/dc-api/src/session/mod.rs` | 6 | `pub(crate) mod cambridge;` |
| `crates/dc-api/src/session/sony_v1/write.rs` (:49, :210) | 5 | `Setting::Cambridge(_)` arms (refused, `FeatureNotOnModel`) |
| `crates/dc-api/src/session/galaxy/write.rs` (:377) | 5 | `Setting::Cambridge(_)` arm (refused) |
| `crates/dc-api/src/testing.rs` | 5 | the `model:` header resolves `Melomania A100` |
| `crates/dc-app/src/view/{galaxy/page.rs:308, sub.rs:111, headphones.rs:198, galaxy/mod.rs:262, :353}` | 5 | `Setting::Cambridge(_)` arms, grouped with the other "not this page" arms |
| `crates/dc-cli/src/args.rs` | 8 | one `Change::Cambridge` variant (nested subcommand) |
| `crates/dc-cli/src/main.rs` | 5, 8 | `mod` lines; one arm in `setting()` and one in the not-confirmed text (:366) |
| `crates/dc-cli/src/render.rs` (:255, :336, :405) | 8 | one `if let Some(c) = &s.cambridge` branch each |
| `crates/dc-cli/src/select.rs` (:90) | 8 | one `cambridge_settled(s)` call |
| `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`, `CHANGELOG.md` | 1, 4, 5, 10 | rows; an `## Unreleased` heading if none exists |

Everything else is new and Cambridge-only:
- `dc-protocol/src/cambridge/*`
- `dc-api/src/cambridge_snapshot.rs`, `dc-api/src/session/cambridge*`
- `dc-cli/src/{args,render}_cambridge.rs`
- `fuzz/fuzz_targets/cambridge_frame.rs`
- the fixtures

## Interface requests

No transport request. `dc-transport` does not change:
- Cambridge opens `LinkProfile::Rfcomm { service: SPP_UUID }` through the existing BlueZ
  `Profile1` path, as Galaxy does.
- Upstream builds the socket with `{type: SppUUidType, uuid: SppUUid}` and no fallback channel or
  PSM (cambridgeBudsDevice.js:118-120). `SocketHandler.startSocket` therefore only tries
  `acquireFd` (socketByProfile.js:37-48).
- There is no handshake beyond the init frames in Task 6.

Crate-interface rows for `docs/interface-requests.md` (rule C8), each added by its task:

1. **dc-core** (Task 4): `Brand::CambridgeAudio`. It breaks three exhaustive matches on purpose
   (rule A3). The same task adds those arms.
2. **dc-protocol** (Tasks 1-3): new public module `cambridge` (`models`, `values`, `frame`,
   `messages`, `touch`). `hint::NameMatch::Cambridge` (Task 5).
3. **dc-api** (Task 5): `DeviceSnapshot::cambridge: Option<CambridgeReadings>`,
   `Setting::Cambridge(CambridgeSetting)`, and the re-exported value types.

## Calls made in this plan (owner to check)

1. **How a write is confirmed.**
   - Upstream sends a SET and never reads it back. It *displays* a value from the SET reply: every
     `CaRsp` entry pairs the GET and SET reply ids, for example `NOISE_CONTROL: [0x010D, 0x010E]`
     (cambridgeBudsConfig.js:83-96, socket :209-243). Nothing upstream shows that the SET reply
     carries the new value rather than a status.
   - Ours: send the SET once, then the matching GET once (100 ms later, on the TX queue).
   - The write is `Confirmed` only when the **GET reply** reports exactly the requested value
     within `WRITE_WAIT` = 5 s of that GET being sent. Otherwise it is `NotConfirmed`, and the
     reading shows the reported value or the old one. It is never re-sent.
   - A SET reply (`cmd | 0x0100` of the SET id) that arrives while a write is pending does not
     confirm it. With no write pending, a SET reply is applied as a `Live` value, as upstream does.
     The device may push it on a touch change.
   - Qualcomm-side writes (EQ bands, EQ slot, gestures) have no SET reply id upstream. They are
     confirmed the same way, by the reply to `GET_USER_EQ_BANDS`, `GET_SELECTED_EQ_PRESET` or
     `GET_GESTURE_CONFIG`.
   - Recorded as a deviation. The hardware check (Task 11) records what the SET reply holds.
2. **No write the user did not ask for.**
   - Upstream sends `SET_SELECTED_EQ_PRESET [0x3F]` at connect whenever the device is on another
     preset (socket :166-171). We do not.
   - The EQ reading carries the slot: `EqSlot::User` (0x3F) or `EqSlot::Builtin(raw)`. On
     `Builtin`, `dc status` says the user bands are not in use.
   - An EQ write the user asks for (preset or bands) on a `Builtin` slot takes two steps:
     1. `SET_SELECTED_EQ_PRESET [3F]`, then `GET_SELECTED_EQ_PRESET`. The reply must be `3F`;
        otherwise the write is `NotConfirmed` and the bands are not sent.
     2. The bands SET and GET, confirmed as in call 1.
   - On a `User` slot only step 2 runs. An EQ write is refused (`StateUnknown`) when the slot
     reading is not `Live` or `Snapshot`.
3. **The checksum flag is a typed error.**
   - Upstream skips a checksum byte without verifying it (socket :115-129) and nowhere states the
     algorithm. It never sets the flag itself (`_buildFrame` writes flags `00`, :65-72).
   - Rule A8 says checksums are verified, and A6 forbids inventing an algorithm. So a frame with
     flag bit `0x01` decodes to `FrameError::ChecksumNotVerified { vendor, command }`. It is never
     applied, and the decoder resyncs past it.
   - The 16-bit length flag (`0x02`) is decoded as upstream does.
   - Recorded as a deviation. The hardware check records whether the A100 ever sets the flag.
4. **Battery values.**
   - Upstream turns a missing, `0xFF` or >100 level into "0, disconnected", and always reports
     "discharging" (socket :245-265).
   - Ours:
     - `0xFF` is `Error(NotReported)`.
     - Any other value above 100 is `Error(InvalidValue)`.
     - A part missing from the reply keeps its previous reading. Each reading carries its own
       freshness, so nothing old is shown as current.
     - `charging` is `None`: the protocol carries no charging state.
   - Battery reply (`0x1B01`) values are `Snapshot`. The Cambridge status push (`0x0103`) is
     `Live`.
5. **No floats anywhere** (rule A8, `dc-cli` included).
   - EQ gains are raw `i16` in 1/60 dB, as on the wire (socket :194-205, :311-322).
   - The CLI takes dB with at most one decimal and parses it as integer tenths:
     `raw = tenths * 6`, range −60..=60 tenths (model `eq.range` 6, UI step 0.1,
     configureWindow.js:132-141).
   - Display goes back to tenths, rounded half away from zero, in integer math.
   - Preset gains are stored raw. They were computed by an independent script with JavaScript's
     `Math.round(g * 60)`.
   - Auto power off decodes `h*60 + m + (s + 30) / 60` in integers, which is `Math.round(s/60)`
     for `s` ≥ 0 (cambridgeBudsConfig.js:128-137).
6. **Recognition is exact; no guess.**
   - The SPP UUID plus all four Qualcomm vendor UUIDs `0000eb04`…`0000eb07-d102-11e1-9b23-00025b00a5a5`
     must be present (cambridgeBudsDevice.js:22-27, :55-73). Then the name must match
     `^Melomania A100` (anchored, case-sensitive; MelomaniaA100.js:5).
   - A device with those UUIDs and no name is `NeedsName`, distinct from "not recognised"
     (upstream's `'pending'`, :64-67). It is re-checked on every listing, like `NeedsModalias`.
   - The UUIDs with another name is not recognised. There is no first-model fallback.
   - The order in `Kind::of` is Galaxy (needs the MEP UUID), then Cambridge, then Sony. None of
     them can match another's UUID set.
7. **Timeouts and pacing.**
   - Upstream sends one queued frame per `TX_INTERVAL_MS` = 100 ms (socket :15, :87-98) and has no
     reply timeout. We keep the 100 ms pacing for every frame, writes included.
   - `READ_WAIT` = 5 s, counted from when each GET actually leaves the queue, not from when it was
     queued. A GET with no reply in that time turns its reading into `Error(NoReply)`. Init takes
     28 frames, about 2.8 s.
   - One write may be pending at a time (`WritePending` for a second one). A write queued behind
     init waits its turn in the queue. Its `WRITE_WAIT` starts when its GET is sent.
8. **Touch-control writes rewrite the whole entry list for one gesture.**
   - The list covers both sides and any `BOTH` (touchpad 3) entries (cambridgeBudsConfig.js:146-195).
   - So a write is refused with `StateUnknown` unless that gesture's current entries are `Live` or
     `Snapshot`.
   - The new list follows upstream's `applyTouchAction`: the other touchpads' entries in their
     order, then the new action's entries.
   - `Custom` (entries that match no action) is shown, but it cannot be written: the CLI offers
     only the eight named actions.
9. **Lengths are exact where upstream's layout is known.**
   - The `GET_USER_EQ_BANDS` reply must be 2 + 7·7 = 51 bytes. Upstream accepts trailing bytes
     and drops a count other than 7 (:194-205).
   - The battery reply must have even length (upstream ignores a trailing odd byte, :156-164).
   - The gesture reply must be odd and at least 1 byte (the upstream check, :178-182).
   - The status push needs at least 7 bytes. Upstream's check is the same, and bytes 0-3 and 7+
     have no known meaning, so they are skipped (:212-216).
   - A toggle byte other than 00/01 is `Error(InvalidValue)` (upstream drops it, :240).
   - A noise-control or voice-prompt byte outside its set is `Unknown(raw)`, shown as
     "unrecognised value 0xNN".
   - Firmware text must be printable ASCII, or it is `InvalidValue` (upstream decodes with
     `String.fromCharCode`, :152-154).
10. **The CLI namespace is `dc set <device> cambridge <setting>`.**
    - Galaxy flattens its subcommands into `dc set` (`args.rs:140-142`). `noise-control` and
      `eq-preset` are already taken, as is Sony's `auto-power-off`, and ten other brands are
      being planned at once.
    - A nested `cambridge` subcommand cannot collide. `dc status` lines need no namespace.
11. **Brand label "Cambridge Audio".** The mock has no Cambridge entry. The label is the factual
    maker name (rule F5).
    - In the Add flow: `ArtKind::Earbuds`, and `ToneKind::Neutral`. Neutral is the tone the mock gives a model
      with no brand tone (`add.rs:134`, mock :1111).
    - The owner may rename it in the mock first.
12. **Snapshot mapping.**
    - Battery, parts `[Left, Right, Case]` and firmware use the generic `DeviceSnapshot` fields.
    - The Cambridge-only readings live in `cambridge`.
    - Every Sony field is `Unsupported { reason: "not available on Melomania A100" }`.
    - `galaxy` is `None`, and `settings` is `SettingsSupport::CliOnly`.
    - The scan hint is `Support::CliOnly`.

## Global Constraints

- **Library crates:**
  - no `unwrap`/`expect`/`panic!`/indexing/`todo!`;
  - `thiserror` errors; every public item documented;
  - no `f32`/`f64` (call 5);
  - no `_ =>` over our enums; open device values (noise mode, voice prompt, EQ slot, battery id,
    unknown frames) keep `Unknown(raw)`.
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates. Every file starts with:
  `// Ported from BudsLink (https://github.com/maniacx/BudsLink), cambridgeBuds/<files>, commit
  c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Copyright (C) maniacx and BudsLink contributors.
  GPL-3.0-or-later.` The `dc-api` session files carry the same header (they port the init order
  and pacing).
- **Dependencies:** none new. No change to `dc-transport`. `dc-core` changes only in Task 4.
- **Privacy:** only `dc-transport` and `dc-api` see an address. Logs use `DeviceId::short()`.
  Unknown frames are logged as vendor, command and length only (rule A9/D7). No raw frames in
  logs unless `--trace-frames`.
- **Provenance:** every expected value in a test carries a comment:
  `// derived-upstream: cambridgeBuds/<file>.js:<lines>, c7d169b`, adding ", computed by hand
  from the algorithm (independent script)" for built bytes; or `// derived-doc: …`; or
  `// observed: …`. Fixture payload contents that upstream does not define are synthetic inputs:
  - the EQ reply's two header bytes and each band record's bytes 0-4;
  - the status push bytes 0-3;
  - the firmware text, levels and setting values.
  The fixture header says so. Never our own output.
- **Test data:** address `02:00:00:00:00:0c`, name "Melomania A100 Desk" (matches the rule),
  host-free.
- **Writes:** applied only on device confirmation (call 1). Never re-sent. Never built from a
  stale or unknown value.
- **Shared files:** additive edits only (the table above).
- **Gates before every commit:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo nextest run --workspace`
  - `cargo deny check`
  - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`

  The workspace compiles at every commit, so a task that adds an enum variant also adds every arm
  it breaks.
- **Tests:** new behaviour starts with a failing test. Never delete, ignore or loosen a test.
- **Commits:** `git commit -s` as DevanshChoubey, no co-author trailer.

## Review Focus

1. **A frame with the checksum flag, or a 16-bit length**, mixed with good frames.
   - The checksummed frame is `ChecksumNotVerified` and changes nothing.
   - The wide frame decodes with vendor and command at offsets 5-8.
   - The next frame still decodes.
   - Owner: Task 2 `checksum_flag_is_not_applied_and_resyncs`, `wide_length_header_offsets`.
2. **The device is on a built-in EQ preset at connect.**
   - No frame other than the 28 init frames is sent (no `0a 03`).
   - The EQ reading says `Builtin(0x01)`.
   - A user EQ write sends the slot change first and stops if it is not confirmed.
   - Owner: Task 6 `builtin_preset_at_connect_sends_no_write`, Task 7
     `eq_on_builtin_slot_switches_slot_then_bands`, `eq_slot_not_confirmed_sends_no_bands`.
3. **A SET reply holding the requested value, with no GET reply** (or a GET reply with the old
   value).
   - The write is `NotConfirmed`, and exactly one SET was sent.
   - Owner: Task 7 `set_reply_alone_is_not_confirmation`, `old_value_in_get_reply_is_not_confirmed`.
4. **A touch write when the gesture's entries are stale, or hold a `BOTH` entry.**
   - Stale: refused before any byte.
   - `BOTH` entry: it survives the rewrite.
   - Owner: Task 7 `touch_write_on_stale_entries_is_refused`, Task 3 `both_touchpad_entries_survive_apply`.
5. **The UUID set with no name, with another name, or without one Qualcomm UUID.**
   - No name: `NeedsName`. Another name: not recognised. A Qualcomm UUID missing: not Cambridge.
   - None of them is ever opened as Cambridge.
   - Owner: Task 1 `qualcomm_uuids_without_name_need_name`, `other_name_is_not_cambridge`,
     `missing_one_vendor_uuid_is_not_cambridge`; Task 5 `needs_name_opens_no_link`.

---

### Task 1: Cambridge model table, values and detection

Depends on nothing. Runs in parallel with Tasks 2 and 4.

**Files:**
- Create: `crates/dc-protocol/src/cambridge/mod.rs`, `cambridge/models.rs`, `cambridge/values.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod cambridge;`)
- Test: unit tests in `models.rs` and `values.rs`

**Interfaces:**
- `values.rs` (all `Copy`, every open value with `Unknown(u8)`):
  - `NoiseControl { Off, Anc, Transparency, Unknown(u8) }`: codes 00/01/02
    (cambridgeBudsConfig.js:98-102).
  - `VoicePrompt { Off, Tones, English, German, Spanish, Italian, Korean, Cantonese, Mandarin, French, Southwark, Unknown(u8) }`:
    codes FF, 00, 01, 02, 03, 04, 06, 07, 08, 09, 0A (:108-120).
  - `PowerOffMinutes(pub u16)`: 0 means never.
  - `EqGains(pub [i16; 7])`: 1/60 dB.
  - `EqSlot { User, Builtin(u8) }`: user is 0x3F (:58).
  - `EqPreset { Flat, Blues, Electronic, Natural, Rock, Voice }`.
  - `Gesture { Single, Double, Triple, Long }`: wire 00/05/01/06 (:139-144).
  - `Side { Left, Right }`: touchpad 2/1 (:146-150).
  - `TouchAction { None, PlayPause, Next, Previous, VolumeUp, VolumeDown, NoiseControl, VoiceAssistant, Custom }`.
    `NoiseControl` is upstream `'ambient'`, labelled "Noise Control" (configureWindow.js:209-216).
  - `BatteryId { Single, Left, Right, Case, Unknown(u8) }`: 00..03 (:51-56).
  - `from_raw`/`raw` on each.
- `models.rs`:
  - `pub const QUALCOMM_VENDOR_UUIDS: [Uuid128; 4]`.
  - `pub struct EqSpec { pub bands: u8, pub range_tenths_db: u8, pub freqs_hz: [u16; 7], pub presets: [(EqPreset, EqGains); 6] }`.
  - `pub struct CambridgeCaps { pub battery_case: bool, pub eq: Option<EqSpec>, pub noise_modes: &'static [NoiseControl], pub dynamic_eq: bool, pub gaming_mode: bool, pub wear_detection: bool, pub mono: bool, pub sleep_mode: bool, pub ldac: bool, pub auto_power_off: &'static [PowerOffMinutes], pub voice_prompts: &'static [VoicePrompt], pub touch_controls: bool }`.
  - `pub struct CambridgeModel { pub name: &'static str, pub name_prefix: &'static str, pub caps: CambridgeCaps }`.
  - `pub static CAMBRIDGE_MODELS: [CambridgeModel; 1]`.
  - `pub enum CambridgeMatch { NotCambridge, NeedsName, Model(&'static CambridgeModel) }`.
  - `pub fn match_cambridge(facts: &DeviceFacts<'_>) -> CambridgeMatch`, following call 6.
  - `pub fn model_for_name(name: &str) -> Option<&'static CambridgeModel>`, for the scan hint.
  - `EqSpec::preset_of(&self, gains: &EqGains) -> Option<EqPreset>`: an exact raw match, else
    `None` (shown as Custom; cambridgeBudsDevice.js:400-411).

- [ ] **Step 1: Write failing tests**, each with provenance:
  - `a100_entry_is_translated` (MelomaniaA100.js:1-47):
    - battery case on, 7 bands, range 6 dB (60 tenths), freqs `[60,120,500,1000,2000,4000,10000]`;
    - modes `[Off, Anc, Transparency]`;
    - every toggle and `ldac` true, `touch_controls` true;
    - auto power off `[0, 30, 60]`;
    - voice prompts in the config's order: off, tones, english, german, french, spanish, italian,
      mandarin, cantonese, korean, southwark.
  - `preset_gains_are_raw_sixtieths`. Derived-upstream from MelomaniaA100.js:15-22, computed with
    `Math.round(g*60)` (independent script):

    | Preset | Raw gains |
    | --- | --- |
    | flat | `[0,0,0,0,0,0,0]` |
    | blues | `[-252,-102,-60,-84,72,144,168]` |
    | electronic | `[54,102,54,-42,12,54,-72]` |
    | natural | `[-18,-12,-6,0,0,-6,-216]` |
    | rock | `[84,288,66,24,84,48,-102]` |
    | voice | `[-360,-276,-60,24,180,228,-282]` |

  - `preset_of_matches_exactly_or_none`: rock → `Some(Rock)`; rock with band 1 at 85 → `None`.
  - `a100_name_with_all_uuids_matches` ("Melomania A100", "Melomania A100 Desk").
  - `qualcomm_uuids_without_name_need_name`.
  - `other_name_is_not_cambridge` ("melomania a100", "My Melomania A100", "Melomania 1+").
  - `missing_one_vendor_uuid_is_not_cambridge`: each of the four removed in turn.
  - `missing_spp_is_not_cambridge`.
  - `voice_prompt_codes_round_trip`: every known code, with `0x05` → `Unknown(0x05)`.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol cambridge` → FAIL.
- [ ] **Step 3:** Implement, with the port header (`cambridgeBudsConfig.js`,
  `cambridgeBudsDevice.js`, `deviceConfigs/MelomaniaA100.js`, `deviceUtils.js:7`). Use the
  existing `model::SPP_UUID`.
- [ ] **Step 4:** PASS; gates. Add interface-request row 2 (module part).
- [ ] **Step 5:** Commit `dc-protocol: Cambridge Audio model table and detection`.

### Task 2: GAIA frame codec

Depends on nothing. Runs in parallel with Tasks 1 and 4.

**Files:**
- Create: `crates/dc-protocol/src/cambridge/frame.rs`
- Create: `fuzz/fuzz_targets/cambridge_frame.rs`. Modify `fuzz/Cargo.toml` (one `[[bin]]`).
- Modify: `crates/dc-protocol/src/cambridge/mod.rs` (`pub mod frame;`). If Task 1 has not landed,
  create `mod.rs` here; the second task to land merges the two lines.
- Test: unit tests and proptests in `frame.rs`

**Interfaces:**
- `pub enum Version { Legacy, V3, V4, Unknown(u8) }`: bytes 01/03/04 (cambridgeBudsConfig.js:10-12).
- `pub struct Vendor(pub u16)` with consts `CSR = 0x000A`, `QUALCOMM = 0x001D`,
  `CAMBRIDGE = 0x0B9E` (:17-21).
- `pub struct Frame { pub version: Version, pub vendor: Vendor, pub command: u16, pub payload: Vec<u8> }`.
- `pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError>`. The layout is
  `[FF, version, 00, len, vendor_hi, vendor_lo, cmd_hi, cmd_lo, payload…]`, and the payload must
  be ≤ 255 bytes, else `PayloadTooLong` (socket :65-72, which writes the length in one byte).
- `pub struct Decoder`, with `Decoder::new()` and
  `push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>`. The shape is the same as
  Sony's and Galaxy's `push`.
- `pub fn frame_len(buf: &[u8]) -> Option<usize>` (buf starts at `FF`).
- `pub enum FrameError { ChecksumNotVerified { vendor: u16, command: u16 }, PayloadTooLong }`.
- Decoder rules (socket :100-141):
  - Bytes before `FF` are skipped.
  - Flags are byte 2. With `0x02` the header is 9 bytes, the length is `buf[3]<<8 | buf[4]`, and
    vendor and command sit at `header-4`.
  - With `0x01` the frame carries one trailing byte. The frame is `ChecksumNotVerified` (call 3)
    and is consumed whole.
  - An incomplete frame waits for more bytes. A frame can hold at most 9 + 0xFFFF + 1 bytes, so
    the buffer is bounded.
  - Never panics.

- [ ] **Step 1: Write failing tests.** Bytes: `// derived-upstream: cambridgeBuds/cambridgeBudsSocket.js _buildFrame (:60-67), processData (:100-141), c7d169b, computed by hand from the algorithm (independent script)`.
  - `encodes_reference_frames`:

    | Frame | Bytes |
    | --- | --- |
    | legacy CSR 0x0300, empty | `ff 01 00 00 00 0a 03 00` |
    | v3 Qualcomm 0x000D `[07 00 00 00 04]` | `ff 03 00 05 00 1d 00 0d 07 00 00 00 04` |
    | v4 Qualcomm battery 0x1A01 `[03 01 02 00]` | `ff 04 00 04 00 1d 1a 01 03 01 02 00` |
    | v4 Cambridge 0x000D, empty | `ff 04 00 00 0b 9e 00 0d` |
    | v4 Cambridge 0x0008 `[00 1e 00]` | `ff 04 00 03 0b 9e 00 08 00 1e 00` |

  - `decodes_battery_reply`: `ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff` → V4, Qualcomm,
    0x1B01, payload `03 28 01 48 02 41 00 ff`.
  - `wide_length_header_offsets`: `ff 04 02 00 01 0b 9e 01 0d 01` → Cambridge, 0x010D, `[01]`.
  - `checksum_flag_is_not_applied_and_resyncs`: `ff 04 01 01 0b 9e 01 0d 01 5a` then
    `ff 04 00 01 0b 9e 01 0d 02` → `ChecksumNotVerified { vendor: 0x0B9E, command: 0x010D }`,
    then the second frame.
  - `split_across_pushes`: the 59-byte EQ reply from Task 3, one byte per push → one frame.
  - `garbage_before_sof_is_skipped`.
  - `payload_over_255_is_refused_on_encode`.
  - proptest `round_trip` (any version byte, vendor, command, payload ≤ 255).
  - proptest `never_panics` (arbitrary chunks).
- [ ] **Step 2:** FAIL. **Step 3:** Implement, with the port header.
- [ ] **Step 4:** PASS; gates. Run `cargo +nightly fuzz build cambridge_frame`, then the target
  for 60 s with no crash.
- [ ] **Step 5:** Commit `dc-protocol: GAIA frame codec for Cambridge Audio, with fuzz target`.

### Task 3: Cambridge messages and touch entries

Depends on Tasks 1 and 2.

**Files:**
- Create: `crates/dc-protocol/src/cambridge/messages.rs`, `cambridge/touch.rs`
- Test: unit tests in both

**Interfaces:**
- `touch.rs` (cambridgeBudsConfig.js:146-195):
  - `pub fn entry(side_or_both: u8, context: u8, action: u8) -> u16`, which is `tp<<14 | ctx<<7 | id`.
  - `pub fn entries_for(action: TouchAction, side: Side) -> Vec<u16>`. The table is upstream's
    `TouchActions`:

    | Action | Entries `(context, id)` |
    | --- | --- |
    | none | `[]` |
    | play-pause | `[(2,00),(1,00)]` |
    | next | `[(1,02)]` |
    | previous | `[(1,03)]` |
    | volume-up | `[(0,10)]` |
    | volume-down | `[(0,11)]` |
    | ambient | `[(0,0F)]` |
    | voice-assistant | `[(2,15),(1,15)]` |

  - `pub fn action_of(entries: &[u16], side: Side) -> TouchAction`: the side's own entries,
    sorted, compared with each action in upstream's key order; no match gives `Custom`.
  - `pub fn apply(entries: &[u16], side: Side, action: TouchAction) -> Option<Vec<u16>>`:
    `None` for `Custom`.
- `messages.rs`:
  - `pub enum Request`:
    - init: `CsrHello`, `SetTransportInfo`, `RegisterNotification(u8)`;
    - Qualcomm reads: `GetAppVersion`, `GetBattery`, `GetEqSlot`, `GetEqBands`, `GetGesture(Gesture)`;
    - Qualcomm writes: `SetEqSlot(EqSlot)`, `SetEqBands(EqGains)`, `SetGesture(Gesture, Vec<u16>)`;
    - Cambridge reads: `GetNoiseControl`, `GetVoicePrompt`, `GetAutoPowerOff`, `GetDynamicEq`,
      `GetGamingMode`, `GetWearDetection`, `GetMono`, `GetSleep`, `GetCodecs`;
    - Cambridge writes: `SetNoiseControl(NoiseControl)`, `SetVoicePrompt(VoicePrompt)`,
      `SetAutoPowerOff(PowerOffMinutes)`, `SetToggle(Toggle, bool)`, `SetLdac(bool)` (encoded,
      not sent by dc-api);
    - `Request::frame(&self) -> Frame`.
  - `pub enum Toggle { DynamicEq, GamingMode, WearDetection, Mono, Sleep }`.
  - `pub enum Message` (decoded from a `Frame`):
    - `AppVersion(Result<String, ValueError>)`, `Battery(Vec<(BatteryId, u8)>)`,
      `StatusBattery { left: u8, right: u8, case: u8 }`;
    - `EqSlot(EqSlot)`, `EqBands(EqGains)`, `EqBandsChanged`;
    - `Gesture { gesture: Gesture, entries: Vec<u16> }`, `GestureChanged(Gesture)`;
    - `NoiseControl { mode: NoiseControl, reply_to: Op }`,
      `VoicePrompt { value: VoicePrompt, reply_to: Op }`,
      `AutoPowerOff { minutes: PowerOffMinutes, reply_to: Op }`,
      `Toggle { toggle: Toggle, value: Result<bool, ValueError>, reply_to: Op }`;
    - `Ldac(bool)`;
    - `Unknown { vendor: u16, command: u16, len: usize }`.
  - `pub enum Op { Get, Set }`: which request the `0x01xx`/`0x03xx` id answers, from `CaRsp`
    (:83-96). The GET and SET reply ids:

    | Setting | GET reply | SET reply |
    | --- | --- | --- |
    | voice prompt | 0x0106 | 0x0107 |
    | auto power off | 0x0109 | 0x0108 |
    | noise control | 0x010D | 0x010E |
    | dynamic EQ | 0x0115 | 0x0114 |
    | gaming mode | 0x0301 | 0x0300 |
    | wear detection | 0x0307 | 0x0306 |
    | mono | 0x0309 | 0x0308 |
    | sleep | 0x030B | 0x030A |

    Each is the request id + 0x0100 (`CaCmd` :60-81).
  - `pub fn decode(frame: &Frame) -> Result<Message, MessageError>`.
  - `pub enum MessageError { BadLength { command: u16, len: usize } }`.
  - `pub enum ValueError { NotAToggle(u8), NotAscii }`.
  - Lengths follow call 9.
  - CSR-vendor and every other unlisted frame is `Unknown` (socket :143-148).

- [ ] **Step 1: Write failing tests.** Provenance: `cambridgeBudsSocket.js:<lines>`, computed by
  hand (independent script).
  - `encodes_every_init_request`: the 28 init frames in Task 6's order, byte for byte, including:
    - `ff 03 00 01 00 1d 00 07 0d`, `ff 04 00 02 00 1d 0a 05 00 06`, `ff 04 00 02 00 1d 16 04 05 00`;
    - `ff 04 00 00 0b 9e 04 01`.
  - `encodes_writes`:

    | Write | Bytes |
    | --- | --- |
    | rock bands | `ff 04 00 10 00 1d 0a 06 00 06 00 54 01 20 00 42 00 18 00 54 00 30 ff 9a` |
    | user slot | `ff 04 00 01 00 1d 0a 03 3f` |
    | noise control ANC | `ff 04 00 01 0b 9e 00 0e 01` |
    | auto power off 30 | `ff 04 00 03 0b 9e 00 08 00 1e 00` |
    | mono on | `ff 04 00 01 0b 9e 02 08 01` |
    | LDAC off | `ff 04 00 02 0b 9e 04 00 00 01` |
    | double-tap left volume-up over `[0x8082, 0x4083]` | `ff 04 00 06 00 1d 16 05 05 00 40 83 80 10` |

  - `decodes_eq_bands_reply`: the 51-byte payload `00 06` followed by records
    `[i 00 00 00 00 hi lo]` for the rock gains → `EqBands([84,288,66,24,84,48,-102])`. The header
    and record bytes 0-4 are synthetic. The frame is
    `ff 04 00 33 00 1d 0b 05 00 06 00 00 00 00 00 00 54 01 00 00 00 00 01 20 02 00 00 00 00 00 42 03 00 00 00 00 00 18 04 00 00 00 00 00 54 05 00 00 00 00 00 30 06 00 00 00 00 ff 9a`.
  - `eq_bands_reply_of_other_length_is_bad_length` (50 and 52 bytes).
  - `decodes_battery_reply` → `[(Case,40),(Left,72),(Right,65),(Single,255)]`.
  - `odd_battery_reply_is_bad_length`.
  - `decodes_status_push`: `ff 04 00 07 0b 9e 01 03 00 00 00 00 47 41 28` → L71 R65 C40.
  - `short_status_push_is_bad_length`.
  - `get_and_set_replies_are_told_apart`: 0x010D → `reply_to: Get`, 0x010E → `Set`, and so on
    for all eight pairs.
  - `toggle_byte_02_is_not_a_toggle`.
  - `auto_power_off_rounds_seconds`: `[01 00 00]` → 60; `[00 1e 1d]` → 30; `[00 1e 1e]` → 31.
  - `codecs_with_09_is_ldac_on`: `[00 01 02 03 04 09]` → on; `[00 01]` → off.
  - `firmware_text`: `31 2e 32 2e 30` → "1.2.0"; `31 07` → `NotAscii`.
  - `gesture_reply`: `ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80` → Single,
    `[0x8100,0x8080,0x4100,0x4080]`. An even-length payload is `BadLength`.
  - `notifications`: `ff 04 00 00 00 1d 0a 82` → `EqBandsChanged`;
    `ff 04 00 01 00 1d 16 80 05` → `GestureChanged(Double)`.
  - `csr_and_unknown_frames_are_unknown`.
  - `touch.rs`:
    - `entry_encoding`: left play-pause → `{0x8100, 0x8080}`; right voice-assistant →
      `{0x4115, 0x4095}`; right ambient → `0x400F`.
    - `action_of_ignores_order_and_other_side`.
    - `empty_is_none`, `unmatched_is_custom`.
    - `both_touchpad_entries_survive_apply`: `apply([0xC00F, 0x8082], Left, VolumeUp)` →
      `[0xC00F, 0x8010]`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement, with the port header.
- [ ] **Step 4:** PASS; gates; the fuzz target from Task 2 also feeds `decode`.
- [ ] **Step 5:** Commit `dc-protocol: Cambridge Audio messages and touch entries`.

### Task 4: `Brand::CambridgeAudio` and its front-end arms

Depends on nothing. Runs in parallel with Tasks 1 and 2.

**Files:**
- Modify: `crates/dc-core/src/device.rs` (variant, doc `/// Cambridge Audio (Melomania).`)
- Modify:
  - `crates/dc-app/src/view/add.rs` :122 (`Brand::CambridgeAudio => ArtKind::Earbuds`), :137
    (`=> ToneKind::Neutral`);
  - `crates/dc-app/src/view/device.rs` :650 (`=> "Cambridge Audio"`);
  - `crates/dc-cli/src/pair.rs` :184 (`=> "Cambridge Audio"`).
- Modify: `docs/interface-requests.md` (row 1)
- Test: `crates/dc-app/src/view/device.rs` unit test `cambridge_brand_label` (call 11), and an
  `add.rs` unit test `cambridge_hint_draws_earbuds_with_neutral_tone`

- [ ] **Step 1:** Write the two failing tests. **Step 2:** FAIL (no variant).
- [ ] **Step 3:** Add the variant and the four arms. Use no wildcard.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-core: Brand::CambridgeAudio, with its app and CLI labels`.

### Task 5: dc-api Cambridge wiring, snapshot and setting variant

Depends on Tasks 3 and 4.

**Files:**
- Create: `crates/dc-api/src/cambridge_snapshot.rs`
- Modify (additive, per the shared-files table):
  - dc-api: `snapshot.rs`, `lib.rs`, `manager.rs`, `manager/supervisor.rs` (the `run` arm calls
    a stub that returns at once with every reading `Error(NoReply)`; Task 6 replaces it),
    `pairing.rs`, `scan.rs`, `testing.rs`, `session/sony_v1/write.rs`, `session/galaxy/write.rs`;
  - `crates/dc-protocol/src/hint.rs`;
  - the five dc-app `Setting` matches;
  - dc-cli `main.rs:366` (`Setting::Cambridge(_)` → "the device has no Cambridge readings" until
    Task 8).
- Test: `crates/dc-api/tests/manager/cambridge.rs` (new, plus one `mod` line in
  `tests/manager/main.rs`); a unit test in `hint.rs`

**Interfaces:**
- `pub struct CambridgeReadings`:
  - `noise_control: Reading<WriteState<NoiseControl>>`
  - `eq: Reading<WriteState<CambridgeEq>>`, where `CambridgeEq { slot: EqSlot, gains: EqGains }`
    and `CambridgeEq::preset(&self, model) -> Option<EqPreset>`
  - `dynamic_eq`, `gaming_mode`, `wear_detection`, `mono`, `sleep_mode`: each
    `Reading<WriteState<bool>>`
  - `voice_prompt: Reading<WriteState<VoicePrompt>>`
  - `auto_power_off: Reading<WriteState<PowerOffMinutes>>`
  - `ldac: Reading<bool>`
  - `touch: Vec<TouchReading>`, in upstream's `GestureKeys` order (cambridgeBudsDevice.js:37-46): single,
    double, triple and long left, then the same for the right. Each is
    `TouchReading { side: Side, gesture: Gesture, action: Reading<WriteState<TouchAction>> }`.
  - `CambridgeReadings::make_stale(&mut self, since)`.
- `pub enum CambridgeSetting`:
  - `NoiseControl(NoiseControl)`, `EqPreset(EqPreset)`, `EqBands(EqGains)`
  - `Toggle(Toggle, bool)`, `VoicePrompt(VoicePrompt)`, `AutoPowerOff(PowerOffMinutes)`
  - `Touch { side: Side, gesture: Gesture, action: TouchAction }`
- `pub(crate) fn cambridge_unreadable(s: &mut DeviceSnapshot, model: &CambridgeModel, error: &ReadError)`.
  It also sets every Sony field to `Unsupported` (call 12).
- `Kind::Cambridge(&'static CambridgeModel)` (profile is always `SPP_UUID`) and `Kind::NeedsName`,
  which every arm treats as `NeedsModalias` is treated. `pairing.rs` maps it to `None` (wait).
  `SessionKind::Cambridge { model }`.
- `hint::NameMatch::Cambridge(&'static CambridgeModel)`. Lookup order: Galaxy, Cambridge, Sony.
  `scan.rs` maps it to `Hint { brand: CambridgeAudio, support: CliOnly }`.
- `testing.rs`: `model: Melomania A100` presents SPP plus the four vendor UUIDs and no modalias.
- re-exports from `dc_api`: `CambridgeReadings`, `CambridgeSetting`, `CambridgeEq`, `EqSlot`,
  `EqGains`, `EqPreset`, `Toggle`, `VoicePrompt`, `PowerOffMinutes`, `Side`, `Gesture`,
  `TouchReading`. The Cambridge `NoiseControl` and `TouchAction` are re-exported as
  `CambridgeNoiseControl` and `CambridgeTouchAction`, because Galaxy already exports both names.

- [ ] **Step 1: Write failing tests:**
  - `a100_is_cambridge`: SPP + four vendor UUIDs + "Melomania A100 Desk" → snapshot model
    `"Melomania A100"`, brand `CambridgeAudio`, class Earbuds, parts `[Left, Right, Case]`,
    `settings == CliOnly`, `galaxy == None`, `cambridge == Some(..)`.
  - `cambridge_sony_fields_are_unsupported`: each Sony field is
    `Unsupported { reason: "not available on Melomania A100" }`.
  - `needs_name_opens_no_link`: the UUIDs with `name: None` → model `None`, and the recorded
    transport sees no `open`.
  - `sony_and_galaxy_snapshots_have_no_cambridge`: the XM4 and Buds Pro fixtures give
    `cambridge == None`. Their other fields are unchanged.
  - `sony_session_refuses_cambridge_setting`, `galaxy_session_refuses_cambridge_setting`.
  - `hint.rs` `melomania_name_hints_a100` ("Melomania A100" → Cambridge, "Melomania 1+" → None).
  - `scan.rs`: `melomania_hint_is_cli_only`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement.
- [ ] **Step 4:** PASS; gates. Add interface-request row 2 (hint) and row 3.
- [ ] **Step 5:** Commit `dc-api: Cambridge Audio kind, snapshot readings and setting variant`.

### Task 6: Cambridge session: init, pacing and reads

Depends on Task 5.

**Files:**
- Create:
  - `crates/dc-api/src/session/cambridge.rs`
  - `session/cambridge/{queue,values}.rs`
  - `session/cambridge/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs`, `manager/supervisor.rs` (stub → `run_cambridge`)
- Create:
  - `crates/dc-api/tests/fixtures/a100_init_derived.txt`
  - `crates/dc-api/tests/fixtures/a100_builtin_eq_derived.txt`

**Interfaces:**
- `pub(crate) async fn run_cambridge(link, model: &'static CambridgeModel, clock, state, commands) -> SessionEnd`,
  with the same shape as `run_galaxy`.
- `queue.rs`: `TxQueue`. It sends one frame per `TX_INTERVAL` (100 ms) and records each GET's
  send time, so `READ_WAIT` and `WRITE_WAIT` count from that time (call 7).
- `values.rs`: the pure `Message` → readings mapping. Battery follows call 4. Unknown codes keep
  their raw value. A `BadLength` or `ValueError` sets that reading to `Error(InvalidValue)` and
  leaves the rest unchanged.
- Init, in upstream order (socket :37-63), one frame per 100 ms:
  1. `CsrHello`, `SetTransportInfo`
  2. `RegisterNotification` × 9 (features `00 0d 0c 0b 05 08 01 06 07`, config :49)
  3. `GetAppVersion`, `GetBattery`
  4. `GetEqSlot`, `GetEqBands` (only if `caps.eq`)
  5. `GetGesture` for 00, 01, 05, 06 (`Object.values(Gesture)` order; only if `touch_controls`)
  6. `GetNoiseControl`, `GetVoicePrompt`, `GetAutoPowerOff`, `GetDynamicEq`, `GetGamingMode`,
     `GetWearDetection`, `GetMono`, `GetSleep`, `GetCodecs`

  Rules:
  - No `SetEqSlot` at init (call 2).
  - A feature the model lacks is `Unsupported` and never asked.
- Freshness:
  - A GET reply is `Snapshot`.
  - The status push 0x0103, and a SET reply with no write pending, are `Live` (call 1).
  - `EqBandsChanged` queues one `GetEqBands`. `GestureChanged(g)` queues one `GetGesture(g)`
    (upstream :173-176, :189-192), unless that GET is already queued or awaiting its reply.
    Their replies are `Snapshot`.
  - `SessionCommand::Refresh` queues `GetBattery`, `GetEqSlot`, `GetEqBands`, the four gestures
    and the nine Cambridge GETs.
  - Disconnect makes every value `Stale`.
  - A `ChecksumNotVerified` or `Unknown` frame is logged at debug (vendor, command and length
    only) and changes nothing.

- [ ] **Step 1: Write the fixtures.** The headers follow `buds_pro_init_derived.txt`:

  ```
  provenance: derived-upstream
  upstream: cambridgeBuds/cambridgeBudsSocket.js :37-63, :100-265, c7d169b
  model: Melomania A100
  address: 02:00:00:00:00:0c
  name: Melomania A100 Desk
  note: synthetic values (see Global Constraints)
  ```

  `a100_init_derived.txt`:
  - the 28 `out` lines at t = 0, 100, … 2700 ms (the Task 3 bytes);
  - each `in` line 20 ms after its request;
  - then a status push at 3000 ms.

  | Reply | Bytes |
  | --- | --- |
  | firmware "1.2.0" | `ff 04 00 05 00 1d 01 05 31 2e 32 2e 30` |
  | battery | `ff 04 00 08 00 1d 1b 01 03 28 01 48 02 41 00 ff` |
  | EQ slot | `ff 04 00 01 00 1d 0b 02 3f` |
  | EQ bands | the rock reply from Task 3 |
  | gesture single | `ff 04 00 09 00 1d 17 04 00 81 00 80 80 41 00 40 80` |
  | gesture triple | `ff 04 00 01 00 1d 17 04 01` |
  | gesture double | `ff 04 00 05 00 1d 17 04 05 80 82 40 83` |
  | gesture long | `ff 04 00 07 00 1d 17 04 06 80 0f 41 15 40 95` |
  | noise control | `ff 04 00 01 0b 9e 01 0d 02` |
  | voice prompt | `ff 04 00 01 0b 9e 01 06 01` |
  | auto power off | `ff 04 00 03 0b 9e 01 09 01 00 00` |
  | dynamic EQ | `ff 04 00 01 0b 9e 01 15 01` |
  | gaming mode | `ff 04 00 01 0b 9e 03 01 00` |
  | wear detection | `ff 04 00 01 0b 9e 03 07 01` |
  | mono | `ff 04 00 01 0b 9e 03 09 00` |
  | sleep | `ff 04 00 01 0b 9e 03 0b 00` |
  | codecs | `ff 04 00 06 0b 9e 05 01 00 01 02 03 04 09` |
  | push at 3000 ms | `ff 04 00 07 0b 9e 01 03 00 00 00 00 47 41 28` |

  `a100_builtin_eq_derived.txt` is the same fixture with the EQ slot reply
  `ff 04 00 01 00 1d 0b 02 01`.
- [ ] **Step 2: Write failing tests:**
  - `init_sends_upstream_frames_in_order_100ms_apart`: the replay matches all 28 `out` lines, and
    their send times are 100 ms apart.
  - `init_reads_every_reading_as_snapshot`, after 2800 ms:
    - battery L72 R65 C40 `Snapshot`, firmware "1.2.0";
    - noise control `Transparency`, EQ `{User, rock}` (preset Rock);
    - voice prompt English, auto power off 60;
    - dynamic EQ on, gaming off, wear detection on, mono off, sleep off, LDAC on;
    - touch: single both PlayPause; double L Next / R Previous; triple both None; long
      L NoiseControl / R VoiceAssistant.
  - `status_push_is_live`: at 3000 ms the battery is L71 R65 C40 `Live`.
  - `battery_ff_is_not_reported`: the Single part's `0xFF` creates no part reading. A Left level
    of `0xFF` in a status push gives Left `Error(NotReported)`. A level of 101 gives
    `Error(InvalidValue)`.
  - `builtin_preset_at_connect_sends_no_write`: with `a100_builtin_eq_derived.txt` the replay ends
    with no unmatched write (no `0a 03`), and EQ is `{Builtin(0x01), rock}`.
  - `no_reply_is_no_reply`: drop the noise-control reply → noise control `Error(NoReply)` 5 s after
    its GET was sent. Every other reading is unchanged.
  - `eq_changed_notification_rereads_bands_once`.
  - `gesture_changed_notification_rereads_that_gesture`.
  - `unsolicited_set_reply_is_live`: `ff 04 00 01 0b 9e 01 0e 01` with no write pending → noise
    control `Anc`, `Live`.
  - `checksummed_frame_changes_nothing`.
  - `disconnect_makes_values_stale`.
  - `refresh_requeues_reads`.
- [ ] **Step 3:** FAIL. **Step 4:** Implement, with the port header.
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: Cambridge Audio session init and reads`.

### Task 7: Cambridge session: confirmed writes

Depends on Task 6.

**Files:**
- Create: `crates/dc-api/src/session/cambridge/write.rs`, `session/cambridge/tests/writes.rs`

**Interfaces:**
- `pub(crate) fn plan_for(setting: &CambridgeSetting, current: &CambridgeReadings, model: &CambridgeModel) -> Result<WritePlan, ApiError>`.
  - `WritePlan` holds one or two steps. Each step is a SET `Request`, its confirming GET, and the
    expected reply.
  - Refusals, before any byte is sent:
    - `FeatureNotOnModel`;
    - `InvalidValue` for a value outside the caps: a mode not in `noise_modes`, a voice prompt
      not in the list, minutes not in `[0,30,60]`, a gain outside ±360 raw, or `Custom`;
    - `StateUnknown`: touch entries not `Live`/`Snapshot` (call 8), or an EQ slot that is unknown
      (call 2);
    - `WritePending`.
- The session matches `Setting` exhaustively. Every non-`Cambridge` variant is
  `FeatureNotOnModel`.
- Flow, per call 1:
  1. The reading becomes `Pending`.
  2. The SET is sent, then the GET 100 ms later.
  3. `Confirmed` on a GET reply equal to the target. `NotConfirmed` on a different GET reply or
     after `WRITE_WAIT`.
  4. A two-step EQ write moves on to step 2 only if step 1 is confirmed.
  5. It is never re-sent.
- `EqPreset(p)` writes `model.eq.presets[p]` as bands. It is confirmed when the gains equal them.

- [ ] **Step 1: Write failing tests** on scripted replies built from the Task 6 fixture state.
  Provenance: socket setters (:272-322) and `CaRsp` (config :83-96), computed by hand.
  - `noise_control_confirmed_by_get_reply`:
    - out `ff 04 00 01 0b 9e 00 0e 01`, in `ff 04 00 01 0b 9e 01 0e 01`;
    - out `ff 04 00 00 0b 9e 00 0d`, in `ff 04 00 01 0b 9e 01 0d 01`;
    - → `Confirmed(Anc)`.
  - `set_reply_alone_is_not_confirmation`: only the SET reply `01 0e 01` arrives →
    `NotConfirmed` after 5 s. One SET and one GET were sent.
  - `old_value_in_get_reply_is_not_confirmed`: the GET reply says `02` → `NotConfirmed`, showing
    `Transparency`.
  - `auto_power_off_30_confirmed`: out `… 00 08 00 1e 00`, GET reply `… 01 09 00 1e 00`.
  - `mono_on_confirmed`: out `… 02 08 01`, GET `… 02 09`, reply `… 03 09 01`.
  - `eq_preset_rock_from_flat_confirmed`: start from flat bands on the user slot. Out is the rock
    SET bands frame, then `ff 04 00 02 00 1d 0a 05 00 06`, then the rock reply →
    `Confirmed({User, rock})`.
  - `eq_on_builtin_slot_switches_slot_then_bands`: out `ff 04 00 01 00 1d 0a 03 3f`, then
    `ff 04 00 00 00 1d 0a 02`, in `ff 04 00 01 00 1d 0b 02 3f`, then the bands step.
  - `eq_slot_not_confirmed_sends_no_bands`: the slot reply stays `01` → `NotConfirmed`, and no
    `0a 06` frame is sent.
  - `touch_double_left_volume_up_confirmed`:
    - out `ff 04 00 06 00 1d 16 05 05 00 40 83 80 10`;
    - out `ff 04 00 02 00 1d 16 04 05 00`;
    - in `ff 04 00 05 00 1d 17 04 05 40 83 80 10`;
    - → left double `Confirmed(VolumeUp)`, right double still `Previous`.
  - `touch_write_on_stale_entries_is_refused`.
  - `custom_and_out_of_range_are_refused`: `Custom`, minutes 45, gain 361.
  - `second_write_while_pending_is_busy`.
  - `link_drop_while_pending_is_not_confirmed`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Cambridge Audio writes confirmed by a read-back`.

### Task 8: CLI

Depends on Task 7. Runs in parallel with Task 9.

**Files:**
- Create: `crates/dc-cli/src/args_cambridge.rs`, `crates/dc-cli/src/render_cambridge.rs`
- Modify:
  - `args.rs`: `Cambridge { #[command(subcommand)] change: CambridgeChange }` (call 10);
  - `main.rs`: one `setting()` arm, and the not-confirmed arm via
    `render_cambridge::confirmed_value`;
  - `render.rs`: three branches;
  - `select.rs`: `cambridge_settled`.
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <device> cambridge …`:
  - `noise-control off|anc|transparency`
  - `eq-preset flat|blues|electronic|natural|rock|voice`
  - `eq-bands <7 values in dB, one decimal, -6.0..=6.0>`, parsed as integer tenths
  - `dynamic-eq|gaming-mode|wear-detection|mono|sleep-mode on|off`
  - `voice-prompt off|tones|english|german|french|spanish|italian|mandarin|cantonese|korean|southwark`
  - `auto-power-off never|30m|60m`
  - `touch --side left|right --gesture single|double|triple|long <play-pause|next|previous|volume-up|volume-down|noise-control|voice-assistant|none>`
- Status labels (stable for `watch`):
  - `Noise control`, `Equalizer`, `Dynamic EQ`, `Gaming mode`, `Wear detection`, `Mono`,
    `Sleep mode`, `Voice prompts`, `Auto power off`, `LDAC`
  - one `Touch: <side> <gesture>` line per gesture

  Battery and firmware keep their existing lines.
- Value copy:
  - Equalizer: `Rock (+1.4 +4.8 +1.1 +0.4 +1.4 +0.8 -1.7 dB)`, or
    `Custom (…)` when the gains match no preset.
  - A `Builtin(n)` slot: `built-in preset 0xNN; the user bands are not in use`.
  - Unknown values: `unrecognised value 0xNN`.
  - Unsupported: the reason.
  - Not confirmed: the existing `Not confirmed: still on <value>`, exit 3.
  - LDAC: `On (read only; change it in the maker's app)`.

- [ ] **Step 1: Write failing tests** (`--replay` on the Task 6 fixtures):
  - `cambridge_status_shows_every_reading_with_freshness`
  - `cambridge_builtin_eq_status_says_bands_not_in_use`
  - `eq_bands_parses_tenths_without_floats`: `"-1.7"` → raw −102. `"1.25"` is refused, exit 1.
  - `set_noise_control_confirmed` (on a fixture copy with Task 7's write exchange)
  - `set_touch_custom_is_not_offered` (clap rejects `custom`)
  - `sony_and_galaxy_status_output_unchanged` (existing goldens, byte for byte)
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Cambridge Audio status and settings`.

### Task 9: App listing check

Depends on Tasks 4-6. Runs in parallel with Task 8. No new screen, and no app code change beyond
Tasks 4 and 5.

**Files:**
- Create: `crates/dc-app/tests/cambridge.rs`, and `crates/dc-app/tests/fixtures/cambridge_a100_init_derived.txt`
  (a copy of `a100_init_derived.txt`, as `sony_v2.rs` copies its fixture)

- [ ] **Step 1: Write the tests**, mirroring `tests/sony_v2.rs`:
  - `a_cambridge_device_page_shows_no_controls_and_the_notice`: "Melomania A100 Desk" is
    listed, and the notice "Settings for this model aren't in the app yet; use the `dc` CLI"
    appears once. None of the Sony `SETTINGS_UI` texts, switches or sliders are drawn.
  - `a_cambridge_device_page_shows_the_battery`: L72 R65 C40.
  - `the_hero_reads_cambridge_audio_melomania_a100`.
- [ ] **Step 2:** Run them. If one fails because the non-Galaxy path draws something wrong for a
  device whose Sony fields are all `Unsupported`, stop and report it: it is a mock question, not
  a fix in this plan.
- [ ] **Step 3:** Gates. Commit `dc-app: Cambridge Audio device is listed with the CLI notice`.

### Task 10: Docs

Depends on Tasks 8 and 9.

**Files:** `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `CHANGELOG.md`,
`docs/m1-follow-ups.md`

- [ ] **Step 1:** `devices.md`:
  - one row: Earbuds | Cambridge Audio | Melomania A100 | 🟡 | "not tested on hardware; `dc`
    only, app lists it";
  - a Melomania A100 hardware checklist with the Task 11 steps.
- [ ] **Step 2:** `brands.md`: the Cambridge row reads Status "Supported (Untested)", Protocol
  source "BudsLink `cambridgeBuds/` at `c7d169b`", Transport "RFCOMM (serial UUID + Qualcomm
  vendor UUIDs)", and Models "Melomania A100; `dc` only; LDAC read-only".
- [ ] **Step 3:** `upstream-sync.md`:
  - a `cambridgeBuds` row in the brand-modules table (the files of this plan, at `c7d169b`);
  - one deviation row each for:
    - calls 1, 2, 3, 4, 6 (no first-model fallback), 7 (reply timeout) and 9;
    - the GET after every SET;
    - LDAC not written.
- [ ] **Step 4:** `CHANGELOG.md`: under `## Unreleased` (add the heading if none exists) →
  `### Added`: "Cambridge Audio Melomania A100 in `dc` (battery, noise control, EQ, toggles,
  voice prompts, auto power off, touch controls; LDAC read only). Not tested on hardware."
- [ ] **Step 5:** `m1-follow-ups.md`, a Cambridge group:
  - LDAC write behind a confirmed-write path;
  - a GAIA scrubber for `dc record`;
  - the checksum algorithm once documented or observed;
  - app screens after a mock.
- [ ] **Step 6:** Commit `docs: Cambridge Audio Melomania A100 (Untested)`.

### Task 11: Hardware check (needs a Melomania A100; the owner has none)

Done by whoever has the buds, on Linux. Until then the model stays 🟡 Untested.

- [ ] **Step 1: Confirmation path** (call 1). Run `dc --trace-frames record <id> --out <scratch>/a100.txt`,
  then `dc set <id> cambridge mono on`. Record:
  - the SET reply id and payload;
  - whether the GET reply holds the new value;
  - whether any frame has flag bit 0x01 (call 3).
- [ ] **Step 2: Transport.** Does the SPP `Profile1` connect while the phone app is connected?
  What does a busy channel show?
- [ ] **Step 3: Reads.** `dc status` shows every line as `read …`. Take a bud out: does a 0x0103
  push arrive (`Live`)? Change noise control by touch: does a SET-reply push arrive?
- [ ] **Step 4: Writes.** Set each setting and see `Confirmed`. Check the buds behave to match
  (ANC audible, the tap action changed, the prompt language changed).
- [ ] **Step 5: Built-in preset.** Choose a preset in the maker's app, reconnect, and check that
  `dc status` reports `Builtin(..)` and sends no write.
- [ ] **Step 6: Privacy.** Grep the recording for the address (text, both byte orders) and the
  name. Commit the scrubbed recording as `crates/dc-api/tests/fixtures/a100_observed.txt`
  (provenance `observed`: model, firmware, OS, date). Add one replay test. Mark the model
  ✅ Verified (Linux) in `devices.md`.

## Execution order

`{1, 2, 4}` in parallel → `3` → `5` → `6` → `7` → `{8, 9}` in parallel → `10` → `11` (hardware,
whenever a device is available).
