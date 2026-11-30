# Google Pixel Buds: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A paired device that advertises Google's Maestro service gets a session. `dc` then shows
the battery of each earbud and the case, firmware, noise control (and which modes the buds
offer), Volume EQ, the five-band equalizer with its preset, and the last saved equalizer. `dc`
can also change noise control, Volume EQ and the equalizer. Each value carries its freshness, and
a write counts as applied only after the buds read back the new value. The app lists the device
with its battery and link. Its pages say the settings are not in the app yet and point to `dc`,
as they do for Sony v2.

**Models covered:** every device that advertises the Maestro service UUID
`25e97ff7-24ce-4c4c-8951-f764a708f7b5`. Upstream has no model table for this module. It
recognises a device by that UUID alone (`googleBudsDevice.js:18-26`) and names every one "Pixel
Buds" (`:92`). We do the same: one table entry, `Pixel Buds`, class Earbuds, parts left, right
and case (call 1). Which Pixel models offer Maestro (Pixel Buds Pro, Pro 2, A-Series, 2a) is a
hardware question (Task 13). It is not a claim in this plan.

**Left out on purpose:**
- **Find / ring.** Upstream `googleBuds/` has no ring, find, factory reset, unpair, rename or
  firmware action. So this plan has **no sensitive action** (rule A4).
- **Writing the noise-control gesture loop** (setting 12). Upstream reads it and never writes it
  (`googleBudsSocket.js:261-274`). We read it too, to know whether Adaptive is offered (call 6).
- **Model identification beyond "Pixel Buds".** Upstream has no name, modalias or id table. A
  table of our own would be a guess (rule A6).
- **A name hint in the Add flow** (`dc_protocol::hint`). Upstream has no name rule for this
  module. Before pairing, Pixel Buds show as an unrecognised audio device. After pairing, the
  Maestro UUID recognises them.
- **App screens.** The approved mock has no Pixel screens (mock first, screen later).
- **Windows and macOS transports.** As for every brand, those are M3.

**Architecture:** Pixel follows the Galaxy path, with its own module at each layer.
- `dc-protocol::pixel` is pure. It holds:
  - the model entry and the Maestro match
  - the HDLC frame codec (address, control byte `03`, CRC-32, `7d` escaping)
  - a minimal protobuf wire reader and writer
  - the Maestro RPC packet
  - the setting, runtime-info and firmware messages
  - a `dc record` scrubber
- `dc-transport` does not change. Pixel opens `LinkProfile::Rfcomm { service: MAESTRO_UUID }`
  through the existing BlueZ Profile1 path. Upstream does the same: `acquireFd` by profile UUID,
  with no channel fallback for this module (`socketByProfile.js:37-46`;
  `googleBudsSocket.js:32-33` passes no fallback). Nothing is sent at connect. The buds speak
  first, with a software-info response (`googleBudsSocket.js:55-57`, `:70-80`).
- `dc-api` gets:
  - a Pixel session (`session/pixel*`)
  - `Kind::Pixel` and `SessionKind::Pixel`
  - `DeviceSnapshot::pixel: Option<PixelReadings>` and `Setting::Pixel(PixelSetting)`, in a new
    `pixel_snapshot.rs`
- `dc-core` gets `Brand::Google`.
- `dc-cli` gets a nested `dc set <id> pixel …` subcommand and Pixel status lines, in new files.
- `dc-app` gets the `Brand::Google` arms only.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest,
cargo-fuzz. No new dependencies. CRC-32 and protobuf are written by hand, as upstream does.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2: one module per family, `encode` plus a stateful `Decoder`, model tables as data, unknown
  messages kept. The spec's module name is `google`; we use `pixel`, the slug of this plan, so
  that it cannot be confused with `gfps`.
- §5.4: writes.
- §6: unit, proptest and fuzz tests.
- §8 M6 "the rest".

Rules: `docs/engineering-rules.md`. Templates: `2026-11-30-galaxy-buds.md` and
`2026-11-30-sony-v2.md`.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Files under `src/lib/devices/`:
- `googleBuds/googleBudsConfig.js`: constants, channels and addresses, presets.
- `googleBuds/googleBudsProtocol.js`: HDLC, protobuf, RPC and the message codecs.
- `googleBuds/googleBudsSocket.js`: the init chain, write and read-back, timeouts.
- `googleBuds/googleBudsDevice.js`: detection, parts, modes offered, firmware choice, presets.
- `socketByProfile.js`: how the socket opens.
- `gfps/gfpsDevice.js:15-22`: the Fast Pair bypass.
- `../preferences/devices/googleBuds/configureWindow.js` and
  `../preferences/widgets/equalizerWidget.js:15-17`: labels, range and step.

Every line number below is in the file named next to it. Line numbers in
`googleBudsProtocol.js` are its own. Clone the commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `c9a8ba1`. Work on the branch `brand-pixel`. Ten other brand plans run at
the same time.

**Relation to Google Fast Pair (`gfps`, a parallel plan):**
- Pixel Buds can also advertise the Fast Pair message-stream UUID
  `df21fe2c-2515-4fdb-8886-f12c4d67927c` (`gfpsConfig.js:4`).
- Upstream's `isGfps` returns "not supported" for any device that advertises the Maestro UUID,
  "so that GoogleBudsDevice (libmaestro) handles them" (`gfpsDevice.js:15-22`).
- **The Pixel module wins for Pixel models:**
  - In `Kind::of`, `match_pixel` runs before the gfps match.
  - Whichever of the two branches merges second keeps that order, and the gfps matcher also
    refuses a Maestro device. Task 6 test `maestro_and_fast_pair_is_pixel` owns this.
  - Both modules use RFCOMM through the same Profile1 path. They never open both services on one
    device.

**Execution order:** Tasks 1, 2, 3 and 5 depend on nothing and can run in parallel. Then:

| Task | Needs |
| :--- | :--- |
| 4 | 2 and 3 |
| 9 | 1 to 4; runs alongside 6 to 8 |
| 6 | 1, 4 and 5 |
| 7 | 6 |
| 8 | 7 |
| 10 | 7 for status lines, 8 for `set` |
| 11 | 5 and 7 |
| 12 | all |
| 13 | owner, after merge |

## Shared files (every edit additive: a variant, arm, field, `mod` line, constant or table row)

- `crates/dc-core/src/device.rs`: `Brand::Google` (Task 5, interface request). Rule A3 makes it
  break these matches, and each gets one arm:
  - `dc-app` `view/add.rs` `art`, :122, and `tone`, :137
  - `dc-app` `view/device.rs` `brand_label`, :651
  - `dc-cli` `pair.rs`, :185
  - If the gfps plan also adds `Brand::Google`, the second branch to merge reuses it.
- `crates/dc-protocol/src/lib.rs`: `pub mod pixel;` (Task 1).
- `crates/dc-protocol/src/model.rs`: `MAESTRO_UUID` (Task 1).
- `crates/dc-protocol/src/sony/scrub.rs`: no change. Galaxy already made `Hit`, `hits`,
  `placeholder`, `RAW_PLACEHOLDER` and `NAME_MASK` `pub(crate)`, and Task 9 reuses them.
- `fuzz/Cargo.toml`: one `[[bin]]` entry (Task 2).
- `crates/dc-api/src/manager.rs` (Task 6):
  - `Kind::Pixel`, and one `Kind::of` line before the Sony match
  - one arm in each of `unreadable`, `snapshot`, `protocol_header`, `session_of` and `upsert`
- `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Pixel`, with one arm in each of
  `profile`, `run` and `unreadable` (Task 6 stub, then Task 7).
- `crates/dc-api/src/snapshot.rs` (Task 6):
  - the field `pixel`, `None` in `not_connected`
  - the variant `Setting::Pixel`
  - one `make_stale` line that visits the Pixel readings
  - re-exports
- `crates/dc-api/src/lib.rs`: `mod pixel_snapshot;` and re-exports (Task 6).
- `crates/dc-api/src/session/mod.rs`: `pub(crate) mod pixel;` (Task 7).
- The exhaustive `Setting` matches get one `Setting::Pixel(_)` arm each (Task 6). Find every
  site with `grep -rn "Setting::VoiceNotifications" crates`:
  - `session/sony_v1/write.rs` (:48, :203)
  - `session/galaxy/write.rs` (:378-388)
  - `dc-app` `view/galaxy/page.rs` (:309-319)
  - `dc-cli` `main.rs` (:366)
- `crates/dc-api/src/testing.rs`: the `model: Pixel Buds` fixture header (Task 6).
- `crates/dc-api/src/frames.rs`: `TapScrubber::Pixel`, plus one `open` arm on `MAESTRO_UUID`
  (Task 9).
- `crates/dc-cli/src/args.rs`: one `Change::Pixel` subcommand line. `main.rs`: `mod` lines and
  one arm each in `setting()` and `confirmed_value()`. `render.rs`: one branch. `select.rs`: one
  call (Task 10).
- Docs (Task 12):
  - one row each in `docs/brands.md`, `docs/devices.md` and the `upstream-sync.md` brand-modules
    table, plus deviation rows
  - interface-request rows
  - a `docs/m1-follow-ups.md` group
  - a CHANGELOG `Unreleased` entry

## Interface requests

- **Transport: none.** Pixel opens the existing `LinkProfile::Rfcomm { service: MAESTRO_UUID }`
  through the BlueZ Profile1 path, as upstream does (`socketByProfile.js:37-46`). No L2CAP, GATT,
  channel lookup or handshake is added, and Windows and macOS are unchanged.
- **Interface changes** (each gets a `docs/interface-requests.md` row in its owning task, rule C8):
  - `dc-core` `Brand::Google` (Task 5). It is shared with the gfps plan, and the second branch to
    merge reuses it.
  - `dc-protocol` `model::MAESTRO_UUID` and the module `dc_protocol::pixel` (Tasks 1 to 4).
  - `dc-api` `DeviceSnapshot::pixel`, `Setting::Pixel`, `PixelReadings`, `PixelSetting`,
    `PixelEqPreset`, and the re-exported `NoiseMode`, `AncState`, `EqBands` (Task 6).
  - `dc-api` test helper: the `model: Pixel Buds` fixture header (Task 6).
  - `dc-protocol` `PixelScrubber`, and `dc-api` `TapScrubber::Pixel` (Task 9).

## Calls made in this plan (owner to check)

1. **One model entry, recognised by the Maestro UUID alone.**
   - The name is `Pixel Buds` (`googleBudsDevice.js:92`), the class Earbuds, and the parts left,
     right and case.
   - Upstream's battery slots are 1 left, 2 right, 3 case (`googleBudsDevice.js:67-69`), fed from
     runtime fields 2, 3 and 1 (`googleBudsProtocol.js:368-379`).
   - A feature a particular model lacks shows up at read time, as a refused read (call 7). It is
     never probed with a write (rule A10).
2. **The channel is learned from the buds, and we never send first.**
   - The session waits for a software-info RESPONSE that has:
     - a candidate channel id (18, 19, 21, 23, 24, 26; `googleBudsConfig.js:92`)
     - service `0x7ede71ea`, method `0x7199fa44`
     - call id `0xffffffff` (`googleBudsSocket.js:17`, `:214-220`)
   - Upstream never sends GET_SOFTWARE_INFO and waits forever.
   - We wait `CHANNEL_WAIT` = 5 s (ours, the Galaxy `REPLY_WAIT`). Then every reading is
     `Error(NoReply)`. The session keeps listening, and a late software info still starts the
     chain.
   - The first hardware step checks that the buds really volunteer it.
3. **Init follows upstream's chain, with a per-read timeout.**
   - On the channel: subscribe runtime info (call id 1), then subscribe settings changes (call
     id 4) (`googleBudsSocket.js:77-78`, `:222-244`).
   - On the first runtime-info push, the reads run one at a time, each after the previous reply:
     1. gesture loop (setting 12, call id 3)
     2. ANC state (13, call 2)
     3. Volume EQ (15, call 5)
     4. current EQ (16, call 6)
     5. last saved EQ (18, call 7)

     (`:90-93`, `:106-187`)
   - Deviations:
     - Each read waits at most `READ_WAIT` = 3 s, taken from upstream's
       `WRITE_REFRESH_TIMEOUT_MS`, `:27`. With no reply, that reading is `Error(NoReply)` and the
       chain goes on. Upstream has no read timeout, so its chain stalls.
     - If no runtime info arrives within 3 s of the subscribes, the battery is `Error(NoReply)`
       and the chain starts anyway. Upstream would never read.
   - `SessionCommand::Refresh` runs the same five reads again, all `Snapshot`. The battery is
     push-only and is not re-asked.
4. **Writes are confirmed by read-back, as upstream does, but only an equal value counts.**
   - Call ids follow upstream: the first write is 101 and its read-back 102, the next write 103,
     and so on (`googleBudsSocket.js:25`, `:34`, `:357`, `:383`).
   - The flow:
     1. Send WRITE_SETTING once, and the reading becomes `Pending`.
     2. Wait ≤ 3 s for a RESPONSE or SERVER_ERROR with our call id (`WRITE_RESPONSE_TIMEOUT_MS`,
        `:26`, `:198-208`).
     3. Send READ_SETTING for that setting, and wait ≤ 3 s more (`:372-400`, `:430-449`).
   - The outcome:
     - `Confirmed` only if the write reply has status OK **and** the read-back holds exactly the
       requested value.
     - A non-OK status or a SERVER_ERROR still triggers the read-back, as upstream does (`:204-206`).
       The outcome is `NotConfirmed`, with the read value as `last_confirmed`.
     - Either timeout is `NotConfirmed`. Nothing is re-sent.
   - A settings-change push during a pending write updates the reading's `last_confirmed`. It
     does not finish the write; only the read-back does.
   - A reply for a call id we are not waiting on is ignored, as upstream does (`:373-376`).
   - One write at a time: a second one gets `WritePending`. Upstream queues writes (`:346-370`),
     and a queue would send a write the user may have abandoned.
5. **No floats (rule A8): EQ gains are whole dB in `i8`, -6..=6.**
   - On the wire each band is a protobuf float32, fields 1-5 (`googleBudsProtocol.js:219-230`,
     `:298-320`). The UI step is 1 dB over ±6 (`equalizerWidget.js:15-17`,
     `configureWindow.js:137`).
   - Encoding uses a table of IEEE-754 bit patterns. Decoding is integer bit arithmetic only:
     - NaN or ±∞ is `NotFinite`.
     - A finite value outside [-6, 6] is `OutOfRange`. Upstream clamps (`:319`, and `:454` on
       write); this is a deviation, since a clamped value is a guess (rule A1).
     - Everything else rounds half toward +∞, as upstream's `Math.round`
       (`googleBudsDevice.js:356`, `:373`).
   - The preset is matched on the rounded whole-dB bands, as upstream does (`:392-401`).
6. **Noise modes offered.**
   - Off, Transparency and Noise Cancelling are always offered, in upstream's order
     (`googleBudsDevice.js:197-231`). Adaptive is offered when the gesture loop lists it or the
     current state is Adaptive (`:258-266`, `:333-336`).
   - Until the gesture loop is read, the modes reading is `Error(NotReadYet)` (or its read error),
     and `set noise-control adaptive` is refused with `StateUnknown`.
   - Adaptive when it is not offered is refused with `FeatureNotOnModel`.
   - The wire values differ by field:
     - ANC state: 1 off, 2 active (noise cancelling), 3 aware (transparency), 4 adaptive
       (`googleBudsConfig.js:44-49`).
     - Gesture loop: 1 active, 2 off, 3 aware, 4 adaptive (`googleBudsProtocol.js:271-279`).
   - An ANC state outside 1-4 is `Unknown(raw)` (rule A3). It is shown as "unrecognised value",
     and any write from it is allowed, because writes are absolute.
7. **A refused read is `Unsupported`, and a missing field is `NotReported`.**
   - A READ_SETTING reply with a status other than OK becomes
     `Unsupported { reason: "the buds do not report <setting> (status <n>)" }`. Upstream only
     logs it (`googleBudsSocket.js:183-185`) and otherwise keeps the old value.
   - A reply with status OK that lacks the setting field is `Error(NotReported)`. Upstream returns
     `null` and changes nothing.
8. **Battery.**
   - State 2 is charging, 1 not charging, and 0 or absent `charging: None`. Upstream says
     "discharging" for anything but 2 (`googleBudsProtocol.js:364`). Any other state value is
     also `None`, and the raw value is kept in `ChargeState::Other(raw)`.
   - A level of 0 is `Error(NotReported)`, as for Sony and Galaxy. Upstream treats 0 as invalid
     (`googleBudsDevice.js:269-274`).
   - A level above 100 is `Error(InvalidValue)`. Upstream clamps (`:363`).
   - A sub-message with no level is `Error(NotReported)` (`:359-361`).
   - Each runtime-info push replaces all three parts. A part the push does not carry becomes
     `Error(NotReported)`. Upstream merges pushes and keeps the old value (`googleBudsDevice.js:324`),
     which shows a stale value as current (rule A2).
   - A push with no field 6 changes nothing (`googleBudsProtocol.js:172-174`).
9. **Firmware** is the most frequent version string in the software info. On a tie it is the
   first one, as upstream does (`googleBudsDevice.js:291-321`). A version is the leftmost match
   of `\d+(\.\d+)+` (`googleBudsProtocol.js:339`), matched by hand on bytes.
   - With no version, firmware is `Error(NotReported)`.
   - The freshness is `Snapshot` (read at connect).
   - A mismatch between versions is logged at debug level, versions only.
10. **Frames and protobuf are parsed exactly. Unknown parts are skipped, never fatal.**
    - The HDLC codec (`googleBudsProtocol.js:21-114`):
      - A frame of 1 to 5 bytes is `TooShort`. A bad CRC is `BadCrc`. An address with no end
        bit within 5 bytes is `BadAddress`. A control byte other than `03` is `BadControl`.
      - Upstream drops all of these silently (`:93-113`). We count them and log their kind only.
      - An empty frame (`7e 7e`) is not an error.
      - An escape byte right before a flag is `BadEscape`.
      - A frame longer than `MAX_FRAME_BYTES` = 4096 (ours; rule D5) is `TooLong`, and the decoder
        resyncs at the next flag.
    - Protobuf:
      - Wire types 0, 1, 2 and 5 parse; type 1 (fixed64) is skipped. Upstream stops parsing at
        type 1 (`:411-413`).
      - Types 3, 4, 6 and 7 are `BadWireType`, and that whole message is dropped, never partly
        applied (rule A8). Upstream keeps the fields before it.
      - A varint longer than 10 bytes is `VarintTooLong`.
    - A field is found by number and wire type, the first one winning, as upstream's `find` does.
    - Unknown fields, setting ids and methods are skipped (rule A9).
    - An unknown SERVER_STREAM is answered with CLIENT_ERROR status 9, as upstream does
      (`googleBudsSocket.js:210-211`, `:498-508`). This is protocol hygiene, not a setting.
11. **Volume EQ and gesture-loop booleans** accept 0 and 1 only. Any other varint is `OutOfRange`.
    Upstream reads `!== 0` (`googleBudsProtocol.js:270`, `:295`).
12. **The settings-change stream applies ANC state, Volume EQ and the current EQ, all `Live`**
    (`googleBudsSocket.js:484-496`). Any other setting field in the stream is skipped.
13. **The preset is derived in dc-api, never in a front end** (rule C5).
    - `eq_preset` is one of Default, Bass Boost, Bass Reducer, Balanced, Vocal Boost, Clarity,
      Last Saved or Custom, from `googleBudsConfig.js:64-71` and `configureWindow.js:78-87`.
    - A static preset match wins over Last Saved (`googleBudsDevice.js:392-401`).
    - Writing a preset writes its bands (`googleBudsConfig.js:62-63`).
    - Writing `last-saved` needs a `Live` or `Snapshot` last saved EQ, and is refused with
      `StateUnknown` otherwise. `custom` is not writable as a preset; use `eq-bands`.

## Global Constraints

- **Library crates:**
  - no `unwrap`/`expect`/`panic!`/indexing/`todo!`
  - `thiserror` errors; every public item documented
  - no `f32`/`f64` (call 5)
  - no `_ =>` over our enums; open device values keep `Unknown(raw)` or `Other(raw)`
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates. Every file in
  `dc-protocol/src/pixel/`, and each ported `dc-api` session file, starts with a header naming
  the upstream file(s) and `c7d169b`, with the upstream copyright line, as `hint.rs` does.
- **No new dependencies.** `dc-transport` does not change.
- **Privacy:**
  - Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()`, never
    an address or a name.
  - Software-info strings other than the version match are never logged.
  - No raw frames in logs unless `--trace-frames`.
- **Provenance:** every expected value in a test carries a provenance comment, in one of these
  forms:
  - `// derived-upstream: <file>:<lines or function>, c7d169b`. Add ", computed by hand from the
    algorithm (independent script)" for frame bytes. The implementer recomputes them with their
    own script, never with our codec.
  - `// derived-doc: <url>, <date>`
  - `// observed: …`

  Our own output is never an expected value.
- **Synthetic inputs:** the battery levels, firmware text and setting values in the fixtures are
  chosen by us, not observed. Each fixture header says so.
- **Test data:** addresses `02:00:00:xx:xx:xx`. Names "Pocket Buds", "Desk Laptop".
- **Writes** follow call 4: never re-sent, never built from a stale or unknown value.
- **Interface changes** to `dc-core`, `dc-protocol` and `dc-api` get a row in
  `docs/interface-requests.md` (rule C8), in the task that makes them.
- **Gates before every commit:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo nextest run --workspace`
  - `cargo deny check`
  - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`

  Run the targeted crate's tests locally. The full gates run on the PR's CI.
- **Tests:** new behaviour starts with a failing test, committed with the code that makes it
  pass. Never delete, ignore or loosen a test.
- **Commits:** `git commit -s`, with no co-author trailer.

## Review Focus

1. **A device advertising both Maestro and Fast Pair.**
   - It is `Kind::Pixel` and opens only `MAESTRO_UUID`.
   - Owner: Task 6 `maestro_and_fast_pair_is_pixel`.
2. **Every frame carries the service id `0x7ede71ea`, which holds a `7e` byte.**
   - Encoding must escape it to `7d 5e`, inside the CRC'd payload and in the CRC bytes too.
   - Owner: Task 2 `escapes_flag_and_escape_bytes`, and Task 4's frame vectors, every one of which
     contains `7d 5e`.
3. **The buds report a part, then drop it** (the case closed or out of range).
   - The case becomes `Error(NotReported)` on the next push. It never keeps 40% as `Live`.
   - Owner: Task 7 `part_missing_from_a_push_is_not_reported`.
4. **A write the buds answer with SERVER_ERROR, or whose read-back still shows the old value.**
   - The outcome is `NotConfirmed`, the old value is shown, exactly one WRITE_SETTING is sent,
     and the read-back is still sent.
   - Owner: Task 8 `server_error_is_not_confirmed_after_read_back`,
     `old_value_in_read_back_is_not_confirmed`.
5. **A non-whole or out-of-range float from the buds.**
   - 2.999 reads as 3, 0.5 as 1 and -0.5 as 0 (`Math.round`). 6.5 is `OutOfRange`, never 6. NaN
     is `NotFinite`. No float type is used anywhere.
   - Owner: Task 4 `gain_bits_round_like_math_round`, `gain_outside_six_is_out_of_range`.

---

### Task 1: dc-protocol: Maestro UUID, model entry and match

**Files:**
- Create: `crates/dc-protocol/src/pixel/mod.rs`, `crates/dc-protocol/src/pixel/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (one line: `pub mod pixel;`)
- Modify: `crates/dc-protocol/src/model.rs` (one constant)
- Test: `models.rs` tests

**Interfaces:**
- Produces, in `model.rs`:
  - `pub const MAESTRO_UUID: Uuid128` = `25e97ff7-24ce-4c4c-8951-f764a708f7b5`
    (`googleBudsConfig.js:5`).
- Produces, in `pixel::models`:
  - `pub struct PixelModel { pub name: &'static str, pub class: DeviceClass, pub parts: &'static [Part] }`
  - `pub static PIXEL_BUDS: PixelModel`: `"Pixel Buds"`, `Earbuds`, `[Left, Right, Case]`
  - `pub fn match_pixel(facts: &DeviceFacts<'_>) -> Option<&'static PixelModel>`. It returns
    `Some` exactly when `facts.uuids` contains `MAESTRO_UUID`. The name and modalias are not used
    (`googleBudsDevice.js:18-26`).

- [ ] **Step 1: Write failing tests**, each with a provenance comment:
  - `maestro_uuid_bytes`: `MAESTRO_UUID == Uuid128::parse("25e97ff7-24ce-4c4c-8951-f764a708f7b5")`
    (`googleBudsConfig.js:5`).
  - `maestro_uuid_matches_pixel_buds`: uuids `[MAESTRO_UUID]`, name `None`, modalias `None` →
    `Some(&PIXEL_BUDS)`.
  - `maestro_with_other_uuids_matches`: `[SPP_UUID, fast pair df21fe2c-…, MAESTRO_UUID]` → `Some`.
  - `no_maestro_is_none`: `[SPP_UUID]` with name "Pixel Buds Pro" → `None`. The name never
    matches.
  - `pixel_entry_is_translated`: name `"Pixel Buds"` (`googleBudsDevice.js:92`), class
    `Earbuds`, parts `[Left, Right, Case]` (`googleBudsDevice.js:67-69`).
- [ ] **Step 2:** `cargo nextest run -p dc-protocol pixel` → FAIL (module missing).
- [ ] **Step 3:** Implement, with the port header.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Pixel Buds model entry and Maestro match`.

### Task 2: dc-protocol: HDLC frame codec

**Files:**
- Create: `crates/dc-protocol/src/pixel/hdlc.rs`
- Create: `fuzz/fuzz_targets/pixel_frame.rs`, plus a `[[bin]]` entry in `fuzz/Cargo.toml`
- Test: `hdlc.rs` unit tests and proptests

**Interfaces:**
- Produces:
  - `pub struct Channel(u8)`:
    - `Channel::new(id: u32) -> Option<Channel>`, for the candidates 18, 19, 21, 23, 24, 26 only
      (`googleBudsConfig.js:92`)
    - `Channel::id(self) -> u32`
    - `Channel::address(self) -> u32` = `(source & 0x0f) << 6 | (target & 0x0f) << 10`. The
      peers are Maestro A 10 or B 13, with case 2, left 3 or right 4 (`:84-115`).
  - `pub const CANDIDATE_CHANNELS: [u8; 6]`.
  - `pub fn crc32(bytes: &[u8]) -> u32`: reflected `0xedb88320`, init and xorout `0xffffffff`
    (`googleBudsProtocol.js:10-19`, `:514-519`).
  - `pub fn encode(channel: Channel, data: &[u8]) -> Vec<u8>`. The output is `7e`, then the
    escaped (address varint, `03`, data, CRC-32 LE), then `7e`. The address encoding is
    `:473-482`: 7-bit groups, LSB first, each shifted left 1, with the end bit 1 on the last.
    Bytes `7e` and `7d` become `7d, b ^ 0x20` (`:68-91`).
  - `pub struct HdlcFrame { pub address: u32, pub data: Vec<u8> }`.
  - `pub enum FrameError { TooShort { len: usize }, BadCrc, BadAddress, BadControl(u8), BadEscape, TooLong }`.
  - `pub fn decode_frame(unescaped: &[u8]) -> Result<HdlcFrame, FrameError>`. It checks the body
    between flags, after unescaping (`:93-113`), and is public for the scrubber.
  - `pub struct Decoder`, with `new()`, `push(&mut self, &[u8]) -> Vec<Result<HdlcFrame, FrameError>>`
    and `skipped(&self) -> usize` (bytes before the first flag). It handles split and joined
    frames (`:28-66`) and holds at most `MAX_FRAME_BYTES` = 4096.

- [ ] **Step 1: Write failing tests:**
  - `crc32_check_value`: `crc32(b"123456789") == 0xcbf43926`. Provenance: derived-doc, the
    CRC-32/ISO-HDLC check value (https://reveng.sourceforge.io/crc-catalogue/all.htm, read
    2026-11-30). It also equals `googleBudsProtocol.js:10-19`.
  - `channel_addresses`: 18→`0xa80` and bytes `00 2b`; 19→`0xe80` `00 3b`; 21→`0x1280`
    `00 4b`; 23→`0xb40` `80 2d`; 24→`0xf40` `80 3d`; 26→`0x1340` `80 4d`. Provenance:
    `googleBudsConfig.js:94-115` and `googleBudsProtocol.js:473-482`, computed by hand from the
    algorithm (independent script).
  - `non_candidate_channel_is_none`: `Channel::new(20)` and `Channel::new(0)` → `None`
    (`addressForChannel` default `null`, `:108-109`).
  - `encodes_subscribe_runtime_info`: `encode(ch18, <rpc bytes>)` equals the Task 4 vector
    `out sub runtime` below.
  - `escapes_flag_and_escape_bytes`: data `[7e, 7d, 01]` on channel 18 contains `7d 5e 7d 5d`, and
    decodes back to the same data.
  - `decodes_split_and_joined_frames`: the Task 4 `in anc=2` vector split at every byte offset,
    then two vectors joined, give the same frames.
  - `short_frame_is_too_short`: `7e 00 2b 03 7e` → `TooShort { len: 3 }`.
  - `bad_crc_is_bad_crc`: a vector with its last CRC byte changed.
  - `bad_control_is_bad_control`, `address_without_end_bit_is_bad_address` (six bytes with the
    low bit clear).
  - `escape_before_flag_is_bad_escape`: `… 7d 7e`.
  - `empty_frame_is_not_an_error`: `7e 7e` yields nothing.
  - `bytes_before_first_flag_are_skipped`: `skipped()` counts them (`googleBudsProtocol.js:32-38`).
  - `oversized_frame_is_too_long_then_resyncs`.
  - proptest `encode_then_decode_round_trips` (any channel, data ≤ 512 bytes), and proptest
    `decoder_never_panics` (any bytes).
- [ ] **Step 2:** FAIL. **Step 3:** implement, and add the fuzz target (`Decoder::push` on
  arbitrary bytes).
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Pixel Buds HDLC frame codec`.

### Task 3: dc-protocol: protobuf wire format and the Maestro RPC packet

**Files:**
- Create: `crates/dc-protocol/src/pixel/proto.rs`, `crates/dc-protocol/src/pixel/rpc.rs`
- Test: unit tests and proptests in both

**Interfaces:**
- Produces, in `proto.rs`:
  - `pub enum WireValue<'a> { Varint(u64), Fixed64([u8; 8]), Bytes(&'a [u8]), Fixed32([u8; 4]) }`
  - `pub struct Field<'a> { pub number: u32, pub value: WireValue<'a> }`
  - `pub fn fields(bytes: &[u8]) -> Result<Vec<Field<'_>>, ProtoError>`, as
    `googleBudsProtocol.js:381-420` with call 10's differences
  - `pub enum ProtoError { Truncated, VarintTooLong, BadWireType(u8), FieldNumberZero }`
  - The writers `put_varint(out, number, value)`, `put_fixed32(out, number, [u8; 4])` and
    `put_bytes(out, number, &[u8])` (`:443-460`). The varint writer is `:462-471`, and like
    upstream it writes only the low 32 bits (`value >>> 0`). Our writer takes `u32`.
  - `pub fn find_varint(fields, number) -> Option<u64>`, `find_bytes`, `find_fixed32`: the first
    field with that number and that wire type (call 10).
- Produces, in `rpc.rs`:
  - `pub const MAESTRO_SERVICE: u32 = 0x7ede71ea` (`googleBudsConfig.js:20`)
  - `pub enum Method { GetSoftwareInfo, SubscribeRuntimeInfo, SubscribeSettingsChanges, WriteSetting, ReadSetting, Unknown(u32) }`,
    with ids `0x7199fa44`, `0xe61e8290`, `0x2821adf5`, `0x9e8c9a1d` and `0xaed0ae51` (`:22-28`).
    It has `Method::id()` and `Method::from_id()`.
  - `pub enum PacketType { Request, Response, ClientError, ServerError, ServerStream, Unknown(u64) }`
    = 0, 1, 4, 5, 7 (`:7-13`).
  - `pub enum Status { Ok, FailedPrecondition, Other(u64) }` = 0, 9 (`:15-18`).
  - `pub struct RpcPacket { pub kind: PacketType, pub channel: u32, pub service: u32, pub method: Method, pub payload: Vec<u8>, pub status: Status, pub call_id: u32 }`.
  - `pub fn encode(packet: &RpcPacket) -> Vec<u8>`. It writes the fields 1 to 7 in order, every
    one even when zero: 1 type, 2 channel, 3 service (fixed32), 4 method (fixed32), 5 payload,
    6 status, 7 call id (`googleBudsProtocol.js:116-126`).
  - `pub fn decode(bytes: &[u8]) -> Result<RpcPacket, RpcError>`. An absent field is 0 or empty,
    as protobuf and upstream do (`:128-166`). A channel or call id above `u32::MAX` is
    `RpcError::OutOfRange { field }`. `RpcError` wraps `ProtoError`.

- [ ] **Step 1: Write failing tests:**
  - `varint_vectors`: 0 → `00`, 127 → `7f`, 128 → `80 01`, 300 → `ac 02`, `0xffffffff` →
    `ff ff ff ff 0f`. Provenance: derived-doc, https://protobuf.dev/programming-guides/encoding/
    (read 2026-11-30), and `googleBudsProtocol.js:462-471`.
  - `ten_byte_varint_limit`: an 11-byte varint → `VarintTooLong`.
  - `fixed64_is_skipped`: `09` plus 8 bytes, then `10 05` → one field, `2 = Varint(5)`.
  - `group_wire_type_is_an_error`: `0b …` → `BadWireType(3)`.
  - `truncated_bytes_field_is_truncated`: `0a 05 01 02` → `Truncated`.
  - `first_field_wins`: `08 01 08 02` → `find_varint(1) == Some(1)`.
  - `encodes_subscribe_runtime_info_packet`: Request, channel 18, `SubscribeRuntimeInfo`, empty
    payload, Ok, call 1 → `08 00 10 12 1d ea 71 de 7e 25 90 82 1e e6 2a 00 30 00 38 01`.
    Provenance: `googleBudsProtocol.js:116-126` and `googleBudsSocket.js:222-232`, computed by
    hand from the algorithm (independent script).
  - `decodes_software_info_packet`: the unescaped Task 4 `in sw-info` data → Response,
    channel 18, `GetSoftwareInfo`, call id `0xffffffff`, status Ok.
  - `call_id_above_u32_is_out_of_range`.
  - proptest `rpc_round_trips` (any packet with known kind, method and status).
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: protobuf wire format and Maestro RPC packet`.

### Task 4: dc-protocol: Pixel messages (settings, runtime info, firmware, requests)

**Files:**
- Create: `crates/dc-protocol/src/pixel/messages.rs`, plus `messages/tests.rs` if it passes 800
  lines
- Modify: `fuzz/fuzz_targets/pixel_frame.rs` (also run `rpc::decode` and `classify` on each
  frame)
- Test: unit tests and proptests

**Interfaces:**
- Consumes: Task 2 `encode` and `Channel`; Task 3 `RpcPacket`, `fields`, writers.
- Produces:
  - `pub enum SettingId { AncGestureLoop, CurrentAncState, VolumeEqEnable, CurrentUserEq, LastSavedUserEq }`
    = 12, 13, 15, 16, 18 (`googleBudsConfig.js:36-42`).
  - `pub enum NoiseMode { Off, NoiseCancelling, Transparency, Adaptive }`, the closed write set,
    with wire values 1, 2, 3, 4 (`:44-49`).
  - `pub enum AncState { Known(NoiseMode), Unknown(u64) }`.
  - `pub struct GestureLoop { pub active: bool, pub off: bool, pub aware: bool, pub adaptive: bool }`,
    from fields 1, 2, 3, 4 (`googleBudsProtocol.js:246-282`).
  - `pub struct EqBands([i8; 5])`: `EqBands::new([i8; 5]) -> Option<Self>` (each in -6..=6) and
    `bands()`.
  - `pub enum EqPreset { Default, BassBoost, BassReducer, Balanced, VocalBoost, Clarity }`, with
    `EqPreset::bands()`, `ALL`, and `EqPreset::of(EqBands) -> Option<EqPreset>`. The bands are
    `[0,0,0,0,0]`, `[5,3,0,0,0]`, `[-5,-1,0,0,0]`, `[-3,1,1,-1,3]`, `[-1,0,4,2,0]` and
    `[-2,0,2,3,5]` (`googleBudsConfig.js:64-71`). The upstream ids are default, heavy-bass,
    light-bass, balanced, vocal-boost and clarity, and the labels come from
    `configureWindow.js:78-87`.
  - `pub fn gain_from_bits(bits: u32) -> Result<i8, MessageError>` and
    `pub fn bits_of_gain(gain: i8) -> Option<u32>`, as call 5.
  - `pub enum ChargeState { Unknown, NotCharging, Charging, Other(u64) }` = 0, 1, 2
    (`googleBudsConfig.js:30-34`).
  - `pub enum PartBattery { Level { percent: u8, state: ChargeState }, NoLevel, ZeroLevel, LevelOutOfRange(u64) }`.
  - `pub struct RuntimeBattery { pub left: Option<PartBattery>, pub right: Option<PartBattery>, pub case: Option<PartBattery> }`.
    Here `None` means the push did not carry the part. Field 6 holds sub-fields 2 left, 3 right
    and 1 case (`googleBudsProtocol.js:168-193`, `:348-379`).
  - `pub fn decode_runtime_info(payload: &[u8]) -> Result<Option<RuntimeBattery>, MessageError>`.
    `None` when there is no field 6.
  - `pub enum SettingValue { GestureLoop(GestureLoop), AncState(AncState), VolumeEq(bool), CurrentEq(EqBands), LastSavedEq(EqBands) }`.
  - `pub fn decode_setting(payload: &[u8], id: SettingId) -> Result<Option<SettingValue>, MessageError>`.
    It reads field 4 (bytes), then the setting's field number with its wire type: 12 bytes, 13
    varint, 15 varint, 16 and 18 bytes of five fixed32 fields (`:232-320`). `None` when the field
    is absent (call 7).
  - `pub struct SettingsChange { pub anc: Option<AncState>, pub volume_eq: Option<bool>, pub eq: Option<EqBands> }`,
    and `pub fn decode_settings_change(payload) -> Result<SettingsChange, MessageError>`
    (`googleBudsSocket.js:484-496`).
  - `pub fn decode_firmware(payload) -> Result<Vec<String>, MessageError>`: every length-delimited
    sub-field of every length-delimited top-level field, whatever its number, through `version_in(&[u8]) -> Option<&str>`
    (`googleBudsProtocol.js:322-346`). And `pub fn pick_firmware(&[String]) -> Option<&str>`
    (call 9).
  - `pub enum MessageError { Proto(ProtoError), NotFinite, GainOutOfRange, BoolOutOfRange(u64) }`.
  - `pub enum Request { SubscribeRuntimeInfo, SubscribeSettingsChanges, Read(SettingId), WriteAncState(NoiseMode), WriteVolumeEq(bool), WriteEq(EqBands), ClientError { method: Method } }`,
    with `Request::frame(&self, channel: Channel, call_id: u32) -> Vec<u8>`, the full HDLC frame.
    The payloads are `:195-230`, and `ClientError` carries status 9 (`googleBudsSocket.js:498-508`).
  - `pub enum Inbound { SoftwareInfo, RuntimeInfo, ReadReply, SettingsChange, WriteReply { server_error: bool }, OtherStream, Other }`,
    with `pub fn classify(packet: &RpcPacket) -> Inbound`. The rules are
    `googleBudsSocket.js:69-211`:
    - Only service `0x7ede71ea` counts. The call id is left to the session.
    - Software info needs a Response on a candidate channel with call id `0xffffffff`.
    - A write reply is a Response or a ServerError.

**Frame vectors** (channel 18; every one computed by hand from the algorithm with an independent
script, `googleBudsProtocol.js` + `googleBudsConfig.js` at c7d169b; the values inside are ours,
synthetic). The implementer recomputes each one with their own script before using it:

```
in sw-info (versions "1.2.300" x3, call 0xffffffff):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 44 fa 99 71 2a 21 0a 09 0a 07 31 2e 32 2e 33 30 30 12 09 0a 07 31 2e 32 2e 33 30 30 1a 09 0a 07 31 2e 32 2e 33 30 30 30 00 38 ff ff ff ff 0f 53 98 ce 22 7e
out sub runtime (call 1):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 00 30 00 38 01 af f7 cf 5d 7e
out sub settings (call 4):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 00 30 00 38 04 61 24 ec 87 7e
in runtime L72 not charging, R65 charging, case 40 not charging (stream, call 1):
  7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 14 32 12 0a 04 08 28 10 01 12 04 08 48 10 01 1a 04 08 41 10 02 30 00 38 01 fa 08 2b 6a 7e
in runtime L71, R65 charging, no case:
  7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 90 82 1e e6 2a 0e 32 0c 12 04 08 47 10 01 1a 04 08 41 10 02 30 00 38 01 5e f1 c5 e0 7e
out read 12 (call 3):   7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0c 30 00 38 03 e1 cf 7d 5d 14 7e
out read 13 (call 2):   7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 02 c7 d6 1a 5e 7e
out read 15 (call 5):   7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0f 30 00 38 05 04 10 be ba 7e
out read 16 (call 6):   7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 06 ed 41 07 c1 7e
out read 18 (call 7):   7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 12 30 00 38 07 1b 22 c0 cc 7e
in gesture loop active+off+aware, no adaptive (call 3):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 0c 22 0a 62 08 08 01 10 01 18 01 20 00 30 00 38 03 25 e8 47 82 7e
in anc=2 noise cancelling (call 2):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 02 eb 66 6a 53 7e
in volume eq on (call 5):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 78 01 30 00 38 05 03 8b 78 89 7e
in eq [5,3,0,0,0] (call 6):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 a0 40 15 00 00 40 40 1d 00 00 00 00 25 00 00 00 00 2d 00 00 00 00 30 00 38 06 3b 53 70 dd 7e
in last saved [-1,0,4,2,0] (call 7):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 92 01 19 0d 00 00 80 bf 15 00 00 00 00 1d 00 00 80 40 25 00 00 00 40 2d 00 00 00 00 30 00 38 07 dc 6d 3b ed 7e
in last saved FAILED_PRECONDITION (call 7):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 00 30 09 38 07 7d 5e 93 ef 87 7e
in settings stream anc=3 transparency (call 4):
  7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 f5 ad 21 28 2a 04 22 02 68 03 30 00 38 04 5c b1 ae c0 7e
out write anc=1 off (call 101):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 68 01 30 00 38 65 e0 bf f8 e1 7e
in write reply ok (call 101):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 00 38 65 ae 9d 33 76 7e
in write reply SERVER_ERROR status 9 (call 101):
  7e 00 2b 03 08 05 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 00 30 09 38 65 c3 ab 8a 90 7e
out read-back 13 (call 102):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 0d 30 00 38 66 86 73 c5 14 7e
in read-back anc=1 (call 102):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 01 30 00 38 66 7a b9 15 5e 7e
in read-back anc=2 (call 102):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 04 22 02 68 02 30 00 38 66 aa c3 b5 19 7e
out write eq balanced [-3,1,1,-1,3] (call 101):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 1e 22 1c 82 01 19 0d 00 00 40 c0 15 00 00 80 3f 1d 00 00 80 3f 25 00 00 80 bf 2d 00 00 40 40 30 00 38 65 94 6f 64 e2 7e
out read-back 16 (call 102):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 02 20 10 30 00 38 66 b5 20 b5 8c 7e
in read-back eq balanced (call 102):
  7e 00 2b 03 08 01 10 12 1d ea 71 de 7d 5e 25 51 ae d0 ae 2a 1e 22 1c 82 01 19 0d 00 00 40 c0 15 00 00 80 3f 1d 00 00 80 3f 25 00 00 80 bf 2d 00 00 40 40 30 00 38 66 b8 df 48 ca 7e
out write volume eq off (call 101):
  7e 00 2b 03 08 00 10 12 1d ea 71 de 7d 5e 25 1d 9a 8c 9e 2a 04 22 02 78 00 30 00 38 65 cb 94 4e df 7e
in unknown stream method 0x12345678 (call 9):
  7e 00 2b 03 08 07 10 12 1d ea 71 de 7d 5e 25 78 56 34 12 2a 00 30 00 38 09 32 c9 73 8c 7e
out client error for it (status 9, call 9):
  7e 00 2b 03 08 04 10 12 1d ea 71 de 7d 5e 25 78 56 34 12 2a 00 30 09 38 09 14 74 f4 20 7e
```

- [ ] **Step 1: Write failing tests**, each citing the vector and the upstream lines:
  - `request_frames_match_vectors`: every `out` vector above, from `Request::frame`.
  - `runtime_info_parts`:
    - The first runtime vector gives left `Level { 72, NotCharging }`, right
      `Level { 65, Charging }`, case `Level { 40, NotCharging }`.
    - The second gives `case: None`.
  - `battery_level_rules`: level 0 → `ZeroLevel`; 101 → `LevelOutOfRange(101)`; a sub-message
    with only field 2 → `NoLevel`; state 5 → `Other(5)`; no state → `Unknown` (call 8).
  - `runtime_without_field_6_is_none`.
  - `decodes_each_setting`:
    - gesture loop `{ active, off, aware }` with no adaptive
    - anc `Known(NoiseCancelling)`
    - volume EQ `true`
    - current EQ `[5,3,0,0,0]`, last saved `[-1,0,4,2,0]`
  - `missing_setting_field_is_none`: an OK reply with an empty payload, for each id.
  - `anc_state_outside_1_to_4_is_unknown`: varint 7 → `Unknown(7)`.
  - `bool_other_than_0_or_1_is_out_of_range`: volume EQ 2 → `BoolOutOfRange(2)` (call 11).
  - `settings_change_carries_three_settings`: the stream vector gives `anc: Known(Transparency)`.
    A payload holding fields 13, 15 and 16 gives all three. A field 12 inside is skipped.
  - `gain_bits_round_like_math_round`. All bit patterns are IEEE-754 binary32, derived-doc
    (https://en.wikipedia.org/wiki/Single-precision_floating-point_format, read 2026-11-30); the
    rounding is upstream `Math.round`.
    - `0x00000000` → 0; `0x80000000` (-0.0) → 0
    - `0x3f000000` (0.5) → 1; `0xbf000000` (-0.5) → 0
    - `0x403fef9e` (2.999) → 3; `0x40c00000` → 6; `0xc0c00000` → -6
    - a subnormal → 0
  - `gain_outside_six_is_out_of_range`: `0x40d00000` (6.5) and `0x41000000` (8.0) →
    `GainOutOfRange`.
  - `nan_and_infinity_are_not_finite`: `0x7fc00000`, `0x7f800000`, `0xff800000`.
  - `bits_of_gain_table`: -6..=6 → for example 1 `0x3f800000`, 3 `0x40400000`, 5 `0x40a00000`,
    -1 `0xbf800000`, -3 `0xc0400000`, 0 `0x00000000`; 7 → `None`.
  - proptest `gain_round_trips` (-6..=6).
  - `presets_match_upstream_table` (`googleBudsConfig.js:64-71`), and
    `preset_of_unlisted_bands_is_none`.
  - `version_match_rules`. The expected values follow the regex `\d+(?:\.\d+)+`
    (`googleBudsProtocol.js:339`), leftmost and greedy:
    - `"v1.2.3-x"` → `"1.2.3"`; `"build 12 v3.4"` → `"3.4"`
    - `"1..2"` → none; `"12"` → none; `"a1.2.b"` → `"1.2"`
  - `firmware_majority_then_first`: `["1.2","1.3","1.3"]` → `"1.3"`; `["1.2","1.3"]` → `"1.2"`
    (`googleBudsDevice.js:300-310`).
  - `classify_rules`:
    - The software info is `SoftwareInfo`. The same packet on channel 20, or with call id 1, is
      `Other`.
    - The unknown-method stream is `OtherStream`.
    - The SERVER_ERROR write reply is `WriteReply { server_error: true }`.
    - Another service is `Other`.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the port header.
- [ ] **Step 4:** PASS; gates. Add the `docs/interface-requests.md` row for `dc-protocol::pixel`
  (Tasks 1 to 4) and `MAESTRO_UUID`.
- [ ] **Step 5:** Commit `dc-protocol: Pixel Buds messages and requests`.

### Task 5: dc-core `Brand::Google` and its arms

This task does not depend on any other, so run it first. It touches `dc-core`, `dc-app` and
`dc-cli`, and is kept small to merge cleanly.

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`Brand::Google`, documented "Google (Pixel Buds)")
- Modify: `crates/dc-app/src/view/add.rs`:
  - `art`: `Brand::Google => ArtKind::Earbuds`
  - `tone`: `Brand::Google => ToneKind::Neutral`. The mock has no Google tone, and mock first
    means no new colour.
- Modify: `crates/dc-app/src/view/device.rs` (`brand_label`: `Brand::Google => "Google"`)
- Modify: `crates/dc-cli/src/pair.rs` (`Brand::Google => "Google"`)
- Test: existing test modules (new tests only)

- [ ] **Step 1: Write failing tests:**
  - `brand_label_google` in `device.rs`: `"Google"`. This is a factual compatibility label (rule
    F5). The mock has no Pixel copy, so it is recorded as a mock gap in Task 12.
  - `google_hint_art_and_tone` in `add.rs`: a `Hint { brand: Google, .. }` gives `Earbuds` and
    `Neutral`.
- [ ] **Step 2:** FAIL. **Step 3:** implement (compile errors guide every arm, rule A3).
- [ ] **Step 4:** PASS; gates. Add the `docs/interface-requests.md` row for `dc-core`
  `Brand::Google`. If the gfps branch already added it, drop this task's `dc-core` edit and keep
  the tests.
- [ ] **Step 5:** Commit `dc-core: Brand::Google`.

### Task 6: dc-api Pixel wiring and snapshot

**Files:**
- Create: `crates/dc-api/src/pixel_snapshot.rs`
- Modify: `crates/dc-api/src/manager.rs`, `manager/supervisor.rs`, `snapshot.rs`, `lib.rs`,
  `testing.rs`, and the four `Setting` match sites (see Shared files)
- Create: `crates/dc-api/tests/manager/pixel.rs`, plus one `mod` line in the test harness
- Test: as above

**Interfaces:**
- Produces, in `pixel_snapshot.rs` (re-exported from the crate root, together with the protocol
  value types a front end needs: `NoiseMode`, `AncState`, `EqBands`):
  - `pub struct PixelReadings`:
    - `noise_control: Reading<WriteState<AncState>>`
    - `noise_modes: Reading<Vec<NoiseMode>>` (call 6)
    - `volume_eq: Reading<WriteState<bool>>`
    - `eq: Reading<WriteState<EqBands>>`
    - `eq_preset: Reading<PixelEqPreset>`, which has the freshness of `eq` (call 13)
    - `last_saved_eq: Reading<EqBands>`
  - `pub enum PixelEqPreset { Default, BassBoost, BassReducer, Balanced, VocalBoost, Clarity, LastSaved, Custom }`,
    with `label()` returning the `configureWindow.js:78-87` strings.
  - `pub enum PixelSetting { NoiseControl(NoiseMode), VolumeEq(bool), EqBands(EqBands), EqPreset(PixelEqPreset) }`.
  - `pub(crate) fn pixel_unreadable(s: &mut DeviceSnapshot, error: &ReadError)`.
  - `pub(crate) fn visit_pixel(p: &mut PixelReadings, v: &mut impl Visit)`, which `make_stale`
    uses as it uses `visit_galaxy`.
- `Kind::Pixel(&'static PixelModel)`. `Kind::of` checks `match_pixel` right after Galaxy and
  before the Sony match (and before gfps, when that lands).
- `SessionKind::Pixel { model }`:
  - `profile()` is `LinkProfile::Rfcomm { service: MAESTRO_UUID }`.
  - `run` is a stub that returns at once. Task 7 replaces it.
  - `unreadable` is `pixel_unreadable`.
- Snapshot rules:
  - A Pixel device has `brand = Some(Brand::Google)`, `model = Some("Pixel Buds")`,
    `class = Earbuds` and `parts = [Left, Right, Case]`. It has `pixel = Some(..)`,
    `settings = SettingsSupport::CliOnly` and `listening_modes` empty.
  - Every Sony-only field is `Unsupported { reason: "not available on Pixel Buds" }`.
  - `galaxy` is `None`.
  - On every non-Pixel device, `pixel` is `None`.
  - `protocol_header` is `None`.
  - Disconnected: last values become `Stale` (rule A2).
- `testing.rs`: the fixture header `model: Pixel Buds` presents uuids `[MAESTRO_UUID]` and no
  modalias.
- Every `Setting` match outside Pixel gets
  `Setting::Pixel(_) => ApiError::FeatureNotOnModel` (sessions), or `None` (the `dc-app` refusal
  filter).

- [ ] **Step 1: Write failing tests:**
  - `maestro_device_is_pixel`: uuids `[MAESTRO_UUID]`, name "Pocket Buds" → `Kind::Pixel`. The
    snapshot shows brand Google, model "Pixel Buds", parts L/R/case and `CliOnly`.
  - `maestro_and_fast_pair_is_pixel`: uuids `[df21fe2c-2515-4fdb-8886-f12c4d67927c, MAESTRO_UUID]`
    → `Kind::Pixel` (`gfpsDevice.js:15-22`).
  - `maestro_and_sony_uuid_is_pixel`: a hypothetical device with both, to fix the order. Pixel
    is checked before Sony.
  - `pixel_sony_fields_are_unsupported`.
  - `sony_and_galaxy_have_no_pixel_readings`: the XM4 and Buds Pro fixtures have `pixel == None`,
    and every other field is unchanged.
  - `make_stale_marks_pixel_readings`, and `make_stale_times_out_a_pending_pixel_write` (as the
    Galaxy pair in `snapshot.rs`).
  - `sony_and_galaxy_sessions_refuse_pixel_setting`.
  - `pixel_fixture_header_presents_maestro`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS (every existing Sony and Galaxy test passes untouched); gates. Add
  `docs/interface-requests.md` rows for `DeviceSnapshot::pixel`, `Setting::Pixel`,
  `PixelReadings`, `PixelSetting`, `PixelEqPreset` and the fixture header.
- [ ] **Step 5:** Commit `dc-api: Pixel Buds kind, snapshot readings and setting variant`.

### Task 7: dc-api Pixel session: channel, init chain and reads

**Files:**
- Create: `crates/dc-api/src/session/pixel.rs`, `crates/dc-api/src/session/pixel/values.rs`,
  `crates/dc-api/src/session/pixel/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (one line), `manager/supervisor.rs` (replace the
  stub with `run_pixel`)
- Create: `crates/dc-api/tests/fixtures/pixel_buds_init_derived.txt`
- Test: session tests on recorded byte streams

**Interfaces:**
- Consumes: Tasks 2 to 4 and Task 6.
- Produces:
  - `pub(crate) async fn run_pixel(link, model: &'static PixelModel, clock, state, commands) -> SessionEnd`,
    with the same signature shape as `run_galaxy`.
  - `values.rs`: the pure mapping from decoded messages to `PixelReadings`, the generic battery
    and firmware. It covers calls 6 to 9 and 13.
- Constants: `CHANNEL_WAIT` 5 s and `READ_WAIT` 3 s (calls 2 and 3), and the call ids 1, 4, 3, 2,
  5, 6 and 7 (`googleBudsSocket.js:17-24`).
- Behaviour: calls 2, 3 and 6 to 13.
  - Freshness:
    - Runtime info and settings-change pushes are `Live`.
    - Read replies and firmware are `Snapshot`.
  - A frame or message error is logged with `DeviceId::short()` and the error kind only. It
    changes nothing.
  - An unknown stream gets one CLIENT_ERROR frame.

- [ ] **Step 1: Write the fixture.** The header lines:
  - `provenance: derived-upstream`
  - `upstream: googleBudsSocket.js :55-196, googleBudsProtocol.js, c7d169b`
  - `model: Pixel Buds`
  - `address: 02:00:00:00:00:01`
  - `name: Pocket Buds`
  - a `note:` that names the values as synthetic, says the frames are the Task 4 vectors computed
    by an independent script, and says the buds speak first (call 2)

  The lines use the Task 4 vectors:

  ```
  0    in  <sw-info>
  1    out <sub runtime>
  2    out <sub settings>
  40   in  <runtime L72 R65 case 40>
  41   out <read 12 call 3>
  80   in  <gesture loop>
  81   out <read 13 call 2>
  120  in  <anc=2>
  121  out <read 15 call 5>
  160  in  <volume eq on>
  161  out <read 16 call 6>
  200  in  <eq [5,3,0,0,0]>
  201  out <read 18 call 7>
  240  in  <last saved [-1,0,4,2,0]>
  1000 in  <settings stream anc=3>
  1100 in  <runtime L71 R65, no case>
  ```
- [ ] **Step 2: Write failing tests.** Expected values come from the fixture inputs and calls 6
  to 13, never from our output:
  - `init_reads_every_setting_as_snapshot`: at 300 ms:
    - battery L72 (not charging), R65 (charging), case 40, each `Live`
    - firmware `"1.2.300"` `Snapshot`
    - noise control `Confirmed(Known(NoiseCancelling))` `Snapshot`
    - modes `[Off, Transparency, NoiseCancelling]`
    - Volume EQ `true`
    - EQ `[5,3,0,0,0]` with preset `BassBoost`
    - last saved `[-1,0,4,2,0]`
  - `pushes_are_live`: at 1000 ms, noise control `Known(Transparency)` `Live`.
  - `part_missing_from_a_push_is_not_reported`: at 1100 ms, L71 `Live`, R65 `Live`, case
    `Error(NotReported)` (call 8).
  - `nothing_is_sent_before_software_info`: no `out` frame precedes the first `in`.
  - `no_software_info_is_no_reply`: 5 s of silence makes every reading `Error(NoReply)`. A
    software info at 6 s then runs the chain.
  - `software_info_on_non_candidate_channel_is_ignored`.
  - `read_timeout_moves_on`: the gesture-loop read gets no reply. After 3 s, modes is
    `Error(NoReply)` and the ANC read is sent (call 3).
  - `no_runtime_info_still_reads`: battery `Error(NoReply)` after 3 s, and the chain runs.
  - `refused_last_saved_is_unsupported`: the FAILED_PRECONDITION vector gives `last_saved_eq`
    `Unsupported` with status 9 in the reason, and preset `BassBoost` (static match, call 13).
  - `adaptive_offered_by_gesture_loop_or_state`: the gesture loop with field 4 = 1, or an ANC
    state 4, adds `Adaptive` (`googleBudsDevice.js:258-266`, `:333-336`).
  - `last_saved_preset`: EQ `[1,1,1,1,1]` with last saved `[1,1,1,1,1]` → `LastSaved`.
  - `unknown_stream_gets_client_error`: the unknown-stream vector in, the client-error vector out.
  - `bad_crc_frame_changes_nothing`.
  - `refresh_rereads_the_five_settings`.
  - `disconnect_makes_values_stale`.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the port header.
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: Pixel Buds session init and reads`.

### Task 8: dc-api Pixel session: confirmed writes

**Files:**
- Create: `crates/dc-api/src/session/pixel/write.rs`, `crates/dc-api/src/session/pixel/tests/writes.rs`
- Test: session tests on recorded byte streams

**Interfaces:**
- Produces:
  - `pub(crate) fn request_for(setting: &PixelSetting, current: &PixelReadings) -> Result<(Request, SettingId, Expected), ApiError>`.
    It refuses, before any byte is sent:
    - `FeatureNotOnModel`: Adaptive not offered
    - `StateUnknown`: modes not read yet for Adaptive; last saved not `Live`/`Snapshot` for
      `LastSaved`
    - `InvalidValue`: the `Custom` preset
    - `WritePending`: a write already pending
  - The session matches `Setting` exhaustively and refuses every non-`Pixel` variant with
    `FeatureNotOnModel`.
- The flow is call 4, with call ids 101 and 102, then 103 and 104, and so on.
  `WRITE_RESPONSE_WAIT` and `READ_BACK_WAIT` are 3 s each (`googleBudsSocket.js:26-27`).

- [ ] **Step 1: Write failing tests.** Each starts from the Task 7 fixture state, uses the Task 4
  vectors and cites `googleBudsSocket.js:325-482`:
  - `noise_control_confirmed_by_read_back`: send `out write anc=1`, receive `in write reply ok`,
    send `out read-back 13`, receive `in read-back anc=1` → `Confirmed(Known(Off))`.
  - `old_value_in_read_back_is_not_confirmed`: the read-back is anc=2 → `NotConfirmed`, showing
    `NoiseCancelling`, with one write frame sent.
  - `server_error_is_not_confirmed_after_read_back`: after the SERVER_ERROR reply, the read-back
    is still sent (`:198-206`). Even an anc=1 read-back is `NotConfirmed`, and its
    `last_confirmed` is `Off`.
  - `no_write_reply_is_not_confirmed_and_not_resent`: 3 s of silence → `NotConfirmed`, with one
    write frame and no read-back.
  - `no_read_back_is_not_confirmed`.
  - `stream_push_while_pending_does_not_confirm`: a stream anc=1 between the write and the
    read-back reply updates `last_confirmed`. The outcome still waits for the read-back.
  - `eq_preset_writes_its_bands`: `EqPreset(Balanced)` sends the `out write eq balanced` vector
    and is confirmed by `in read-back eq balanced`. The preset then reads `Balanced`.
  - `volume_eq_off_vector`: `VolumeEq(false)` sends the `out write volume eq off` vector.
  - `last_saved_preset_writes_last_saved_bands`; `last_saved_unknown_is_refused`.
  - `adaptive_not_offered_is_refused`; `custom_preset_is_refused`;
    `second_write_while_pending_is_refused`.
  - `stale_reply_call_id_is_ignored` (`:373-376`).
  - `second_write_uses_call_ids_103_104`.
- [ ] **Step 2:** FAIL. **Step 3:** implement.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Pixel Buds writes confirmed by read-back`.

### Task 9: dc-protocol scrubber and the `dc record` tap

This task runs alongside Tasks 6 to 8. It needs Tasks 1 to 4.

**Files:**
- Create: `crates/dc-protocol/src/pixel/scrub.rs`
- Modify: `crates/dc-api/src/frames.rs`. Additive: `TapScrubber::Pixel(PixelScrubber)`, and one
  `open` arm `None if service == MAESTRO_UUID`. The UUID is unique to the family, so it decides;
  no listing map is needed, unlike Galaxy.
- Test: `pixel/scrub.rs` tests; `crates/dc-api/tests/frames.rs` (one new test)

**Interfaces:**
- Produces `pub struct PixelScrubber`, with `new(rules: ScrubRules)`,
  `push(&mut self, &[u8]) -> Scrubbed` and `finish(&mut self) -> Scrubbed`. It reuses Sony's
  `ScrubRules` and `Scrubbed`, and the `pub(crate)` `Hit`, `hits` and `placeholder`, as Galaxy
  does.
- Policy for each decoded frame. Masked frames are re-encoded with the same address, `03`, a new
  CRC and new escaping:
  - Software info: inside each string, every byte outside the version match becomes `*`. The
    lengths are kept, so firmware still decodes. Serial-looking strings never survive.
  - Runtime info: field 6 passes. Every other top-level field's bytes are zeroed, with lengths
    kept.
  - Setting replies, writes and the stream: the known setting fields pass. Any other field inside
    field 4 has its bytes zeroed.
  - An unknown method or service: the payload is zeroed, length kept.
  - On top of that, address and name pattern hits in the data are masked, as the Sony rules do.
  - Each masked frame counts once in `masked`.
  - Bytes outside frames, bad frames and a partial tail pass through unchanged and count in
    `unmasked`, as Sony and Galaxy do.

- [ ] **Step 1: Write failing tests:**
  - `software_info_keeps_only_versions`: a software info with strings `"1.2.300"` and
    `"SN-ABC123XYZ"` (fictional). The output holds `1.2.300`, no `ABC123XYZ`, and a valid CRC.
  - `unknown_runtime_fields_are_zeroed`: runtime info plus field 7 `"Pocket Buds"`. The name is
    gone, the battery is unchanged.
  - `address_in_both_orders_is_masked`: `02:00:00:00:00:07` forward and reversed inside an
    unknown-method payload.
  - `known_frames_pass_byte_for_byte`: every Task 7 fixture frame comes out unchanged, with
    `masked == 0`.
  - `escaped_bytes_survive_re_encoding`: a masked frame still decodes, `7d 5e` included.
  - `split_frame_is_masked_once_complete`, `bad_crc_frame_is_counted_unmasked`.
  - In `dc-api/tests/frames.rs`: `pixel_link_uses_the_pixel_scrubber`. A link opened on
    `MAESTRO_UUID` has its serial string masked in the recording.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the port header.
- [ ] **Step 4:** PASS (the Sony and Galaxy scrub tests pass unchanged); gates. Add the
  interface-request row for `PixelScrubber`.
- [ ] **Step 5:** Commit `dc-protocol, dc-api: scrub Pixel Buds frames in dc record`.

### Task 10: dc-cli Pixel settings and status

**Files:**
- Create: `crates/dc-cli/src/args_pixel.rs`, `crates/dc-cli/src/render_pixel.rs`
- Modify: `args.rs`, `main.rs`, `render.rs`, `select.rs` (see Shared files)
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <id> pixel <change>` is a **nested** subcommand: `Change::Pixel(PixelChange)` with
  `#[command(subcommand)]`. It is not flattened. Galaxy already flattens `noise-control` and
  `eq-preset`, and ten more brands are coming, so flattening would collide in clap. The changes:
  - `noise-control off|transparency|noise-cancelling|adaptive`
  - `volume-eq on|off`
  - `eq-preset default|bass-boost|bass-reducer|balanced|vocal-boost|clarity|last-saved`
  - `eq-bands <low-bass>,<bass>,<mid>,<treble>,<upper-treble>`: whole dB, -6..=6, with
    `allow_hyphen_values`. The band names come from `configureWindow.js:126-132`.
- Status labels, stable for `watch`:
  - `Noise control`, `Noise control modes`, `Volume EQ`
  - `Equalizer`, for example `Bass Boost (+5 +3 0 0 0 dB)`
  - `Last saved equalizer`
  - Battery and firmware keep their existing lines.
- Value copy:
  - `Noise cancelling`, `Transparency`, `Off`, `Adaptive`
  - Unknown values: `unrecognised value 0xNN`
  - Unsupported: the reason
  - Not confirmed: the existing `Not confirmed: still on <value>`, exit 3
- `select.rs` `pixel_settled`: every Pixel reading has this link's answer.
- No `dc` command here is sensitive, because there is nothing sensitive to port (see "Left out").

- [ ] **Step 1: Write failing tests:**
  - `pixel_status_shows_every_reading_with_freshness`, from the Task 7 fixture.
  - `set_pixel_noise_control_confirmed`.
  - `set_pixel_eq_bands_rejects_seven`: exits 2 (clap) before any connection.
  - `set_pixel_adaptive_not_offered_exits_1`.
  - `cli_command_tree_is_valid`: `Cli::command().debug_assert()`, which catches a subcommand
    name collision.
  - `sony_and_galaxy_status_output_unchanged`: the existing golden outputs, byte for byte.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Pixel Buds settings and status`.

### Task 11: dc-app lists Pixel Buds with battery and the CLI notice

There is no new screen. A Pixel snapshot already takes the Sony v2 path: `pixel` is `Some`,
`galaxy` is `None`, and `settings` is `CliOnly` (`view/device.rs` `settings_in_app` and
`settings_notice`). This task only proves that with a test.

**Files:**
- Create: `crates/dc-app/tests/pixel.rs`, and `crates/dc-app/tests/fixtures/pixel_buds_init_derived.txt`
  (a copy of the Task 7 fixture, as `sony_v2.rs` does)
- Test: as above

- [ ] **Step 1: Write the tests** (they may pass at once, because the path exists; they pin it):
  - `a_pixel_card_shows_battery_and_link`: Home shows "Google Pixel Buds", the left, right and
    case levels, and connected.
  - `a_pixel_device_page_shows_the_notice_and_no_controls`: the `NOTICE` copy of `sony_v2.rs`,
    and none of its `SETTINGS_UI` strings.
- [ ] **Step 2:** If a test fails because a view needs a Pixel arm, add the smallest arm and
  record the mock gap in `docs/m2-mock-gaps.md`. Otherwise there is no code change.
- [ ] **Step 3:** PASS; gates.
- [ ] **Step 4:** Commit `dc-app: Pixel Buds listed with battery and the CLI notice`.

### Task 12: docs

**Files:** `docs/brands.md`, `docs/devices.md`, `docs/upstream-sync.md`,
`docs/interface-requests.md` (rows already added per task; check them), `docs/m1-follow-ups.md`,
`docs/m2-mock-gaps.md` (the brand label "Google" has no mock copy), `CHANGELOG.md`.

- [ ] **Step 1:** Edit the docs:
  - `brands.md`: the Google Pixel Buds row becomes **Supported (Untested)**. Protocol source
    "BudsLink `googleBuds/` at `c7d169b`". Transport "RFCOMM (Maestro service UUID)". Models: "one
    entry, Pixel Buds, matched by the Maestro UUID; settings in `dc` only". Note in the Google
    Fast Pair row that Maestro devices go to Pixel.
  - `devices.md`:
    - One row: `| Earbuds | Google | Pixel Buds | 🟡 | — | — | | | not tested on hardware; settings in dc only |`.
    - A Pixel note block, holding the Task 13 checklist.
  - `upstream-sync.md`:
    - A brand-modules row for `googleBuds`: our files, upstream files, `c7d169b`.
    - One deviation row for each of calls 2, 3, 4 (only an equal read-back confirms, and no
      write queue), 5 (no clamp), 7, 8, 10, 11 and 13.
    - A probable upstream bug: the battery merge keeps a part that stops being reported
      (`googleBudsDevice.js:324`).
  - `m1-follow-ups.md`, a Pixel group:
    - per-model identification
    - the Add-flow name hint
    - app screens once mocked
    - the gesture-loop write
    - Windows and macOS transports
  - `CHANGELOG.md` `Unreleased`: "Google Pixel Buds (any device with the Maestro service): battery,
    firmware, noise control, Volume EQ and the five-band equalizer in `dc`; listed in the app.
    Untested on hardware."
- [ ] **Step 2:** Commit `docs: Google Pixel Buds support (Untested)`.

### Task 13: hardware check (owner)

The owner does this task, not an agent. It needs a Pixel Buds model, on Linux.

- [ ] **Step 1: Channel (call 2).**
  - Run `dc --trace-frames record <id> --out <scratch>/pixel.txt`.
  - Do the buds send the software info unprompted, and on which channel?
  - Which model is it, and does it advertise Maestro?
  - If nothing arrives, stop and file it.
- [ ] **Step 2: Init (call 3).**
  - Does runtime info arrive?
  - Which reads answer, and with what status? Note whether last saved EQ and the gesture loop
    are refused.
  - Is the case reported with the lid closed (call 8)?
- [ ] **Step 3: Writes (call 4).**
  - Run `dc set <id> pixel noise-control transparency`, then `eq-preset balanced`, then
    `volume-eq off`.
  - Does each write reply come with status OK, and does each read-back confirm?
  - Do the buds behave to match?
- [ ] **Step 4: Floats.** Is any EQ band a non-whole value after the phone app changes it (call 5)?
- [ ] **Step 5: Privacy.**
  - Grep the recording for the address (text and both byte orders), the device name and any
    serial-looking string.
  - Nothing is found, and `dc record` reports `unmasked 0`.
- [ ] **Step 6: Observed fixture.**
  - Commit the scrubbed recording as `crates/dc-api/tests/fixtures/pixel_<model>_observed.txt`,
    with `provenance: observed`, model, firmware, OS and date.
  - Add one replay test against it.
  - Mark the row ✅ (Linux) in `docs/devices.md`, with the real model name.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **`Brand::Google`:** one variant shared by the Pixel and Fast Pair plans, label "Google". Whichever branch merges second keeps the variant once.
2. **Models:** one generic "Pixel Buds" entry is enough until captures show per-model differences.
3. **Software info at connect:** the 5 s wait and "no reply" readings are accepted; step 1 of the hardware check settles it.
4. **CLI:** the nested `dc set <device> <brand> …` convention is approved for every brand ported after Galaxy.
5. **Hardware:** no owner device; Supported (Untested). Pixel (Maestro) wins over Fast Pair.
