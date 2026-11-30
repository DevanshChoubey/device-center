# Xiaomi and Redmi earbuds: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A paired device that advertises the Xiaomi service UUID `0000fd2d-…` gets a running
session. The session passes the Xiaomi challenge handshake, learns the model from the VID/PID the
earbuds report, and `dc` shows battery (left, right, case), firmware and every setting upstream
implements for that model: noise control and its strengths, adaptive noise cancelling, EQ preset
and the ten-band custom EQ, gestures, the touch-and-hold noise-control cycle, auto answer, dual
connection, adaptive sound, low latency, immersive sound (with head tracking and scenes) and
in-ear state. `dc set` changes them. Every value carries its freshness, and a write counts as
applied only once the earbuds report the new value. The app lists the device with its battery
and says its settings are not in the app yet (use `dc`), as for Sony v2.

**Architecture:**
- `dc-protocol::xiaomi` is a new pure module: the `FE DC BA … EF` frame codec, the challenge
  handshake crypto (pure functions with derived test vectors), the model table keyed by VID/PID,
  the messages (device info, run info, status reports, config GET/SET/notify), and a `dc record`
  scrubber.
- `dc-transport` does not change. The control channel is `LinkProfile::Rfcomm` on the Xiaomi UUID,
  through the existing BlueZ `Profile1` path, as upstream's `SocketHandler` does
  (`socketByProfile.js`, `redmiBudsDevice.js:80`).
- `dc-api` gets a Xiaomi session (`session/xiaomi*`), a `Kind::Xiaomi`, a
  `SessionKind::Xiaomi`, the `DeviceSnapshot::xiaomi` field and a `Setting::Xiaomi` variant, as
  Galaxy did. The model is not known before connecting: the session fills `model` and `parts`
  once the earbuds report their VID/PID.
- `dc-cli` gets `dc set <device> xiaomi …` subcommands and status lines, in new files.
- `dc-app` gets no screen. A Xiaomi device is `SettingsSupport::CliOnly`; the only app edits are
  the match arms a new `Brand` variant needs.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest,
cargo-fuzz. No new dependencies (`getrandom` is already a `dc-api` dependency).

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`: §5.2 (one module per family,
`encode` plus a stateful `Decoder`, model tables as data), §5.4 (writes), §6 (tests), §8 M6 ("then
the rest"). Rules: `docs/engineering-rules.md`, especially A1, A3, A5, A6 and section G. Templates:
`docs/superpowers/plans/2026-11-30-galaxy-buds.md`, `docs/superpowers/plans/2026-11-30-sony-v2.md`.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Files, all under
`src/lib/devices/redmiBuds/` unless another path is given:
- `redmiBudsSocket.js` (framing, handshake flow, every GET/SET/parse). Line numbers below are in
  this file unless another file is named.
- `redmiBudsAuthenticator.js` (the handshake crypto, :1-180)
- `redmiBudsConfig.js` (model list order :36-69, `MessageType` :71-78, `Opcode` :80-91,
  `ConfigType` :93-112, `DeviceInfoRetType` :114-118)
- `redmiBudsDevice.js` (service UUID :20-25, strength map :280-284, the slider maths :657-665)
- `deviceConfigs/*.js` (32 models; `RedmiTemplate.js` is not in the list and is not ported)
- `src/lib/devices/deviceUtils.js` (`booleanFromByte` :9-18, `isValidByte` :20-22)
- `src/preferences/devices/redmiBuds/configureWindow.js` (EQ range ±6 and bands :317-320; the
  noise-cycle checkboxes :498-514) and `src/preferences/widgets/checkBoxesRowWidget.js` (cycle
  bitmask :103-117)

Clone the commit into a scratch directory outside the repo before writing protocol code:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `c9a8ba1`. Work on branch `brand-xiaomi` (integration branch); task PRs
target it.

**Parallel work:** ten other brand plans land in the same crates at the same time. Every shared
file below gets a one-line-ish additive edit (a variant, an arm, a `mod` line, a field, a table
row). No shared function is refactored by this plan.

## Models covered

All 32 models in `RedmiBudsModelList` (`redmiBudsConfig.js:36-69`) are recognised by VID/PID.
Upstream comments out the feature block of 26 of them (each file's `/* … */`, for example
`deviceConfigs/RedmiBuds5.js:12-93`), so upstream itself reads only battery and firmware on those.
We port what upstream runs, not what it comments out.

| Model (our name) | VID | PIDs | What is ported |
| --- | --- | --- | --- |
| Redmi Buds 3 Pro | 5A4D | EA0A, EA0B | battery, firmware, noise control (off / NC / transparency), named NC strength (low 01, mid 00, high 02, adaptive 03), transparency strength (regular 00, voice 01), dual connection, in-ear, auto answer, gestures double / triple / hold, noise cycle |
| Redmi Buds 5 Pro | 2717 | 506C, 506D, 506F | battery, firmware, EQ (standard, treble, bass, voice, custom) and custom EQ, noise control, adaptive NC, named NC strength (low 01, mid 00, high 02), transparency (regular, voice, ambient), in-ear, immersive (`0x4F`), low latency, adaptive sound, dual connection, auto answer, gestures single / double / triple / hold, noise cycle |
| Redmi Buds 6 Play | 2717 | 509B | battery, firmware, EQ (standard, treble, bass, voice, boost volume), low latency, gestures single / double / triple / hold |
| Redmi Buds 6 Pro | 2717 | 509D, 509E, 50AF | battery, firmware, EQ + custom EQ, noise control, adaptive NC, NC level 0-20, transparency (regular, voice, ambient), immersive with head tracking (`0x1D`) and scenes (`0x36`), in-ear, low latency, adaptive sound, dual connection, auto answer, gestures incl. swipe, noise cycle |
| Redmi Buds 8 Lite | 2717 | 50EE, 50EF | battery, firmware, EQ (standard, treble, bass, voice, boost volume, custom) + custom EQ, noise control (no strength), dual connection, gestures single / double / triple / hold, noise cycle |
| Redmi Buds 8 Pro (upstream name "Redmi Buds 6 Pro", call 9) | 2717 | 50E3, 50E5 | as Redmi Buds 6 Pro, without low latency |
| 26 others (battery and firmware only) | | | FlipBuds Pro (0001: 0000, 0001); Redmi AirDots 3 Pro (5A4D: EA03, EA0D); Redmi Buds 3 (2717: 5027, 502A, 5066); Redmi Buds 4 (5037, 505D); Redmi Buds 4 Active (5069, 505F); Redmi Buds 4 Pro (5A4D: EA0E, EA0F); Redmi Buds 5 (506A, 506B, 5075); Redmi Buds 6 (509F, 50A0); Redmi Buds 6 Active (5088, 5089); Redmi Buds 6 Lite (508A, 508B); Redmi Buds 6s (5095); Redmi Buds 7s (50B9; left bud only, call 10); Redmi Buds 8 (50F2); Redmi Buds 8 Active (50E1, 50E2); Redmi Buds SE (509A); Xiaomi Air SE (509C); Xiaomi Buds 3 (5026, 502B, 5066, 505E, 505A); Xiaomi Buds 3 Pro (5025); Xiaomi Buds 3T Pro (502D); Xiaomi Buds 4 (5044); Xiaomi Buds 4 Pro (5035, 2717, 503B); Xiaomi Buds 5 (5081, 5082); Xiaomi Buds 5 Pro (50AD, 50B4, 50AB, 50AC); Xiaomi Buds 6 (50EA); Xiaomi Open Wear (50B8, 50D7); Xiaomi Open Wear Pro (507F, 5080). VID is 2717 unless given |

**Not in this plan** (each is a follow-up row in Task 12):
- **Ring / find my buds** (`ConfigType.RING_MY_BUDS` 0x09, `setRingMyBuds` :1036-1049). Sensitive
  (rule A4, hearing risk) and it has no read-back, so a write could never be confirmed (A5). No
  encoder is written.
- **Serial number** (0x27, `_getSerial` :787-797). Not asked (privacy, as Galaxy's debug serial).
  A recording that contains one is masked (Task 5).
- **The 26 commented-out feature blocks.** Upstream does not run them; enabling one needs its own
  upstream sync or observed evidence.
- **Personalised ANC, adaptive chat, voice detection, adaptive volume** (`personalizeAnc`,
  `adaptiveChat`, `voiceDetection`, `ConfigType.ADAPTIVE_VOLUME`): flags or constants with no
  upstream GET/SET.
- **Media control on ear removal** (`ear-detection-mode`, `MediaController`): app behaviour, not a
  device setting. In-ear state is shown, nothing acts on it.
- **Model identification before connecting** (modalias, name hints): upstream identifies only by
  the VID/PID the earbuds report after the handshake. A hardware-checklist item asks whether the
  modalias carries the same VID/PID.
- **Windows and macOS.** The transport there is the existing `Unsupported`. App screens (mock
  first).

## Shared files

Every edit is additive. Each is listed again in the task that makes it.

| File | Edit | Task |
| --- | --- | --- |
| `crates/dc-protocol/src/lib.rs` | `pub mod xiaomi;` | 1 |
| `crates/dc-protocol/src/model.rs` | `pub const XIAOMI_UUID: Uuid128` | 3 |
| `fuzz/Cargo.toml` | one `[[bin]]` for `xiaomi_frame` | 1 |
| `crates/dc-core/src/device.rs` | `Brand::Xiaomi` | 6 |
| `crates/dc-api/src/lib.rs` | `mod xiaomi_snapshot;` and one `pub use` line | 6 |
| `crates/dc-api/src/snapshot.rs` | field `xiaomi: Option<XiaomiReadings>`, its `None` in `not_connected`, one `make_stale` line, `Setting::Xiaomi(XiaomiSetting)` | 6 |
| `crates/dc-api/src/session/sony_v1/write.rs`, `crates/dc-api/src/session/galaxy/write.rs` | one refusal arm each for `Setting::Xiaomi` | 6 |
| `crates/dc-api/src/session/mod.rs` | `pub(crate) mod xiaomi;` | 7 |
| `crates/dc-api/src/frames.rs` | `TapScrubber::Xiaomi` variant, its `push`/`finish` arms, one selection arm on `XIAOMI_UUID` | 5 |
| `crates/dc-api/src/manager.rs` | `Kind::Xiaomi`, an arm in `of`, `unreadable`, `snapshot`, `session_of`, `upsert`, `protocol_header`; `ManagerConfig::challenge` field and its default | 9 |
| `crates/dc-api/src/manager/supervisor.rs` | `SessionKind::Xiaomi` and one arm in `profile`, `run`, `unreadable` | 9 |
| `crates/dc-api/src/testing.rs` | fixture header `brand: xiaomi`; `pub fn replay_challenge(text) -> Option<[u8; 16]>` | 9 |
| `crates/dc-cli/src/main.rs` | `mod args_xiaomi; mod render_xiaomi;`, one `Change` arm, one `confirmed_value` arm | 10 |
| `crates/dc-cli/src/args.rs` | `Change::Xiaomi(XiaomiChange)` | 10 |
| `crates/dc-cli/src/render.rs` | `if let Some(x) = &s.xiaomi` branch beside the Galaxy one | 10 |
| `crates/dc-cli/src/app.rs` | `start_replay` sets `ManagerConfig::challenge` from the replayed fixtures | 10 |
| `crates/dc-cli/src/pair.rs` | `Brand::Xiaomi => "Xiaomi"` | 6 |
| `crates/dc-app/src/view/device.rs` | `Brand::Xiaomi => "Xiaomi"` in `brand_label` | 6 |
| `crates/dc-app/src/view/add.rs` | `Brand::Xiaomi` arms in `art` and `tone` | 6 |
| `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`, `CHANGELOG.md` | rows | 1, 3, 4, 6, 9, 12 |

**Cross-brand precedence (integration reviewer):** a Xiaomi/Redmi device may also advertise the
Google Fast Pair UUID (the GFPS plan). This plan puts the `XIAOMI_UUID` check in `Kind::of` after
Galaxy and before Sony. Owner ruling (cross-brand rule): **a brand module always wins over Fast
Pair**, so if the GFPS plan also lands a UUID check, the Xiaomi check comes before it. Test: Task 9
`xiaomi_uuid_wins_over_other_families`.

## Owner rulings (2026-11-30)

- Brand label "Xiaomi" and model labels without a repeated "Xiaomi " (call 9): accepted.
- Handshake vectors are derived-upstream only because they are reproducible: the generator script
  is committed (Task 2, Step 1) and cited in each vector's provenance comment.
- The 26 battery-and-firmware-only models: accepted.
- Ring / find my buds: deferred (no read-back, so never confirmable under rule A5).
- Xiaomi UUID wins over Fast Pair: brand module always wins.
- Status Untested; the `docs/devices.md` first-capture checklist stays (Task 12).
- CLI convention across brands: brand settings nest as `dc set <device> xiaomi …` (Task 10).

## Calls made in this plan (owner to check)

1. **How a write is confirmed.** Upstream sends `SET_CONFIG` and checks nothing.
   - We send the SET once. A `F2` response (if any) is decoded and logged, never taken as
     confirmation: it carries no value.
   - 250 ms after the SET (upstream's request pacing, :105) we send the GET for the same config
     type. The write is `Confirmed` only if, within 3 s of the SET, the GET reply or a matching
     push (`F4` notify or `0E` report for noise control) reports exactly the requested value.
     Otherwise it is `NotConfirmed`, shows the last confirmed value, and is never re-sent.
2. **Replies are matched by opcode and config type, not by sequence number.**
   - Upstream's own completion check is dead code: `msg.type !== RESPONSE || msg.type !==
     EARBUDS_RESPONSE` is always true (:118), so upstream never matched a sequence number and paced
     every request on its 250 ms timeout instead.
   - We pace GETs the same way (next GET when the reply arrives or 250 ms pass). A late reply is
     still applied, as a snapshot at its arrival time.
   - A reading still unanswered 1 s after the last init GET is `Error(NoReply)`. Config GETs are
     asked once; device info is asked up to five times, 300 ms apart (`_getInfo` :284-309).
   - The sequence number is still decoded and logged. Hardware checklist: does the device echo it?
3. **The handshake is strict.** Upstream's flow (`postConnectInitialization` :57-61,
   `_handleAuthentication` :236-282):
   - We send `C4 50 [01 ‖ challenge]`. The earbuds' `04/07 50 [01 ‖ resp]` must equal
     `challenge_response(challenge)`; then we send `C4 51 [01 00]`.
   - Whenever the earbuds send their own `50` request, we answer `04 50 [01 ‖ challenge_response(theirs)]`
     with their sequence number.
   - When the earbuds send a `51` request, we answer `04 51 [01]` and start device info.
   - A wrong response: upstream logs "Authentication Not Valid" and stalls silently. We set every
     reading to `Error(InvalidValue { what: "handshake reply", raw: 0 })` and the session idles,
     with no retry. No reply within 5 s of our challenge (or of our confirm, for the earbuds' `51`):
     every reading is `Error(NoReply)`, idle.
4. **The challenge is random per link, fixed under replay.** `ManagerConfig::challenge` is
   `ChallengeSource::Random` by default (16 bytes from `getrandom` per link, as upstream reads
   `/dev/urandom`, `redmiBudsAuthenticator.js:169-175`) and `Fixed([u8; 16])` for tests and
   `dc --replay`. The replay helper reads the challenge from the fixture's first `out` frame, so
   `dc record` output replays with no new header. A `getrandom` failure closes the link before
   any byte is sent; every reading is `Unsupported { reason: "the system random source failed" }`.
5. **The model comes from the device, not the OS.**
   - Before the earbuds report their VID/PID the snapshot has `brand: Some(Xiaomi)`,
     `class: Some(Earbuds)` (every upstream entry is earbuds), `model: None`, `parts: []`.
   - The model, once identified, stays on the device entry across links: it is identity, not a
     reading, so it does not go stale (rule A2 is about readings).
   - A VID/PID that is in no table entry: model stays `None`; firmware (which the same reply
     carries) is shown; every other reading is
     `Unsupported { reason: "this Xiaomi or Redmi model is not in device-center's model table" }`.
     Upstream ignores the battery then too (`updateBatteryProps` :495-496).
   - Lookup is the first entry in upstream list order whose VID and PID lists both match
     (`_parseVidPID` :419-420). So PID 5066 is Redmi Buds 3, never Xiaomi Buds 3 (both list it),
     and Xiaomi Buds 4 Pro's PID 2717 is kept as upstream has it.
6. **Noise-control writes need a known strength.**
   - The SET is `[mode, strength]` (`setNoiseControl` :684-687). Upstream sends the last strength
     it saw for that mode, or `00` if it saw none (`redmiBudsDevice.js:280-284`, :618).
   - We send `00` for Off and for a mode the model has no strength for (same as upstream).
   - For a mode with a strength: the strength given in the setting, else the last confirmed
     strength for that mode on this link, else the write is refused with
     `StateUnknown { feature: "noise-cancelling strength" | "transparency strength" }` before any
     byte is sent. `dc` then says to pass `--strength`. We never send a strength the user did not
     choose or the device did not report.
7. **Values upstream drops are typed, never "unchanged".**
   - A bool byte outside `00/01`: `InvalidValue` (upstream returns, `booleanFromByte` null).
   - An EQ preset, strength, gesture action or scene byte outside the model's set: `Unknown(raw)`
     (rule A3). Upstream drops the EQ byte (`isValidByte`, :721) and ignores the rest.
   - A battery level above 100 (after `& 0x7F`): `InvalidValue`. `0xFF` is `NotReported` (upstream
     "disconnected", :370-373). Level 0 is 0%, as upstream.
   - Spatial state `0x1D` other than `02/03/0B`: `Unknown(raw)` (upstream treats it as off,
     :892-894).
   - A noise-cycle byte with a bit above bit 2, or fewer than two bits set: `InvalidValue`
     (`checkBoxesRowWidget.js:103-117`, `minRequired: 2` `configureWindow.js:514`).
8. **Reads upstream skips or gets wrong.**
   - Adaptive NC is read with GET `0x25`. Upstream's `_getAdaptiveNC` asks `0x0B` (ANC) by mistake
     (:689-691) while `setAdaptiveNC` writes `0x25` (:702-705) and the reply parser expects
     `0x25` (:601-603). Deviation; reported upstream; hardware-checklist item.
   - Noise control is read with GET `0x0B` on every model with `noiseControl`. Upstream asks only
     when the model also has a strength (:343-346), so it never asks on the Redmi Buds 8 Lite.
     Deviation.
   - The serial number is not asked (privacy).
9. **Model names drop the "Xiaomi " prefix**, because the app and CLI print
   "`<brand label> <model>`" and the brand label is "Xiaomi": "Xiaomi Buds 5" is stored as
   "Buds 5" and shows as "Xiaomi Buds 5"; "Redmi Buds 6 Pro" shows as "Xiaomi Redmi Buds 6 Pro";
   "FlipBuds Pro" as "Xiaomi FlipBuds Pro". `RedmiBuds8Pro.js:4` names itself "Redmi Buds 6 Pro"
   (a copy-paste slip in a file whose PIDs differ); we name it "Redmi Buds 8 Pro".
   `XiaomiOpenWear.js:4` "Xiaomi open Wear" becomes "Open Wear". Deviation rows. The label
   "Xiaomi" is accepted by the owner (rulings above).
10. **Redmi Buds 7s reports the left bud only.** Its config has no `batteryMutiple` or
    `batteryCase` (they are inside its comment block, `RedmiBuds7s.js:9-92`), so upstream shows
    battery 1 as the device's battery. Battery 1 is the left bud (`_parseBatteryInfo` :387), so
    its parts are `[Left]`, never `Single`. Deviation.
11. **Status pushes are acknowledged only after init.** Upstream answers a `0E` report or `F4`
    notify with an empty `04` response only once its init queue has drained
    (`_allowStatusNotifyConfigRsp`, :92-95, :212-226). We do the same: pushes are applied at once
    and acknowledged once the last init GET has been sent.
12. **Frames are parsed exactly.** Length field `L` must be ≥ 1 on a request (type bit 7 set) and
    ≥ 2 on a response; total length is `L + 8`; the last byte must be `EF`. A frame over
    `MAX_FRAME_BYTES` (1032: `L ≤ 1024`) is `TooLong` and the decoder resyncs. Upstream has no cap.
    The first two bytes of a `GET_CONFIG` reply payload are ignored, as upstream does (:566-567);
    whether byte 0 is a length is a hardware-checklist item.

## Global Constraints

- **Library crates:** no `unwrap`/`expect`/`panic!`/indexing/slicing/`todo!`; `thiserror`
  errors; every public item documented; no `f32`/`f64` (the NC level is an integer 0..=max, never
  a percentage); no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates, no randomness: `challenge_response`
  takes the challenge as an argument.
- **No change to `dc-transport`.** No new dependencies.
- **Privacy:** only `dc-transport` and `dc-api` see a Bluetooth address. Logs use
  `DeviceId::short()`, never an address, a name or a serial number. VID/PID and firmware may be
  logged at debug. No raw frames in logs unless `--trace-frames`.
- **Provenance:** every expected value in a test carries a comment in one of these forms:
  - `// derived-upstream: <file>:<lines or function>, c7d169b`, with ", computed by hand from the
    algorithm" for bytes worked out by hand, or ", computed by `fixtures/xiaomi/gen_auth_vectors.mjs`
    (the upstream function under Node, Gio import removed)" for the handshake vectors.
  - `// derived-doc: …` or `// observed: …`. Our own output is never an expected value.
- **Synthetic inputs:** the values in the derived fixtures (battery levels, modes, firmware bytes,
  the challenges) are inputs chosen by us. Each fixture header says so.
- **Test data:** addresses `02:00:00:xx:xx:xx`; names "Studio Buds", "Pocket Buds".
- **Writes:** applied only on device confirmation (call 1); never re-sent; never built from a stale
  or unknown value (call 6).
- **Ported files** start with a header naming the upstream file(s) and `c7d169b`, with the
  upstream copyright line, as `galaxy/frame.rs` does.
- **Interface changes** to `dc-protocol`, `dc-core` and `dc-api` get a row in
  `docs/interface-requests.md` (rule C8) in the task that makes them.
- **Gates before every commit:** `cargo fmt --check`;
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
  `cargo nextest run --workspace`; `cargo deny check`;
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`. (Locally the targeted crate's
  tests and clippy; the full gates run on each task's PR.)
- **Tests:** new behaviour starts with a failing test. Never delete, ignore or loosen a test.
- **Commits:** `git commit -s`, as DevanshChoubey, no co-author trailer.

## Review Focus

1. **A handshake reply that does not match, or none.** No device-info request is ever sent; every
   reading is the typed error of call 3; the session idles and does not reopen by itself. Owner:
   Task 7 `bad_handshake_reply_reads_nothing`, `no_handshake_reply_is_no_reply`.
2. **A VID/PID in no table entry, or one two entries list (5066).** Unknown: model `None`,
   firmware shown, the rest `Unsupported` with the exact reason, no config GET sent. 5066: Redmi
   Buds 3. Owner: Task 3 `duplicate_pid_takes_the_first_entry`, Task 7
   `unknown_model_reads_only_firmware`.
3. **A noise-control write whose strength is not known**, or a GET reply that still holds the old
   value. Refused before any byte (call 6); `NotConfirmed` with the old value shown and nothing
   re-sent. Owner: Task 8 `transparency_without_known_strength_is_refused`,
   `old_value_in_read_back_is_not_confirmed`.
4. **A frame with `EF` inside its payload, a length that runs past the buffer, or a missing
   trailer.** The decoder uses the length, waits for more bytes, and on a missing trailer resyncs
   at the next `FE DC BA`. Owner: Task 1 `trailer_byte_inside_payload`, `missing_trailer_resyncs`.
5. **A recording of a session that pushed a serial-number reply or an unknown opcode.** The
   scrubbed output contains neither payload. Owner: Task 5 `serial_reply_is_masked`,
   `unknown_opcode_payload_is_masked`.

---

### Task 1: dc-protocol: Xiaomi frame codec and fuzz target

**Depends on:** nothing. Runs in parallel with Tasks 2 and 3.

**Files:**
- Create: `crates/dc-protocol/src/xiaomi/mod.rs`, `crates/dc-protocol/src/xiaomi/frame.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod xiaomi;`)
- Create: `fuzz/fuzz_targets/xiaomi_frame.rs`; modify `fuzz/Cargo.toml` (one `[[bin]]`)
- Test: `frame.rs` tests and proptests

**Interfaces:**
- `pub struct Frame { pub kind: u8, pub opcode: u8, pub status: Option<u8>, pub seq: u8, pub payload: Vec<u8> }`.
  `status` is `Some` exactly when `kind & 0x80 == 0` (a response).
- `pub fn is_request(kind: u8) -> bool` (`kind & 0x80 != 0`, :135, :182).
- `pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError>` (`_encode` :134-147):
  `FE DC BA kind opcode L_hi L_lo [status] seq payload EF`, `L = payload.len() + 1` (request) or
  `+ 2` (response). `status` must match `is_request` (else `StatusMismatch`); `L > 1024` is
  `PayloadTooLong`.
- `pub fn decode_frame(raw: &[u8]) -> Result<Frame, FrameError>`: exactly one frame.
- `pub struct Decoder` with `new()`, `push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>`
  and `skipped(&self) -> usize` (same shape as `galaxy::frame::Decoder`; no `next`).
- `pub enum FrameError { BadLength { len: u16 }, NoTrailer, TooLong { len: u16 }, PayloadTooLong, StatusMismatch }`.
- `pub const MAX_FRAME_BYTES: usize = 1032`.
- Decoder rules (`_extractMessage` :149-177, `_parseMessage` :179-189, call 12): bytes before
  `FE DC BA` are skipped and counted; the frame needs 7 bytes to know `L`; total `L + 8`; wait while
  short; last byte not `EF` → `NoTrailer`, then resume scanning one byte after that header; too
  small `L` → `BadLength`; `L > 1024` → `TooLong`, resync. Never panics, never allocates beyond
  `MAX_FRAME_BYTES` per pending frame.

- [ ] **Step 1: Write the failing tests.** Expected bytes:
  `// derived-upstream: redmiBudsSocket.js _encode (:134-147), c7d169b, computed by hand from the algorithm`.
  - `encodes_reference_frames`:

    | Frame | Bytes |
    | --- | --- |
    | request `C4 02` seq 02, `FF FF FF FF` (device info, :311-315) | `fe dc ba c4 02 00 05 02 ff ff ff ff ef` |
    | request `C4 51` seq 01, `01 00` (auth confirm, :251-252) | `fe dc ba c4 51 00 03 01 01 00 ef` |
    | request `C4 F3` seq 08, `00 0b` (GET ANC, :642-645) | `fe dc ba c4 f3 00 03 08 00 0b ef` |
    | request `C4 F2` seq 14, `04 00 0b 01 05` (SET ANC, :647-652) | `fe dc ba c4 f2 00 06 14 04 00 0b 01 05 ef` |
    | response `04 0E` status 00 seq 30, empty (status ack, :213) | `fe dc ba 04 0e 00 02 00 30 ef` |
    | response `04 51` status 00 seq 21, `01` (:274-275) | `fe dc ba 04 51 00 03 00 21 01 ef` |

  - `decodes_response_with_status`: `fe dc ba 04 f3 00 07 00 08 04 00 0b 01 0a ef` → kind 04,
    opcode F3, status `Some(0)`, seq 08, payload `04 00 0b 01 0a`.
  - `decodes_request_without_status`: `fe dc ba c7 0e 00 06 30 04 00 4b 4b e4 ef` → status
    `None`, seq 30, payload `04 00 4b 4b e4`.
  - `trailer_byte_inside_payload`: the device challenge frame
    `fe dc ba c0 50 00 12 20 01 0f 1f 2f 3f 4f 5f 6f 7f 8f 9f af bf cf df ef ff ef` (payload holds
    `ef`) decodes to one frame with a 17-byte payload.
  - `missing_trailer_resyncs`: a frame with its last byte changed to `00`, then the device-info
    request → `NoTrailer`, then the device-info frame.
  - `split_across_pushes`: the 27-byte auth response from Task 2, one byte per push → one frame.
  - `garbage_before_header_is_skipped`: `00 fe dc 11` + a frame → one frame, `skipped() == 4`.
  - `length_too_small_is_bad_length`: request with `L = 0`; response with `L = 1`.
  - `oversized_length_is_too_long`: `fe dc ba c4 f3 04 01 …` → `TooLong { len: 1025 }`.
  - proptest `round_trip`: any kind, opcode, seq and payload up to 1023 bytes (status chosen by
    `is_request`) encodes and decodes to itself, also when split at any point.
  - proptest `never_panics`: arbitrary bytes in arbitrary chunks.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol xiaomi` → FAIL (module missing).
- [ ] **Step 3:** Implement, with the port header naming `redmiBudsSocket.js` and `c7d169b`.
- [ ] **Step 4:** PASS; clippy on `dc-protocol`; `cargo +nightly fuzz build xiaomi_frame` and a
  60 s run with no crash. Add the `docs/interface-requests.md` row for `dc-protocol::xiaomi::frame`.
- [ ] **Step 5:** Commit `dc-protocol: Xiaomi frame codec and fuzz target`.

### Task 2: dc-protocol: handshake crypto

**Depends on:** Task 1's `xiaomi/mod.rs` only (a one-line `pub mod auth;`). Runs in parallel with
Tasks 1 and 3; whichever lands second adds its `mod` line.

**Files:**
- Create: `crates/dc-protocol/src/xiaomi/auth.rs`
- Create: `fixtures/xiaomi/gen_auth_vectors.mjs` (the vector generator, committed so the vectors are
  reproducible)
- Test: `auth.rs` tests

**Interfaces:**
- `pub fn challenge_response(challenge: &[u8; 16]) -> [u8; 16]`
  (`computeChallengeResponse` :177-180: `encrypt(SEQ, keySchedule(challenge))`).
- Private: `SEQ` :6-11, `PATTERN = 0x9999` :4, `COEFFICIENTS` :13-30, `EXP_TAB` :33-50,
  `LOG_TAB` :52-69, `BIAS_MATRIX` :71-88 (all `redmiBudsAuthenticator.js`), copied exactly as
  `const` arrays; `fn key_schedule(&[u8; 16]) -> [[u8; 16]; 17]` (:92-114); `fn encrypt` (:117-167).
  All arithmetic is `wrapping_*` on `u8`; all indexing through `get`/iterators or fixed-size arrays
  indexed by loop counters over `0..16` (clippy `indexing_slicing` is denied: use `zip`/`iter_mut`).
- JS precedence notes for the porter, checked against the source:
  - `(v >>> 5 | v << 3 & 0xFF) & 0xFF` (:104) is `v.rotate_left(3)`.
  - `register[(round + i) % 17] + BIAS_MATRIX[round - 1][i] & 0xFF` (:108) is
    `wrapping_add`.
  - The first key is the challenge with byte 15 XOR `06` (:93-95). The 17-byte register is the
    first key plus the XOR of its 16 bytes (:97-99).
  - Bit `i` of `PATTERN` picks XOR/EXP (set) or ADD/LOG (clear) per byte; the round-2 pre-mix
    (:121-128) uses the plaintext `SEQ`.

- [ ] **Step 1: Commit the vector generator.** `fixtures/xiaomi/gen_auth_vectors.mjs`:
  - Header: `SPDX-License-Identifier: GPL-3.0-or-later`, the upstream licence notice, and
    "Generated from BudsLink `src/lib/devices/redmiBuds/redmiBudsAuthenticator.js` at
    `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`; only the `Gio` import and the `getRandomChallenge` helper
    (:2, :169-175) are removed; every table and function is copied unchanged".
  - Body: the upstream tables, `keySchedule`, `encrypt` and `computeChallengeResponse` verbatim,
    then a loop that prints `challenge response` in hex for the four challenges below.
  - Run: `node fixtures/xiaomi/gen_auth_vectors.mjs` (plain Node, no packages; `.mjs` because upstream is an ES module). Its output must equal
    the table below byte for byte; paste the run command and Node version into the commit message.
  - A short `fixtures/xiaomi/README.md` line says what the script is and how to rerun it. It is not
    run by CI (no Node in the gates); the Rust tests hold the values.
  - `docs/upstream-sync.md` (Task 12) lists the script as a ported file, so an upstream sync reruns it.
- [ ] **Step 2: Write the failing tests.** Each vector:
  `// derived-upstream: redmiBudsAuthenticator.js computeChallengeResponse (:177-180), c7d169b, computed by fixtures/xiaomi/gen_auth_vectors.mjs`.
  - `response_vectors`:

    | Challenge | Response |
    | --- | --- |
    | `00` ×16 | `bc a5 90 5b c8 49 39 2e 7b f9 fd cd c5 70 ef 77` |
    | `00 01 02 … 0f` | `87 13 91 3c 41 43 4e 09 1c ad 79 4a 1b 5d 95 c4` |
    | `ff` ×16 | `f2 62 49 f9 a7 bc 42 73 1f eb 94 5f d9 e8 d0 6f` |
    | `0f 1f 2f … ff` | `54 ef b0 ee 9f 54 13 ba c3 65 a8 de ff 39 4e f1` |

  - `first_round_key_is_challenge_with_byte_15_flipped`: `key_schedule([0; 16])[0]` is fifteen
    `00` then `06` (`// derived-upstream: … :93-95, computed by hand`).
  - `tables_match_upstream_spot_checks`: `EXP_TAB[0] == 0x01`, `EXP_TAB[255] == 0x28`,
    `LOG_TAB[1] == 0x00`, `LOG_TAB[0] == 0x80`, `BIAS_MATRIX[15][0] == 0x88` (:34, :49, :53, :87).
    The tables are inverse: `LOG_TAB[EXP_TAB[i]] == i` for every `i` (a property of the upstream
    tables, checked by reading them, not by our code).
  - proptest `deterministic`: any challenge gives the same response twice.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the port header naming
  `redmiBudsAuthenticator.js`.
- [ ] **Step 5:** PASS; clippy. Interface-requests row for `xiaomi::auth::challenge_response`.
- [ ] **Step 6:** Commit `dc-protocol: Xiaomi handshake response (pure, reproducible vectors)`.

### Task 3: dc-protocol: model table, caps and the Xiaomi UUID

**Depends on:** nothing (adds its own `pub mod models;` line). Parallel with Tasks 1-2.

**Files:**
- Create: `crates/dc-protocol/src/xiaomi/models.rs`
- Modify: `crates/dc-protocol/src/model.rs` (one constant)
- Test: `models.rs` tests

**Interfaces:**
- In `model.rs`: `pub const XIAOMI_UUID: Uuid128` = `0000fd2d-0000-1000-8000-00805f9b34fb`
  (`redmiBudsDevice.js:20`).
- Value enums (open device values keep `Unknown(u8)`):
  - `pub enum NoiseMode { Off, NoiseCancelling, Transparency, Unknown(u8) }`
  - `pub enum NcLevel { Low, Mid, High, Adaptive, Unknown(u8) }`
  - `pub enum TransparencyLevel { Regular, Voice, Ambient, Unknown(u8) }`
  - `pub enum XiaomiEq { Standard, Voice, Bass, Treble, BoostVolume, Custom, Classic, Legendary, SoothingBoost, Harman, HarmanMaster, Standard2, Outdoor, Underwater, Balanced, Unknown(u8) }`
    with the codes 00, 01, 05, 06, 07, 0A, 0B, 0C, 0D, 0E, 0F, 10, 11, 12, 15
    (`RedmiTemplate.js:132-148`; every config uses these same codes).
  - `pub enum GestureKind { Single, Double, Triple, Hold, Swipe }` with wire types 04, 01, 02, 03,
    05 (`gestureTypes`, for example `RedmiBuds6Pro.js:59-65`).
  - `pub enum GestureAction { NoAction, PlayPause, SkipBack, SkipForward, VolumeUp, VolumeDown, GameMode, TakePhoto, VoiceAssistant, NoiseControl, ChangeVolume, Unknown(u8) }`.
    The byte is per model and kind (single's `no-action` is 08, hold's `no-action` is 00, the
    6 Play's single `voice-assistant` is 00), so there is no global code.
  - `pub enum SpatialScene { Standard, Music, Video, Game, Audiobooks, Unknown(u8) }`, codes 01-05
    (`RedmiBuds6Pro.js:40-46`).
- `pub struct CodeTable<T: 'static>(pub &'static [(u8, T)])` with `fn value(&self, raw: u8) -> T`
  (`Unknown(raw)` when absent: the trait bound is a small `pub trait Open { fn unknown(raw: u8) -> Self; }`)
  and `fn raw(&self, value: T) -> Option<u8>`. Order is upstream's (it is the order `dc` lists).
- `pub enum NcStrength { None, Named(CodeTable<NcLevel>), Level { max: u8 } }`
  (`noiseCancellationStrength` vs `ancLevel`).
- `pub enum Immersive { None, Plain, HeadTracking { scenes: Option<CodeTable<SpatialScene>> } }`
  (`immersiveSound`, `headTracking`, `spatialAudioScenes`).
- `pub struct XiaomiCaps` (one field per upstream flag the 32 configs run, each documented with
  its upstream name): `noise_modes: CodeTable<NoiseMode>`, `nc_strength: NcStrength`,
  `transparency: CodeTable<TransparencyLevel>` (empty = none), `adaptive_nc: bool`,
  `eq: CodeTable<XiaomiEq>` (empty = none; `custom_eq()` is `eq` containing `Custom`),
  `gestures: &'static [(GestureKind, CodeTable<GestureAction>)]`, `noise_cycle: bool`
  (`noiseControlModes`), `auto_answer`, `dual_connection`, `adaptive_sound`, `low_latency`,
  `in_ear: bool`, `immersive: Immersive`. `XiaomiCaps::BATTERY_ONLY` is the all-empty value.
- `pub struct XiaomiModel { pub name: &'static str, pub vid: &'static [u16], pub pids: &'static [u16], pub parts: &'static [Part], pub caps: XiaomiCaps }`.
- `pub static XIAOMI_MODELS: [XiaomiModel; 32]` in upstream list order (`redmiBudsConfig.js:36-69`).
- `pub fn model_for(vid: u16, pid: u16) -> Option<&'static XiaomiModel>`: first entry whose `vid`
  and `pids` both contain the pair (`_parseVidPID` :419-420).
- Parts: `[Left, Right, Case]` for every `batteryMutiple` + `batteryCase` model; `[Left]` for the
  Redmi Buds 7s (call 10).

- [ ] **Step 1: Write the failing tests**, each citing its config file:
  - `table_order_and_names`: 32 entries; names in upstream order with call 9 applied (index 0
    "FlipBuds Pro", 19 "Redmi Buds 8 Pro", 22 "Buds 3", 30 "Open Wear", 31 "Open Wear Pro").
  - `ids_match_upstream`: one assertion per entry, VID and PID lists exactly as the table in
    "Models covered".
  - `duplicate_pid_takes_the_first_entry`: `model_for(0x2717, 0x5066)` is "Redmi Buds 3"
    (`RedmiBuds3.js:7`, `XiaomiBuds3.js:7`, list order :39 before :59).
  - `buds4pro_keeps_pid_2717`: `model_for(0x2717, 0x2717)` is "Buds 4 Pro" (`XiaomiBuds4Pro.js:7`).
  - `vid_must_match_too`: `model_for(0x2717, 0xEA0A)` is `None`; `model_for(0x5A4D, 0xEA0A)` is
    "Redmi Buds 3 Pro".
  - `unknown_pid_is_none`: `model_for(0x2717, 0xFFF1)` is `None` (the template's PID is not listed).
  - `redmi_buds_6_pro_caps`: every field per `RedmiBuds6Pro.js:13-115`: EQ order standard,
    treble, bass, voice, custom; modes off 00, NC 01, transparency 02; `adaptive_nc`;
    `Level { max: 20 }`; transparency regular 00, voice 01, ambient 02; `HeadTracking` with the
    five scenes; `in_ear`, `low_latency`, `adaptive_sound`, `dual_connection`, `auto_answer`,
    `noise_cycle`; gestures: single {08 none, 01, 02, 03, 04, 05}, double {01-05}, triple
    {08, 01-05}, hold {08 voice assistant, 06 noise control}, swipe {00 none, 0B change volume}.
  - `redmi_buds_3_pro_caps`: named NC low 01, mid 00, high 02, adaptive 03; transparency regular,
    voice; no EQ; gestures double, triple, hold only (`RedmiBuds3Pro.js`).
  - `redmi_buds_5_pro_caps`, `redmi_buds_6_play_caps` (hold has eight actions incl. `00`
    no-action and `09` take photo; single has `00` voice assistant), `redmi_buds_8_lite_caps`
    (noise modes, `NcStrength::None`, empty transparency, no adaptive NC), `redmi_buds_8_pro_caps`
    (as 6 Pro minus `low_latency`).
  - `commented_out_models_are_battery_only`: the 26 other entries have `BATTERY_ONLY` caps
    (each file's comment block, for example `RedmiBuds5.js:12-93`).
  - `redmi_buds_7s_reports_left_only`: parts `[Left]`.
  - `code_table_unknown_and_raw`: Buds 3 Pro NC table: `value(0x07)` is `Unknown(7)`;
    `raw(NcLevel::Adaptive) == Some(0x03)`; `raw(NcLevel::Unknown(7)) == None`.
  - In `model.rs` tests: `xiaomi_uuid_parses_from_upstream_text`:
    `Uuid128::parse("0000fd2d-0000-1000-8000-00805f9b34fb") == Some(XIAOMI_UUID)`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. The file is one table of cases; if it passes 800
  lines it stays one file (rule C7 exception for a capability table), with a comment saying so.
- [ ] **Step 4:** PASS; clippy. Interface-requests rows for `xiaomi::models` and `XIAOMI_UUID`.
- [ ] **Step 5:** Commit `dc-protocol: Xiaomi and Redmi model table and caps`.

### Task 4: dc-protocol: messages

**Depends on:** Tasks 1 and 3.

**Files:**
- Create: `crates/dc-protocol/src/xiaomi/messages.rs`, `crates/dc-protocol/src/xiaomi/messages/tests.rs`
- Test: `messages/tests.rs`

**Interfaces:**
- Constants (`redmiBudsConfig.js`): `MessageType` `PHONE_REQUEST C4`, `RESPONSE 04`,
  `EARBUDS_REQUEST C0`, `EARBUDS_RESPONSE 07`, `EARBUDS_NOTIFY C7` (:71-78); opcodes `02, 09, 0E,
  50, 51, F2, F3, F4` (:80-91); config types (:93-112) as `pub enum ConfigType` with
  `Unknown(u8)`.
- `pub enum Request { AuthChallenge([u8; 16]), AuthAnswer { seq: u8, response: [u8; 16] }, AuthConfirm, AuthConfirmAck { seq: u8 }, StatusAck { opcode: u8, seq: u8 }, DeviceInfo, RunInfo, Get(ConfigType), Set(ConfigSet) }`
  and `pub fn Request::frame(&self, seq: u8) -> Result<Frame, MessageError>` (`seq` ignored by the
  variants that echo the device's).
- `pub enum ConfigSet { NoiseControl { mode: u8, strength: u8 }, Bool(BoolConfig, bool), EqPreset(u8), CustomEq([i8; 10]), Gesture { kind: GestureKind, left: Option<u8>, right: Option<u8> }, NoiseCycle { left: Option<u8>, right: Option<u8> }, SpatialState(u8), PlainImmersive(bool), SpatialScene(u8) }`
  with `pub enum BoolConfig { AdaptiveNc, AutoAnswer, DualConnection, AdaptiveSound, LowLatency }`.
  Raw bytes, because the meaning is per model; `dc-api` maps values through the model tables.
- `pub enum Message { AuthResponse([u8; 16]), AuthChallenge { seq: u8, challenge: [u8; 16] }, AuthConfirmed, AuthConfirmRequest { seq: u8 }, DeviceInfo(DeviceInfo), RunInfo { noise: Option<(u8, u8)> }, Report { seq: u8, battery: Option<[u8; 3]>, noise: Option<(u8, u8)> }, Notify { seq: u8, in_ear: Option<u8>, noise: Option<(u8, u8)> }, Config(ConfigReply), SetAck { seq: u8, status: Option<u8> }, Unknown { opcode: u8, len: usize } }`.
- `pub struct DeviceInfo { pub firmware: Option<[u8; 4]>, pub vid_pid: Option<(u16, u16)>, pub battery: Option<[u8; 3]> }`.
- `pub enum ConfigReply { NoiseControl { mode: u8, strength: u8 }, Bool(BoolConfig, u8), EqPreset(u8), CustomEq([u8; 10]), Gestures(Vec<(u8, u8, u8)>), NoiseCycle { left: u8, right: u8 }, SpatialState(u8), PlainImmersive(u8), SpatialScene(u8), Serial { len: usize }, Unknown { config: u8, len: usize } }`.
  `Serial` keeps no bytes.
- `pub fn decode(frame: &Frame) -> Result<Message, MessageError>`.
- Value helpers: `pub fn firmware_text(fw: [u8; 4]) -> String` (`_parseFirmware` :398: nibbles of
  bytes 0 and 1, "a.b.c.d"); `pub fn battery_byte(b: u8) -> Result<Option<(u8, bool)>, MessageError>`
  (`FF` → `None`; level `b & 0x7F`, charging `b & 0x80`, level > 100 → `OutOfRange`);
  `pub fn eq_gain_from_wire(v: u8) -> Result<i8, MessageError>` and `eq_gain_to_wire(i8) -> Result<u8, MessageError>`
  (`v ≥ 129` → `128 − v`, :752-757; `v < 0` → `128 − v`, :763-768; gains −6..=6,
  `configureWindow.js:320`, else `OutOfRange`); `pub fn noise_cycle_bits(b: u8) -> Result<u8, MessageError>` (call 7).
- `pub enum MessageError { TooShort { what: &'static str }, OutOfRange { what: &'static str, raw: u8 }, UnexpectedType { opcode: u8, kind: u8 } }`.

**Bytes.** Payload is the frame payload (after seq). TLV walk for device info, run info and
report: `[len, index, data…]`, step `len + 1` (:431-462, :464-495, :497-526). Notify:
`[len, x, index, data…]`, step `len + 1` (:528-560). A TLV entry whose `len` runs past the payload
is `TooShort`; an index we do not use is skipped.

| Message | Layout | Source |
| --- | --- | --- |
| auth response (type `04`/`07`, op `50`) | `01 r×16` → `AuthResponse` | :238-256 |
| earbuds challenge (any request type, op `50`) | `01 c×16` → `AuthChallenge { seq }` | :257-264 |
| auth confirmed (`04`, op `51`) | → `AuthConfirmed` | :269-270 |
| earbuds confirm (request type, op `51`) | → `AuthConfirmRequest { seq }` | :271-278 |
| device info (op `02`) | TLV: index `01` firmware 4 bytes, `03` VID/PID 4 bytes BE, `07` battery 3 bytes L R C | :431-462, `DeviceInfoRetType` |
| run info (op `09`) | TLV: index `09` → noise `(mode, strength)` (index `0A` is commented out upstream, skipped) | :464-495 |
| report (op `0E`) | TLV: index `00` battery 3 bytes, `04` noise 2 bytes | :497-526 |
| notify (op `F4`) | entries: index `0C` in-ear byte, `0B` noise 2 bytes | :528-560 |
| config reply (op `F3`) | `b0 b1 config data…`, length ≥ 4 (call 12) | :562-640 |
| set ack (op `F2`, response type) | `SetAck` (ours: upstream ignores it) | — |

Config data per type (:654-924): ANC `0B` `[mode, strength]`; bools `25, 03, 04, 29, 2F` and
`4F` `[b]`; EQ `07` `[preset]`; EQ curve `37` ≥ 37 bytes, gains at data offsets 9, 12, …, 36
(:741-751); gestures `02` triples `[type, left, right]` (:938-990); long gestures `0A`
`[left, right]`; spatial state `1D` `[v]`; scene `36` `[x, scene]` (:899-905).

SET payloads (`_setConfig` :647-652: `[len, 00, type, data…]`, `len = 2 + data.len()`):
ANC `[mode, strength]`; bools `[01|00]`; EQ `[preset]`; spatial state `[v]`; scene `[01, scene]`;
gesture `[type, L|FF, R|FF]` (:1002-1008); cycle `[L|FF, R|FF]` (:1027-1033); curve
`05 01 01 0A` then ten `(freq_hi, freq_lo, gain)` with frequencies 62, 125, 250, 500, 1000, 2000,
4000, 8000, 12000, 16000 (:770-782).

- [ ] **Step 1: Write the failing tests**, each
  `// derived-upstream: redmiBudsSocket.js <function> (:<lines>), c7d169b, computed by hand from the algorithm`:
  - `auth_frames`: `AuthChallenge(00..0f)` seq 0 →
    `fe dc ba c4 50 00 12 00 01 00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f ef`; `AuthConfirm`
    seq 1 → `fe dc ba c4 51 00 03 01 01 00 ef`; `AuthAnswer { seq: 0x20, response }` (Task 2's
    `0f…ff` vector) → `fe dc ba 04 50 00 13 00 20 01 54 ef b0 ee 9f 54 13 ba c3 65 a8 de ff 39 4e f1 ef`;
    `AuthConfirmAck { seq: 0x21 }` → `fe dc ba 04 51 00 03 00 21 01 ef`.
  - `auth_messages_by_type`: op `50` on type `04` and on `07` → `AuthResponse`; on `C0` →
    `AuthChallenge { seq }`; op `51` on `04` → `AuthConfirmed`; on `C0` → `AuthConfirmRequest`.
    A `50` payload of 16 bytes → `TooShort`.
  - `device_info_tlv`: `05 01 12 34 56 78 05 03 27 17 50 9d 04 07 50 c6 64` → firmware
    `12 34 56 78`, VID/PID `(0x2717, 0x509D)`, battery `50 c6 64`; `firmware_text` → "1.2.3.4".
  - `device_info_partial_entry_is_too_short`: `05 03 27 17` → `TooShort`.
  - `battery_bytes`: `50` → 80% not charging; `c6` → 70% charging; `ff` → `None`; `00` → 0%;
    `e5` (101) → `OutOfRange`.
  - `run_info_noise`: `03 09 01 0a` → `noise: Some((01, 0a))`; `03 0a 00 00` → `None`.
  - `report_tlv`: `04 00 4b 4b e4 03 04 02 01` → battery `4b 4b e4`, noise `(02, 01)`.
  - `notify_entries`: `03 00 0c 0c` → in-ear `0c`; `04 00 0b 02 01` → noise `(02, 01)`.
  - `get_and_set_frames`: `Get(Anc)` seq 8 → `fe dc ba c4 f3 00 03 08 00 0b ef`;
    `Set(NoiseControl { 01, 05 })` seq 0x14 → `fe dc ba c4 f2 00 06 14 04 00 0b 01 05 ef`;
    `Set(SpatialScene(3))` → payload `04 00 36 01 03`; `Set(Gesture { Hold, left: Some(6), right: None })`
    → payload `05 00 02 03 06 ff`; `Set(NoiseCycle { None, Some(0x06) })` → `04 00 0a ff 06`;
    `Set(Bool(AdaptiveNc, true))` → `03 00 25 01`.
  - `custom_eq_set_payload`: gains `[0, 1, 2, 3, -1, -2, -3, 6, -6, 0]` seq 0x15 →
    `fe dc ba c4 f2 00 26 15 24 00 37 05 01 01 0a 00 3e 00 00 7d 01 00 fa 02 01 f4 03 03 e8 81 07 d0 82 0f a0 83 1f 40 06 2e e0 86 3e 80 00 ef`.
    A gain of 7 → `OutOfRange`.
  - `custom_eq_reply`: the SET's 34-byte curve data padded to 37 bytes with three `00` → gains
    read back equal; 36 bytes → `TooShort`.
  - `config_reply_types`: `04 00 0b 01 0a` → ANC `(01, 0a)`; `03 00 2f 01` → `Bool(LowLatency, 1)`;
    `0b 00 02 04 08 01 01 01 01 03 06 08` → gestures `[(04,08,01), (01,01,01), (03,06,08)]`;
    `04 00 0a 07 05` → cycle `(07, 05)`; `04 00 36 01 02` → scene 2; `03 00 1d 0b` → spatial `0b`.
  - `serial_reply_keeps_no_bytes`: config `27` with `41 42 43` → `Serial { len: 3 }`.
  - `short_config_reply`: payload of 3 bytes → `TooShort`.
  - `unknown_opcode_is_unknown`: op `08` → `Unknown { opcode: 8, len }`.
  - `noise_cycle_bits_rule`: `03, 05, 06, 07` ok; `01` (one bit) and `08` → `OutOfRange`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. Split value helpers into `messages/values.rs` if
  `messages.rs` would pass 800 lines.
- [ ] **Step 4:** PASS; clippy. Interface-requests row for `xiaomi::messages`.
- [ ] **Step 5:** Commit `dc-protocol: Xiaomi messages`.

### Task 5: dc-protocol scrubber and `dc record`

**Depends on:** Task 4.

**Files:**
- Create: `crates/dc-protocol/src/xiaomi/scrub.rs` (+ `scrub/tests.rs`)
- Modify: `crates/dc-api/src/frames.rs`: `TapScrubber::Xiaomi(XiaomiScrubber)`, its `push` and
  `finish` arms, and `None if service == XIAOMI_UUID => TapScrubber::Xiaomi(XiaomiScrubber::new(rules))`
  before the unframed fallback.
- Test: `scrub/tests.rs`, `crates/dc-api/tests/frames.rs`

**Interfaces:**
- `pub struct XiaomiScrubber` with `new(ScrubRules) -> Self`, `push(&mut self, &[u8]) -> Scrubbed`,
  `finish(&mut self) -> Scrubbed`, reusing Sony's `ScrubRules` and `Scrubbed` as Galaxy does.
- Rules: frames pass through re-encoded with the same length. Masked (bytes replaced by `00`, count
  in `masked`): the data of a config `27` reply; the payload of any `Unknown` opcode; the address
  bytes in either byte order if they appear anywhere. Auth challenge/response bytes are kept (they
  are protocol, not personal, and replay needs them, call 4). Bytes that do not frame are counted
  as unmasked, as Galaxy's.

- [ ] **Step 1: Write the failing tests:**
  - `known_frames_pass_unchanged`: the Task 4 device-info reply and ANC reply.
  - `serial_reply_is_masked`: config `27` reply with `31 32 33 34` → data `00 00 00 00`, `masked == 1`.
  - `unknown_opcode_payload_is_masked`: op `08` payload `aa bb` → `00 00`.
  - `address_in_either_order_is_masked`: `02 00 00 00 00 01` and its reverse inside a payload.
  - `split_frames_scrub_the_same`.
  - In `crates/dc-api/tests/frames.rs`: `xiaomi_link_uses_the_xiaomi_scrubber`: a tap opened on
    `XIAOMI_UUID` masks a serial reply and reports no unmasked bytes for a clean stream.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; clippy. Interface-requests row.
- [ ] **Step 5:** Commit `dc-protocol: Xiaomi recording scrubber`.

### Task 6: dc-core and dc-api types: `Brand::Xiaomi`, `XiaomiReadings`, `Setting::Xiaomi`

**Depends on:** Task 3 (value types), Task 4 not needed. Parallel with Tasks 4-5.

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`Brand::Xiaomi`, documented "Xiaomi and Redmi")
- Create: `crates/dc-api/src/xiaomi_snapshot.rs`
- Modify: `crates/dc-api/src/lib.rs`, `crates/dc-api/src/snapshot.rs`
- Modify (match arms only): `crates/dc-api/src/session/sony_v1/write.rs`,
  `crates/dc-api/src/session/galaxy/write.rs` (refuse `Setting::Xiaomi` with `FeatureNotOnModel`),
  `crates/dc-cli/src/pair.rs` and `crates/dc-app/src/view/device.rs` (`brand_label` →
  "Xiaomi"), `crates/dc-app/src/view/add.rs` (`art` → `ArtKind::Earbuds`, `tone` →
  `ToneKind::Neutral`: the mock has no Xiaomi tone), plus any other exhaustive `Brand` or
  `Setting` match the compiler names (listed explicitly, never `_ =>`).

**Interfaces:**
- `pub struct XiaomiReadings` (doc as `GalaxyReadings`; battery, parts and firmware stay in the
  generic fields):
  - `noise_control: Reading<WriteState<XiaomiNoise>>`, with
    `pub struct XiaomiNoise { pub mode: NoiseMode, pub strength: ModeStrength }` and
    `pub enum ModeStrength { NotApplicable, Nc(NcLevel), NcLevel(u8), Transparency(TransparencyLevel) }`
  - `adaptive_nc`, `auto_answer`, `dual_connection`, `adaptive_sound`, `low_latency`:
    `Reading<WriteState<bool>>`
  - `eq_preset: Reading<WriteState<XiaomiEq>>`, `custom_eq: Reading<WriteState<[i8; 10]>>`
  - `gestures: Reading<WriteState<Vec<(GestureKind, SidePair<GestureAction>)>>>` in the model's
    kind order, with `pub struct SidePair<T> { pub left: T, pub right: T }`
  - `noise_cycle: Reading<WriteState<SidePair<NoiseCycle>>>`,
    `pub struct NoiseCycle { pub off: bool, pub transparency: bool, pub noise_cancelling: bool }`
    (bits 0, 1, 2)
  - `immersive: Reading<WriteState<Spatial>>`, `pub enum Spatial { Off, On, OnWithHeadTracking, Unknown(u8) }`
  - `spatial_scene: Reading<WriteState<SpatialScene>>`
  - `in_ear: Reading<SidePair<bool>>` (bits `0x08` left, `0x04` right, :543-544)
- `pub enum XiaomiSetting { NoiseControl { mode: NoiseMode, strength: Option<ModeStrength> }, AdaptiveNc(bool), EqPreset(XiaomiEq), CustomEq([i8; 10]), Gesture { kind: GestureKind, side: Side, action: GestureAction }, NoiseCycle { side: Side, cycle: NoiseCycle }, AutoAnswer(bool), DualConnection(bool), AdaptiveSound(bool), LowLatency(bool), Immersive(Spatial), SpatialScene(SpatialScene) }`,
  `pub enum Side { Left, Right }`. `ActionRisk::Write` for every variant (none is sensitive).
- `pub fn xiaomi_unreadable(s: &mut DeviceSnapshot, model: Option<&XiaomiModel>, error: &ReadError)`:
  every reading the model has becomes `Error(error)`; every reading it lacks becomes
  `Unsupported { reason: "not available on <this model>" }` (static per feature, as Galaxy's);
  with `model: None` every reading is `Error(error)`. Every Sony-only generic field becomes
  `Unsupported { reason: "not available on Xiaomi and Redmi earbuds" }`.
- `snapshot.rs`: `pub xiaomi: Option<XiaomiReadings>` (`None` on every other device and from
  `not_connected`), a `make_stale` line visiting it, `Setting::Xiaomi(XiaomiSetting)`.
- Re-exported from the crate root: `XiaomiReadings`, `XiaomiSetting`, `XiaomiNoise`,
  `ModeStrength`, `SidePair`, `NoiseCycle`, `Spatial`, `Side`, and the protocol value types
  `NoiseMode`, `NcLevel`, `TransparencyLevel`, `XiaomiEq`, `GestureKind`, `GestureAction`,
  `SpatialScene` (front ends import only `dc-api` and `dc-core`).

- [ ] **Step 1: Write the failing tests:**
  - In `xiaomi_snapshot.rs`: `unreadable_marks_model_features`: Redmi Buds 6 Play → `eq_preset`
    `Error(NotConnected)`, `noise_control` `Unsupported` with its reason, `listening` (Sony field)
    `Unsupported` ("not available on Xiaomi and Redmi earbuds").
  - `unreadable_without_model_is_all_errors`.
  - `make_stale_visits_xiaomi`: a `Live` noise control turns `Stale` at the given time; a pending
    write ends as not confirmed (as the existing `stale_write`).
  - `sony_session_refuses_xiaomi_setting`, `galaxy_session_refuses_xiaomi_setting` (one each, in
    the existing write test files: `FeatureNotOnModel`, no frame written).
  - In `dc-app` `view/device.rs` tests: `brand_label(Brand::Xiaomi) == "Xiaomi"`; `model_label`
    of brand Xiaomi + model "Redmi Buds 6 Pro" is "Xiaomi Redmi Buds 6 Pro".
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; workspace clippy (every exhaustive match compiles). Interface-requests rows:
  dc-core `Brand::Xiaomi`; dc-api `DeviceSnapshot::xiaomi`, `Setting::Xiaomi` and the new types.
- [ ] **Step 5:** Commit `dc-api: Xiaomi snapshot readings and settings; Brand::Xiaomi`.

### Task 7: dc-api: Xiaomi session: handshake, identification and reads

**Depends on:** Tasks 2, 4 and 6.

**Files:**
- Create: `crates/dc-api/src/session/xiaomi.rs` (session loop), `session/xiaomi/handshake.rs`,
  `session/xiaomi/values.rs` (raw → typed through the model tables), `session/xiaomi/tests/mod.rs`,
  `session/xiaomi/tests/reads.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (`pub(crate) mod xiaomi;`)
- Create fixtures: `crates/dc-api/tests/fixtures/redmi_buds_6_pro_init_derived.txt`,
  `redmi_buds_3_pro_init_derived.txt`, `xiaomi_buds_3_init_derived.txt`

**Interfaces:**
- `pub(crate) async fn run_xiaomi(link: Link, clock: Clock, state: watch::Sender<DeviceSnapshot>, commands: mpsc::Receiver<SessionCommand>, challenge: [u8; 16]) -> SessionEnd`.
  Until Task 9 it is called only from tests:
  `#[cfg_attr(not(test), expect(dead_code, reason = "routed by the supervisor in Task 9"))]`.
- **Flow** (calls 2, 3, 5, 11):
  1. Send `AuthChallenge(challenge)` at seq 0. Our seq increments per request sent, wrapping
     (`_nextSeq` :51-55). Answer every earbuds `AuthChallenge` and `AuthConfirmRequest` at any
     point (handshake.rs, a small state machine with no I/O, unit-tested on its own).
  2. `AuthResponse` equal to `challenge_response(challenge)` → send `AuthConfirm`. Not equal →
     call 3 failure.
  3. `AuthConfirmRequest` → `AuthConfirmAck`, then `DeviceInfo` (up to 5 asks, 300 ms apart).
  4. `DeviceInfo` with VID/PID → `model_for`. Set `model`, `parts`, `xiaomi = Some(..)` with
     every model reading `NotReadYet`. Firmware → `Snapshot` text. Battery → per part.
     Unknown model → call 5.
  5. Init GETs in upstream order (`_sendInitializationRequests` :323-364) with calls 8's changes:
     `RunInfo`; gestures (if any); auto answer; dual connection; EQ preset; cycle; ANC (if any
     noise mode); adaptive NC (`0x25`); adaptive sound; low latency; immersive (`1D` then `36` on
     head-tracking models, else `4F`); custom EQ (if `Custom` in EQ). Serial is never asked.
  6. After the last GET: status pushes are acknowledged from now on (`StatusAck`); 1 s later every
     reading still `NotReadYet` becomes `Error(NoReply)`.
- **Freshness:** GET replies, device info and run info are `Snapshot` at arrival; `Report` and
  `Notify` are `Live`. Link drop: `make_stale` (existing).
- **Mapping:** noise `(mode, strength)` → `XiaomiNoise` through `noise_modes`, and strength through
  `nc_strength` / `transparency` for that mode (`_parseNoiseControl` :658-682; `ModeStrength::NotApplicable`
  for Off and for a mode with no table); NC level above `max` → `InvalidValue`. Gestures: kinds the
  model lacks are skipped (upstream logs, :943-988); kinds it has but the reply lacks keep their
  previous reading.
- **Fixture rules:** header `provenance: derived-upstream`; `upstream:` redmiBudsSocket.js
  (`postConnectInitialization`, `_handleAuthentication`, `_getInfo`, `_sendInitializationRequests`,
  `_decode*`), redmiBudsAuthenticator.js, c7d169b; `brand: xiaomi`; `address: 02:00:00:00:00:01`;
  `name: Studio Buds`; `note`: values, firmware and both challenges are synthetic inputs; the
  earbuds' replies echo our seq and carry status `00`; GET reply byte 0 is `len − 1` by symmetry
  with `_setConfig` (call 12); the earbuds send their challenge after our confirm. Frames are
  computed with a scratch encoder that is never committed, first proven against Task 1's reference
  frames. Lockstep as `xm4_init_derived.txt`.

**Fixture payloads** (fictional values; meanings derived-upstream from the parse functions in
Task 4). Our challenge `00..0f`; the earbuds' challenge `0f 1f … ff` at their seq `20`, confirm
request at seq `21`.

| Exchange | `redmi_buds_6_pro_init_derived.txt` | `redmi_buds_3_pro_init_derived.txt` | `xiaomi_buds_3_init_derived.txt` |
| --- | --- | --- | --- |
| handshake | Task 4 `auth_frames`; reply `87 13 91 … c4` | same | same |
| device info | fw `12 34 56 78` ("1.2.3.4"); `27 17 50 9d`; battery `50 c6 64` (L 80, R 70 charging, case 100) | fw `21 03 00 00` ("2.1.0.3"); `5a 4d ea 0a`; `5a 5a ff` (case not reported) | fw `10 00 00 00`; `27 17 50 26`; `3c 3c 32` |
| run info | `03 09 01 0a` (NC, level 10) | `03 09 02 01` (transparency, voice) | `03 09 00 00` (ignored: no noise control) |
| gestures | `0f 00 02 04 08 01 01 01 01 02 03 03 03 06 08 05 0b 00` | `0c 00 02 01 01 02 02 03 04 03 06 08` | — |
| auto answer / dual | `03 00 03 01` / `03 00 04 00` | — / `03 00 04 01` | — |
| EQ preset | `03 00 07 05` (bass) | — | — |
| cycle | `04 00 0a 07 05` | `04 00 0a 06 06` | — |
| ANC | `04 00 0b 01 0a` | `04 00 0b 02 01` | — |
| adaptive NC / sound / low latency | `03 00 25 00` / `03 00 29 01` / `03 00 2f 00` | — | — |
| spatial / scene | `03 00 1d 0b` / `04 00 36 01 02` | — | — |
| custom EQ | Task 4 curve with gains `[0, 1, 2, 3, -1, -2, -3, 6, -6, 0]` | — | — |
| after init | report push `04 00 4b 4b e4` (seq `30`) → our `StatusAck`; notify `03 00 0c 0c` (seq `31`) → ack | — | — |

- [ ] **Step 1: Write the failing tests** (handshake.rs unit tests, then `tests/reads.rs`):
  - `handshake_answers_earbuds_challenge_any_time`: an earbuds challenge before our response is
    answered with Task 2's vector at their seq.
  - `handshake_rejects_wrong_response`: one flipped byte → `Failed`.
  - `streams_parse_and_render_canonically` over the three fixtures (as the Galaxy suite).
  - `six_pro_init_reads_every_value`: model "Redmi Buds 6 Pro", parts L/R/case; L 80%, R 70%
    charging, case 100%; firmware "1.2.3.4"; noise NC level 10; gestures single L none / R
    play-pause, double play-pause both, triple skip-back both, hold L noise control / R voice
    assistant, swipe L change volume / R none; auto answer on; dual off; EQ bass; cycle L all
    three / R off + NC; adaptive NC off; adaptive sound on; low latency off; immersive
    `OnWithHeadTracking`; scene Music; custom EQ the ten gains. All `Snapshot` at their fixture
    times. `in_ear` is `Error(NoReply)` until the notify, then `Live` L and R in ear.
  - `six_pro_report_push_is_live`: after init, L 75% R 75% case 100% charging, `Live`; the next
    `out` line is the `StatusAck` with seq `30`.
  - `three_pro_named_strength`: model "Redmi Buds 3 Pro"; noise transparency `Voice`; case
    `Error(NotReported)`; EQ, adaptive NC, immersive `Unsupported` with their reasons; no GET for
    them is written (lockstep).
  - `battery_only_model_asks_nothing_more`: "Buds 3" (label "Xiaomi Buds 3"); after run info no
    config GET is written; every Xiaomi reading `Unsupported`.
  - `unknown_model_reads_only_firmware`: the Buds 3 stream with PID `ff f1`: model `None`,
    firmware "1.0.0.0", battery and the rest `Unsupported` with call 5's reason; no run-info or
    config GET.
  - `bad_handshake_reply_reads_nothing`: the 6 Pro stream with one reply byte flipped: no
    `AuthConfirm`, no device-info frame; readings `Error(InvalidValue { what: "handshake reply", raw: 0 })`;
    the session idles (no reopen).
  - `no_handshake_reply_is_no_reply`: stream ends after our challenge; after 5 s every reading
    `Error(NoReply)`.
  - `device_info_asked_five_times`: no device-info reply → five `C4 02` frames 300 ms apart
    (seq 2..6), then every reading `Error(NoReply)`.
  - `late_config_reply_is_applied`: the ANC reply delivered after the next two GETs is still
    applied as `Snapshot` at its time.
  - `unanswered_get_is_no_reply`: the EQ reply removed → `eq_preset` `Error(NoReply)` 1 s after the
    last GET; others as normal.
  - `bad_bool_byte_is_invalid_value`: auto answer reply `03 00 03 02` → `InvalidValue`.
  - `link_drop_makes_values_stale`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; clippy.
- [ ] **Step 5:** Commit `dc-api: Xiaomi session handshake and reads (derived fixtures)`.

### Task 8: dc-api: confirmed writes

**Depends on:** Task 7. Parallel with Task 9.

**Files:**
- Create: `crates/dc-api/src/session/xiaomi/write.rs`, `session/xiaomi/tests/writes.rs`

**Interfaces:**
- `fn prepare(&self, setting: &XiaomiSetting) -> Result<ConfigSet, ApiError>`: refusals before any
  byte:
  - feature not in the model's caps, or a value not in its table → `FeatureNotOnModel` /
    `InvalidValue { what }`;
  - model not identified yet, or the current value needed to build the SET is unknown →
    `StateUnknown { feature }` (call 6; a gesture write needs nothing else: the other side is
    sent as `FF`);
  - another write pending → `WritePending`;
  - NC level above `max`, EQ gain outside −6..=6, a cycle with fewer than two modes →
    `InvalidValue`.
- Then call 1: SET once, GET 250 ms later, compare within 3 s. What counts as "the requested
  value": ANC mode (and strength when the mode has one); the bool; the preset; all ten gains; the
  changed side of the gesture kind; the changed side's cycle; the spatial byte; the scene.

- [ ] **Step 1: Write the failing tests** over the 6 Pro stream (seq values continue from its
  init; derived-upstream: the SET functions cited in Task 4, plus our read-back, rule A5):
  - `nc_level_write_confirmed`: `NoiseControl { NoiseCancelling, Some(NcLevel(5)) }` → SET
    `04 00 0b 01 05`; GET `00 0b`; reply `04 00 0b 01 05` → `Confirmed`; exactly one SET.
  - `mode_switch_uses_last_confirmed_strength`: after the init's NC level 10, `NoiseControl { Off, None }`
    → `04 00 0b 00 00`; then `{ NoiseCancelling, None }` → `04 00 0b 01 0a`.
  - `transparency_without_known_strength_is_refused`: on the 6 Pro (init in NC) `{ Transparency, None }`
    → `StateUnknown { feature: "transparency strength" }`, no frame.
  - `notify_push_confirms_noise_write`: a notify `04 00 0b 02 01` arriving before the read-back
    reply confirms `{ Transparency, Some(Transparency(Voice)) }`.
  - `old_value_in_read_back_is_not_confirmed`: reply still `01 0a` → `NotConfirmed`; reading shows
    level 10; no second SET.
  - `no_reply_is_not_confirmed_and_not_resent`: nothing after the GET for 3 s → `NotConfirmed`.
  - `set_ack_is_not_confirmation`: an `F2` response alone → still pending until the GET reply.
  - `bool_writes`: adaptive NC on → `03 00 25 01`, read back `00 25`; low latency, dual, auto
    answer, adaptive sound the same shape.
  - `eq_preset_write`: `EqPreset(Treble)` → `03 00 07 06`; `EqPreset(Harman)` → `InvalidValue`
    (not on the 6 Pro).
  - `custom_eq_write`: the Task 4 curve; read back equal → `Confirmed`; gain 7 → `InvalidValue`.
  - `gesture_write_sends_ff_for_other_side`: `{ Hold, Left, VoiceAssistant }` → `05 00 02 03 08 ff`;
    reply with hold L `08` → `Confirmed`. `{ Double, Left, NoAction }` → `InvalidValue`
    (double has no no-action on the 6 Pro).
  - `noise_cycle_write`: `{ Right, {off, nc} }` → `04 00 0a ff 05`.
  - `spatial_writes`: `Immersive(On)` → `03 00 1d 03`; `Off` → `03 00 1d 02`; `SpatialScene(Game)`
    → `04 00 36 01 04`.
  - `write_before_identification_is_refused`: during the handshake → `StateUnknown`.
  - Over the 3 Pro stream: `named_strength_write`: `{ NoiseCancelling, Some(Nc(Adaptive)) }` →
    `04 00 0b 01 03`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; clippy.
- [ ] **Step 5:** Commit `dc-api: Xiaomi writes confirmed by read-back`.

### Task 9: dc-api: recognition, routing and the replay challenge

**Depends on:** Task 7. Parallel with Task 8.

**Files:**
- Modify: `crates/dc-api/src/manager.rs`:
  - `Kind::Xiaomi(Uuid128)`; in `Kind::of`, after Galaxy and before Sony:
    `device.uuids.contains(&XIAOMI_UUID)` → `Kind::Xiaomi(XIAOMI_UUID)`.
  - `snapshot`: brand `Xiaomi`, class `Earbuds`, model `None`, `xiaomi_unreadable(.., None, NotConnected)`,
    `settings: SettingsSupport::CliOnly` (call 5).
  - `unreadable`, `session_of` (joins the session arm), `upsert` (`start_when_connected` with
    `SessionKind::Xiaomi`), `protocol_header` (`None`).
  - `ManagerConfig::challenge: ChallengeSource`, default `Random`; the `Debug` impl prints
    `Random` or `Fixed` without the bytes.
  - `pub enum ChallengeSource { Random, Fixed([u8; 16]) }`, documented, re-exported.
- Modify: `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Xiaomi { profile: Uuid128, challenge: ChallengeSource }`;
  `profile()` → `Rfcomm`; `run()` draws the challenge (`getrandom` for `Random`, call 4) and calls
  `run_xiaomi`; `unreadable()` → `xiaomi_unreadable` with the model the snapshot already holds.
  Remove Task 7's `expect(dead_code)`.
- Modify: `crates/dc-api/src/testing.rs`: header `brand: xiaomi` advertises `[XIAOMI_UUID]` and no
  modalias; any other `brand` value → `ReplayError::Fixture("brand must be xiaomi when present")`;
  `pub fn replay_challenge(fixture_text: &str) -> Option<[u8; 16]>`: the 16 bytes after `01` in the
  first `out` frame that decodes as `C4 50`.
- Test: `crates/dc-api/src/manager/xiaomi_tests.rs` (`mod xiaomi_tests;` beside `galaxy_tests`),
  `testing.rs` tests

- [ ] **Step 1: Write the failing tests:**
  - `xiaomi_device_runs_a_session`: a `PairedDevice` with address `02:00:00:00:00:01`, name
    "Studio Buds", uuids `[XIAOMI_UUID]` (derived-upstream: `redmiBudsDevice.js` `isRedmiBuds`
    :21-25), the 6 Pro fixture, `ChallengeSource::Fixed(00..0f)`. Opened on
    `LinkProfile::Rfcomm { service: XIAOMI_UUID }`; model becomes "Redmi Buds 6 Pro"; L 80%.
  - `xiaomi_listed_before_connect`: brand `Xiaomi`, class `Earbuds`, model `None`, settings
    `CliOnly`, `xiaomi` readings `Error(NotConnected)`.
  - `model_survives_link_drop`: after a drop the model is still "Redmi Buds 6 Pro"; readings stale.
  - `xiaomi_uuid_wins_over_other_families`: uuids `[XIAOMI_UUID, SPP_UUID]` → `Kind::Xiaomi`;
    `[SONY_V1_UUID]` stays Sony.
  - `random_challenge_differs_per_link`: two opens on a recorded transport with `Random` write
    different first frames (the fixture's `out` mismatch is expected and asserted).
  - In `testing.rs`: `brand_header_advertises_xiaomi_uuid`, `replay_challenge_reads_first_out_frame`
    (`00..0f` from the 6 Pro fixture; `None` for `xm4_init_derived.txt`).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; workspace gates. Interface-requests
  rows: `ManagerConfig::challenge`, `ChallengeSource`, `testing::replay_challenge`, the `brand`
  header.
- [ ] **Step 5:** Commit `dc-api: recognise Xiaomi and Redmi earbuds and run their session`.

### Task 10: dc-cli: status, `set` and replay

**Depends on:** Tasks 8 and 9.

**Files:**
- Create: `crates/dc-cli/src/args_xiaomi.rs`, `crates/dc-cli/src/render_xiaomi.rs`
- Modify: `crates/dc-cli/src/main.rs`, `args.rs`, `render.rs`, `app.rs` (shared-file rows above)
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <device> xiaomi <change>`:
  - `noise-control <off|nc|transparency> [--strength <low|mid|high|adaptive|regular|voice|ambient|0..=20>]`
  - `adaptive-nc|auto-answer|dual-connection|adaptive-sound|low-latency <on|off>`
  - `eq-preset <standard|voice|bass|treble|boost-volume|custom|classic|legendary|soothing-boost|harman|harman-master|standard2|outdoor|underwater|balanced>`
  - `custom-eq <g1,…,g10>` (each −6..=6, clap range-checked)
  - `gesture <single|double|triple|hold|swipe> --left|--right <action>`
  - `noise-cycle --left|--right <off,transparency,nc>`
  - `immersive <off|on|head-tracking>`, `spatial-scene <standard|music|video|game|audiobooks>`
  - A value the model lacks is refused by dc-api; the CLI prints its error. No change is sensitive,
    so none prompts.
- `dc status` lines (`render_xiaomi::lines`): `Noise control`, `Adaptive NC`, `Equalizer`,
  `Custom EQ`, `Gestures` (one line per kind, "L … / R …"), `Noise cycle`, `Auto answer`,
  `Dual connection`, `Adaptive sound`, `Low latency`, `Immersive`, `Spatial scene`, `In ear`,
  each with its freshness ("read 12:00:01", "live", "stale since …") or reason. Lines the model
  lacks are omitted, as Galaxy's. Before identification: "Model: not identified yet (connect the
  earbuds)".
- `app.rs` `start_replay`: if any fixture yields `replay_challenge`, set
  `ChallengeSource::Fixed(it)`; two different challenges → exit 2 with "replayed Xiaomi fixtures
  must use the same challenge".

- [ ] **Step 1: Write the failing tests:**
  - `status_on_a_xiaomi_replay`: `--replay redmi_buds_6_pro_init_derived.txt` → "Xiaomi Redmi
    Buds 6 Pro", battery lines, `Noise control: noise cancelling, level 10 (read …)`,
    `Equalizer: bass`, `Immersive: on, head tracking`, firmware "1.2.3.4".
  - `set_low_latency_on_xiaomi_confirmed`: a replay extended with Task 8's low-latency exchange →
    `Confirmed`, exit 0.
  - `set_transparency_without_strength_explains`: exit non-zero; the message names
    `--strength`.
  - `custom_eq_out_of_range_rejected_by_clap`: `custom-eq 0,0,0,0,0,0,0,0,0,7` → usage error.
  - `record_of_a_xiaomi_replay_replays`: `dc record` output replays to the same status (no new
    header; the challenge is read from the first frame).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Xiaomi and Redmi status and settings`.

### Task 11: dc-app: list the device (no new screen)

**Depends on:** Task 6 (snapshot types). Parallel with Tasks 7-10.

**Files:**
- Test only, unless a test fails: `crates/dc-app/src/view/device.rs` tests (or the existing view
  test file the Sony v2 `CliOnly` test lives in).

The existing `CliOnly` path already draws battery and the notice; this task proves it for a
Xiaomi snapshot and fixes only what the tests show.

- [ ] **Step 1: Write the tests** over a hand-built snapshot (brand Xiaomi, model "Redmi Buds 6
  Pro", parts L/R/case, L 80% `Snapshot`, settings `CliOnly`):
  - `xiaomi_page_shows_battery_and_cli_notice`: `settings_notice` is `NOT_IN_APP_YET`;
    `settings_in_app` is false; the hero model line is "Xiaomi Redmi Buds 6 Pro".
  - `xiaomi_unidentified_uses_its_name`: model `None`, name "Studio Buds" → listed as "Studio
    Buds"; art is earbuds (class `Earbuds`).
- [ ] **Step 2:** Run. If they pass, commit them as they are. If one fails, fix the view in the
  smallest way and say why in the commit.
- [ ] **Step 3:** Commit `dc-app: list Xiaomi and Redmi earbuds (settings in dc only)`.

### Task 12: docs

**Depends on:** Tasks 1-11.

**Files:**
- Modify: `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `CHANGELOG.md`,
  `docs/m1-follow-ups.md`

- [ ] **Step 1: `docs/devices.md`.** One row per model (32, class Earbuds, brand Xiaomi, Linux 🟡
  Untested), with a note column for the 26 battery-only models ("battery and firmware only:
  upstream runs no settings for this model"). A hardware checklist for the first owner:
  - Does the handshake pass, and in what order do the earbuds send their challenge and confirm?
  - Do replies echo our sequence number (call 2)? Is byte 0 of a GET reply a length (call 12)?
  - Does `GET 0x25` return adaptive NC (call 8)? Does the 8 Lite answer `GET 0x0B`?
  - Does every write confirm by read-back, and does the device send an `F2` response?
  - What modalias does BlueZ report (could the model be known before connecting)?
  - Does the device also advertise the Fast Pair UUID?
- [ ] **Step 2: `docs/brands.md`.** Xiaomi and Redmi row → **Supported (Untested)**; Protocol
  source BudsLink `redmiBuds/` at `c7d169b`; Models: "32 recognised by VID/PID; settings on Redmi
  Buds 3 Pro, 5 Pro, 6 Play, 6 Pro, 8 Lite, 8 Pro; the other 26 battery and firmware only; settings
  in `dc` only".
- [ ] **Step 3: `docs/upstream-sync.md`.** Module row (files of Tasks 1-10, upstream files,
  `c7d169b`). Deviation rows: calls 1, 2, 3, 5 (unknown model), 6, 7, 8, 9, 10, 12. Upstream bug
  reports to file (rule G4), links recorded once filed: the `_completePendingRequest` condition
  (:118), `_getAdaptiveNC` asking `0x0B` (:689-691), `RedmiBuds8Pro.js` name.
- [ ] **Step 4: `CHANGELOG.md`.** Add `## Unreleased` above 0.1.0 if absent, with "Added: Xiaomi
  and Redmi earbuds in `dc` (32 models recognised; settings on six; Untested)".
- [ ] **Step 5: `docs/m1-follow-ups.md`.** A "Xiaomi and Redmi" section: each item under **Not in
  this plan**, plus "observed fixtures replace the derived ones" and "app screens after a mock".
- [ ] **Step 6:** Commit `docs: Xiaomi and Redmi earbuds untested; deviations and follow-ups`.

## Interface requests

No `Transport` change: the Xiaomi channel is plain RFCOMM on a service UUID, which
`LinkProfile::Rfcomm` and the BlueZ `Profile1` path already open (Windows and macOS keep returning
the existing `Unsupported`). The handshake runs in the session over the open link, and its crypto
is pure `dc-protocol`.

Rows each task adds to `docs/interface-requests.md` (rule C8):

| Task | Crate | Request |
| --- | --- | --- |
| 1-5 | dc-protocol | New module `xiaomi` (`frame`, `auth`, `models`, `messages`, `scrub`) and `model::XIAOMI_UUID`. Additive. |
| 5 | dc-api | `frames.rs` private `TapScrubber::Xiaomi`, chosen by `XIAOMI_UUID`. |
| 6 | dc-core | `Brand::Xiaomi`. Breaks exhaustive `Brand` matches in `dc-app` and `dc-cli` by design (rule A3); each gets one arm. |
| 6 | dc-api | `DeviceSnapshot::xiaomi`, `Setting::Xiaomi`, `XiaomiReadings`, `XiaomiSetting` and value re-exports. |
| 9 | dc-api | `ManagerConfig::challenge: ChallengeSource` (`Random` default, `Fixed` for replays); `testing::replay_challenge`; replay header `brand: xiaomi` (`testing` only). |
