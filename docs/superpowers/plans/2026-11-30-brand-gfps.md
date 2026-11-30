# Google Fast Pair message stream (cross-brand): Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A paired device that advertises the Fast Pair message stream service and that no brand
module claims gets a running session. `dc` then shows its battery (single, or left, right and
case), its noise control mode and the modes it accepts, its firmware and its Fast Pair model ID,
and `dc set` changes the noise control mode. Every value carries its freshness. A change counts as
applied only when the device reports the new mode. The app lists the device with battery and link
and says its settings are not in the app yet.

**Architecture:** GFPS follows the Galaxy path, with its own module at each layer.
- `dc-protocol::gfps` is pure. It holds the recognition rule, the frame codec (4-byte header,
  big-endian length, streaming decoder), the messages and a `dc record` scrubber.
- `dc-transport` does not change. The session opens `LinkProfile::Rfcomm` on the Fast Pair
  message stream UUID through the existing BlueZ `Profile1` path, as upstream's `SocketHandler`
  does (`gfpsDevice.js:49-56`).
- `dc-api` gets a GFPS session (`session/gfps*`), a `Kind::Gfps`, one snapshot field
  (`gfps: Option<GfpsReadings>`) and one `Setting` variant (`Setting::Gfps`).
- `dc-cli` gets one `dc set` subcommand and status lines, in new files.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 (one module per family, `gfps` is listed; `encode` plus a stateful `Decoder`; unknown
  messages become `Unknown`)
- §5.4 (matching, sessions, writes)
- §6 (unit, proptest and fuzz tests)
- §8 M6 ("the rest")

Rules: `docs/engineering-rules.md`. Templates: `docs/superpowers/plans/2026-11-30-galaxy-buds.md`
and `docs/superpowers/plans/2026-11-30-sony-v2.md`.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Files:
- `src/lib/devices/gfps/gfpsConfig.js` (32 lines: UUID, groups, codes, ANC bits)
- `src/lib/devices/gfps/gfpsSocket.js` (189 lines: framing, parsing, requests)
- `src/lib/devices/gfps/gfpsDevice.js` (302 lines: recognition, battery type, mode buttons)
- `src/lib/enhancedDeviceSupportManager.js:102-207` (detection order: GFPS is tried last)
- `src/preferences/devices/gfps/configureWindow.js` (icon choice only)

Published spec read for this plan (derived-doc, read 2026-11-30):
- Message stream framing and UUID:
  https://developers.google.com/nearby/fast-pair/specifications/extensions/messagestream
- Device information group `0x03` (model ID, BLE address, battery, firmware, FHN EID):
  https://developers.google.com/nearby/fast-pair/specifications/extensions/deviceinformation
- Battery value byte (`0bSVVVVVVV`, `0bS1111111` unknown):
  https://developers.google.com/nearby/fast-pair/specifications/extensions/batterynotification

The acknowledgement group (`0xFF`) and the ANC section of the spec could not be fetched; nothing
in this plan rests on them (call 6).

Clone the upstream commit into a scratch directory outside the repo before writing protocol code:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `c9a8ba1`. Work on branch `brand-gfps` (integration branch) via task
branches.

## Models covered

GFPS has no model table upstream (no `deviceConfigs/`, `docs/brands.md:210`). It covers any
headphones or earbuds that advertise the message stream UUID `df21fe2c-2515-4fdb-8886-f12c4d67927c`
(`gfpsConfig.js:4`) and are not claimed by a brand module (see "Recognition and precedence"). The
snapshot's model is the fixed label `"Fast Pair device"`, its brand is `None` (the maker is not
known; naming the model from its ID needs Google's online lookup, which rule D6 forbids), and its
class and parts come from the first battery message (call 2).

## Not in this plan (upstream has it, left out on purpose)

- **Icon choice** (`configureWindow.js`, `gfpsDevice.js:87-165`): upstream's settings window only
  picks tray icons for the device. We have no tray and the icons come from the mock; nothing to port.
- **Optimistic toggle** (`gfpsDevice.js:278`): upstream shows the new mode before the device
  answers. Rule A5 forbids it; we show `Pending` (call 4). This is a deviation, not a feature.
- **`buds2to1BatteryLevel`** (`gfpsDevice.js:246`): the combined single number for the tray. The
  app shows parts; nothing to port.
- **UI toggles byte** (`payload[1]` of `0x13`): upstream stores it only to echo it back
  (`gfpsSocket.js:145`, `:171`). We do the same and show nothing for it.
- Everything the spec has and upstream does not: ACK/NAK decoding, remaining battery time
  (`03 04`), active components (`03 05`/`03 06`), platform type (`03 08`), ring/find (a sensitive
  action, rule A4), multipoint, spatial audio. Each is a follow-up in Task 11; none is sent.

## Recognition and precedence (other brand plans run in parallel)

Rule: **a brand module always wins over Fast Pair. GFPS is the last fallback.**
- Upstream tries the brand checks in a fixed list and stops at the first `yes` or `pending`;
  `isGfps` is the last entry (`enhancedDeviceSupportManager.js:102-207`). Many Sony, Galaxy,
  Nothing, Soundcore and other devices also advertise the Fast Pair UUID, so the order matters.
- Upstream also skips a device that advertises the Pixel Buds Maestro UUID
  `25e97ff7-24ce-4c4c-8951-f764a708f7b5`, so the Google Buds module handles it
  (`gfpsDevice.js:17-19`). We do the same, even before the Pixel Buds module lands: such a device
  stays `NotRecognised`, never GFPS.

How `Kind::of` (`crates/dc-api/src/manager.rs:141`) decides, in this order:
1. Every brand matcher, in the order on `main` (Galaxy, then Sony today; each parallel brand plan
   adds its own check above the Sony match). A brand that answers "this is mine" (`Kind::Galaxy`,
   `Kind::SonyV1`, a new brand's kind) wins, **whether or not that model has a ported session**
   (an unported Galaxy model stays `Kind::Galaxy` with "not ported yet", as upstream keeps it in
   the Galaxy module).
2. A brand that answers "mine, but wait" (Sony's `NeedsModalias`, or any later brand's pending
   state) wins too: GFPS is not tried until that brand says no. This is upstream's `pending`
   break (`enhancedDeviceSupportManager.js:184-191`).
3. Only when the result would be `Kind::NotRecognised` is `match_gfps` asked. It says yes when the
   UUID list holds the Fast Pair UUID and not the Maestro UUID.

The one shared edit is the `MatchResult::NotSupported => Self::NotRecognised` arm of `Kind::of`,
which becomes `=> Self::not_recognised_or_gfps(device)`. Brand plans that add a check above it do
not touch this arm, so the merge order of the brand branches does not matter. A brand whose own
recognition ends in a "not mine" must fall through to this arm (Review Focus 1). `Kind` changes
only between sessions (`upsert` keeps the kind while `supervised`), so a device is never moved
from GFPS to a brand session mid-link.

## Calls made in this plan (owner to check)

1. **GFPS is the last fallback, and a brand module wins even without a ported session** (see
   above). Consequence: a Galaxy Buds Live (recognised, not ported) shows "not ported yet" and no
   battery, although its Fast Pair stream could give one. This follows upstream; the owner may
   want "fall back to GFPS for recognised-but-unported models" later.
2. **Parts and class come from the first battery message on a link.**
   - One byte → `[Single]`, class `Headphones`; three bytes → `[Left, Right, Case]`, class
     `Earbuds` (`gfpsSocket.js:116-119`, `gfpsDevice.js:59-66`).
   - Before the first battery the snapshot has no parts and no class (the app draws the
     generic art). After a drop they stay as last learned (they describe the device, not a
     reading), and the readings turn stale.
   - A later battery message with another count is `InvalidValue { what: "battery count" }` for
     every part, and is not applied. Upstream re-reads the length each time.
3. **Battery values.**
   - Level `0x7F` (either charging bit) is `Error(NotReported)`. Upstream shows 0 and
     "disconnected" (`gfpsSocket.js:87-88`). Rule A1: unknown is never 0%.
   - Level `0x65..=0x7E` (101 to 126) is `Error(InvalidValue { what: "battery level" })`.
     Upstream passes it on.
   - Level 0 is 0% (the spec's range is 0 to 100; `0x7F` is its only unknown).
   - The charging bit gives `charging: Some(bit)`.
   - A payload of any length other than 1 or 3 is a typed error and changes nothing (upstream logs
     and returns, `:106-109`).
   - Every battery message is pushed, so it is `Live`.
4. **How a noise-control write is confirmed.**
   - The SET is `08 12 00 04 ver ui settable target`, built from the last `0x13` of **this link**
     (`sendAncState`, `gfpsSocket.js:167-188`). With no `0x13` on this link the write is refused
     (`StateUnknown`) before a byte is sent. Upstream falls back to `01 E8 E8` (`:56-58`); we never
     build a write from a guess.
   - A target not in the settable toggles is refused (`FeatureNotOnModel`) before a byte is sent
     (upstream shows only settable modes, `gfpsDevice.js:214-216`).
   - `Confirmed` when a `0x13` within 5 s reports the target state. A `0x13` reporting another
     state, or 5 s of silence, is `NotConfirmed`, with the last confirmed mode shown. Never
     re-sent; one write at a time (`WritePending`).
   - The 5 s is ours (upstream has no timeout); same as Galaxy.
   - **Risk:** whether devices push `0x13` after a SET is the first hardware check (Task 12).
5. **Init follows upstream: no request until the first battery.**
   - On open we send nothing. The first battery message (pushed on connect per spec) sets the
     parts and releases one GET `08 11 00 00` (`_initialize`, `:161-165`).
   - With no battery within 5 s of open, every part known so far is `Error(NoReply)` and noise
     control is `Error(NoReply)`; the session keeps listening, and a late battery runs the init
     then.
   - With no `0x13` within 5 s of the GET, noise control is `Error(NoReply)`. Many Fast Pair
     devices have no ANC; we say "did not reply", not "unsupported", because we did not get a
     typed answer (rule A1). `dc set` is then refused with `StateUnknown`.
   - A `0x13` answering our GET is `Snapshot`; any other `0x13` is `Live`.
6. **ACK and NAK (group `0xFF`) are not decoded.** The spec section was not readable when this plan
   was written, and upstream ignores them. They decode as `Unknown { group, code, len }` (rule A9).
   A NAK'd write therefore ends `NotConfirmed` after 5 s, which is truthful. Decoding them is a
   follow-up with derived-doc provenance.
7. **The noise-control notify needs at least 4 bytes and keeps only the first 4**, as upstream
   (`:163-169`). The state byte must be exactly one of the four flags; anything else (`0x00`,
   two bits set, `0x10`) is `AncState::Unknown(raw)` and reads `Error(InvalidValue)`.
   A settable byte with bits outside `E8` keeps them (we show only the four known modes).
8. **Firmware and model ID are read, though upstream does not parse them.**
   - `03 09` (firmware, UTF-8) fills the generic `firmware` field; `03 01` (3-byte model ID) fills
     `gfps.model_id`. Both are derived-doc. Neither is ever requested; until one arrives it is
     `Error(NotReadYet)` on a live link and never `NoReply` (we did not ask).
   - `03 02` (BLE address) and `03 0B` (FHN ephemeral ID) are decoded to a marker that carries no
     bytes, so the address cannot reach the snapshot or logs, and are masked by the scrubber.
9. **Model label `"Fast Pair device"`, brand `None`, settings `CliOnly`.** No `dc-core` change. The
   app's `model_label` already prints the model alone when the brand is `None`
   (`crates/dc-app/src/view/device.rs:657-662`).
10. **The decoder is a stream decoder with a 1024-byte payload limit.** Upstream accepts a socket
    read only if it is whole frames, keeps up to 100 bytes as a half frame, and otherwise drops
    (`:31-78`). We split and join frames across reads. A length above 1024 is `TooLong`, the
    buffer is dropped (there is no start marker to resync on), and the drop is counted. Deviation
    row.

## Shared files

Every shared file this plan touches, with the edit. All additive unless noted.
- `crates/dc-protocol/src/lib.rs`: `pub mod gfps;` (one line)
- `crates/dc-protocol/src/model.rs`: two UUID constants `GFPS_UUID`, `GOOGLE_MAESTRO_UUID`
- `crates/dc-api/src/lib.rs`: `mod gfps_snapshot;` and one `pub use` line
- `crates/dc-api/src/snapshot.rs`: field `gfps: Option<GfpsReadings>`, `None` in `not_connected`,
  one `make_stale` line, variant `Setting::Gfps(GfpsSetting)`
- `crates/dc-api/src/manager.rs`: `Kind::Gfps(Uuid128)`, the `NotSupported` arm of `Kind::of`
  (the one non-additive edit, one line), one arm each in `unreadable`, `snapshot`,
  `protocol_header`, `session_of`, `upsert`
- `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Gfps { profile }`, one arm per method
- `crates/dc-api/src/session/mod.rs`: `pub(crate) mod gfps;`
- `crates/dc-api/src/session/sony_v1/write.rs`, `crates/dc-api/src/session/galaxy/write.rs`: one
  arm each refusing `Setting::Gfps(_)` with `FeatureNotOnModel`
- `crates/dc-api/src/frames.rs`: `PROTOCOL_GFPS` constant, one `TapScrubber::Gfps` variant and arm
- `crates/dc-api/src/testing.rs`: `protocol: gfps` header → service and UUIDs
- `crates/dc-cli/src/main.rs`: `mod args_gfps; mod render_gfps;`, one arm in `setting()` and one
  in the confirmed-value match
- `crates/dc-cli/src/args.rs`: one flattened `Gfps(GfpsChange)` variant
- `crates/dc-cli/src/render.rs`: one branch in `settings_lines`, one guard in `status_lines`, one
  arm in `busy`
- `crates/dc-cli/src/select.rs`: one `gfps_settled` call, one clause in `write_pending`
- `fuzz/Cargo.toml`: one `[[bin]]`
- `docs/brands.md`, `docs/devices.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`,
  `docs/m1-follow-ups.md`, `CHANGELOG.md`: one row or one section each

## Global Constraints

- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public
  item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- No new dependencies. No change to `dc-core` or `dc-transport`.
- Only `dc-transport` and `dc-api` see a Bluetooth address. The BLE address message's bytes are
  dropped in `dc-protocol` decode and masked in recordings. Logs use `DeviceId::short()`, never an
  address or a name. No raw frames in logs unless `--trace-frames`. Unknown messages are logged by
  group, code and length only (rule A9/D7).
- Every expected value in a test carries a provenance comment:
  `// derived-upstream: gfpsSocket.js:<lines>, c7d169b` (add ", computed by hand" for bytes built
  by hand from the layout), `// derived-doc: <url>, read 2026-11-30`, or `// observed: …`. Never our
  own output.
- Synthetic inputs (levels, firmware text, model ID) are chosen by us; fixture headers say so.
- Test addresses `02:00:00:xx:xx:xx`; test names fictional ("Trail Buds", "Desk Cans").
- A write counts as applied only on device confirmation (call 4). It is never re-sent, and never
  built from a stale, guessed or earlier-link value.
- Ported files start with a header naming the upstream file(s) and `c7d169b` and keep the
  upstream copyright line, as `galaxy/messages.rs` does. Deviations go in `docs/upstream-sync.md`.
- Public interface changes to `dc-protocol` and `dc-api` get a row in `docs/interface-requests.md`
  (rule C8) in the task that makes them.
- Gates before every commit: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`. Locally run the targeted crate;
  the full set runs on the PR.
- New behaviour starts with a failing test, committed with the code that makes it pass. Never
  delete, ignore or loosen a test.
- Commits signed off (`git commit -s`), with no co-author trailer.

## Review Focus

1. **A device with the Fast Pair UUID that a brand also claims** (Sony v1/v2 with Fast Pair, a
   Galaxy model, a Sony device still waiting for its modalias, a Pixel Buds with the Maestro
   UUID): it is never `Kind::Gfps`. Owner: Task 5 `brand_wins_over_fast_pair`,
   `sony_waiting_for_modalias_is_not_fast_pair`, `maestro_uuid_is_not_fast_pair`.
2. **A battery byte of `0x7F` or `0xFF`, or above 100:** never 0% and never the old value.
   Owner: Task 2 `battery_unknown_is_not_reported`, `battery_above_100_is_invalid`.
3. **A write with no `0x13` on this link, or to a mode the device does not list:** refused before
   any byte is sent. Owner: Task 7 `write_before_notify_is_refused_and_sends_nothing`,
   `write_to_unsettable_mode_is_refused`.
4. **A `0x13` that reports the old mode after a SET, or none:** `NotConfirmed`, old mode shown,
   nothing re-sent. Owner: Task 7 `other_state_is_not_confirmed`,
   `silence_is_not_confirmed_and_not_resent`.
5. **A recording that holds a BLE address update or FHN ID:** the scrubbed output does not
   contain the 6 address bytes in either order, nor the EID. Owner: Task 4
   `ble_address_and_eid_are_masked`.

---

### Task 1: GFPS frame codec

Depends on nothing. Runs in parallel with Task 3.

**Files:**
- Create: `crates/dc-protocol/src/gfps/mod.rs` (module doc, `pub mod frame;`, port header),
  `crates/dc-protocol/src/gfps/frame.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod gfps;`)
- Create: `fuzz/fuzz_targets/gfps_frame.rs`; Modify: `fuzz/Cargo.toml` (`[[bin]]`)
- Test: `frame.rs` tests and proptests

**Interfaces (produces):**
- `pub struct Frame { pub group: u8, pub code: u8, pub payload: Vec<u8> }`
- `pub const MAX_PAYLOAD_BYTES: usize = 1024;` (call 10)
- `pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError>` (`TooLong` above the limit)
- `#[derive(thiserror::Error)] pub enum FrameError { TooLong { len: usize } }`
- `pub struct Decoder` with `new()`, `push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>`,
  `dropped(&self) -> u64` (bytes dropped after a `TooLong`), and a buffer never larger than
  `4 + MAX_PAYLOAD_BYTES` (rule D5).

Layout (derived-doc messagestream page; derived-upstream `gfpsSocket.js:31-78`): octet 0 group,
octet 1 code, octets 2-3 payload length big-endian, then the payload.

- [ ] **Step 1: Write the failing tests:**
  - `encodes_anc_get`: `{08, 11, []}` → `08 11 00 00` (derived-upstream `_requestAncState` :155-156).
  - `decodes_one_frame`: `03 03 00 03 57 41 7f` → `{03, 03, [57 41 7f]}` (derived-doc
    deviceinformation battery example).
  - `length_is_big_endian`: `03 09 01 00` + 256 bytes → one frame with 256 bytes (derived-doc).
  - `joined_frames_split`: battery frame then `08 13 00 04 01 e8 e8 08` in one push → two frames
    in order (derived-upstream `processData` loop :61-70).
  - `split_frame_joins`: the battery frame pushed as `03 03` then `00 03 57` then `41 7f` → one
    frame after the third push, none before (derived-upstream half packet :50-59, :73-77).
  - `too_long_drops_buffer`: `03 09 04 01 …` (1025) → `Err(TooLong { len: 1025 })`, `dropped`
    counts the buffered bytes, and a following valid frame decodes.
  - `empty_payload`: `ff 01 00 00` → `{ff, 01, []}`.
  - proptest `round_trip`: any group, code, payload ≤ 1024, split at any points → the same frame.
  - proptest `never_panics`: arbitrary chunks; buffer bound holds.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol gfps` → FAIL (module missing).
- [ ] **Step 3:** Implement. **Step 4:** PASS; gates; `cargo +nightly fuzz build gfps_frame`, run
  60 s, no crash.
- [ ] **Step 5:** Add the `dc-protocol::gfps::frame` row to `docs/interface-requests.md`. Commit
  `dc-protocol: GFPS message stream frame codec and fuzz target`.

### Task 2: GFPS messages

Depends on Task 1.

**Files:**
- Create: `crates/dc-protocol/src/gfps/messages.rs`; Modify: `gfps/mod.rs` (`pub mod messages;`)
- Test: `messages.rs` tests

**Interfaces (produces):**
- `pub enum AncState { Off, Transparency, Adaptive, NoiseCancelling, Unknown(u8) }` with
  `pub fn bit(self) -> u8` (`Off` `0x20`, `Transparency` `0x80`, `Adaptive` `0x40`,
  `NoiseCancelling` `0x08`, `Unknown(raw)` raw) and `pub fn from_byte(u8) -> Self` (exactly one
  known flag, else `Unknown`). Source: `gfpsConfig.js:26-31`.
- `pub struct AncModes(pub u8)` with `pub fn contains(self, AncState) -> bool` and
  `pub fn listed(self) -> Vec<AncState>` in upstream's button order Off, Transparency, Adaptive,
  NoiseCancelling (`gfpsDevice.js:177-224`).
- `pub struct AncStatus { pub version: u8, pub ui_toggles: u8, pub settable: AncModes, pub state: AncState }`
- `pub enum Battery { Single(Level), Buds { left: Level, right: Level, case: Level } }`,
  `pub enum Level { Percent { percent: u8, charging: bool }, Unknown { charging: bool }, Invalid { raw: u8 } }`
- `pub enum Message { Battery(Battery), Anc(AncStatus), Firmware(String), ModelId(u32), BleAddressUpdated, EphemeralId, Unknown { group: u8, code: u8, len: usize } }`
  (`BleAddressUpdated` and `EphemeralId` carry no bytes, call 8)
- `pub enum Request { GetAnc, SetAnc { last: AncStatus, target: AncState } }` and
  `pub fn request_frame(&Request) -> Result<Frame, MessageError>`
- `pub fn decode(frame: &Frame) -> Result<Message, MessageError>`
- `#[derive(thiserror::Error)] pub enum MessageError { BadLength { what: &'static str, len: usize }, NotUtf8, NotSettable(AncState), UnknownTarget(u8) }`

Bytes (header `group code len_hi len_lo` then payload):

| Message | Bytes | Decoded | Provenance |
| --- | --- | --- | --- |
| battery, 3 parts | `03 03 00 03 57 41 7f` | L 87% not charging, R 65% not charging, case `Unknown { charging: false }` | derived-doc deviceinformation example |
| battery, 1 part | `03 03 00 01 d2` | `Single(Percent { 82, charging: true })` | derived-upstream `parseComponent` :86-96, computed by hand |
| battery unknown | `03 03 00 01 ff` | `Single(Unknown { charging: true })` | derived-upstream :87-88; derived-doc `0bS1111111` |
| battery 101 | `03 03 00 01 65` | `Single(Invalid { raw: 0x65 })` | derived-doc range 0-100 |
| battery bad length | `03 03 00 02 50 50` | `Err(BadLength { what: "battery", len: 2 })` | derived-upstream :106-109 |
| ANC notify | `08 13 00 04 01 e8 e8 08` | `{1, e8, AncModes(e8), NoiseCancelling}` | derived-upstream :129-149 |
| ANC notify, short | `08 13 00 03 01 e8 e8` | `Err(BadLength { what: "noise control", len: 3 })` | derived-upstream :131-132 |
| ANC notify, long | `08 13 00 05 02 e8 a8 80 00` | `{2, e8, AncModes(a8), Transparency}` (5th byte ignored) | derived-upstream :134-137 (call 7) |
| ANC odd state | `08 13 00 04 01 e8 e8 28` | state `Unknown(0x28)` | call 7 |
| firmware | `03 09 00 05 31 2e 32 2e 33` | `Firmware("1.2.3")` | derived-doc deviceinformation `0x09` |
| firmware bad UTF-8 | `03 09 00 01 ff` | `Err(NotUtf8)` | derived-doc |
| model ID | `03 01 00 03 aa bb cc` | `ModelId(0xaabbcc)` | derived-doc `0x01` |
| model ID bad length | `03 01 00 02 aa bb` | `Err(BadLength { what: "model id", len: 2 })` | derived-doc length `0x0003` |
| BLE address | `03 02 00 06 02 00 00 00 00 07` | `BleAddressUpdated` | derived-doc `0x02` |
| FHN EID | `03 0b 00 18` + 24 bytes | `EphemeralId` | derived-doc `0x0B` |
| ACK | `ff 01 00 02 08 12` | `Unknown { ff, 01, 2 }` | call 6 |
| GET ANC | `GetAnc` | `08 11 00 00` | derived-upstream :155-156 |
| SET ANC | last `{01, e8, e8, NoiseCancelling}`, target `Transparency` | `08 12 00 04 01 e8 e8 80` | derived-upstream `sendAncState` :167-188 |
| SET ANC v2 | last `{02, c8, a8, Off}`, target `NoiseCancelling` | `08 12 00 04 02 c8 a8 08` | derived-upstream :168-174 (echoes the last bytes) |
| SET refused | last settable `28`, target `Adaptive` | `Err(NotSettable(Adaptive))` | derived-upstream `gfpsDevice.js:214-216` |
| SET unknown | target `Unknown(0x10)` | `Err(UnknownTarget(0x10))` | rule A1 |

- [ ] **Step 1: Write the failing tests**, one per row above, named
  `battery_three_parts`, `battery_single_charging`, `battery_unknown_is_not_reported`,
  `battery_above_100_is_invalid`, `battery_bad_length_is_an_error`, `anc_notify_decodes`,
  `anc_notify_short_is_an_error`, `anc_notify_keeps_first_four`, `anc_odd_state_is_unknown`,
  `firmware_is_utf8`, `firmware_not_utf8`, `model_id_is_three_bytes`, `model_id_bad_length`,
  `ble_address_keeps_no_bytes` (also asserts `format!("{:?}", message)` holds no `02 00 00`),
  `ephemeral_id_keeps_no_bytes`, `ack_is_unknown`, `get_anc_request`, `set_anc_echoes_last`,
  `set_anc_echoes_version_2`, `set_anc_refuses_unsettable`, `set_anc_refuses_unknown`, plus
  `anc_modes_listed_in_upstream_order`: `e8` → `[Off, Transparency, Adaptive, NoiseCancelling]`,
  `28` → `[Off, NoiseCancelling]` (derived-upstream `gfpsDevice.js:177-224`).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Interface-request row. Commit `dc-protocol: GFPS battery, noise control,
  firmware and model ID messages`.

### Task 3: GFPS recognition

Depends on nothing. Runs in parallel with Task 1.

**Files:**
- Modify: `crates/dc-protocol/src/model.rs` (two constants)
- Create: `crates/dc-protocol/src/gfps/recognise.rs`; Modify: `gfps/mod.rs` (`pub mod recognise;`,
  created by Task 1, or create `mod.rs` here if Task 1 has not landed: whichever lands second adds
  its line)
- Test: `recognise.rs` tests

**Interfaces (produces):**
- `pub const GFPS_UUID: Uuid128` (`df21fe2c-2515-4fdb-8886-f12c4d67927c`, `gfpsConfig.js:4`)
- `pub const GOOGLE_MAESTRO_UUID: Uuid128` (`25e97ff7-24ce-4c4c-8951-f764a708f7b5`,
  `gfpsDevice.js:18`)
- `pub fn match_gfps(facts: &DeviceFacts<'_>) -> Option<Uuid128>`: `Some(GFPS_UUID)` when the UUIDs
  hold `GFPS_UUID` and not `GOOGLE_MAESTRO_UUID`, else `None`. Name and modalias are ignored
  (`isGfps` reads only the UUIDs, `gfpsDevice.js:15-22`). Its doc says it is the last fallback and
  that the caller asks it only after every brand said no.
- `pub const MODEL_LABEL: &str = "Fast Pair device";` (call 9)

- [ ] **Step 1: Write the failing tests** (derived-upstream `gfpsDevice.js:15-22`, c7d169b):
  - `fast_pair_uuid_matches`: `[GFPS_UUID]` → `Some(GFPS_UUID)`.
  - `maestro_uuid_wins`: `[GFPS_UUID, GOOGLE_MAESTRO_UUID]` → `None`.
  - `no_uuid_no_match`: `[]` and `[SPP_UUID]` → `None`.
  - `uuid_constants_parse`: both constants equal `Uuid128::parse` of the upstream strings.
  - `name_is_ignored`: `[GFPS_UUID]` with name "WH-1000XM5" → `Some` (precedence is the
    caller's, Task 5).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Interface-request row. Commit `dc-protocol: GFPS recognition by service UUID`.

### Task 4: GFPS scrubber and `dc record`

Depends on Tasks 1 and 2.

**Files:**
- Create: `crates/dc-protocol/src/gfps/scrub.rs`; Modify: `gfps/mod.rs`
- Modify: `crates/dc-api/src/frames.rs` (`PROTOCOL_GFPS: &str = "gfps"`, `TapScrubber::Gfps`, one
  `None if service == GFPS_UUID` arm in `Tap::open`, one arm each in `push`/`finish`)
- Test: `scrub.rs` tests; one test in `frames.rs` tests

**Interfaces (produces):**
- `pub struct GfpsScrubber` with `new(rules: ScrubRules)`, `push(&mut self, &[u8]) -> Scrubbed`,
  `finish(&mut self) -> Scrubbed`, reusing Sony's `ScrubRules`/`Scrubbed` as Galaxy does.
- Rules (local design, BudsLink has no recorder):
  - Kept as is: `03 03` battery, `08 11`/`08 12`/`08 13` noise control, `03 09` firmware,
    `03 01` model ID.
  - Payload zeroed and counted masked: `03 02` BLE address, `03 0B` FHN EID, and every other
    group/code (we cannot read it, so it may hold anything).
  - The paired address (either byte order) and names in `ScrubRules` are masked wherever they
    appear in a kept payload (firmware text).
  - Bytes after a `TooLong` count as unmasked (`unmasked >= 1`).

- [ ] **Step 1: Write the failing tests:**
  - `ble_address_and_eid_are_masked`: `03 02 00 06 02 00 00 00 00 07` → payload `00`×6, masked 1;
    the scrubbed bytes hold neither `02 00 00 00 00 07` nor `07 00 00 00 00 02`; same for a
    24-byte EID.
  - `battery_and_anc_pass_unchanged`: the Task 2 battery and ANC frames come out byte for byte.
  - `unknown_payload_is_masked`: `ff 01 00 02 08 12` → `ff 01 00 02 00 00`.
  - `address_in_firmware_text_is_masked`: firmware text holding the rules' address in text form.
  - In `frames.rs`: `gfps_link_uses_the_gfps_scrubber` (a `tapped` link on `GFPS_UUID`).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Interface-request row. Commit `dc-protocol, dc-api: GFPS recording scrubber`.

### Task 5: dc-api wiring, snapshot and precedence

Depends on Tasks 2 and 3. Runs in parallel with Task 4.

**Files:**
- Create: `crates/dc-api/src/gfps_snapshot.rs`
- Modify (shared, additive): `lib.rs`, `snapshot.rs`, `manager.rs`, `session/sony_v1/write.rs`,
  `session/galaxy/write.rs`, `testing.rs`
- Create: `crates/dc-api/src/manager/gfps_tests.rs` (`#[cfg(test)] mod gfps_tests;` in `manager.rs`)

**Interfaces (produces):**
- `pub struct GfpsReadings { pub noise_control: Reading<WriteState<AncState>>, pub noise_modes: Reading<Vec<AncState>>, pub model_id: Reading<u32> }`
- `pub enum GfpsSetting { NoiseControl(AncState) }`
- Re-exports from the crate root: `GfpsReadings`, `GfpsSetting`, `AncState`.
- `DeviceSnapshot::gfps: Option<GfpsReadings>` (`None` everywhere except a GFPS device);
  `make_stale` stales it; `Setting::Gfps(GfpsSetting)`.
- `pub(crate) fn gfps_unreadable(s: &mut DeviceSnapshot, error: &ReadError)` and
  `pub(crate) fn gfps_snapshot(id, name) -> DeviceSnapshot`: model `MODEL_LABEL`, brand `None`,
  class `None`, parts empty, `settings: CliOnly`, `gfps: Some(..)` all `NotConnected`, and every
  Sony-only field `Unsupported { reason: "not available on Fast Pair devices" }`.
- `Kind::Gfps(Uuid128)` and `Kind::not_recognised_or_gfps(device) -> Kind`. Until Task 6 lands,
  `upsert` treats it as listed with no session (link follows the OS, as an unported Galaxy model).
- Sony and Galaxy sessions refuse `Setting::Gfps(_)` with `FeatureNotOnModel`.
- `testing.rs`: header `protocol: gfps` with no `model` header → `uuids: [GFPS_UUID]`, service
  `GFPS_UUID`. Any other `protocol` value keeps today's error text.

- [ ] **Step 1: Write the failing tests** (`gfps_tests.rs`; derived-upstream
  `enhancedDeviceSupportManager.js:102-207`, GFPS last, first match wins, c7d169b):
  - `fast_pair_alone_is_gfps`: UUIDs `[GFPS_UUID]`, no name → `Kind::Gfps(GFPS_UUID)`.
  - `brand_wins_over_fast_pair`: an XM5 (Sony v2 UUID, XM5 modalias, plus `GFPS_UUID`) →
    `Kind::SonyV2`; a Galaxy Buds Pro (its UUIDs and name, plus `GFPS_UUID`) → `Kind::Galaxy`;
    a Galaxy Buds Live (unported) plus `GFPS_UUID` → `Kind::Galaxy` (call 1).
  - `sony_waiting_for_modalias_is_not_fast_pair`: Sony v1 UUID, no modalias, plus `GFPS_UUID` →
    `Kind::NeedsModalias` (upstream `pending` break :184-191).
  - `sony_uuid_without_table_entry_falls_back`: Sony v1 UUID, a modalias no entry matches, plus
    `GFPS_UUID` → `Kind::Gfps` (upstream: `isSonyV1` says no, the loop goes on).
  - `maestro_uuid_is_not_fast_pair`: `[GFPS_UUID, GOOGLE_MAESTRO_UUID]` → `NotRecognised`.
  - `gfps_snapshot_lists_without_session`: model `"Fast Pair device"`, brand `None`, `CliOnly`,
    `gfps` `Some` with `NotConnected`, `listening` `Unsupported`.
  - In `snapshot.rs` tests: `make_stale_stales_gfps`.
  - In the Sony and Galaxy write tests: `gfps_setting_is_not_on_sony` / `..._galaxy`.
  - In `testing.rs` tests: `gfps_protocol_header_gives_the_fast_pair_uuid`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates (every Sony and Galaxy test
  unchanged).
- [ ] **Step 5:** Interface-request row (snapshot field, `Setting` variant, new types, testing
  header). Commit `dc-api: GFPS kind, snapshot and brand-first precedence`.

### Task 6: GFPS session: init and reads

Depends on Task 5 (and Task 4 for the recording test).

**Files:**
- Create: `crates/dc-api/src/session/gfps.rs`, `session/gfps/values.rs`, `session/gfps/tests/{mod,reads}.rs`
- Modify (shared): `session/mod.rs` (`pub(crate) mod gfps;`), `manager/supervisor.rs`
  (`SessionKind::Gfps { profile }`, arms in `profile`, `run`, `unreadable`), `manager.rs`
  (`upsert` arm → `start_when_connected`; `protocol_header` → `Some(PROTOCOL_GFPS)`)
- Create: `crates/dc-api/tests/fixtures/gfps_buds_init_derived.txt`,
  `gfps_headphones_init_derived.txt`; Test: `crates/dc-api/tests/manager/gfps.rs` (+ one `mod`
  line in `tests/manager/main.rs`)

**Interfaces (produces):**
- `pub(crate) async fn run_gfps(link: Link, clock: Clock, state: watch::Sender<DeviceSnapshot>, commands: mpsc::Receiver<SessionCommand>) -> SessionEnd`
- `pub(crate) const REPLY_TIMEOUT: Duration = Duration::from_secs(5);`
- The session may change `link`, `battery`, `parts`, `class`, `firmware` and `gfps` (the module
  doc says so: `parts` and `class` are learned, call 2).

Behaviour (port header names `gfpsSocket.js` `processData` :48-78, `_parseData` :84-150,
`_initialize` :161-165, `gfpsDevice.js` `updateInitDevice` :59-85):
- Sends nothing on open. First battery: set parts/class, apply battery `Live`, send `08 11 00 00`
  once (call 5).
- `Level::Unknown` → `Error(NotReported)`; `Level::Invalid` → `Error(InvalidValue { what: "battery level", raw })`;
  a count change → every part `InvalidValue { what: "battery count" }` (call 2/3).
- `0x13`: `noise_control` = `Confirmed(state)` (or `InvalidValue` for `Unknown`), `noise_modes` =
  `settable.listed()`; `Snapshot` if it answers our GET within 5 s, else `Live`.
- Firmware and model ID `Live` when pushed; `NotReadYet` until then (call 8).
- Timeouts: battery parts and noise control `NoReply` 5 s after open with no battery; noise
  control `NoReply` 5 s after the GET with no `0x13`.
- `Refresh`: sends one GET (never while one is in flight, never before the first battery).
- Decode errors and `Unknown` are logged by group, code and length, change nothing (A8, A9).
- Drop: `make_stale`, `SessionEnd` as the other sessions.

- [ ] **Step 1: Fixtures.** Both `# provenance: derived-upstream`, `# upstream: gfpsSocket.js
  :48-165, c7d169b`, `# protocol: gfps`, `# address: 02:00:00:00:00:01`, names "Trail Buds" /
  "Desk Cans", and a `# note:` saying the levels, firmware and model ID are our synthetic inputs.
  `gfps_buds_init_derived.txt`:
  ```
  20 in 03 01 00 03 aa bb cc
  25 in 03 03 00 03 57 41 7f
  26 out 08 11 00 00
  60 in 08 13 00 04 01 e8 e8 08
  80 in 03 09 00 05 31 2e 32 2e 33
  ```
  `gfps_headphones_init_derived.txt`: `25 in 03 03 00 01 d2`, `26 out 08 11 00 00`, then no `0x13`.
- [ ] **Step 2: Write the failing tests** (`session/gfps/tests/reads.rs`; each with provenance):
  - `buds_init_reads_everything`: parts `[Left, Right, Case]`, class `Earbuds`, L 87% `Live`,
    R 65%, case `NotReported`, noise control `Confirmed(NoiseCancelling)` `Snapshot`, modes
    `[Off, Transparency, Adaptive, NoiseCancelling]`, firmware "1.2.3", model ID `0xaabbcc`.
  - `headphones_single_battery_and_no_anc_reply`: parts `[Single]`, class `Headphones`, 82%
    charging; noise control `NoReply` after 5 s (fixed clock + paused tokio time).
  - `nothing_sent_before_first_battery`: a link that sends only `08 13 …` → no `out` bytes, noise
    control `Live` from the push, battery `NotReadYet` until 5 s, then `NoReply`.
  - `battery_count_change_is_invalid`: a 1-byte battery after a 3-byte one.
  - `battery_unknown_and_above_100`: `0xff` → `NotReported`; `0x65` → `InvalidValue`.
  - `unknown_and_bad_frames_change_nothing`: an ACK and a 3-byte ANC notify between valid frames.
  - `refresh_sends_one_get`: two refreshes in a row → one `08 11 00 00`.
  - `drop_makes_everything_stale`: values `Stale { since }`, parts and class kept.
  - `tests/manager/gfps.rs`: `gfps_device_gets_a_session_on_replay` (the buds fixture through
    `DeviceManager`, link `Connected`, readings as above) and `protocol_header_is_gfps`.
- [ ] **Step 3:** FAIL. **Step 4:** implement. **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: GFPS session init and reads`.

### Task 7: GFPS session: confirmed noise-control writes

Depends on Task 6.

**Files:**
- Create: `crates/dc-api/src/session/gfps/write.rs`, `session/gfps/tests/writes.rs`

**Interfaces:** `Setting::Gfps(GfpsSetting::NoiseControl(AncState))` handled by the GFPS session;
every other `Setting` → `FeatureNotOnModel`.

Rules (call 4): the write needs a `0x13` from this link (`StateUnknown` otherwise), a settable
target (`FeatureNotOnModel`), a known target (`InvalidValue`), no write in flight (`WritePending`);
then `Pending`, one SET, 5 s for a `0x13`.

- [ ] **Step 1: Write the failing tests** (bytes derived-upstream `sendAncState` :167-188):
  - `write_confirmed_by_notify`: after the buds init, set `Transparency` → sends
    `08 12 00 04 01 e8 e8 80`; reply `08 13 00 04 01 e8 e8 80` → `WriteOutcome::Confirmed`,
    reading `Confirmed(Transparency)` `Live`; `Pending` in between.
  - `write_before_notify_is_refused_and_sends_nothing`: headphones fixture (no `0x13`) →
    `StateUnknown`, no `out` bytes.
  - `write_to_unsettable_mode_is_refused`: notify with settable `28`, set `Adaptive` →
    `FeatureNotOnModel`, nothing sent.
  - `other_state_is_not_confirmed`: reply state `08` → `NotConfirmed`, shows
    `NotConfirmed { requested: Transparency, last_confirmed: NoiseCancelling }`.
  - `silence_is_not_confirmed_and_not_resent`: 5 s silence → `NotConfirmed`; exactly one SET sent.
  - `second_write_while_pending`: → `WritePending`.
  - `write_after_reconnect_needs_a_new_notify`: drop and reopen; set before the new `0x13` →
    `StateUnknown` (the last link's bytes are never echoed).
  - `non_gfps_setting_is_not_on_model`: `Setting::Dsee(true)` → `FeatureNotOnModel`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: GFPS noise control writes, confirmed by the device`.

### Task 8: CLI

Depends on Task 7.

**Files:**
- Create: `crates/dc-cli/src/args_gfps.rs` (`GfpsChange`), `crates/dc-cli/src/render_gfps.rs`
- Modify (shared, one line or arm each): `args.rs`, `main.rs`, `render.rs`, `select.rs`
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <device> fast-pair-noise off|transparency|adaptive|anc`. The name is prefixed so it
  cannot collide with Galaxy's `noise-control` or another brand's flattened subcommand; re-check
  against `brand-*` branches at merge. Risk `Write`, no confirmation prompt (no sensitive action
  in this plan).
- Status labels, stable for `watch`: `Noise control`, `Noise control modes`, `Fast Pair model ID`.
  Battery and firmware keep the shared lines. Model ID shows as `0xAABBCC`.
- `render::busy` arm: "Another app is using the device's control channel; close it and try again"
  (same wording as Galaxy's, it must not name `sonyd`).
- `select.rs`: `gfps_settled` (noise control, modes, model ID not waiting) and the
  `write_pending` clause.

- [ ] **Step 1: Write failing tests:**
  - `gfps_status_shows_every_reading_with_freshness` (buds fixture via `--replay`)
  - `gfps_set_noise_confirmed` and `gfps_set_unsettable_exits_1`
  - `gfps_set_not_confirmed_exits_3` (the existing not-confirmed exit code)
  - `sony_status_output_unchanged`, `galaxy_status_output_unchanged` (existing goldens, byte for byte)
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: GFPS status and fast-pair-noise`.

### Task 9: App listing check

Depends on Task 5. Runs in parallel with Tasks 6 to 8. No new screen (rule F6).

**Files:** Test only, unless a test fails: `crates/dc-app/src/view/device.rs` tests (or the
existing `egui_kittest` home/device tests).

Expected without code: a GFPS snapshot has `galaxy: None`, `settings: CliOnly`, brand `None`, so
the app routes it to the headphones page, labels it "Fast Pair device", shows battery parts and
link, and shows `NOT_IN_APP_YET` with no control (`device.rs:620-631`, `:657-662`).

- [ ] **Step 1:** Write `gfps_device_lists_battery_and_cli_notice`: a GFPS snapshot with three
  battery parts → `model_label` "Fast Pair device", `settings_in_app` false, `settings_notice`
  `Some(NOT_IN_APP_YET)`, art `Earbuds`; with class `None` → art `Mic` (the mock's generic art).
- [ ] **Step 2:** Run. If it passes, commit the test alone. If the page shows the Sony
  `Unsupported` rows or anything the mock does not have for a CLI-only device, the fix is one
  small change in `view/` limited to hiding them, with a screenshot beside the Sony v2 CLI-only
  state (rule F7). Commit `dc-app: list Fast Pair devices with the CLI-only notice`.

### Task 10: Docs

Depends on Task 8 for the CLI names; the rest can be drafted in parallel.

**Files:** `docs/brands.md`, `docs/devices.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`,
`CHANGELOG.md`.

- [ ] **Step 1:** `brands.md`: the Google Fast Pair row → `Supported (Untested)`, protocol source
  `BudsLink gfps/ at c7d169b`, models "any device advertising the Fast Pair message stream that no
  brand module claims; battery, noise control, firmware, model ID in `dc`; app lists battery and
  link only". Add one sentence under the table: "A device that matches a brand module and Fast
  Pair is handled by the brand module (plan `2026-11-30-brand-gfps`, Recognition)."
- [ ] **Step 2:** `devices.md`: one row `Headphones/Earbuds | Fast Pair (any maker) | Fast Pair
  device | 🟡 | — | — | | | not tested on hardware; dc only` and a "Hardware checklist: Fast Pair
  device (Linux)" section with the Task 12 steps.
- [ ] **Step 3:** `upstream-sync.md`: a `gfps` row in Brand modules (files, `c7d169b`), and
  deviation rows for calls 1 (none: matches upstream, noted), 2, 3, 4 (no optimistic toggle, no
  fallback bytes), 5 (timeouts), 7, 8 (firmware/model ID read), 10 (stream decoder), the
  Maestro skip, and the scrubber (local design).
- [ ] **Step 4:** `m1-follow-ups.md`: a "Fast Pair (plan `2026-11-30-brand-gfps`)" group: ACK/NAK
  decoding (derived-doc), remaining battery time, active components, ring/find behind a
  confirmation, falling back to GFPS for recognised-but-unported brand models (call 1), Windows
  and macOS transports, app screens after a mock.
- [ ] **Step 5:** `CHANGELOG.md`: add `## Unreleased` above `## 0.1.0` if absent (another brand may
  have added it; then add only the bullet) with "Added: Google Fast Pair message stream in `dc`:
  battery, noise control (confirmed writes), firmware and model ID for devices no brand module
  claims. Untested on hardware."
- [ ] **Step 6:** Commit `docs: Google Fast Pair status, deviations and checklist`.

### Task 11: Follow-up list check (reviewer)

Depends on Task 10. A fresh reviewer reads the diff of Tasks 1 to 10 against this plan's calls
and Review Focus, and confirms every "Not in this plan" item is in `m1-follow-ups.md`. No code.

### Task 12: Hardware check (owner)

The owner does this task, not an agent. Linux first, then Windows and macOS once their RFCOMM
transports exist.

- [ ] **Step 1: Precedence.** On the WH-1000XM4, run `bluetoothctl info` and note whether
  `df21fe2c-…` is listed. With it listed, `dc list` must still show the XM4 as Sony (Review
  Focus 1).
- [ ] **Step 2: A device no brand module claims** (see open question). `dc --trace-frames record
  <id> --out <scratch>/gfps.txt`. Note: does a battery arrive on connect, how many bytes, does a
  `0x13` answer the GET, do ACK frames (`ff 01`) appear?
- [ ] **Step 3: Write.** `dc set <id> fast-pair-noise transparency`: `Confirmed`, and the device
  audibly changes mode. Note whether the device pushes `0x13` after the SET (call 4 risk).
- [ ] **Step 4: Privacy.** Grep the recording for the address (text and both byte orders) and
  the device name; `dc record` reports `unmasked 0`.
- [ ] **Step 5: Observed fixture.** Commit it as `gfps_<model>_observed.txt` with
  `provenance: observed`, model, firmware, OS and date; add one replay test; mark the row
  Verified (Linux) in `devices.md`.

## Owner rulings (cross-brand, binding on this plan)

- CLI: settings of brands ported after Galaxy nest under the brand, `dc set <device> <brand> ...`.
  Fast Pair is `dc set <device> fast-pair noise-control off|transparency|adaptive|anc`.
- Precedence: a brand module always wins; Fast Pair is the last fallback (an unported Galaxy model
  that also advertises Fast Pair stays Galaxy); the Pixel Buds Maestro UUID is refused.
- No owner device: everything here is Untested until a contributor runs the hardware check.
