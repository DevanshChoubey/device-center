# M3: Windows and macOS transports Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the owner's WH-1000XM4 lists, connects, reports battery, switches listening mode and survives disconnect and reconnect on Windows and macOS through the existing `Transport` seam, with a runnable test build from every track PR and 0.2.0 packages (.zip, .dmg) marked Verified only for what the owner checked on hardware.

**Architecture:** two new crates, `dc-transport-windows` (WinRT, no `unsafe`) and `dc-transport-macos` (IOBluetooth on one run-loop thread, the only `unsafe` crate), each split into pure modules tested on every OS and a thin `cfg(target_os)` `sys` layer that no test calls. They expose a raw API with their own types, and `dc-transport` adapts it to `Transport` in cfg-free `winrt.rs` and `iobluetooth.rs` (no dependency cycle). `dc-api` stops choosing the OS and calls one new function, `dc_transport::system_transport()`.

**Tech Stack:** Rust 1.100; `windows` 0.62.2 with `windows-future`/`windows-collections` 0.3.2; `objc2` 0.6.5, `objc2-foundation`/`objc2-core-foundation`/`objc2-io-bluetooth`/`objc2-core-bluetooth` 0.3.2, `block2` 0.6.2; `tracing-subscriber` 0.3.23 (dc-cli only); existing tokio, thiserror, tracing, proptest.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md` (§4.2, §5.3, §5.4, §6, §7, §8 M3), read with `docs/engineering-rules.md`.

## Global Constraints

- Rust 2024, toolchain `1.100` (`rust-toolchain.toml`); the workspace lint set is binding.
- `unsafe` only in `dc-transport-macos` (B1). Every `unsafe` block has a `// SAFETY:` comment, and
  the safe wrapper is the only public surface.
  - `dc-transport-windows` uses `[lints] workspace = true` (`unsafe_code = "forbid"`).
  - `dc-transport-macos` copies the workspace lint table verbatim except
    `unsafe_code = "deny"`, and adds `unsafe_op_in_unsafe_fn = "deny"`,
    `clippy::undocumented_unsafe_blocks = "deny"` and `clippy::multiple_unsafe_ops_per_block =
    "deny"`.
  - Only `src/sys/mod.rs` there carries `#![allow(unsafe_code, reason = "IOBluetooth FFI")]`.
- Library crates: no `unwrap`/`expect`/`panic!`/`unreachable!`/`todo!`, no panicking
  indexing/slicing/arithmetic on outside data (B2). Errors are `thiserror` enums (B3). Every
  public item is documented (B6).
- No `_ =>` over our enums (A3). A `match` over a foreign `#[non_exhaustive]` enum or an open OS
  integer code uses `#[expect(clippy::wildcard_enum_match_arm, reason = "...")]` (as `bluez.rs`
  does) or ends with an explicit `other =>` arm that keeps the raw value.
- No `f32`/`f64` arithmetic (A8).
  - CoreFoundation APIs that take `CFTimeInterval` are avoided: `CFRunLoop::run()`, never
    `run_in_mode(.., seconds, ..)`.
  - Timeouts are tokio timers on the async side.
- Bounded channels everywhere (D2): `Link` 64 each way, `events()` 16, the macOS command queue 64.
  A full events queue drops the event; a full command queue answers `TransportError::Timeout`.
  Nothing blocks a run-loop or UI thread.
- Every `open` is cancellable (D4). Dropping the future, or either half of the `Link`, closes the
  OS channel: Windows calls `IAsyncInfo::Cancel` and `StreamSocket::Close`, macOS calls
  `closeChannel`. Every awaited WinRT operation is wrapped in W3's `CancelOnDrop`, because dropping a WinRT future does **not** cancel it: `windows-future` 0.3.2
  `AsyncFuture` has no `Drop`.
- No address or device name in any log, error text or panic message (D7). The test address
  `02:00:00:00:00:01` must never appear in captured output (E8).
- Tests never touch Bluetooth (E5).
  - Pure modules are un-gated and run on Linux, Windows and macOS CI.
  - `sys` modules have no unit tests; the hardware checklist covers them.
  - On macOS, an IOBluetooth call from a binary without `NSBluetoothAlwaysUsageDescription`
    aborts the process under TCC, so a test that reached `sys` would crash the runner.
- Provenance (A6) next to every expected value: `derived-doc` with URL and "read 2026-11-30" for
  Microsoft, Apple, BlueZ and Bluetooth SIG sources; `pending` where the doc does not say.
- Licences (B7): `windows*` MIT OR Apache-2.0; `objc2`, `objc2-foundation` and `block2` MIT;
  `objc2-core-foundation`, `objc2-io-bluetooth`, `objc2-core-bluetooth` and `dispatch2` Zlib OR
  Apache-2.0 OR MIT; `tracing-subscriber` MIT. All are in `deny.toml`'s allow list. The two new
  workspace crates get GPL-3.0-or-later exceptions by name.
- Gates per task: `cargo fmt --check`; `cargo clippy --workspace --all-targets --all-features --
  -D warnings`; `cargo nextest run --workspace`; `cargo deny check`.
  - Locally, also run the cross-check clippy for the track's target (see Cross-compile findings).
  - CI runs the full gates on every PR.

## Review Focus

1. **A device without a Device ID record, or SDP not yet cached** (Windows `SdpRecords` empty
   before the first uncached query). Expected: the listing re-queries once uncached and only then
   returns `modalias: None`, and the device shows "model not recognised". A wrong-model match is
   never shown.
   Pinned by W2 `device_id_absent_is_none`, W3 `listing_requery_rule`.
2. **The device powers off mid-link.**
   - On Windows the read completes with zero bytes or an error. On macOS `rfcommChannelClosed`
     fires.
   - Expected: `Link::rx` yields `None` within one read, every value turns stale (dc-api,
     already tested), and no write is queued or resent.
   - Pinned by M2 `close_ends_the_receiver`, W4a `read_outcome_maps_eof_and_errors` and
     `every_link_end_closes_both_halves`, M4a `either_link_half_dropping_closes_the_channel` and
     `power_off_ends_rx_while_the_writer_runs` (the real writer loop with its sender clone).
3. **A burst larger than the `Link` queue while dc-api is slow** (macOS). Expected: the link
   closes and reconnects. It never blocks the run loop and never delivers a frame with bytes
   missing. Pinned by M2 `overflow_ends_the_receiver_after_the_queued_frame`.
4. **Bluetooth off, or permission denied.**
   - Expected: the manager still starts (`new()` fails only on a missing adapter, Calls made
     item 13). `dc list` prints exactly `Cannot list paired Bluetooth devices: Bluetooth error:
     the Bluetooth adapter is switched off` or `Cannot list paired Bluetooth devices: Bluetooth
     error: device-center is not allowed to use Bluetooth; allow it in the system's privacy
     settings` and exits 1. It never shows an empty device list as if no device were paired. An
     open refused mid-session is tried once and shown with its reason, never retried in a loop.
   - Pinned by W1 `bluetooth_error_codes_map`, W3 `radio_states_map`, M1 `authorization_maps`,
     S0 `open_permission_denied_is_tried_once_and_shows_why` and
     `a_connected_event_allows_exactly_one_more_open`, S1 `start_maps_unsupported_to_not_supported`.
5. **An address or OS device path in error output.** Expected: masked everywhere.
   Pinned by S1 `sanitize_masks_dash_form`, W1 `os_errors_are_numeric`, S3
   `log_never_prints_address_or_name`.

---

## Context for every task

**Architecture in detail:**
- Two new crates hold the OS code.
  - `dc-transport-windows`: WinRT through the `windows` crate. No `unsafe` is needed, so it
    keeps the workspace `forbid`.
  - `dc-transport-macos`: IOBluetooth through `objc2-io-bluetooth`, on one run-loop thread
    bridged to tokio. It is the only crate with `unsafe`.
- Each crate has two layers:
  - Pure modules that compile and are tested on every OS: address and UUID conversion, error
    mapping, the SDP parser, the run-loop bridge, link sinks.
  - A thin `sys` layer behind `cfg(target_os)` that makes the OS calls. No test calls `sys`
    (E4, E5).
- The OS crates do not depend on `dc-transport`. Its trait and types would make a cycle, since
  `dc-transport` re-exports the backends. Each crate exposes a small raw API (`RawDevice`,
  `RawLink`, `RawEvent`, a typed error).
- `dc-transport` depends on both OS crates on every target. They are cheap off their own OS: their
  `windows` and `objc2` dependencies are target-gated inside them.
  - It adapts the raw API to `Transport` in `winrt.rs` and `iobluetooth.rs`. The mapping
    functions there are cfg-free and tested on Linux.
  - Only the transport structs are `cfg(target_os)`.
- `dc-api` stops choosing the OS. It calls one new function, `dc_transport::system_transport()`.

**Crate versions (checked on crates.io 2026-11-30):**
- Rust 1.100.
- Windows:
  - `windows` 0.62.2, the newest on crates.io on 2026-11-30, with `windows-future` 0.3.2 and
    `windows-collections` 0.3.2.
  - `windows-core` has a 0.100.0 release, but `windows` itself is still at 0.62.2, so the 0.62
    family is used.
- macOS:
  - `objc2` 0.6.5, `objc2-foundation` 0.3.2 and `objc2-core-foundation` 0.3.2.
  - `objc2-io-bluetooth` 0.3.2 and `objc2-core-bluetooth` 0.3.2.
  - `block2` 0.6.2.
- Every other crate is already in the workspace: tokio, thiserror, tracing and proptest.
- `tracing-subscriber` 0.3.23 is added to `dc-cli` only (MIT).

Rules: `docs/engineering-rules.md`, especially A1, A3, A6, B1–B8, C1, C3, C8, D1, D4, D5, D7, E2, E4,
E5 and E8. Templates: the M0+M1 and M2 plans.

**Builds on:** `origin/m2-app` at `f7daaf3`, after `m2-release` merged into it (PR #20). It
has `Transport::forget` and `scripts/package-release.sh`. The plan was first written against
`162b5c7`. `162b5c7..f7daaf3` does not touch `manager.rs`, `supervisor.rs`, `sony_v1.rs` or
`start.rs`, so the `src` line references below hold for both (re-review N8).
- Execution starts on the integration branch **`m3`**, cut from `origin/m2-app` at `f7daaf3`.
  `m2-release` is already in it, so S2, W5, M5 and R1 have nothing more to wait for.
- `m3` merges into `main` after 0.1.0 ships and after R2.

**Branches and commits:**
- S0 lands on `m3` first, then S1.
- The tracks then branch from `m3` as `m3-windows` and `m3-macos`, one draft PR per task into
  `m3`. `ci.yml` runs on every `pull_request` with no branch filter, and the test-build workflows
  filter by path only, so PRs into `m3` get every gate and test build.
- **Before R1, merge `main` into `m3`** (Task S4). R1 and the tag then follow the R1 header.
- Commit with `git commit -s` (the CI `dco` job) as DevanshChoubey, with no other trailer.

**Not in this plan:**
- **GATT (decided by the owner).** The spec's M3 line says "RFCOMM and GATT", but `LinkProfile`
  has only `Rfcomm`, no model uses GATT, and Linux has no GATT backend either. GATT is deferred
  until a device needs it, and then lands on all three OSes at once.
- **L2CAP.** No `LinkProfile::L2cap` exists, so the spec's `Unsupported { reason: "L2CAP not
  available on Windows" }` has no code path yet. It is written when AirPods (M6) adds the
  variant. `TransportError::Unsupported` (Task S1) is the variant it will use.
- **Desktop vibrancy (decided).** Windows 11 and macOS vibrancy and the "Translucent, blurred"
  window material are a later app task, mock first (F6).
- **Intel macOS (decided).** 0.2.0 ships Apple Silicon (`aarch64-apple-darwin`) only. The
  `x86_64-apple-darwin` CI cross-check stays.
- **Inno Setup installer (decided).** Windows 0.2.0 ships as a `.zip` only. Notarisation is out
  too (§7: ad hoc signing).

## Calls made in this plan (owner to check)

1. **The OS crates expose a raw API, and `dc-transport` adapts it.** This is the only layout that
   keeps "re-exported by `dc-transport`" (§5.3) without a dependency cycle. The public paths are
   `dc_transport::winrt::WinRtTransport` and `dc_transport::iobluetooth::MacTransport`, each
   behind `cfg(target_os)`. `dc-api` reaches them only through `dc_transport::system_transport()`.
2. **Modalias comes from the SDP Device ID record** (service class 0x1200, attributes
   0x0201–0x0205), formatted exactly as BlueZ's `bt_modalias`.
   - This is required: `dc_protocol::model::match_device` answers `NeedsModalias` when the
     modalias is `None`, so without it the XM4 is "model not recognised" on both OSes.
   - Windows hands us raw SDP records (`BluetoothDevice.SdpRecords`), so `dc-transport-windows`
     gets a pure, fuzzed SDP parser.
   - macOS hands us parsed records (`IOBluetoothSDPServiceRecord.getAttributeDataElement`).
   - If a device publishes no Device ID record, the modalias stays `None` and the device shows
     as not recognised, never with a guessed model (A1).
3. **New `TransportError` variants:**
   - `Unsupported { reason: &'static str }`: macOS cannot unpair; the radio lacks classic
     Bluetooth.
   - `PermissionDenied`: Windows consent or policy; macOS privacy settings.
   - `dc-api` maps `Unsupported` to `ApiError::NotSupported { reason }`. An open refused with
     either variant is tried once per connection and shown with its reason (Task S0).
4. **macOS Forget is `Unsupported` (decided by the owner: the action stays).** IOBluetooth has
   no public unpair call; the bindings offer only `removeFromFavorites`, which is not an unpair.
   The Forget button stays on macOS; after the confirmation it shows the honest reason, which
   sends the user to System Settings. No front-end change is needed.
5. **OS error text is numeric only.**
   - `Os(..)` messages from the new backends are built from HRESULT, `BluetoothError` or
     `IOReturn` codes, never from OS strings, which can embed device ids that contain the address
     (D7).
   - `sanitize` moves out of `bluez.rs` and also masks the dash form `AA-BB-CC-DD-EE-FF` (macOS).
6. **macOS receive overflow closes the link.** The IOBluetooth callback runs on the run-loop
   thread, which must not block, and dropping bytes would desync the Sony framing (A8). So a full
   `Link::rx` closes the channel. `dc-api` then shows the link as lost and reconnects, and every
   value turns stale.
7. **Contract parity with BlueZ:**
   - a 10 s open limit;
   - read chunks of at most 1024 bytes;
   - `Link` channels of capacity 64;
   - `events()` subscribers of capacity 16 that drop events when full;
   - `paired_devices` sorted by address, with UUIDs sorted and deduplicated.
8. **The test builds are the release scripts.**
   - Each track's PR workflow runs the same packaging script the release uses, so a test build
     is the release artifact for that commit.
   - R1 folds the two PR workflows into `release.yml`.
9. **Diagnostics are `dc` output plus a new `--log <LEVEL>` option** (Task S3).
   - `tracing` output goes to stderr. The device is named by its short id.
   - At `debug`, each listed device's modalias, service UUIDs and match result are logged. None
     of them is personal data, and the name and address never are.
   - The app writes no log in M3. The owner diagnoses with `dc`.
10. **The Windows address byte order is `pending` (decided: it stays `pending` until W-2).**
    - `BluetoothDevice.BluetoothAddress` is documented only as "the device address" (`UInt64`).
      `BLUETOOTH_ADDRESS_STRUCT` gives no byte order either.
    - We use the most significant byte first, so `0x0000_0200_0000_0001` is `02:00:00:00:00:01`.
    - Behaviour does not depend on it: the address is read from the OS and handed back to it
      unchanged. Only the device-id hash differs if the order is wrong, and the hash is never
      compared across OSes.
    - Hardware step W-2 confirms it.
    - **Also `pending` (W-6): the protection level of `StreamSocket.ConnectAsync`.** The
      two-argument overload is used. Microsoft's page
      (<https://learn.microsoft.com/en-us/uwp/api/windows.networking.sockets.streamsocket.connectasync>,
      read 2026-12-01) does not say which level it uses for RFCOMM. W-6 records the negotiated
      `RfcommDeviceService.ProtectionLevel` against `MaxProtectionLevel` on the XM4.
11. **`start_system_is_not_supported_off_linux` stops running on CI** (Task S1; **accepted by
    the owner**). Its cfg narrows from "not Linux" to "not Linux, Windows or macOS", with the
    assertion unchanged, because on the Windows and macOS runners it would now open the real
    Bluetooth stack (E5). Per-OS start tests (`linux_starts_bluez`, `windows_starts_winrt`,
    `macos_starts_iobluetooth`, through `system_backend()`) and the pure
    `start_maps_unsupported_to_not_supported` take its place on every runner.
12. **Test builds come first in each track.** W5 and M5 need only S1 and S2, so each runs as the
    track's second task. From then on every track PR uploads a runnable build. Hardware gates:
    HW-W after W3 (Device ID record in `SdpRecords`), HW-W2 after W4b (link and events), HW-M0
    after M2b (callbacks on our run-loop thread, before M3), HW-M after M4b (link and events).
    S4 (merge `main` into `m3`) waits for HW-W2 and HW-M, and R1 waits for S4.
13. **Backend start fails only when there is no adapter at all.** `WinBluetooth::new` and
    `MacBluetooth::start` check nothing that the user can fix at run time (radio off, permission,
    no classic support): those come back from `paired_devices`, `open` and `forget`, so the app's
    one-shot `Boot::start` keeps a running manager and recovers once the user fixes them, as on
    Linux where `BluezTransport::new` does not check the adapter either.
14. **Other settled rulings.** Minimum versions are Windows 10 22H2 and macOS 11; only setups the
    owner tested count as verified (R2). `m2-release` is already in `m3`: it merged into `m2-app` at f7daaf3, which `m3` is cut from. The Windows
    app builds with the GUI subsystem: no console window. The macOS bundle id is
    `me.devanshchoubey.device-center` (permanent for privacy grants).


---

## File structure

| Path | Task | Responsibility |
| --- | --- | --- |
| `crates/dc-transport/src/redact.rs` | S1 | `sanitize` (moved from `bluez.rs`, dash form added) |
| `crates/dc-transport/src/modalias.rs` | S1 | `modalias_from_pnp` (moved from `bluez.rs` `modalias_string`) |
| `crates/dc-transport/src/system.rs` | S1 | `system_transport()`: the OS's transport, or `Unsupported` |
| `crates/dc-transport/src/winrt.rs` | S1 → W1, W3, W4a, W4b | Adapter: `WinError`/`RawDevice` mapping, `WinRtTransport` |
| `crates/dc-transport/src/iobluetooth.rs` | S1 → M1, M3, M4a, M4b | Adapter: `MacError`/`RawDevice` mapping, `MacTransport` |
| `crates/dc-transport/src/link.rs` | S0 | `TransportError::{Unsupported, PermissionDenied}`, `PERMISSION_DENIED` |
| `crates/dc-api/src/{manager.rs,manager/supervisor.rs,session/sony_v1.rs}` | S0 | Refused-open state |
| `crates/dc-api/tests/manager/{lifecycle.rs,forget.rs}` | S0 | Tests for the refused state and Forget (existing `Scripted` double) |
| `crates/dc-transport/Cargo.toml`, `src/lib.rs` | S1 | Deps on both OS crates; module declarations |
| `crates/dc-api/src/manager/start.rs` | S1 | `start_system` via `system_transport()` |
| `crates/dc-api/src/manager.rs` | S3 | One debug line per listed device |
| `crates/dc-transport-windows/**` | S1 → W1–W4b | WinRT backend |
| `crates/dc-transport-macos/**` | S1 → M1–M4b | IOBluetooth backend (incl. M2b probe example and `build.rs`) |
| `Cargo.toml`, `Cargo.lock`, `deny.toml` | S1 (S3: lock) | Workspace deps, every new crate version, licence exceptions |
| `.github/workflows/ci.yml` | S1 | Cross-target clippy, FFI lint parity |
| `scripts/check-ffi-lints.sh` | S1 | The macOS lint table equals the workspace's but for the unsafe lines |
| `scripts/stage-release.sh`, `scripts/package-release.sh` | S2 | Shared staging; tar packaging calls it |
| `crates/dc-cli/src/{args.rs,main.rs,app.rs}`, `crates/dc-cli/Cargo.toml` | S3 | `--log <LEVEL>` |
| `docs/m3-hardware-checklist.md` | S3 | The owner's checklist (content in the last section) |
| `fuzz/Cargo.toml`, `fuzz/fuzz_targets/windows_sdp.rs` | W2 | SDP fuzz target |
| `crates/dc-app/src/main.rs` | W5 | `windows_subsystem = "windows"` |
| `scripts/package-windows.sh`, `.github/workflows/test-build-windows.yml` | W5 | .zip test build |
| `crates/dc-cli/build.rs`, `packaging/macos/Info.plist.in` | M5 | Usage string for `dc` and the .app |
| `scripts/package-macos.sh`, `.github/workflows/test-build-macos.yml` | M5 | .app in .dmg test build |
| `.github/workflows/release.yml`, `scripts/write-checksums.sh` callers, `CHANGELOG.md`, `README.md`, `docs/devices.md`, `version` in every `crates/*/Cargo.toml` | R1, R2 | 0.2.0 |

After S1 the tracks touch disjoint files:
- **Windows:** `crates/dc-transport-windows/**`, `crates/dc-transport/src/winrt.rs`, `fuzz/**`,
  `crates/dc-app/src/main.rs`, `scripts/package-windows.sh` and
  `.github/workflows/test-build-windows.yml`.
- **macOS:** `crates/dc-transport-macos/**`, `crates/dc-transport/src/iobluetooth.rs`,
  `crates/dc-cli/build.rs`, `packaging/macos/**`, `scripts/package-macos.sh` and
  `.github/workflows/test-build-macos.yml`.
- **Neither track touches** `Cargo.lock`, `deny.toml`, `ci.yml` or `lib.rs`. If a track finds it
  needs a new crate or feature, it files `docs/interface-requests.md` (C8) and the coordinator
  adds it on `m3`.

---

### Task S0 (shared, first): `Unsupported`/`PermissionDenied` and the refused-open state

Review finding C1: returning `Exit::Gone` for these errors makes the manager respawn the
supervisor at once (`upsert` spawns whenever `device.connected && !entry.supervised`), so the open
repeats in a tight loop with no backoff. This task adds a **refused** state instead. It lands before
S1, because S1's backends return these errors.

**Files:**
- Modify:
  - `crates/dc-transport/src/link.rs` (the two variants);
  - `crates/dc-api/src/manager.rs` (`Entry`, `error_kind` :226-234, `forget` :506-544 and its
    doc comment's Refusals list, the main loop :600-635 (including the event-stream `None` arm
    :624-628), `relist` :655-700, `upsert` :721-780, `Control` :260-269, the `Control` match in
    `session_of` :570-583, the `join_next` arm :607-617 and the `Supervisors` type :588);
  - `crates/dc-api/src/manager/supervisor.rs` (`Exit` :114, `open_failed` :236-264, `run`'s
    return value, `finish` and its exit-state mapping :353-385);
  - `crates/dc-api/src/session/sony_v1.rs` (beside `unreadable` :158);
  - `crates/dc-api/src/lib.rs` (re-exports `REFUSAL_RETRY_HINT` and `EVENTS_CLOSED_HINT`).
- Test: `crates/dc-api/tests/manager/lifecycle.rs`, `crates/dc-api/tests/manager/forget.rs`, and
  `crates/dc-api/tests/manager/helpers.rs`. `Scripted` gains `pub list_error:
  Mutex<Option<TransportError>>`; while it is set, every listing fails with it. It also gains
  `pub(crate) fn close_events(&self)`, which drops every injected sender so the manager's event
  stream ends.

**Interfaces:**
- Produces in `dc_transport`:
  - `TransportError::Unsupported { reason: &'static str }`, Display `"{reason}"`.
  - `TransportError::PermissionDenied`, Display `"device-center is not allowed to use
    Bluetooth; allow it in the system's privacy settings"`. The text is also `pub const
    PERMISSION_DENIED: &str` in `link.rs`, so dc-api can carry it as a `&'static str`.
- Produces in `dc-api` (crate-private, named so W/M tasks and reviewers can find them):
  - `fn refusal(error: &TransportError) -> Option<&'static str>`, an exhaustive match:
    `Unsupported { reason }` → `Some(reason)`, `PermissionDenied` → `Some(PERMISSION_DENIED)`,
    every other variant → `None`.
  - `enum Exit { Shutdown, Gone, Refused(&'static str) }`. `open_failed` returns
    `Err(Exit::Refused(r))` when `refusal(&error)` is `Some(r)`, after `debug!(error =
    error_kind(&error), "the OS refused the open; not retried until the device reconnects")`.
  - `supervisor::run` returns `(DeviceId, watch::Sender<DeviceSnapshot>, Option<&'static str>)`;
    the third value is the refusal, if any.
  - `Entry.refused: Option<&'static str>`. Set when a supervisor ends with a refusal. **While it
    is `Some`, `upsert` never spawns a supervisor.** It is cleared, and the next listing may
    spawn exactly one supervisor, in exactly two cases (re-review N4):
    - a `TransportEvent::Connected(addr)` arrives for that entry's address;
    - a listing reports the device `connected: false`, so a later `true` is a new connection.

    - **a listing succeeds after the previous listing failed** (round-2 ruling R2-1). Then
      every entry's `refused` is cleared before `upsert` runs. On macOS `paired_devices` checks
      authorization first, so it fails while access is denied and succeeds once the user grants
      it. Granting access while the headphones stay connected therefore retries the open once,
      with no power-cycle. The run loop keeps `listing_failed: bool`, set from each `relist`
      result including the first one, and passes it to `relist` as `recovering`.

    `TransportEvent::Changed` does **not** clear it. Windows and BlueZ send `Changed` on any
    property update (name, battery, RSSI), and a refusal must not buy an open attempt each time.
  - While `refused` is `Some` there is no supervisor, so `upsert` keeps `link` following the OS
    with `os_link` (as it does for unsupervised kinds), **while the event stream is open**. When the listing reports the device
    disconnected, it also sets the readings with `unreadable(.., &ReadError::NotConnected)`, so
    the refusal text never outlives the connection it described (A1).
  - **Event stream closed** (round-2 ruling R2-2). A refused device has no supervisor, so once
    `events_open` is false nothing relists it, and a `Connected` link would be a guess that
    outlives the truth (A1). So:
    - the `None` arm (:624-628) marks every refused entry before it `continue`s;
    - `upsert`, given `events_open == false`, does the same for any refused entry it sees.

    "Marks" means three things. `link` becomes `LinkState::NotConnected { last_seen:
    Some(now) }`. Each reading `unreadable` sets becomes `Reading::Unsupported { reason:
    format!("{refused} {EVENTS_CLOSED_HINT}") }`. And `refused` stays set, so no open happens
    either.

    `pub const EVENTS_CLOSED_HINT: &str = "device-center stopped receiving Bluetooth connection
    events, so it cannot tell whether this device is connected; restart device-center to check
    again."` `relist` and `upsert` take `events_open: bool`.
  - **Retry hint in the refusal text** (R2-1). `sony_v1::refused` writes `format!("{reason}
    {REFUSAL_RETRY_HINT}")`, where `pub const REFUSAL_RETRY_HINT: &str = "If this stays after you
    fix it, switch the headphones off and on to try again."`. `Control::Refused` and
    `ApiError::NotSupported` keep the plain `&'static str` reason. `dc list`'s listing error is
    unchanged.
  - `Control::Refused(&'static str)`: `set` and every other request needing a session answer
    `ApiError::NotSupported { reason }` while it holds. Where it is set and read (re-review N5):
    - **Set** in two places that write the same value. The first is `finish` in the supervisor:
      `set_control(match exit { Exit::Refused(r) => Control::Refused(r), Exit::Gone |
      Exit::Shutdown => Control::Idle })`, with no window in which `set` sees `Idle`. The second
      is the `join_next` arm (:607-617). That arm now matches
      `Ok((id, state, refused))`, sets `entry.refused = refused`, and sets `entry.control` to
      `refused.map_or(Control::Idle, Control::Refused)`. Today the arm writes `Control::Idle`
      unconditionally, which would hide the refusal. `type Supervisors` (:588) becomes
      `JoinSet<(DeviceId, watch::Sender<DeviceSnapshot>, Option<&'static str>)>`.
    - **Cleared** back to `Control::Idle` wherever `refused` is cleared: the `Connected` event,
      the disconnected listing and the recovered listing above. The shutdown loop (:643-645) sets `Idle` as today.
    - **Read** in `session_of` (:579-583), which gains the arm
      `Control::Refused(reason) => Err(ApiError::NotSupported { reason })`. `set` (:459) goes
      through `session_of`, so without this arm `set` answers `NotConnected` and
      `open_unsupported_is_tried_once_and_shows_why` fails.
  - On `Exit::Refused(reason)` the snapshot shows the truth. `link` is `LinkState::Connected {
    since }`, because the OS does report it connected. `sony_v1::refused(s, model, reason)` sets
    every reading that `unreadable` sets to `Reading::Unsupported { reason:
    format!("{reason} {REFUSAL_RETRY_HINT}") }`. Features not on the model keep their existing
    `unsupported(..)` text.
  - `finish`'s `(LinkState, Exit)` match (supervisor.rs :361-381) is exhaustive today. It gains
    these explicit arms, with no `_ =>` (A3):
    - `(LinkState::Connected { since }, Exit::Refused(_)) => LinkState::Connected { since }`;
    - `(LinkState::Connecting | LinkState::Reconnecting { .. } | LinkState::Lost { .. } |
      LinkState::NotConnected { .. }, Exit::Refused(_)) => LinkState::Connected { since: now }`.
      An open is only tried while the OS lists the device connected, and the OS refused it
      rather than failing to reach it.

    After the match, `if let Exit::Refused(reason) = exit { kind.refused(s, reason) }` runs in
    place of the `busy` `unreadable` call, so the readings always show the refusal. Front ends already
    render `Reading::Unsupported { reason }`, so the reason reaches `dc status` and the app with
    no front-end change.
  - `error_kind`: `Unsupported { .. } => "unsupported"`, `PermissionDenied => "permission
    denied"`.
  - `forget`: `Some(Err(TransportError::Unsupported { reason })) => Err(ApiError::NotSupported {
    reason })` before the generic arm, no relist; the doc comment's Refusals list gains
    `ApiError::NotSupported`.

- [ ] **Step 1: Write the failing tests**

```rust
// crates/dc-api/tests/manager/lifecycle.rs. Behaviour defined here (review C1, rule A1): an open
// the OS refuses is tried once per connection and says why. The `Scripted` double already has
// `open_error`, `forget_error`, `forget_calls` and `inject`.
const NO_CLASSIC: &str = "this Bluetooth adapter has no classic Bluetooth, which headphones use";

// Generic, because `battery` holds `Reading<Battery>` and `listening` holds
// `Reading<WriteState<NcAsmSetting>>` (re-review N1): one `Reading` value cannot equal both.
fn is_unsupported<T>(r: &Reading<T>, reason: &str) -> bool {
    matches!(r, Reading::Unsupported { reason: r } if r == reason)
}

fn shows_reason(s: &DeviceSnapshot, text: &str) -> bool {
    !s.battery.is_empty()
        && s.battery.iter().all(|p| is_unsupported(&p.reading, text))
        && is_unsupported(&s.listening, text)
}

fn shows_refusal(s: &DeviceSnapshot, reason: &str) -> bool {
    matches!(s.link, dc_core::LinkState::Connected { .. })
        && shows_reason(s, &format!("{reason} {}", dc_api::REFUSAL_RETRY_HINT))
}

#[tokio::test(start_paused = true)]
async fn open_unsupported_is_tried_once_and_shows_why() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::Unsupported { reason: NO_CLASSIC });
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(10_000))
        .await
        .expect("the manager spun without yielding: the refused open is being retried");
    assert_eq!(scripted.opens(), vec![0]);
    let s = &h.devices()[0];
    assert!(shows_refusal(s, NO_CLASSIC), "{s:?}");
    assert_eq!(
        answer(&h.manager().set(&s.id, Setting::EqBands([0; 6]))).await,
        Err(ApiError::NotSupported { reason: NO_CLASSIC })
    );
}

#[tokio::test(start_paused = true)]
async fn open_permission_denied_is_tried_once_and_shows_why() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(10_000))
        .await
        .expect("the manager spun without yielding: the refused open is being retried");
    assert_eq!(scripted.opens(), vec![0]);
    assert!(shows_refusal(&h.devices()[0], dc_transport::PERMISSION_DENIED), "{:?}", h.devices());
}

#[tokio::test(start_paused = true)]
async fn a_connected_event_allows_exactly_one_more_open() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(1_000)).await.unwrap();
    scripted.inject(TransportEvent::Connected(ADDR)).await;
    timeout(Duration::from_secs(60), h.at(10_000)).await.unwrap();
    assert_eq!(scripted.opens(), vec![0, 1_000]); // still refused: one try, not a loop
    // permission granted, then the device reconnects: the session starts normally
    *scripted.open_error.lock().unwrap() = None;
    scripted.inject(TransportEvent::Connected(ADDR)).await;
    let mut h = h;
    let s = h.first("init", init_done).await;
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(scripted.opens().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_listing_that_reports_disconnected_clears_the_refusal() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(1_000)).await.unwrap();
    scripted.inner.set_connected(false);
    scripted.inject(TransportEvent::Disconnected(ADDR)).await;
    timeout(Duration::from_secs(60), h.at(2_000)).await.unwrap();
    assert!(matches!(h.devices()[0].link, dc_core::LinkState::NotConnected { .. }));
    // `Changed` only triggers the relist; it does not clear a refusal itself (see the next
    // test), so this open happens only if the disconnected listing cleared it.
    scripted.inner.set_connected(true);
    scripted.inject(TransportEvent::Changed(ADDR)).await;
    timeout(Duration::from_secs(60), h.at(10_000)).await.unwrap();
    assert_eq!(scripted.opens(), vec![0, 2_000]);
}

#[tokio::test(start_paused = true)]
async fn a_changed_event_does_not_clear_the_refusal() {
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(1_000)).await.unwrap();
    for _ in 0..3 {
        scripted.inject(TransportEvent::Changed(ADDR)).await; // still connected throughout
    }
    timeout(Duration::from_secs(60), h.at(10_000)).await.unwrap();
    assert_eq!(scripted.opens(), vec![0]);
    assert!(shows_refusal(&h.devices()[0], dc_transport::PERMISSION_DENIED), "{:?}", h.devices());
}

#[tokio::test(start_paused = true)]
async fn a_listing_that_recovers_from_an_error_clears_the_refusal() {
    // Round-2 ruling R2-1: access granted while the headphones stay connected. On macOS the
    // listing fails while access is denied, so its recovery is the signal.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(1_000)).await.unwrap();
    *scripted.list_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    scripted.inject(TransportEvent::Changed(ADDR)).await; // this listing fails
    timeout(Duration::from_secs(60), h.at(2_000)).await.unwrap();
    assert_eq!(scripted.opens(), vec![0]);
    *scripted.list_error.lock().unwrap() = None; // the user allowed Bluetooth
    *scripted.open_error.lock().unwrap() = None;
    scripted.inject(TransportEvent::Changed(ADDR)).await; // this listing succeeds
    let mut h = h;
    let s = h.first("init", init_done).await;
    assert_eq!(s.model, Some("WH-1000XM4"));
    assert_eq!(scripted.opens(), vec![0, 2_000]); // `Changed` alone would leave it at [0]
}

#[tokio::test(start_paused = true)]
async fn a_closed_event_stream_shows_a_refused_device_as_not_connected() {
    // Round-2 ruling R2-2: with no events and no supervisor, nothing would ever relist it.
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.open_error.lock().unwrap() = Some(TransportError::PermissionDenied);
    let h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
    timeout(Duration::from_secs(60), h.at(1_000)).await.unwrap();
    assert!(shows_refusal(&h.devices()[0], dc_transport::PERMISSION_DENIED));
    scripted.close_events();
    timeout(Duration::from_secs(60), h.at(2_000)).await.unwrap();
    let s = &h.devices()[0];
    assert!(matches!(s.link, dc_core::LinkState::NotConnected { last_seen: Some(_) }), "{s:?}");
    let why = format!("{} {}", dc_transport::PERMISSION_DENIED, dc_api::EVENTS_CLOSED_HINT);
    assert!(shows_reason(s, &why), "{s:?}");
    assert_eq!(scripted.opens(), vec![0]);
}

// crates/dc-api/tests/manager/forget.rs
#[tokio::test(start_paused = true)]
async fn forget_unsupported_is_not_supported_and_keeps_the_device() {
    const REASON: &str = "macOS does not let apps unpair a device; remove it in System Settings > Bluetooth";
    let scripted = Arc::new(Scripted::new(xm4(INIT), 0));
    *scripted.forget_error.lock().unwrap() = Some(TransportError::Unsupported { reason: REASON });
    let mut h = start(scripted.clone());
    let s = h.first("init", init_done).await;
    let confirmation = Confirmation::shown(&s, EFFECT);
    assert_eq!(
        answer(&h.manager().forget(&s.id, confirmation)).await,
        Err(ApiError::NotSupported { reason: REASON })
    );
    assert_eq!(scripted.forget_calls.load(Ordering::SeqCst), 1);
    assert_eq!(h.devices().len(), 1);
}
```

The first two fail against the naive `Err(Exit::Gone)` version: the respawn loop either never
lets paused time reach 10 s (the `timeout` fires) or leaves `opens()` far longer than `[0]`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo nextest run -p dc-api -E 'test(refus) | test(tried_once) | test(one_more_open) | test(forget_unsupported) | test(recovers) | test(closed_event_stream)'`
(`test(refus)` also selects `a_changed_event_does_not_clear_the_refusal`,
`a_listing_that_recovers_from_an_error_clears_the_refusal` and
`a_closed_event_stream_shows_a_refused_device_as_not_connected`. The last two fail without the
R2-1 and R2-2 rules: `opens()` stays `[0]`, and the link stays `Connected`.)
Expected: compile errors (`TransportError::Unsupported`, `PERMISSION_DENIED`).

- [ ] **Step 3: Add the variants, `refusal`, `Exit::Refused`, `Entry.refused`, `Control::Refused`,
  `sony_v1::refused`, and the clearing rules in the main loop and `upsert`.** The main loop's
  event arm stops ignoring the address: `Connected(addr)` clears `refused` (and sets
  `Control::Idle`) on the entry with that `addr` before relisting. `Disconnected(_)` and
  `Changed(_)` only relist, as today. The `None` arm marks refused entries (R2-2), and `relist`
  clears every refusal when `recovering` is true and the listing succeeds (R2-1). Add
  `Scripted::list_error` and `close_events` to `helpers.rs`.

- [ ] **Step 4: Run** the same command, then `cargo nextest run -p dc-api`. Expected: PASS, and
  every existing manager test unchanged and green.

- [ ] **Step 5: Commit**

```bash
git add crates/dc-transport/src/link.rs crates/dc-api
git commit -s -m "dc-api: a refused open is tried once per connection and shows why"
```

---

### Task S1 (shared, after S0): seams, both crates, CI

**Files:**
- Create:
  - `crates/dc-transport/src/{redact.rs,modalias.rs,system.rs,winrt.rs,iobluetooth.rs}`;
  - `crates/dc-transport-windows/{Cargo.toml,src/lib.rs,src/addr.rs}`;
  - `crates/dc-transport-macos/{Cargo.toml,src/lib.rs,src/addr.rs}`;
  - `scripts/check-ffi-lints.sh`.
- Modify:
  - `crates/dc-transport/src/bluez.rs` (use moved fns), `crates/dc-transport/src/lib.rs`,
    `crates/dc-transport/Cargo.toml`;
  - `crates/dc-api/src/manager/start.rs:33-71,213-222`;
  - `Cargo.toml` (`[workspace.dependencies]`), `deny.toml` (exceptions), `Cargo.lock`,
    `.github/workflows/ci.yml`.

**Interfaces:**
- Consumes from S0: `TransportError::{Unsupported, PermissionDenied}`.
- Produces in `dc_transport`:
  - `pub fn system_transport() -> BoxFuture<'static, Result<Arc<dyn Transport>, TransportError>>`:
    - Linux: `BluezTransport::new()`.
    - Windows: `crate::winrt::open_system()`.
    - macOS: `crate::iobluetooth::open_system()`.
    - Anything else: `Unsupported { reason: "device-center has no Bluetooth backend for this
      operating system" }`.
  - `pub fn system_backend() -> &'static str`: `"BlueZ"`, `"WinRT"`, `"IOBluetooth"` or
    `"none"`, from the same cfg arms as `system_transport`. It touches no OS stack, so each CI
    runner tests its own arm (the per-OS start tests that replace the narrowed one). `dc
    --version` does not print it in M3.
  - `system_transport()`'s future must be `Send` (`BoxFuture`). `BluezTransport::new()` is
    awaited inside it; Step 6's Linux build is the check. If it is not `Send`, the Linux arm
    is boxed with `Box::pin(async move { .. })` after making the bluer session `Send`-safe, or
    the signature becomes `impl Future<Output = ..> + 'static` (dc-api does not need `Send`
    there: `start_built` runs it with `block_on`).
  - `pub(crate) fn open_system() -> BoxFuture<'static, Result<Arc<dyn Transport>,
    TransportError>>` in `winrt.rs` and `iobluetooth.rs`, under `cfg(target_os)` (re-review
    N10). This is the same type `system_transport` returns, so each arm is
    `crate::<backend>::open_system()` with no adapter. The track versions keep this signature
    and box the `async` constructor: `Box::pin(async { WinBluetooth::new().await.map(..) })` and
    `Box::pin(async { MacBluetooth::start().await.map(..) })`.
    Until the track lands it returns `Unsupported { reason: "device-center reaches Bluetooth
    devices only on Linux so far" }`: today's `start.rs:68` text, relocated rather than a new
    stub (B4).
  - `pub(crate) fn sanitize(&str) -> String` in `redact.rs`. It masks the `:`, `_` and `-`
    forms.
  - `pub(crate) fn modalias_from_pnp(source: u16, vendor: u16, product: u16, version: u16) ->
    Option<String>`.
  - **Dead-code rule (every `pub(crate)` item whose only non-test caller is cfg-gated).** It
    carries exactly this form, naming the OS that uses it, so that the Linux build, the other
    cross target and the `cfg(test)` build all stay warning-free under `-D warnings`:
    - `sanitize`, `modalias_from_pnp` (used by bluez.rs now; W1/M1 adapters later):
      `#[cfg_attr(all(not(target_os = "linux"), not(test)), expect(dead_code, reason = "used
      by the BlueZ backend; the WinRT and IOBluetooth adapters call it once written"))]`.
      `modalias_from_pnp` loses the attribute's `not(target_os = ..)` arms as W1 and M1 add
      callers; `sanitize` keeps it off Linux for good, since the new backends never format OS
      strings (Calls made item 5).
    - W1/M1 adapter functions: `#[cfg_attr(all(not(windows), not(test)), expect(dead_code,
      reason = "used by WinRtTransport on Windows"))]`, and the same with `target_os =
      "macos"` / `IOBluetooth`. W3/M3 remove nothing: on their own OS the item is used, so the
      `cfg_attr` does not apply there.
  - `pub mod winrt; pub mod iobluetooth;` declared unconditionally.
- Produces in `dc_transport_windows`: `pub fn addr_to_u64(addr: [u8; 6]) -> u64` and
  `pub fn addr_from_u64(raw: u64) -> Option<[u8; 6]>` (`None` when bits 48–63 are set).
- Produces in `dc_transport_macos`: `pub fn parse_address_string(text: &str) -> Option<[u8; 6]>`
  (IOBluetooth's `xx-xx-xx-xx-xx-xx`, either case, also `:`) and
  `pub fn address_string(addr: [u8; 6]) -> String` (lower-case dash form, as
  `deviceWithAddressString` accepts).
- Consumes `dc_api::ApiError::NotSupported { reason: &'static str }` (existing).

- [ ] **Step 1: Write the failing tests**

```rust
// crates/dc-transport/src/redact.rs
#[test]
fn sanitize_masks_dash_form() {
    // derived-doc: IOBluetoothDevice addressString, https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/addressstring
    // (read 2026-11-30): dash-separated form. Test address from the local range (E8).
    assert_eq!(sanitize("dev 02-00-00-00-0a-FF gone"), "dev **-**-**-**-**-** gone");
    assert_eq!(sanitize("02-00-00-00-00"), "02-00-00-00-00");
    assert_eq!(sanitize("02-00:00-00-00-01"), "02-00:00-00-00-01"); // mixed: not an address
}
// The existing `sanitize_masks_both_address_forms` and `os_errors_never_carry_an_address`
// move here and in bluez.rs unchanged.

// crates/dc-transport/src/modalias.rs
#[test]
fn modalias_matches_bluez_bt_modalias() {
    // derived-doc: https://raw.githubusercontent.com/bluez/bluez/master/src/uuid-helper.c
    // `bt_modalias` (read 2026-11-30): source 1 -> "bluetooth:v%04Xp%04Xd%04X", 2 -> "usb:...",
    // anything else -> NULL. 0x054C/0x0D58 from BudsLink cfg/WH-1000XM4.js (c7d169b);
    // d0C00 is a test input.
    assert_eq!(modalias_from_pnp(1, 0x054C, 0x0D58, 0x0C00).as_deref(), Some("bluetooth:v054Cp0D58d0C00"));
    assert_eq!(modalias_from_pnp(2, 1, 2, 3).as_deref(), Some("usb:v0001p0002d0003"));
    assert_eq!(modalias_from_pnp(0, 1, 2, 3), None);
    assert_eq!(modalias_from_pnp(3, 1, 2, 3), None);
}

// crates/dc-transport-windows/src/addr.rs
#[test]
fn addr_round_trips_msb_first() {
    // pending (Calls made, item 10): byte order not documented by Microsoft; checked on hardware (W-2).
    assert_eq!(addr_to_u64([2, 0, 0, 0, 0, 1]), 0x0000_0200_0000_0001);
    assert_eq!(addr_from_u64(0x0000_0200_0000_0001), Some([2, 0, 0, 0, 0, 1]));
    assert_eq!(addr_from_u64(0x0001_0000_0000_0000), None);
}

// crates/dc-transport-macos/src/addr.rs
#[test]
fn address_string_forms() {
    // derived-doc: as sanitize_masks_dash_form.
    assert_eq!(parse_address_string("02-00-00-00-0a-ff"), Some([2, 0, 0, 0, 0x0a, 0xff]));
    assert_eq!(parse_address_string("02:00:00:00:0A:FF"), Some([2, 0, 0, 0, 0x0a, 0xff]));
    for bad in ["", "02-00-00-00-00", "02-00-00-00-00-00-00", "02-00:00-00-00-01", "zz-00-00-00-00-01"] {
        assert_eq!(parse_address_string(bad), None, "{bad:?}");
    }
    assert_eq!(address_string([2, 0, 0, 0, 0x0a, 0xff]), "02-00-00-00-0a-ff");
}

// crates/dc-api/src/manager/start.rs
#[test]
fn start_maps_unsupported_to_not_supported() {
    // Behaviour defined here (Calls made item 3).
    assert!(matches!(
        api_error(TransportError::Unsupported { reason: "no backend" }),
        ApiError::NotSupported { reason: "no backend" }
    ));
    assert!(matches!(
        api_error(TransportError::AdapterOff),
        ApiError::Transport(m) if m == "the Bluetooth adapter is switched off"
    ));
    let result = DeviceManager::start_built(
        || async { Err(api_error(TransportError::Unsupported { reason: "no backend" })) },
        Clock::system(),
        Arc::new(|| {}),
        ManagerConfig::new([0; 32]),
    );
    assert!(matches!(result, Err(ApiError::NotSupported { reason: "no backend" })), "{result:?}");
}

// crates/dc-transport/src/system.rs (per-OS start tests, Calls made item 11)
#[cfg(target_os = "linux")]
#[test]
fn linux_starts_bluez() { assert_eq!(system_backend(), "BlueZ"); }
#[cfg(target_os = "windows")]
#[test]
fn windows_starts_winrt() { assert_eq!(system_backend(), "WinRT"); }
#[cfg(target_os = "macos")]
#[test]
fn macos_starts_iobluetooth() { assert_eq!(system_backend(), "IOBluetooth"); }
```

The test `start_system_is_not_supported_off_linux` (`start.rs:213`, today
`#[cfg(not(target_os = "linux"))]`) is **kept with its assertion unchanged**. Its cfg narrows to
`#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]`: on any other
OS `system_transport()` still answers `Unsupported`, so the assertion is still true there. Left as
it is, after M3 it would open the real Bluetooth stack on the Windows and macOS CI runners, which
E5 forbids (and on macOS, TCC aborts a test binary with no usage string). Narrowing it means no CI
runner executes it any more; `start_maps_unsupported_to_not_supported` takes over the mapping at a
pure seam. This is Calls made item 11, accepted by the owner.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo nextest run -p dc-transport -p dc-transport-windows -p dc-transport-macos -p dc-api`
Expected: compile errors (`modalias_from_pnp`, `system_backend`, `api_error`, the new crates
not found).

- [ ] **Step 3: Create the two crates and wire the workspace**

- `crates/dc-transport-windows/Cargo.toml`:
  - `version = "0.1.0"`, the same literal as every other `crates/*/Cargo.toml`. The root
    `[workspace.package]` has no `version`, and `scripts/workspace-version.sh` fails unless every
    member has the same version, so leaving it out (Cargo's `0.0.0`) breaks W5, M5 and
    `release.yml`'s `version` job (re-review N3).
  - Description: "WinRT Bluetooth backend for device-center (RFCOMM)." `publish = false`,
    workspace package fields (edition, rust-version, license, repository).
  - `[lints] workspace = true`.
  - `[dependencies]`: `thiserror.workspace`, `tokio = { workspace = true, features = ["rt",
    "sync", "time"] }`, `tracing.workspace`.
  - `[target.'cfg(windows)'.dependencies]`:
    - `windows = { version = "0.62.2", features = ["Devices_Bluetooth", "Devices_Bluetooth_Rfcomm",
      "Devices_Enumeration", "Devices_Radios", "Foundation", "Foundation_Collections",
      "Networking", "Networking_Sockets", "Storage_Streams"] }`;
    - `windows-future = "0.3.2"`, `windows-collections = "0.3.2"`.
  - `[dev-dependencies]`: `proptest.workspace`, `tokio = { workspace = true, features =
    ["macros", "rt", "test-util"] }`.
- `crates/dc-transport-macos/Cargo.toml`:
  - `version = "0.1.0"` and the same package fields as above (re-review N3).
  - Description: "IOBluetooth backend for device-center (RFCOMM)."
  - `[dependencies]`: thiserror, `tokio` (features `["macros", "rt", "sync", "time"]`; `macros`
    for `select!` in M4a's `run_writer`), tracing.
  - `[dev-dependencies]`: `tokio` (features `["macros", "rt", "test-util"]`).
  - `[target.'cfg(target_os = "macos")'.dependencies]`, all `default-features = false`:
    - `objc2 = "0.6.5"`, `block2 = "0.6.2"`;
    - `objc2-foundation = { version = "0.3.2", features = ["std", "NSArray", "NSData",
      "NSDictionary", "NSString", "NSValue", "NSObject", "NSRunLoop", "NSThread", "NSDate"] }`
      (the last three for the HW-M0 in-crate fallbacks);
    - `objc2-core-foundation = { version = "0.3.2", features = ["std", "CFRunLoop", "block2"] }`;
    - `objc2-io-bluetooth = { version = "0.3.2", features = ["std", "objc2", "objc2-foundation",
      "Bluetooth", "IOBluetoothDevice", "IOBluetoothRFCOMMChannel",
      "IOBluetoothSDPServiceRecord", "IOBluetoothSDPUUID", "IOBluetoothSDPDataElement",
      "IOBluetoothHostController", "IOBluetoothUserNotification", "IOBluetoothObject"] }`;
    - `objc2-core-bluetooth = { version = "0.3.2", features = ["std", "CBManager"] }`. It has
      no `objc2` feature (`objc2` is a required dependency there); listing it fails resolution,
      which the re-run probe showed on 2026-11-30.
  - `[lints]` as Global Constraints say.
- These are all the dependencies either track needs, so `Cargo.lock` changes only here. The
  `xcheck` probe (Cross-compile findings) checked and linted this exact feature set from Linux.
- Root `Cargo.toml` `[workspace.dependencies]`: add `dc-transport-windows = { path =
  "crates/dc-transport-windows" }` and `dc-transport-macos = { path = "crates/dc-transport-macos"
  }`.
- `crates/dc-transport/Cargo.toml` `[dependencies]`: both, unconditional.
- `deny.toml` `exceptions`: add `dc-transport-windows` and `dc-transport-macos` with
  `GPL-3.0-or-later`.
- `lib.rs` of each new crate: crate docs, `pub mod addr;` and `pub use addr::*;`. `#[cfg(...)] mod
  sys;` comes with the tracks.

- [ ] **Step 4: Implement the dc-transport and dc-api changes**

- Move `sanitize` and `is_address` to `redact.rs`, and accept `-` as a third separator.
- Add `modalias.rs` `modalias_from_pnp`. **`bluez.rs` keeps `modalias_string` by name**, so
  `modalias_format_matches_bluez` (`bluez.rs:653,656`) stays green with no edit. Its body
  becomes: source `"bluetooth"` → 1 or `"usb"` → 2, with vendor, product and device each
  `u16::try_from(..)` (bluer's fields are `u32`), then `modalias_from_pnp`. Any other source
  string, or a value over 0xFFFF, keeps today's formatting exactly.
- `system.rs` as in Interfaces. `start.rs` `start_system` becomes one arm: `Self::start_built(||
  async { dc_transport::system_transport().await.map_err(api_error) }, ...)`.
  - Add `fn api_error(e: TransportError) -> ApiError`: `Unsupported { reason }` →
    `NotSupported { reason }`, anything else → `Transport(e.to_string())`.
  - Update the doc comment's Errors list.
- Add `system_backend()` beside `system_transport()`.
- Narrow `start_system_is_not_supported_off_linux`'s cfg as described under Step 1.

- [ ] **Step 5: CI**

- `cross-check` job:
  - After `cargo check`, add `cargo clippy --workspace --all-targets --target ${{ matrix.target
    }} -- -D warnings`. Today cfg-gated OS code is never linted.
  - Keep `cargo check` too: it is the cheaper signal on failure.
- `boundaries` job, new step: `scripts/check-ffi-lints.sh`.
  - It fails if any `crates/*/Cargo.toml` other than `dc-transport-macos` lacks `[lints]
    workspace = true`.
  - It fails if the `[lints.*]` tables of `dc-transport-macos` differ from root
    `[workspace.lints.*]` in anything except the four lines named in Global Constraints.
  - It also fails if `grep -rnE '^\s*(pub(\([a-z]+\))?\s+)?unsafe\s+(fn|impl|trait|extern)|unsafe\s*\{'
    crates/dc-transport-macos/src --include='*.rs'` matches a file outside `src/sys/`. The pattern
    matches `unsafe` blocks, fns, impls, traits and extern blocks, not doc comments or lint
    names.
  - It passes vacuously when the crate directory is missing.
- `boundaries` dc-protocol purity step: `windows` and `objc2` are already in its list; no
  change.

- [ ] **Step 6: Run the gates**

Run:
- `cargo nextest run --workspace`;
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
- `cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings`;
- `cargo clippy --workspace --all-targets --target aarch64-apple-darwin -- -D warnings`;
- `cargo deny check`;
- `scripts/check-ffi-lints.sh`.

Expected: all pass. `cargo tree -p dc-transport --target x86_64-unknown-linux-gnu` shows no
`windows` or `objc2` crate.

- [ ] **Step 7: Commit**

```bash
git add -A crates/dc-transport crates/dc-transport-windows crates/dc-transport-macos crates/dc-api Cargo.toml Cargo.lock deny.toml .github/workflows/ci.yml scripts/check-ffi-lints.sh
git commit -s -m "dc-transport: system_transport seam and the Windows and macOS crates"
```

---

### Task S2 (shared, runs beside the tracks): release staging shared by every package format

**Files:**
- Create: `scripts/stage-release.sh`.
- Modify: `scripts/package-release.sh` (on `m2-app` since f7daaf3, PR #20).

**Interfaces:**
- Produces: `scripts/stage-release.sh <version> <target> <bin-dir> <stage-dir>`.
  - It fills `<stage-dir>` with the binaries, `LICENSE`, `LICENSING.md`, `NOTICE`, `README.md`,
    `CHANGELOG.md`, `licenses/…`, `THIRD-PARTY-LICENSES.md` and `SOURCE`, as
    `package-release.sh` stages them today. It runs the asset licence check too.
  - Binaries are `device-center` and `dc`, with `.exe` when `<target>` contains `windows`.
  - `SOURCE` names `libdbus-sys` only when `<target>` contains `linux`.
  - It prints nothing on stdout.
- `package-release.sh` keeps its usage and output (`.tar.gz`) and calls `stage-release.sh`.
- W5, M5 and R1 consume it.

- [ ] **Step 1: Write the failing check**
  Add `scripts/test-stage-release.sh`. It stages with fake executables for `x86_64-pc-windows-msvc`
  and for `aarch64-apple-darwin`.
  - The Windows stage must contain `device-center.exe` and `dc.exe`.
  - Neither `SOURCE` may contain `libdbus`.
  - A Linux stage's `SOURCE` must contain it.
  - It skips `third-party-licenses.py` only via `STAGE_SKIP_THIRD_PARTY=1`, a test-only variable
    the script documents.
- [ ] **Step 2: Run it; expect "stage-release.sh: No such file".**
- [ ] **Step 3: Move the staging half of `package-release.sh` into `stage-release.sh`** without
  changing its behaviour for Linux targets.
- [ ] **Step 4: Run `scripts/test-stage-release.sh`, then the Linux package.**
  Run `scripts/package-release.sh 0.1.0 x86_64-unknown-linux-gnu target/release dist`. Expect the
  same archive listing as before the change: compare `tar -tzf` output before and after.
- [ ] **Step 5: Commit** `git commit -s -m "scripts: stage-release.sh shared by every package format"`.

---

### Task S3 (shared, runs beside the tracks): `dc --log`, the listing debug line, the checklist doc

**Files:**
- Modify:
  - `crates/dc-cli/Cargo.toml` (`tracing-subscriber = { version = "0.3.23", default-features =
    false, features = ["fmt", "std", "registry"] }`);
  - `crates/dc-cli/src/args.rs`, `crates/dc-cli/src/main.rs`;
  - `crates/dc-api/src/manager.rs` (the listing match site, near the `Kind` from `MatchResult`
    conversion at :121-145), `Cargo.lock`.
- Create: `docs/m3-hardware-checklist.md`.
- Test: `crates/dc-cli/tests/cli.rs`.

**Interfaces:**
- Produces: the global option `--log <LEVEL>`, where `LEVEL` is `error`, `warn`, `info` or
  `debug` (`ValueEnum`).
  - It writes `tracing` output to stderr through `tracing_subscriber::registry().with(fmt::layer()
    .with_ansi(false).with_writer(std::io::stderr).with_filter(targets))`, where `targets` is
    `filter::Targets::new()` with only `dc_api`, `dc_transport`, `dc_transport_windows`,
    `dc_transport_macos`, `dc_protocol` and `dc_cli` at the chosen level. No third-party
    crate's events reach stderr (D7; bluer and zbus log object paths that hold addresses).
  - It is off by default.
  - `trace` is not offered: D8 keeps frames out of logs; `--trace-frames` is for that.
- Produces in `dc-api`, emitted per device on every listing:
  `debug!(device = %id.short(), modalias = ?modalias, uuids = ?uuids, result = kind_label, model = ?model, "listed")`.
  - `kind_label: &'static str` is `"matched"`, `"needs modalias"`, `"not recognised"` or
    `"sony v2"`, from an exhaustive match over `Kind`; `model: Option<&'static str>` is the
    matched model's name, a separate field (no `format!`).
  - Never the name or the address.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn log_never_prints_address_or_name() {
    let env = Env::new();
    // INIT is cli.rs's existing fixture (address 02:00:00:00:00:01, name "Studio Cans", model
    // WH-1000XM4); dc_api::testing builds the modalias from its `# model:` header
    // (testing.rs:185-197), there is no modalias header.
    let fixture = env.fixture("init.txt", INIT);
    let out = env.run(&["--replay", path(&fixture), "--log", "debug", "list"]);
    let err = stderr(&out);
    assert!(err.contains("listed"), "{err}");
    assert!(err.contains("bluetooth:v054Cp0D58"), "{err}"); // built from the model header
    assert!(err.contains("matched"), "{err}");
    assert!(!err.contains("02:00:00:00:00:01") && !err.contains("02_00_00_00_00_01") && !err.contains("02-00-00-00-00-01"), "{err}");
    assert!(!err.contains("Studio Cans"), "{err}");
}
#[test]
fn no_log_by_default() {
    let env = Env::new();
    let fixture = env.fixture("init.txt", INIT);
    assert!(!stderr(&env.run(&["--replay", path(&fixture), "list"])).contains("listed"));
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-cli --features replay -E 'test(log_)'`. Expected:
  FAIL, unknown argument `--log`.
- [ ] **Step 3: Implement** the option, the subscriber install in `main.rs` before the manager
  starts, and the `debug!` line.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Write `docs/m3-hardware-checklist.md`** with the content of the last section of
  this plan, verbatim.
- [ ] **Step 6: Commit** `git commit -s -m "dc: --log for diagnostics; hardware checklist for M3"`.

---

## Windows track

Order: W1, W5, W2, W3, (hardware gate HW-W), W4a, W4b, (hardware gate HW-W2). W5 comes second so every later Windows PR
uploads a runnable build. Until W3 lands that build answers `dc list` with "device-center reaches
Bluetooth devices only on Linux so far"; that is expected, and the owner need not test it.

### Task W1 (windows): error codes, GUIDs and the adapter mapping

**Files:**
- Create: `crates/dc-transport-windows/src/{error.rs,guid.rs,raw.rs}`.
- Modify: `crates/dc-transport-windows/src/lib.rs`, `crates/dc-transport/src/winrt.rs`.

**Interfaces:**
- Produces in `dc_transport_windows`, all cfg-free:
  - `pub enum WinError` (`thiserror`), with variants:
    - `AdapterMissing`, `AdapterOff`, `NoClassic`;
    - `NotPaired`, `NotConnected`, `ServiceNotFound`;
    - `ProfileBusy`, `Timeout`, `PermissionDenied`, `RadioUnsupported`, `UnpairInProgress`;
    - `BluetoothStatus(i32)`, `Hresult(u32)`, `UnpairStatus(i32)`.
  - Display text is fixed English with numbers formatted `0x{:08X}`; no OS string ever.
  - `pub fn from_bluetooth_error(code: i32) -> Option<WinError>` (`None` = `Success`).
  - `pub fn from_hresult(hresult: u32) -> WinError`.
  - `pub fn from_unpair_status(code: i32) -> Result<(), WinError>`.
  - `pub fn guid_u128(uuid: [u8; 16]) -> u128` and `pub fn uuid_from_guid_u128(raw: u128) -> [u8; 16]`
    (for `windows_core::GUID::from_u128` / `to_u128`).
  - `pub struct PnpId { pub source: u16, pub vendor: u16, pub product: u16, pub version: u16 }`.
  - `pub struct RawDevice { pub addr: [u8; 6], pub name: Option<String>, pub pnp: Option<PnpId>,
    pub uuids: Vec<[u8; 16]>, pub connected: bool }`.
  - `pub enum RawEvent { Connected([u8; 6]), Disconnected([u8; 6]), Changed([u8; 6]) }`.
  - `pub struct RawLink { pub rx: mpsc::Receiver<Vec<u8>>, pub tx: mpsc::Sender<Vec<u8>> }`.
  - Constants: `OPEN_TIMEOUT = 10 s`, `READ_CHUNK = 1024`, `LINK_CAPACITY = 64` and
    `EVENT_CAPACITY = 16`.
- Produces in `dc_transport::winrt`, cfg-free and `pub(crate)`, each carrying the S1 dead-code
  attribute for Windows (review I1):
  - `fn map_error(e: WinError) -> TransportError`, an exhaustive match;
  - `fn to_paired(d: RawDevice) -> PairedDevice`: modalias via `modalias_from_pnp`, UUIDs
    sorted and deduplicated;
  - `fn to_event(e: RawEvent) -> TransportEvent`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn bluetooth_error_codes_map() {
    // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetootherror
    // (read 2026-11-30): Success 0, RadioNotAvailable 1 ("radio has been turned off"),
    // ResourceInUse 2, DeviceNotConnected 3, OtherError 4, DisabledByPolicy 5, NotSupported 6,
    // DisabledByUser 7, ConsentRequired 8, TransportNotSupported 9. Grouping 5/7/8 as permission
    // and 6/9 as radio-unsupported is our mapping.
    assert_eq!(from_bluetooth_error(0), None);
    assert_eq!(from_bluetooth_error(1), Some(WinError::AdapterOff));
    assert_eq!(from_bluetooth_error(2), Some(WinError::ProfileBusy));
    assert_eq!(from_bluetooth_error(3), Some(WinError::NotConnected));
    for c in [5, 7, 8] { assert_eq!(from_bluetooth_error(c), Some(WinError::PermissionDenied)); }
    for c in [6, 9] { assert_eq!(from_bluetooth_error(c), Some(WinError::RadioUnsupported)); }
    assert_eq!(from_bluetooth_error(4), Some(WinError::BluetoothStatus(4)));
    assert_eq!(from_bluetooth_error(42), Some(WinError::BluetoothStatus(42)));
}
#[test]
fn hresults_map() {
    // derived-doc: https://learn.microsoft.com/en-us/windows/win32/api/winerror/nf-winerror-hresult_from_win32
    // (0x8007xxxx = HRESULT_FROM_WIN32), https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1000-1299-
    // (ERROR_DEVICE_NOT_CONNECTED 1167 = 0x48F), …--1300-1699- (ERROR_TIMEOUT 1460 = 0x5B4),
    // …--0-499- (ERROR_SEM_TIMEOUT 121 = 0x79), https://learn.microsoft.com/en-us/windows/win32/seccrypto/common-hresult-values
    // (E_ACCESSDENIED 0x80070005); all read 2026-11-30.
    assert_eq!(from_hresult(0x8007_048F), WinError::NotConnected);
    assert_eq!(from_hresult(0x8007_05B4), WinError::Timeout);
    assert_eq!(from_hresult(0x8007_0079), WinError::Timeout);
    assert_eq!(from_hresult(0x8007_0005), WinError::PermissionDenied);
    assert_eq!(from_hresult(0x8000_4005), WinError::Hresult(0x8000_4005));
}
#[test]
fn unpair_status_maps() {
    // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceunpairingresultstatus
    // (read 2026-11-30): Unpaired 0, AlreadyUnpaired 1, OperationAlreadyInProgress 2, AccessDenied 3, Failed 4.
    assert_eq!(from_unpair_status(0), Ok(()));
    assert_eq!(from_unpair_status(1), Err(WinError::NotPaired));
    assert_eq!(from_unpair_status(2), Err(WinError::UnpairInProgress));
    assert_eq!(from_unpair_status(3), Err(WinError::PermissionDenied));
    assert_eq!(from_unpair_status(4), Err(WinError::UnpairStatus(4)));
}
#[test]
fn guid_matches_uuid_text_order() {
    // derived-doc: windows-core 0.62.2 src/guid.rs `GUID::from_u128` (the crate in use; read
    // 2026-11-30): the u128 is the GUID in its text order. Sony v1 UUID from BudsLink sonyDevice.js (c7d169b).
    // 96cc203e-5068-46ad-b32d-e316f5e069ba as bytes, in text order
    let v1 = [0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69, 0xba];
    assert_eq!(guid_u128(v1), 0x96cc203e_5068_46ad_b32d_e316f5e069ba);
    assert_eq!(uuid_from_guid_u128(0x96cc203e_5068_46ad_b32d_e316f5e069ba), v1);
}
// crates/dc-transport/src/winrt.rs
#[test]
fn os_errors_are_numeric() {
    assert_eq!(map_error(WinError::Hresult(0x8000_4005)), TransportError::Os("Windows error 0x80004005".to_owned()));
    assert_eq!(map_error(WinError::BluetoothStatus(4)), TransportError::Os("Windows Bluetooth status 4".to_owned()));
    assert_eq!(map_error(WinError::PermissionDenied), TransportError::PermissionDenied);
    assert_eq!(map_error(WinError::NoClassic), TransportError::Unsupported { reason: "this Bluetooth adapter has no classic Bluetooth, which headphones use" });
    assert_eq!(map_error(WinError::RadioUnsupported), TransportError::Unsupported { reason: "the Bluetooth adapter does not support this connection" });
}
#[test]
fn raw_device_maps_with_modalias_and_sorted_uuids() {
    // modalias per modalias_matches_bluez_bt_modalias; ordering per Calls made item 7.
    let d = to_paired(RawDevice { addr: [2,0,0,0,0,1], name: Some("Studio Cans".into()),
        pnp: Some(PnpId { source: 1, vendor: 0x054C, product: 0x0D58, version: 0x0C00 }),
        uuids: vec![[2; 16], [1; 16], [2; 16]], connected: true });
    assert_eq!(d.modalias.as_deref(), Some("bluetooth:v054Cp0D58d0C00"));
    assert_eq!(d.uuids, vec![Uuid128([1; 16]), Uuid128([2; 16])]);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-windows -p dc-transport`. Expected:
  FAIL to compile.
- [ ] **Step 3: Implement** the items in Interfaces.
  - Every remaining `map_error` arm text: `ServiceNotFound` → `Os("the device does not offer the
    service device-center needs")`.
  - `UnpairInProgress` → `Os("Windows is already removing this device")`.
  - `UnpairStatus(c)` → `Os(format!("Windows could not remove the device (status {c})"))`.
  - The remaining variants map to the same-named `TransportError` variant.
- [ ] **Step 4: Run** the same command; then `cargo clippy --workspace --all-targets --target
  x86_64-pc-windows-msvc -- -D warnings`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-windows: error, GUID and device mapping seams"`.

### Task W2 (windows): SDP record parser (Device ID and service classes)

**Files:**
- Create: `crates/dc-transport-windows/src/sdp.rs`, `fuzz/fuzz_targets/windows_sdp.rs`.
- Modify: `fuzz/Cargo.toml` (dependency on `dc-transport-windows`, a `[[bin]] windows_sdp`),
  `fuzz/Cargo.lock`.

**Interfaces:**
- Produces:
  - `pub enum Element { Nil, Uint(u64), Int(i64), Uuid([u8; 16]), Text(Vec<u8>), Bool(bool),
    Seq(Vec<Element>), Alt(Vec<Element>), Url(Vec<u8>) }`.
  - `pub fn parse_record(bytes: &[u8]) -> Result<BTreeMap<u16, Element>, SdpError>`.
  - `pub fn service_class_uuids(record: &BTreeMap<u16, Element>) -> Vec<[u8; 16]>`.
  - `pub fn device_id(record: &BTreeMap<u16, Element>) -> Option<PnpId>`.
  - `pub enum SdpError { Truncated, BadSize, BadType(u8), TooDeep, NotARecord, BadAttributeId }`.
- Rules:
  - A record is one data element sequence of `(Uint16 attribute id, value)` pairs.
  - Nesting deeper than 8 levels, counting the record's own sequence as level 1, is `TooDeep`
    (D5: bounded recursion).
  - Lengths are checked before every slice.
  - 16- and 32-bit UUIDs expand with the Bluetooth Base UUID.
  - 128-bit integers become `BadSize`, since we never need them; the commit says so.
  - Each element's type descriptor is decoded before its role is checked, so a bad type in the
    attribute-id position is `BadType`, not `BadAttributeId` (`BadAttributeId` is a well-typed
    element that is not a `Uint16`).
  - `device_id` returns `Some` only when 0x0001 contains UUID 0x1200 **and** 0x0201, 0x0202,
    0x0203 and 0x0205 are all `Uint` values ≤ 0xFFFF.

- [ ] **Step 1: Write the failing tests**

```rust
// derived-doc for the encoding: Bluetooth Core Specification 5.4, Vol 3 Part B §3.2–3.3 (data element
// type descriptor: 5-bit type, 3-bit size index; size index 5/6/7 = 8/16/32-bit length follows) and
// §2.5.1 (Base UUID 00000000-0000-1000-8000-00805F9B34FB), https://www.bluetooth.com/specifications/specs/core-specification-5-4/
// (read 2026-11-30). Device ID attributes: Device ID Profile 1.3, https://www.bluetooth.com/specifications/specs/device-id-profile-1-3/
// (read 2026-11-30): service class 0x1200, VendorID 0x0201, ProductID 0x0202, Version 0x0203,
// VendorIDSource 0x0205. Byte strings below are written from those tables by hand.
const PNP_RECORD: &[u8] = &[
    0x35, 0x20,                         // seq, 32 bytes (8 + 4 x 6)
    0x09, 0x00, 0x01, 0x35, 0x03, 0x19, 0x12, 0x00, // 0x0001: seq { uuid16 0x1200 }
    0x09, 0x02, 0x01, 0x09, 0x05, 0x4C, // 0x0201 VendorID 0x054C
    0x09, 0x02, 0x02, 0x09, 0x0D, 0x58, // 0x0202 ProductID 0x0D58
    0x09, 0x02, 0x03, 0x09, 0x0C, 0x00, // 0x0203 Version 0x0C00 (test input)
    0x09, 0x02, 0x05, 0x09, 0x00, 0x01, // 0x0205 VendorIDSource 1 (Bluetooth SIG)
];
/// The Bluetooth Base UUID with `short` in bytes 2..4 (Core 5.4 Vol 3 Part B §2.5.1).
fn base_uuid(short: u16) -> [u8; 16] {
    let [hi, lo] = short.to_be_bytes();
    [0, 0, hi, lo, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB]
}
/// `PNP_RECORD` without its last attribute (0x0205), length byte fixed to 26.
fn without_source(record: &[u8]) -> Vec<u8> {
    let mut v = record[..record.len() - 6].to_vec();
    v[1] = 0x1A;
    v
}
/// A record whose attribute 0x0001 holds `levels` sequences one inside the other. The record's own
/// sequence is level 1, so `nested(7)` reaches level 8 (allowed) and `nested(8)` level 9.
fn nested(levels: usize) -> Vec<u8> {
    let mut v = vec![0x35, 0x00];
    for _ in 1..levels {
        let mut outer = vec![0x35, u8::try_from(v.len()).unwrap()];
        outer.extend(v);
        v = outer;
    }
    let mut body = vec![0x09, 0x00, 0x01];
    body.extend(v);
    let mut record = vec![0x35, u8::try_from(body.len()).unwrap()];
    record.extend(body);
    record
}
const SONY_V1: [u8; 16] = [0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69, 0xba];

#[test]
fn device_id_record_parses() {
    let r = parse_record(PNP_RECORD).unwrap();
    assert_eq!(device_id(&r), Some(PnpId { source: 1, vendor: 0x054C, product: 0x0D58, version: 0x0C00 }));
    assert_eq!(service_class_uuids(&r), vec![base_uuid(0x1200)]);
}
#[test]
fn device_id_absent_is_none() {
    // the same record without 0x0205: no source, so no modalias (Review Focus 1)
    let r = parse_record(&without_source(PNP_RECORD)).unwrap();
    assert_eq!(device_id(&r), None);
}
#[test]
fn uuid128_service_class_is_kept() {
    // Sony v1 UUID from BudsLink sonyDevice.js (c7d169b); 0x1C = UUID, 128-bit (type 3, size index 4).
    let mut record = vec![0x35, 0x16, 0x09, 0x00, 0x01, 0x35, 0x11, 0x1C];
    record.extend(SONY_V1);
    let r = parse_record(&record).unwrap();
    assert_eq!(service_class_uuids(&r), vec![SONY_V1]);
    assert_eq!(device_id(&r), None);
}
#[test]
fn malformed_records_are_typed_errors() {
    assert_eq!(parse_record(&[]), Err(SdpError::Truncated));
    assert_eq!(parse_record(&[0x35, 0x05, 0x09]), Err(SdpError::Truncated));
    assert_eq!(parse_record(&[0x09, 0x00, 0x01]), Err(SdpError::NotARecord));
    assert!(parse_record(&nested(7)).is_ok());
    assert_eq!(parse_record(&nested(8)), Err(SdpError::TooDeep));
    assert_eq!(parse_record(&[0x35, 0x02, 0xF8, 0x00]), Err(SdpError::BadType(0x1F)));
}
proptest! { #[test] fn never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) { let _ = parse_record(&bytes); } }
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-windows sdp`. Expected: FAIL (no
  module).
- [ ] **Step 3: Implement `sdp.rs`.** A recursive descent with a depth argument and a cursor that
  returns `Truncated` on short input.
- [ ] **Step 4: Run** the tests, then `cargo +nightly fuzz run windows_sdp -- -max_total_time=60`
  in `fuzz/` (as for `sony_frame`). Expected: PASS, no crash.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-windows: SDP record parser for Device ID and service classes"`.

### Task W3 (windows): `sys` listing, adapter state, forget; `WinRtTransport`

**Files:**
- Create: `crates/dc-transport-windows/src/sys/{mod.rs,adapter.rs,list.rs,forget.rs,cancel.rs}`,
  `crates/dc-transport-windows/src/{listing.rs,pending.rs}`.
- Modify: `crates/dc-transport-windows/src/lib.rs`, `crates/dc-transport/src/winrt.rs`.

**Interfaces:**
- Produces, cfg-free:
  - `pub fn needs_uncached_requery(sdp_records: usize, rfcomm_uuids: usize) -> bool`: true when
    either is zero. It runs once per listing, never in a loop.
  - `pub fn merge_uuids(rfcomm: Vec<[u8;16]>, sdp: Vec<[u8;16]>) -> Vec<[u8;16]>`, sorted and
    deduplicated.
  - `pub fn radio_state(raw: Option<i32>) -> Result<(), WinError>` (in `listing.rs`): `None`
    (null `Radio`) → `AdapterMissing`; 1 (On) → `Ok`; 2 (Off) and 3 (Disabled) → `AdapterOff`;
    0 (Unknown) and any other value → `Err(WinError::RadioState(raw))`, a new `WinError` variant
    that W3 adds and `map_error` sends to `Os(format!("Windows radio state {raw}"))`.
  - `pending.rs`: `pub struct Pending { done: bool }` with `pub fn new() -> Self`,
    `pub fn complete(&mut self)` and `pub fn should_cancel(&self) -> bool` (true until
    `complete`). It is the pure half of the cancel guard (review I3).
- Produces, `cfg(windows)`, in `sys/cancel.rs`:
  - `pub(crate) struct CancelOnDrop<T: windows_core::Interface> { op: Option<T>, state: Pending }`
    with `pub(crate) fn new(op: &T) -> Self` (holds a clone of the operation) and
    `pub(crate) fn completed(&mut self)`. On `Drop`, when `state.should_cancel()`, it calls
    `op.cast::<windows_future::IAsyncInfo>()` then `Cancel()`, ignoring both results (a drop
    cannot report them).
  - **Every awaited WinRT operation in `sys` goes through it**: `GetDefaultAsync`,
    `GetRadioAsync`, `FindAllAsyncAqsFilter`, `FromIdAsync`, `FromBluetoothAddressAsync`, both
    `GetRfcommServices…Async` calls, `UnpairAsync`, and in W4a `ConnectAsync`, `ReadAsync`,
    `StoreAsync`, `FlushAsync`. The pattern is `let op = X()?; let mut g = CancelOnDrop::new(&op);
    let r = op.await; g.completed(); r?`.
  - It holds the operation, not an `IAsyncInfo`: `IAsyncInfo` is `!Send`, so holding it across
    the `.await` makes the future `!Send`, while the operation types are `Send`. The cross-compile
    probe checked exactly this pattern on 2026-11-30 (see Cross-compile findings).
- Produces, `cfg(windows)`:
  - `pub struct WinBluetooth` (`Clone`, `Debug` with `finish_non_exhaustive`) and
    `pub async fn WinBluetooth::new() -> Result<Self, WinError>`. **`new` fails only on
    `AdapterMissing`** (no default adapter) or an HRESULT from that lookup (review I9). It does
    not check the radio or classic support: "off" and "no classic" surface from
    `paired_devices`, `open` and `forget`, so the manager keeps running and recovers when the
    user turns Bluetooth on, as on Linux;
  - `pub async fn paired_devices(&self) -> Result<Vec<RawDevice>, WinError>`;
  - `pub async fn forget(&self, addr: [u8; 6]) -> Result<(), WinError>`.
- Produces in `dc_transport::winrt`:
  - `#[cfg(windows)] pub struct WinRtTransport` with `pub async fn new() -> Result<Self,
    TransportError>`;
  - `impl Transport`: `paired_devices` and `forget` now; `open` and `events` come in W4a/W4b.
    Until then `open` answers `Err(TransportError::Unsupported { reason: "device-center cannot
    open this device on Windows yet" })`, which S0 shows truthfully and never retries, and
    `events` a closed receiver;
  - `open_system()` now builds it.
- API calls, all from `windows` 0.62.2:
  - Adapter:
    - `BluetoothAdapter::GetDefaultAsync()?.await`; an error or a null result is
      `AdapterMissing`.
    - `IsClassicSupported()`; false is `NoClassic`.
    - `GetRadioAsync()?.await` → `Option<Radio>` → `State()` → `radio_state`.
    - These are checked at the start of every `paired_devices`, `open` and `forget`, as
      `bluez.rs` `adapter()` does.
  - Listing:
    - `DeviceInformation::FindAllAsyncAqsFilter(&BluetoothDevice::GetDeviceSelectorFromPairingState(true)?)?.await`.
    - For each entry, `BluetoothDevice::FromIdAsync(&info.Id()?)?.await`. A failure skips the
      device, as BlueZ skips one removed mid-listing.
    - Then `BluetoothAddress()` → `addr_from_u64`; `Name()` (empty → `None`);
      `ConnectionStatus() == BluetoothConnectionStatus::Connected`.
    - UUIDs come from `GetRfcommServicesWithCacheModeAsync(BluetoothCacheMode::Cached)` →
      `Services()` → `ServiceId()?.Uuid()?.to_u128()`, merged with `service_class_uuids` of
      every `SdpRecords()` buffer.
    - The SDP buffers are read with `DataReader::FromBuffer(&buf)?.ReadBytes(&mut vec)`, sized
      by `Length()`.
    - `pnp` is the first `device_id` found.
    - When `needs_uncached_requery`, repeat once with `BluetoothCacheMode::Uncached`, and only
      for a connected device.
  - Forget: the `DeviceInformation` from `FromBluetoothAddressAsync(addr_to_u64(addr))` →
    `DeviceInformation()?.Pairing()?.UnpairAsync()?.await?.Status()` → `from_unpair_status`. A
    null device is `NotPaired`.
  - Every `windows_core::Error` maps through `from_hresult(e.code().0.cast_unsigned())`
    (`cast_unsigned`, not `as`: `clippy::cast_sign_loss` is denied).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn listing_requery_rule() {
    // Behaviour defined here (Review Focus 1): one uncached retry when the cache is empty.
    assert!(needs_uncached_requery(0, 3));
    assert!(needs_uncached_requery(2, 0));
    assert!(!needs_uncached_requery(2, 3));
}
#[test]
fn radio_states_map() {
    // derived-doc: https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radiostate
    // (read 2026-11-30): Unknown 0, On 1, Off 2, Disabled 3.
    assert_eq!(radio_state(None), Err(WinError::AdapterMissing));
    assert_eq!(radio_state(Some(1)), Ok(()));
    assert_eq!(radio_state(Some(2)), Err(WinError::AdapterOff));
    assert_eq!(radio_state(Some(3)), Err(WinError::AdapterOff));
    assert_eq!(radio_state(Some(0)), Err(WinError::RadioState(0)));
    assert_eq!(radio_state(Some(7)), Err(WinError::RadioState(7)));
}
#[test]
fn pending_cancels_until_completed() {
    // Review I3: windows-future 0.3.2 AsyncFuture has no Drop, so a dropped await must cancel.
    let mut p = Pending::new();
    assert!(p.should_cancel());
    p.complete();
    assert!(!p.should_cancel());
}
#[test]
fn uuids_merge_sorted_and_unique() {
    assert_eq!(merge_uuids(vec![[3; 16], [1; 16]], vec![[1; 16], [2; 16]]), vec![[1; 16], [2; 16], [3; 16]]);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-windows -E 'test(listing) | test(uuids) | test(radio) | test(pending)'`. Expected: FAIL.
- [ ] **Step 3: Implement `listing.rs`, then `sys/` and `WinRtTransport`.**
  - Each WinRT call is one `?` through `from_hresult`; no OS string is kept.
  - The address is never formatted except by `Debug` on `BtAddr`, which is masked.
- [ ] **Step 4: Run** `cargo nextest run -p dc-transport-windows`, then `cargo clippy --workspace
  --all-targets --target x86_64-pc-windows-msvc -- -D warnings`. Expected: PASS. CI
  windows-latest runs the unit tests natively.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-windows: list paired devices and forget over WinRT"`.

**Hardware gate HW-W (owner, before W4a starts).** The W3 PR's test build. Run checklist steps
W-0 and W-1, and `dc --log debug list 2> list-log.txt`. The `listed` line must show
`modalias=Some("bluetooth:v054Cp0D58…")`. This is the one assumption no test can check: that
`BluetoothDevice.SdpRecords` holds the paired XM4's Device ID record (0x1200).
- Pass: W4a starts.
- `modalias=None` with UUIDs present: the contingency is a separate task, not a guess written
  now. Its first step is a search, in this order: (1) `DeviceInformation` properties
  `System.Devices.Aep.*` / `System.DeviceInterface.Bluetooth.VendorId`, `ProductId`, `Version`
  and `System.Devices.HardwareIds` (`BTHENUM\…VID&…_PID&…`), read with
  `DeviceInformation::CreateFromIdAsyncAdditionalProperties`; (2) the
  `BluetoothDevice.DeviceId`-based PnP interface's hardware id. Each candidate is checked on the
  owner's machine with a `dc --log debug list` build before it is adopted, and its provenance is
  the Microsoft page that names the property, with the date read.

### Task W4a (windows): RFCOMM link over `StreamSocket`

**Files:**
- Create: `crates/dc-transport-windows/src/sys/open.rs`, `crates/dc-transport-windows/src/stream.rs`.
- Modify: `crates/dc-transport/src/winrt.rs`.

**Interfaces:**
- Consumes: `CancelOnDrop`, `Pending` (W3); `from_bluetooth_error`, `guid_u128` (W1).
- Produces, cfg-free in `stream.rs`:
  - `pub enum ReadOutcome { Data(Vec<u8>), Eof, Failed }`;
  - `pub fn read_outcome(result: Result<Vec<u8>, u32>) -> ReadOutcome`: an empty vec is `Eof`,
    `Err` is `Failed`;
  - `pub enum LinkEnd { Reader, Writer, HostClosed }`, `pub enum Half { Reader, Writer }` and
    `pub fn teardown(end: LinkEnd) -> Teardown`, where `pub struct Teardown { pub abort: Vec<Half>,
    pub close_socket: bool }`. The input decides which tasks are still alive and must be aborted
    (re-review N6):
    - `Reader` → abort `[Writer]`;
    - `Writer` → abort `[Reader]`;
    - `HostClosed` → abort `[Reader, Writer]`.

    `close_socket` is `true` for every end. The supervisor aborts exactly the halves listed,
    so a wrong mapping either leaves a task running on a closed socket or aborts the task that
    already ended. The match is exhaustive with no `_ =>` arm (A3).
- Produces, `cfg(windows)`: `pub async fn open_rfcomm(&self, addr: [u8; 6], service: [u8; 16]) ->
  Result<RawLink, WinError>`. `WinRtTransport` implements `open`; `events` still returns a closed
  receiver with a `debug!` until W4b (the adapter's receiver is created and its sender dropped),
  which is not a stub of a feature: no events is the truthful answer of a transport that cannot
  watch yet, and dc-api already handles a closed stream (`events_open = false`).
- API calls:
  - Open, all within `OPEN_TIMEOUT`, every awaited operation behind `CancelOnDrop`:
    - `FromBluetoothAddressAsync(addr_to_u64(addr))` (null → `NotPaired`). A
      `ConnectionStatus()` that is not connected → `NotConnected`.
    - `GetRfcommServicesForIdWithCacheModeAsync(&RfcommServiceId::FromUuid(GUID::from_u128(guid_u128(service)))?,
      BluetoothCacheMode::Uncached)`.
    - `result.Error()` → `from_bluetooth_error`. No services → `ServiceNotFound`.
    - `StreamSocket::new()`, then
      `socket.ConnectAsync(&svc.ConnectionHostName()?, &svc.ConnectionServiceName()?)`.
      `ConnectWithProtectionLevelAsync` is not used: `ConnectAsync` takes the service's own
      level. On timeout or drop the guard cancels it and `socket.Close()` runs.
  - Reader task: `socket.InputStream()?.ReadAsync(&Buffer::Create(READ_CHUNK)?, READ_CHUNK,
    InputStreamOptions::Partial)?` behind `CancelOnDrop`, then `DataReader::FromBuffer(&buf)?
    .ReadBytes`. `read_outcome` decides: `Data` is sent, `Eof` and `Failed` end the link. It also
    ends when `rx` closes (`to_host.closed()`), as `bluez.rs` `read_loop` does.
  - Writer task: `DataWriter::CreateDataWriter(&socket.OutputStream()?)`, then per chunk
    `WriteBytes`, `StoreAsync()?` and `FlushAsync()?`, each behind `CancelOnDrop`. It ends when
    `tx` drops or a write fails. Writes are never retried (A5).
  - Supervisor: when either task ends, or the host drops `rx`, it applies `teardown(end)`. It
    aborts each `JoinHandle` in `abort` and calls `socket.Close()`, which also cancels a pending
    `ReadAsync`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn read_outcome_maps_eof_and_errors() {
    // Behaviour defined here (Review Focus 2): a zero-length completion of a Partial read is
    // taken as end of stream, an error as a failed link. The Microsoft page for InputStreamOptions
    // (https://learn.microsoft.com/en-us/uwp/api/windows.storage.streams.inputstreamoptions, read
    // 2026-11-30) defines Partial only; the zero-length rule is `pending` until hardware step W-6.
    assert_eq!(read_outcome(Ok(vec![1, 2])), ReadOutcome::Data(vec![1, 2]));
    assert_eq!(read_outcome(Ok(vec![])), ReadOutcome::Eof);
    assert_eq!(read_outcome(Err(0x8007_048F)), ReadOutcome::Failed);
}
#[test]
fn every_link_end_closes_both_halves() {
    // Rule D4: dropping either half of the Link, or the device closing, closes the OS channel.
    // The ended half is never aborted again; each live half always is.
    assert_eq!(teardown(LinkEnd::Reader), Teardown { abort: vec![Half::Writer], close_socket: true });
    assert_eq!(teardown(LinkEnd::Writer), Teardown { abort: vec![Half::Reader], close_socket: true });
    assert_eq!(
        teardown(LinkEnd::HostClosed),
        Teardown { abort: vec![Half::Reader, Half::Writer], close_socket: true }
    );
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-windows stream`. Expected: FAIL.
- [ ] **Step 3: Implement `stream.rs`, `sys/open.rs` and the adapter's `open`.**
- [ ] **Step 4: Run** the unit tests and the Windows cross clippy. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-windows: RFCOMM link over StreamSocket"`.

### Task W4b (windows): connection events

**Files:**
- Create: `crates/dc-transport-windows/src/sys/watch.rs`, `crates/dc-transport-windows/src/watch_rule.rs`.
- Modify: `crates/dc-transport/src/winrt.rs`.

**Interfaces:**
- Produces, cfg-free in `watch_rule.rs`: `pub fn watch_event(addr: [u8; 6], was_paired:
  Option<bool>, now_paired: bool, connected_change: Option<bool>) -> Option<RawEvent>`, with the
  same rules as `bluez.rs` `device_event`: only paired devices produce events; a change of the
  paired state is `Changed`.
- Produces, `cfg(windows)`: `pub fn events(&self) -> mpsc::Receiver<RawEvent>`;
  `WinRtTransport::events` uses it.
- API calls:
  - A `DeviceWatcher` from `DeviceInformation::CreateWatcherAqsFilter(&selector(true))` reports
    `Added`, `Removed` and `Updated`.
  - For each paired device it holds a `BluetoothDevice` with a `ConnectionStatusChanged`
    handler. The handler only calls `try_send` on the bounded sender (capacity 16): a full queue
    drops the event.
  - A tokio task owns the watcher and the handler tokens. When `tx.closed()` fires it calls
    `Stop()`, `RemoveConnectionStatusChanged` and the watcher `Remove*` calls. The receiver
    yields `None` if the watcher reports `Aborted`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn watch_events_follow_paired_devices_only() {
    // Behaviour defined here, mirroring bluez device_events_follow_paired_devices_only.
    const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
    assert_eq!(watch_event(A, Some(true), true, Some(true)), Some(RawEvent::Connected(A)));
    assert_eq!(watch_event(A, Some(true), true, Some(false)), Some(RawEvent::Disconnected(A)));
    assert_eq!(watch_event(A, Some(false), false, Some(true)), None);
    assert_eq!(watch_event(A, Some(false), true, None), Some(RawEvent::Changed(A)));
    assert_eq!(watch_event(A, Some(true), false, None), Some(RawEvent::Changed(A))); // unpaired
    assert_eq!(watch_event(A, None, true, None), Some(RawEvent::Changed(A))); // newly added and paired
    assert_eq!(watch_event(A, None, false, None), None);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-windows watch`. Expected: FAIL.
- [ ] **Step 3: Implement `watch_rule.rs`, `sys/watch.rs` and the adapter's `events`.**
- [ ] **Step 4: Run** the unit tests and the Windows cross clippy. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-windows: connection events from DeviceWatcher"`.

**Hardware gate HW-W2 (owner, after W4b, before R1).** The W4b PR's test build. Run checklist
steps W-3 to W-9. This is the first time the RFCOMM open, the zero-length-read EOF rule (still
`pending`, Review Focus 2) and the `DeviceWatcher` events meet a real device.
- Pass: R1's Windows half may start, and `read_outcome_maps_eof_and_errors`' provenance becomes
  `observed` (model, firmware, Windows build, date) if W-6 showed the link end on power-off.
- A failing step: a fix task on the Windows track, starting with a failing test at the pure seam
  the failure points to; R1 waits.

### Task W5 (windows, runs second: after W1, needs S2): test build artifact

**Files:**
- Create: `scripts/package-windows.sh`, `.github/workflows/test-build-windows.yml`.
- Modify: `crates/dc-app/src/main.rs` (first line `#![cfg_attr(windows, windows_subsystem =
  "windows")]`, so no console window opens with the app; `dc.exe` stays a console program).

**Interfaces:**
- Consumes: `scripts/stage-release.sh` (S2).
- Produces: `scripts/package-windows.sh <version> <target> <bin-dir> <out-dir>`. It writes
  `<out-dir>/device-center-<version>-<target>.zip`, which holds one top-level directory staged by
  `stage-release.sh`.
  - It runs in Git Bash on `windows-latest` and zips with `pwsh -NoProfile -Command
    Compress-Archive -Path <dir> -DestinationPath <zip>`.
  - It checks the listing (`pwsh … [IO.Compression.ZipFile]::OpenRead`) for `device-center.exe`,
    `dc.exe`, `LICENSE`, `NOTICE`, `SOURCE` and `THIRD-PARTY-LICENSES.md`.
- The workflow:
  - Trigger: `pull_request` on paths `crates/dc-transport-windows/**`,
    `crates/dc-transport/**`, `crates/dc-api/**`, `crates/dc-app/**`, `crates/dc-cli/**`,
    `scripts/package-windows.sh`, `scripts/stage-release.sh`, this file; and
    `workflow_dispatch`.
  - `permissions: contents: read`; action SHAs exactly as in `ci.yml` and `release.yml`; no
    cache.
  - Steps:
    1. `cargo build --release --locked --no-default-features -p dc-app -p dc-cli`.
    2. Smoke test: `target/release/dc.exe --help` and `--version`.
    3. `scripts/package-windows.sh "$(scripts/workspace-version.sh)" x86_64-pc-windows-msvc
       target/release dist`.
    4. Upload `dist/*.zip` as artifact `device-center-<version>-x86_64-pc-windows-msvc-test`,
       `retention-days: 14`.
  - The job summary says "Test build for hardware checks; see docs/m3-hardware-checklist.md".

- [ ] **Step 1: Write the failing check.** The workflow's own final step lists the zip and fails
  if a required entry is missing; that is the test.
- [ ] **Step 2: Push the branch.** The run fails at the packaging step (`package-windows.sh`
  missing).
- [ ] **Step 3: Write `scripts/package-windows.sh`.**
- [ ] **Step 4: Push again.** Expected: the run is green and the artifact downloads. Check
  locally that `unzip -l` lists both `.exe` files.
- [ ] **Step 5: Commit** `git commit -s -m "Windows test build: zip artifact on pull requests"`.
  The PR description links the artifact and the checklist section "Windows".

---

## macOS track

Order: M1, M5, M2, M2b, (hardware gate HW-M0), M3, M4a, M4b, (hardware gate HW-M). M5 comes
second for the same reason as W5. HW-M0 answers the threading question before any listing or
RFCOMM code is written on top of it (review I7).

### Task M1 (macos): IOReturn, authorization, UUIDs and the adapter mapping

**Files:**
- Create: `crates/dc-transport-macos/src/{error.rs,uuid.rs,raw.rs}`.
- Modify: `crates/dc-transport-macos/src/lib.rs`, `crates/dc-transport/src/iobluetooth.rs`.

**Interfaces:**
- Produces, cfg-free:
  - `pub enum MacError`, with variants:
    - `AdapterMissing`, `AdapterOff`, `NotPaired`, `NotConnected`, `ServiceNotFound`;
    - `ProfileBusy`, `Timeout`, `PermissionDenied`, `Unpair`, `Stopped`;
    - `IoReturn(u32)`, `PowerState(u32)`, `AuthorizationUnknown(isize)`.
    - `Unpair` exists because macOS has no public unpair (Calls made item 4). `Stopped` means
      the run-loop thread is gone.
  - `pub fn from_ioreturn(code: i32) -> Option<MacError>` (`None` = `kIOReturnSuccess`).
  - `pub fn from_authorization(raw: isize) -> Result<(), MacError>`.
  - `pub fn from_power_state(raw: u32) -> Result<(), MacError>`: 1 → `Ok`, 0 → `AdapterOff`,
    0xFF → `AdapterMissing`, any other value → `Err(MacError::PowerState(raw))` (new variant;
    `map_error` → `Os(format!("macOS Bluetooth power state {raw}"))`).
  - `pub fn expand_uuid(bytes: &[u8]) -> Option<[u8; 16]>` (2, 4 or 16 bytes).
  - `PnpId`, `RawDevice`, `RawEvent` and `RawLink` with the same shapes as the Windows crate's,
    defined here.
  - The same four constants.
- Produces in `dc_transport::iobluetooth`, cfg-free, each carrying the S1 dead-code attribute for
  macOS (review I1):
  - `pub(crate) fn map_error(e: MacError) -> TransportError`. Notable arms:
    - `Unpair` → `Unsupported { reason: "macOS does not let apps unpair a device; remove it in
      System Settings > Bluetooth" }`.
    - `Stopped` → `Os("the macOS Bluetooth thread stopped")`.
    - `IoReturn(c)` → `Os(format!("macOS Bluetooth error 0x{c:08X}"))`.
  - `to_paired` and `to_event` as on Windows.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn ioreturn_codes_map() {
    // derived-doc: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/iokit/IOKit/IOReturn.h
    // and osfmk/mach/error.h (read 2026-11-30): iokit_common_err(x) = err_system(0x38)|err_sub(0)|x
    // = 0xE0000000|x; kIOReturnNoDevice 0x2c0, NotPrivileged 0x2c1, ExclusiveAccess 0x2c5,
    // NotOpen 0x2cd, Busy 0x2d5, Timeout 0x2d6, Offline 0x2d7, NotAttached 0x2d9, NotPermitted 0x2e2.
    // Grouping is our mapping.
    let c = |x: u32| (0xE000_0000u32 | x).cast_signed(); // not `as`: cast_possible_wrap is denied
    assert_eq!(from_ioreturn(0), None);
    assert_eq!(from_ioreturn(c(0x2d6)), Some(MacError::Timeout));
    for x in [0x2d5, 0x2c5] { assert_eq!(from_ioreturn(c(x)), Some(MacError::ProfileBusy)); }
    for x in [0x2c1, 0x2e2] { assert_eq!(from_ioreturn(c(x)), Some(MacError::PermissionDenied)); }
    for x in [0x2c0, 0x2cd, 0x2d7, 0x2d9] { assert_eq!(from_ioreturn(c(x)), Some(MacError::NotConnected)); }
    assert_eq!(from_ioreturn(c(0x2bc)), Some(MacError::IoReturn(0xE000_02BC)));
}
#[test]
fn authorization_maps() {
    // derived-doc: CBManagerAuthorization, https://developer.apple.com/documentation/corebluetooth/cbmanagerauthorization
    // (read 2026-11-30); raw values NotDetermined 0, Restricted 1, Denied 2, AllowedAlways 3 as generated
    // from the SDK header in objc2-core-bluetooth 0.3.2 src/generated/CBManager.rs:60-66 (fetched
    // from crates.io and read 2026-11-30; the class property is `authorization_class()` at :144). NotDetermined is Ok:
    // the first IOBluetooth call shows the prompt.
    assert_eq!(from_authorization(3), Ok(()));
    assert_eq!(from_authorization(0), Ok(()));
    assert_eq!(from_authorization(1), Err(MacError::PermissionDenied));
    assert_eq!(from_authorization(2), Err(MacError::PermissionDenied));
    assert_eq!(from_authorization(9), Err(MacError::AuthorizationUnknown(9)));
}
#[test]
fn power_state_maps() {
    // derived-doc: BluetoothHCIPowerState, https://developer.apple.com/documentation/iobluetooth/bluetoothhcipowerstate
    // (read 2026-11-30); ON 0x01, OFF 0x00, Unintialized 0xFF per objc2-io-bluetooth 0.3.2 Bluetooth.rs.
    assert_eq!(from_power_state(1), Ok(()));
    assert_eq!(from_power_state(0), Err(MacError::AdapterOff));
    assert_eq!(from_power_state(0xFF), Err(MacError::AdapterMissing));
    assert_eq!(from_power_state(2), Err(MacError::PowerState(2)));
}
#[test]
fn short_uuids_expand_with_the_base_uuid() {
    // derived-doc: Core 5.4 Vol 3 Part B §2.5.1 (URL in W2), read 2026-11-30.
    let base = |v: u32| { let mut u = [0, 0, 0, 0, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB]; u[..4].copy_from_slice(&v.to_be_bytes()); u };
    assert_eq!(expand_uuid(&[0x12, 0x00]), Some(base(0x1200)));
    assert_eq!(expand_uuid(&[0, 0, 0x12, 0x00]), Some(base(0x1200)));
    assert_eq!(expand_uuid(&[0xAB; 16]), Some([0xAB; 16]));
    assert_eq!(expand_uuid(&[1, 2, 3]), None);
}
// crates/dc-transport/src/iobluetooth.rs
#[test]
fn unpair_is_unsupported_with_the_settings_hint() {
    assert_eq!(map_error(MacError::Unpair), TransportError::Unsupported { reason: "macOS does not let apps unpair a device; remove it in System Settings > Bluetooth" });
    assert_eq!(map_error(MacError::IoReturn(0xE000_02BC)), TransportError::Os("macOS Bluetooth error 0xE00002BC".to_owned()));
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos -p dc-transport`. Expected:
  FAIL to compile.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the tests and `cargo clippy --workspace --all-targets --target
  aarch64-apple-darwin -- -D warnings`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: IOReturn, authorization, UUID and device mapping seams"`.

### Task M2 (macos): run-loop bridge, event fan-out, link sink

**Files:**
- Create: `crates/dc-transport-macos/src/{bridge.rs,fanout.rs,sink.rs}`.

**Interfaces:**
- Produces, cfg-free and testable with a plain thread:
  - `pub struct Bridge<J>`:
    - It is a `Clone` handle over `std::sync::mpsc::SyncSender<J>` (capacity 64) plus
      `wake: Arc<dyn Fn() + Send + Sync>`.
    - `pub fn send(&self, job: J) -> Result<(), MacError>`: a full queue is `Timeout`, a closed
      one `Stopped`. It calls `wake()` after enqueueing.
    - `pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> (Self, BridgeQueue<J>)`.
    - The `Arc` token every clone shares is a `struct Token { wake: Arc<dyn Fn() + Send + Sync> }`
      whose `Drop` calls `wake()`. So dropping the **last** `Bridge` wakes the run loop once, and
      its `drain` sees `is_closed()` and stops the loop (review I4: otherwise nothing signals the
      source and the thread sits in `CFRunLoop::run()` forever, holding channels open, D4).
  - `pub struct BridgeQueue<J>`:
    - `pub fn drain(&self, mut run: impl FnMut(J))` runs every queued job without blocking.
    - `pub fn is_closed(&self) -> bool`: every `Bridge` dropped, even with jobs still queued
      (each `Bridge` clone holds an `Arc` token, the queue a `Weak`; std `Receiver` cannot tell).
      The run-loop thread then drains once more and stops.
  - Request/answer is the job's own `tokio::sync::oneshot::Sender`. A dropped answer becomes
    `MacError::Stopped` on the async side.
  - `pub struct Fanout<E: Copy>` (`Default`) with:
    - `pub fn subscribe(&mut self) -> mpsc::Receiver<E>` (capacity 16);
    - `pub fn emit(&mut self, e: E)`: `try_send`, dropping on `Full`, removing `Closed`
      subscribers;
    - `pub fn is_empty(&self) -> bool`.
  - `pub struct LinkSink` over `tokio::sync::mpsc::Sender<Vec<u8>>`:
    - `pub fn new(tx: Sender<Vec<u8>>) -> (Self, SinkEnded)`, where `pub type SinkEnded =
      tokio::sync::oneshot::Receiver<()>`. `LinkSink` holds `Option<Sender>` and
      `Option<oneshot::Sender<()>>`. Whenever it drops its sender (`close`, `Overflow`, or its
      own `Drop` when the delegate is freed) it also fires or drops the oneshot. So any other
      holder of a sender clone (M4a's writer task) learns that the channel has ended and can drop
      its clone. Without that signal the clone keeps `rx` open (re-review N2). `pub fn deliver(&mut self, bytes: &[u8]) -> Delivery`,
      where `pub enum Delivery { Delivered, Overflow, Closed }`. On `Overflow` it **drops its
      sender** before returning, so the host's `rx` yields the frames already queued and then
      `None`; later calls answer `Closed`. The caller then closes the OS channel (Calls made
      item 6).
    - `pub fn close(&mut self)`: drops the sender; `rx` then yields `None` after what is queued.
    - `pub fn host_closed(&self) -> bool`: the host dropped `rx` (`Sender::is_closed`), used by
      M4a's watcher (review I13).
  - `pub fn write_chunks(data: &[u8], mtu: u16) -> impl Iterator<Item = &[u8]>`. An MTU of 0 is
    treated as 1 (never an infinite loop or a division by zero).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn bridge_runs_jobs_and_wakes() {
    // Behaviour defined here (§5.3: run loop bridged to tokio channels).
    let woke = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&woke);
    let (bridge, queue) = Bridge::<u8>::new(Arc::new(move || { w.fetch_add(1, SeqCst); }));
    bridge.send(7).unwrap();
    let mut seen = vec![];
    queue.drain(|j| seen.push(j));
    assert_eq!((seen, woke.load(SeqCst)), (vec![7], 1));
}
#[test]
fn full_queue_is_timeout_and_closed_is_stopped() {
    let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
    for i in 0..64 { bridge.send(i).unwrap(); }
    assert_eq!(bridge.send(64), Err(MacError::Timeout));
    drop(queue);
    assert_eq!(bridge.send(1), Err(MacError::Stopped));
}
#[test]
fn queue_closes_when_every_bridge_is_dropped() {
    let (bridge, queue) = Bridge::<u8>::new(Arc::new(|| {}));
    let second = bridge.clone();
    drop(bridge);
    assert!(!queue.is_closed());
    second.send(1).unwrap();
    drop(second);
    assert!(queue.is_closed());
    let mut seen = vec![];
    queue.drain(|j| seen.push(j));
    assert_eq!(seen, vec![1]); // a job sent before the last drop still runs
}
#[test]
fn dropping_the_last_bridge_wakes_once() {
    // Review I4.
    let woke = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&woke);
    let (bridge, queue) = Bridge::<u8>::new(Arc::new(move || { w.fetch_add(1, SeqCst); }));
    let second = bridge.clone();
    drop(bridge);
    assert_eq!(woke.load(SeqCst), 0);
    drop(second);
    assert_eq!(woke.load(SeqCst), 1);
    assert!(queue.is_closed());
}
#[tokio::test]
async fn overflow_ends_the_receiver_after_the_queued_frame() {
    // Calls made item 6 / Review Focus 3: never a frame with bytes missing, and the host sees
    // the link end (then dc-api reconnects).
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let (mut sink, _ended) = LinkSink::new(tx);
    assert_eq!(sink.deliver(&[1]), Delivery::Delivered);
    assert_eq!(sink.deliver(&[2]), Delivery::Overflow);
    assert_eq!(sink.deliver(&[3]), Delivery::Closed);
    assert_eq!(rx.recv().await, Some(vec![1]));
    assert_eq!(rx.recv().await, None);
}
#[tokio::test]
async fn close_ends_the_receiver() {
    // Review Focus 2: rfcommChannelClosed -> sink.close() -> Link::rx yields None.
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    let (mut sink, _ended) = LinkSink::new(tx);
    assert_eq!(sink.deliver(&[1]), Delivery::Delivered);
    sink.close();
    assert_eq!(rx.recv().await, Some(vec![1]));
    assert_eq!(rx.recv().await, None);
}
#[tokio::test]
async fn close_and_overflow_fire_the_ended_signal() {
    // Re-review N2: the signal M4a's writer task waits on.
    let (tx, _rx) = tokio::sync::mpsc::channel(4);
    let (mut sink, ended) = LinkSink::new(tx);
    sink.close();
    assert!(ended.await.is_ok());
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    let (mut sink, ended) = LinkSink::new(tx);
    sink.deliver(&[1]);
    assert_eq!(sink.deliver(&[2]), Delivery::Overflow);
    assert!(ended.await.is_ok());
    let (tx, _rx) = tokio::sync::mpsc::channel(1);
    let (sink, ended) = LinkSink::new(tx);
    drop(sink);
    assert!(ended.await.is_err()); // dropped, not fired: still seen as ended
}
#[tokio::test]
async fn host_drop_is_seen_without_inbound_data() {
    // Review I13: a silent device must not keep the channel open after the host drops rx.
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    let (mut sink, _ended) = LinkSink::new(tx);
    assert!(!sink.host_closed());
    drop(rx);
    assert!(sink.host_closed());
    assert_eq!(sink.deliver(&[1]), Delivery::Closed);
}
#[test]
fn chunks_respect_mtu() {
    // Behaviour defined here: writes are split at the channel MTU that
    // IOBluetoothRFCOMMChannel getMTU reports (https://developer.apple.com/documentation/iobluetooth/iobluetoothrfcommchannel/getmtu(),
    // read 2026-11-30). Whether a larger write would fail is not stated there; splitting is safe either way.
    assert_eq!(write_chunks(&[1, 2, 3, 4, 5], 2).collect::<Vec<_>>(), vec![&[1, 2][..], &[3, 4], &[5]]);
    assert_eq!(write_chunks(&[1, 2], 0).count(), 2);
    assert_eq!(write_chunks(&[], 10).count(), 0);
}
#[tokio::test]
async fn fanout_drops_when_full_and_prunes_closed() {
    // Calls made item 7: capacity 16, a full subscriber loses the event, a closed one is removed.
    let mut fanout = Fanout::<u8>::default();
    let mut slow = fanout.subscribe();
    let gone = fanout.subscribe();
    drop(gone);
    for e in 0..17 { fanout.emit(e); }
    let mut got = vec![];
    while let Ok(e) = slow.try_recv() { got.push(e); }
    assert_eq!(got, (0..16).collect::<Vec<_>>());
    assert!(!fanout.is_empty());
    drop(slow);
    fanout.emit(99);
    assert!(fanout.is_empty());
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos`. Expected: FAIL.
- [ ] **Step 3: Implement the three modules.**
- [ ] **Step 4: Run** the tests (Linux, then macos-latest in CI). Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: run-loop bridge, event fan-out and link sink"`.

### Task M2b (macos): run-loop thread and the HW-M0 threading probe

Review I7: the riskiest macOS assumption is that IOBluetooth delivers RFCOMM delegate callbacks
and connect notifications on our own `dc-iobluetooth` run loop, not only on the main thread. This
task builds only the thread and a probe binary, so the owner can answer that before M3 and M4
build on it.

**Files:**
- Create: `crates/dc-transport-macos/src/sys/{mod.rs,runloop.rs,waker.rs,probe.rs}`,
  `crates/dc-transport-macos/examples/runloop_probe.rs`, `crates/dc-transport-macos/build.rs`,
  `crates/dc-transport-macos/src/host.rs`.
- Modify: `crates/dc-transport-macos/src/lib.rs`, `scripts/package-macos.sh`,
  `.github/workflows/test-build-macos.yml` (both from M5; macOS-owned).

**Interfaces:**
- Produces, cfg-free in `host.rs`: `pub enum RunLoopHost { CfRunLoop, NsRunLoopDefaultMode }`
  and `pub fn host_from_env(value: Option<&str>) -> RunLoopHost`: `Some("ns")` →
  `NsRunLoopDefaultMode`, anything else (including `None`) → `CfRunLoop`. The variable is
  `DC_MACOS_RUNLOOP`; it exists only so HW-M0 can try the fallback without a rebuild, and is
  documented as a diagnostic in the module docs.
- Produces, `cfg(target_os = "macos")`:
  - `sys/waker.rs`: `pub(crate) struct Waker { run_loop: CFRetained<CFRunLoop>, source:
    CFRetained<CFRunLoopSource> }` with `fn wake(&self)` (`source.signal()` then
    `run_loop.wake_up()`) and **`unsafe impl Send for Waker {}` / `unsafe impl Sync for Waker
    {}`**. objc2-core-foundation 0.3.2 marks both types not thread-safe
    (`thread_safety.rs:208`; the cross-compile probe confirmed `CFRetained<CFRunLoop>` is
    `!Send`), so this is the one place the plan overrides a binding's own claim (review I5). The
    `// SAFETY:` cites derived-doc
    https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/RunLoopManagement/RunLoopManagement.html
    (read 2026-11-30): "Thread Safety and Run Loop Objects" says Core Foundation run-loop
    functions are generally thread-safe and callable from any thread, and Listing 3-9 signals a
    source and wakes a run loop from another thread with exactly `CFRunLoopSourceSignal` and
    `CFRunLoopWakeUp`. The struct
    has no other methods. It lives under `src/sys/`, so `check-ffi-lints.sh` sees it.
  - `sys/runloop.rs`: `pub(crate) async fn spawn(host: RunLoopHost, queue_wake) ->
    Result<(Bridge<Job>, std::thread::JoinHandle<()>), MacError>`. It spawns `dc-iobluetooth`,
    which builds the `Waker`, sends it back through a **`tokio::sync::oneshot`** and enters
    `CFRunLoop::run()` or, for `NsRunLoopDefaultMode`, `NSRunLoop::currentRunLoop().run()`.
    `spawn` awaits the oneshot (review I6: a blocking `std::sync::mpsc::recv` here would block
    `start_built_within`'s `block_on` and defeat its 10 s timeout). A dropped oneshot is
    `MacError::Stopped`. Every `drain` runs inside `objc2::rc::autoreleasepool`.
  - `sys/probe.rs`: `pub fn probe(host: RunLoopHost, seconds: u64)`. On the thread it registers
    `registerForConnectNotifications_selector` with a minimal `define_class!` observer and, for
    each paired, connected device, calls `openRFCOMMChannelAsync_withChannelID_delegate` on the
    channel of the Sony v1 service record with a minimal delegate whose
    `rfcommChannelOpenComplete:status:` closes the channel at once. Each callback prints one
    line to stdout: `callback=<open-complete|connect> thread=<name> main=<bool>`, plus the
    device's short hash (`DefaultHasher` of the address, 4 hex digits), never the address or
    name (D7).
  - `examples/runloop_probe.rs`: `runloop_probe [seconds]` calls `probe(host_from_env(..),
    seconds)` inside a `#[cfg(target_os = "macos")] fn main`. A `#[cfg(not(target_os = "macos"))]
    fn main` prints "runloop_probe runs only on macOS" to stderr and exits with status 2. So the
    Linux and Windows `clippy --all-targets` and `nextest` runs, which build examples, still
    compile it (re-review N7a). `sys::probe` is `pub` only under `cfg(target_os = "macos")`.
  - `build.rs`: only when `CARGO_CFG_TARGET_OS == "macos"`, embeds the same usage-string plist as
    `dc` into examples (`cargo::rustc-link-arg-examples=-Wl,-sectcreate,__TEXT,__info_plist,..`),
    so the probe prompts instead of aborting under TCC.
- `package-macos.sh` takes an optional fifth argument, the probe binary, and puts it at
  `device-center.app/Contents/MacOS/runloop_probe` **only in test builds**; the workflow passes
  it, R1's release step does not.
  - Signing order (re-review N7b): when the probe is present, `codesign --force --sign -
    --timestamp=none` runs on `MacOS/runloop_probe` first, then on `MacOS/dc`, then on the
    `.app`. An unsigned nested binary makes the bundle signature fail ("code object is not
    signed at all"). `codesign --verify --strict` in M5 step 4 checks it.
- `.github/workflows/test-build-macos.yml` (re-review N7c): a step after the release build runs
  `cargo build --release --target aarch64-apple-darwin -p dc-transport-macos --example
  runloop_probe`. It passes
  `target/aarch64-apple-darwin/release/examples/runloop_probe` as the fifth argument, and the
  smoke test also runs `ls device-center.app/Contents/MacOS/runloop_probe`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn run_loop_host_from_env() {
    // Behaviour defined here (review I7: the fallback is selectable without a rebuild).
    assert_eq!(host_from_env(None), RunLoopHost::CfRunLoop);
    assert_eq!(host_from_env(Some("ns")), RunLoopHost::NsRunLoopDefaultMode);
    assert_eq!(host_from_env(Some("main")), RunLoopHost::CfRunLoop);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos host`. Expected: FAIL.
- [ ] **Step 3: Implement `host.rs`, `sys/waker.rs`, `sys/runloop.rs`, `sys/probe.rs`, the
  example, `build.rs` and the two packaging edits.**
- [ ] **Step 4: Run** the unit tests, `cargo clippy --workspace --all-targets --target
  aarch64-apple-darwin -- -D warnings` and `scripts/check-ffi-lints.sh`. Push: the test-build
  run is green and the `.dmg` contains `runloop_probe`.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: run-loop thread and threading probe for hardware gate HW-M0"`.

**Hardware gate HW-M0 (owner, before M3 starts).** With the XM4 paired and connected, in
Terminal: `/Applications/device-center.app/Contents/MacOS/runloop_probe 30`, then switch the XM4
off and on within the 30 s. Expect a `callback=open-complete thread=dc-iobluetooth main=false`
line and a `callback=connect thread=dc-iobluetooth main=false` line.
- Pass: M3 starts with `RunLoopHost::CfRunLoop`.
- No callback: run again with `DC_MACOS_RUNLOOP=ns`. If that passes, M3 uses
  `NsRunLoopDefaultMode` as the default and the commit records the owner's output as
  `observed` provenance. Both fallbacks stay **inside `dc-transport-macos`**.
- Neither: the remaining option, hosting IOBluetooth on the main thread, changes `dc-cli` and
  `dc-app` start-up, which are outside the macOS track. It is filed in
  `docs/interface-requests.md` as a shared task on `m3`, and M3 waits for it.

### Task M3 (macos): listing, authorization; `MacTransport`

**Files:**
- Create: `crates/dc-transport-macos/src/sys/list.rs`.
- Modify: `crates/dc-transport-macos/src/{lib.rs,raw.rs}`, `crates/dc-transport-macos/src/sys/mod.rs`,
  `crates/dc-transport/src/iobluetooth.rs`.

**Interfaces:**
- Consumes: `sys::runloop::spawn`, `Bridge`, `RunLoopHost` (M2, M2b).
- Produces, `cfg(target_os = "macos")`:
  - `pub struct MacBluetooth` (`Clone`; holds only the `Bridge<Job>`) and **`pub async fn
    MacBluetooth::start() -> Result<Self, MacError>`** (async, review I6). The caller is the
    dc-api start-up future, never the UI thread (D1).
  - **`start` fails only if the thread cannot be spawned or its first answer never comes**
    (`Stopped`). It makes no IOBluetooth call and no authorization check (review I9): those run
    at the start of every `paired_devices`, `open` and `forget` job on the thread, so "Bluetooth
    off" and "permission denied" come back from `dc list` and the manager keeps running until
    the user fixes them. The check is `from_authorization(CBManager::authorization_class().0)`
    (a class method, `unsafe`, with `// SAFETY:`; `authorization()` is a deprecated instance
    method, review I2), then the power state.
  - `pub async fn paired_devices(&self) -> Result<Vec<RawDevice>, MacError>`;
  - `pub async fn forget(&self, addr: [u8; 6]) -> Result<(), MacError>`: always
    `Err(MacError::Unpair)` after checking that the device is paired, `NotPaired` otherwise.
- Produces in `dc_transport::iobluetooth`:
  - `#[cfg(target_os = "macos")] pub struct MacTransport` with `pub async fn new() -> Result<Self,
    TransportError>`;
  - `paired_devices` and `forget` now; `open` and `events` come in M4a/M4b, and until then `open`
    answers `Err(TransportError::Unsupported { reason: "device-center cannot open this device on
    macOS yet" })` (which the S0 refused state shows truthfully) and `events` a closed receiver;
  - `open_system()` builds it.
- Every `Retained<…>` IOBluetooth object lives only on the run-loop thread: they are `!Send`,
  which the cross-compile probe confirmed.
- API calls (`objc2-io-bluetooth` 0.3.2, all `unsafe fn`, each with `// SAFETY:`):
  - Power: `IOBluetoothHostController::defaultController()`; `None` is `AdapterMissing`. Then
    `.powerState().0` → `from_power_state`.
  - Listing:
    - `IOBluetoothDevice::pairedDevices()`; `None` is an empty list.
    - For each entry, `downcast` to `IOBluetoothDevice`, then `addressString()` →
      `parse_address_string` (unparseable → skipped), `name()` (empty → `None`) and
      `isConnected()`.
    - UUIDs: `services()` → each `IOBluetoothSDPServiceRecord` →
      `getAttributeDataElement(0x0001)` → `getArrayValue()` → each element `getUUIDValue()` →
      `NSData` bytes → `expand_uuid`.
    - `pnp`: `getServiceRecordForUUID(&IOBluetoothSDPUUID::uuid16(0x1200))`, then
      `getAttributeDataElement(0x0201 / 0x0202 / 0x0203 / 0x0205)` → `getNumberValue()` →
      `unsignedLongLongValue`.
    - It is kept only if all four values are ≤ 0xFFFF. A pure helper `pnp_from_numbers(source:
      Option<u64>, vendor: Option<u64>, product: Option<u64>, version: Option<u64>) ->
      Option<PnpId>` goes in `raw.rs`, tested on Linux.
    - Results are sorted by address.

- [ ] **Step 1: Write the failing test** (pure helper)

```rust
#[test]
fn pnp_needs_all_four_in_range() {
    // derived-doc: Device ID Profile 1.3 (URL in W2): all four attributes are mandatory, 16-bit.
    assert_eq!(pnp_from_numbers(Some(1), Some(0x054C), Some(0x0D58), Some(0x0C00)),
               Some(PnpId { source: 1, vendor: 0x054C, product: 0x0D58, version: 0x0C00 }));
    assert_eq!(pnp_from_numbers(None, Some(1), Some(2), Some(3)), None);
    assert_eq!(pnp_from_numbers(Some(1), Some(0x1_0000), Some(2), Some(3)), None);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos pnp`. Expected: FAIL.
- [ ] **Step 3: Implement `raw.rs` `pnp_from_numbers`, then `sys/list.rs` and `MacTransport`.**
- [ ] **Step 4: Run** the unit tests, `cargo clippy --workspace --all-targets --target
  aarch64-apple-darwin -- -D warnings` and `scripts/check-ffi-lints.sh`. Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: paired-device listing and authorization over IOBluetooth"`.

### Task M4a (macos): RFCOMM channel

**Files:**
- Create: `crates/dc-transport-macos/src/sys/{delegate.rs,open.rs}`,
  `crates/dc-transport-macos/src/open_state.rs`, `crates/dc-transport-macos/src/writer.rs`.
- Modify: `crates/dc-transport/src/iobluetooth.rs`.

**Interfaces:**
- Produces, cfg-free in `open_state.rs`:
  - `pub enum OpenStep { Opened, Failed(MacError), Closed }`;
  - `pub fn open_complete(status: i32) -> OpenStep`, built on `from_ioreturn`. The status may
    also carry a Bluetooth HCI error rather than an IOReturn; any value `from_ioreturn` does not
    name stays raw in `MacError::IoReturn(status.cast_unsigned())` (review m7).
  - A `rfcommChannelClosed` before `OpenComplete` is `Closed`, which `open` reports as
    `NotConnected`.
  - `pub enum SdpLookup { Found(u8), QueryOnce, Wait, NotFound }` and `pub fn sdp_next(found:
    Option<u8>, queried: bool, deadline_passed: bool) -> SdpLookup` (review I8): found → `Found`;
    not found and not yet queried → `QueryOnce` (one `performSDPQuery`); queried and before the
    deadline → `Wait` (look again on the next `services` change); queried and past the deadline
    → `NotFound` (`ServiceNotFound`).
  - `pub enum WriterStep { Continue, CloseChannel, End }` and `pub fn writer_next(tx_closed:
    bool, host_dropped_rx: bool, channel_ended: bool) -> WriterStep` (review I13, re-review N2):
    - `channel_ended` → `End`: the device or an overflow already ended the channel, and the
      thread closes it, so no `Job::Close` is sent;
    - otherwise `tx_closed || host_dropped_rx` → `CloseChannel`;
    - otherwise `Continue`.
- Produces, cfg-free in `writer.rs` (re-review N2), so the real loop runs in Linux tests:
  - `#[derive(Debug, PartialEq, Eq)] pub enum WriterJob { Write(Vec<u8>), Close }`.
  - `pub async fn run_writer(from_host: mpsc::Receiver<Vec<u8>>, to_host: mpsc::Sender<Vec<u8>>,
    ended: SinkEnded, job: impl FnMut(WriterJob) -> Result<(), MacError>) -> Result<(),
    MacError>`. The callback is `Bridge::send` in the real path. It can fail with `Timeout` (full
    queue) or `Stopped`, and that must not be swallowed as a silent dropped write (A5,
    round-2 ruling R2-3).
  - It `select!`s with **`biased;`** in this order (R2-3):
    1. `ended` first (a fired or dropped oneshot both count). So a host frame queued at the
       moment the device closed the channel is never turned into a `Job::Write`.
    2. `to_host.closed()`.
    3. `from_host.recv()`.
  - Each step goes through `writer_next`. It **owns** `to_host` (the sender clone) and
    `from_host`, and returns `Ok(())` on `End` or `CloseChannel`. When `job` returns `Err(e)`, it
    makes one `job(WriterJob::Close)` attempt and logs that attempt's result at `debug` by
    error kind. It then returns `Err(e)`. Either way the clone and `from_host` drop when the
    loop ends: the host's next `tx.send` fails and dc-api reconnects. The spawning task logs
    an `Err` at `debug` by kind, never with the address (D7).
- Produces, `cfg(target_os = "macos")`: `pub async fn open_rfcomm(&self, addr: [u8; 6], service:
  [u8; 16]) -> Result<RawLink, MacError>`; `MacTransport` implements `open`.
- API calls:
  - `IOBluetoothDevice::deviceWithAddressString(&NSString::from_str(&address_string(addr)))`;
    `None` or `!isPaired()` → `NotPaired`, and `!isConnected()` → `NotConnected`.
  - `getServiceRecordForUUID(&IOBluetoothSDPUUID::uuidWithBytes_length(service.as_ptr().cast(),
    16))`, driven by `sdp_next`. Then `record.getRFCOMMChannelID(&mut id)` → `from_ioreturn`.
  - Open: `openRFCOMMChannelAsync_withChannelID_delegate(Some(&mut chan), id,
    Some(&delegate))` → `from_ioreturn`. Then wait for `rfcommChannelOpenComplete:status:`
    under `OPEN_TIMEOUT`; the timer is on the tokio side. On a timeout, or a dropped `open`
    future, a `Job::Close(channel_id)` calls `closeChannel()`.
  - Delegate: `define_class!` `DcRfcommDelegate` (superclass `NSObject`, not `MainThreadOnly`:
    it runs on our thread). Ivars: `RefCell<LinkSink>` and the open answer
    `RefCell<Option<oneshot::Sender<OpenStep>>>`. Callbacks:
    - `rfcommChannelData:data:length:` makes a slice from the pointer and length; its
      `// SAFETY:` cites the delegate contract. Then `sink.deliver`. `Overflow` or `Closed` →
      `closeChannel()`.
    - `rfcommChannelOpenComplete:status:` → `open_complete`.
    - `rfcommChannelClosed:` → `sink.close()`. `rx` then yields `None`.
  - Writes and teardown (review I13, re-review N2): one tokio task per link runs `run_writer`
    with the `SinkEnded` that `LinkSink::new` returned for this channel. `WriterJob::Write`
    becomes `Job::Write(id, chunk)` and `WriterJob::Close` becomes `Job::Close(id)`. So:
    - a silent device never keeps the channel open after either half of the `Link` is dropped;
    - after `rfcommChannelClosed:` or an `Overflow`, the task drops its clone, and the host's
      `rx` yields `None` (D4, Review Focus 2 and 3, HW-M M-7 and M-8).
  - On the thread, `Job::Write` runs `write_chunks(chunk, channel.getMTU())` →
    `writeSync_length(ptr, len)` → `from_ioreturn`. An error closes the channel. Writes are never
    retried (A5). The `// SAFETY:` for `writeSync_length` says the parameter is `*mut c_void`
    only by the header's signature and IOBluetooth reads, never writes, the buffer (review m9).
    `writeSync` blocks the run loop only for one frame of at most MTU bytes; a comment says so.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn open_complete_statuses() {
    // derived-doc: IOBluetoothRFCOMMChannelDelegate rfcommChannelOpenComplete(_:status:),
    // https://developer.apple.com/documentation/iobluetooth/iobluetoothrfcommchanneldelegate (read 2026-11-30):
    // status kIOReturnSuccess means open; values per ioreturn_codes_map.
    assert_eq!(open_complete(0), OpenStep::Opened);
    assert_eq!(open_complete(0xE000_02D6u32.cast_signed()), OpenStep::Failed(MacError::Timeout));
    // an HCI status (0x04 Page Timeout) is kept raw, not guessed
    assert_eq!(open_complete(0x04), OpenStep::Failed(MacError::IoReturn(0x04)));
}
#[test]
fn sdp_lookup_queries_once_then_waits_for_the_deadline() {
    // Behaviour defined here (review I8).
    assert_eq!(sdp_next(Some(9), false, false), SdpLookup::Found(9));
    assert_eq!(sdp_next(None, false, false), SdpLookup::QueryOnce);
    assert_eq!(sdp_next(None, true, false), SdpLookup::Wait);
    assert_eq!(sdp_next(None, true, true), SdpLookup::NotFound);
    assert_eq!(sdp_next(Some(9), true, true), SdpLookup::Found(9));
}
#[test]
fn either_link_half_dropping_closes_the_channel() {
    // Rule D4 / review I13, re-review N2.
    use WriterStep::*;
    assert_eq!(writer_next(false, false, false), Continue);
    assert_eq!(writer_next(true, false, false), CloseChannel);
    assert_eq!(writer_next(false, true, false), CloseChannel);
    assert_eq!(writer_next(false, false, true), End);
    assert_eq!(writer_next(true, true, true), End);
}
// crates/dc-transport-macos/src/writer.rs
#[tokio::test(start_paused = true)]
async fn power_off_ends_rx_while_the_writer_runs() {
    // Re-review N2: the hazard the M2 sink tests cannot see. The writer holds a clone of the
    // sink's sender; the device closing the channel must still end the host's rx.
    let (to_host, mut rx) = tokio::sync::mpsc::channel(4);
    let (_tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4); // host keeps tx alive
    let (mut sink, ended) = LinkSink::new(to_host.clone());
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&jobs);
    let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
        seen.lock().unwrap().push(j);
        Ok(())
    }));
    sink.deliver(&[1]);
    sink.close(); // rfcommChannelClosed:
    assert_eq!(rx.recv().await, Some(vec![1]));
    assert_eq!(timeout(Duration::from_secs(1), rx.recv()).await, Ok(None));
    assert_eq!(writer.await.unwrap(), Ok(()));
    assert!(jobs.lock().unwrap().is_empty()); // no Job::Close for a channel the device closed
}
#[tokio::test(start_paused = true)]
async fn a_closed_channel_wins_over_a_queued_write() {
    // Round-2 ruling R2-3 (b): `biased;` with `ended` first.
    let (to_host, _rx) = tokio::sync::mpsc::channel(4);
    let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
    let (mut sink, ended) = LinkSink::new(to_host.clone());
    tx.send(vec![9]).await.unwrap(); // queued before the writer first polls
    sink.close();
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&jobs);
    let result = run_writer(from_host, to_host, ended, move |j| {
        seen.lock().unwrap().push(j);
        Ok(())
    })
    .await;
    assert_eq!(result, Ok(()));
    assert!(jobs.lock().unwrap().is_empty()); // without `biased;` this is sometimes [Write([9])]
}
#[tokio::test(start_paused = true)]
async fn a_failed_job_ends_the_writer_and_is_reported() {
    // Round-2 ruling R2-3 (a): a full bridge queue is not a silent dropped write.
    let (to_host, _rx) = tokio::sync::mpsc::channel(4);
    let (tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
    let (_sink, ended) = LinkSink::new(to_host.clone());
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&jobs);
    let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
        seen.lock().unwrap().push(j);
        Err(MacError::Timeout)
    }));
    tx.send(vec![1]).await.unwrap();
    assert_eq!(writer.await.unwrap(), Err(MacError::Timeout));
    assert_eq!(*jobs.lock().unwrap(), vec![WriterJob::Write(vec![1]), WriterJob::Close]);
    assert!(tx.send(vec![2]).await.is_err()); // the host sees the link end
}
#[tokio::test(start_paused = true)]
async fn host_dropping_rx_sends_one_close() {
    let (to_host, rx) = tokio::sync::mpsc::channel(4);
    let (_tx, from_host) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
    let (_sink, ended) = LinkSink::new(to_host.clone());
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&jobs);
    let writer = tokio::spawn(run_writer(from_host, to_host, ended, move |j| {
        seen.lock().unwrap().push(j);
        Ok(())
    }));
    drop(rx);
    assert_eq!(writer.await.unwrap(), Ok(()));
    assert_eq!(*jobs.lock().unwrap(), vec![WriterJob::Close]);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos -E 'test(open_complete) | test(sdp_lookup) | test(link_half) | test(power_off) | test(host_dropping) | test(wins_over) | test(failed_job)'`. Expected: FAIL.
- [ ] **Step 3: Implement `open_state.rs` and `writer.rs`, then `sys/delegate.rs`, `sys/open.rs` and the adapter's
  `open`.**
- [ ] **Step 4: Run** the unit tests, the macOS cross clippy and `scripts/check-ffi-lints.sh`.
  Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: RFCOMM channel"`.

### Task M4b (macos): connect and disconnect notifications

**Files:**
- Create: `crates/dc-transport-macos/src/sys/notify.rs`, `crates/dc-transport-macos/src/notify_rule.rs`.
- Modify: `crates/dc-transport/src/iobluetooth.rs`.

**Interfaces:**
- Produces, cfg-free in `notify_rule.rs` (review I8): `pub fn notify_event(seen: &mut
  BTreeSet<[u8; 6]>, addr: [u8; 6], paired: bool, connected: bool) -> Vec<RawEvent>`. Unpaired
  devices give nothing. The first time a paired address is seen it gives `[Changed(addr),
  Connected(addr) or Disconnected(addr)]`; later, only the connect or disconnect event. macOS
  reports no pairing changes, and the module docs say so.
- Produces, `cfg(target_os = "macos")`: `pub fn events(&self) -> mpsc::Receiver<RawEvent>`
  (review I13): it creates the bounded channel (16) **on the calling side** and sends
  `Job::Subscribe(tx)` to the thread, so nothing waits for a reply. If that send fails
  (`Timeout` on a full queue, or `Stopped`), it drops `tx`, logs `debug!(error = .., "event
  subscription not delivered")` and returns the receiver, which is then already closed; dc-api
  handles a closed stream. On the thread, `Job::Subscribe` adds `tx` to the `Fanout<RawEvent>`.
- `MacTransport` implements `events`.
- API calls:
  - A `define_class!` `DcConnectObserver` with `connected:device:` and `disconnected:device:`.
  - Registered once on the thread, when the first subscriber arrives:
    `IOBluetoothDevice::registerForConnectNotifications_selector(Some(&observer),
    Some(sel!(connected:device:)))`; on each connect, `registerForDisconnectNotification_selector`
    on that device.
  - Each callback runs `notify_event` and `Fanout::emit`s the result.
  - When the fan-out becomes empty, every notification is `unregister()`ed.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn notifications_follow_paired_devices_and_announce_new_ones() {
    // Behaviour defined here, matching watch_events_follow_paired_devices_only on Windows.
    const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
    let mut seen = BTreeSet::new();
    assert_eq!(notify_event(&mut seen, A, false, true), vec![]);
    assert_eq!(notify_event(&mut seen, A, true, true), vec![RawEvent::Changed(A), RawEvent::Connected(A)]);
    assert_eq!(notify_event(&mut seen, A, true, false), vec![RawEvent::Disconnected(A)]);
    assert_eq!(notify_event(&mut seen, A, true, true), vec![RawEvent::Connected(A)]);
}
```

- [ ] **Step 2: Run** `cargo nextest run -p dc-transport-macos notifications`. Expected: FAIL.
- [ ] **Step 3: Implement `notify_rule.rs`, `sys/notify.rs` and the adapter's `events`.**
- [ ] **Step 4: Run** the unit tests, the macOS cross clippy and `scripts/check-ffi-lints.sh`.
  Expected: PASS.
- [ ] **Step 5: Commit** `git commit -s -m "dc-transport-macos: connect and disconnect notifications"`.

**Hardware gate HW-M (owner, after M4b, before R1).** The M4b PR's test build. Run checklist
steps M-1 to M-12. HW-M0 already answered the threading question; this gate checks the full link:
open, battery, mode change, live change, power-off and reconnect.
- Pass: R1's macOS half may start.
- A failing step: a fix task on the macOS track starting with a failing test at the pure seam the
  failure points to; R1 waits.

### Task M5 (macos, runs second: after M1, needs S2): test build (.app in .dmg, ad-hoc signed)

**Files:**
- Create: `packaging/macos/Info.plist.in`, `crates/dc-cli/build.rs`, `scripts/package-macos.sh`,
  `.github/workflows/test-build-macos.yml`.

**Interfaces:**
- Consumes: `scripts/stage-release.sh` (S2).
- `Info.plist.in` keys:
  - `CFBundleIdentifier` `me.devanshchoubey.device-center` (settled by the owner; permanent for
    TCC grants);
  - `CFBundleName` and `CFBundleDisplayName` `device-center`, `CFBundleExecutable`
    `device-center`;
  - `CFBundleShortVersionString` and `CFBundleVersion` `@VERSION@`, `CFBundlePackageType`
    `APPL`;
  - `LSMinimumSystemVersion` `11.0`, `NSHighResolutionCapable` true;
  - `NSBluetoothAlwaysUsageDescription`: "device-center connects to the Bluetooth headphones
    you paired, to show their battery and change their settings. It does not scan for other
    devices or use the network."
  - derived-doc: https://developer.apple.com/documentation/bundleresources/information-property-list/nsbluetoothalwaysusagedescription
    (read 2026-11-30).
- `crates/dc-cli/build.rs`:
  - Only when `CARGO_CFG_TARGET_OS == "macos"`, it writes the plist with `CFBundleIdentifier`
    `me.devanshchoubey.device-center.dc` and the same usage string to `OUT_DIR`. The probe
    plist in M2b uses `me.devanshchoubey.device-center.probe`. It then emits
    `cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,<OUT_DIR>/Info.plist` and
    `cargo:rerun-if-changed=build.rs`.
  - This gives the bare `dc` binary a usage string, so TCC prompts instead of aborting.
  - Build scripts may unwrap (B2 exempts them). The version comes from `CARGO_PKG_VERSION`.
- `scripts/package-macos.sh <version> <target> <bin-dir> <out-dir>`:
  1. Stage with `stage-release.sh` into `<stage>`.
  2. Build `device-center.app/Contents/{Info.plist,MacOS/device-center,MacOS/dc,Resources/}`.
     The docs and licences go under `Contents/Resources/`.
  3. Sign with `codesign --force --sign - --timestamp=none device-center.app/Contents/MacOS/dc`,
     then the same for the `.app`. This is an ad-hoc signature: no Developer ID, no
     notarisation (§7).
  4. Check with `codesign --verify --strict device-center.app` and `plutil -lint`.
  5. Build `hdiutil create -volname "device-center <version>" -srcfolder <dmgroot> -format UDZO
     -ov <out-dir>/device-center-<version>-<target>.dmg`. `<dmgroot>` holds the `.app`, a
     symlink `Applications -> /Applications`, and `README.md`, `LICENSE` and `SOURCE`.
  6. Verify with `hdiutil verify`.
- The workflow is like W5:
  - It runs on `macos-latest` with target `aarch64-apple-darwin`.
  - Trigger paths: `crates/dc-transport-macos/**`, `crates/dc-transport/**`, `crates/dc-api/**`,
    `crates/dc-app/**`, `crates/dc-cli/**`, `packaging/macos/**`, `scripts/package-macos.sh`,
    `scripts/stage-release.sh`, and this file.
  - Smoke test: `device-center.app/Contents/MacOS/dc --help`. Also run `otool -s __TEXT
    __info_plist …/dc | head`, which fails if the section is missing.
  - The artifact is `device-center-<version>-aarch64-apple-darwin-test`.

- [ ] **Step 1: Write the failing check.** The workflow's verify steps (`codesign --verify`,
  `plutil -lint`, `hdiutil verify`, `otool` section check) are the test.
- [ ] **Step 2: Push.** The run fails at packaging (`package-macos.sh` missing).
- [ ] **Step 3: Write `Info.plist.in`, `build.rs` and `package-macos.sh`.** Check locally with
  `cargo clippy -p dc-cli --target aarch64-apple-darwin -- -D warnings`, which runs `build.rs`
  for the Apple target.
- [ ] **Step 4: Push again.** Expected: the run is green and the `.dmg` artifact downloads.
- [ ] **Step 5: Commit** `git commit -s -m "macOS test build: ad-hoc signed .app in .dmg with Bluetooth usage string"`.
  The PR description links the artifact and the checklist section "macOS".

---

## Release

### Task S4 (shared, after gates HW-W2 and HW-M, before R1): merge `main` into `m3`

`main` keeps moving while M3 runs: the 0.1.0 release, any 0.1.x fixes, the `## 0.1.0` (and
`0.1.x`) `CHANGELOG.md` sections and the crate versions they set. R1 bumps those versions and adds
`## 0.2.0` on top. So `m3` must contain them first, or R1's version and changelog edits conflict
with `main` when `m3` merges.

- [ ] **Step 1:** On a branch `m3-sync` cut from `m3`, run `git fetch origin` and then `git merge
  origin/main`. Do not rebase: task PRs already merged into `m3` keep their commits.
- [ ] **Step 2:** Resolve conflicts, keeping both sides. In `CHANGELOG.md`, `main`'s released
  sections stay as they are, below `## Unreleased`. Every `crates/*/Cargo.toml` `version` takes
  `main`'s value. `scripts/workspace-version.sh` must print that one version.
- [ ] **Step 3:** Run the local targeted checks, then open a PR `m3-sync` → `m3`. Every CI gate
  and both test builds must be green. Merge it with a merge commit.
- [ ] **Step 4:** Commit the merge with `git commit -s` as DevanshChoubey; the message is "Merge
  main into m3 before the 0.2.0 release".

### Task R1 (shared, after S4): 0.2.0 pipeline

**Where it runs:**
- R1's branch is cut from `m3`, and its PR targets `m3`.
- Every manual `workflow_dispatch` run of `release.yml` in Steps 2 and 4 runs on that branch or
  on `m3`, and never creates a release.
- The `v0.2.0` tag is pushed **only from `main`, after `m3` has merged into `main`** (and after
  R2). `release.yml` runs on `push: tags` and builds whatever commit the tag names, so a tag on
  `m3` would release unmerged code.

**Files:**
- Modify:
  - `.github/workflows/release.yml`;
  - `version = "0.2.0"` in **every** `crates/*/Cargo.toml`, including the two new crates (re-review
    N3). The root `[workspace.package]` has no `version`, and each crate sets its own `0.1.0`.
    `scripts/workspace-version.sh` reads them and fails unless all agree, which is the check
    that none was missed. Moving to `version.workspace = true` is a separate change, not part
    of R1.
  - `CHANGELOG.md`, `README.md`, `docs/devices.md`.
- Delete: `.github/workflows/test-build-windows.yml`, `.github/workflows/test-build-macos.yml`.
  `release.yml` takes over their PR builds.

**Edits to `release.yml`** (each one is a reviewable item):
1. `on.pull_request.paths`: add `crates/**`, `packaging/**`, `scripts/**` (already there), so a
   transport PR still produces test builds.
2. `build.matrix.include`: add
   `{ target: x86_64-pc-windows-msvc, os: windows-latest, package: windows }` and
   `{ target: aarch64-apple-darwin, os: macos-latest, package: macos }`. The two Linux rows get
   `package: tar`.
3. Keep the existing top-level `defaults: run: shell: bash` (already in `release.yml` at
   f7daaf3, lines 23-27). It already makes the scripts run in Git Bash on Windows, so there is
   nothing to add (re-review N9).
4. Smoke test: on Windows use `target/release/dc.exe` and `device-center.exe`. Run
   `device-center --help` on Windows only if it prints with the GUI subsystem; otherwise only
   `dc.exe`. This is to be decided in the PR from the run log.
5. "Record the glibc floor": `if: runner.os == 'Linux'`.
6. Package step: a `case "$PACKAGE"` over `tar` → `package-release.sh`, `windows` →
   `package-windows.sh` and `macos` → `package-macos.sh`.
7. Upload `path:` `dist/*.tar.gz`, `dist/*.zip` and `dist/*.dmg`, with `if-no-files-found:
   error` per matrix row. Each row produces exactly one file.
8. `checksums`: `scripts/write-checksums.sh dist 5`, for two Linux tarballs, one zip, one dmg and
   the vendor tarball. The comment above it is updated.
9. `release`: `gh release create "$TAG" dist/*.tar.gz dist/*.zip dist/*.dmg dist/SHA256SUMS …`.
   - The notes text adds one paragraph per OS: Windows `.zip` (unsigned: SmartScreen warns) and
     macOS `.dmg` (ad-hoc signed: right-click › Open the first time).
   - The `libdbus-sys` sentence is limited to "the Linux binaries".

**CHANGELOG `## 0.2.0`:**
- "Added: Windows (x86_64, .zip) and macOS (Apple silicon, .dmg) builds, with Bluetooth
  backends over WinRT and IOBluetooth."
- Then, verbatim until R2 changes it: "**Windows and macOS are unverified until tested on
  hardware**: nothing on them has been checked on a real device yet. See
  `docs/m3-hardware-checklist.md`."
- "Known gaps: macOS cannot forget a device from device-center (remove it in System Settings);
  no L2CAP or GATT devices; Intel Macs are not built."

**README:**
- The status table rows "Windows" and "macOS" read "Bluetooth backend written; **unverified
  until tested on hardware**".
- The Install section lists the .zip and .dmg, with the SmartScreen and Gatekeeper steps.

**docs/devices.md:**
- The WH-1000XM4 row's Windows and macOS cells are 🟡 (Untested).
- Every other Sony v1 row that is 🟡 on Linux becomes 🟡 on both, since the same code path is
  untried.
- [ ] **Step 1: Write the failing check.** Add a step in `release.yml`'s `checksums` job:
  `test "$(ls dist | grep -cE '\.(tar\.gz|zip|dmg)$')" -eq 5`. It fails before edits 2–7.
- [ ] **Step 2: Run** the workflow with `workflow_dispatch` on the branch. Expected: the count
  check fails.
- [ ] **Step 3: Make the edits above.**
- [ ] **Step 4: Run** `workflow_dispatch` again. Expected:
  - all five artifacts and `SHA256SUMS`;
  - `sha256sum --check` passes in the release job's check, simulated with `act` or by
    downloading the artifacts;
  - the README and CHANGELOG say "unverified until tested on hardware".
- [ ] **Step 5: Commit** `git commit -s -m "Release 0.2.0 pipeline: Windows zip and macOS dmg"`.

### Task R2 (shared, gated on the owner's written report): mark what was verified

**Files:**
- Modify: `docs/devices.md`, `CHANGELOG.md` `## 0.2.0`, `README.md` status rows.

- [ ] **Step 1:** For each OS, copy the owner's checklist results into the WH-1000XM4 row:
  - ✅ only if every core step (W-1…W-9 / M-1…M-10) passed on a setup the owner tested;
  - ⚠️ with the failing step numbers otherwise.
  - Fill "Firmware tested" from `dc status` "Firmware", and "Reported by / date" and "What was
    checked" (the step ids) from the report (E2).
  - Other models stay 🟡.
- [ ] **Step 2:** Replace the CHANGELOG sentence with exactly what was checked: "Verified on
  Windows 11 <build> and macOS <version> with a WH-1000XM4 (firmware <x>) for: <steps>. Not
  verified: <steps>." Do the same in the README rows.
- [ ] **Step 3: Commit** `git commit -s -m "docs: record the owner's Windows and macOS hardware checks (E2)"`.
  This task never runs without the report, and the plan does not claim any verification itself.

---

## Hardware checklist (owner): content of `docs/m3-hardware-checklist.md`

Use the test build from the track's PR: the **Checks** tab › the workflow run › **Artifacts**.
After 0.2.0 the release files work too. Pair the WH-1000XM4 in the OS settings first and
connect it. In every command below, `<id>` is the short id `dc list` prints.

**When a step fails, capture all of these and attach them to the report:**
1. The OS version: Windows `winver`; macOS  › About This Mac.
2. `dc --log debug list 2> list-log.txt` and `dc --log debug status <id> 2> status-log.txt`.
3. `dc record <id> --out xm4-<os>.txt` for about 20 s while you press the headphones' NC/ambient
   button. The fixture has the address and name replaced.
4. For a frame-level problem only: `dc --trace-frames status <id> 2> frames.txt`. Frames can hold
   personal data (firmware, settings). Read it before sharing.
5. A screenshot of the app in the failing state.

**Redaction check before sharing.** Find the headphones' real address:
- Windows: Settings › Bluetooth & devices › Devices › the XM4 › More Bluetooth settings ›
  Hardware › Properties › Details › "Bluetooth device address".
- macOS: hold ⌥ and click the Bluetooth menu-bar icon.

Then search every captured file for its last four hex digits, with and without the separator:
- Windows: `findstr /i "0a:ff 0aff 0a-ff" *.txt`
- macOS: `grep -iE "0a:ff|0aff|0a-ff" *.txt`

Expect no match. A match is a D7 bug: report it and do not share the file.

### Windows (x86_64, Windows 10 22H2 or 11)

- **W-0 Install.** Unzip `device-center-<v>-x86_64-pc-windows-msvc.zip`. Open PowerShell in the
  folder. If SmartScreen blocks `device-center.exe`: **More info › Run anyway**. The build is
  unsigned.
- **W-1 List.** `.\dc.exe list`. Expect one line with a short id, the name, `WH-1000XM4` and
  `connected`.
  - "model not recognised" is a failure: capture `--log debug list`. The `listed` line shows the
    modalias and UUIDs Windows gave.
- **W-2 Address order** (Calls made item 10). Run `.\dc.exe list` twice and expect the same short
  id. Then connect the XM4 to Linux with the same id key copied from
  `%APPDATA%\device-center\` to `~/.local/share/device-center/`. The same short id there
  confirms the byte order. This is optional; if skipped, the address test stays `pending`.
- **W-3 Battery.** `.\dc.exe status <id>`. Expect a battery percentage marked live or snapshot
  with a time, plus firmware. Compare it with the headphones' own voice prompt (short press of
  the power button). Never "0%" when unknown.
- **W-4 Mode switch.** Run `.\dc.exe set <id> mode ambient --level 10`, then `.\dc.exe set <id>
  mode nc`. Each prints confirmed, and you hear the change. `.\dc.exe status <id>` shows the new
  mode.
- **W-5 Live change.** `.\dc.exe watch <id>`; press the NC/ambient button on the headphones. Each
  press prints a new mode within about 2 s. Ctrl-C ends it.
- **W-6 Disconnect, nothing stale shown as current.** Keep `watch` running and switch the
  headphones off.
  - Expect a "link lost" line, and later values that are stale.
  - `.\dc.exe status <id>` must not show the battery as live: it shows it as earlier (stale) or
    not connected.
- **W-7 Reconnect.** Switch the headphones on. `watch`, or a new `status`, shows them connected
  again with live values within about 30 s and no manual step.
- **W-8 App.** Run `device-center.exe`.
  - Home shows the XM4 card. The headphones page shows the battery.
  - Change the listening mode: it shows pending, then confirmed.
  - Switch the headphones off: the page marks values as earlier or stale and shows the link
    lost. Switch them on: it recovers.
  - No console window opens.
- **W-9 Bluetooth off.** Turn Bluetooth off in Settings, then `.\dc.exe list`. Expect exactly
  `Cannot list paired Bluetooth devices: Bluetooth error: the Bluetooth adapter is switched off`
  and exit code 1. With the app open, the same change shows the devices as not connected, and
  turning Bluetooth on again recovers without restarting the app. Check with `$LASTEXITCODE`. Turn
  Bluetooth back on.
- **W-10 Forget** (optional, sensitive; you will have to pair again).
  - In the app, open the headphones page › Forget. The dialog names the device and model;
    confirm.
  - The XM4 disappears from Windows Settings › Bluetooth.
  - Pair again afterwards.

### macOS (Apple silicon, macOS 11 or later)

- **M-0 Install.** Open `device-center-<v>-aarch64-apple-darwin.dmg` and drag `device-center`
  to Applications. The first launch: Finder › Applications › right-click `device-center` ›
  **Open** › Open. It is ad-hoc signed; Gatekeeper warns once.
- **M-1 Does `dc` prompt or die** (do this first). In Terminal, run
  `/Applications/device-center.app/Contents/MacOS/dc list`.
  - Expect a Bluetooth permission prompt, for Terminal or for `dc`. Allow it.
  - If the process instead ends with "Abort trap", or the log mentions a missing usage
    description, record it: the embedded plist did not take effect.
  - Capture `log show --last 2m --predicate 'process == "tccd"' > tcc.txt`. That file names
    apps, not devices, but read it before sharing.
- **M-2 App permission.** Launch the app. Expect the prompt to quote "device-center connects to
  the Bluetooth headphones you paired …". Allow it.
- **M-3 List.** As W-1, with `…/MacOS/dc list`.
- **M-4 Battery.** As W-3.
- **M-5 Mode switch.** As W-4.
- **M-6 Live change.** As W-5.
- **M-7 Disconnect, nothing stale shown as current.** As W-6.
- **M-8 Reconnect.** As W-7.
- **M-9 App.** As W-8, without the console check.
- **M-10 Permission denied.**
  - Turn off device-center (and Terminal) in System Settings › Privacy & Security › Bluetooth.
    Run `…/dc list`: expect exactly `Cannot list paired Bluetooth devices: Bluetooth error:
    device-center is not allowed to use Bluetooth; allow it in the system's privacy settings`
    and exit 1.
  - With the XM4 still connected, open the app: the XM4 card shows that same reason followed by
    "If this stays after you fix it, switch the headphones off and on to try again."
  - Turn it back on **without touching the headphones**. Within a few seconds the app's XM4
    card shows battery and settings again (round-2 ruling R2-1: the first successful listing
    after the failed one retries the open once). If it still shows the reason after 10 s,
    switch the XM4 off and on. Record which of the two was needed in the report.
  - Also check Bluetooth off (Control Center): expect `Cannot list paired Bluetooth devices:
    Bluetooth error: the Bluetooth adapter is switched off`.
- **M-11 Forget.** In the app, Forget › confirm. Expect the message "macOS does not let apps
  unpair a device; remove it in System Settings > Bluetooth". The pairing stays.
- **M-12 Identity facts (cold SDP cache).** With the XM4 connected: `dc list` shows its UUIDs and
  PnP ID; repeat after a reboot of the Mac, and after the XM4 was paired on a different Mac or OS
  install. A paired device with a cold cache shows as "not identified yet", never "not
  recognised" or "not supported"; after M4b's one-shot SDP query it identifies and the card
  fills in. (Unverified before this gate: whether macOS keeps SDP records for every paired
  device across reboots.)

Report per step: pass or fail, the OS version, the XM4 firmware from `dc status`, the date and
the captured files.

---

## Cross-compile findings

Re-run on 2026-11-30 (review I2) on this Linux machine with toolchain 1.100 and the
`x86_64-pc-windows-msvc` and `aarch64-apple-darwin` targets. No Windows SDK, MSVC, Xcode or macOS
SDK was present. The probe crate (session scratchpad, not the repo) used **exactly the S1
dependency and feature lists**, which fetched objc2-core-bluetooth 0.3.2 from crates.io; the first
run's crate had a smaller set and no objc2-core-bluetooth, so its claim did not hold.
- **The S1 list needed one fix:** `objc2-core-bluetooth` has no `objc2` feature (`objc2` is a
  required dependency there), so `features = ["std", "objc2", "CBManager"]` fails resolution.
  S1 now lists `["std", "CBManager"]`.
- **`cargo clippy --target x86_64-pc-windows-msvc -- -D warnings` passes** with `windows` 0.62.2
  (features including `Devices_Radios`), `windows-future` and `windows-collections` 0.3.2.
  - The probe awaited `GetDefaultAsync`, `GetRadioAsync`, `FromBluetoothAddressAsync` and
    `GetRfcommServicesWithCacheModeAsync` inside one `async fn` and asserted it `Send`: passes.
  - **`windows_future::IAsyncInfo` is `!Send`.** Holding one across an `.await` made the future
    `!Send` (compile error). Holding a clone of the operation instead, and casting to
    `IAsyncInfo` only inside `Drop`, keeps it `Send` and compiles: that is W3's `CancelOnDrop`.
    `IAsyncInfo` lives in `windows_future`, not `windows::Foundation`.
- **`cargo clippy --target aarch64-apple-darwin -- -D warnings` passes** with the objc2 stack,
  including `objc2-core-bluetooth` 0.3.2 and the `NSRunLoop`/`NSThread`/`NSDate` features.
  - `unsafe { CBManager::authorization_class() }` compiles and returns `CBManagerAuthorization`
    (`.0: isize`). `authorization()` is a deprecated **instance** method
    (`src/generated/CBManager.rs:124-127`); the class property is at :144. Raw values are at
    :60-66.
  - `Send` assertions **fail** for `Retained<NSArray<IOBluetoothDevice>>` from
    `pairedDevices()` and for `CFRetained<CFRunLoop>`: IOBluetooth objects stay on the run-loop
    thread (M2b, M3), and the cross-thread `Waker` needs its own `unsafe impl Send/Sync` (M2b).
- **Linking does not work locally.** `cargo test --no-run --target x86_64-pc-windows-msvc` fails
  with "linker `link.exe` not found"; Apple targets need Apple's `ld`. Locally the OS code is
  type-checked and linted only. Unit tests run natively on the `windows-latest` and
  `macos-latest` CI runners; the `sys` layers run only on the owner's hardware (gates HW-W,
  HW-W2, HW-M0, HW-M).
- CI's `cross-check` job today runs only `cargo check --target` for x86_64-pc-windows-msvc,
  aarch64-apple-darwin and x86_64-apple-darwin. S1 adds `cargo clippy --target` there, because
  cfg-gated code is linted nowhere today; S1's dead-code attribute rule keeps those runs clean.
- Build scripts (M5's `crates/dc-cli/build.rs`, M2b's `crates/dc-transport-macos/build.rs`) run
  on the host during cross clippy. They read `CARGO_CFG_TARGET_OS`, not `cfg!(target_os)`.

## Owner rulings (settled 2026-11-30)

None of these is open. They are recorded here so implementers and reviewers do not reopen them.
- **GATT:** deferred until a device needs it.
- **Vibrancy:** a later app task, mock first.
- **Intel Macs:** not built; 0.2.0 ships Apple Silicon only.
- **Windows installer:** 0.2.0 ships a `.zip`, no Inno Setup installer.
- **macOS Forget:** the action stays, with the honest `Unsupported` message.
- **Bundle identifier:** `me.devanshchoubey.device-center` (and `.dc`, `.probe` for the
  embedded plists).
- **Minimum OS versions:** Windows 10 22H2 and macOS 11. Only setups the owner tested count as
  verified.
- **Narrowed start test:** accepted, with per-OS start tests (Calls made item 11).
- **Merge order:** `m2-release` is already in `m3` (it merged into `m2-app` at f7daaf3, PR #20,
  and `m3` is cut from there). `main` merges into `m3` before R1 (Task S4). `m3` merges into
  `main` after R2, and only then is `v0.2.0` tagged.
- **Windows console:** the GUI app has no console window.
- **Windows address byte order:** provenance stays `pending` until checklist step W-2.
