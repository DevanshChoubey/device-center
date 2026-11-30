# Apple AirPods and Beats: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises all 30 AirPods and Beats models upstream lists. Over an L2CAP link
(Linux), it shows each model's battery (single, or left, right and case, with charging) and ear
detection. On the models that have them, it shows and sets these settings:
- noise control (off, transparency, adaptive, noise cancellation) and the adaptive level
- conversation awareness
- press speed and press-and-hold duration
- volume swipe and swipe length
- tone volume

Every value carries its freshness. A change counts as applied only when the device pushes the new
value back. The app lists the device with battery and link state and says its settings are not
in the app yet (use `dc`), as it does for Sony v2.

**Models covered (30, all recognised, all with a session):**
- AirPods 1st Gen, 2nd Gen, 3rd Gen
- AirPods 4th Gen, AirPods 4th Gen with ANC
- AirPods 5th Gen, AirPods 5th Gen with Wireless Charging Case
- AirPods Pro, Pro 2nd Gen, Pro 2nd Gen USB-C, Pro 3rd Gen
- AirPods Max, Max USB-C, Max2
- Beats Fit Pro, Flex, Solo 3, Solo 4, Solo Buds, Solo Pro
- Beats Studio 3, Studio Buds, Studio Buds Plus, Studio Pro, X
- Powerbeats 3, 4, Fit, Pro, Pro 2

Every model is Untested (rule E2). The owner has no AirPods or Beats hardware, so the hardware
task (Task 12) is for any contributor who has one.

**Architecture:** AirPods follow the Galaxy path, with their own module at each layer.
- `dc-transport` gains `LinkProfile::L2cap { psm }`:
  - BlueZ connects an L2CAP `SOCK_SEQPACKET` socket through `bluer`.
  - One `Link` chunk is exactly one L2CAP SDU (packet), in both directions.
  - A backend without L2CAP returns the new `TransportError::NotOnThisPlatform { reason }`.
- `dc-protocol::airpods` is pure. It holds the model table and matching, a per-packet AAP codec
  (AAP has no length field and no checksum: one SDU is one packet), and a `dc record` scrubber.
- `dc-api` gets an AirPods session (`session/airpods*`), `Kind::Airpods`,
  `SessionKind::Airpods`, the snapshot field `airpods: Option<AirpodsReadings>` and the variant
  `Setting::Airpods(AirpodsSetting)`. `settings` is `SettingsSupport::CliOnly`.
- `dc-cli` gets a nested `dc set <device> airpods <setting> <value>` subcommand and status lines,
  in new files.
- `dc-core` gets `Brand::Apple`.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new crate. One new feature on an existing dependency: `bluer`'s `l2cap` (bluer 0.17.4
`Cargo.toml` `[features] l2cap = []`, which adds no dependency).

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 (`airpods` is "AAP over L2CAP"; model tables as data; unknown messages kept)
- §5.3 (the L2CAP column: `bluer` L2CAP sockets on Linux, **Not available** on Windows)
- §5.4 (writes)
- §6 (unit, proptest and fuzz tests)
- §8 M6 (AirPods/Beats is the second family after Galaxy)
- §9.2 ("Models that need L2CAP ... are `Unsupported` on Windows, with that reason")

Rules: `docs/engineering-rules.md`, especially A1, A3, A5, A6, A8, A9 and section G.

Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/airpods/airpodsConfig.js` (packets and value sets)
- `src/lib/devices/airpods/airpodsSocket.js` (init, parsers, setters)
- `src/lib/devices/airpods/airpodsDevice.js` (matching, UUID, PSM, what the device class calls)
- `src/lib/devices/airpods/deviceConfigs/*.js` (30 files)
- `src/preferences/devices/airpods/configureWindow.js` (value ranges)
- `src/lib/devices/socketByProfile.js` (profile first, then the L2CAP fallback)
- `subprojects/budslink-bluetooth/budslink-bluetooth.c` (the L2CAP socket type)
- `src/lib/devices/deviceUtils.js` (`isValidByte`, :20-22)

Line numbers below are in `airpodsSocket.js` unless another file is named. Before writing protocol
code, clone the commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `brand-airpods` at `c9a8ba1` (= `main`). Work on branches cut from
`brand-airpods`, with PRs into `brand-airpods`.

**Parallel work:** ten other brand branches land in the same crates at the same time. AirPods code
lives in its own files. Shared files get additive edits only: a variant, an arm, a field, a `mod`
line or a table row. They are listed under **Shared files**. Two edits may conflict with other
brands:
- the `LinkProfile` and `TransportError` variants, if another brand also adds L2CAP (spec §9.2
  names "some Bose");
- the `Brand` variant.

Task 1 lands alone and early so other branches can rebase onto it.

**Execution order and dependencies:**

| Task | Depends on | Can run in parallel with |
| --- | --- | --- |
| 1 Transport: L2CAP | none | 2, 3 |
| 2 Model table and matching | none | 1, 3 |
| 3 Packet codec | 2 (caps for validation) | 1 |
| 4 Scrubber and tap | 1, 3 | 5 |
| 5 dc-api wiring and snapshot | 1, 2, 3 | 4 |
| 6 Session init and reads | 5 | 4, 8 |
| 7 Session writes | 6 | 8 |
| 8 Off-platform `Unsupported` | 1, 5 | 6, 7 |
| 9 CLI | 7 | 10 |
| 10 App listing | 6 | 9 |
| 11 Docs | 9, 10 | none |
| 12 Hardware check (contributor) | 11 | none |

## Shared files

Every file outside the new AirPods files that this plan touches, with the edit:

- `Cargo.toml`: none.
- `crates/dc-transport/Cargo.toml`: add `"l2cap"` to bluer's features (Task 1).
- `crates/dc-transport/src/link.rs`: the variant `LinkProfile::L2cap { psm: u16 }`, the variant
  `TransportError::NotOnThisPlatform { reason: &'static str }`, and the constant
  `L2CAP_NOT_ON_WINDOWS` (Task 1).
- `crates/dc-transport/src/bluez.rs`: the irrefutable `let LinkProfile::Rfcomm { service } =
  profile;` at :559 becomes a `match`, with an L2CAP arm that calls the new `bluez_l2cap.rs`
  (Task 1).
- `crates/dc-transport/src/recorded.rs`: the `let` at :149 becomes a `match` that accepts both
  profiles (Task 1).
- `crates/dc-transport/src/fake_radio.rs`: none (`_profile` is ignored at :283).
- `crates/dc-transport/src/lib.rs`: one `mod bluez_l2cap;` line, behind `cfg(target_os = "linux")`
  (Task 1).
- `crates/dc-core/src/device.rs`: `Brand::Apple` (Task 5).
- `crates/dc-protocol/src/lib.rs`: `pub mod airpods;` (Task 2).
- `crates/dc-api/src/frames.rs`: the `let` at :347 becomes a `match`, and `TapScrubber` gains
  an `Airpods` variant with two arms (Tasks 1 and 4).
- `crates/dc-api/src/manager.rs` (Tasks 5 and 8):
  - `Kind::Airpods(&'static AirpodsModel)`, and `Kind::of` tries `match_airpods` after Galaxy
  - one arm each in `unreadable`, `snapshot`, `protocol_header` (:549-551), `session_of`
    (:673-679) and the upsert at :906-936
  - `error_kind` (:264) and the `is_adapter` match (:819), one arm each for the new
    `TransportError` variant
- `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Airpods { model }`, one arm each in
  `profile`, `run` and `unreadable`, and one arm in `open_failed` (:262) (Tasks 5 and 8).
- `crates/dc-api/src/snapshot.rs`: the field `airpods: Option<AirpodsReadings>` (`None` in
  `not_connected`), the variant `Setting::Airpods(AirpodsSetting)`, re-exports, and one `if let`
  in `make_stale` (Task 5).
- `crates/dc-api/src/pairing.rs`: one arm in `recognise` (:893-915) (Task 5).
- `crates/dc-api/src/session/mod.rs`: `pub(crate) mod airpods;` (Task 6).
- `crates/dc-api/src/session/sony_v1/write.rs`: one arm each at :49 and :210 (Task 5).
- `crates/dc-api/src/session/galaxy/write.rs`: one arm in the refusal list at :378 (Task 5).
- `crates/dc-api/src/testing.rs`: the `model` header resolves an AirPods model name (Task 5).
- `crates/dc-api/src/lib.rs`: one `mod airpods_snapshot;` line and re-exports (Task 5).
- `crates/dc-cli/src/args.rs`: one variant `Change::Airpods { #[command(subcommand)] change:
  AirpodsChange }` (Task 9).
- `crates/dc-cli/src/main.rs`: one arm in `setting()` (:303) and one arm in the not-confirmed
  match (:366) (Tasks 5 and 9).
- `crates/dc-cli/src/render.rs`: one branch where `snapshot.galaxy` is tested (:255, :336, :405)
  (Task 9).
- `crates/dc-cli/src/select.rs`: `airpods_settled`, one call (:90) (Task 9).
- `crates/dc-cli/src/pair.rs`: one arm in the brand label (:184) (Task 5).
- `crates/dc-app/src/view/device.rs`: one arm in `brand_label` (:649) (Task 5).
- `crates/dc-app/src/view/add.rs`: one arm each in `art` (:121) and `tone` (:136) (Task 5).
- `crates/dc-app/src/view/galaxy/page.rs`: one `Setting::Airpods(_)` arm in `refusal_for` (:310)
  (Task 5).
- `fuzz/Cargo.toml`: one `[[bin]]` (Task 3).
- `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/interface-requests.md`,
  `docs/m1-follow-ups.md` and `CHANGELOG.md`: rows and one "Unreleased" entry (Tasks 1-5, 11).

Task 5 Step 1 re-checks this list by grep, not from memory:
`rg -n "LinkProfile::|TransportError::|Brand::|Setting::Galaxy|Kind::Galaxy|SessionKind::Galaxy" crates`.

## Interface requests

Each row is filed in `docs/interface-requests.md` by the task that makes it (rule C8):

1. **dc-transport** (Task 1):
   - `LinkProfile::L2cap { psm: u16 }`. Each `Link` chunk is exactly one L2CAP SDU, in and out.
   - `TransportError::NotOnThisPlatform { reason: &'static str }`.
   - `pub const L2CAP_NOT_ON_WINDOWS: &str = "L2CAP not available on Windows"` (spec §5.3 and
     §9.2 wording).
   - The BlueZ backend implements L2CAP. No Windows or macOS backend exists yet (`start.rs`
     :64-70): when M3 writes them, Windows answers every `L2cap` open with
     `NotOnThisPlatform { reason: L2CAP_NOT_ON_WINDOWS }`, and macOS uses
     `openL2CAPChannelAsync` (spec §5.3).
2. **dc-core** (Task 5): `Brand::Apple`.
3. **dc-protocol** (Tasks 2-4): the new public module `dc-protocol::airpods` (`models`, `packet`,
   `scrub`).
4. **dc-api** (Task 5):
   - `DeviceSnapshot::airpods: Option<AirpodsReadings>`
   - `Setting::Airpods(AirpodsSetting)`
   - the public types `AirpodsReadings`, `AirpodsSetting` and `EarPair`, plus re-exports of the
     protocol value types (`AncMode`, `EarState`, `PressSpeed`, `PressDuration`, `SwipeLength`)
   - the fixture `model` header accepts an AirPods model name

## Not in this plan

Each item goes into `docs/m1-follow-ups.md` (Task 11):
- **Press-and-hold cycle (`0x1A`) and "turn off listening modes" (`0x34`).** Upstream writes
  them (:344-361) but never reads them: its UI says "Settings don't reflect current state"
  (configureWindow.js:241). With no read, a write can never be confirmed (A5), so neither is
  offered (call 7). No encoder is written.
- **Upstream's automatic `0x34` write at connect** (airpodsDevice.js:342-343). We never change a
  device the user did not ask to change.
- **Host-side media actions.** Pause or play on ear removal (airpodsDevice.js:455-480) and
  lowering the host volume during conversation awareness (:482-485, `0x4B` data) act on the
  computer's media players, not on the device. The `0x4B` packet is decoded and ignored.
- **Firmware, serial numbers and the device's own name.** Upstream reads none of them. Firmware
  is `Unsupported { reason: "AirPods firmware is not read yet" }`.
- **Find / ring.** Upstream has no AirPods ring command. Nothing to port.
- **Name-based pairing hints** (`likely_model_by_name`). Add device shows an AirPods in pairing
  mode as "Not recognised", as for any unhinted device. It is recognised once paired, by
  modalias.
- **The BlueZ `Profile1` path on the AirPods UUID** (socketByProfile.js:38-47). We connect the
  PSM directly (call 2).
- **Windows and macOS transports** (M3). App screens (mock first).

## Calls made in this plan (owner to check)

1. **One SDU is one packet; the codec is per packet.**
   - AAP packets carry no length and no checksum.
   - Upstream opens `SOCK_SEQPACKET` (budslink-bluetooth.c:80-81). It treats each read as one
     packet: `processData(array)` per `read_bytes_async` (socketByProfile.js:132-149).
   - So `LinkProfile::L2cap` promises that one `Link` chunk is one SDU, and
     `airpods::packet::decode(&[u8])` decodes one packet. This replaces spec §5.2's stateful
     `Decoder::push`, which exists for byte streams.
   - Checked in the current code:
     - `LinkTap::wrap` forwards chunks one to one (`frames.rs:462-492`).
     - The recorded transport delivers one fixture line per chunk and compares each written chunk
       with one `out` line (`recorded.rs:1-12`).
     - BlueZ RFCOMM `supervise`/`read_loop` (`bluez.rs:416-456`) is stream code and is not
       reused. L2CAP gets its own loop, which reads into a buffer of the socket's receive MTU.
2. **We connect L2CAP PSM 4097 (`0x1001`) directly.**
   - Upstream first asks its profile manager for an fd on the AirPods UUID
     `74ec2172-0bad-4d01-8f77-997b2be0722a`. Only if that fails does it connect PSM 4097
     (airpodsDevice.js:21, :111-121; socketByProfile.js:38-73).
   - Our BlueZ `Profile1` path is RFCOMM-shaped (`bluez.rs` `prepare` and `connect_and_accept`).
     A direct `bluer::l2cap::SeqPacket::connect` (bluer 0.17.4 `src/l2cap.rs:841`) is the
     minimal path.
   - Recorded as a deviation. Task 12 checks it while the phone is also connected.
3. **Off-platform reason.**
   - `TransportError::NotOnThisPlatform { reason }` from `open` ends the supervisor with no retry.
   - Every AirPods reading becomes `Unsupported { reason }`; the link stays as the OS reports it.
   - It is tested on Linux with a stub transport, because no Windows backend exists yet.
4. **Model matching (airpodsDevice.js:22-45):**
   - The AirPods UUID must be advertised. Otherwise it is not AirPods.
   - No modalias, or an empty one, gives `NeedsModalias` (upstream's `'pending'`).
   - Otherwise the modalias must match `v004Cp([0-9A-Fa-f]{4})d`. The product id, upper-cased,
     is looked up as the config `key`.
   - A missing match, or an id not in the table, is not recognised. Name and other UUIDs are
     never used.
5. **The parser index for five settings differs from the setter index** (probable upstream bug,
   followed as is, with a guard).
   - Every setter writes `04 00 04 00 09 00 <id> <value> 00 00 00`, value at index 7
     (:326-410; airpodsConfig.js:128-234).
   - The ANC, adaptive-level and conversation-awareness parsers read index 7 (:205, :218, :231).
   - The parsers for press speed `0x17`, press-and-hold duration `0x18`, tone volume `0x1F`,
     swipe length `0x23` and swipe mode `0x25` read index 9 of the same 11-byte packet
     (:280-313).
   - `c7d169b` cannot settle which is right. Following the Sony v2 call 3 precedent, we decode
     those five at index 9, as upstream does.
   - **Guard (a deviation):** for those five ids, a packet whose bytes 7, 8 or 10 are not zero is
     `PacketError::UnexpectedLayout { id }`, never a value.
   - **Why:** if the device really uses index 7, reading index 9 would show "Default" or 0 as
     current whatever the setting is (A1). With the guard:
     - an all-zero value (Default) reads correctly in either layout;
     - a nonzero value in the setter layout becomes `Error(InvalidValue)`, never a wrong value;
     - a write is confirmed through the same decoder, so a wrong index gives `NotConfirmed`,
       never a false `Confirmed`.
   - The reading's error copy is "this setting was reported in a layout device-center does not
     read yet".
   - Task 12 step 1 settles it. Settling it from another project (librepods, MagicPodsCore, both
     credited in airpodsSocket.js:17-22) needs the owner's G6 agreement, so it is an open question.
6. **Swipe mode `0x25` uses the swipe-mode parser.** Upstream's dispatch calls
   `_parsePressSpeed` for `0x25` (:142-146), and `_parseVolSwipeMode` (:289-295) is never
   called. We decode `0x25` with `_parseVolSwipeMode` (index 9, ON `01`, OFF `02`;
   airpodsConfig.js:123-126). Recorded as a deviation and reported upstream.
7. **Settings with no upstream read are not offered.**
   - Upstream never reads the press-and-hold cycle (`0x1A`) or "turn off listening modes"
     (`0x34`). As Galaxy call 8 did, a setting that cannot be confirmed is not written.
   - On the five `enableTurnOffListeningMode` models (AirPods 5th Gen, 5th Gen Wireless Case,
     Pro 2nd Gen, Pro 2nd Gen USB-C, Pro 3rd Gen), upstream offers "Off" only while its own
     `listening-mode` preference is on, and writes `0x34` at connect to make it so
     (airpodsDevice.js:147-148, :342-343).
   - We offer Off on every ANC model and never write `0x34`. On those five models Off takes
     effect only if the device's own "turn off listening modes" setting is on (set from an Apple
     device). Otherwise no echo comes, and the write ends `NotConfirmed` with the last confirmed
     mode.
   - `dc set ... airpods noise-control --help` says so. Task 12 checks it.
8. **Setup frames are not user writes** (as Galaxy call 6).
   - Init follows `postConnectInitialization` (:54-73):
     1. `HANDSHAKE` (airpodsConfig.js:133-136).
     2. `SET_SPECIFIC_FEATURES` (:138-140), only on `awarenessSupported` models.
     3. 250 ms later (`INIT_GAP_MS`, :63-69), `REQUEST_NOTIFICATIONS` (:142-144).
   - The acks (`HANDSHAKE_ACK`, `FEATURES_ACK`) are logged and change no reading. Init does not
     wait for them, as upstream does not.
   - **In-ear re-send of `SET_SPECIFIC_FEATURES`** (:251-261): sent once more when both buds go
     from not-in-ear to at least one in ear, only on awareness models and only after a
     `FEATURES_ACK`.
     - Upstream's condition has a slip: `bud2Raw !== IN_EAR` (:255) should be `===`. We use `===`
       (deviation).
   - Upstream's optimistic `updateAwarenessMode` after a write (:341) is not ported (A5).
9. **Ear detection names no side.**
   - Upstream reads bud 1 at [6] and bud 2 at [7] (:243-269) and never maps them to left or right.
   - `EarPair { bud1, bud2 }` keeps that naming. The CLI prints "bud 1" and "bud 2", never "left"
     or "right" (A2).
   - `EarState { InEar, OutOfEar, InCase, Unknown(u8) }`, codes 0/1/2 (airpodsConfig.js:80-84).
     Upstream drops the whole packet on an unknown byte. We keep `Unknown(raw)` (A9).
10. **Integers only (A8).**
    - Tone volume is shown and set as the wire value, 15 to 100. Upstream maps it to a 0-100
      slider with float maths (:285, :364). The parser's accepted range is kept (:282).
    - The adaptive level is the wire value, 0 to 100. Upstream's slider shows 100 minus it as
      "Ambient Level" (airpodsDevice.js:426-431); our CLI help says so.
    - Upstream's range check is a no-op: `< 0 && > 100` (:220). We reject values over 100
      (`InvalidValue`), a deviation.
11. **Exact lengths (A8).**
    - Control packets (`04 00 04 00 09 00 ...`) must be exactly 11 bytes, as upstream's
      `length === 11` checks (:103-157).
    - A battery packet must be exactly 7 + 5 × count bytes, with count 1 to 3 (:161-164).
      Upstream checks only `> 11` (:90). Recorded as a deviation; Task 12 checks real lengths.
    - Ear detection needs at least 8 bytes. Upstream reads [6] and [7] after a prefix check
      (:97, :243). Longer packets are accepted, and the trailing bytes ignored.
    - `0x4B` data is exactly 10 bytes (:124).
    - The acks match by prefix, as upstream (:79-88).
12. **Battery values (:161-202).**
    - Level `0xFF` is `Error(NotReported)` for that part. Upstream shows it as 0 and
      "disconnected".
    - A level over 100 is `Error(InvalidValue)`. Upstream clamps to 100.
    - Charging is `Some(status & 0x01 != 0)` (airpodsConfig.js:74-78).
    - Type `0x01` is `Part::Single`, `0x04` left, `0x02` right and `0x08` case
      (airpodsConfig.js:67-72).
    - A type the model's parts do not list is ignored and logged by type only. Upstream maps
      single and left to the same slot, so a left report on a headphone would show as its battery.
    - A type repeated in one packet, or a count outside 1 to 3, rejects the packet.
13. **Every reading is a push; there is no GET.**
    - All values are `Live`. After `REQUEST_NOTIFICATIONS`, the session waits
      `REPORT_WAIT = 5 s` (ours; upstream has no timeout).
    - Then:
      - with no packet at all from the device, every reading the model has is `Error(NoReply)`;
      - with some packets, a reading the model has that was not pushed is `Error(NotReported)`.
    - A later push still updates it (`Live`).
    - So the CLI's settled check ends within 5 s.
    - `SessionCommand::Refresh` sends `REQUEST_NOTIFICATIONS` once (a read request, not a write).
      Task 12 checks whether the device re-sends its state.
14. **How a write is confirmed.**
    - The setter packet is sent once, and the reading becomes `Pending`.
    - It is `Confirmed` when a control push with the same id decodes to the requested value
      within `CONFIRM_WAIT = 5 s` (ours: upstream has no confirmation at all).
    - A push with another value, an `UnexpectedLayout` push for that id, or no push gives
      `NotConfirmed` with the last confirmed value. It is never re-sent. One write is pending at
      a time.
15. **`Brand::Apple`, labelled "Apple".**
    - Beats is an Apple brand on the same protocol, and `Brand` is "the maker's protocol family"
      (`dc-core/src/device.rs:25`).
    - Model names keep their upstream comment names ("Beats Fit Pro"), so the app's model label
      reads "Apple Beats Fit Pro".
    - `DeviceClass` is `Headphones` for `budsIcon: 'headphone1'` and `Earbuds` otherwise
      (deviceConfigs/*.js).
16. **CLI names are nested.** `GalaxyChange` is flattened into `Change` and owns `noise-control`
    (`args.rs:141`, `args_galaxy.rs:20`). AirPods settings live under
    `dc set <device> airpods <setting>`, so no name can collide with Galaxy, Sony or another brand.

## Global Constraints

- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public
  item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- No new crates. `dc-transport` may enable bluer's `l2cap` feature. No `unsafe`.
- Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()`, never an
  address or a name. No raw packets in logs unless `--trace-frames`.
- Every expected value in a test carries a provenance comment:
  - `// derived-upstream: <file>:<lines or function>, c7d169b` (packets in this plan are
    byte-for-byte from `airpodsConfig.js` constants or the setters' concatenation, so no hand
    computation is needed);
  - `// derived-doc: <url>, <date>`;
  - or `// observed: …`.

  Never our own output. Device-to-host values in fixtures are fictional inputs, built per the
  upstream parser, and each fixture header says so.
- Test addresses `02:00:00:xx:xx:xx`; test names fictional ("Pocket Pods", "Desk Cans").
- A write counts as applied only on device confirmation (call 14). It is never re-sent, and never
  built from a stale or unknown value.
- Ported files start with a header naming the upstream file(s) and `c7d169b` and keeping the
  copyright line (`// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.`).
  Deviations go in `docs/upstream-sync.md`.
- Public interface changes get their `docs/interface-requests.md` row in the task that makes them.
- Gates before every commit: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`. Locally run the targeted crate's
  checks; the full gates run on GitHub Actions per PR.
- New behaviour starts with a failing test. Never delete, ignore or loosen a test.
- Commits signed off (`git commit -s`) as DevanshChoubey, with no co-author trailer.

## Review Focus

1. **The five index-9 settings (call 5).** A setter-layout echo (`... 17 01 00 00 00`) must never
   read as "Default" and never confirm a write. Owner: Task 3
   `index9_settings_reject_setter_layout`, Task 7 `setter_layout_echo_is_not_confirmed`.
2. **A packet boundary is never merged or split** (call 1). Two pushes in two SDUs decode as two
   messages. Owner: Task 1 `l2cap_replay_keeps_chunk_boundaries`, Task 6
   `back_to_back_pushes_are_two_packets`.
3. **A recording holding unknown opcodes** (for example a metadata packet with a name and serial)
   is masked to opcode and length only, and the address in either byte order does not survive.
   Owner: Task 4 `unknown_opcode_bodies_are_zeroed`, `address_in_both_orders_is_masked`.
4. **No write upstream cannot confirm.** No `0x1A` or `0x34` packet is ever sent, at init or on
   request. Owner: Task 3 `no_cycle_or_listening_mode_request_exists`, Task 6
   `init_sends_only_setup_frames`.
5. **A model without a feature.** For example AirPods Pro 2nd Gen has no volume swipe, and
   AirPods Max has no conversation awareness. That reading is `Unsupported`, never `NotReported`,
   and `set` is refused before any byte is sent. Owner: Task 6 `missing_feature_is_unsupported`,
   Task 7 `feature_not_on_model_is_refused`.
6. **A drop mid-write** leaves the reading `NotConfirmed` and stale, never `Confirmed`. Owner:
   Task 7 `drop_while_pending_is_not_confirmed`.

---

### Task 1: Transport: L2CAP links (no AirPods content)

This is the one change to shared transport code. It depends on no other task. Land it alone, and
tell the other brand branches.

**Files:**
- Modify: `crates/dc-transport/Cargo.toml` (bluer features `["bluetoothd", "rfcomm", "l2cap"]`)
- Modify: `crates/dc-transport/src/link.rs` (the variants and constant below)
- Create: `crates/dc-transport/src/bluez_l2cap.rs`
- Modify: `crates/dc-transport/src/bluez.rs:559` (`match profile`), `src/lib.rs` (one `mod` line)
- Modify: `crates/dc-transport/src/recorded.rs:149` (`match profile`, both arms open the replay)
- Modify: `crates/dc-api/src/frames.rs:347`: `match profile`. `L2cap` uses
  `Scrubber::unframed(rules)` until Task 4 replaces it, so nothing is recorded unmasked in between.
- Modify: `crates/dc-api/src/manager.rs:264`, `:819`, `crates/dc-api/src/manager/supervisor.rs:262`.
  These are arms for `NotOnThisPlatform`. In this task they log and end the supervisor with no
  retry (`Exit::Gone`). Task 8 adds the readings.
- Test: `link.rs` tests, `recorded.rs` tests, `bluez_l2cap.rs` unit tests (pure parts only)

**Interfaces:**
- Produces:
  - `LinkProfile::L2cap { psm: u16 }`, documented: "a classic L2CAP connection-oriented channel
    on this PSM, in sequential-packet mode: each `Link` chunk is exactly one SDU in each
    direction".
  - `TransportError::NotOnThisPlatform { reason: &'static str }`, with the error text being the
    reason.
  - `pub const L2CAP_NOT_ON_WINDOWS: &str = "L2CAP not available on Windows";`.
  - In `bluez_l2cap.rs`:
    - `pub(crate) async fn open_l2cap(addr: BtAddr, psm: u16, deadline: Instant, runtime: &Handle) -> Result<Link, TransportError>`
      connects `bluer::l2cap::SeqPacket::connect(SocketAddr::new(Address(addr.0), AddressType::BrEdr, psm))`
      (bluer 0.17.4 `src/l2cap.rs:83`, `:841`) within `OPEN_TIMEOUT`.
    - It spawns `supervise_l2cap`:
      - one task loops `recv` into a buffer of `recv_mtu()` bytes (`:893`, capped at 4096) and
        sends one chunk per SDU;
      - the other `send`s one SDU per chunk (`:855`);
      - a short send is `Os("short L2CAP send")` and closes the link.
    - Error mapping reuses `map_bluer_error`: refused or host down → `NotConnected`, busy →
      `ProfileBusy`, timeout → `Timeout`.
  - BlueZ `open` dispatches `Rfcomm` to the existing path and `L2cap` to `open_l2cap`.

- [ ] **Step 1: Write failing tests:**
  - `l2cap_profile_debug_and_eq` (link.rs): `LinkProfile::L2cap { psm: 0x1001 }` differs from any
    `Rfcomm`.
  - `not_on_this_platform_says_the_reason`: `NotOnThisPlatform { reason: L2CAP_NOT_ON_WINDOWS }`
    displays as `L2CAP not available on Windows` (`// derived-doc: spec §5.3 and §9.2`).
  - `l2cap_replay_keeps_chunk_boundaries` (recorded.rs): a fixture with `in 04 00 04 00 06 00 00 01`
    then `in 04 00 04 00 09 00 0d 03 00 00 00` at the same millisecond, opened with
    `LinkProfile::L2cap { psm: 0x1001 }`, yields exactly two chunks equal to those lines.
  - `l2cap_replay_compares_each_write`: an `out` line is matched against exactly one written chunk;
    two chunks that concatenate to it are a mismatch.
  - `bluez_l2cap.rs`: `recv_buffer_len` is `min(mtu, 4096)`, and at least 48 (the L2CAP minimum
    MTU, `// derived-doc: Bluetooth Core Specification v5.4 Vol 3 Part A §5.1, 2026-11-30`).
- [ ] **Step 2:** `cargo nextest run -p dc-transport` → FAIL.
- [ ] **Step 3:** Implement. Exhaustive matches only. `cargo check --target x86_64-pc-windows-msvc`
  and `--target aarch64-apple-darwin` still pass (the BlueZ files are Linux-only).
- [ ] **Step 4:** PASS; gates. Add interface-requests row 1. Add a `docs/upstream-sync.md`
  deviation row for call 2 (direct PSM connect, no `Profile1` on the AirPods UUID).
- [ ] **Step 5:** Commit `dc-transport: L2CAP sequential-packet links on BlueZ`.

### Task 2: AirPods model table, caps and matching

**Files:**
- Create: `crates/dc-protocol/src/airpods/mod.rs`, `crates/dc-protocol/src/airpods/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (one line: `pub mod airpods;`)
- Test: `models.rs` tests

**Interfaces:**
- Produces, in `airpods::models`:
  - `pub const AIRPODS_UUID: Uuid128` = `74ec2172-0bad-4d01-8f77-997b2be0722a`
    (airpodsDevice.js:21).
  - `pub const AAP_PSM: u16 = 0x1001`, which is 4097 (airpodsDevice.js:112).
  - `pub struct AirpodsCaps`, one `bool` per upstream flag, each documented with its upstream
    name:
    - `anc` (`ancSupported`), `adaptive` (`adaptiveSupported`), `awareness`
      (`awarenessSupported`)
    - `tone_volume` (`toneVolumeSupported`), `press_speed_duration`
      (`pressSpeedDurationSupported`), `volume_swipe` (`volumeSwipeSupported`)
    - `long_press_cycle` (`longPressCycleSupported`), `turn_off_listening_mode`
      (`enableTurnOffListeningMode`)
    - A missing flag is `false` (airpodsSocket.js:35-41, `?? false`).
    - `long_press_cycle` and `turn_off_listening_mode` are kept as data only (call 7). No code
      path writes them.
  - `pub struct AirpodsModel { pub key: u16, pub name: &'static str, pub class: DeviceClass, pub parts: &'static [Part], pub caps: AirpodsCaps }`.
    - `parts` is `[Single]` for `batteryType: 1`, and `[Left, Right, Case]` for `batteryType: 3`
      (airpodsDevice.js:103, :129-136).
  - `pub static AIRPODS_MODELS: [AirpodsModel; 30]`, in `AirpodsModelList` order
    (airpodsConfig.js:33-64).
  - `pub enum AirpodsMatch { Model(&'static AirpodsModel), NeedsModalias, NotAirpods }`.
  - `pub fn match_airpods(facts: &DeviceFacts<'_>) -> AirpodsMatch` (call 4).
  - `pub fn product_id(modalias: &str) -> Option<u16>` (the regex, by hand: find `v004Cp`, take
    four hex digits, then require `d`).

- [ ] **Step 1: Write failing tests**, each with a provenance comment:
  - `every_model_matches_upstream`: a 30-row table. Each row cites its
    `deviceConfigs/<File>.js` and gives key, name (the comment on line 3), class, parts and all
    eight caps. Spot rows:
    - `AirPodsPro2ndGen.js`: `0x2014`, "AirPods Pro 2nd Gen", Earbuds, L/R/case. anc, adaptive,
      awareness, tone, press, cycle and turn-off are all on; volume swipe is off.
    - `AirPodsMax.js`: `0x200A`, Headphones, `[Single]`. anc, tone, press and cycle on; adaptive,
      awareness and swipe off.
    - `BeatsFlex.js`: `0x2010`, Earbuds, `[Single]`, every flag off.
    - `AirPods5thGenWirelessCase.js`: `0x2030`, every flag on.
  - `keys_are_unique` and `table_order_is_upstream_order`.
  - `modalias_picks_the_model`: `bluetooth:v004Cp2014d0B21` → Pro 2nd Gen;
    `bluetooth:v004Cp200ad0100` → Max (lower-case hex is accepted, `[0-9A-Fa-f]` then
    `toUpperCase`, airpodsDevice.js:35-40).
  - `apple_id_not_in_table_is_not_airpods`: `bluetooth:v004Cp2001d0100` → `NotAirpods`.
  - `other_vendor_is_not_airpods`: `bluetooth:v054Cp2014d0100` with the AirPods UUID →
    `NotAirpods`.
  - `no_uuid_is_not_airpods`: a correct modalias without `AIRPODS_UUID` → `NotAirpods`.
  - `uuid_without_modalias_needs_modalias`: `None` and `Some("")` → `NeedsModalias`.
  - `name_is_never_used`: "AirPods Pro" with no UUID → `NotAirpods`.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol airpods` → FAIL.
- [ ] **Step 3:** Implement, with the header naming `airpodsDevice.js`, `airpodsConfig.js`,
  `deviceConfigs/*.js` and `c7d169b`.
- [ ] **Step 4:** PASS; gates. Add interface-requests row 3 (models).
- [ ] **Step 5:** Commit `dc-protocol: AirPods and Beats model table and matching`.

### Task 3: AAP packet codec

**Files:**
- Create: `crates/dc-protocol/src/airpods/packet.rs`, `crates/dc-protocol/src/airpods/packet/tests.rs`
- Create: `fuzz/fuzz_targets/airpods_packet.rs` (+ a `[[bin]]` entry in `fuzz/Cargo.toml`)
- Test: `packet/tests.rs`, proptests

**Interfaces:**
- Value types (all `Copy`, `Eq`; airpodsConfig.js:67-126):
  - `AncMode { Off, Anc, Transparency, Adaptive, Unknown(u8) }`, wire 1/2/3/4.
  - `EarState { InEar, OutOfEar, InCase, Unknown(u8) }`, wire 0/1/2.
  - `PressSpeed { Default, Slower, Slowest, Unknown(u8) }`, wire 0/1/2.
  - `PressDuration { Default, Shorter, Shortest, Unknown(u8) }`, wire 0/1/2.
  - `SwipeLength { Default, Longer, Longest, Unknown(u8) }`, wire 0/1/2.
  - `ChargeStatus` is not a type: battery entries give `charging: bool`.
- `pub struct BatteryEntry { pub part: BatteryPart, pub level: Level, pub charging: bool }`:
  - `BatteryPart { Single, Left, Right, Case, Unknown(u8) }`;
  - `Level { Percent(u8), NotReported, OutOfRange(u8) }` (call 12).
- `pub enum Message`:
  - `HandshakeAck` (prefix `01 00 04 00`), `FeaturesAck` (prefix `04 00 04 00 2b 00`)
  - `Battery(Vec<BatteryEntry>)` (opcode `0x0004`)
  - `Ear { bud1: EarState, bud2: EarState }` (opcode `0x0006`)
  - `Anc(AncMode)` (control id `0x0D`, index 7)
  - `AdaptiveLevel(u8)` (`0x2E`, index 7, 0..=100)
  - `Awareness(bool)` (`0x28`, index 7: `01` on, `02` off). Other bytes are
    `PacketError::InvalidValue`.
  - `PressSpeed(PressSpeed)` (`0x17`), `PressDuration(PressDuration)` (`0x18`),
    `ToneVolume(u8)` (`0x1F`, 15..=100), `SwipeLength(SwipeLength)` (`0x23`),
    `VolumeSwipe(bool)` (`0x25`; `01` on, `02` off; call 6). All at index 9, with the call 5
    guard.
  - `ConversationLevel(u8)` (opcode `0x004B`, exactly 10 bytes, byte 9; :271-278). The session
    ignores it.
  - `Control { id: u8, data: [u8; 4] }`: any other 11-byte control packet, such as `0x1A` or
    `0x34` pushes. Logged by id, ignored.
  - `Unknown { opcode: u16, len: usize }`.
- `pub enum PacketError { TooShort { len }, BadLength { opcode: u16, len: usize }, BatteryCount(u8), DuplicatePart(u8), UnexpectedLayout { id: u8 }, InvalidValue { id: u8, raw: u8 } }`.
- `pub fn decode(packet: &[u8]) -> Result<Message, PacketError>`. Header `04 00 04 00`, opcode as
  little-endian u16 at [4..6]. It never panics. Upstream's per-model gates (:103-157) are applied
  in the session from the caps, not here.
- `pub enum Request`, with `fn packet(&self) -> Vec<u8>`:
  - `Handshake`, `SetSpecificFeatures`, `RequestNotifications` (the constants)
  - `SetAnc(AncMode)`, `SetAdaptiveLevel(u8)`, `SetAwareness(bool)`
  - `SetPressSpeed(PressSpeed)`, `SetPressDuration(PressDuration)`
  - `SetVolumeSwipe(bool)`, `SetSwipeLength(SwipeLength)`, `SetToneVolume(u8)`
- `pub fn request_for(model: &AirpodsModel, request: Request) -> Result<Vec<u8>, RequestError>`:
  - `NotOnModel { what }` when the caps lack the feature:
    - `SetAnc`: `anc`; `Adaptive` and `SetAdaptiveLevel` also need `adaptive`
      (airpodsDevice.js:157)
    - `SetAwareness`: `awareness`
    - press: `press_speed_duration`; swipe: `volume_swipe`; tone: `tone_volume`
  - `OutOfRange`: adaptive level over 100, or tone volume outside 15..=100 (:282).
  - `Unknown`: an `Unknown(_)` value.
  - `SetSpecificFeatures` on a model without `awareness` is `NotOnModel` (:58).

- [ ] **Step 1: Write failing tests.** Each expected packet is
  `// derived-upstream: airpodsConfig.js:<lines> (constant or header + value + SUFFIX), airpodsSocket.js:<setter lines>, c7d169b`.
  - `encodes_setup_packets`:
    - `Handshake` → `00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00` (airpodsConfig.js:133-136)
    - `SetSpecificFeatures` → `04 00 04 00 4d 00 ff 00 00 00 00 00 00 00` (:138-140)
    - `RequestNotifications` → `04 00 04 00 0f 00 ff ff ff ff` (:142-144)
  - `encodes_settings`:

    | Request | Bytes | Upstream |
    | --- | --- | --- |
    | `SetAnc(Off)` | `04 00 04 00 09 00 0d 01 00 00 00` | airpodsConfig.js:180-182 |
    | `SetAnc(Anc)` | `04 00 04 00 09 00 0d 02 00 00 00` | :184-186 |
    | `SetAnc(Transparency)` | `04 00 04 00 09 00 0d 03 00 00 00` | :188-190 |
    | `SetAnc(Adaptive)` | `04 00 04 00 09 00 0d 04 00 00 00` | :192-194 |
    | `SetAdaptiveLevel(30)` | `04 00 04 00 09 00 2e 1e 00 00 00` | :166-168; socket :326-333 |
    | `SetAwareness(true)` | `04 00 04 00 09 00 28 01 00 00 00` | :204-206 |
    | `SetAwareness(false)` | `04 00 04 00 09 00 28 02 00 00 00` | :200-202 |
    | `SetPressSpeed(Slowest)` | `04 00 04 00 09 00 17 02 00 00 00` | :208-210; socket :394-401 |
    | `SetPressDuration(Shorter)` | `04 00 04 00 09 00 18 01 00 00 00` | :212-214; socket :403-410 |
    | `SetVolumeSwipe(false)` | `04 00 04 00 09 00 25 02 00 00 00` | :216-218, :123-126; socket :374-382 |
    | `SetSwipeLength(Longest)` | `04 00 04 00 09 00 23 02 00 00 00` | :220-222; socket :384-391 |
    | `SetToneVolume(100)` | `04 00 04 00 09 00 1f 64 00 00 00` | :224-226; socket :363-372 (level 100 → 100) |
    | `SetToneVolume(15)` | `04 00 04 00 09 00 1f 0f 00 00 00` | as above (level 0 → 15) |

  - `decodes_battery_three_parts`:
    `04 00 04 00 04 00 03 02 01 64 02 01 04 01 5a 01 01 08 01 32 02 01` gives:
    - right 100, not charging
    - left 90, charging
    - case 50, not charging

    (`// derived-upstream: _parseBatteryStatus :161-202, airpodsConfig.js:67-78, c7d169b; values fictional; bytes 1 and 4 of each entry are ignored upstream, set to 01`).
  - `decodes_battery_single`: `04 00 04 00 04 00 01 01 01 4b 02 01` → Single 75, not charging
    (12 bytes, so it passes upstream's `> 11`).
  - `battery_ff_is_not_reported`, `battery_over_100_is_out_of_range` (level `0x65`),
    `battery_count_0_and_4_are_rejected`, `battery_length_must_be_exact` (the three-part packet
    with one byte cut, and one byte added → `BadLength`), `battery_duplicate_part_is_rejected`,
    `battery_unknown_type_is_kept` (`0x10` → `BatteryPart::Unknown(0x10)`).
  - `decodes_ear`: `04 00 04 00 06 00 00 01` → bud1 `InEar`, bud2 `OutOfEar`.
    `04 00 04 00 06 00 02 07` → bud2 `Unknown(7)`. A 7-byte ear packet → `TooShort`.
  - `decodes_index7_controls`:
    - `04 00 04 00 09 00 0d 03 00 00 00` → `Anc(Transparency)`
    - `... 0d 09 ...` → `Anc(Unknown(9))`
    - `... 2e 32 ...` → `AdaptiveLevel(50)`
    - `... 2e 65 ...` → `InvalidValue`
    - `... 28 01 ...` → `Awareness(true)`
    - `... 28 02 ...` → `Awareness(false)`
    - `... 28 03 ...` → `InvalidValue`
  - `decodes_index9_controls` (call 5; `// derived-upstream: :280-313`):
    - `04 00 04 00 09 00 17 00 00 01 00` → `PressSpeed(Slower)`
    - `... 18 00 00 02 00` → `PressDuration(Shortest)`
    - `... 1f 00 00 64 00` → `ToneVolume(100)`
    - `... 1f 00 00 0e 00` → `InvalidValue`
    - `... 23 00 00 01 00` → `SwipeLength(Longer)`
    - `... 25 00 00 02 00` → `VolumeSwipe(false)` (call 6)
    - `... 17 00 00 00 00` → `PressSpeed(Default)`
  - `index9_settings_reject_setter_layout`: `04 00 04 00 09 00 17 01 00 00 00`,
    `... 1f 64 00 00 00` and `... 25 00 01 00 00` → `UnexpectedLayout`.
  - `control_length_must_be_11`: a 10-byte and a 12-byte `0x0D` packet → `BadLength`.
  - `other_controls_are_kept_raw`: `04 00 04 00 09 00 1a 06 00 00 00` →
    `Control { id: 0x1a, data: [06, 00, 00, 00] }`.
  - `acks_match_by_prefix`: `01 00 04 00` and `01 00 04 00 00 00` → `HandshakeAck`;
    `04 00 04 00 2b 00 01` → `FeaturesAck`.
  - `conversation_level`: `04 00 04 00 4b 00 02 00 01 05` → `ConversationLevel(5)`.
  - `unknown_opcode_is_kept`: `04 00 04 00 1d 00 01 02` → `Unknown { opcode: 0x001d, len: 8 }`.
  - `requests_are_checked_against_caps`:
    - on AirPods Max, `SetAwareness(true)` and `SetAnc(Adaptive)` → `NotOnModel`;
    - on Beats Flex, `SetAnc(Off)` → `NotOnModel`;
    - on AirPods Pro 2nd Gen, `SetVolumeSwipe(true)` → `NotOnModel`;
    - `SetToneVolume(101)` and `SetAdaptiveLevel(101)` → `OutOfRange`;
    - `SetPressSpeed(Unknown(3))` → `Unknown`.
  - `no_cycle_or_listening_mode_request_exists`: an exhaustive match over every `Request`
    variant; no packet has control id `0x1A` or `0x34`.
  - proptest `round_trip_settings`: every in-range `Set*` request's packet decodes back to the
    matching `Message` with the same value. Index-7 ids read index 7. For the index-9 ids, the
    packet is first rewritten to the parser layout (value moved from index 7 to index 9), and
    that rewrite is stated in the test.
  - proptest `never_panics`: arbitrary bytes up to 1024.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the header naming `airpodsConfig.js`,
  `airpodsSocket.js` and `c7d169b`, and the `Credits` lines of airpodsSocket.js:17-22.
- [ ] **Step 4:** PASS; gates; `cargo +nightly fuzz build airpods_packet`, then run it for 60 s with
  no crash. Add the rest of interface-requests row 3 (packet).
- [ ] **Step 5:** Commit `dc-protocol: AAP packet codec for AirPods and Beats`.

### Task 4: AirPods scrubber and `dc record`

**Files:**
- Create: `crates/dc-protocol/src/airpods/scrub.rs`, `crates/dc-protocol/src/airpods/scrub/tests.rs`
- Modify: `crates/dc-api/src/frames.rs`:
  - `TapScrubber::Airpods(AirpodsScrubber)`, with two arms
  - `open` picks it for `LinkProfile::L2cap { psm: AAP_PSM }`, replacing Task 1's interim
    `unframed`
  - any other PSM stays `unframed`
- Test: `scrub/tests.rs`; `crates/dc-api/tests/frames.rs` (one new test)

**Interfaces:**
- `pub struct AirpodsScrubber`, with `new(rules: ScrubRules)`, `push(&mut self, &[u8]) -> Scrubbed`
  and `finish(&mut self) -> Scrubbed`. It reuses Sony's `ScrubRules` and `Scrubbed`, and an inner
  `sony::scrub::Scrubber::unframed(rules)` for `hits` and `placeholder`, as Galaxy does
  (`pub(crate)` there already).
- The policy is per chunk, because one chunk is one packet (call 1). It keys on what
  `packet::decode` returns:
  - These packets pass byte for byte, with address and name pattern masking:
    - `HandshakeAck`, `FeaturesAck`, `Battery`, `Ear`
    - every index-7 or index-9 control
    - `Control { .. }`, `ConversationLevel`
    - and the host's own `Request` packets
  - `Unknown { opcode, len }`, a decode error, or a packet that is not an AAP header keeps its
    first 6 bytes (4 if shorter) and zeroes the rest. It counts once in `masked`.
  - `finish` has no partial tail to report (every chunk is whole).

- [ ] **Step 1: Write failing tests** (provenance: the packets are Task 3's; the masking rule is
  ours):
  - `known_packets_pass_byte_for_byte`: every Task 3 decode fixture, `masked == 0`.
  - `unknown_opcode_bodies_are_zeroed`: `04 00 04 00 1d 00` followed by ASCII `Pocket Pods` and
    `GX7Q2FAKE01` (fictional) → `04 00 04 00 1d 00` and then zeros, same length, `masked == 1`.
  - `address_in_both_orders_is_masked`: an unknown packet and a `Control` packet, each holding
    `02:00:00:00:00:07` forward and reversed in binary. Neither order survives, and the `Control`
    packet keeps its id.
  - `non_aap_packet_is_zeroed_after_four_bytes`.
  - In `dc-api/tests/frames.rs`: `airpods_link_uses_the_airpods_scrubber`. A replayed device
    opened on `LinkProfile::L2cap { psm: AAP_PSM }` has its unknown-opcode packet masked in the
    recording, and its battery packet kept.
- [ ] **Step 2:** FAIL. **Step 3:** implement, with the header.
- [ ] **Step 4:** PASS (the Sony and Galaxy scrub tests pass unchanged); gates. Interface row 3
  (scrub).
- [ ] **Step 5:** Commit `dc-protocol, dc-api: scrub AirPods packets in dc record`.

### Task 5: dc-api AirPods wiring, snapshot and brand

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`Brand::Apple`, doc "Apple (AirPods and Beats)")
- Modify: `crates/dc-api/src/manager.rs`. Additive:
  - `Kind::Airpods(&'static AirpodsModel)`.
  - `Kind::of` maps `match_airpods` after `galaxy_of` and before `match_device`:
    `Model(m)` → `Airpods(m)`, `NeedsModalias` → `Kind::NeedsModalias`, `NotAirpods` → fall
    through to Sony.
  - One arm in each `Kind` match.
  - The upsert starts `SessionKind::Airpods { model }`.
- Modify: `crates/dc-api/src/manager/supervisor.rs`:
  - `SessionKind::Airpods { model }`
  - `profile()` → `LinkProfile::L2cap { psm: AAP_PSM }`
  - `run()` → a stub that Task 6 replaces (returns at once, `expect(dead_code)` with a reason)
  - `unreadable()` → `airpods_unreadable`
- Create: `crates/dc-api/src/airpods_snapshot.rs` (`AirpodsReadings`, `AirpodsSetting`, `EarPair`,
  `airpods_unreadable`, `visit_airpods`), re-exported from `snapshot.rs`
- Modify: `crates/dc-api/src/snapshot.rs`, `lib.rs`, `pairing.rs`, `session/sony_v1/write.rs`,
  `session/galaxy/write.rs`, `testing.rs`; `crates/dc-cli/src/main.rs`, `pair.rs`;
  `crates/dc-app/src/view/device.rs`, `view/add.rs`, `view/galaxy/page.rs`. These are arms only,
  as listed under Shared files.
- Test: `crates/dc-api/tests/manager/airpods.rs` (new file, one `mod` line in
  `tests/manager/main.rs`)

**Interfaces:**
- `pub struct EarPair { pub bud1: EarState, pub bud2: EarState }`.
- `pub struct AirpodsReadings`:
  - `ear: Reading<EarPair>`
  - `noise_control: Reading<WriteState<AncMode>>`
  - `adaptive_level: Reading<WriteState<u8>>`
  - `conversation_awareness: Reading<WriteState<bool>>`
  - `press_speed: Reading<WriteState<PressSpeed>>`
  - `press_duration: Reading<WriteState<PressDuration>>`
  - `volume_swipe: Reading<WriteState<bool>>`
  - `swipe_length: Reading<WriteState<SwipeLength>>`
  - `tone_volume: Reading<WriteState<u8>>`

  Battery and parts use the generic fields.
- `pub enum AirpodsSetting { NoiseControl(AncMode), AdaptiveLevel(u8), ConversationAwareness(bool), PressSpeed(PressSpeed), PressDuration(PressDuration), VolumeSwipe(bool), SwipeLength(SwipeLength), ToneVolume(u8) }`.
- Snapshot rules for an AirPods device:
  - Model fields: `model = Some(name)`, `class`, `brand = Some(Brand::Apple)`, `parts` from the
    table, and `airpods = Some(..)`.
  - `settings = SettingsSupport::CliOnly`, and `listening_modes = &[]` (no mock).
  - Every Sony field is `Unsupported { reason: "not available on <model>" }`.
  - `firmware` is `Unsupported { reason: "AirPods firmware is not read yet" }`.
  - A feature the caps lack is `Unsupported { reason: "not on <model>" }`.
  - `galaxy` is `None`. On every non-AirPods device `airpods` is `None`.
- The Sony and Galaxy sessions refuse `Setting::Airpods(_)` with `FeatureNotOnModel`. The new
  arm in `refusal_for` returns `None`.
- `testing.rs`: a `model` header naming an AirPods model gives `uuids: [AIRPODS_UUID]` and
  `modalias: bluetooth:v004Cp<KEY>d0000`, checked before the Sony lookup.
- Brand arms:
  - `brand_label(Apple)` = "Apple"; `pair.rs` gives the same.
  - `art()`: `Brand::Apple` → `ArtKind::Earbuds`. It is unreachable today, because no hint names
    Apple, and is documented so.
  - `tone()`: `Brand::Apple` → `ToneKind::Neutral`. The mock has no Apple tone.

- [ ] **Step 1:** Run the grep from Shared files and fix the list in this plan if it differs.
- [ ] **Step 2: Write failing tests:**
  - `airpods_device_is_airpods`: `02:00:00:00:00:01`, name "Pocket Pods", uuids `[AIRPODS_UUID]`,
    modalias `bluetooth:v004Cp2014d0B21` → model "AirPods Pro 2nd Gen", brand Apple, parts
    L/R/case, `CliOnly`, `airpods.is_some()`.
  - `airpods_without_modalias_waits`: same device, `modalias: None` → `Kind::NeedsModalias`, no
    `open`, model `None`.
  - `airpods_sony_fields_are_unsupported`, `airpods_missing_feature_is_unsupported_at_listing`
    (Pro 2nd Gen: `volume_swipe` and `swipe_length` `Unsupported`).
  - `sony_devices_have_no_airpods_readings`: the XM4 fixture snapshot has `airpods == None`, and
    every other field is unchanged.
  - `sony_and_galaxy_sessions_refuse_airpods_setting`.
  - `replay_model_header_resolves_airpods` (in `testing.rs` tests).
- [ ] **Step 3:** FAIL. **Step 4:** implement.
- [ ] **Step 5:** PASS; gates. Add interface-requests rows 2 and 4.
- [ ] **Step 6:** Commit `dc-core, dc-api: AirPods kind, snapshot readings and Apple brand`.

### Task 6: AirPods session: init and reads

**Files:**
- Create: `crates/dc-api/src/session/airpods.rs`, `session/airpods/values.rs`,
  `session/airpods/tests/{mod,reads}.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (one line), `manager/supervisor.rs` (replace the Task 5
  stub with `run_airpods`)
- Create: `crates/dc-api/tests/fixtures/airpods_pro2_init_derived.txt`,
  `crates/dc-api/tests/fixtures/airpods_max_init_derived.txt`
- Test: session tests on recorded packet streams

**Interfaces:**
- `pub(crate) async fn run_airpods(link, model: &'static AirpodsModel, clock, state, commands) -> SessionEnd`
  mirrors `run_galaxy`.
- Constants: `INIT_GAP_MS = 250` (:63-69); `REPORT_WAIT = 5 s` and `CONFIRM_WAIT = 5 s` (ours,
  calls 13 and 14).
- `values.rs`: a pure mapping from `Message` and caps to `AirpodsReadings` and the generic battery:
  - Battery per call 12, in the model's part order.
  - Ear (call 9).
  - Each control message updates its reading only if the caps list the feature. Otherwise it is
    logged by id and ignored, as upstream's flag gates do (:103-157).
  - `UnexpectedLayout { id }` makes that reading
    `Error(InvalidValue { what: <setting>, raw: <byte 7> })` (call 5).
  - `InvalidValue` makes it `Error(InvalidValue)`.
  - `Unknown(raw)` enum values are kept.
  - `Control`, `ConversationLevel`, `Unknown` and the acks change no reading.
- Init (call 8). With no packet, or a missing reading, after `REPORT_WAIT`: call 13.
- In-ear re-send (call 8).
- Freshness: every reading is `Live { received_at }`. Disconnect makes every value `Stale`.
- A decode error is logged with `DeviceId::short()` and the opcode or id only.

- [ ] **Step 1: Write the fixtures.** Header lines as the existing fixtures:
  - `provenance: derived-upstream`
  - `upstream: airpodsSocket.js :54-73, :75-313; airpodsConfig.js :67-234, c7d169b`
  - `model: AirPods Pro 2nd Gen`
  - `address: 02:00:00:00:00:01`
  - `name: Pocket Pods`
  - `note:` "device packets are fictional values built per the upstream parsers; index-9
    settings use the parser layout (plan call 5); bytes 1 and 4 of each battery entry are unused
    upstream and set to 01"

  `airpods_pro2_init_derived.txt` lines:
  - `0 out 00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00`
  - `0 out 04 00 04 00 4d 00 ff 00 00 00 00 00 00 00`
  - `20 in 01 00 04 00`
  - `30 in 04 00 04 00 2b 00`
  - `250 out 04 00 04 00 0f 00 ff ff ff ff`
  - `300 in 04 00 04 00 04 00 03 02 01 64 02 01 04 01 5a 01 01 08 01 32 02 01`
  - `310 in 04 00 04 00 06 00 00 01`
  - `320 in 04 00 04 00 09 00 0d 03 00 00 00`
  - `330 in 04 00 04 00 09 00 2e 32 00 00 00`
  - `340 in 04 00 04 00 09 00 28 01 00 00 00`
  - `350 in 04 00 04 00 09 00 17 00 00 01 00`
  - `360 in 04 00 04 00 09 00 18 00 00 00 00`
  - `370 in 04 00 04 00 09 00 1f 00 00 64 00`
  - `380 in 04 00 04 00 4b 00 02 00 01 05`

  `airpods_max_init_derived.txt` (`model: AirPods Max`, `name: Desk Cans`; no awareness, so no
  `SET_SPECIFIC_FEATURES`):
  - `0 out 00 00 04 00 01 00 02 00 00 00 00 00 00 00 00 00`
  - `20 in 01 00 04 00`
  - `250 out 04 00 04 00 0f 00 ff ff ff ff`
  - `300 in 04 00 04 00 04 00 01 01 01 4b 02 01`
  - `320 in 04 00 04 00 09 00 0d 02 00 00 00`
- [ ] **Step 2: Write failing tests:**
  - `init_reads_every_pro2_reading_live` (Pro 2 fixture, after 400 ms):
    - Battery: left 90 charging, right 100 and case 50 not charging, all `Live`.
    - Ear: bud1 `InEar`, bud2 `OutOfEar`.
    - Noise control `Transparency`, adaptive level 50, conversation awareness on.
    - Press speed `Slower`, press duration `Default`, tone volume 100.
    - Volume swipe and swipe length `Unsupported` (not on the Pro 2nd Gen).
    - Firmware `Unsupported`.
  - `init_sends_only_setup_frames`: the outgoing packets are exactly the three fixture `out`
    lines, in order, with the third written 250 ms after the second (paused clock). No `0x1A`
    or `0x34` packet is sent.
  - `max_has_single_battery_and_no_awareness`: battery `Single` 75 `Live`, noise control
    `Anc`; conversation awareness and adaptive level `Unsupported`; no `SET_SPECIFIC_FEATURES`
    sent.
  - `unpushed_reading_is_not_reported_after_wait`: Max fixture at 5.3 s → press speed, press
    duration and tone volume `Error(NotReported)` (the Max has them, but the device did not push
    them).
  - `silent_device_is_no_reply`: a fixture with only the `out` lines → every reading
    `Error(NoReply)` at 5.3 s; a battery push at 6 s still applies `Live`.
  - `back_to_back_pushes_are_two_packets`: the ANC and awareness pushes at the same millisecond
    both apply.
  - `setter_layout_push_is_invalid_not_default` (call 5): a push `... 17 01 00 00 00` →
    press speed `Error(InvalidValue)`, never `Default`.
  - `missing_feature_is_unsupported`: a `0x25` push on the Pro 2nd Gen leaves `volume_swipe`
    `Unsupported`.
  - `battery_ff_is_not_reported_for_that_part`.
  - `in_ear_resends_specific_features_once`: after the features ack, ear pushes `02 02` then
    `00 02` → exactly one more `04 00 04 00 4d 00 ff 00 00 00 00 00 00 00`. `00 00` afterwards
    sends nothing. On the Max nothing is re-sent. Before a features ack nothing is re-sent.
  - `disconnect_makes_values_stale`, `refresh_sends_request_notifications_once`.
- [ ] **Step 3:** FAIL. **Step 4:** implement, with the upstream header.
- [ ] **Step 5:** PASS; gates.
- [ ] **Step 6:** Commit `dc-api: AirPods session init and reads`.

### Task 7: AirPods session: confirmed writes

**Files:**
- Create: `crates/dc-api/src/session/airpods/write.rs`, `session/airpods/tests/writes.rs`

**Interfaces:**
- `pub(crate) fn request_for(setting: &AirpodsSetting, current: &AirpodsReadings, model: &AirpodsModel) -> Result<Request, ApiError>`:
  - Task 3 cap and range errors → `FeatureNotOnModel` and `InvalidValue`.
  - A reading that is `Pending` → `WritePending`.
  - A reading that is `Unsupported` → `FeatureNotOnModel`.
- The session matches `Setting` exhaustively and refuses every non-`Airpods` variant with
  `FeatureNotOnModel` before any byte is sent.
- Write flow (call 14):
  1. Send once and mark `Pending`.
  2. `Confirmed` on the first matching push equal to the target.
  3. `NotConfirmed` (with the last confirmed value) on a different value, an `UnexpectedLayout`
     for that id, `CONFIRM_WAIT`, or a link drop.
  - Never re-sent. One pending write at a time.

- [ ] **Step 1: Write failing tests**, on the Pro 2 fixture state. The device side is a scripted
  push built per the Task 3 parser rows.
  - `noise_control_confirmed_by_push`: `out 04 00 04 00 09 00 0d 02 00 00 00`, then
    `in 04 00 04 00 09 00 0d 02 00 00 00` → `Confirmed(Anc)`.
  - `awareness_off_confirmed`: `... 28 02 ...` out and in → `Confirmed(false)`.
  - `adaptive_level_confirmed`: `... 2e 1e ...` out and in → `Confirmed(30)`.
  - `press_speed_confirmed_by_parser_layout`: out `... 17 02 00 00 00`, in `... 17 00 00 02 00` →
    `Confirmed(Slowest)`.
  - `setter_layout_echo_is_not_confirmed`: out `... 17 02 00 00 00`, in `... 17 02 00 00 00` →
    `NotConfirmed`, last confirmed `Slower`, one packet sent.
  - `different_value_is_not_confirmed`: noise control set to `Anc`, push `Transparency` →
    `NotConfirmed`, showing `Transparency`.
  - `no_push_is_not_confirmed_and_not_resent`: 5 s silence → `NotConfirmed`, one packet sent.
  - `off_on_turn_off_model_without_echo_is_not_confirmed` (call 7): `NoiseControl(Off)` on the
    Pro 2nd Gen, no echo → `NotConfirmed`, one `0d 01` packet. No `0x34` is sent.
  - `feature_not_on_model_is_refused`: `VolumeSwipe(true)` on the Pro 2nd Gen and
    `ConversationAwareness(true)` on the Max → `FeatureNotOnModel`, nothing sent.
  - `out_of_range_is_refused`: `ToneVolume(14)` and `AdaptiveLevel(101)`.
  - `second_write_while_pending_is_busy`, `drop_while_pending_is_not_confirmed`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: AirPods writes confirmed by the device`.

### Task 8: dc-api: an L2CAP model on a platform without L2CAP

**Files:**
- Modify: `crates/dc-api/src/manager/supervisor.rs` (`open_failed`'s `NotOnThisPlatform` arm),
  `crates/dc-api/src/airpods_snapshot.rs` (`airpods_unsupported(s, model, reason)`)
- Test: `crates/dc-api/tests/manager/airpods.rs` (new tests only)

**Interfaces:**
- `open_failed(NotOnThisPlatform { reason })` calls `kind.unsupported(state, reason)`. Every
  AirPods reading and every battery part becomes `Unsupported { reason }`. The supervisor then
  ends with no retry, and the link stays as the OS lists it.
- `SessionKind::unsupported` has one arm per kind. On Sony and Galaxy it sets their readings the
  same way: an RFCOMM backend never returns this error today, but the arm must be total.

- [ ] **Step 1: Write failing tests**, with a stub `Transport` in the test file whose `open`
  answers `NotOnThisPlatform { reason: L2CAP_NOT_ON_WINDOWS }`:
  - `l2cap_not_on_platform_is_unsupported_with_reason`: the Pro 2nd Gen device → battery parts and
    every AirPods reading `Unsupported { reason: "L2CAP not available on Windows" }`
    (`// derived-doc: spec §5.3, §9.2`).
  - `l2cap_not_on_platform_is_not_retried`: one `open` call in 10 s of paused time.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: L2CAP models are unsupported where L2CAP is not available`.

### Task 9: CLI

**Files:**
- Create: `crates/dc-cli/src/args_airpods.rs` (`AirpodsChange`), `crates/dc-cli/src/render_airpods.rs`
- Modify: `crates/dc-cli/src/args.rs`, `render.rs`, `select.rs` and `main.rs`, one line or arm
  each (Shared files)
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- Subcommands of `dc set <device> airpods` (call 16):
  - `noise-control off|transparency|adaptive|anc`. Help: "Off takes effect on AirPods 5th Gen
    and AirPods Pro 2nd Gen or later only if the device allows turning listening modes off".
  - `adaptive-level <0..=100>`. Help: "the device's value; BudsLink shows 100 minus this as
    Ambient Level".
  - `conversation-awareness on|off`
  - `press-speed default|slower|slowest`, `press-duration default|shorter|shortest`
  - `volume-swipe on|off`, `swipe-length default|longer|longest`
  - `tone-volume <15..=100>`
  - None is sensitive (rule A4: no ring, reset or unpair is ported).
- Status labels, stable for `watch`, after the battery lines:
  - `Ear detection`, `Noise control`, `Adaptive level`, `Conversation awareness`
  - `Press speed`, `Press and hold duration`, `Volume swipe`, `Volume swipe length`,
    `Tone volume`
- Value copy:
  - Ear: `bud 1 in ear, bud 2 out of ear` (call 9).
  - Unknown values: `unrecognised value 0xNN`.
  - Unsupported: the reason.
  - Unexpected layout: the call 5 copy.
  - Not confirmed: the existing `Not confirmed: still on <value>`, exit 3.
- `airpods_settled`: every AirPods reading the model has is no longer `NotReadYet`.

- [ ] **Step 1: Write failing tests:**
  - `airpods_status_shows_every_reading_with_freshness` (Pro 2 fixture): battery L/R/case lines,
    `Ear detection: bud 1 in ear, bud 2 out of ear`, `Noise control: Transparency`, and so on,
    each with its `live …` freshness. `Volume swipe` shows the not-on-model reason.
  - `set_noise_control_confirmed` (the fixture extended with the Task 7 exchange) exits 0.
  - `set_press_speed_setter_echo_not_confirmed_exits_3`.
  - `set_volume_swipe_on_pro2_refused_exits_1`, with no packet written.
  - `airpods_names_do_not_collide`: `dc set <id> noise-control anc` still parses as Galaxy;
    `dc set <id> airpods noise-control anc` parses as AirPods.
  - `sony_status_output_unchanged` (the existing XM4 golden output, byte for byte).
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: AirPods and Beats status and settings`.

### Task 10: App: list AirPods, settings in `dc`

No new screen (F6). The shared device list already draws battery parts and the link, and
`SettingsSupport::CliOnly` already shows `NOT_IN_APP_YET` (`view/device.rs:609-631`). Task 5
added the brand arms. This task proves the result. If a test fails for a reason other than a
missing brand arm, stop and report it: do not draw a new layout.

**Files:**
- Test: `crates/dc-app/tests/airpods.rs` (new), using the existing replay rig
  (`tests/rig/mod.rs`) with the Task 6 Pro 2 fixture

- [ ] **Step 1: Write failing tests:**
  - `airpods_home_card_shows_battery_and_link`: the Home card for "Pocket Pods" shows L 90, R 100
    and case 50 with their freshness, and the connected link.
  - `airpods_page_points_to_dc`: the device page shows "Apple AirPods Pro 2nd Gen", the battery
    parts and `Settings for this model aren't in the app yet; use the `dc` CLI`, with no listening
    control.
- [ ] **Step 2:** Run. If they already pass on Task 5's arms, commit them as regression tests.
- [ ] **Step 3:** Commit `dc-app: AirPods listed with battery; settings in dc`.

### Task 11: Docs

**Files:**
- Modify: `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`,
  `CHANGELOG.md`

- [ ] **Step 1: `docs/devices.md`:**
  - 30 rows (Class, Brand "Apple", Model), all 🟡 Linux, "—" on Windows and macOS. Note: "not
    tested on hardware; `dc` only".
  - A Windows note: "L2CAP not available on Windows".
  - The Task 12 checklist.
- [ ] **Step 2: `docs/brands.md`:**
  - Apple AirPods and Beats row → **Supported (Untested)**, with the source "BudsLink
    `airpods/` at `c7d169b`".
  - Transport: "L2CAP PSM 4097 (Linux; not available on Windows)".
  - Models: "30 models, all in `dc`; app lists battery only".
  - Update the release paragraph if needed, and the caveats bullet ("direct PSM connect").
- [ ] **Step 3: `docs/upstream-sync.md`:**
  - An `airpods` row in the brand modules table at `c7d169b`, naming every ported file.
  - A row for the `dc-transport` L2CAP backend (`socketByProfile.js`, `budslink-bluetooth.c`).
  - Deviation rows for calls 2, 5 (the guard), 6, 7 (no `0x34` at connect), 8 (the `===` fix,
    no optimistic awareness update), 10 (the adaptive range check), 11 (the exact battery
    length) and 12 (`0xFF`, over 100, single and left slots).
  - Upstream-bug rows, reported to BudsLink with the link recorded:
    - 0x25 dispatched to `_parsePressSpeed` (:145)
    - the no-op adaptive range check (:220)
    - `PressDurationMode.SLOWER` in `updatePressDuration` (airpodsDevice.js:523)
    - the `!==` slip (:255)
    - the index-7 vs index-9 question (call 5)
- [ ] **Step 4: `docs/m1-follow-ups.md`:** an "AirPods and Beats" group with every item under
  **Not in this plan**, plus "settle the index-9 layout (call 5) from a capture" and "observed
  fixture replaces the derived ones".
- [ ] **Step 5: `CHANGELOG.md`:** add an `## Unreleased` section above 0.1.0 if none exists, with
  one `### Added` bullet: "AirPods and Beats (30 models, Linux, over L2CAP): battery, ear
  detection, noise control and the settings each model has, in `dc`; the app lists them with
  battery. Not tested on hardware."
- [ ] **Step 6:** Commit `docs: AirPods and Beats supported (untested), deviations and follow-ups`.

### Task 12: Hardware check (a contributor with AirPods or Beats)

Not an agent task. The owner has no AirPods or Beats hardware. Linux, with the device paired and
playing.

- [ ] **Step 1: The index question first** (call 5). Run
  `dc --trace-frames record <id> --out <scratch>/airpods.txt`. Then
  `dc set <id> airpods press-speed slower`, and change the tone volume from an iPhone or Mac if
  one is at hand. Note whether the `0x17` and `0x1F` pushes carry the value at byte 7 or byte 9.
  File the result. The guard stays until it is known.
- [ ] **Step 2: Transport** (call 2). Does PSM 4097 connect while a phone is also connected? What
  does a busy or refused channel look like? What are the real lengths of the battery and ear
  packets (call 11)?
- [ ] **Step 3: Reads.**
  - `dc status` shows every line `live …`.
  - Take a bud out and see `Ear detection` change.
  - Does `Refresh` make the device re-send its state (call 13)?
- [ ] **Step 4: Writes.**
  - Toggle each setting the model has and see `Confirmed`.
  - On a Pro 2nd Gen or later, try `noise-control off` with Apple's "turn off listening modes"
    setting off, then on (call 7).
- [ ] **Step 5: Privacy.**
  - Grep the recording for the device's address (text and both binary orders), its name, its
    serial numbers and the phone's name.
  - Nothing is found, and `dc record` reports `unmasked 0`.
- [ ] **Step 6: Observed fixture.**
  - Commit the scrubbed recording as `crates/dc-api/tests/fixtures/<model>_observed.txt`, with
    model, firmware (from the Apple device), OS and date, plus one replay test.
  - Mark that model ✅ Verified (Linux) in `docs/devices.md`.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **Hardware:** no owner device. Every model ships as Supported (Untested); Task 12 is for a contributor who owns AirPods or Beats.
2. **Byte 7 vs byte 9 (rule G6):** do not consult librepods or MagicPodsCore for this port. Follow upstream, keep the guard (a mismatched index never shows a value or confirms a write), and add a `docs/devices.md` first-capture item to settle the offset on hardware.
3. **0x34 "turn off listening modes":** never sent (no read-back, so never confirmable, rule A5). Document in `docs/devices.md` that noise-control "off" may not take effect on AirPods 5th Gen and Pro 2nd Gen or later until a capture shows a confirmable path.
4. **CLI:** brand settings nest as `dc set <device> airpods …` (cross-brand convention).
5. **L2CAP transport task:** runs only after m3 merges to main; it reuses m3's `Unsupported { reason }` shape and must not add a second platform-unsupported error if m3 already has one.
