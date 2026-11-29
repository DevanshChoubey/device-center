# Samsung Galaxy Buds — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises every Galaxy Buds model upstream lists. On the owner's Galaxy Buds Pro it
shows battery (left, right, case), wear state, firmware and every setting upstream implements for
the Pro, and changes those settings. Every value carries its freshness. A change counts as applied
only when the buds report the new value.

**Architecture:** Galaxy follows the Sony path, with its own module at each layer.
- `dc-protocol::galaxy` is pure. It holds the model table and detection, the frame codec
  (CRC-16/XMODEM and a streaming decoder), the messages and a `dc record` scrubber.
- `dc-transport` does not change. Galaxy opens `LinkProfile::Rfcomm` on the generic SPP UUID (on
  the legacy UUID for the original Buds), through the existing BlueZ Profile1 path.
- `dc-api` gets a Galaxy session (`session/galaxy*`), a `Kind::Galaxy`, and one new field and one
  new `Setting` variant on the snapshot types.
- `dc-cli` gets Galaxy `set` subcommands and status lines, in new files.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 (one module per family, `encode` plus a stateful `Decoder`, model tables as data,
  `Unknown { id, len }` for unknown messages)
- §5.4 (writes)
- §6 (unit, proptest and fuzz tests)
- §8 M6 (Galaxy Buds is the first family after Sony)

Rules: `docs/engineering-rules.md`. Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/galaxyBuds/{galaxyBudsConfig,galaxyBudsDetector,galaxyBudsDevice,galaxyBudsSocket}.js`
- `src/lib/devices/galaxyBuds/deviceConfigs/*.js` (13 files)
- `src/lib/devices/deviceUtils.js` (SPP UUID, :7)
- `src/preferences/devices/galaxyBuds/configureWindow.js` (value ranges)

Before writing protocol code, clone that commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `071ed13`. Work on the branch `galaxy-buds`.

**Parallel work:** another branch adds Sony v2 at the same time. Shared files get small, additive
edits only, listed per task. Task 5 is the one refactor of shared code. It lands alone, with no
Galaxy content, so the Sony v2 branch can rebase onto it early.

**Execution order: 5, 1, 2, 3, 4, 6, 7, 8, 9, 10.** Task 5 depends on nothing and runs first.

**Not in this plan:**
- Find my buds / ring (0xA0, 0xA1, 0xA6). It is a sensitive action under rule A4, and there is
  no confirmation design yet. No ring encoder is written. It is a follow-up.
- Extended-status layouts other than the Pro's (call 2).
- Advanced touch controls on pinch models (Buds3 Pro, Buds4, Buds4 Pro).
- Debug serial (0x29): never asked (call 6).
- Windows and macOS transports. The app screens.

## Calls made in this plan (owner to check)

1. **How a write is confirmed.**
   - Galaxy has no per-setting GET. We send the SET once, then one extended-status request
     (0x61, empty payload).
   - The write is `Confirmed` only if, within 5 s, either of these reports exactly the requested
     value:
     - an extended status (our reply or a push)
     - the matching update message: 0x77 for noise control, 0x84 for the ambient level, 0x90 for
       touch lock, 0x92 for touch options
   - Otherwise the write is `NotConfirmed`. It is never re-sent.
   - The 0x42 ACK is not confirmation, because it carries no value (upstream ignores it too).
   - **Risk:** upstream sends 0x61 only once, at connect. The first hardware step (Task 10) checks
     whether the Pro answers a second 0x61. If it does not, every setting without an update push
     stays `NotConfirmed`, and a later plan has to choose another confirmation.
2. **Only the Buds Pro extended-status layout is ported.**
   - All 13 models are detected, with their caps.
   - For the other 12, the snapshot shows the model, and every reading is
     `Unsupported { reason: "Galaxy Buds Live support is not ported yet" }` (with the model's
     name). No link is opened.
   - Each other layout (legacy Buds, Plus, Live, Buds2, Buds2 Pro, the rest) is a follow-up, each
     with its own derived-upstream fixture.
   - Why: a layout without a fixture cannot be reviewed, and 13 layouts do not fit one review pass.
3. **The legacy header follows the model's `sppLegacyMessageHeader` flag.**
   - Upstream decides per frame on `_isLegacy`, which it never assigns
     (galaxyBudsSocket.js:68-116). So upstream always decodes the new header.
   - Recorded as a deviation.
4. **Values upstream drops or misreads are kept and typed.**
   - EQ raw 5 is accepted as Treble Boost. Upstream's `isValidByte` rejects it
     (galaxyBudsSocket.js:421-436), so upstream can never read Treble Boost.
   - The detect-conversations duration keeps `Unknown(raw)`. Upstream maps anything above 2 to 1
     (:416-419).
   - Out-of-set bytes become `Unknown(raw)` or `InvalidValue`, never "unchanged".
5. **0x60 STATUS_UPDATED battery is applied** (Live). Upstream parses it but never calls
   `_processBattery` (:507-524). Recorded as a deviation.
6. **Init is 0x61, then manager info 0x88 `[01 01 22]`, and no DEBUG_SERIAL.**
   - Upstream sends 0x88 and 0x29 after the first 0x61 reply (:142-218, :692-696). 0x88 is
     protocol setup, not a user setting, so it is not confirmed.
   - 0x29 returns bud serial numbers. We do not ask for it (privacy). Recorded as a deviation.
7. **Firmware comes from a 0x68 push only.** Until one arrives it is `Error(NotReported)`. The
   hardware check records whether the Pro pushes it.
8. **A field the device's extended status does not carry cannot be written.** Either its
   revision is too low (for example sidetone needs rev ≥ 9 on the Pro), or the payload is too
   short. Such a field reads `Unsupported` ("not reported by this firmware"), and `set` is refused
   before any byte is sent, because the write could not be confirmed.
9. **Battery values.**
   - A bud level of 0, or a case level of 0 or above 100, is `Error(NotReported)` (upstream
     treats these as disconnected, :251-293).
   - A bud level above 100 is `Error(InvalidValue)`.
   - Charging is `None` unless the model has `chargingState`. The Pro does not.
10. **An all-off noise-control cycle is refused.** Upstream silently sends 0x09 instead (:703-900).
11. **Dual-role mapping in `dc-api`.**
    - Battery, parts and firmware use the existing generic `DeviceSnapshot` fields. The new
      `galaxy` field holds only Galaxy-specific readings. There is no second battery anywhere.
    - On a Galaxy device the Sony fields are `Unsupported` ("not available on Galaxy Buds Pro").
      On every other device `galaxy` is `None`.

## Global Constraints

- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public
  item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- No new dependencies. No change to `dc-core` or `dc-transport`.
- Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()`, never an
  address, a name or a serial number. No raw frames in logs unless `--trace-frames`.
- Every expected value in a test carries a provenance comment:
  `// derived-upstream: <file>:<lines or function>, c7d169b` (add ", computed by hand from the
  algorithm (independent script)" for hand-computed bytes), `// derived-doc: <url>, <date>`, or
  `// observed: …`. Never our own output.
- Test addresses `02:00:00:xx:xx:xx`; test names fictional ("Studio Cans", "Pocket Buds").
- A write counts as applied only on device confirmation (call 1). It is never re-sent, and never
  built from a stale or unknown value.
- Ported files start with a header naming the upstream file(s) and `c7d169b`. Deviations go in
  `docs/upstream-sync.md`.
- Public interface changes to `dc-protocol` and `dc-api` get a row in `docs/interface-requests.md`
  (rule C8) in the task that makes them.
- Shared files (`manager.rs`, `manager/supervisor.rs`, `snapshot.rs`, `lib.rs` files, `frames.rs`,
  `testing.rs`, `sony/scrub.rs`, CLI `args.rs`/`render.rs`/`select.rs`/`main.rs`, `docs/*`) get
  additive edits only: a new variant, field, arm, `mod` line or table row. The exceptions are
  Task 5 and the type of `LinkTap.scrub` in `frames.rs` (Task 4).
- Gates before every commit: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`.
- New behaviour starts with a failing test, committed before the code that makes it pass. Never
  delete, ignore or loosen a test.
- Commits signed off (`git commit -s`), ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A Galaxy device with no modalias, or with Sony-looking data:** it must reach
   `match_galaxy`, never `NeedsModalias` or `NotRecognised`. Owner: Task 6
   `galaxy_without_modalias_is_galaxy`.
2. **A frame whose header has flag bits set** (`0x1000` request bit): the length still comes from
   `header & 0x3FF`. Owner: Task 2 `header_flag_bits_do_not_change_length`.
3. **A recording that contains a serial number or the address in either byte order:** the
   scrubbed output contains neither. An unknown message id's payload is masked by default.
   Owner: Task 4 `serials_and_unknown_payloads_are_masked`, `address_in_both_orders_is_masked`.
4. **The device answers a write with an extended status that still holds the old value**, or
   never answers: the write is `NotConfirmed`, shows the old value, and nothing is re-sent. Owner:
   Task 8 `old_value_in_reply_is_not_confirmed`, `no_reply_is_not_confirmed_and_not_resent`.
5. **Older firmware with a short extended status** (rev 4 Pro: no stereo, sidetone or ambient
   customize): those readings are `Unsupported` and `set` is refused before a byte is sent. Every
   other reading stays fresh. Owner: Task 3 `short_payload_marks_fields_absent`, Task 8
   `field_not_in_revision_is_refused`.

---

### Task 1: Galaxy model table, caps and detection

**Files:**
- Create: `crates/dc-protocol/src/galaxy/mod.rs`, `crates/dc-protocol/src/galaxy/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (one line: `pub mod galaxy;`)
- Modify: `crates/dc-protocol/src/model.rs` (additive: three UUID constants)
- Test: `models.rs` tests

**Interfaces:**
- Produces, in `model.rs`:
  - `pub const SPP_UUID: Uuid128` = `00001101-0000-1000-8000-00805f9b34fb` (deviceUtils.js:7)
  - `pub const GALAXY_MEP_UUID: Uuid128` = `f8620674-a1ed-41ab-a8b9-de9ad655729d`
  - `pub const GALAXY_LEGACY_UUID: Uuid128` = `00001102-0000-1000-8000-00805f9b34fd`
    (galaxyBudsConfig.js:78-80)
- Produces, in `galaxy::models`:
  - `pub enum GalaxyModelId { Buds, BudsPlus, BudsLive, BudsPro, Buds2, Buds2Pro, BudsFe, Buds3, Buds3Pro, Buds3Fe, BudsCore, Buds4, Buds4Pro }`
    with upstream ids 1..=13 (galaxyBudsConfig.js:16-30).
  - `pub enum Layout { Legacy, Plus, Live, Pro, Buds2, Buds2Pro, Other }`. Only `Pro` is decoded
    in this plan (call 2).
  - `pub struct GalaxyCaps`. One `bool` per upstream feature flag the 13 configs use, each
    documented with its upstream name:
    - `legacy_header` (`sppLegacyMessageHeader`), `charging_state`, `case_battery`
    - `ambient_sound`, `ambient_sound_volume`, `ambient_voice_focus`, `ambient_customize`,
      `ambient_sidetone`
    - `noise_cancellation`, `noise_control`, `noise_control_dual_side`
      (`noiseControlModeDualSide`), `noise_controls_with_one_earbud`,
      `noise_reduction_adjustments`, `adaptive_noise_control`, `noise_touch_and_hold_new_version`
    - `detect_conversations`, `double_tap_volume`, `stereo_pan`
    - `advanced_touch_lock`, `advanced_touch_lock_for_calls`, `advanced_touch_is_pinch`,
      `lighting_control`, `quick_launch_advance`, `fmg_ring_while_wearing`
    - plus `ambient_volume_max: u8`, `noise_reduction_levels: u8`, `ambient_customize_volume: u8`
  - `pub struct TouchTable(pub &'static [(u8, TouchAction)])`, with
    `pub enum TouchAction { VoiceAssistant, NoiseControl, Volume, SpotifySpotOn, OtherLeft, OtherRight, Unknown(u8) }`
    and `TouchTable::action(raw: u8) -> TouchAction` / `TouchTable::raw(TouchAction) -> Option<u8>`.
  - `pub struct GalaxyModel { pub id: GalaxyModelId, pub name: &'static str, pub layout: Layout, pub caps: GalaxyCaps, pub touch: TouchTable }`.
  - `pub static GALAXY_MODELS: [GalaxyModel; 13]`, with the Buds Pro first.
  - `pub struct GalaxyMatch { pub model: &'static GalaxyModel, pub profile: Uuid128 }`.
  - `pub fn match_galaxy(facts: &DeviceFacts<'_>) -> Option<GalaxyMatch>`.
- Detection, as `galaxyBudsDevice.js:24-45` and `galaxyBudsDetector.js:checkForSamsungBuds`:
  - MEP and legacy UUIDs → original Buds, profile `GALAXY_LEGACY_UUID`.
  - MEP and SPP UUIDs → the model from a UUID with prefix `d908aab5-7a90-4cbe-8641-86a553db` plus
    a 4-hex id, using the detector's ranges. If there is none, the first name rule that matches the
    lower-cased name, in the detector's order (`buds4 pro`, `buds3 pro`, `buds2 pro`, `buds pro`,
    `buds3 fe`, `buds fe`, `buds4`, `buds3`, `buds2`, `buds live`, `buds+`/`buds plus`,
    `buds core`). Profile `SPP_UUID`.
  - Otherwise, or with no name and no id UUID, `None`. A missing name never matches.

- [ ] **Step 1: Write failing tests**, each with a provenance comment:
  - `buds_pro_entry_is_translated`: every caps field and the touch table match
    `deviceConfigs/GalaxyBudsPro.js`. Touch: 1 voice assistant, 2 noise control, 3 volume,
    4 Spotify, 5 other L, 6 other R. `ambient_volume_max` 3, `noise_reduction_levels` 1,
    `ambient_customize_volume` 4. No `charging_state`, `advanced_touch_lock` or
    `adaptive_noise_control`.
  - `every_model_matches_upstream_caps`: a table of all 13 configs, citing one file per row.
  - `color_id_ranges_pick_the_model`: for each range in the detector, its first and last id
    (Pro `012A`, `012D`; Buds2 `0139`, `0141`, `3801`; and so on) map to the right model, and the
    ids just outside the range do not.
  - `name_fallback_order`: "Galaxy Buds2 Pro" → Buds2 Pro (not Buds2); "Pocket Buds Pro" → Buds
    Pro; "buds plus" and "Buds+" → Plus.
  - `legacy_uuid_is_original_buds_on_legacy_profile`.
  - `spp_without_mep_is_not_galaxy`, `mep_without_spp_or_legacy_is_not_galaxy`,
    `no_name_and_no_id_is_none`.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol galaxy` → FAIL (module missing).
- [ ] **Step 3:** Implement. Write the module header naming the upstream files and `c7d169b`.
- [ ] **Step 4:** PASS; gates. Add the `docs/interface-requests.md` row for `dc-protocol::galaxy`
  and the three UUID constants.
- [ ] **Step 5:** Commit `dc-protocol: Galaxy Buds model table, caps and detection`.

### Task 2: Galaxy frame codec

**Files:**
- Create: `crates/dc-protocol/src/galaxy/frame.rs`
- Create: `fuzz/fuzz_targets/galaxy_frame.rs` (+ a `[[bin]]` entry in `fuzz/Cargo.toml`)
- Test: `frame.rs` tests and proptests

**Interfaces:**
- Produces:
  - `pub enum Framing { Standard, Legacy }`. SOM/EOM are `FD`/`DD` and `FE`/`EE`
    (galaxyBudsSocket.js:36-47).
    `Framing::of(&GalaxyCaps)` picks `Legacy` iff `legacy_header`.
  - `pub struct Frame { pub id: u8, pub payload: Vec<u8> }`.
  - `pub fn encode(framing: Framing, frame: &Frame) -> Result<Vec<u8>, FrameError>`:
    - Standard header: 16-bit little-endian `size` with the request bit clear.
    - Legacy header: `[0x00, size]`.
    - `size = 1 + payload.len() + 2`.
    - The CRC goes low byte first.
  - `pub fn crc16(bytes: &[u8]) -> u16`: CRC-16/XMODEM (poly 0x1021, init 0, MSB first, no
    reflection, no xorout) over `id ‖ payload`.
  - `pub fn frame_len(framing: Framing, buf: &[u8]) -> Result<Option<usize>, FrameError>`: `buf`
    starts at a SOM. It returns the whole frame's length once the header is in, `None` while it is
    not, and `TooLong` above the cap.
  - `pub fn decode_frame(framing: Framing, raw: &[u8]) -> Result<Frame, FrameError>`: exactly one
    frame, SOM to EOM. The scrubber uses these two directly.
  - `pub struct Decoder`, with `Decoder::new(Framing)` and
    `push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>`. This is the same shape as
    `sony::frame::Decoder::push`; do not add a `next` method (clippy `should_implement_trait`).
    It is built on `frame_len` and `decode_frame`.
  - `pub enum FrameError { BadCrc { id: u8 }, BadEnd, TooLong { size: usize }, TooShort, PayloadTooLong }`.
- Decoder rules:
  - Bytes before a SOM are skipped and counted.
  - `size = header & 0x3FF` for the standard header, or `header[1]` for legacy.
  - Total frame length = `size + 4`.
  - `MAX_FRAME_BYTES = 0x3FF + 4`.
  - A bad CRC or a missing EOM is an error. Decoding then resyncs to the next SOM after the bad
    frame's SOM.
  - The decoder never panics on any input.

- [ ] **Step 1: Write failing tests.** Expected bytes: `// derived-upstream: galaxyBudsSocket.js _encode/_checksum (:54-60, :118-135), c7d169b, computed by hand from the algorithm (independent script)`.
  - `crc_check_value`: `crc16(b"123456789") == 0x31C3`
    (`// derived-doc: https://reveng.sourceforge.io/crc-catalogue/16.htm#crc.cat.crc-16-xmodem, 2026-11-30`).
  - `crc_matches_upstream_table`: the first eight entries of the table at
    galaxyBudsConfig.js:49-76 equal `crc16(&[i])` for `i` in `0x00..=0x07` (a byte-wise
    XMODEM table entry is the CRC of that single byte).
  - `encodes_reference_frames`:

    | Frame | Bytes |
    | --- | --- |
    | 0x61, empty | `fd 03 00 61 87 7c dd` |
    | 0x88 `[01 01 22]` | `fd 06 00 88 01 01 22 da 58 dd` |
    | 0x78 `[02]` | `fd 04 00 78 02 b2 a1 dd` |
    | 0x92 `[03 01]` | `fd 05 00 92 03 01 2b 53 dd` |
    | 0x82 `[01 02 01 03]` | `fd 07 00 82 01 02 01 03 d5 7d dd` |
    | legacy 0x61, empty | `fe 00 03 61 87 7c ee` |

  - `decodes_status_push`: `fd 0b 00 60 00 47 41 00 00 11 28 00 21 e8 dd` → id 0x60, payload
    `00 47 41 00 00 11 28 00`.
  - `header_flag_bits_do_not_change_length`: `fd 0b 10 60 00 47 41 00 00 11 28 00 21 e8 dd`
    decodes to the same frame (header 0x100B: request bit set, size 0x0B).
  - `bad_crc_is_an_error_then_resyncs`: the status frame with its CRC low byte flipped, followed by
    the 0x61 frame. The decoder yields `BadCrc { id: 0x60 }`, then the 0x61 frame.
  - `split_across_pushes`: the 37-byte extended status from Task 3, pushed one byte at a time,
    gives one frame.
  - `garbage_before_som_is_skipped`.
  - proptest `round_trip`: any id and any payload up to 0x3FC bytes, encoded in either framing,
    decodes to itself.
  - proptest `never_panics`: arbitrary bytes.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; gates; `cargo +nightly fuzz build galaxy_frame`. Run the fuzz target for
  60 s with no crash.
- [ ] **Step 5:** Commit `dc-protocol: Galaxy frame codec, CRC and fuzz target`.

### Task 3: Galaxy messages (Buds Pro layout)

**Files:**
- Create: `crates/dc-protocol/src/galaxy/messages.rs`
- Test: `messages.rs` tests

**Interfaces:**
- Produces value types, all re-exported later through `dc-api::snapshot`:
  - `pub enum NoiseControl { Off, NoiseReduction, Ambient, Adaptive, Unknown(u8) }`, codes 0/1/2/3.
  - `pub enum WearState { Disconnected, Wearing, Idle, Case, ClosedCase, Unknown(u8) }`, codes 0..=4.
  - `pub enum GalaxyEq { Off, BassBoost, Soft, Dynamic, Clear, TrebleBoost, Unknown(u8) }`. On the
    wire 0 is Off and n is preset n−1 (call 4).
  - `pub enum ConversationTimeout { Seconds5, Seconds10, Seconds15, Unknown(u8) }`, codes 0/1/2
    (configureWindow.js:249-250).
  - `pub struct CycleSet { pub off: bool, pub ambient: bool, pub anc: bool }` and
    `pub struct NoiseCycle { pub left: CycleSet, pub right: CycleSet }`.
  - `pub struct TouchAndHold { pub left: u8, pub right: u8 }`. These are raw values; the session
    maps them through `TouchTable`.
  - `pub struct AmbientCustom { pub enabled: bool, pub left: u8, pub right: u8, pub tone: u8 }`.
- `pub enum Field<T> { Present(T), Absent, NotInRevision }`:
  - `NotInRevision`: the firmware's revision does not carry it. Checked first.
  - `Absent`: the revision carries it, but the payload is too short to hold it.
- `pub struct ExtendedStatus`, for the `Layout::Pro` indexes (galaxyBudsSocket.js:526-690). Every
  field is a `Field<_>`:
  - `revision` [0], `left` [2], `right` [3]
  - `wear` [6]: left is the high nibble, right the low nibble
  - `case` [7], `eq` [9]
  - `touch_lock` [10]: nonzero means locked
  - `touch` [11]: left is the high nibble, right the low nibble
  - `noise_control` [12], `noise_cycle` [21] (the bit layout below), `ambient_level` [23],
    `anc_level` [24], `detect_conversations` [26], `conversation_timeout` [27]
  - `stereo_balance` [29], present when rev ≥ 5
  - `outside_double_tap` [31], when rev ≥ 7
  - `one_earbud` [32], `ambient_custom` [33, 34 (L<<4|R), 35], when rev ≥ 8
  - `sidetone` [36], when rev ≥ 9
- Noise-cycle byte for non-adaptive, dual-side models (galaxyBudsSocket.js:382-406): per nibble,
  bit0 off, bit1 ambient, bit2 anc. Right is the low nibble and left bits 4–6.
- `pub struct StatusUpdate { left, right, wear, case }` (0x60: [1], [2], [5], [6]; mask [7] only
  with `charging_state`).
- `pub enum Message`, decoded from a `Frame` and the model:
  - `ExtendedStatus(ExtendedStatus)`, `Status(StatusUpdate)`
  - `NoiseControl(NoiseControl)` (0x77)
  - `AmbientOn(bool)` (0x81), `AmbientLevel(u8)` (0x84), `NoiseReduction(bool)` (0x9B)
  - `TouchLock(bool)` (0x90), `Touch(TouchAndHold)` (0x92)
  - `Firmware(String)` (0x68: ASCII `payload[2..14]`, at least 14 bytes, :224-232)
  - `Ack { id: u8 }` (0x42)
  - `Unknown { id: u8, len: usize }`
- `pub fn decode(frame: &Frame, model: &GalaxyModel) -> Result<Message, MessageError>`.
  Extended status on a layout other than `Pro` is `MessageError::LayoutNotPorted`.
- `pub enum Request`, with `fn frame(&self, model: &GalaxyModel) -> Result<Frame, MessageError>`.
  Each request carries its typed value. Wire forms (galaxyBudsSocket.js:703-900):
  - `ExtendedStatus` → 0x61 `[]`
  - `ManagerInfo` → 0x88 `[01 01 22]`
  - `SetNoiseControl` → 0x78 `[mode]`
  - `SetAmbientLevel` → 0x84 `[level]`
  - `SetAncLevel` → 0x83 `[level]`
  - `SetEq` → 0x56 `[0 | preset+1]`
  - `SetTouchLock` → 0x90 `[lock]`
  - `SetTouch` → 0x92 `[left, right]`
  - `SetNoiseCycle` → 0x79 `[L off, L ambient, L anc, R off, R ambient, R anc]` (legacy encoding,
    dual side)
  - `SetDetectConversations` → 0x7A, `SetConversationTimeout` → 0x7B
  - `SetStereoBalance` → 0x8F, `SetSidetone` → 0x8B, `SetOneEarbud` → 0x6F,
    `SetOutsideDoubleTap` → 0x95
  - `SetAmbientCustom` → 0x82 `[enabled, left, right, tone]`
- Request validation against the caps:
  - ambient level 0..=`ambient_volume_max`, anc level 0..=`noise_reduction_levels`
    (galaxyBudsDevice.js:937-965)
  - stereo 0..=32 (configureWindow.js:306-315)
  - ambient custom left/right 0..=`ambient_customize_volume`, tone 0..=4
  - a cycle with no mode on a side → `MessageError::OutOfRange` (call 10)
  - `Unknown` values → `MessageError::Unknown`
  - a feature the model lacks → `NotOnModel { what }`
  - `noise_touch_and_hold_new_version` models → `NotPorted` for `SetNoiseCycle`

- [ ] **Step 1: Write failing tests.** The extended-status fixture is the Pro frame (37-byte
  payload, rev 9):
  `fd 28 00 61 09 00 48 41 01 00 12 28 00 03 00 21 02 00 00 00 00 00 00 00 00 56 00 02 01 00 01 01 00 10 00 01 00 01 32 02 00 47 30 dd`
  (`// derived-upstream: galaxyBudsSocket.js _parseExtendedStatusUpdate :526-690 (Pro branch), _encode, c7d169b, computed by hand from the algorithm (independent script); values fictional`).
  - `pro_extended_status_decodes`:
    - left 72, right 65, case 40
    - wear: left `Wearing`, right `Idle`
    - eq `Dynamic`, touch unlocked, touch L 2 / R 1, noise control `Ambient`
    - cycle: left {off, anc}, right {ambient, anc}
    - ambient level 2, anc level 1
    - detect conversations on, timeout `Seconds10`
    - stereo 16, outside double tap on, one earbud off
    - ambient custom {on, 3, 2, 2}, sidetone off
  - `short_payload_marks_fields_absent`, two cases:
    - The fixture payload with rev 4, cut to 29 bytes: `stereo_balance`, `outside_double_tap`,
      `one_earbud`, `ambient_custom` and `sidetone` are each `NotInRevision`. Battery, wear and
      noise control are `Present`.
    - The fixture payload at rev 9, cut to 30 bytes: `stereo_balance` is `Present(16)`;
      `outside_double_tap`, `one_earbud`, `ambient_custom` and `sidetone` are each `Absent`.
  - `status_push_decodes`: the Task 2 status frame → left 71, right 65, both `Wearing`, case 40.
  - `eq_raw_5_is_treble_boost` (call 4) and `eq_raw_9_is_unknown`.
  - `firmware_push_decodes`: `fd 11 00 68 00 00 52 31 39 30 58 58 55 30 41 55 41 31 5d 01 dd` →
    `"R190XXU0AUA1"`. A 13-byte payload is `MessageError::TooShort`.
  - `out_of_set_values_are_unknown`: wear nibble 7 → `WearState::Unknown(7)`, noise control 9 →
    `Unknown(9)`, timeout 3 → `Unknown(3)`.
  - `encodes_settings`:

    | Request | Bytes |
    | --- | --- |
    | ambient level 3 | `fd 04 00 84 03 3f e7 dd` |
    | anc level 0 | `fd 04 00 83 00 cb 4e dd` |
    | eq `Dynamic` (wire 3) | `fd 04 00 56 03 7a 94 dd` |
    | eq `Clear` (wire 4) | `fd 04 00 56 04 9d e4 dd` |
    | eq `TrebleBoost` (wire 5) | `fd 04 00 56 05 bc f4 dd` |
    | eq `Off` | `fd 04 00 56 00 19 a4 dd` |
    | touch lock on | `fd 04 00 90 01 ca 08 dd` |
    | detect conversations off | `fd 04 00 7a 00 92 e7 dd` |
    | timeout 15 s | `fd 04 00 7b 02 e1 f4 dd` |
    | stereo 20 | `fd 04 00 8f 14 13 59 dd` |
    | sidetone on | `fd 04 00 8b 01 43 d7 dd` |
    | one earbud on | `fd 04 00 6f 01 35 0b dd` |
    | outside double tap off | `fd 04 00 95 00 1e e7 dd` |
    | cycle L {off, anc} R {ambient, anc} | `fd 09 00 79 01 00 01 00 01 01 a9 bf dd` |
    | noise control anc | `fd 04 00 78 01 d1 91 dd` |

  - `ranges_are_checked`: ambient level 4, anc level 2, stereo 33, tone 5 and an all-off cycle are
    each refused.
  - `extended_status_on_other_layouts_is_not_ported`.
  - `no_ring_request_exists`: the test lists every `Request` variant in an exhaustive match, and
    none of their frames has id 0xA0, 0xA1 or 0xA6.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Galaxy messages for the Buds Pro layout`.

### Task 4: Galaxy scrubber and `dc record`

**Files:**
- Create: `crates/dc-protocol/src/galaxy/scrub.rs`
- Modify: `crates/dc-protocol/src/sony/scrub.rs`. Keyword changes only: `pub(crate)` on
  `enum Hit`, `Scrubber::hits`, `Scrubber::placeholder`, `RAW_PLACEHOLDER`, `NAME_MASK`. No body
  changes. The Sony scrub tests stay unchanged.
- Modify: `crates/dc-api/src/frames.rs`. Additive: a scrubber enum, a per-device Galaxy match
  recorded in `paired()`, and one branch in `Tap::open`.
- Test: `galaxy/scrub.rs` tests; `crates/dc-api/tests/frames.rs` (one new test)

**Interfaces:**
- Produces:
  - `pub struct GalaxyScrubber`, with `GalaxyScrubber::new(rules: ScrubRules, framing: Framing)`,
    `push(&mut self, &[u8]) -> Scrubbed` and `finish(&mut self) -> Scrubbed`. It reuses Sony's
    `ScrubRules` and `Scrubbed`.
- Masking:
  - It holds an inner `sony::scrub::Scrubber::unframed(rules)` only for `hits` and `placeholder`
    (the rules and the placeholder numbering). It writes its own replacement loop, framing and
    tail handling.
  - It finds frames with the Task 2 `frame_len` and checks them with `decode_frame`.
- Payload policy, per id:
  - Ids with no personal data pass, with pattern masking. These are 0x60, 0x61, 0x68, 0x77, 0x81,
    0x84, 0x90, 0x92, 0x9B, 0x42, and every id a Task 3 `Request` sends.
  - Masking rewrites payload bytes in place in the raw frame and then only the two CRC bytes. The
    SOM, the header (flag bits included) and the EOM are never re-encoded.
  - 0x29 (DEBUG_SERIAL) and 0xCD (CRADLE_SERIAL) payloads become `0x2A` bytes (`*`).
  - An unknown id's payload becomes zeros, with id and length kept.
  - Every masked payload counts once in `masked`, and its CRC is re-encoded.
  - Bytes outside frames, bad frames and a partial tail pass through unchanged and are counted in
    `unmasked`, as Sony does.
- In `frames.rs`:
  - `LinkTap.scrub` becomes `Option<TapScrubber>`, with
    `enum TapScrubber { Sony(Scrubber), Galaxy(GalaxyScrubber) }`.
  - Choose by family, not by UUID. Galaxy connects on the generic SPP UUID, so the UUID does not
    say the family.
  - `paired()` runs `match_galaxy` on each device's facts and keeps `addr → Framing`.
  - `open` uses `GalaxyScrubber` when that map has the address, and keeps the existing Sony/unframed
    choice otherwise.

- [ ] **Step 1: Write failing tests.**
  - `serials_and_unknown_payloads_are_masked`:
    - Cradle serial `fd 17 00 cd 00 00 00 00 00 00 00 00 00 52 31 39 30 41 42 43 44 45 46 47 38 e5 dd`
      (ASCII `R190ABCDEFG`, fictional).
    - Debug serial `fd 19 00 29 52 31 39 30 4c 4c 4c 4c 4c 4c 4c 52 31 39 30 52 52 52 52 52 52 52 c9 6b dd`.
    - A frame with id 0xEE and payload `01 02 03`.
    - Expect: none of the serial bytes survive, each output frame decodes with a valid CRC,
      `masked == 3`. Provenance: computed by hand from the algorithm (independent script).
  - `address_in_both_orders_is_masked`: an unknown-id frame and a known-id frame (0x61 payload
    with the address bytes at [13..19]), each holding `02:00:00:00:00:07` in forward and in
    reversed binary order. Neither order survives.
  - `known_frames_pass_byte_for_byte`: the Task 3 extended-status fixture comes out unchanged,
    `masked == 0`.
  - `split_frame_is_masked_once_complete`, `bad_crc_frame_is_counted_unmasked`.
  - `header_flag_bits_survive_scrubbing`: `fd 0b 10 60 00 47 41 00 00 11 28 00 21 e8 dd` comes out
    byte-identical.
  - In `dc-api/tests/frames.rs`: `galaxy_link_on_spp_uses_the_galaxy_scrubber`. A
    `PairedDevice` built directly in the test (the fixture-header path arrives in Task 6) (MEP + SPP + id UUID `d908aab5-7a90-4cbe-8641-86a553db012a`) opened on
    `SPP_UUID` has its cradle-serial frame masked in the recording.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS (the existing Sony scrub and frames tests pass unchanged); gates.
- [ ] **Step 5:** Commit `dc-protocol, dc-api: scrub Galaxy frames in dc record`.

### Task 5: generalise the supervisor target (no Galaxy content)

This is the one refactor of shared code. It depends on no other task: run it before Task 1, land
it alone, and tell the Sony v2 branch.

**Files:**
- Modify: `crates/dc-api/src/manager/supervisor.rs`, `crates/dc-api/src/manager.rs` (the `Start`
  tuple and `relist`)
- Test: the existing `dc-api` tests (behaviour unchanged)

**Interfaces:**
- Produces:
  - `pub(crate) enum SessionKind { SonyV1 { model: &'static ModelEntry, profile: Uuid128 } }`
    in `supervisor.rs`.
  - `Target { id, addr, kind: SessionKind, last_seen }` replaces `model` and `profile`.
  - `Start` carries `SessionKind` in place of `(&ModelEntry, Uuid128)`.
  - `SessionKind::profile(&self) -> LinkProfile`, `SessionKind::run(...)` (dispatches to
    `run_sony_v1`) and `SessionKind::unreadable(&self, &mut DeviceSnapshot, &ReadError)`.
  - Later families add one variant and one arm in each of those three methods.

- [ ] **Step 1:** Confirm the full `cargo nextest run --workspace` is green before the change.
  There is no new test: this is a pure refactor, and the existing supervisor and manager tests pin
  its behaviour.
- [ ] **Step 2:** Make the change. Exhaustive matches only.
- [ ] **Step 3:** The same tests PASS, untouched; gates.
- [ ] **Step 4:** Commit `dc-api: supervisor targets carry a session kind`.

### Task 6: dc-api Galaxy wiring and snapshot

**Files:**
- Modify: `crates/dc-api/src/manager.rs`. Additive:
  - `Kind::Galaxy(&'static GalaxyModel, Uuid128)`.
  - `Kind::of` tries `match_galaxy` before returning `NotRecognised`.
  - One `Kind::snapshot` arm.
  - One arm in each `Kind` match.
- Modify: `crates/dc-api/src/manager/supervisor.rs` (`SessionKind::Galaxy { model, profile }`;
  `run` dispatches to a stub that Task 7 replaces)
- Modify: `crates/dc-api/src/snapshot.rs`. Additive:
  - The field `pub galaxy: Option<GalaxyReadings>`, `None` in `not_connected()`.
  - The variant `Setting::Galaxy(GalaxySetting)`.
  - Re-exports.
- Create: `crates/dc-api/src/galaxy_snapshot.rs`, holding `GalaxyReadings` and `GalaxySetting`,
  re-exported from `snapshot.rs`.
- Modify: `crates/dc-api/src/session/sony_v1/write.rs`. One arm:
  `Setting::Galaxy(_) => FeatureNotOnModel`.
- Modify: `crates/dc-api/src/testing.rs`. Additive: the fixture `model` header resolves a Galaxy
  model name to MEP + SPP + the model's first id UUID.
- Modify: `crates/dc-api/src/lib.rs` (re-exports, one `mod` line)
- Test: `crates/dc-api/tests/manager.rs` (new tests only)

**Interfaces:**
- Produces:
  - `pub struct GalaxyReadings`. Galaxy-only readings; battery, parts and firmware stay in the
    generic fields (call 11):
    - `wear: Vec<PartReading<WearState>>` (Left, Right)
    - `noise_control: Reading<WriteState<NoiseControl>>`
    - `ambient_level: Reading<WriteState<u8>>`, `anc_level: Reading<WriteState<u8>>`
    - `noise_cycle: Reading<WriteState<NoiseCycle>>`
    - `detect_conversations: Reading<WriteState<bool>>`,
      `conversation_timeout: Reading<WriteState<ConversationTimeout>>`
    - `eq: Reading<WriteState<GalaxyEq>>`, `stereo_balance: Reading<WriteState<u8>>`
    - `touch_lock: Reading<WriteState<bool>>`, `touch_and_hold: Reading<WriteState<TouchHold>>`
    - `sidetone`, `one_earbud`, `outside_double_tap`: each a `Reading<WriteState<bool>>`
    - `ambient_custom: Reading<WriteState<AmbientCustom>>`
    - `TouchHold { left: TouchAction, right: TouchAction }` is mapped through the model's
      `TouchTable`.
  - `pub enum GalaxySetting`, one variant per writable reading above, carrying the typed value.
    `TouchAndHold { left: Option<TouchAction>, right: Option<TouchAction> }` takes a missing side
    from a `Live`/`Snapshot` value only.
  - `pub(crate) fn galaxy_unreadable(s: &mut DeviceSnapshot, model: &GalaxyModel, error: &ReadError)`.
- Snapshot rules:
  - A Galaxy device: `model = Some(name)`, `parts = [Left, Right, Case]` (Case only with
    `case_battery`), and `galaxy = Some(..)`.
  - Every Sony field: `Unsupported { reason: "not available on <model>" }`.
  - A model whose layout is not `Pro`: every reading `Unsupported`, with the call 2 copy, and no
    link opened (`SessionKind` is not started for it).
  - A Pro feature the model lacks: `Unsupported` (`FeatureNotOnModel`).
  - Disconnected: as Sony, last values become `Stale`, never `Live`.

- [ ] **Step 1: Write failing tests:**
  - `galaxy_without_modalias_is_galaxy`: MEP + SPP + Pro id UUID, `modalias: None`, name
    `Pocket Buds` → `Kind::Galaxy(BudsPro, SPP_UUID)`, and the snapshot model is
    `"Galaxy Buds Pro"`.
  - `sony_devices_have_no_galaxy_readings`: the existing XM4 fixture snapshot has
    `galaxy == None`, and every Sony field is unchanged.
  - `galaxy_sony_fields_are_unsupported`.
  - `unported_layout_is_unsupported_and_opens_no_link`: a Buds Live (id `0116`). The recorded
    transport sees no `open`.
  - `sony_session_refuses_galaxy_setting`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates. Add `docs/interface-requests.md` rows for `DeviceSnapshot::galaxy`,
  `Setting::Galaxy`, `GalaxyReadings` and `GalaxySetting`.
- [ ] **Step 5:** Commit `dc-api: Galaxy kind, snapshot readings and setting variant`.

### Task 7: Galaxy session — init and reads

**Files:**
- Create: `crates/dc-api/src/session/galaxy.rs`, `crates/dc-api/src/session/galaxy/values.rs`,
  `crates/dc-api/src/session/galaxy/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (one line: `pub(crate) mod galaxy;`)
- Modify: `crates/dc-api/src/manager/supervisor.rs` (replace the Task 6 stub with `run_galaxy`)
- Create: `crates/dc-api/tests/fixtures/buds_pro_init_derived.txt`
- Test: session tests on recorded byte streams

**Interfaces:**
- Consumes: Task 3 `decode`, `Request`; Task 2 `Decoder`, `encode`; Task 6 `GalaxyReadings`.
- Produces:
  - `pub(crate) async fn run_galaxy(link, model: &'static GalaxyModel, clock, state, commands) -> SessionEnd`.
    The signature mirrors `run_sony_v1`.
  - `values.rs` holds the pure mapping from `ExtendedStatus`/`StatusUpdate` to `GalaxyReadings`
    and the generic battery.
- Init:
  1. Send 0x61 `[]` once, and wait up to 5 s (`REPLY_WAIT`) for an extended status.
  2. Then send 0x88 `[01 01 22]`. It is not confirmed (call 6).
  3. Never send 0x29.
  - With no reply, every reading is `Error(NoReply)`, and the session keeps listening for pushes.
  - A `LayoutNotPorted` error cannot happen here, because Task 6 never starts those models.
- Freshness:
  - The reply to our 0x61 is `Snapshot`.
  - Pushes are `Live`: 0x60, 0x77, 0x84, 0x90, 0x92, 0x68, and an unrequested 0x61.
  - 0x81 and 0x9B are decoded and ignored on models with `noise_control` (the Pro). Upstream uses
    them for models without combined noise control, none of which are ported.
  - Disconnect makes every value `Stale`.
  - `SessionCommand::Refresh` sends one 0x61. Its reply is `Snapshot`.
- Mapping:
  - `Field::Absent` and `Field::NotInRevision` → `Unsupported { reason: "not reported by this firmware" }`.
  - Battery per call 9.
  - 0x60 updates battery and wear (call 5).
  - Firmware per call 7.
  - `Unknown` values keep their raw byte.
  - A bad frame is logged with `DeviceId::short()` and its id only, and changes nothing.

- [ ] **Step 1: Write the fixture.** Header lines as the existing fixtures:
  - `provenance: derived-upstream`
  - `upstream: galaxyBudsSocket.js :142-232, :507-690, c7d169b`
  - `model: Galaxy Buds Pro`
  - `address: 02:00:00:00:00:01`
  - `name: Pocket Buds`
  - a `note:` saying values are fictional

  Lines:
  - `0 out fd 03 00 61 87 7c dd`
  - `40 in <the Task 3 extended-status frame>`
  - `41 out fd 06 00 88 01 01 22 da 58 dd`
  - `900 in <the Task 2 status frame>`
  - `950 in <the Task 3 firmware frame>`
  - `1000 in fd 04 00 77 01 ef 81 dd` (noise control → noise reduction)
- [ ] **Step 2: Write failing tests:**
  - `init_reads_every_pro_reading_as_snapshot`: after the 40 ms reply, battery is L72/R65/case 40
    (`Snapshot`), and wear and every Galaxy reading match the Task 3 decode. Firmware is
    `Error(NotReported)`.
  - `pushes_are_live`: after 1000 ms, battery is L71/R65/case 40 `Live`, both buds `Wearing`,
    firmware `"R190XXU0AUA1"` `Live`, noise control `NoiseReduction` `Live`.
  - `init_sends_no_debug_serial`: no outgoing 0x29 frame.
  - `no_reply_is_no_reply_and_pushes_still_apply`.
  - `zero_bud_level_is_not_reported`, `case_over_100_is_not_reported`,
    `bud_over_100_is_invalid`. Status frames for these tests are built with the Task 2 `encode`
    from upstream-derived payloads; the expected values are the call 9 rules.
  - `disconnect_makes_values_stale`, `refresh_sends_one_0x61`.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the upstream file header.
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: Galaxy session init and reads`.

### Task 8: Galaxy session — confirmed writes

**Files:**
- Create: `crates/dc-api/src/session/galaxy/write.rs`, `crates/dc-api/src/session/galaxy/tests/writes.rs`
- Test: session tests on recorded byte streams

**Interfaces:**
- Consumes: Task 6 `GalaxySetting`; Task 3 `Request`.
- Produces:
  - `pub(crate) fn request_for(setting: &GalaxySetting, current: &GalaxyReadings, model: &GalaxyModel) -> Result<Request, ApiError>`.
    It refuses: `FeatureNotOnModel`, the reading being `Unsupported` (call 8), `InvalidValue`
    (range), `StateUnknown` (when a missing touch side is not `Live`/`Snapshot`) and
    `WritePending`.
  - The session matches `Setting` exhaustively and refuses every non-`Galaxy` variant with
    `FeatureNotOnModel`, before any byte is sent.
  - The write flow follows call 1:
    1. Send the SET once and mark the reading `Pending`.
    2. Send one 0x61.
    3. `Confirmed` on the first extended status or matching update (the table in call 1) that
       equals the target.
    4. `NotConfirmed` (showing the reported value) on a report that differs, or after 5 s.
  - It is never re-sent, and there is one pending write at a time (`ControlChannelBusy` for
    others).
  - A 0x42 ACK changes no state: it is logged at trace level (id only) and ignored.

- [ ] **Step 1: Write failing tests.** The device side of each test is a scripted reply built
  from the Task 3 fixture payload with one byte changed. Provenance: the Pro indexes from
  `_parseExtendedStatusUpdate`, computed by hand.
  - `noise_control_confirmed_by_update_push`: from the fixture state (`Ambient`),
    `out fd 04 00 78 01 d1 91 dd`, the 0x61 request, then `in fd 04 00 77 01 ef 81 dd` →
    `Confirmed(NoiseReduction)`.
  - `ambient_level_confirmed_by_extended_status`: index 23 = 3 in the reply.
  - `touch_confirmed_by_0x92`: `out fd 05 00 92 03 01 2b 53 dd`, then `in` 0x92 `[03 01]`.
  - `old_value_in_reply_is_not_confirmed`: the reply still shows the old EQ → `NotConfirmed`,
    the EQ shows `Dynamic`, and exactly one 0x56 frame was sent.
  - `no_reply_is_not_confirmed_and_not_resent`: 5 s of silence → `NotConfirmed`, one SET and one
    0x61 sent.
  - `ack_alone_is_not_confirmation`: only `in fd 04 00 42 78 31 94 dd` arrives → `NotConfirmed`.
  - `field_not_in_revision_is_refused`: with the rev 4 short status from Task 3, `Sidetone(true)`
    is refused, and nothing is sent.
  - `all_off_cycle_is_refused`, `out_of_range_is_refused`, `second_write_while_pending_is_busy`.
  - `touch_side_from_stale_value_is_refused`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Galaxy writes confirmed by the device`.

### Task 9: CLI and docs

**Files:**
- Create: `crates/dc-cli/src/args_galaxy.rs` (`GalaxyChange` subcommands), `crates/dc-cli/src/render_galaxy.rs`
- Modify: `crates/dc-cli/src/args.rs` (one `#[command(flatten)]`-style line adding `GalaxyChange`
  to `Change`), `render.rs` (one branch in `status_lines` and `settings_lines` when
  `snapshot.galaxy` is `Some`), `select.rs` (`galaxy_settled`, one call), `main.rs` (one arm in
  `setting()`)
- Modify: `docs/devices.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- Subcommands of `dc set`. The names do not collide with Sony's:
  - `noise-control off|ambient|anc`
  - `ambient-level <0..=max>`, `anc-level <0..=max>`
  - `noise-cycle --left off,anc --right ambient,anc`
  - `detect-conversations on|off`, `conversation-timeout 5s|10s|15s`
  - `eq-preset off|bass-boost|soft|dynamic|clear|treble-boost`
  - `stereo-balance <0..=32>`
  - `touch-lock on|off`, `touch-hold [--left <action>] [--right <action>]`, with actions
    `voice-assistant|noise-control|volume|spotify|other`
  - `sidetone on|off`, `one-earbud-anc on|off`, `double-tap-volume on|off`
  - `ambient-custom on|off [--left n] [--right n] [--tone n]`
- Status labels, stable for `watch`:
  - `Wear`, `Noise control`, `Ambient level`, `Noise reduction level`, `Noise control cycle`
  - `Detect conversations`, `Conversation timeout`
  - `Equalizer`, `Stereo balance`
  - `Touch lock`, `Touch and hold`
  - `Sidetone`, `Noise control with one earbud`, `Double tap volume`, `Ambient customization`
- Battery and firmware keep their existing lines.
- Value copy:
  - Wear: `Left in ear, right in case`.
  - Unknown values: `unrecognised value 0xNN`.
  - Unsupported: the reason.
  - Not confirmed: the existing `Not confirmed: still on <value>`, exit 3.

- [ ] **Step 1: Write failing tests:**
  - `galaxy_status_shows_every_reading_with_freshness` (from the Task 7 fixture)
  - `set_noise_control_confirmed`
  - `set_refused_when_not_in_revision_exits_1`
  - `sony_status_output_unchanged` (the existing XM4 golden output, byte for byte)
  - `unported_model_status_says_not_ported`
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5: Docs.**
  - `devices.md`:
    - 13 rows, Buds Pro first, all 🟡 Untested. The other 12 rows note "detection only;
      readings not ported yet".
    - A Buds Pro hardware checklist, the Task 10 steps.
  - `upstream-sync.md`:
    - A `galaxyBuds` row in the brand modules table at `c7d169b`.
    - Deviation rows for calls 1, 3, 4, 5, 6, 8, 9 and 10.
    - FE's inconsistent cycle encoding (read path vs `noiseTouchAndHoldNewVersion` write path),
      and that `features.touchAndHold` is undefined upstream.
  - `m1-follow-ups.md`, a Galaxy group:
    - find/ring behind a sensitive-action confirmation
    - each unported layout (with its fixture)
    - advanced touch for pinch models
    - charging state for `chargingState` models
    - debug serial
    - Windows/macOS transport
  - Commit `dc-cli: Galaxy Buds settings; docs`.

### Task 10: hardware check on the Galaxy Buds Pro (owner)

The owner does this task, not an agent. Linux, with the Buds Pro paired.

- [ ] **Step 1: Confirmation path first** (call 1). Run
  `dc --trace-frames record <id> --out <scratch>/buds-pro.txt`, then `dc set <id> ambient-level 1`
  (as the XM4 check did). Note three things:
  - Does the Pro answer the second 0x61?
  - Does a 0x42 ACK arrive, and for which id?
  - Which update push arrives?

  If there is no second 0x61 reply, stop and file it. Settings without a push will show
  `NotConfirmed` until a new plan.
- [ ] **Step 2: Transport.** Does BlueZ connect the Profile1 client on the generic SPP UUID while
  the phone is also connected? What does a busy channel look like?
- [ ] **Step 3: Reads.**
  - `dc status` shows battery L/R/case, wear and every Galaxy line, each marked `read …`.
  - Take a bud out and see the wear line change `Live`.
  - Note whether firmware ever arrives (call 7).
- [ ] **Step 4: Writes.** Toggle each setting with `dc set`, see `Confirmed`, and check that the
  buds behave to match: ambient sound audible, touch lock stops taps, and so on.
- [ ] **Step 5: Privacy check** on the recording:
  - Grep for the buds' address in text form (`:` and `_`), and in binary in both byte orders.
  - Grep for the device name, both serial numbers (from the case label or the Galaxy Wearable
    app), and the phone's name.
  - Nothing is found, and `dc record` reports `unmasked 0`.
- [ ] **Step 6: Observed fixture.**
  - Commit the scrubbed recording as `crates/dc-api/tests/fixtures/buds_pro_observed.txt`, with
    `provenance: observed`, model, firmware, OS and date.
  - Add one replay test against it.
  - Mark the Buds Pro ✅ Verified (Linux) in `docs/devices.md`.
  - Commit `Observed Galaxy Buds Pro fixture; Buds Pro verified on Linux`.
