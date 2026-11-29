# device-center design

Status: draft for the owner's review, 2026-11-29.
Inputs: `docs/engineering-rules.md` (the rules; this document does not restate them), the approved
mock `design/mock/index.html` with `design/mock/NOTES.md`, and BudsLink at
`c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.

## 1. Intent

One desktop app, on Linux, Windows and macOS, for the Bluetooth gadgets a person owns: see
battery for every part, switch noise control, set EQ and device settings, and later read a watch
or band, without each brand's phone app. Vendors ship these controls only for phones (and Apple
only for its own platforms), so on a laptop people get nothing. BudsLink solved the protocols for
Linux in GNOME JavaScript; device-center ports those protocols to Rust and runs them on all
three desktops behind an app that looks like the approved mock.

Success for the first release: the owner's Sony WH-1000XM4 works end to end on Linux from both
the CLI and the app (battery, listening mode, ambient level, EQ, the settings its model table
lists), every screen matches the mock, and no screen ever shows a value as current when it is not.

## 2. Goals, non-goals, anti-goals

Goals
- Headphones and earbuds first, ported brand family by brand family from BudsLink.
- Linux, Windows and macOS from one codebase; same features wherever the OS allows them.
- An app (`dc-app`) and a CLI (`dc-cli`) with the same capabilities and the same confirmations.
- A design that takes watches, bands and rings later without reworking the core (device classes,
  parts and capability tables are generic from day one).

Non-goals (for now)
- Firmware updates, phone-style companion features (notification mirroring, contacts sync).
- Audio routing or playback control beyond what a device's own protocol exposes.
- Mobile platforms.
- Watches before the owner makes the upstream licence decision (rule G6).

Anti-goals (failure even if it works)
- Showing a stale, guessed or default value as current (A1, A2).
- An optimistic UI, or a silent retry of a write (A5).
- Any network traffic, telemetry or account (D6).
- A screen that drifts from the mock (F7).

## 3. Constraints

- Licence GPL-3.0-or-later (derivative of BudsLink); dependency licences per `deny.toml`.
- Rust 2024, toolchain pinned in `rust-toolchain.toml`; the lint set in `Cargo.toml` is binding.
- On Linux, BlueZ only over D-Bus; no linking `libbluetooth` (B8).
- `unsafe` only in named platform FFI crates (B1).
- GitHub Actions is off while the repo is private; gates are run locally before every push.

## 4. Approaches considered

### 4.1 UI toolkit (owner's decision: egui)

| Option | Fidelity to the mock | Cost |
| --- | --- | --- |
| **egui / eframe on wgpu (chosen)** | Everything is drawable: gradients as meshes, soft shadows natively, in-app glass blur through a custom wgpu paint callback, desktop blur behind the window through OS vibrancy | Glass and gradient widgets are ours to build; no blur behind the window on GNOME |
| Dioxus desktop (webview) | Mock CSS carries over almost unchanged | System webview dependency (WebKitGTK on Linux), heavier, API churn |
| Tauri | Same as Dioxus | Adds a JavaScript/TypeScript front end and toolchain |

The owner chose egui. The rules (C1, C2, D1, E1) already assume it; nothing in them changes.

### 4.2 Bluetooth access

| Option | Verdict |
| --- | --- |
| One cross-platform crate (`btleplug`) | Rejected as the base: Bluetooth LE only, and the audio protocols we port are classic RFCOMM / L2CAP. May be used inside the LE half of a backend later. |
| **Native backend per OS behind one `Transport` trait (chosen)** | BlueZ over D-Bus (`bluer`) on Linux, WinRT (`windows` crate) on Windows, IOBluetooth / CoreBluetooth (`objc2` bindings) on macOS. Matches rule C3 and lets every test run on recorded bytes. |
| Port BudsLink's GLib socket layer | Rejected: Linux-only by nature. |
| Our own Bluetooth host stack in Rust, talking to the adapter over HCI | Rejected: the control channel (RFCOMM / L2CAP) runs on the same link the OS stack already uses to play audio to the headphones. Two host stacks cannot share one controller or one link, so taking the adapter would cut the OS's audio. It would also need a driver swap on Windows, is not permitted on macOS, and needs BlueZ shut out of the adapter on Linux. |

Checked 2026-11-29: no maintained cross-platform crate covers classic RFCOMM / L2CAP.
`btleplug` (0.13.5) and `bluest` (0.6.9) are Bluetooth LE only; `bluetooth-serial-port` was last
released in 2019. Per-OS building blocks exist and are maintained: `bluer` 0.17 (BlueZ),
`windows` 0.62 (WinRT), `objc2-io-bluetooth` 0.3 (IOBluetooth). `dc-transport` is our one Rust
API over them.

### 4.3 How to port

| Option | Verdict |
| --- | --- |
| Transliterate the JavaScript file by file | Rejected (G2): inherits GObject signal structure and BudsLink's silent retries. |
| **Port behaviour per brand family (chosen)** | Frame layouts, opcodes, checksums, timeouts and model tables translated faithfully into a pure codec module plus a model table; session logic (ack waiting, init sequence) goes to `dc-api` in our own structure. |

## 5. Architecture

```
 dc-app (egui)      dc-cli
      \               /
       \  dc-api  ----        device manager, runtime, sessions, write state, reconnect
          |      \
          |    dc-protocol    pure codecs + model tables, one module per brand family
          |
      dc-transport            Transport trait + BlueZ / WinRT / IOBluetooth backends
          |
   OS Bluetooth stack
 dc-core: shared types, used by all
```

Front ends see only `dc-api` and `dc-core` (C1). Crates appear when their first real code lands.

### 5.1 `dc-core`

- `DeviceId`: an opaque stable id derived from the Bluetooth address (a keyed hash), so the
  address itself never travels past `dc-api` and never reaches logs (D7).
- `DeviceClass` (headphones, earbuds, watch, band, ring, mic, other) and `Brand` (closed enums, A3).
- `Part` (single, left, right, case, watch, ...) and `PartReading<T> { part, reading }`.
- `Reading<T>`: exactly one of `Value { value: T, freshness: Freshness }`,
  `Unsupported { reason }`, or `Error(ReadError)`; `ReadError` distinguishes not connected,
  model not recognised, feature not on model, no reply, link dropped (A1).
- `Freshness`: `Live { received_at }`, `Snapshot { read_at }`, `Stale { since }` (A2).
- `Battery { percent: u8 (0..=100), charging: Option<bool> }`; no float anywhere (A8).
- `LinkState`: connecting, connected, reconnecting, lost { at }, not connected { last_seen }.
- `ActionRisk`: read, write, sensitive { kind } (A4).
- `WriteState<T>`: `Confirmed(T)`, `Pending { requested: T, last_confirmed: T, since }`,
  `NotConfirmed { requested: T, last_confirmed: T }` (A5). This is what the mock's pending
  outline and "Still on ..." line draw.
- `Clock` trait-free value: a handle the caller passes in; tests use a fixed clock (C6, E5).

### 5.2 `dc-protocol`

One module per BudsLink family: `sony` (v1 and v2 framing), then `galaxy_buds`, `nothing`,
`soundcore`, `airpods` (AAP over L2CAP), `bose`, `gfps`, `google`, `opo`, `redmi`, `edifier`,
`senh`, `cambridge`, in the order set in section 8.

Each module provides:
- `encode(Command) -> Vec<u8>` and a stateful `Decoder` that takes byte chunks and yields
  `Result<Message, FrameError>` (handles split and joined frames, verifies length, checksum and
  sequence, A8; unknown opcodes become `Message::Unknown { opcode, len }`, A9).
- A model table: one entry per model (data, not code; A10), translated from BudsLink's
  `deviceConfigs/*.js`: match rules (BlueZ modalias prefix, name pattern, service UUID), the
  transport profile (RFCOMM service UUID or channel, L2CAP PSM, GATT service), parts, and
  capability flags (e.g. for WH-1000XM4: single battery, ambient sound control, wind noise
  reduction, speak-to-chat, six-band EQ, DSEE upsampling, auto power off, multipoint indicator).
- The protocol's own timing constants (ack timeout, init sequence), as data for `dc-api`.

No I/O, no async, no clock; everything is testable with byte slices.

### 5.3 `dc-transport`

```rust
pub trait Transport: Send + Sync {
    async fn paired_devices(&self) -> Result<Vec<PairedDevice>, TransportError>;
    async fn open(&self, dev: &PairedDevice, profile: &LinkProfile) -> Result<Link, TransportError>;
    fn events(&self) -> EventStream; // paired/connected/disconnected, bounded
}
// Link: an async byte stream (read chunks, write frames) plus close(); cancel-safe.
```

`PairedDevice` carries the address (inside `dc-transport`/`dc-api` only), name, modalias where
the OS offers it, and the advertised service UUIDs, which is what model matching needs.

| OS | Classic RFCOMM | L2CAP (AirPods, some Bose) | Bluetooth LE GATT |
| --- | --- | --- | --- |
| Linux | `bluer` (D-Bus through the `dbus` crate; built with `libdbus-sys`'s `vendored` feature so no system dev package is needed, B8): register a BlueZ `Profile1` for the service UUID (as BudsLink's `profileManager` does), fall back to a direct RFCOMM channel connect | `bluer` L2CAP sockets | `bluer` GATT |
| Windows | `RfcommDeviceService` + `StreamSocket` (WinRT) | **Not available**: on Windows, L2CAP is reached only by kernel-mode profile drivers through BRBs; user mode gets RFCOMM (Winsock / WinRT) and GATT, not L2CAP. A signed kernel driver is out of scope; such models return `Unsupported { reason: "L2CAP not available on Windows" }` | `GattDeviceService` (WinRT) |
| macOS | `IOBluetoothDevice.openRFCOMMChannelAsync` via `objc2-io-bluetooth`; IOBluetooth delivers callbacks on a run loop, so the backend runs one dedicated thread with a run loop and bridges to tokio channels | `openL2CAPChannelAsync` | CoreBluetooth |

Windows and macOS code lives in `dc-transport-windows` and `dc-transport-macos` (the only crates
allowed `unsafe`, B1), re-exported by `dc-transport` behind `cfg(target_os)`. A `Recorded`
transport replays fixture files for tests and is also how the CLI's `--replay` works.

### 5.4 `dc-api`

- Owns one multi-thread `tokio` runtime on background threads (D1). Front ends call
  non-blocking methods that return a `Ticket<T>`; the app polls tickets each frame.
- `DeviceManager`: lists paired devices, matches each to a model table entry (modalias, then
  name pattern, then service UUID; no match = "model not recognised"), and opens one `Session`
  per supported connected device. Sessions run independently; one slow device never blocks
  another (D2).
- `Session`: runs the family's init sequence, then a loop: decode incoming frames into state
  updates, send queued commands one at a time, wait for the matching ack or state notification
  with the protocol's timeout.
- State: a `DeviceSnapshot` per device (link state, `Reading<Battery>` per part, listening mode
  as `WriteState`, settings as `WriteState`, model, capabilities) published through a bounded
  `tokio::sync::watch` per device plus a bounded event channel; a repaint callback
  `Arc<dyn Fn() + Send + Sync>` wakes the UI (D2).
- Writes: `set(device, Setting)` checks the capability table, checks `ActionRisk` (sensitive
  actions need a `Confirmation` token the front end obtains by showing the dialog), moves the
  value to `Pending`, sends once, and moves to `Confirmed` on the matching ack/notification or
  `NotConfirmed` after the timeout. Never resent automatically (A5). **Deviation from BudsLink**,
  recorded in `docs/upstream-sync.md`: BudsLink moves on after a 300 ms missed ack and re-asks
  pending requests up to four times; we re-ask *reads* on the same schedule but never re-send a
  write.
- Link loss: on disconnect every reading turns `Stale { since }` immediately; reconnect runs with
  backoff and is cancellable (D3, D4). Closing releases every socket.
- Low-battery alerts at the thresholds in Settings (default 20/10/5% as in the mock), raised
  once per crossing, only from live or snapshot readings.
- Persistence: a small config file (names the user chose, thresholds, tray and login options) in
  the OS config directory; health data, when it exists, in the data directory (D7). No device
  address is written in clear; `DeviceId` is the key.

### 5.5 `dc-app` (egui)

- `eframe` with the wgpu renderer. The screen set, copy and states are exactly the mock's
  (F6, F7): Home, device pages per class, sub pages, Add device, Settings, confirmations, tray
  popover.
- A `theme` module holds the mock's tokens one to one (colours for dark and light, radii, spacing,
  type sizes, per-device tones) so screens never hard-code values.
- A small widget kit mirroring the mock's building blocks: glass panel, device stage (radial
  gradient mesh + drawing), battery numerals with bar, battery ring, segmented listening-mode
  control with pending/failed states, grouped rows, switch, capsule button, dialog.
- Glass: a wgpu paint callback that blurs what is already drawn under a panel's rect and
  composites the tint on top. Behind the window: `window-vibrancy` on macOS and Windows 11; on
  Linux the window background is the mock's solid tint (see 9.2).
- Font: the mock currently uses the system stack; egui needs a font file, so the app embeds one
  font family and the mock is changed to load the same local file (see 9.2).
- Device drawings: the mock's SVG line art, rendered to textures at startup (e.g. with `resvg`).
- Tray: a tray icon plus the popover as a small borderless viewport near it; low-battery alerts
  as OS notifications.
- UI tests with `egui_kittest`, one per mock state that the Mock-states panel can produce; the PR
  shows the screen beside the mock state (F7).

### 5.6 `dc-cli`

`dc list`, `dc status <device>`, `dc set <device> <setting> <value>`, `dc find <device>`
(asks for confirmation, names device, model, part, effect; `--yes` skips the prompt only when typed explicitly; with no terminal and no `--yes` the
command refuses), `dc watch <device>` (streams state with freshness), `dc record <device>` (writes a
fixture: raw frames with timestamps, address replaced by a fixture address, name replaced), and
`--replay <fixture>` for every command. Output says freshness on every value.

## 6. Testing (applies rules E1–E8)

- Codecs: unit tests per opcode with `derived-upstream` provenance first; `proptest` round
  trips; `cargo-fuzz` target per decoder.
- Sessions: recorded fixtures replayed through the `Recorded` transport with a fixed clock,
  including link drop mid-write, missing ack, unknown opcode, split frames.
- The owner's WH-1000XM4 gives the first `observed` fixtures (model, firmware, OS, date), recorded
  with `dc record`.
- App: `egui_kittest` per mock state, plus a side-by-side screenshot per screen in the PR.
- "Matches the mock" (M2 exit, F7) means: same layout, spacing, sizes, colours, copy, icons and
  states, judged by the owner from the side-by-side screenshots at the same window size and
  mock state. It is not a pixel diff: antialiasing and blur rendering may differ. `egui_kittest`
  snapshots of the app itself then guard against regressions once a screen is accepted.
- Windows and macOS code while CI is off: `cargo check` and `cargo clippy` for
  `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` run locally (checking does not link), as
  part of the gates before every push.
- Coverage floor 85% on `dc-core`, `dc-protocol`, `dc-api` (E6).

## 7. Shipping (same as tally-oss / Ledgerly)

- Versions follow SemVer; `CHANGELOG.md` (Keep a Changelog) and `RELEASE-NOTES.md` (what is in
  the release and its known gaps, including which models are Verified and which are Untested).
- Pushing a `v*` tag runs `.github/workflows/release.yml`: one job per OS builds `dc-app` and
  `dc-cli` from the tag with `--locked`, `SOURCE_DATE_EPOCH` set to the commit time and remapped
  paths, then packages:
  - Linux: `.tar.gz` and `.deb` (`packaging/linux/package.sh`, `.desktop` file, `control.in`);
  - Windows: `.zip` and an Inno Setup installer (`packaging/windows/`);
  - macOS: `.app` in a `.dmg`, signed ad hoc (no Apple Developer ID, so no notarisation), with
    `NSBluetoothAlwaysUsageDescription` in `Info.plist` so macOS asks for Bluetooth access.
  A publish job writes `SHA256SUMS.txt`, attests build provenance, and creates the GitHub release
  with `RELEASE-NOTES.md`. Every action is pinned to a full commit SHA; no build cache.
- `scripts/repro-check.sh` builds twice from clean and compares hashes, as in Ledgerly.
- Actions stay off while the repo is private, so the first release happens when the owner makes
  the repo public; until then the same packaging scripts can be run locally on Linux.
- First release: milestone M5, after tray and alerts (M4), shipping all three OS packages. Models are marked
  Verified only where someone tested them on hardware; the owner tests on Linux, and Windows and
  macOS results come from whoever has those machines (E2).

## 8. Milestones

1. **M0 Core types**: `dc-core` with the types in 5.1, tests, docs.
2. **M1 Sony on Linux, CLI**: `dc-protocol::sony` (v1 and v2 framing, every Sony model table
   from BudsLink ported; all but the XM4 land as "Untested", E2),
   `dc-transport` BlueZ RFCOMM, `dc-api` sessions and writes, `dc-cli`. Exit: the owner's
   WH-1000XM4 works from the CLI; observed fixtures committed; model marked Verified.
3. **M2 App shell**: `dc-app` theme, widget kit, glass, Home, headphones page, sub pages,
   confirmations, Settings, against XM4 and the recorded transport. Exit: every XM4-reachable
   mock state matches.
4. **M3 Windows and macOS transports** for RFCOMM and GATT; XM4 on both.
5. **M4 Tray, alerts, login item.**
6. **M5 Packaging and first release** as in section 7.
7. **M6 More families**, one per change set, in this order unless the owner reorders:
   Galaxy Buds, AirPods/Beats, Nothing/CMF, Soundcore, Bose, then the rest. Each lands as
   "Untested" until someone reports it on hardware (E2).
8. **Later**: watches/bands, after the licence decision in G6, with a mock change first.

## 9. Decisions

### 9.1 Made by the owner
- egui is the UI toolkit; the approved mock is the contract.
- GPL-3.0-or-later; BudsLink is the audio upstream.
- No GitHub Actions while private; push over SSH with the personal account.
- Ship the way tally-oss ships (section 7).
- The two mock changes below are approved (owner: "it's fine", 2026-11-29); they are made in the
  mock, in their own change, before the screens that depend on them.

### 9.2 Calls made in this document (owner to check)
- Native transport per OS behind one trait; `bluer` on Linux, WinRT on Windows, `objc2`
  IOBluetooth/CoreBluetooth on macOS.
- Models that need L2CAP (AirPods family, some Bose) are `Unsupported` on Windows, with that reason.
- The first milestone is Sony on Linux through the CLI, because the owner has a WH-1000XM4 to
  record observed fixtures from; the app follows.
- BudsLink's silent re-sends become: reads re-asked, writes never re-sent.
- Font: Inter (SIL Open Font License 1.1), embedded in the app and loaded by the mock from
  `design/mock/fonts/`. Its metrics are close to the system fonts the mock was approved with, so
  layouts barely move. Font files are not crates, so `deny.toml` does not cover them; the licence
  goes in `NOTICE`.
- Linux tray: the app is fully usable without a tray. On desktops with a StatusNotifierItem host
  (KDE, most others, GNOME with the AppIndicator extension) the tray appears; on stock GNOME the
  Settings toggle says the desktop has no tray and why.
- Mock changes needed before the matching screens (each its own approved change, F7):
  (a) a Mock-states option "Linux, no desktop blur" showing the solid window background;
  (b) one embedded font family, loaded from a local file by both the mock and the app.

### 9.3 Left to the builder
- Exact crate versions; `tokio` features; whether the Linux tray uses `tray-icon` or a pure-Rust
  StatusNotifierItem crate (B8 decides: no C build step).
- Blur shader details and kernel size, as long as the result matches the mock.
- Fixture file format, as long as it holds timestamps, direction and bytes and carries no real
  address or name (E8).
- Internal module layout of each crate.
