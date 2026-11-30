# Soundcore (Anker): Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises the two Soundcore models upstream lists. It shows battery (left, right,
case), firmware, noise control and its sub-modes, the equalizer, the touch gestures, the
noise-control cycle, eight on/off settings, auto power off, the volume limiter, LDAC,
multipoint and the connected hosts, and changes the reversible ones. Every value carries its
freshness. A change counts as applied only when the buds report the new value. The app lists a
Soundcore device with battery and link, and says its settings are not in the app yet (use `dc`),
as for Sony v2.

**Models covered:** Soundcore Liberty 4 NC (A3947) and Soundcore Liberty 5 Pro (A3956). These are
every upstream config (`soundcoreConfig.js:3-9`). Both share one state layout.

**Left out on purpose:**

| Upstream feature | Why it is left out |
| :--- | :--- |
| Volume limiter writes: on/off, dB cap, refresh rate (`Cmd.SET_LIMIT_HIGH_VOLUME` `20 82`, `SET_VOLUME_REFRESH_RATE` `20 81`, `soundcoreSocket.js:268-274`) | Turning the limiter off or raising its cap disables a safety feature (rule A4). `DeviceManager::set` has no `Confirmation` path today; only `forget` takes one (`confirm.rs`). The limiter is **read-only** here. Follow-up: a confirmed-setting path. |
| Host connect, disconnect and forget (`CmdDual.CONNECT/DISCONNECT/FORGET` `0b 82/81/83`, `:209-232`) | Forgetting a host is an unpair, a sensitive action, and disconnecting one disrupts another user's device. There is no encoder for them, and a test pins that. |
| LDAC on/off (`01 ff`) and multipoint on/off (`0b 84`) writes | Upstream's own copy says the buds reconnect when LDAC changes (`configureWindow.js:241-243`). Turning multipoint off drops the second host. A write confirmed across a reconnect is not designed yet. Both are **read-only**. |
| HearID writes (`equalizerForMode` `mode: 'hearid'`, `hearCustomBands`) | Each needs the hearing-test curve. HearID state is read and shown; switching to a preset or custom EQ turns it off, as upstream does. |
| The serial number (state body `[16..32]`, `serial: {offset: 16, length: 16}`) | Privacy. It is never decoded or stored, and `dc record` masks it. |
| Name-based pairing hints (`pattern` in each config) | They are only used in the Add-device flow, whose mock has no Soundcore art or tone (mock first). Recognition after pairing is by UUID, as upstream. |
| Saved custom EQ profiles (`eq-profiles`) | App-side storage, not a device feature. |
| Windows and macOS transports, app screens | Out of scope for every brand plan. |

**Architecture:** Soundcore follows the Galaxy path, with its own module at each layer.
- `dc-protocol::soundcore` is pure: the model table and detection, the frame codec (sum checksum,
  streaming decoder), the messages, the equalizer codec (exact integer DRC) and a `dc record`
  scrubber.
- `dc-transport` does not change. Soundcore opens `LinkProfile::Rfcomm` on the model's vendor
  UUID through the existing BlueZ Profile1 path.
- `dc-api` gets a Soundcore session (`session/soundcore*`), `Kind::Soundcore`,
  `SessionKind::Soundcore`, one snapshot field and one `Setting` variant. The public types live in
  a new module, `dc_api::soundcore`, not at the crate root, so they cannot collide with names
  other brands re-export.
- `dc-cli` gets `dc set <id> soundcore <setting>`. It is nested, not flattened like Galaxy, so it
  cannot collide with another brand's subcommand names.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest,
cargo-fuzz. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2: one module per family, `encode` plus a stateful `Decoder`, model tables as data,
  `Unknown` for unknown messages.
- §5.4: writes are sent once and confirmed.
- §6: tests.
- §8 M6: Soundcore is the fourth family.

Rules: `docs/engineering-rules.md`. Templates: `docs/superpowers/plans/2026-11-30-galaxy-buds.md` and
`docs/superpowers/plans/2026-11-30-sony-v2.md`.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Paths are under `src/lib/devices/soundcore/`
unless noted:
- `soundcoreConfig.js`: frames, commands, codecs, EQ presets, DRC.
- `soundcoreSocket.js`: framing, init sequence, timing, state offsets in use, setters.
- `soundcoreDevice.js`: detection, the setters called, the value mapping.
- `deviceConfigs/Liberty-4-NC.js`, `deviceConfigs/Liberty-5-Pro.js`: model tables.
- `src/preferences/devices/soundcore/configureWindow.js`: value ranges.
- `src/preferences/widgets/equalizerWidget.js`: the EQ step is 1 dB (`step = 1`, :16).
- `src/lib/devices/deviceUtils.js:7`: the SPP UUID.

Clone that commit into a scratch directory outside the repo before writing protocol code.

**Builds on:** `main` at `c9a8ba1`. Work on the branch `brand-soundcore`. Ten other brand branches
run at the same time.

## Shared files

Every file outside the Soundcore modules that this plan touches. Every edit is additive: a
variant, an arm, a field, a `mod` line or a table row.

| File | Edit | Task |
| :--- | :--- | :--- |
| `crates/dc-core/src/device.rs` | `Brand::Soundcore` | 1 |
| `crates/dc-app/src/view/device.rs` | `brand_label` arm `"Soundcore"` | 1 |
| `crates/dc-app/src/view/add.rs` | `art()` arm `Earbuds`; `tone()` arm `Neutral` | 1 |
| `crates/dc-cli/src/pair.rs` | `brand_label` arm | 1 |
| `crates/dc-protocol/src/lib.rs` | `pub mod soundcore;` | 2 |
| `fuzz/Cargo.toml` | one `[[bin]]` | 3 |
| `crates/dc-api/src/frames.rs` | `TapScrubber::Soundcore` and one branch in `open` | 6 |
| `crates/dc-api/src/manager.rs` | `Kind::Soundcore`, one `Kind::of` check, one arm in each `Kind` match | 7 |
| `crates/dc-api/src/manager/supervisor.rs` | `SessionKind::Soundcore`, one arm in each of 3 methods | 7, 8 |
| `crates/dc-api/src/snapshot.rs` | field `soundcore: Option<SoundcoreReadings>`, the `not_connected` line, one `make_stale` line, `Setting::Soundcore` | 7 |
| `crates/dc-api/src/lib.rs` | `pub mod soundcore;` (the public module) | 7 |
| `crates/dc-api/src/session/mod.rs` | `pub(crate) mod soundcore;` | 8 |
| `crates/dc-api/src/session/sony_v1/write.rs`, `crates/dc-api/src/session/galaxy/write.rs` | one `Setting::Soundcore(_) => FeatureNotOnModel` arm each | 7 |
| `crates/dc-api/src/testing.rs` | the fixture `model` header resolves a Soundcore model name to SPP + its vendor UUID | 7 |
| `crates/dc-cli/src/args.rs` | `Change::Soundcore(SoundcoreChange)` as a nested subcommand | 10 |
| `crates/dc-cli/src/main.rs` | two `mod` lines, one arm in `setting()`, one arm in the confirmed-value match | 10 |
| `crates/dc-cli/src/render.rs` | one branch to `render_soundcore::lines`, and `&& s.soundcore.is_none()` on the Sony-lines guard (:336) | 10 |
| `crates/dc-cli/src/select.rs` | `soundcore_settled`, one call | 10 |
| `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`, `docs/m1-follow-ups.md`, `CHANGELOG.md` | rows and one "Unreleased" entry | each task / 12 |

`crates/dc-protocol/src/model.rs` is **not** touched: `SPP_UUID` already exists, and the vendor
UUIDs live in `soundcore::models`.

**Execution order and dependencies:**
- Tasks 1, 2 and 3 depend on nothing and can run in parallel.
- Task 4 needs 2 and 3. Task 5 needs 3 and can run in parallel with 4.
- Task 6 needs 3 and 4.
- Task 7 needs 1, 2, 4 and 5.
- Task 8 needs 6 and 7. Task 9 needs 8.
- Task 10 needs 9. Task 11 needs 7 and can run in parallel with 8 to 10.
- Task 12 runs last.

## Calls made in this plan (owner to check)

1. **How a write is confirmed.** Upstream reads no acknowledgement for any SET.
   - We send the SET once. Then, after the 250 ms gap (call 3), we send one `GET_STATE`
     (`01 01`).
   - The write is `Confirmed` if, within 5 s, a state reports exactly the requested value. For
     sound-mode fields, a `06 01` push that reports it also counts.
   - A report that differs ends the write as `NotConfirmed`, and the reported value is shown. So
     does 5 s without a report. The SET is never re-sent.
   - A frame the device sends back for the SET's own command decodes as `Unknown` and settles
     nothing.
   - **Risk:** upstream sends `01 01` only at connect (`postConnectInitialization`, :40-47). The
     first hardware step checks whether the buds answer a second one. If they do not, every write
     without a `06 01` push stays `NotConfirmed`, and a later plan picks another confirmation.
2. **Battery.**
   - The levels are steps of 0 to 5 (`batteryMaxLevel: 5`, `caseBatteryMaxLevel: 5`). They are
     shown as `level × 20` %; upstream's `Math.round(level * 100 / max)` gives the same numbers.
   - A level of 0 is `Error(NotReported)`, as for Sony and Galaxy (rule A1). Upstream shows it as
     0%. A hardware step checks what a bud in its case reports.
   - A level above 5 is `Error(InvalidValue)`. Upstream clamps it to 100.
   - Bud charging comes from body `[4]` and `[5]`: 1 is charging, 0 is not, and anything else is
     `charging: None`.
   - The case's charging is always `None`. Upstream hard-codes `'discharging'` (:345), which is a
     guess.
3. **Timing is ported as data** (`soundcore::models::Timing`):
   - 100 ms after the link opens, before the first `GET_STATE`. Firmware 08.61 drops a request
     sent sooner (:41).
   - At least 250 ms between any two frames we send (`TX_INTERVAL_MS`, :17), in every flow:
     init, refresh and write.
   - Init after the first state: `GET_LDAC`, then `GET_DEVICES`. `GET_DEVICES` goes 100 ms after
     the LDAC reply, or 1500 ms after the state if no reply comes (:160-167, :123-125,
     :183-195).
   - A state that arrives later, such as a write's read-back, does **not** re-request LDAC and
     devices. Upstream re-asks on every state. Recorded as a deviation.
4. **The state layout has an exact length.**
   - A `01 01` body that is not 159 bytes (`stateBodyLength`) makes every state-derived reading
     `Unsupported { reason: "this firmware's status layout is not ported (N bytes, expected 159)" }`.
   - Upstream logs it and ignores it, so its readings never arrive. Silence would look like
     `NoReply`, which is false.
5. **Framing is hardened against garbage.**
   - A frame's length field is a u16. A frame longer than `MAX_FRAME_BYTES = 1024` is
     `TooLong`. The largest frame upstream builds is 103 bytes.
   - After a bad checksum or a bad length, decoding resyncs at the next `09` after the bad
     frame's start. Upstream drops `length` bytes. Both are recorded as deviations.
6. **The equalizer DRC uses exact integers.**
   - Upstream's `applyDrc` (:310-327) computes in f64. Headless crates ban floats (rule A8).
   - We scale the coefficients by 10^5 and use i64, with round-half-away-from-zero on the exact
     value.
   - On whole-dB inputs the two differ by 1 in a DRC byte on about 0.04% of vectors: exact .5
     ties, where f64 lands just below. This is the 1222 of 3,000,000 random vectors from the
     plan's check script.
   - All 22 presets and every vector cited below are byte-identical to upstream. The tie case
     has its own named test and a deviation row.
7. **Writes are refused before a byte is sent.** The value types are listed in Task 4. A write is
   refused when:
   - the value is out of range:
     - custom bands outside -6..=6 dB, whole dB only (`equalizerWidget.js` `step = 1`, `range: 6`)
     - an ANC level outside 1..=5 (`configureWindow.js:171`)
     - a noise cycle with fewer than two modes ("Select at least two modes", `configureWindow.js`
       cycle group)
     - an `Unknown` value
   - the bytes it must carry over are not `Live` or `Snapshot`:
     - the sound-mode block, for a sound-mode field
     - the gesture byte's in-case high nibble
     - the EQ block
     
     Upstream falls back to `?? 0` (:303) and resends whatever it last saw.
   - there is no EQ channel present (upstream sends nothing; we refuse with a reason)
   - the device reported a state layout that is not ported (call 4)
   - another write is pending
8. **Values upstream misreads are typed.**
   - A flag byte other than 0 or 1 is `Error(InvalidValue)`. Upstream reads anything but 1 as
     off.
   - An auto-power-off duration index outside the table is `Unknown { enabled, index }`.
     Upstream shows it as "Never".
   - An action nibble outside 0..=6 and not `0xF` is `GestureAction::Unknown(raw)`. Upstream
     calls it 'custom'.
   - A preset id that is not one of the 22 and not `0xFEFE` is `EqPreset::Unknown(raw)`.
   - A noise-control level nibble outside 0..=5 is `Error(InvalidValue)`. Upstream shows 0 as 1.
9. **Recognition is by UUID only**, as upstream `isSoundcore` (:43-54).
   - The device's UUIDs must hold both the SPP UUID and the model's vendor UUID:
     `0cf12d31-fac3-4553-bd80-d6832e7b` followed by the model code, lower-case
     (`vendorUuidForModel`, `soundcoreConfig.js:11-15`).
   - A vendor-prefix UUID with an unknown code is `NotRecognised`. Upstream's
     `?? SoundcoreConfiguration[0]` fallback (`soundcoreDevice.js:81-82`) is not ported.
   - The name is never used.
10. **Firmware.**
    - Two 5-byte ASCII strings: body `[6..11]` is the left bud (upstream `lFw`) and `[11..16]` the
      right (`rFw`). Trailing NULs and spaces are trimmed, as `_readStateString` does.
    - `soundcore.firmware` holds one `PartReading` per bud.
    - The generic `firmware` field reads `"<left>"` when the two strings are equal, and
      `"<left> / <right>"` when they differ.
    - An empty string is `NotReported`, and non-UTF-8 bytes are `InvalidValue`.
11. **Hosts.**
    - `06 01` is not involved. The `0b 01` pages are assembled (`total`, `index` from 1). The list
      is published only when the page with `index == total` arrives. A page whose index is not the
      next expected one discards the partial list, and the list stays at its previous reading. A
      partial list is never shown.
    - Each host keeps its name and connected flag. Its address is dropped at decode, as Sony's
      `PairedHost` does. Names are decoded with `String::from_utf8_lossy`, for display only.
    - `PairedHost` is not reused: it carries `playing`, which Soundcore never reports.
12. **The snapshot is dual-role**, as Galaxy call 11.
    - Battery, parts and firmware use the generic fields.
    - `soundcore` holds only Soundcore readings.
    - On a Soundcore device every Sony field is `Unsupported` ("not available on <model>"), and
      `galaxy` is `None`.
    - On every other device `soundcore` is `None`.

## Global Constraints

- Library crates: no `unwrap`, `expect`, `panic!`, indexing or `todo!`. `thiserror` errors, and
  every public item documented. No `f32` or `f64` anywhere in `dc-protocol` or `dc-api`, tests
  included. No `_ =>` arm over our enums. Open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- No new dependencies. `dc-transport` does not change. `dc-core` changes by the one `Brand`
  variant (Task 1).
- Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()`, never an
  address, a host name, a device name or a serial. No raw frames in logs unless `--trace-frames`.
- Every expected value in a test carries a provenance comment:
  - `// derived-upstream: <file>:<lines or function>, c7d169b` (frames below were produced by
    running upstream's own `soundcoreConfig.js` under node; see the appendix script)
  - `// derived-doc: <url>, <date>`
  - `// observed: …`
  
  Never our own output.
- Test addresses are `02:00:00:xx:xx:xx`. Test names are fictional: "Desk Laptop", "Pocket Phone",
  and the device "Trail Buds". The serial is the fictional `3947FICTION00001`.
- A write counts as applied only on device confirmation (call 1). It is never re-sent, and never
  built from a stale or unknown value (call 7).
- Ported files start with a header naming the upstream file(s), `c7d169b` and the upstream
  copyright line. Deviations go in `docs/upstream-sync.md`.
- Public interface changes to `dc-core`, `dc-protocol` and `dc-api` get a row in
  `docs/interface-requests.md` (rule C8), in the task that makes them.
- Gates before every commit:
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo nextest run --workspace`
  - `cargo deny check`
  - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`
- New behaviour starts with a failing test, committed before the code that makes it pass. Never
  delete, ignore or loosen a test.
- Commits are signed off (`git commit -s`) as DevanshChoubey, with no co-author trailer.

## Review Focus

1. **A write built from stale bytes.** After a drop and reconnect, the gesture high nibble, the
   sound-mode block and the EQ block are `Stale` or `NotReadYet`. A write is refused, and nothing
   is sent. Owner: Task 9 `write_from_stale_block_is_refused`.
2. **A second `GET_STATE` that is never answered**, or answered with the old value. The write is
   `NotConfirmed`, shows the old value, and exactly one SET was sent. Owner: Task 9
   `old_value_in_readback_is_not_confirmed`, `no_readback_is_not_confirmed_and_not_resent`.
3. **Two frames we send less than 250 ms apart** (init, refresh, write then read-back). Owner:
   Task 8 `sends_are_250ms_apart`, Task 9 `readback_waits_250ms`.
4. **A recording that contains the serial, a host address or a host name.** The scrubbed output
   contains none of them, and every frame's checksum is valid. Owner: Task 6
   `serial_hosts_and_unknown_bodies_are_masked`.
5. **EQ bytes that differ from upstream's.** Presets and the cited vectors are byte-identical.
   Only the documented tie differs. Owner: Task 5 `presets_match_upstream_bytes`,
   `drc_tie_rounds_exactly`.
6. **No sensitive encoder exists.** There is no request for host forget, connect or disconnect,
   or for the volume limiter. Owner: Task 4 `no_sensitive_request_exists`.

---

### Task 1: `Brand::Soundcore`

Depends on nothing. It is one small, early change so other branches can rebase on it.

**Files:**
- Modify: `crates/dc-core/src/device.rs` (one variant)
- Modify: `crates/dc-app/src/view/device.rs` (`brand_label`), `crates/dc-app/src/view/add.rs`
  (`art`, `tone`), `crates/dc-cli/src/pair.rs` (`brand_label`). One arm each.
- Test: unit tests next to each arm

**Interfaces:**
- `Brand::Soundcore`, documented "Soundcore (Anker)".
- `brand_label(Brand::Soundcore) == "Soundcore"` in both front ends. Model names are stored without
  the brand ("Liberty 4 NC"), so the hero reads "Soundcore Liberty 4 NC", upstream's `name`.
- `art()` gives `ArtKind::Earbuds`. `tone()` gives `ToneKind::Neutral`: the mock has no Soundcore
  tone, and nothing produces a Soundcore hint yet ("Left out").

- [ ] **Step 1: Write failing tests:**
  - `soundcore_brand_label` in both `device.rs` and `pair.rs`.
  - `soundcore_hint_is_neutral_earbuds` in `add.rs`, built on a hand-made `Hint`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates. Add the
  `docs/interface-requests.md` row (`dc-core`, `Brand::Soundcore`).
- [ ] **Step 5:** Commit `dc-core: Brand::Soundcore`.

### Task 2: Soundcore model table and detection

Depends on nothing.

**Files:**
- Create: `crates/dc-protocol/src/soundcore/mod.rs`, `crates/dc-protocol/src/soundcore/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod soundcore;`)
- Test: `models.rs` tests

**Interfaces:**
- `pub const VENDOR_UUID_PREFIX: [u8; 14]`: the bytes of `0cf12d31-fac3-4553-bd80-d6832e7b`
  (`soundcoreConfig.js:11`).
- `pub fn vendor_uuid(code: [u8; 2]) -> Uuid128` and `pub fn is_vendor_uuid(u: &Uuid128) -> bool`.
  The second is the prefix test the scrubber uses in Task 6.
- `pub enum SoundcoreModelId { Liberty4Nc, Liberty5Pro }`.
- `pub enum Flag { SoundLeakCompensation, GamingMode, TouchTone, SurroundSound, AutoPlayPause, WearingTone, TouchLock, LowBatteryPrompt }`.
- `pub struct FlagSlot { pub flag: Flag, pub offset: usize, pub command: [u8; 2] }`.
- `pub struct StateLayout`, all `usize` offsets into the `01 01` body:
  - `body_len` 159
  - `battery` 2, `case_battery` 139, `sound_modes` 126
  - `firmware_left` (6, 5), `firmware_right` (11, 5), `serial` (16, 16): kept only for the
    scrubber
  - `dual_enabled` 147
  - `flags: [FlagSlot; 8]`
  - `auto_power_off` 154, `limit_volume` 149
  - `buttons` 109, `ambient_cycle` 125, `equalizer` 37
- `pub struct Timing { pub connect_delay_ms: 100, pub tx_gap_ms: 250, pub devices_after_ldac_ms: 100, pub devices_without_ldac_ms: 1500, pub reply_wait_ms: 5000 }`.
  These come from call 3. `reply_wait_ms` is ours, the same wait Sony and Galaxy use.
- `pub struct SoundcoreModel`:
  - `id`, `name: &'static str` ("Liberty 4 NC"), `upstream_name` ("Soundcore Liberty 4 NC")
  - `code: [u8; 2]` (`[0x39, 0x47]`)
  - `battery_max: 5`, `case_battery_max: 5`
  - `layout: StateLayout`
  - `auto_power_off_minutes: [u16; 4]` (`[10, 20, 30, 60]`)
  - `eq_bands: 8`, `eq_range_db: 6`
  - `ldac: bool`, `dual_connection: bool`
  - `button_order: [Button; 8]`: single-L, single-R, double-L, double-R, long-L, long-R,
    triple-L, triple-R (config `buttons.order`)
- `pub static SOUNDCORE_MODELS: [SoundcoreModel; 2]`, with the Liberty 4 NC first.
- `pub struct SoundcoreMatch { pub model: &'static SoundcoreModel, pub profile: Uuid128 }`.
- `pub fn match_soundcore(facts: &DeviceFacts<'_>) -> Option<SoundcoreMatch>`. It follows call 9,
  and `profile` is the vendor UUID.

- [ ] **Step 1: Write failing tests**, each with
  `// derived-upstream: deviceConfigs/Liberty-4-NC.js (or Liberty-5-Pro.js), c7d169b`:
  - `liberty_4_nc_entry_is_translated`: every offset, the flag table, the eight command pairs
    (`10 86`, `10 85`, `01 83`, `02 86`, `01 81`, `01 8c`, `04 86`, `10 82`) with offsets 141,
    143, 144, 148, 152, 153, 156 and 157, the durations, the button order and the timing.
  - `liberty_5_pro_entry_is_translated`: the same, with code `3956`.
  - `vendor_uuids`: Liberty 4 NC is `0cf12d31-fac3-4553-bd80-d6832e7b3947`, and Liberty 5 Pro is
    `…3956`.
  - `spp_and_vendor_uuid_match`: SPP plus the 3947 UUID gives Liberty 4 NC with profile
    `…3947`.
  - `vendor_uuid_without_spp_is_none`: upstream's comment says some Soundcore models have no
    serial port (:51).
  - `unknown_model_code_is_none`: SPP plus `…d6832e7b3951`.
  - `name_alone_is_none`: the name "Soundcore Liberty 4 NC" with only SPP.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; gates. Add the interface-requests row for `dc-protocol::soundcore::models`.
- [ ] **Step 5:** Commit `dc-protocol: Soundcore model table and detection`.

### Task 3: Soundcore frame codec

Depends on nothing.

**Files:**
- Create: `crates/dc-protocol/src/soundcore/frame.rs`
- Create: `fuzz/fuzz_targets/soundcore_frame.rs`, plus a `[[bin]]` in `fuzz/Cargo.toml`
- Test: `frame.rs` tests and proptests

**Interfaces:**
- `pub enum Direction { HostToDevice, DeviceToHost }`. The headers are `08 ee 00 00 00` and
  `09 ff 00 00 01` (`soundcoreConfig.js:17-19`).
- `pub struct Frame { pub command: u16, pub body: Vec<u8> }`. `command` is `frame[5] << 8 | frame[6]`
  (`soundcoreSocket.js:113`).
- `pub fn checksum(bytes: &[u8]) -> u8`: the sum mod 256 (:73-75).
- `pub fn encode(dir: Direction, frame: &Frame) -> Result<Vec<u8>, FrameError>`: header,
  command, `u16` little-endian total length (`9 + body + 1`), body, checksum (:77-86).
- `pub fn frame_len(dir: Direction, buf: &[u8]) -> Result<Option<usize>, FrameError>` and
  `pub fn decode_frame(dir: Direction, raw: &[u8]) -> Result<Frame, FrameError>`, for the
  scrubber.
- `pub struct Decoder`, with `Decoder::new(Direction)`, `push(&mut self, &[u8]) -> Vec<Result<Frame, FrameError>>`
  and `skipped()`, the same shape as `galaxy::frame::Decoder`.
- `pub enum FrameError { BadChecksum { command: u16 }, BadHeader, TooShort { len: usize }, TooLong { len: usize }, BodyTooLong }`.
- `pub const MAX_FRAME_BYTES: usize = 1024` (call 5).
- Decoder rules, following :81-118 with the call 5 changes:
  - Bytes before a `09` (or an `08`, for `HostToDevice`) are skipped and counted.
  - A header mismatch skips one byte.
  - A length below 10 is `TooShort`, and a length above the cap is `TooLong`. Each resyncs.
  - A bad checksum is `BadChecksum`, and decoding resyncs at the next start byte after the bad
    frame's start.
  - The decoder never panics.

- [ ] **Step 1: Write failing tests.** Expected bytes are
  `// derived-upstream: soundcoreConfig.js buildPacket/checksum :73-86, c7d169b, produced by upstream's buildPacket under node (appendix script)`:
  - `encodes_reference_frames`:

    | Frame | Bytes |
    | --- | --- |
    | `GET_STATE` `01 01` | `08 ee 00 00 00 01 01 0a 00 02` |
    | `GET_LDAC` `01 7f` | `08 ee 00 00 00 01 7f 0a 00 80` |
    | `GET_DEVICES` `0b 01` | `08 ee 00 00 00 0b 01 0a 00 0c` |
    | auto power off 60 min `01 86 [01 03]` | `08 ee 00 00 00 01 86 0c 00 01 03 8d` |

  - `decodes_ldac_reply`: `09 ff 00 00 01 01 7f 0b 00 00 94` gives command `0x017f` and body `[00]`.
  - `decodes_state_frame`: the 169-byte state frame from Task 4 gives command `0x0101` and a
    159-byte body.
  - `bad_checksum_is_an_error_then_resyncs`: the LDAC reply with its last byte `95`, followed by
    the LDAC reply. The result is `BadChecksum { command: 0x017f }`, then the frame.
  - `length_below_header_is_too_short`: `09 ff 00 00 01 01 7f 05 00 …`.
  - `length_over_cap_is_too_long`: length `01 04`, which is 1025.
  - `split_across_pushes`: the state frame, one byte at a time, gives one frame.
  - `garbage_before_header_is_skipped`: `00 09 09 ff` and then a frame. The second `09` starts the
    frame.
  - proptest `round_trip`: any command and any body up to `MAX_FRAME_BYTES - 10`, in either
    direction.
  - proptest `never_panics`: arbitrary bytes.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; gates. Run `cargo +nightly fuzz build soundcore_frame`, then the target for
  60 s with no crash.
- [ ] **Step 5:** Commit `dc-protocol: Soundcore frame codec and fuzz target`.

### Task 4: Soundcore messages (state, sound modes, hosts, LDAC, settings)

Depends on Tasks 2 and 3.

**Files:**
- Create: `crates/dc-protocol/src/soundcore/messages.rs`. If it passes 800 lines, split it into
  `messages/{state,requests}.rs`.
- Test: `messages.rs` tests

**Interfaces:**
- Value types, re-exported through `dc_api::soundcore` in Task 7:
  - `pub enum AmbientMode { NoiseCancelling, Transparency, Normal, Unknown(u8) }`: 0, 1, 2
    (:49-53).
  - `pub enum NcMode { Manual, Adaptive, Transportation, Unknown(u8) }`: 0, 1, 2 (:55-59).
  - `pub enum TransparencyMode { Fully, Vocal, Unknown(u8) }`: 0, 1.
  - `pub enum TransportMode { Plane, Train, Bus, Car, Unknown(u8) }`: 0 to 3.
  - `pub struct SoundModes`:
    - `ambient`
    - `manual_level: u8`, the high nibble of `[1]`
    - `adaptive_level: u8`, the low nibble of `[1]`
    - `transparency`, `nc_mode`
    - `wind_noise: bool`, `environment_detection: bool`
    - `transport`
    - `raw: [u8; 7]`, kept so a write carries back every byte as reported (:88-113)
  - `pub enum Press { Single, Double, Long, Triple }`, wire 2, 0, 1, 5 (`ButtonId`, :145-150).
  - `pub enum Side { Left, Right }`, wire 0, 1 (`ButtonSide`, :152-155).
  - `pub struct Button { pub press: Press, pub side: Side }`.
  - `pub enum GestureAction { VolumeUp, VolumeDown, Previous, Next, NoiseControl, VoiceAssistant, PlayPause, NoAction, Unknown(u8) }`.
    Wire 0 to 6, with `0xF` meaning `NoAction` (:157-173).
  - `pub struct Gesture { pub action: GestureAction, pub raw: u8 }`. `raw` keeps the in-case
    high nibble.
  - `pub struct CycleSet { pub noise_cancelling: bool, pub transparency: bool, pub normal: bool }`.
    Low-nibble bits 0, 1 and 2 (`soundcoreDevice.js:520-530`, `soundcoreSocket.js:308-310`).
  - `pub enum SoundcoreAutoPowerOff { Off, Minutes(u16), Unknown { enabled: u8, index: u8 } }`.
  - `pub enum RefreshRate { RealTime, Seconds10, Minute1, Unknown(u8) }`: 0, 1, 2
    (`configureWindow.js:199-201`).
  - `pub struct VolumeLimit { pub enabled: bool, pub db: u8, pub refresh: RefreshRate }`.
    Read-only.
  - `pub struct SoundcoreHost { pub name: String, pub connected: bool }`. `Debug` redacts the name.
- `pub struct State`, decoded from a 159-byte body with the model's `StateLayout`:
  - `left`, `right`, `case`: raw levels
  - `left_charging`, `right_charging`: raw bytes
  - `firmware_left`, `firmware_right`: `Result<String, FieldError>`
  - `dual_enabled: u8`
  - `flags: [(Flag, u8); 8]`
  - `auto_power_off: SoundcoreAutoPowerOff`
  - `volume_limit: (u8, u8, u8)`
  - `gestures: [(Button, Gesture); 8]`
  - `cycle: u8`
  - `sound_modes: SoundModes`
  - `equalizer: EqBlock` (Task 5)
  
  The serial bytes are never read. Mapping raw values to readings happens in `dc-api` (Task 8),
  following calls 2, 8 and 10.
- `pub enum Message`:
  - `State(State)` (`01 01`)
  - `StateLayoutNotPorted { len: usize }` (call 4)
  - `Ldac(u8)` (`01 7f`, at least 1 byte)
  - `SoundModes(SoundModes)` (`06 01`, at least 7 bytes, :128-129)
  - `HostsPage { total: u8, index: u8, hosts: Vec<SoundcoreHost> }` (`0b 01`, the layout at
    :115-138; addresses dropped, call 11)
  - `Unknown { command: u16, len: usize }`
- `pub fn decode(frame: &Frame, model: &SoundcoreModel) -> Result<Message, MessageError>`.
- `pub enum Request`, with `fn frame(&self, model: &SoundcoreModel) -> Result<Frame, MessageError>`:
  - `GetState` (`01 01`), `GetLdac` (`01 7f`), `GetHosts` (`0b 01`)
  - `SetSoundModes(SoundModes)` (`06 81`, the 7 bytes of `encodeSoundModes`)
  - `SetFlag(Flag, bool)` (the model's command, `[0|1]`)
  - `SetAutoPowerOff(SoundcoreAutoPowerOff)` (`01 86`: `[1, index]`, or `[0, 0]` for `Off`)
  - `SetGesture { button: Button, action: GestureAction, current_raw: u8 }` (`04 81`
    `[side, press, (current_raw & 0xF0) | id]`, :291-306)
  - `SetCycle(CycleSet)` (`06 82`, `[mask << 4 | mask]`)
  - `SetEqualizer(EqBlock)` (`03 87`, Task 5 `encode_set`)
- Validation inside `Request::frame`:
  - `Unknown` values give `MessageError::Unknown`.
  - A manual level outside 1..=5 gives `OutOfRange`.
  - A cycle with fewer than two modes gives `OutOfRange` (call 7).
  - A duration not in the table gives `NotOnModel`.
  - `SetEqualizer` errors come from Task 5.

- [ ] **Step 1: Write failing tests.** The fixture state is a fictional body built in the appendix
  script and checked with upstream's own decoders
  (`// derived-upstream: soundcoreSocket.js _handleState :133-171, deviceConfigs/Liberty-4-NC.js, c7d169b; values fictional; frame from upstream buildPacket rules under node`):

  ```
  09 ff 00 00 01 01 01 a9 00 00 00 04 03 00 01 30 38 2e 36 31 30 38 2e 36 30 33 39 34 37 46 49 43 54 49 4f 4e 30 30 30 30 31 00 00 00 00 00 02 00 a0 96 82 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 01 06 01 06 01 03 01 02 01 04 01 04 01 0f 01 f5 33 00 32 00 01 00 01 00 00 00 00 00 00 00 05 00 01 00 00 01 00 00 01 00 00 5a 00 01 00 01 02 00 01 00 d4
  ```

  - `liberty_state_decodes`:
    - battery: left 4, right 3, case 5; charging left 0, right 1
    - firmware: left `"08.61"`, right `"08.60"`
    - `dual_enabled` 1
    - flags on: sound leak compensation, touch tone, auto play/pause, low battery prompt; the other
      four off
    - auto power off `Minutes(30)`
    - volume limit `(0, 90, 0)`
    - gestures:
      - single L and single R: `PlayPause` (raw `06`)
      - double L `Next`, double R `Previous`
      - long L and long R: `NoiseControl`
      - triple L `NoAction` (raw `0f`)
      - triple R `VoiceAssistant` (raw `f5`)
    - cycle `0x33`, so the low nibble is noise cancelling and transparency
    - sound modes: `NoiseCancelling`, manual level 3, adaptive level 2, `Fully`, `Adaptive`, wind
      off, environment detection on, `Plane`. This matches upstream `decodeSoundModes`:
      `{"ambient":0,"manualNcLevel":3,"adaptiveNcLevel":2,"transparencyMode":0,"ncMode":1,"windNoise":false,"environmentDetection":true,"transportMode":0}`.
  - `state_of_other_length_is_layout_not_ported`: the same frame re-encoded with a 158-byte body
    gives `StateLayoutNotPorted { len: 158 }`.
  - `sound_modes_push_decodes`: `09 ff 00 00 01 06 01 11 00 01 32 01 01 00 01 00 57` gives
    `Transparency`, `Vocal`, `Adaptive`.
  - `hosts_page_decodes`:
    `09 ff 00 00 01 0b 01 35 00 01 01 13 01 02 00 00 00 00 0a 44 65 73 6b 20 4c 61 70 74 6f 70 16 00 02 00 00 00 00 0b 50 6f 63 6b 65 74 20 50 68 6f 6e 65 00 00 26`
    gives total 1, index 1, then "Desk Laptop" connected and "Pocket Phone" not connected.
    Upstream `decodeDualDevices` gives the same names and flags. The decoded value holds no
    address.
  - `host_entry_shorter_than_8_ends_the_page`: as upstream's `length < 8` break.
  - `out_of_set_values_are_unknown`: ambient 3 gives `Unknown(3)`, nc mode 7 gives `Unknown(7)`,
    an action nibble `09` gives `Unknown(9)`, and a duration index 4 gives
    `Unknown { enabled: 1, index: 4 }`.
  - `encodes_settings` (`// derived-upstream: …, produced by upstream buildPacket/encodeSoundModes under node`):

    | Request | Bytes |
    | --- | --- |
    | sound modes, fixture with ambient `Transparency` | `08 ee 00 00 00 06 81 11 00 01 32 00 01 00 01 00 c3` |
    | sound modes, fixture with ambient `Normal` | `08 ee 00 00 00 06 81 11 00 02 32 00 01 00 01 00 c4` |
    | sound modes, fixture with `Manual` level 5 | `08 ee 00 00 00 06 81 11 00 00 52 00 00 00 01 00 e1` |
    | sound modes, fixture with wind on | `08 ee 00 00 00 06 81 11 00 00 32 00 01 01 01 00 c3` |
    | sound modes, fixture with `Transportation`, `Car` | `08 ee 00 00 00 06 81 11 00 00 32 00 02 00 01 03 c6` |
    | flag sound leak compensation on | `08 ee 00 00 00 10 86 0b 00 01 98` |
    | flag gaming mode off | `08 ee 00 00 00 10 85 0b 00 00 96` |
    | flag touch tone on | `08 ee 00 00 00 01 83 0b 00 01 86` |
    | flag surround off | `08 ee 00 00 00 02 86 0b 00 00 89` |
    | flag auto play/pause off | `08 ee 00 00 00 01 81 0b 00 00 83` |
    | flag wearing tone on | `08 ee 00 00 00 01 8c 0b 00 01 8f` |
    | flag touch lock on | `08 ee 00 00 00 04 86 0b 00 01 8c` |
    | flag low battery prompt off | `08 ee 00 00 00 10 82 0b 00 00 93` |
    | auto power off 10 min | `08 ee 00 00 00 01 86 0c 00 01 00 8a` |
    | auto power off `Off` | `08 ee 00 00 00 01 86 0c 00 00 00 89` |
    | gesture single L → `Next` (current `06`) | `08 ee 00 00 00 04 81 0d 00 00 02 03 8d` |
    | gesture triple R → `PlayPause` (current `f5`) | `08 ee 00 00 00 04 81 0d 00 01 05 f6 84` |
    | gesture double R → `NoAction` (current `02`) | `08 ee 00 00 00 04 81 0d 00 01 00 0f 98` |
    | gesture long L → `VoiceAssistant` (current `04`) | `08 ee 00 00 00 04 81 0d 00 00 01 05 8e` |
    | cycle {noise cancelling, normal} | `08 ee 00 00 00 06 82 0b 00 55 de` |
    | cycle {all three} | `08 ee 00 00 00 06 82 0b 00 77 00` |

  - `ranges_are_checked`: manual level 0 and 6, a one-mode cycle, `Minutes(45)`, and
    `GestureAction::Unknown(9)` are each refused.
  - `no_sensitive_request_exists`: the test lists every `Request` variant in an exhaustive match.
    No frame's command is `0b 81`, `0b 82`, `0b 83`, `0b 84`, `01 ff`, `20 81` or `20 82`.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; gates. Add the interface-requests row for `soundcore::messages`.
- [ ] **Step 5:** Commit `dc-protocol: Soundcore messages`.

### Task 5: Soundcore equalizer codec (exact DRC)

Depends on Task 3. It can run in parallel with Task 4. Task 4's `State` holds an `EqBlock`: land
this task first, or have Task 4 depend on the type only.

**Files:**
- Create: `crates/dc-protocol/src/soundcore/eq.rs`
- Test: `eq.rs` tests and proptests

**Interfaces:**
- `pub enum EqPreset`: `SoundcoreSignature` = 0, `Acoustic` = 1, and so on through
  `TrebleReducer` = 21, in upstream's order (`EqPresets`, :194-217), plus `Unknown(u16)`.
  `pub fn bands_tenths(self) -> Option<[i16; 8]>` gives upstream's band table.
- `pub enum HearIdKind { Initial, Custom, Genre, Unknown(u8) }`: 0, 1, 2 (:180-190).
- `pub struct EqBlock`: the 71-byte layout of `decodeEqualizer` (:226-251). It keeps every byte
  for write-back:
  - `preset_id: u16`
  - `eq: [Option<[u8; 10]>; 2]`, where `0xFF` in the first byte means absent
  - `unknown1: u8`, `hear_enabled: bool`
  - `hear_curve: [Option<[u8; 10]>; 2]`
  - `time: [u8; 4]`, `hear_type: u8`
  - `custom_curve: [Option<[u8; 10]>; 2]`
  - `music: u8`
- `pub enum EqState { Preset(EqPreset), Custom([i16; 8]), HearId { kind: HearIdKind, genre: u8 } }`.
  `Custom` holds tenths of dB from the first present channel (`equalizerInfo`,
  `equalizerMode`, :253-272). `EqBlock::state(&self) -> Result<EqState, EqError>` gives
  `NoChannel` when no channel is present.
- `pub enum EqChange { Preset(EqPreset), Custom([i8; 8]) }`. `Custom` is whole dB.
- `pub fn apply(block: &EqBlock, change: EqChange) -> Result<EqBlock, EqError>`. It follows
  `equalizerForMode` (:367-404):
  - The two bands past the eighth stay as reported.
  - HearID is turned off.
  - `Custom` sets preset `0xFEFE`.
  - Refused:
    - `Unknown` presets (`EqError::Unknown`). Upstream falls back to preset 0.
    - bands outside -6..=6 (`OutOfRange`)
    - no channel present (`NoChannel`)
- `pub fn encode_set(block: &EqBlock) -> Vec<u8>`: the 93-byte body of `encodeEqualizer`
  (:333-365), including the shared-channel fill and the DRC copy of the active curve.
- `fn drc(tenths: [i16; 8]) -> [i16; 8]`: exact integer `applyDrc` (call 6).
  - The coefficients are scaled by 10^5:
    `[[126000,-60350,17700,-4940,3450,-1970,750,-217], [-60350,164350,0,20400,-6800,4500,-2350,750], [17700,-68850,164350,-68850,20800,-7000,4500,-1970], [-4940,20400,0,164350,-69700,20800,-6800,3450], [3450,-6800,20800,-69700,164350,0,20400,-4940], [-1970,4500,-7000,20800,-68850,164350,-68850,17700], [750,-2350,4500,-6800,20400,0,173850,-60350], [-217,750,-1970,3450,-4940,17700,-60350,150000]]`.
    The products are worked out exactly: `0.71×0.85 = 0.6035`, `1.73×0.95 = 1.6435`,
    `0.81×0.85 = 0.6885`, `0.82×0.85 = 0.697`, `1.83×0.95 = 1.7385`.
  - The `lows` and `highs` substitutions use `-68850`: bands 1 and 3 at input 2, bands 4 and 6 at
    input 5.
  - `S = Σ tenths[i] × C[i]` in i64 is `acc × 10^6`. The output is
    `sign(S) × ((|S| + 500_000) / 1_000_000)`.
- `pub enum EqError { NoChannel, OutOfRange, Unknown }`.

- [ ] **Step 1: Write failing tests.** Provenance:
  `// derived-upstream: soundcoreConfig.js equalizerForMode/encodeEqualizer/applyDrc :283-404, c7d169b, produced by upstream's functions under node from the Task 4 fixture block (appendix script)`.
  - `fixture_block_decodes`: preset id 2, which is `Preset(BassBooster)`. Channel 0 is
    `a0 96 82 78 78 78 78 78 78 00`, channel 1 is absent, HearID is off, and the custom curve is
    absent.
  - `presets_match_upstream_bytes`: every one of the 22 presets applied to the fixture block.
    Two are written out, and the other 20 are checked against a table generated by the same
    script:

    | Change | Frame |
    | --- | --- |
    | `Preset(Acoustic)` | `08 ee 00 00 00 03 87 67 00 01 00 00 00 a0 82 8c 8c a0 a0 a0 8c 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 7d 76 7b 78 7c 7a 7c 79 78 00 7d 76 7b 78 7c 7a 7c 79 78 00 00 66` |
    | `Preset(SoundcoreSignature)` | `08 ee 00 00 00 03 87 67 00 00 00 00 00 78 78 78 78 78 78 78 78 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 78 78 78 78 78 78 78 78 78 00 78 78 78 78 78 78 78 78 78 00 00 5d` |

  - `custom_matches_upstream_bytes`: `Custom([3, 2, 1, 0, -1, -2, -3, 6])` →
    `08 ee 00 00 00 03 87 67 00 fe fe 00 00 96 8c 82 78 6e 64 5a b4 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 7b 79 78 78 77 78 70 82 78 00 7b 79 78 78 77 78 70 82 78 00 00 9f`.
    The script's float-vs-exact check shows no tie for this vector.
  - `drc_tie_rounds_exactly`: `Custom([-5, -2, 3, 4, -4, -3, -4, -4])`. Band 5's exact sum is
    0.5, which rounds to 1. Upstream's f64 gives 0.4999…, which rounds to 0. Provenance:
    `// derived-upstream: applyDrc :310-327, worked by hand: -5×-0.0197 + -2×0.045 + 3×-0.07 + 4×0.208 + -4×-0.6885 + -3×1.6435 + -4×-0.6885 + -4×0.177 = 0.5 exactly; deviation recorded in docs/upstream-sync.md`.
    - Expected (exact): `… 73 77 7a 7f 71 79 75 74 78 00 73 77 7a 7f 71 79 75 74 78 00 00 af`.
    - Upstream: `… 71 78 … 00 ad`.
    - The full frame is in the appendix.
  - `unknown_preset_is_refused`, `band_7_db_is_refused`, `no_channel_is_refused`.
  - `trailing_bands_are_kept`: bands 9 and 10 (`78 00`) survive a `Custom` change.
  - proptest `drc_is_linear_and_bounded`: for whole-dB inputs in -6..=6, each output is within
    ±13 tenths of `Σ |C|·|t| / 10^6`, and `drc([0; 8]) == [0; 8]`. This is a sanity bound, not an
    expected value.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header and the credit
  upstream gives for the DRC ("Ported from OpenSCQ30 (Kyle Scheuing)", :308).
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Soundcore equalizer codec with exact DRC`.

### Task 6: Soundcore scrubber and `dc record`

Depends on Tasks 3 and 4.

**Files:**
- Create: `crates/dc-protocol/src/soundcore/scrub.rs`
- Modify: `crates/dc-api/src/frames.rs`: add `TapScrubber::Soundcore(SoundcoreScrubber)` and one
  branch in `Tap::open`. The branch fires when `soundcore::models::is_vendor_uuid(&service)`, and
  comes before the Sony checks. The service UUID identifies the family here, so `paired()` does
  not change.
- Test: `scrub.rs` tests, and one new test in `crates/dc-api/tests/frames.rs`

**Interfaces:**
- `pub struct SoundcoreScrubber`, with `new(rules: ScrubRules)`, `push(&mut self, &[u8]) -> Scrubbed`
  and `finish`. It reuses Sony's `ScrubRules`, `Scrubbed` and the `pub(crate)` hit and placeholder
  helpers, as `GalaxyScrubber` does.
- Both directions are framed. The scrubber tracks the direction from the start byte: `08` for out,
  `09` for in.
- Masking rewrites body bytes in place and then only the checksum:
  - `01 01` from the device: body `[16..32]` (the layout's `serial`) becomes `0x2A`. Pattern
    masking applies to the rest.
  - `0b 01`: each host entry's 6 address bytes become `02 00 00 00 00 0N`, where N is the
    entry's 1-based index. Its name bytes become `Host N`, padded with `0x00` or cut to the
    entry's length. Entry lengths and the frame length never change.
  - An unknown command's body becomes zeros. Its command and length are kept.
  - Every known command a Task 4 `Request` sends, and `01 7f` and `06 01`, pass with pattern
    masking.
  - Every masked frame counts once in `masked`. Bytes outside frames, bad frames and a partial
    tail pass unchanged and count in `unmasked`.

- [ ] **Step 1: Write failing tests**
  (`// derived-upstream: layouts from soundcoreConfig.js decodeDualDevices :115-138 and the config serial offset, c7d169b; checksums by the appendix script`):
  - `serial_hosts_and_unknown_bodies_are_masked`: the Task 4 state frame, the hosts frame, and a
    `09 ff 00 00 01 0a 0a 0d 00 01 02 03 …` unknown frame. The output contains no
    `3947FICTION00001`, no `Desk Laptop` or `Pocket Phone`, and no `02 00 00 00 00 0a` or `0b`.
    Every output frame decodes with a valid checksum, and `masked == 3`.
  - `known_frames_pass_byte_for_byte`: the LDAC reply, the sound-modes push and every Task 4
    request frame come out unchanged, with `masked == 0`.
  - `address_in_both_orders_is_masked`: the device address `02:00:00:00:00:07`, placed in a state
    body outside the serial in both byte orders, does not survive.
  - `split_frame_is_masked_once_complete`, `bad_checksum_frame_is_counted_unmasked`.
  - In `dc-api/tests/frames.rs`: `soundcore_link_uses_the_soundcore_scrubber`. A link opened on
    `…3947` has its serial masked in the recording.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the upstream file header.
- [ ] **Step 4:** PASS; the existing Sony and Galaxy scrub tests pass unchanged; gates.
- [ ] **Step 5:** Commit `dc-protocol, dc-api: scrub Soundcore frames in dc record`.

### Task 7: dc-api Soundcore wiring and snapshot

Depends on Tasks 1, 2, 4 and 5.

**Files:**
- Modify: `crates/dc-api/src/manager.rs`. Additive:
  - `Kind::Soundcore(&'static SoundcoreModel, Uuid128)`.
  - `Kind::of` tries `match_soundcore` right after Galaxy, before Sony.
  - One arm in `unreadable` and one in `snapshot`: brand `Soundcore`, class `Earbuds`,
    parts `[Left, Right, Case]`, and `settings = SettingsSupport::CliOnly`.
- Modify: `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Soundcore { model, profile }`
  with one arm in each of `profile`, `run` and `unreadable`. `run` calls a stub that Task 8
  replaces; the stub returns `SessionEnd` at once and is not reachable from a front end before
  then.
- Modify: `crates/dc-api/src/snapshot.rs`. Additive:
  - The field `pub soundcore: Option<SoundcoreReadings>`, `None` in `not_connected`.
  - One `make_stale` line.
  - `Setting::Soundcore(SoundcoreSetting)`.
- Create: `crates/dc-api/src/soundcore.rs`, the public module `dc_api::soundcore`. It holds
  `SoundcoreReadings`, `SoundcoreSetting`, `soundcore_unreadable` and the protocol value-type
  re-exports.
- Modify: `crates/dc-api/src/lib.rs` (`pub mod soundcore;`)
- Modify: `crates/dc-api/src/session/sony_v1/write.rs`, `crates/dc-api/src/session/galaxy/write.rs`
  (one refusal arm each)
- Modify: `crates/dc-api/src/testing.rs`. Additive: the `model` header names "Liberty 4 NC" or
  "Liberty 5 Pro", and the device is presented with SPP and the model's vendor UUID.
- Test: `crates/dc-api/tests/manager/soundcore.rs`, plus one `mod` line in `tests/manager/main.rs`

**Interfaces:**
- `pub struct SoundcoreReadings`. Battery and parts stay in the generic fields (call 12).
  - `firmware: Vec<PartReading<String>>` (Left, Right)
  - `ambient: Reading<WriteState<AmbientMode>>`, `nc_mode: Reading<WriteState<NcMode>>`,
    `manual_level: Reading<WriteState<u8>>`, `adaptive_level: Reading<u8>`
  - `transparency: Reading<WriteState<TransparencyMode>>`, `transport: Reading<WriteState<TransportMode>>`
  - `wind_noise: Reading<WriteState<bool>>`, `environment_detection: Reading<WriteState<bool>>`
  - `equalizer: Reading<WriteState<EqState>>`
  - `gestures: Vec<(Button, Reading<WriteState<GestureAction>>)>`, in the model's button order
  - `cycle: Reading<WriteState<CycleSet>>`
  - `flags: Vec<(Flag, Reading<WriteState<bool>>)>`, in the model's flag order
  - `auto_power_off: Reading<WriteState<SoundcoreAutoPowerOff>>`
  - `volume_limit: Reading<VolumeLimit>`, read-only
  - `ldac: Reading<bool>`, `multipoint: Reading<bool>`, both read-only
  - `hosts: Reading<Vec<SoundcoreHost>>`
  - `pub fn make_stale(&mut self, since: Timestamp)`, which follows `DeviceSnapshot::make_stale`
    (a pending write ends as not confirmed).
- `pub enum SoundcoreSetting`:
  - `Ambient(AmbientMode)`, `NcMode(NcMode)`, `ManualLevel(u8)`
  - `Transparency(TransparencyMode)`, `Transport(TransportMode)`
  - `WindNoise(bool)`, `EnvironmentDetection(bool)`
  - `Equalizer(EqChange)`
  - `Gesture(Button, GestureAction)`
  - `Cycle(CycleSet)`
  - `Flag(Flag, bool)`
  - `AutoPowerOff(SoundcoreAutoPowerOff)`
- `pub(crate) fn soundcore_unreadable(s: &mut DeviceSnapshot, model: &SoundcoreModel, error: &ReadError)`:
  - every Soundcore reading becomes `Error(error)`
  - every Sony field becomes `Unsupported { reason: "not available on Liberty 4 NC" }`
  - `galaxy` becomes `None`
- Disconnected: as Sony and Galaxy, the last values become `Stale`, never `Live`.

- [ ] **Step 1: Write failing tests:**
  - `soundcore_is_recognised_by_uuid`: SPP and `…3947`, with the name `Trail Buds` and no
    modalias, gives `Kind::Soundcore(Liberty4Nc, …3947)`. The snapshot has model
    `"Liberty 4 NC"`, brand `Soundcore`, parts L/R/case and `CliOnly`.
  - `soundcore_sony_fields_are_unsupported`.
  - `sony_and_galaxy_devices_have_no_soundcore_readings`: the existing XM4 and Buds Pro fixtures
    give `soundcore == None`, and every other field is unchanged.
  - `sony_and_galaxy_sessions_refuse_soundcore_setting`.
  - `unknown_vendor_code_is_not_recognised`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates. Add the interface-requests rows for `DeviceSnapshot::soundcore`,
  `Setting::Soundcore` and the `dc_api::soundcore` module.
- [ ] **Step 5:** Commit `dc-api: Soundcore kind, snapshot readings and setting variant`.

### Task 8: Soundcore session: init and reads

Depends on Tasks 6 and 7.

**Files:**
- Create: `crates/dc-api/src/session/soundcore.rs`, `crates/dc-api/src/session/soundcore/values.rs`,
  and `crates/dc-api/src/session/soundcore/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (one line), and `supervisor.rs`, where the Task 7 stub
  becomes `run_soundcore`
- Create: `crates/dc-api/tests/fixtures/liberty_4_nc_init_derived.txt`
- Test: session tests on recorded byte streams, with tokio paused time

**Interfaces:**
- `pub(crate) async fn run_soundcore(link, model: &'static SoundcoreModel, clock, state, commands) -> SessionEnd`.
  Its signature mirrors `run_galaxy`.
- `values.rs` holds the pure mapping from `State` to `SoundcoreReadings` and the generic battery
  and firmware, following calls 2, 4, 8 and 10. It also keeps the raw `EqBlock`, `SoundModes`
  and gesture bytes the writes need, with their freshness.
- Init (call 3):
  1. Wait 100 ms, then send `GET_STATE` and wait up to 5 s.
  2. After the first state, send `GET_LDAC` (no sooner than 250 ms after the last send).
  3. Then send `GET_HOSTS`, 100 ms after the LDAC reply or 1500 ms after the state, and no
     sooner than 250 ms after the last send.
  - With no state, every reading is `Error(NoReply)`, and the session keeps listening.
  - With no LDAC reply, `ldac` is `Error(NoReply)`, and with no hosts, `hosts` is too.
- Sending: one queue. Every frame goes no sooner than `tx_gap_ms` after the previous one.
  Upstream's tagged replacement (`_send` with a tag, :49-59) is not needed, because writes are
  one at a time.
- Freshness:
  - A state, LDAC reply or hosts list we asked for is `Snapshot`.
  - A `06 01` push and an unasked `01 01` are `Live`.
  - A disconnect makes every value `Stale`.
- `SessionCommand::Refresh` re-runs steps 1 to 3 with the same gaps, minus the 100 ms connect
  delay.
- A bad frame is logged with `DeviceId::short()` and its command only, and changes nothing.

- [ ] **Step 1: Write the fixture.** Headers as the existing fixtures:
  - `provenance: derived-upstream`
  - `upstream: soundcoreSocket.js :40-47, :61-75, :120-195, c7d169b`
  - `model: Liberty 4 NC`
  - `address: 02:00:00:00:00:01`
  - `name: Trail Buds`
  - a `note:` saying the values are fictional and the frames come from the appendix script

  Lines (lockstep replay: `in` waits for every `out` before it):

  ```
  100 out 08 ee 00 00 00 01 01 0a 00 02
  140 in <the Task 4 state frame>
  350 out 08 ee 00 00 00 01 7f 0a 00 80
  380 in 09 ff 00 00 01 01 7f 0b 00 00 94
  600 out 08 ee 00 00 00 0b 01 0a 00 0c
  640 in <the Task 4 hosts frame>
  2000 in 09 ff 00 00 01 06 01 11 00 01 32 01 01 00 01 00 57
  ```

  The times follow upstream's queue: the state at 140 ms; `GET_LDAC` at 100 + 250 = 350 ms;
  `GET_DEVICES` at the later of 380 + 100 and 350 + 250, which is 600 ms.
- [ ] **Step 2: Write failing tests:**
  - `init_reads_every_reading_as_snapshot`: after 140 ms:
    - battery L 80 % (not charging), R 60 % (charging), case 100 % (charging `None`), all
      `Snapshot`
    - firmware `"08.61 / 08.60"`, with per-part L `"08.61"` and R `"08.60"`
    - the Task 4 decode for every other reading
    - auto power off `Minutes(30)`
    - volume limit off, 90 dB, real time
    - multipoint on
  - `ldac_and_hosts_follow`: after 640 ms LDAC is off (`Snapshot`), and hosts are "Desk Laptop"
    (connected) and "Pocket Phone".
  - `sound_modes_push_is_live`: after 2000 ms ambient is `Transparency` (`Live`), transparency is
    `Vocal`, and the other readings keep their `Snapshot` time.
  - `sends_are_250ms_apart`: the outgoing times are exactly 100, 350 and 600 ms.
  - `first_request_waits_100ms`: nothing is sent before 100 ms.
  - `no_state_is_no_reply_and_pushes_still_apply`.
  - `other_state_length_is_unsupported`: call 4, with the 158-byte state.
  - `bud_level_0_is_not_reported`, `level_over_5_is_invalid`, `flag_byte_2_is_invalid`. The frames
    are built with Task 3 `encode` from the fixture body with one byte changed; the expected
    values are the call 2 and call 8 rules.
  - `hosts_pages_assemble`: a two-page list (`total` 2) publishes only after page 2. A page 2
    without a page 1 publishes nothing (call 11).
  - `disconnect_makes_values_stale`, `refresh_reasks_state_ldac_hosts_spaced`.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the upstream file header.
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: Soundcore session init and reads`.

### Task 9: Soundcore session: confirmed writes

Depends on Task 8.

**Files:**
- Create: `crates/dc-api/src/session/soundcore/write.rs`, `crates/dc-api/src/session/soundcore/tests/writes.rs`
- Test: session tests on recorded byte streams

**Interfaces:**
- `pub(crate) fn request_for(setting: &SoundcoreSetting, current: &Carry, model: &SoundcoreModel) -> Result<Request, ApiError>`.
  `Carry` is the raw `SoundModes`, gesture bytes and `EqBlock`, with their freshness. It refuses,
  per call 7:
  - `InvalidValue`: out of range, or `Unknown`
  - `StateUnknown`: the carried bytes are not `Live` or `Snapshot`
  - `NotSupported { reason }`: no EQ channel, or a state layout that is not ported
  - `WritePending`
- The session matches `Setting` exhaustively and refuses every non-`Soundcore` variant with
  `FeatureNotOnModel`, before any byte is sent.
- The write flow follows call 1:
  1. Send the SET once and mark the reading `Pending`.
  2. After `tx_gap_ms`, send one `GET_STATE`.
  3. The write is `Confirmed` on the first state, or `06 01` push for sound-mode fields, whose
     field equals the target:
     - for sound modes, the requested field only
     - for a gesture, the low nibble
     - for the cycle, the low-nibble mask
     - for `EqChange::Preset`, the preset id with HearID off
     - for `EqChange::Custom`, `0xFEFE` and the eight band bytes of the first present channel
  4. A report that differs gives `NotConfirmed`, showing the reported value, and so does 5 s with
     no report.
  - The SET is never re-sent, and there is one pending write at a time (`ControlChannelBusy` for
    others).

- [ ] **Step 1: Write failing tests.** Each device reply is the Task 4 state with one or two bytes
  changed, re-encoded with Task 3 `encode`. Provenance: the offsets from the config, with expected
  outcomes from call 1.
  - `ambient_confirmed_by_push`: `out` the Transparency frame from Task 4, then `out GET_STATE`
    250 ms later, then `in` the Task 4 sound-modes push. The result is
    `Confirmed(Transparency)`.
  - `flag_confirmed_by_readback`: touch lock on. The read-back has body `[156] = 1`.
  - `gesture_keeps_high_nibble_and_confirms`: triple R → `PlayPause` sends `… 01 05 f6 84`. The
    read-back has `[124] = f6`.
  - `eq_preset_confirmed_by_readback`: `Preset(Acoustic)` sends the Task 5 frame. The read-back
    has preset id `01 00`.
  - `old_value_in_readback_is_not_confirmed`: the read-back still shows touch lock off. The result
    is `NotConfirmed`, the reading shows off, and exactly one `04 86` was sent.
  - `no_readback_is_not_confirmed_and_not_resent`: 5 s of silence gives `NotConfirmed`, with one
    SET and one `GET_STATE` sent.
  - `readback_waits_250ms`: the `GET_STATE` goes exactly 250 ms after the SET.
  - `write_from_stale_block_is_refused`: after a drop, `Gesture` and `Equalizer` are refused with
    `StateUnknown`, and nothing is sent.
  - `out_of_range_is_refused`, `one_mode_cycle_is_refused`, `second_write_while_pending_is_busy`,
    `eq_with_no_channel_is_refused`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Soundcore writes confirmed by read-back`.

### Task 10: CLI

Depends on Task 9. Status rendering alone could start after Task 8.

**Files:**
- Create: `crates/dc-cli/src/args_soundcore.rs` (`SoundcoreChange`), `crates/dc-cli/src/render_soundcore.rs`
- Modify: the Shared files rows for `args.rs`, `main.rs`, `render.rs` and `select.rs`
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <id> soundcore <setting>` (nested: `Change::Soundcore(#[command(subcommand)] SoundcoreChange)`):
  - `noise-mode anc|transparency|off`
  - `anc-type manual|adaptive|transport`
  - `anc-level <1..=5>`
  - `transport plane|train|bus|car`
  - `transparency fully|vocal`
  - `wind-noise on|off`, `environment-detection on|off`
  - `eq-preset <signature|acoustic|bass-booster|…|treble-reducer>`: the 22 presets in kebab case
  - `eq-custom <8 whole dB values, -6..=6>`
  - `gesture <single|double|long|triple> <left|right> <play-pause|next|previous|volume-up|volume-down|noise-control|voice-assistant|none>`
  - `noise-cycle <anc,transparency,off>`: at least two
  - `sound-leak-compensation|game-mode|touch-tone|surround|auto-play-pause|wearing-tone|touch-lock|low-battery-prompt on|off`
  - `auto-power-off off|10m|20m|30m|1h`
- There is no subcommand for the volume limiter, LDAC, multipoint or hosts. `dc set … soundcore
  --help` lists them as read-only, with the reason from "Left out".
- Status labels, stable for `watch`:
  - `Noise mode`, `ANC type`, `ANC level`, `Adaptive level`, `Transport mode`, `Transparency`
  - `Wind noise reduction`, `Environment detection`
  - `Equalizer` (`<preset>`, `custom +3 +2 +1 0 -1 -2 -3 +6 dB`, or `HearID (genre)`)
  - `Gesture <press> <side>`, eight lines in the model's order
  - `Noise control cycle`
  - the eight flag labels
  - `Auto power off`, `Volume limit` (`off`, or `on, 90 dB, real time`), `LDAC`,
    `Multiple connections`, `Hosts` (names, with `(connected)`)
  - `Firmware` keeps its existing line and adds `left …, right …` when the two differ
- Value copy is as Galaxy:
  - `unrecognised value 0xNN`
  - an `Unsupported` reading shows its reason
  - `Not confirmed: still on <value>`, exit 3

- [ ] **Step 1: Write failing tests:**
  - `soundcore_status_shows_every_reading_with_freshness`, from the Task 8 fixture
  - `set_touch_lock_confirmed`
  - `set_eq_custom_out_of_range_exits_1`, with nothing sent
  - `sony_and_galaxy_status_output_unchanged`: the existing golden outputs, byte for byte
  - `soundcore_has_no_limiter_or_host_commands`: `dc set x soundcore volume-limit off` is a clap
    error
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Soundcore settings`.

### Task 11: dc-app lists a Soundcore device (no new screen)

Depends on Task 7. It can run in parallel with Tasks 8 to 10.

**Files:**
- Test only, unless a test fails: `crates/dc-app/src/view/device.rs` tests, and one
  `egui_kittest` home-card test if the home view has a rig for Sony v2. Otherwise a view-model
  test.

The shared device view already handles a `CliOnly` snapshot with brand, parts and battery (Sony
v2, Galaxy). No code change is expected. If the view needs one, it is one arm in this task, with
no new layout.

- [ ] **Step 1: Write tests:**
  - `soundcore_page_says_not_in_app_yet`: `settings_notice` gives `NOT_IN_APP_YET`, and
    `settings_in_app` is false.
  - `soundcore_model_label`: `"Soundcore Liberty 4 NC"`.
  - `soundcore_card_shows_battery_parts`: a hand-built snapshot with L, R and case.
- [ ] **Step 2:** run them. If any fails, make the smallest change to the shared view, with no new
  widget or copy, and say why in the commit.
- [ ] **Step 3:** Commit `dc-app: list Soundcore devices with the not-in-app notice`.

### Task 12: docs

Depends on all earlier tasks.

**Files:** `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`,
`CHANGELOG.md`

- [ ] **Step 1:** `docs/brands.md`: the Soundcore row becomes "Supported (Untested)", with models
  "Liberty 4 NC, Liberty 5 Pro: controls in `dc`; app lists them".
- [ ] **Step 2:** `docs/devices.md`: two rows, both 🟡 Untested. Add a hardware checklist for
  whoever has the buds (the owner has none):
  1. Run `dc --trace-frames record`. Does the device answer a second `01 01`, a write's read-back
     (call 1)? Does it send anything back for a SET?
  2. What level does a bud in its case report (call 2)?
  3. Does the 100 ms delay suffice on firmware 08.61?
  4. Does `06 01` arrive on a tap on the buds?
  5. Is each written setting `Confirmed`, and do the buds behave to match?
  6. Privacy grep on the recording: the serial, the host names and addresses in both byte orders,
     the device name. `unmasked 0`.
  7. Commit the scrubbed recording as an observed fixture, with one replay test.
- [ ] **Step 3:** `docs/upstream-sync.md`:
  - A `soundcore` row in the brand-modules table at `c7d169b`, naming every ported file.
  - Deviation rows for calls 1, 2 (level 0, clamp, case charging), 3 (no re-ask on every state),
    4, 5, 6 (the DRC tie, with the test name), 7, 8, 9 (no model fallback), 10 and 11, and the
    serial not read.
- [ ] **Step 4:** `docs/m1-follow-ups.md`, a Soundcore group:
  - volume limiter writes behind a confirmed-setting path
  - host connect, disconnect and forget behind a confirmation
  - LDAC and multipoint writes across a reconnect
  - HearID writes
  - name-based pairing hints, with mock art and tone first
  - Windows and macOS
- [ ] **Step 5:** `CHANGELOG.md`: add an `## Unreleased` section above `## 0.1.0` if none exists
  yet. Another brand may add it first; on a conflict keep one heading. Under it, one `### Added`
  bullet: "Soundcore Liberty 4 NC and Liberty 5 Pro in `dc` (untested on hardware)".
- [ ] **Step 6:** Commit `docs: Soundcore support (untested)`.

---

## Interface requests

No `Transport` change is needed: `LinkProfile::Rfcomm { service }` already takes any UUID, and
BlueZ registers a `Profile1` per `open` for it (`bluez.rs` `prepare`). The rows this plan files in
`docs/interface-requests.md`, each in its task:

| Task | Crate | Request |
| :--- | :--- | :--- |
| 1 | dc-core | `Brand::Soundcore` (breaks exhaustive `Brand` matches in dc-app and dc-cli by design; one arm each in the same commit) |
| 2, 3, 4, 5 | dc-protocol | New public module `soundcore` (`models`, `frame`, `messages`, `eq`, `scrub`). Additive. |
| 6 | dc-api (private) | `TapScrubber::Soundcore`, chosen by the vendor-UUID prefix of the opened service |
| 7 | dc-api | `DeviceSnapshot::soundcore: Option<SoundcoreReadings>`, `Setting::Soundcore(SoundcoreSetting)`, public module `dc_api::soundcore`; testing fixtures accept a Soundcore model name |

## Appendix: the check script

Expected frames come from upstream's own functions, run under node 26 from the upstream checkout
at `c7d169b`. The script lives outside the repo. It is not run by CI, and it never calls our
code. In outline:

```js
import * as C from '<budslink>/src/lib/devices/soundcore/soundcoreConfig.js';
// requests: C.buildPacket(C.Cmd.GET_STATE), C.buildPacket(flag.command, [1]), ...
// state: a 159-byte body with the fictional values of Task 4, framed with the
//   device header 09 ff 00 00 01, command 01 01, u16 LE length, C.checksum
// eq: C.encodeEqualizer(C.equalizerForMode(C.decodeEqualizer(body.slice(37, 108)), change))
// DRC check: upstream applyDrc (f64) against an exact BigInt version of the same sums over
//   all 22 presets, every cited vector and 3,000,000 random whole-dB vectors in -6..=6;
//   presets and cited vectors agree, and 1222 random vectors differ by one at an exact .5 tie.
```

The full tie frame (`drc_tie_rounds_exactly`), as we send it:
`08 ee 00 00 00 03 87 67 00 fe fe 00 00 46 64 96 a0 50 5a 50 50 78 00 ff ff ff ff ff ff ff ff ff ff 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 00 00 00 00 00 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff 73 77 7a 7f 71 79 75 74 78 00 73 77 7a 7f 71 79 75 74 78 00 00 af`.
Upstream sends the same frame with `71 78 75` in both DRC copies, and the checksum `ad`.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **Volume limiter:** read-only in this port. A confirmed-setting path for safety features is a follow-up, not part of this plan.
2. **Write confirmation:** accepted. Re-request state once (250 ms) and apply only if the reply shows the new value; no reply within the timeout reports the write as unconfirmed (nothing applied, no retry).
3. **Brand label:** "Soundcore" (the product brand upstream uses), not "Anker".
4. **Battery 0:** shown as "not reported" until a capture shows what a bud in its case reports (rule A1). Add it to the `docs/devices.md` first-capture checklist.
5. **Hardware:** no owner device; Supported (Untested). **CLI:** `dc set <device> soundcore …`. Soundcore wins over Fast Pair.
