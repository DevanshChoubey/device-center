# JBL handover (delete this file before merging)

Branch `wip/new-jbl`, based on 2b6fa02. Gap number for the app page: G143. **Nothing has been compiled
or formatted yet**: one type check of dc-protocol was started and never read. No test has been run.
`dc-core` has a new `Brand::Jbl`, so every exhaustive match over `Brand` is broken until its arm is
added.

The task: JBL headphones and earbuds, controlled over GATT. On a system without GATT the app says so
truthfully. A dc-transport change must be small and behind the `Transport` seam. A JBL device without
a proven protocol keeps the generic Fast Pair support it has today. The rules that shaped the work:

- A write needs two independent sources, at least one a capture or a read-back on real hardware, for
  that model or a protocol generation the sources show it shares. Everything else is read-only with a
  true reason. Models without a proven layout are recognised by name only, and never probed.
- `// provenance:` on every new expected value, never copied from our own output. No existing test
  loosened. PN- keys are never invented or extended.
- Ringing the earbuds is a sensitive action; it is not planned here.
- Three other brands are added in parallel: one appended line or arm per shared file. CHANGELOG.md,
  docs/devices.md and README.md are not edited; their lines go in the report.

## State of the code

Written, not compiled:
- `crates/dc-protocol/src/jbl/{mod,frame,messages,models,guard,scrub}.rs` with tests, the line in
  `lib.rs`, `fuzz/fuzz_targets/jbl_frame.rs` and its entry in `fuzz/Cargo.toml`.
- `crates/dc-core/src/device.rs`: `Brand::Jbl`, appended.
- `crates/dc-transport`: `LinkProfile::GattNamed { suffix, notify, write, discover }`,
  `named_after`, `Peer` in `bluez_gatt.rs`, `name_of` in `bluez.rs`, arms and tests in `winrt.rs`,
  `iobluetooth.rs`, `recorded.rs`. `LinkProfile::Gatt` (Edifier) is unchanged.

Not started: dc-api, dc-cli, dc-app, docs.

## Sources read (2026-12-20; clones were read, never run)

| Repository (github.com) | Commit | Licence | Hardware |
|---|---|---|---|
| Limplom/jblcli | 0376a543f1b874d045c5eb98abc0836fd4395139 | Unlicense | Live 770NC: HCI capture of the maker's app, own headphones |
| mauricioprado00/jbl-ctl | 0927c9ff70715cd6d4aee3cd63da87ddfe6e0c4d | MIT | Live 770NC: captures and own headphones |
| duskyme/jbl-tune-flex-ctrl | b8bb0ed9081b5214e7669d7cb5204629cedba005 | none: facts only | Tune Flex 2 |
| edsuuu/OpenHeadphones | dfb48e85d3b0394705d95a4cf999607b09679f6e | MIT | Tune Flex 2, real notifications in its tests |
| AhmadRun/jbl-control | a276b8561c15fc5a3effa76cb75500847219d750 | MIT | Wave Buds 2, firmware 2.7.0 |
| Omega-Destroyer/PairFree | 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951 | GPL-3.0-or-later | reading of the maker's app, plus users' device reports |
| c8dhjp4tyv-bit/jbl-wave-buds2-firmware-research | c99ad57 | not noted: check | Wave Buds 2 firmware and GATT map |
| NeoHBz/JBLProtocol4 | e7a5a50 | MIT | another protocol ("4", Tune 780NC) |
| HellzYeahh/earshot | 2da98aa | MIT | none; derived from jbl-control, so not independent |

The clones are in the old machine's scratchpad (`src2/<owner>__<repo>`). The fixtures of jbl-control
and the tests of OpenHeadphones contain real addresses and serial numbers: replace addresses with
`02:00:00:00:00:xx` and drop serials before copying anything.

## Protocol facts

- GATT service `65786365-6c70-6f69-6e74-2e636f6d0000` ("excelpoint.com"): notify `...0001`, write
  `...0002`, write with response (jblcli `src/jblcli/frames.py:1-19`).
- Frame `AA <cmd> <len> <payload>`, no checksum. Two-byte little-endian length for `06`, `13` and
  every `A2` but the request `AA A2 02 01 FF` (jblcli `frames.py:24-84`, OpenHeadphones
  `src/protocol/jbl.rs:192-205`). One notification can hold several frames. A frame cut off by a
  small MTU is not continued, so each notification is parsed alone.
- The control side is a second LE address, often random and rotating, named `<classic name>-LE`
  (duskyme README:95; jbl-control `bin/jbl/fastpair.py:42-51`). It has service data `FDDF` and
  company id 0x0ECB. Only one control client at a time: the phone app must be closed.
- When notifications are switched on the device sends `12` by itself; otherwise ask `AA 11 00`
  (jblcli waits 2.5 s first, `hp_bes.py`, `identify`). Payload: name 16, product id u16 LE, colour,
  battery, address 6 reversed, firmware 3 `a.b.c` (PairFree `docs/jbl/PROTOCOL.md:112-117`).
- Battery `AA 25 01 00` -> `01, Lchg, Rchg, L, R, Cchg, C, ...`; `7F`/`FF` = none (PairFree :139-145,
  duskyme `ProtocolTests.cs`, `Battery_reply_with_unknown_slot`). Headphones repeat one level on both
  sides.
- Noise read `AA 91 01 11` -> `12` and pairs 1 ANC, 2 Ambient Aware, 3 TalkThru; set `10` and the
  pairs; off `AA 91 01 13` (PairFree :147-162; other lines are in `guard.rs`).
- ANC level read `AA 91 01 21` -> `22`, pair `04`; set `AA 91 03 20 04 n`, 1 to 7.
- Equalizer set sub `03`, answer sub `04`; the six presets are in the capture
  (`jblcli tests/fixtures/live770nc_capture.json`). Categories 201 and 202 are the device's own
  curves, not the user's.
- Spatial `9D` and low-volume equalizer `9E`: sub `01` read, `02` answer, `00` set (jblcli
  `hp_bes.py:95-110`, jbl-ctl `jbl.py:139-142,209-216`).
- Ack `AA 00 02 <cmd> <status>`; refusal `AA EE 02 <cmd> <code>` (jbl-ctl `README.md:116`,
  `jbl.py:113`; one source, only read).
- Every sent command with file and line is in `guard.rs` `SENT`; every refused one in `NEVER_SENT`.

## Evidence by model

| Bluetooth name (exact) | Product id | Read and written | Refused, and why |
|---|---|---|---|
| JBL Live 770NC | 20CE | 4 noise modes, 6 presets, spatial, low-volume equalizer (jblcli + jbl-ctl) | equalizer off: one source |
| JBL Tune Flex 2 | 210E | 4 noise modes, ANC level, 6 presets (duskyme + OpenHeadphones) | equalizer off: payloads disagree; spatial, SafeSound: setters never verified |
| JBL Wave Buds 2 | 2100 | ANC, Ambient, TalkThru (jbl-control on hardware + PairFree) | noise off: `13` against `10` with zeros; equalizer: answer cut off, calibration disagrees; ANC level |
| JBL TUNE BUDS | 20B9 | read only: battery, noise mode, firmware (one report, PairFree `data/jbl/reports/20B9_6.1.0.txt`) | all writes |

Everything else keeps Fast Pair: Airoha models (Live Buds 3, Tour Pro 3, Wave Beam 2), protocol 4
(Tune 780NC, Endurance Peak 4), other protocol 3 models without a report (Tune 720BT), and the
Chinese Live 770NC (20CF).

Preset calibration on the Tune Flex 2: duskyme computes it, OpenHeadphones always sends 0. duskyme's
own test (`Calibration_is_zero_when_design_eq_headroom_covers_the_boost`) gives 0 for all six
presets, and a separate recalculation here agreed. A custom curve could differ, so none is offered.

## Decisions

- **Identity.** A name proves nothing about whose LE address it is. Before showing a value, or sending
  anything but `AA 11 00`, the session checks that the `12` frame's address is the paired classic
  address and its product id is the model's. Else it ends as "not this device".
  `SessionEnd.initialised` means identity verified.
- **Fallback.** Planned: `Kind::Jbl { model, addr, fast_pair: Option<Uuid128> }`. On GATT
  `Unsupported`, `ServiceNotFound`, `Timeout`/`Os`, or a session without verified identity, the
  supervisor switches `target.kind` to `SessionKind::Gfps` for the rest of the connection and keeps
  `s.jbl` with each reading `Unsupported` and the true reason. Without a Fast Pair service: the
  normal refused path, or `no_channel`. `NotConnected`, `NotPaired`, adapter errors and
  `PermissionDenied` behave as today.
- JSON and CLI in fallback show the Fast Pair readings plus the JBL ones except noise control (the
  key would clash). The JBL session sets `s.gfps = None` when it starts.
- `Kind::of`: JBL last, where `match_device` says NotSupported, after Sennheiser and before
  `not_recognised_or_gfps`.
- Session: one request at a time, waiting for its answer (about 2 s) before the next; `REPLY_WAIT`
  5 s for `NoReply`; values are `Snapshot`, because pushes are not proven on every model; no silence
  check (H6). A write is confirmed only by a matching report, with one read-back.
- Battery on headphones: both bytes must agree, else an error. 0 counts as not reported.
- The scrubber writes the paired address as `02:00:00:00:00:01` (`RECORDING_ADDRESS` in dc-api
  `frames.rs`), so a masked recording still passes the identity check when replayed. Give it
  `rules.address`.
- TUNE BUDS lists as `SettingsSupport::ReadingsOnly`, the others as `CliOnly`.

## Traps

- jblcli zeroed the address in its 770NC capture, so it is **not proven** that the address in `12` is
  the classic one on that model. If it is not, the model falls back to Fast Pair: safe, but limited.
- Frames written back to back are dropped by the firmware (jbl-control `bin/jbl/device.py:6`).
- jbl-control found BlueZ's GATT client refused on the Wave Buds 2 (ATT error 0x0e) and used its own
  ATT socket. Our BlueZ link may fail there; the fallback must then hold.
- With one earbud in the case, ANC is declined by reporting the old mode: that is NotConfirmed.
- An equalizer answer for "off" carries old bytes after the header.
- The LE scan runs up to 30 s, at most once per connection, before the fallback can start.
  `attempt_once` clears `discover` only for `LinkProfile::Gatt`; `GattNamed` needs the same. So does
  `not_found`.
- dc-api `frames.rs` maps every `Gatt` link to the Edifier scrubber; map `GattNamed` to `JblScrubber`.
- The Fast Pair session answers settings of another brand with a text that would be untrue for a JBL
  device; it needs its own arm and text.
- Floats: `float_arithmetic` is denied in headless crates; the preset table only uses `to_le_bytes`.
- Line numbers in `guard.rs` were read by hand; recheck a few before relying on them.

## Next steps

1. Type-check dc-core, dc-protocol, dc-transport; fix.
2. `Brand::Jbl` arms: dc-protocol `oppo/models.rs`; dc-app `view/add.rs` (two), `view/device.rs`,
   `view/connection/devices.rs`; dc-cli `pair.rs`, `render.rs`; dc-api `json.rs` (`"jbl"`).
3. dc-api: `jbl.rs` (readings, settings, `make_stale`, `jbl_unreadable`, unsupported fill),
   `session/jbl.rs` with tests, using `edifier.rs` and `session/edifier.rs` as templates;
   `manager/kind.rs`, `manager/supervisor.rs` with the fallback, `manager.rs` (two matches),
   `snapshot.rs`, `refused.rs`, `json.rs`, `frames.rs`, `testing.rs` (`# model:` replay by name),
   `pairing.rs`, `lib.rs`, and a `Setting::Jbl` arm wherever `Setting::Edifier` is matched
   (`grep -rn "Setting::Edifier" crates`). Fixtures with provenance headers; manager tests for the
   fallback, a foreign address, a wrong product id and each write outcome.
4. dc-cli: `args_jbl.rs`, `render_jbl.rs`, arms in `main.rs`, `args.rs`, `select.rs`, `render.rs`;
   tests. dc-app: `view/galaxy/page.rs` arm.
5. Docs: `docs/jbl-id-audit.md` (cited by the code already, with sections "Frames", "Not supported"
   and "Never sent"), `brands.md`, `json.md`, the H1 guard list in `engineering-rules.md`, and
   `interface-requests.md`: `GattNamed`; as later improvements the LE address from the Fast Pair
   message stream (`03 02`), and GATT on Windows and macOS.
6. App page only if the tag `ui-kit-ready` exists (it did not); otherwise report the page as missing.
7. Formatting and type checks for every crate touched, delete this file, commit, report.

Possible later, each with two sources (jbl-ctl and PairFree) for the Live 770NC: voice prompts `93`,
VoiceAware `98`, balance `A8`, auto power-off `33`, volume limiter `A5`.
