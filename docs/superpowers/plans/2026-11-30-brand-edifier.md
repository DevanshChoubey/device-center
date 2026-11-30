# Edifier: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises an Edifier X5 Pro. It shows battery (left, right, case), noise control,
in-ear detection, game mode and firmware, and sets noise control, in-ear detection and game mode.
Every value carries its freshness. A write counts as applied only when the buds report the new
value. The app lists the X5 Pro with its battery and link state, and says its settings are not in
the app yet, as it does for Sony v2.

**Architecture:**
- **The control channel is BLE GATT on a second address.** The audio device is a classic BR/EDR
  device. The control service is on a separate LE peer, which advertises "EDIFIER BLE". BudsLink
  finds that peer by its manufacturer data, connects it, writes one characteristic and subscribes
  to another (`socketByGatt.js`).
- `Transport` has no GATT today. **Task 1 is the interface request.** It adds a minimal GATT seam:
  `Transport::open_gatt`, with a default body that returns `TransportError::Unsupported`. That
  default is what Windows and macOS get. A `GattLink` is the same byte `Link` plus what the peer
  advertised. **Task 2** is the BlueZ implementation, in a new file `bluez_gatt.rs`.
- `dc-protocol::edifier` is pure. It holds the model table and UUIDs, the frame codec (V1 and V2
  framing, XOR payload encryption, both checksums, a streaming decoder) and the messages.
- `dc-api` gets a `Kind::Edifier`, a `SessionKind::Edifier` (opened with `open_gatt`), an Edifier
  session (`session/edifier*`), and one new snapshot field and one new `Setting` variant. These
  are `DeviceSnapshot::edifier: Option<EdifierReadings>` and `Setting::Edifier(EdifierSetting)`,
  the same shape Galaxy has.
- `dc-cli` gets Edifier `set` subcommands and status lines, in new files.
- `dc-app` gets no screen. It gets the exhaustive-match arms the new `Brand` and `Setting`
  variants need, and one test.

**Tech Stack:** as before. Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies: `bluer` 0.17's `bluetoothd` feature, already enabled, includes the GATT
client.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2: one module per family; model tables are data. A table row names its transport profile,
  including a GATT service (:131).
- The transport table, where Linux GATT is `bluer` GATT (:152-156).
- §5.4: writes.
- §6: testing.
- §8 M6: Edifier is one of "the rest".

Rules: `docs/engineering-rules.md`. Templates: `2026-11-30-galaxy-buds.md` and
`2026-11-30-sony-v2.md`.

**Upstream:** BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. Line numbers below are in these
files:
- `src/lib/devices/edifierBuds/edifierBudsConfig.js` ("config")
- `src/lib/devices/edifierBuds/edifierBudsSocket.js` ("socket")
- `src/lib/devices/edifierBuds/edifierBudsDevice.js` ("device")
- `src/lib/devices/edifierBuds/deviceConfigs/X5Pro.js` ("X5Pro")
- `src/lib/devices/socketByGatt.js` ("gatt")
- `src/preferences/devices/edifierBuds/configureWindow.js` (the settings upstream exposes: game
  mode and in-ear detection, :66-88)

Clone the commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** `main` at `c9a8ba1`. Work on the branch `edifier`. PRs go into the integration
branch `brand-edifier`.

**Models covered:** one, the Edifier X5 Pro. It is upstream's only model (config :3-7). Upstream
gives it two LE search UUIDs: product id 323, and id 547 "X5 Pro 25版" (X5Pro :6-13, :20-23).
Both map to the one X5 Pro row.

**Not in this plan.** Each item is listed as a follow-up in Task 11.
- **EQ (`EQ_QUERY 0xD5`, `EQ_SET 0xC4`, `EqPreset`, config :72-73, :113-119).** Upstream defines
  the ids and presets but never sends or parses them, so no byte layout is known. Porting them
  would be guessing.
- **Tap controls, auto shutdown, LDAC, A2DP codec, device name and MAC queries** (config :88-96,
  :76-77). These are also defined upstream and never used. The name and MAC replies carry
  personal data, so they are never asked.
- **The non-TWS battery reply (`BATTERY_QUERY 0xD0`, socket :280-293).** The codec decodes it. No
  ported model uses it, and the session never sends it.
- **Noise-control level** (socket :302, :327-328). Upstream parses a third byte and never sends
  one, because the device class calls `setNoiseControl(mode)` (device :405). We parse it for
  length only and never send it.
- **Wear-detection mode and its media controller** (device :232-252). These are host-side media
  pausing in BudsLink, not a device setting.
- **`dc record` with an Edifier-aware scrubber.** Under `dc record`, an Edifier link uses the
  existing unframed scrubber. That scrubber counts possible personal data and does not mask it.
  The recording says so, as for any unframed stream.
- **The Windows and macOS GATT backends** (spec M3). They get the default `Unsupported` body.
- **Pairing hints and scan recognition by name.** Upstream has no name rule for Edifier.
  Recognition after pairing works through `Kind`.
- **App screens.** Mock first.

## Shared files

Each edit is small and additive. A brand branch that merges after this one adds its own arms next
to these.

| File | Edit | Task |
| --- | --- | --- |
| `crates/dc-transport/src/link.rs` | `GattProfile`, `GattLink`, `TransportError::Unsupported`, the default `Transport::open_gatt` | 1 |
| `crates/dc-transport/src/lib.rs` | `mod bluez_gatt;` (linux) and the re-exports of the new types | 1, 2 |
| `crates/dc-transport/src/recorded.rs` | `RecordedTransport::gatt_peer` and `open_gatt` | 1 |
| `crates/dc-transport/src/bluez.rs` | one `open_gatt` method forwarding to `bluez_gatt` | 2 |
| `crates/dc-protocol/src/lib.rs` | `pub mod edifier;` | 3 |
| `crates/dc-core/src/device.rs` | `Brand::Edifier` | 6 |
| `crates/dc-api/src/manager.rs` | `Kind::Edifier`, one arm each in `Kind::of`, `unreadable`, `snapshot` and `upsert`; one arm in `error_kind` | 1, 6 |
| `crates/dc-api/src/manager/supervisor.rs` | `SessionKind::Edifier`; `open` becomes a `SessionKind` method; an `Unsupported` arm in `open_failed` | 1, 6 |
| `crates/dc-api/src/session/mod.rs` | `pub(crate) mod edifier;` | 7 |
| `crates/dc-api/src/snapshot.rs` | the `edifier` field (in `not_connected` and `make_stale`) and `Setting::Edifier` | 6 |
| `crates/dc-api/src/lib.rs` | `mod edifier_snapshot;` and the re-exports | 6 |
| `crates/dc-api/src/pairing.rs` | one `recognise` arm | 6 |
| `crates/dc-api/src/frames.rs` | `Tap::open_gatt` forwarding | 1 |
| `crates/dc-api/src/testing.rs` | the `X5 Pro` model header, the `gatt-variant` and `gatt-uuids` headers, and `open_gatt` forwarding in `Replayed` and `Many` | 1, 7 |
| `crates/dc-api/src/session/sony_v1.rs`, `session/galaxy.rs` | refuse `Setting::Edifier` (one arm each) | 6 |
| `crates/dc-cli/src/args.rs`, `main.rs`, `render.rs`, `select.rs`, `pair.rs` | one line or one arm each | 6, 9 |
| `crates/dc-app/src/view/device.rs`, `view/add.rs`, `view/galaxy/page.rs` | one arm each for `Brand::Edifier` and `Setting::Edifier` | 6 |
| `fuzz/Cargo.toml` | one `[[bin]]`, `edifier_frame` | 4 |
| `docs/interface-requests.md` | the Task 1 and Task 6 rows | 1, 6 |
| `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `docs/m1-follow-ups.md`, `CHANGELOG.md` | rows and lines | 11 |

## Calls made in this plan (owner to check)

1. **Recognition follows upstream, and the session checks the model.**
   - At listing, a paired device that advertises the Edifier SPP UUID is an X5 Pro, brand Edifier
     (`isEdifierBuds`, device :28-33). This matches upstream, which uses the first model for any
     Edifier device (socket :78-82).
   - Unlike upstream, the session checks the model when the link opens. The LE peer must advertise
     one of the X5 Pro search UUIDs (X5Pro :20-23). If it advertises none, the session sends
     nothing. Every Edifier reading is then
     `Unsupported { reason: "this Edifier model is not ported: its control service is not an X5 Pro's" }`.
   - So the listing can show "X5 Pro" for a different Edifier model until it connects, but no
     reading or write is ever made for a model we have not ported. This is a deviation row.
2. **Which peer, and how long to look.** The BlueZ open follows gatt :183-218 and :261-347.
   - A peer matches if:
     - its manufacturer data for company `0x07E0` starts with the classic address (gatt :168-181,
       config :60-62); or
     - its last three octets equal the classic address's, and it advertises an X5 Pro search UUID
       or its name starts with "EDIFIER".
   - A peer that is not connected and has no RSSI is skipped as stale (gatt :192-198).
   - We try one cached lookup, then LE discovery bounded at 30 s (gatt :17, :261-283). Discovery is
     stopped as soon as the peer is found or the open ends.
   - Connect is bounded at 15 s (gatt :25), and waiting for services to resolve at 15 s (gatt :19).
   - A failed connect disconnects the half-open peer (gatt :325-331).
   - Each `open` tries once. Upstream tries 3 times, 2 s apart (gatt :26-27, :80-109). The
     supervisor's backoff owns retries (no silent retries, rule A5). This is a deviation row, as
     for RFCOMM.
3. **The protocol variant comes from the advertisement, and an unknown one is refused.**
   - The version is `mfg[len-2]` and the encryption is `mfg[len-1]` (socket :59-73).
   - Upstream treats any version above 1 as V2, and any encryption other than `0x10` as none.
     Ours: `01` is V1, `02` is V2, `00` is no encryption, `10` is XOR `A5` (config :47-58).
     Any other byte is `Unsupported { reason: "this Edifier protocol variant is not ported" }`,
     and nothing is sent.
   - With no Edifier manufacturer data, upstream assumes V1 and no encryption (socket :62-66). We
     do the same, because an unanswered query costs nothing. The session logs the fallback. Its
     effect is `Error(NoReply)`, never a value. This is upstream behaviour, not a deviation.
4. **Frames are parsed exactly.**
   - A bad checksum, a V1 length byte of 0, or a V2 payload longer than 1024 bytes is a typed
     error. The frame is not applied, and the decoder resyncs at the next `BB`/`CC`.
   - Upstream has no length cap (socket :167-168). The cap is our rule D5, and a deviation row.
   - The V2 app-code byte is kept in `Frame::app` and not checked, as upstream does not check it
     (socket :180-183). The checksum covers it.
5. **Battery.** The source is `DEVICE_STATE_QUERY 0xF2`, TWS branch (socket :254-277). The
   payload is `[peer, left, right, case, charging, ed]`.
   - Length below 3 is `TooShort`. Case and charging are read when present (socket :258, :270,
     :273). Bytes past 6 are skipped (rule A9).
   - Level `1..=100` is a value. `0` is `Error(NotReported)`: upstream shows it as disconnected,
     and an unknown battery is not 0% (rule A1). Above 100 is
     `Error(InvalidValue { what: "battery level", raw })`; upstream also shows it as disconnected.
   - Charging byte: `01` is charging (socket :258). `00` and `03` are not charging: `03` is the
     byte in upstream's observed sample of two discharging buds, `03 3b 3c 00 03 11` (socket
     :252-253). Any other byte is `charging: None`, where upstream says discharging. This is a
     deviation row.
   - A reply to our query within 5 s is a `Snapshot`. Any other `0xF2` is `Live`, because the X5
     Pro pushes it when a level changes (socket :45-47).
6. **Noise control.**
   - Replies are `ANC_QUERY 0xCC` and `ANC_SET 0xC1`, with payload `[group, mode, (level)]`
     (socket :219-222, :296-305). The modes are `01` noise cancelling, `02` ambient, `03` off
     (config :107-111).
   - A group other than the model's `0x17` (config :99-105) is
     `Error(InvalidValue { what: "noise control group", raw })`, and writes are refused. The group
     selects which modes the bytes mean, so another group's mode would be a guess. Upstream stores
     any group (socket :300).
   - An unknown mode byte is `Error(InvalidValue { what: "noise control mode", raw })`. Upstream
     ignores it (device :385-387).
   - A write sends V2 `[0x17, mode]` or V1 `[mode]` (socket :318-332). The group is always the
     model's constant, never one taken from a reply. No level byte is sent.
   - The order of the modes offered is upstream's: off, noise cancelling, ambient (X5Pro :30-33).
7. **How a write is confirmed.** Upstream sends the SET and shows the new value at once (device
   :398-406), with no read-back. Ours:
   - We send the SET once, then the matching QUERY once.
   - Every report of the setting is applied as the device's value, exactly as upstream applies a
     reply to the SET command (socket :219-239). That covers the SET echo and the QUERY reply.
   - The write is `Confirmed` on the first report after the SET that equals the requested value.
   - It is `NotConfirmed` if the QUERY reply reports another value, or if nothing matches within
     5 s.
   - It is never re-sent, and only one write runs at a time. A write asked for while the init
     still waits is held until the init replies arrive or time out.
   - The hardware checklist asks what the buds actually send back to a SET.
8. **Boolean settings are exact.** For in-ear detection (`0xFB`/`0xFC`) and game mode
   (`0x08`/`0x09`), `00` is off, `01` is on, and any other byte is
   `Error(InvalidValue { what, raw })`. Upstream treats any non-zero byte as on (socket :231,
   :237). This is a deviation row.
9. **Firmware** is `VERSION_QUERY 0xC6`, its payload bytes joined with `.` in decimal, so
   `01 02 03` is "1.2.3" (socket :307-313). An empty payload is
   `Error(InvalidValue { what: "firmware version", raw: 0 })`; upstream ignores it.
10. **The init sends exactly upstream's six queries, in upstream's order** (socket :48-53):
    `D8, C6, F2, CC, FB, 08`. They are sent one after another, without waiting for replies.
    - The `D8` reply (device functions) is decoded for length only, and its payload is never
      logged (socket :240-242 logs it).
    - Each reading with no reply in 5 s is `Error(NoReply)`. The session keeps listening, so a
      late reply is applied as `Live`.
11. **`Unsupported` from the transport parks the supervisor.** If `open_gatt` returns
    `TransportError::Unsupported { reason }` (Windows, macOS, or an unknown variant from Task 7):
    - Every Edifier reading becomes `Unsupported { reason }`.
    - The link follows what the OS reports.
    - The supervisor waits for shutdown or for the device to go, and does not retry. A retry
      cannot succeed on that platform.
12. **The app labels the brand "Edifier".** The mock has no Edifier brand (mock :500, :516). The
    label is a factual compatibility label (rule F5) on the existing device page, not a new
    screen. On the add-device page the art is earbuds and the tone is neutral, because the mock
    has no Edifier tone.
13. **Privacy.** The LE peer's address, the classic address inside its manufacturer data, and the
    peer's name are never logged and never leave `dc-transport`/`dc-api`. Logs name the device by
    `DeviceId::short()`. `GattLink` carries only the two variant bytes and the peer's advertised
    UUIDs, never the raw manufacturer data.

## Global Constraints

- **Library crates:**
  - no `unwrap`, `expect`, `panic!`, indexing or `todo!`
  - `thiserror` errors, every public item documented, no `f32`/`f64`
  - no `_ =>` over our enums; open device values keep `Unknown(raw)` in `dc-protocol`
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates. Every `edifier/*.rs` file starts
  with a port header naming its upstream files and commit `c7d169b`, plus the copyright line, as
  `galaxy/*.rs` does. `bluez_gatt.rs` and `session/edifier.rs` carry the same header, naming
  `socketByGatt.js` and `edifierBudsSocket.js` respectively.
- **Privacy:** call 13. Test addresses are `02:00:00:xx:xx:xx` (rule E8). The fixture name is
  "Pocket Buds". Upstream's sample advertisement (socket :58) holds a real-looking address and is
  never copied: fixtures use `02 00 00 00 00 01 02 10`.
- **Provenance:** every expected value has one of these comments:
  - `// derived-upstream: <file> :<lines>, c7d169b`. Add ", computed by hand from the algorithm"
    for checksums and XOR, which are computed with an independent script and not by our code.
  - `// derived-doc: …`
  - `// observed: …`
  Our own output is never an expected value.
- **Synthetic inputs:** levels, firmware bytes and setting values in fixtures are inputs we chose,
  not observed. Each fixture header says so.
- **Writes:** call 7. A write is never re-sent, and never built from a stale or unknown value.
- **Gates before every commit:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo nextest run --workspace`
  - `cargo deny check`
  - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`
  - Locally, targeted checks are enough. The full gates run on CI through the task's PR.
- **Tests:** new behaviour starts with a failing test. Never delete, ignore or loosen a test.
- **Commits:** `git commit -s` as DevanshChoubey, with no co-author trailer.

## Review Focus

1. **No GATT on this platform.** Windows, macOS, or a backend without GATT: every Edifier reading
   is `Unsupported` with the reason, nothing is retried in a loop, and Sony and Galaxy devices are
   untouched.
   - Owner: Task 1 `unsupported_open_parks_the_supervisor` and `default_open_gatt_is_unsupported`;
     Task 6 `edifier_open_unsupported_is_unsupported`.
2. **A peer that is not an X5 Pro, or an unknown variant byte.** No byte is written, and every
   reading says why.
   - Owner: Task 7 `peer_without_x5_pro_uuid_sends_nothing` and `unknown_variant_sends_nothing`.
3. **The address in the advertisement.** The manufacturer data starts with the classic address,
   and it must not leak into `GattLink`, logs, fixtures or snapshots.
   - Owner: Task 2 `gatt_link_carries_only_variant_bytes`, and Task 1's `gatt-variant` header
     (variant bytes only).
4. **A dropped LE link while audio stays up.** This is the common case: buds go in the case.
   Every value turns stale, the supervisor reopens on the backoff, and nothing is shown as live
   from the old link.
   - Owner: Task 7 `link_drop_makes_every_value_stale` and `reopen_after_drop_reads_again`.
5. **Confirmation by report, not by send.** A SET whose reports show another value, or none, is
   `NotConfirmed` with the last confirmed value.
   - Owner: Task 8 `noise_write_other_value_is_not_confirmed` and `write_timeout_is_not_confirmed`.
6. **XOR and checksum order.** The V2 checksum is over the encrypted bytes on both send and
   receive (socket :110-111, :173-175).
   - Owner: Task 4 `v2_checksum_covers_encrypted_payload`.

---

### Task 1: dc-transport: the GATT seam (interface request)

Independent of Tasks 3 to 5, so it can run in parallel with them. It lands first in `dc-api`
because Task 6 needs it.

**Files:**
- Modify: `crates/dc-transport/src/link.rs`, `crates/dc-transport/src/lib.rs` (re-exports),
  `crates/dc-transport/src/recorded.rs`
- Modify, exhaustive arms for the new `TransportError` variant:
  - `crates/dc-api/src/manager.rs` `error_kind`: `Unsupported { .. } => "not supported on this platform"`
  - `crates/dc-api/src/manager/supervisor.rs` `open_failed`, the module doc's error list, and call
    11's parking
- Modify, forwarding (otherwise a wrapper silently answers `Unsupported`):
  - `crates/dc-api/src/frames.rs`: `Tap::open_gatt`. The masked sink uses
    `TapScrubber::Sony(Scrubber::unframed(rules))` for a GATT link.
  - `crates/dc-api/src/testing.rs`: `Replayed::open_gatt` and `Many::open_gatt`, forwarding by
    address.
- Modify: `docs/interface-requests.md`, one row: dc-transport, everything under "Produces".
- Test: `link.rs` tests, `recorded.rs` tests, `dc-api/src/manager/tests.rs` (new tests only)

**Interfaces. Produces, all additive:**
- In `link.rs`:
  - `GattProfile`, `Copy`:
    - `service_uuids: &'static [Uuid128]`: advertised UUIDs that identify the peer
    - `write: Uuid128`: the characteristic written to
    - `notify: Uuid128`: the characteristic subscribed to
    - `manufacturer_id: u16`: the company id whose data starts with the classic address
    - `name_prefix: &'static str`: the fallback name match
  - `GattLink`, `Debug`:
    - `link: Link`: one chunk per notification in, one write per chunk out
    - `variant: Option<[u8; 2]>`: the last two bytes of the peer's manufacturer data for
      `manufacturer_id`, if it had at least 2 bytes. The rest of that data, which holds the
      classic address, is never kept.
    - `peer_uuids: Vec<Uuid128>`: the peer's advertised UUIDs, sorted
  - `TransportError::Unsupported { reason: &'static str }`, `#[error("{reason}")]`.
  - `Transport::open_gatt(&self, addr: BtAddr, profile: GattProfile) -> BoxFuture<'_, Result<GattLink, TransportError>>`.
    - `addr` is the paired classic device. The transport finds its LE peer.
    - The default body is `Err(Unsupported { reason: "Bluetooth LE GATT links are not available on this platform yet" })`.
    - The doc says that dropping the `GattLink` (either half) disconnects the peer.
- In `recorded.rs`:
  - `RecordedTransport::gatt_peer(self, variant: Option<[u8; 2]>, uuids: Vec<Uuid128>) -> Self`
  - `open_gatt` replays the fixture exactly as `open` does: the same lockstep, disconnect and
    `set_connected` rules, through one shared private function.
  - With no `gatt_peer` set, `open_gatt` is
    `Err(Unsupported { reason: "the fixture has no GATT peer" })`.
  - `open` on a transport with a `gatt_peer` still works. The module doc lists both.

- [ ] **Step 1: Write the failing tests.**
  - `default_open_gatt_is_unsupported`: a minimal `Transport` that relies on the default body
    returns `Unsupported` with the reason above.
  - `recorded_open_gatt_replays_like_open`: a two-line fixture (`0 out aa ec cc 00 00 62`,
    `10 in bb ec cc 00 02 b2 a4 cb`) replays over `open_gatt`. The result carries
    `variant == Some([0x02, 0x10])` and the UUIDs, sorted.
    - derived-upstream: socket :97-125 and config :18-23, :58, :69; computed by hand from the
      algorithm.
  - `recorded_open_gatt_without_peer_is_unsupported`.
  - `recorded_open_gatt_mismatch_closes_the_link`: a write other than the fixture's `out` line
    records a mismatch, as `open` does.
  - `unsupported_open_parks_the_supervisor`, in `manager/tests.rs`. It uses a scripted transport
    whose `open` answers `Unsupported` for a Sony v1 device (any kind takes the same arm, call 11).
    The assertions:
    - exactly one `open` call over 10 virtual minutes
    - `link` is `Connected`, every reading `Unsupported` with the transport's reason
    - the supervisor ends on shutdown
- [ ] **Step 2:** `cargo nextest run -p dc-transport -p dc-api` → FAIL.
- [ ] **Step 3:** Implement. Every `Transport` impl in tests compiles unchanged, because the
  method has a default body.
- [ ] **Step 4:** PASS; targeted gates.
- [ ] **Step 5:** Commit `dc-transport: a GATT link seam (open_gatt), Unsupported by default`.

### Task 2: dc-transport: the BlueZ GATT backend

Depends on Task 1.

**Files:**
- Create: `crates/dc-transport/src/bluez_gatt.rs`, with a port header naming `socketByGatt.js`
  and `c7d169b`
- Modify: `crates/dc-transport/src/bluez.rs` (`open_gatt` forwards to
  `bluez_gatt::open(&self.session, &self.runtime, addr, profile)`), `lib.rs` (`mod bluez_gatt;`
  under `cfg(target_os = "linux")`)
- Test: unit tests in `bluez_gatt.rs`, pure functions only. BlueZ itself is checked in Task 12.

**Interfaces:**
- `pub(crate) struct PeerFacts { addr: BtAddr, connected: bool, rssi: Option<i16>, manufacturer: Option<Vec<u8>>, uuids: Vec<Uuid128>, name: Option<String> }`,
  with `Debug` masked as `BtAddr`'s is.
- `pub(crate) fn is_candidate(classic: BtAddr, peer: &PeerFacts, profile: &GattProfile) -> bool`.
  This is call 2's rule, ported from gatt :168-218.
- `pub(crate) fn variant_of(manufacturer: &[u8]) -> Option<[u8; 2]>`: the last two bytes.
- `pub(crate) async fn open(...) -> Result<GattLink, TransportError>`:
  1. Look through the adapter's devices for a candidate.
  2. If none, set an LE discovery filter and start discovery, re-checking every 1 s for up to 30 s.
     The discovery session is dropped on success, timeout or cancel.
  3. If the peer is not connected, connect within 15 s. On failure, disconnect the peer and return
     `Timeout` or `Os`.
  4. Wait up to 15 s for `ServicesResolved`.
  5. Find the `write` and `notify` characteristics under the peer. If either is missing, return
     `Os("the device's control service was not found")`.
  6. Start notify, and spawn reader and writer tasks onto `Link` channels of capacity 64. Writes
     are write-without-response (`WriteOp::Command`, gatt :450-453).
  7. The link closes when the notify stream ends, a write fails or the `Link` is dropped. On close
     it stops notify and disconnects the peer (gatt :472-501, :528-544).
- Error mapping reuses `map_bluer_error` and `sanitize`, so no address is in any message.

- [ ] **Step 1: Write the failing tests.** All are derived-upstream from gatt :168-218, c7d169b,
  and use the addresses `02:00:00:00:00:01` (classic) and `02:00:00:aa:00:01` (peer).
  - `peer_with_manufacturer_address_matches`: manufacturer `02 00 00 00 00 01 02 10`, RSSI set →
    true.
  - `peer_with_same_tail_and_search_uuid_matches`: no manufacturer data, tail `00:00:01`, UUID
    `00008000-0000-1000-8000-00805f9b34fb` → true.
  - `peer_with_same_tail_and_name_prefix_matches`: name "EDIFIER BLE" → true; "Edifier ble" →
    true (case-insensitive, gatt :217); "Other" → false.
  - `peer_with_other_tail_and_no_manufacturer_match_is_skipped` → false.
  - `classic_address_itself_is_not_a_peer` → false (gatt :189).
  - `stale_peer_without_rssi_is_skipped`: not connected and no RSSI → false. Connected and no RSSI
    → true (gatt :196-198).
  - `gatt_link_carries_only_variant_bytes`: `variant_of(02 00 00 00 00 01 02 10)` →
    `Some([02, 10])`; `[07]` → `None`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; targeted gates, plus the
  Windows/macOS type-check (`cargo check --target x86_64-pc-windows-msvc -p dc-transport` where
  CI does it).
- [ ] **Step 5:** Commit `dc-transport: BlueZ GATT links for an LE control peer`.

### Task 3: dc-protocol: Edifier model table and UUIDs

Independent of every other task.

**Files:**
- Create: `crates/dc-protocol/src/edifier/mod.rs` (`pub mod frame; pub mod messages; pub mod models;`,
  each added by its own task) and `crates/dc-protocol/src/edifier/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod edifier;`)
- Test: `models.rs` tests

**Interfaces:**
- Constants, each with its upstream line in the doc:
  - `EDIFIER_SPP_UUID`: `edf00000-edfe-dfed-fedf-edfedfedfedf` (device :22)
  - `EDIFIER_NOTIFY_UUID`: `48090001-1a48-11e9-ab14-d663bd873d93` (device :25)
  - `EDIFIER_WRITE_UUID`: `48090002-1a48-11e9-ab14-d663bd873d93` (device :26)
  - `EDIFIER_MANUFACTURER_ID: u16 = 0x07E0` (config :62)
  - `EDIFIER_PEER_NAME_PREFIX = "EDIFIER"` (device :74)
- `pub enum NoiseMode { NoiseCancelling, Ambient, Off }`
- `pub struct EdifierCaps { pub noise_group: Option<u8>, pub noise_modes: &'static [NoiseMode], pub in_ear_detection: bool, pub game_mode: bool }`
- `pub struct EdifierModel { pub name: &'static str, pub class: DeviceClass, pub search_uuids: &'static [Uuid128], pub parts: &'static [Part], pub caps: EdifierCaps }`
- `pub static EDIFIER_MODELS: [EdifierModel; 1]`. The X5 Pro row:
  - `name: "X5 Pro"`, `class: Earbuds`
  - `search_uuids: [00008000-0000-1000-8000-00805f9b34fb, 00000302-0000-1000-8000-00805f9b34fb]`
  - `parts: [Left, Right, Case]` (`batteryMultiple`, `batteryCase`)
  - `caps`: `noise_group: Some(0x17)`, `noise_modes: [Off, NoiseCancelling, Ambient]`,
    `in_ear_detection: true`, `game_mode: true` (X5Pro :15-41)
- `pub fn is_edifier(uuids: &[Uuid128]) -> bool` (device :28-33)
- `pub fn model_for_peer(peer_uuids: &[Uuid128]) -> Option<&'static EdifierModel>` (call 1)
- `pub const SEARCH_UUIDS: &[Uuid128]`: the union of every row's search UUIDs (device :65-66).
  `dc-api` builds the `GattProfile` from it and the constants above; `dc-protocol` does not
  depend on `dc-transport`.

- [ ] **Step 1: Write the failing tests.** All are derived-upstream, with the X5Pro or device line.
  - `x5_pro_row_matches_upstream`: every field above.
  - `edifier_is_detected_by_the_spp_uuid`: `[EDIFIER_SPP_UUID]` → true. `[SPP_UUID]` → false.
    The UUID compares case-insensitively by construction, from bytes.
  - `model_for_peer_needs_a_search_uuid`: `[00000302-…]` → X5 Pro; `[]` → `None`;
    `[48098001-1a48-11e9-ab14-d663bd873d93]` (the service UUID, not a search UUID, X5Pro :9) →
    `None`.
  - `uuid_constants_parse_from_upstream_text`: each constant equals `Uuid128::parse` of the
    upstream string.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Edifier model table and UUIDs`.

### Task 4: dc-protocol: Edifier frame codec

Independent of Tasks 1 to 3.

**Files:**
- Create: `crates/dc-protocol/src/edifier/frame.rs`, `fuzz/fuzz_targets/edifier_frame.rs`
- Modify: `fuzz/Cargo.toml` (one `[[bin]]`), `edifier/mod.rs`

**Interfaces:**
- `pub enum Version { V1, V2 }` and `pub enum Encryption { None, Xor10 }`.
- `pub struct Variant { pub version: Version, pub encryption: Encryption }`, with:
  - `Variant::FALLBACK`: V1, no encryption (socket :22-25)
  - `pub fn Variant::from_bytes(bytes: [u8; 2]) -> Result<Variant, FrameError>`: call 3
- `pub struct Frame { pub app: Option<u8>, pub command: u8, pub payload: Vec<u8> }`. `app` is V2
  only, and the payload is decrypted.
- `pub enum FrameError`:
  - `BadChecksum { expected: u16, actual: u16 }`
  - `ZeroLength`
  - `TooLong { len: usize }`
  - `UnknownVersion(u8)`
  - `UnknownEncryption(u8)`
  - `PayloadTooLong`, from the encoder
- `pub const MAX_PAYLOAD: usize = 1024`.
- `pub fn encode(variant: Variant, command: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError>`.
  It errors past `MAX_PAYLOAD` for V2, and past 254 bytes for V1, whose length byte counts the
  command.
- `pub struct Decoder`:
  - `new(Variant)`
  - `push(&mut self, chunk: &[u8]) -> Vec<Result<Frame, FrameError>>`
  - `skipped(&self) -> usize`
  - The buffer is bounded at `MAX_PAYLOAD + 6` bytes.

**Bytes.** Derived-upstream from socket :97-125 (encode), :136-207 (decode) and :90-95 (XOR), and
config :18-58. Checksums and XOR were computed by hand from the algorithm, with an independent
script.

| What | Bytes |
| --- | --- |
| V2 send | `AA EC cmd lenHi lenLo payload^k… sum8(all previous bytes)` |
| V1 send | `AA (len+1) cmd payload… hi lo` of `(0x2019 + sum(all previous bytes)) & 0xFFFF` |
| V2 receive | `BB\|CC app cmd lenHi lenLo payload^k… sum8` |
| V1 receive | `BB\|CC (len+1) cmd payload… hi lo` |

- [ ] **Step 1: Write the failing tests.**
  - `v2_xor_query_has_empty_payload`: `encode(V2/Xor10, 0xCC, [])` → `aa ec cc 00 00 62`.
  - `v2_checksum_covers_encrypted_payload`: `encode(V2/Xor10, 0xC1, [17 01])` →
    `aa ec c1 00 02 b2 a4 af`. With no encryption → `aa ec c1 00 02 17 01 71`.
  - `v1_query_and_set`: `encode(V1, 0xF2, [])` → `aa 01 f2 21 b6`; `encode(V1, 0xC1, [01])` →
    `aa 02 c1 01 21 87`; `encode(V1, 0x08, [])` → `aa 01 08 20 cc`.
  - `v2_decodes_and_decrypts`: `bb ec f2 00 06 a6 9e 99 a5 a6 b4 7b` → `Frame { app: Some(0xEC),
    command: 0xF2, payload: [03 3b 3c 00 03 11] }`. The payload is upstream's observed sample at
    socket :252-253.
  - `v2_legacy_header_cc_is_accepted`: the same frame with `cc` first and its checksum fixed
    (`cc ec f2 00 06 03 3b 3c 00 03 11 3e`, no encryption).
  - `v1_decodes`: `bb 07 f2 03 3b 3c 00 03 11 22 5b` → command `F2`, the six bytes.
    `cc 03 cc 17 01 21 cc` → command `CC`, `[17 01]`.
  - `split_chunks_reassemble`: every split of the V2 battery frame gives one identical frame.
  - `garbage_before_header_is_skipped`: `00 11` before a frame → one frame, `skipped() == 2`.
  - `bad_checksum_is_an_error_and_resyncs`: a frame with its last byte `+1` → one
    `BadChecksum`. The next valid frame still decodes.
  - `v1_zero_length_is_an_error`: `bb 00 …` → `ZeroLength`, then the decoder resyncs.
  - `v2_length_cap`: length `04 01` (1025) → `TooLong`, with no allocation of that size.
  - `variant_from_advert_bytes`: `[02 10]` → V2/Xor10; `[01 00]` → V1/None; `[03 00]` →
    `UnknownVersion(3)`; `[02 11]` → `UnknownEncryption(0x11)` (call 3).
  - proptest `roundtrip_any_payload`: for any variant and any payload up to 254 bytes, take the
    encoded frame, swap its `AA` for `BB`, fix the checksum (computed by the test from the
    documented formula), decode it, and get the payload back.
- [ ] **Step 2:** FAIL. **Step 3:** Implement, plus the fuzz target (first byte picks the variant,
  chunk lengths as in `galaxy_frame.rs`). **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Edifier frame codec (V1, V2, XOR)`.

### Task 5: dc-protocol: Edifier messages

Depends on Tasks 3 and 4.

**Files:** Create `crates/dc-protocol/src/edifier/messages.rs`; modify `edifier/mod.rs`.

**Interfaces:**
- `pub enum Request`:
  - queries: `DeviceFunctions`, `Firmware`, `DeviceState`, `NoiseControl`, `InEarDetection`,
    `GameMode`
  - sets: `SetNoiseControl(NoiseMode)`, `SetInEarDetection(bool)`, `SetGameMode(bool)`
- `pub fn Request::command(&self) -> u8` and `pub fn Request::payload(&self, variant: Variant, caps: &EdifierCaps) -> Result<Vec<u8>, MessageError>`.
  `SetNoiseControl` needs `caps.noise_group` on V2; with `None` it is
  `NotOnModel { what: "noise control" }`.
- `pub fn Request::frame(&self, variant, caps) -> Result<Vec<u8>, MessageError>`, through
  `frame::encode`.
- `pub enum AncMode { NoiseCancelling, Ambient, Off, Unknown(u8) }`, plus
  `NoiseMode::try_from(AncMode)`.
- `pub enum Message`:
  - `DeviceState { left: Level, right: Level, case: Option<Level>, charging: Option<bool> }`.
    `pub enum Level { Percent(u8), NotReported, OutOfRange(u8) }` (call 5).
  - `Battery { level: Level, charging: bool }` (`0xD0`, decoded, not used)
  - `NoiseControl { group: u8, mode: AncMode, has_level: bool }` (`0xCC` and `0xC1`)
  - `InEarDetection(Flag)` (`0xFB`, `0xFC`) and `GameMode(Flag)` (`0x08`, `0x09`), with
    `pub enum Flag { On, Off, Unknown(u8) }` (call 8)
  - `Firmware(String)` (`0xC6`)
  - `DeviceFunctions { len: usize }` (`0xD8`; the payload is dropped)
  - `Unknown { command: u8, len: usize }`
- `pub fn decode(frame: &Frame) -> Result<Message, MessageError>`.
- `pub enum MessageError { TooShort { what, len }, Empty { what }, NotOnModel { what } }`.

**Values.** Derived-upstream from config :64-111 (ids, modes), socket :209-313 (decode) and
:318-342 (set payloads).

- [ ] **Step 1: Write the failing tests.** Frames are V2 with XOR unless named; the bytes come from
  Task 4's table.
  - `init_queries_in_upstream_order`: the six queries' commands are `D8 C6 F2 CC FB 08` (socket
    :48-53).
  - `set_payloads`:
    - `SetNoiseControl(NoiseCancelling)` on V2 → `aa ec c1 00 02 b2 a4 af`; `Ambient` →
      `aa ec c1 00 02 b2 a7 b2`; `Off` → `aa ec c1 00 02 b2 a6 b1`.
    - On V1, `NoiseCancelling` → `aa 02 c1 01 21 87` (socket :325-326).
    - `SetInEarDetection(true)` → `aa ec fc 00 01 a4 37`; `false` → `aa ec fc 00 01 a5 38`.
    - `SetGameMode(true)` → `aa ec 09 00 01 a4 44`; `false` → `aa ec 09 00 01 a5 45`.
    - On V1, `SetInEarDetection(true)` → `aa 02 fc 01 21 c2`.
  - `device_state_upstream_sample`: `[03 3b 3c 00 03 11]` → left 59, right 60, case
    `NotReported`, charging `Some(false)` (socket :252-253, call 5).
  - `device_state_charging_with_case`: `[03 48 46 32 01 11]` → 72, 70, case 50,
    `charging: Some(true)`.
  - `device_state_short_and_partial`: `[03 3b]` → `TooShort`. `[03 3b 3c]` → case `None`,
    charging `None`. `[03 3b 3c 32]` → case 50, charging `None`.
  - `device_state_bad_bytes`: level `0x65` → `OutOfRange(0x65)`; charging `0x07` → `None`.
  - `noise_control_reply`: `CC [17 01]` → group `0x17`, `NoiseCancelling`. `C1 [17 02]` →
    `Ambient`. `CC [17 09]` → `Unknown(9)`. `CC [17]` → `TooShort`. `CC [17 01 05]` →
    `has_level: true` (socket :296-305).
  - `flags_are_exact`: `FB [01]` → `On`, `FC [00]` → `Off`, `08 [02]` → `Unknown(2)`, `09 []` →
    `TooShort`.
  - `firmware_joins_decimal_bytes`: `C6 [01 02 03]` → "1.2.3"; `[0a 00]` → "10.0"; `[]` →
    `Empty` (socket :307-313).
  - `battery_d0`: `D0 [c0]` → 64%, charging; `[80]` → `NotReported` (socket :280-293).
  - `unknown_command_keeps_len_only`: `48 [00]` → `Unknown { command: 0x48, len: 1 }`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Edifier messages`.

### Task 6: dc-core, dc-api: Edifier wiring and snapshot

Depends on Tasks 1 and 3. It can run in parallel with Tasks 2, 4 and 5.

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`Brand::Edifier`, doc "Edifier").
- Create: `crates/dc-api/src/edifier_snapshot.rs`.
- Modify, the shared files from the table:
  - `manager.rs`, `manager/supervisor.rs`, `snapshot.rs`, `lib.rs`, `pairing.rs`
  - `session/sony_v1.rs` and `session/galaxy.rs`: refuse `Setting::Edifier` with
    `ApiError::NotSupported`, as Galaxy did for Sony
- Modify, front-end arms only:
  - `dc-cli/src/pair.rs`: brand label "Edifier"
  - `dc-cli/src/main.rs`: `Setting::Edifier` in `confirmed_value`, through Task 9's helper; until
    then `Err("the device has no Edifier readings")` when `s.edifier` is `None`
  - `dc-app/src/view/device.rs`: `brand_label`
  - `dc-app/src/view/add.rs`: `art` is `Earbuds`, `tone` is `Neutral` (call 12)
  - `dc-app/src/view/galaxy/page.rs`: `Setting::Edifier(_)` joins the `Setting::Listening(_) | …`
    arm
- Modify: `docs/interface-requests.md`, one row: dc-core `Brand::Edifier`, plus the dc-api items
  below.

**Interfaces:**
- `pub struct EdifierReadings`:
  - `pub noise_control: Reading<WriteState<NoiseMode>>`
  - `pub in_ear_detection: Reading<WriteState<bool>>`
  - `pub game_mode: Reading<WriteState<bool>>`
  - `pub modes: &'static [NoiseMode]`: the modes the model offers, in its order (filled from the
    model, never from the device)
- `pub enum EdifierSetting { NoiseControl(NoiseMode), InEarDetection(bool), GameMode(bool) }`.
- Re-exported from the crate root: `EdifierReadings`, `EdifierSetting`, and `NoiseMode` as
  `EdifierNoiseMode`, so the Galaxy `NoiseControl` name does not clash.
- `DeviceSnapshot`:
  - `pub edifier: Option<EdifierReadings>`. It is `None` from `not_connected` and on every
    non-Edifier device. `make_stale` visits it.
  - No generic field is added for the modes: they are `EdifierReadings::modes`.
- `Setting::Edifier(EdifierSetting)`.
- `Kind::Edifier(&'static EdifierModel)`. In `Kind::of` it is checked after Galaxy and before
  Sony, by `is_edifier(&device.uuids)`. Its snapshot:
  - brand Edifier, class Earbuds, `parts` from the model
  - `settings: CliOnly`
  - `edifier: Some(…)`, every reading `Error(NotConnected)`
  - every Sony-only field
    `Unsupported { reason: "not on Edifier earbuds" }`
- `pub(crate) fn edifier_unreadable(s: &mut DeviceSnapshot, model: &EdifierModel, error: &ReadError)`,
  used by `Kind::unreadable` and `SessionKind::unreadable`.
- `SessionKind::Edifier { model: &'static EdifierModel }`.
  - `SessionKind::profile()` is replaced by
    `async fn open(&self, transport: &dyn Transport, addr: BtAddr) -> Result<Opened, TransportError>`,
    where `pub(super) enum Opened { Stream(Link), Gatt(GattLink) }`.
  - The Sony and Galaxy arms keep calling `open(addr, LinkProfile::Rfcomm { service })`. Edifier
    calls `open_gatt` with the `GattProfile` built from Task 3's constants.
  - `run` takes `Opened`. A Sony or Galaxy kind given a `Gatt` value, or the reverse, closes it
    and returns `SessionEnd::Closed`. That cannot happen; the arm exists so the match is
    exhaustive without a panic.
  - Until Task 7, `run` for Edifier waits on `commands` and refuses each one with
    `NotSupported { reason: "the Edifier session is not ported yet" }`.
- `pairing.rs` `recognise`: `Kind::Edifier(model)` →
  `Recognition::Model { name: model.name, brand: Brand::Edifier, support: Support::CliOnly }`.

- [ ] **Step 1: Write the failing tests.**
  - `edifier_spp_uuid_lists_as_x5_pro`: a paired device with `[EDIFIER_SPP_UUID]` → model
    "X5 Pro", brand Edifier, parts L/R/case, `CliOnly`, every Edifier reading `NotConnected`
    (device :28-33; call 1).
  - `edifier_has_no_sony_readings`: `listening`, `equalizer`, `dsee` and the rest are
    `Unsupported`.
  - `galaxy_is_matched_before_edifier`: a device that matches the Galaxy rules stays Galaxy even
    if it also lists the Edifier UUID; a device with only the Edifier UUID is Edifier. The
    existing Galaxy and Sony kind tests pass untouched.
  - `edifier_open_unsupported_is_unsupported`: on a transport with the default `open_gatt`, every
    Edifier reading of a connected X5 Pro is `Unsupported` with the default reason, and there is
    one open over 10 virtual minutes (call 11).
  - `sony_session_refuses_edifier_setting`: `Setting::Edifier(GameMode(true))` →
    `NotSupported`, and no byte is sent.
  - `recognise_edifier_after_pairing`: X5 Pro, `CliOnly`.
  - In `dc-app` `view/device.rs` tests: `brand_label(Brand::Edifier) == "Edifier"`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement, with exhaustive arms only. **Step 4:** PASS; the
  existing suites untouched; gates.
- [ ] **Step 5:** Commit `dc-api: Edifier kind, snapshot and settings (no session yet)`.

### Task 7: dc-api: the Edifier session, init and reads

Depends on Tasks 5 and 6.

**Files:**
- Create: `crates/dc-api/src/session/edifier.rs` (port header: socket and device, c7d169b),
  `session/edifier/values.rs`
- Modify: `session/mod.rs`, `manager/supervisor.rs` (the `Edifier` arm of `run` calls
  `run_edifier`), `testing.rs` (fixture headers)
- Create the fixtures, each with `provenance: derived-upstream`, `upstream: …`, `model: X5 Pro`,
  `address: 02:00:00:00:00:01`, `name: Pocket Buds`, `gatt-variant`, `gatt-uuids` and a `note`
  saying the values are synthetic:
  - `crates/dc-api/tests/fixtures/edifier_x5_pro_init_derived.txt` (V2, XOR)
  - `edifier_x5_pro_v1_init_derived.txt` (V1, no encryption, header `gatt-variant: 01 00`)
  - `edifier_not_x5_pro_derived.txt` (`gatt-uuids` is the service UUID only)
- Test: `session/edifier/tests.rs`

**Interfaces:**
- `pub(crate) async fn run_edifier(link: GattLink, model: &'static EdifierModel, clock: Clock, state: watch::Sender<DeviceSnapshot>, commands: mpsc::Receiver<SessionCommand>) -> SessionEnd`.
- Testing headers (`testing` feature only):
  - `model: X5 Pro` → `uuids: [EDIFIER_SPP_UUID]`
  - `gatt-variant: 02 10` → `RecordedTransport::gatt_peer(Some([02, 10]), uuids)`
  - `gatt-uuids: <uuid>[,<uuid>]`
  - `gatt-variant: none` means no manufacturer data
- Behaviour:
  1. Variant: `link.variant` through `Variant::from_bytes`. `None` uses `Variant::FALLBACK`, with
     one `info!` and no address.
  2. If `model_for_peer` finds no model, or the variant is unknown, set every Edifier reading,
     battery part and firmware to `Unsupported`, and send nothing (calls 1, 3).
  3. Send the six init queries in order. Then, for each reading, a reply within `REPLY_WAIT`
     (5 s) is a `Snapshot`; no reply is `Error(NoReply)`; any later report is `Live` (calls 5, 10).
  4. Apply the values as calls 5, 6, 8 and 9 say. A decode error is logged by command id and
     changes nothing (rule A9).
  5. `Refresh` sends `F2` and `CC` once. It never runs while an earlier refresh is in flight.
  6. When the link closes, `make_stale` runs, link `Lost`, and `SessionEnd::Dropped`. On
     `Close`, the session closes the link.

- [ ] **Step 1: Write the failing tests.** Each replays a fixture with `start_paused`.
  - `init_reads_battery_noise_flags_and_firmware`, on the V2 XOR fixture. Its replies are
    `F2 [03 48 46 32 00 11]`, `CC [17 01]`, `FB [01]`, `08 [00]`, `C6 [01 02 03]` and
    `D8 [01 02]`. Expected:
    - L 72, R 70, case 50, not charging
    - noise cancelling, in-ear on, game mode off, firmware "1.2.3"
    - all `Snapshot`, with no mismatch
    - derived-upstream: socket :48-53, :209-313; the frames are Task 4/5's, computed by hand.
  - `v1_variant_uses_v1_frames`: the same values over the V1 fixture.
  - `pushed_device_state_is_live`: an `F2` at 7000 ms → `Live` at 7000 ms (socket :45-47).
  - `unanswered_query_is_no_reply`: a fixture with no `FB` reply → in-ear `Error(NoReply)`, the
    rest read.
  - `peer_without_x5_pro_uuid_sends_nothing`: zero `out` lines matched, and every reading
    `Unsupported` with call 1's reason.
  - `unknown_variant_sends_nothing`: `gatt-variant: 03 00` → `Unsupported` with call 3's reason.
  - `missing_advert_falls_back_to_v1`: `gatt-variant: none` with V1 frames → the session reads
    (socket :62-66).
  - `noise_group_mismatch_is_invalid`: `CC [18 01]` → `Error(InvalidValue { what: "noise control group", raw: 0x18 })`.
  - `zero_level_is_not_reported_not_zero_percent`: `F2 [03 00 3c 00 00 11]` → left
    `Error(NotReported)` (rule A1).
  - `link_drop_makes_every_value_stale`: `disconnect-at-ms: 8000` → every value `Stale` since
    8000, link `Lost`.
  - `reopen_after_drop_reads_again`: after the backoff, a second `open_gatt` replays, and the
    values are `Snapshot` from the new link. No value from the old link stays current.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Edifier session init and reads`.

### Task 8: dc-api: confirmed Edifier writes

Depends on Task 7.

**Files:** Create `crates/dc-api/src/session/edifier/write.rs`; modify `session/edifier.rs`; add
the fixture `crates/dc-api/tests/fixtures/edifier_x5_pro_writes_derived.txt`.

**Interfaces:**
- `PendingWrite { setting: EdifierSetting, sent: Timestamp, read_back_sent: bool }`.
  It handles one write at a time, following call 7.
- Refusals, sent before any byte:
  - a noise mode not in `caps.noise_modes` → `ApiError::FeatureNotOnModel`
  - the last noise report had a foreign group → `ApiError::NotSupported { reason: "the buds reported a noise control group this model does not use" }`
  - the model lacks the flag → `FeatureNotOnModel`
  - a Sony or Galaxy setting → `NotSupported`
- While pending, the reading is `WriteState::Pending { requested, last_confirmed, since }`. It
  becomes `Confirmed` or `NotConfirmed { requested, last_confirmed }`.

- [ ] **Step 1: Write the failing tests**, on the writes fixture. Each write is `SET`, then the
  `QUERY`, then the replies.
  - `noise_write_confirmed_by_set_echo`: `aa ec c1 00 02 b2 a7 b2`, `aa ec cc 00 00 62`, in
    `bb ec c1 00 02 b2 a7 c3` → `Confirmed`, ambient.
  - `noise_write_confirmed_by_read_back`: no echo, in `bb ec cc 00 02 b2 a7 ce` → `Confirmed`.
  - `noise_write_other_value_is_not_confirmed`: the read-back reports noise cancelling →
    `NotConfirmed`, with the last confirmed value noise cancelling.
  - `write_timeout_is_not_confirmed`: no reply in 5 s → `NotConfirmed`, and nothing re-sent.
  - `in_ear_and_game_writes_confirmed`: `aa ec fc 00 01 a5 38`, then `aa ec fb 00 00 91`, in
    `bb ec fc 00 01 a5 49` → in-ear off `Confirmed`. Game mode on: `aa ec 09 00 01 a4 44`, then
    `aa ec 08 00 00 9e`, in `bb ec 09 00 01 a4 55` → `Confirmed`.
  - `second_write_waits_for_the_first`: the second SET is sent only after the first ends.
  - `write_before_init_is_held`: a write asked for at 0 ms is sent after the init replies.
  - `foreign_group_refuses_noise_write`: after `CC [18 01]` → `NotSupported`, and no byte is
    sent.
  - `link_drop_ends_pending_write_not_confirmed`: rule A5.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Edifier writes confirmed by report`.

### Task 9: dc-cli: Edifier status and settings

Depends on Task 8.

**Files:**
- Create: `crates/dc-cli/src/args_edifier.rs` (`EdifierChange`), `crates/dc-cli/src/render_edifier.rs`
- Modify:
  - `args.rs`: one `Edifier(EdifierChange)` line in `Change`
  - `main.rs`: one arm in `setting()`, plus `confirmed_value` through `render_edifier`
  - `render.rs`: one branch in `status_lines` and `settings_lines` when `s.edifier` is `Some`
  - `select.rs`: `settled` checks the Edifier readings, one call
- Test: `crates/dc-cli/tests/cli.rs` (new tests only)

**Interfaces:**
- `dc set <device> edifier noise-control off|anc|ambient`
- `dc set <device> edifier in-ear-detection on|off`
- `dc set <device> edifier game-mode on|off`
- None of these is a sensitive action under rule A4, so there is no confirmation prompt. The
  device has no find, ring, reset or firmware action in this plan.
- Status labels, stable for `watch`: `Noise control`, `In-ear detection`, `Game mode`. Battery and
  firmware keep their existing lines.
- Copy: unsupported shows the reason; not confirmed shows the existing
  `Not confirmed: still on <value>`, exit 3.

- [ ] **Step 1: Write the failing tests:**
  - `edifier_status_shows_every_reading_with_freshness`, on the Task 7 init fixture
  - `edifier_set_noise_control_confirmed`, on the Task 8 fixture
  - `edifier_set_not_confirmed_exits_3`
  - `edifier_not_ported_model_status_says_why`, on the Task 7 not-X5-Pro fixture
  - `sony_and_galaxy_status_output_unchanged`: the existing golden outputs, byte for byte
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-cli: Edifier status and settings`.

### Task 10: dc-app: the X5 Pro is listed, with no settings drawn

Depends on Task 7 (for the fixture). It can run in parallel with Tasks 8 and 9.

**Files:**
- Create: `crates/dc-app/tests/edifier.rs`, and `crates/dc-app/tests/fixtures/edifier_x5_pro_init_derived.txt`
  (a copy of the Task 7 fixture, header noting the copy)
- No production code beyond Task 6's arms. If the rig needs a change, stop and raise it; do not
  add a screen.

- [ ] **Step 1: Write the tests**, modelled on `tests/sony_v2.rs`:
  - `an_edifier_page_shows_no_writable_controls_and_the_notice`: "Pocket Buds" is listed; the
    notice "Settings for this model aren't in the app yet; use the `dc` CLI" appears once; there
    are no switches or sliders.
  - `an_edifier_page_still_shows_what_the_session_read`: L 72, R 70 and case 50 are drawn.
  - `an_edifier_device_is_labelled_edifier_x5_pro`.
- [ ] **Step 2:** Run them. They should pass on Task 6's arms. If one fails, the fix is a match
  arm, never a new screen.
- [ ] **Step 3:** Gates. Commit `dc-app: list the Edifier X5 Pro with readings only`.

### Task 11: docs

Depends on Tasks 9 and 10.

- [ ] `docs/brands.md`: the Edifier row becomes `Supported (Untested)`, with transport "GATT (BLE),
  LE control peer; Linux only". Models: X5 Pro, in `dc`, listed in the app with readings only.
- [ ] `docs/devices.md`: an X5 Pro row (`Earbuds | Edifier | X5 Pro | 🟡 | — | —`, "not tested on
  hardware; controls in `dc` only"), and the Task 12 checklist.
- [ ] `docs/upstream-sync.md`:
  - An `edifierBuds` row at `c7d169b`, covering `edifier/*.rs`, `session/edifier*.rs`,
    `edifier_snapshot.rs`, `bluez_gatt.rs`, `args_edifier.rs` and `render_edifier.rs`.
  - A `socketByGatt.js` row for the BlueZ GATT backend.
  - Deviation rows for calls 1, 2 (one try per open), 3, 4, 5, 6, 7, 8 and 9.
- [ ] `docs/m1-follow-ups.md`, an Edifier group:
  - EQ once a byte layout is known
  - an Edifier-aware `dc record` scrubber
  - Windows and macOS GATT
  - more models as upstream adds them
  - app screens after a mock
- [ ] `CHANGELOG.md`: add an `## Unreleased` section above `## 0.1.0` if none exists, with one
  line: "Edifier X5 Pro in `dc` (battery, noise control, in-ear detection, game mode, firmware)
  over Bluetooth LE on Linux; not tested on hardware."
- [ ] Commit `docs: Edifier X5 Pro`.

### Task 12: hardware check on an X5 Pro (an owner or contributor with the buds)

This task is not for an agent. It runs on Linux, with the X5 Pro paired for audio.

- [ ] **Transport.**
  - Does `dc status` find the LE peer: by manufacturer data, or by the tail-plus-UUID fallback?
  - How long does it take?
  - Does it work while a phone is also connected?
  - What do the manufacturer data's last two bytes read: is the device V2/XOR as upstream says?
- [ ] **Reads.** Check battery L/R/case against the case LEDs or the vendor app. Take the buds out
  and back, and see a `Live` change. Check the firmware string format.
- [ ] **Writes.** For each setting, `dc set` and note:
  - Does a SET echo arrive?
  - Does the read-back answer?
  - Is the result `Confirmed`? (call 7)
- [ ] **Link drop.** Put the buds in the case and see every value turn stale. Take them out and
  see them reconnect.
- [ ] **Privacy.** Under `--trace-frames`, check that no address or name appears in the log
  without that flag.
- [ ] **Observed fixture.** Commit the recording as `edifier_x5_pro_observed.txt`, with
  `provenance: observed`, firmware, OS and date. Add one replay test, and mark the X5 Pro
  ✅ Verified (Linux).

## Task order and parallelism

- Tasks 1, 3 and 4 have no dependencies. Run them in parallel.
- Task 2 needs 1. Task 5 needs 3 and 4. Task 6 needs 1 and 3.
- Task 7 needs 5 and 6. Task 8 needs 7. Tasks 9 and 10 need 8 and 7 respectively. Task 11 needs
  9 and 10.
- Task 2 (BlueZ) is needed only for the hardware check, so it can land any time before Task 12.
