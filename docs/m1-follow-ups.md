# M0+M1 follow-ups

These items were found by the per-task and whole-branch reviews of the `m0-m1-sony-linux` branch
and deliberately left open. None of them blocks M1. They are grouped by when they should be
settled.

## Owner checks (could not run in the build environment)

- Hardware check, plan Task 10 Step 6. Stop sonyd first:
  - `dcx list`, `dcx status`, `dcx set … mode ambient --level 12` and `dcx set … eq bass_boost` on a
    WH-1000XM4.
  - Switch the headphones off and on during `dcx watch`.
  - Watch for the NC write comparing level and voice it does not use; that can show up as
    "Not confirmed".
- Observed fixtures, Step 7:
  - Make the recording with `dcx record`, then fill in firmware, OS and date.
  - Check the file for any real address or name, and reject any file whose provenance is
    `pending`.
  - Then mark the WH-1000XM4 Verified on Linux in `docs/devices.md`.
- Confirm from a real capture what a case or bud at level 0 means. It is currently shown as
  "not reported by the device".
- ProfileBusy with nothing else holding the channel: capture the BlueZ error. NotAvailable is
  currently mapped to ProfileBusy, which is ambiguous.
- Done 2026-11-30 (fuzz, coverage, cross-target; no code changes were needed):
  - Fuzz: `cargo +nightly fuzz run sony_frame -- -max_total_time=300` on Linux x86_64 ran 4,737,227
    executions in 301 s with no crash, hang or out-of-memory. `sony_frame` was the only target in
    `fuzz/` (14 on 2026-12-21, one per protocol and `windows_sdp`). A target for the v1 message parser does not exist yet; the engineering rules
    (untrusted input, parsers are fuzzed) ask for one, so add it with the next protocol work.
  - Coverage: `cargo llvm-cov nextest --workspace`, 275 tests, 89.95% lines workspace-wide.
    Floor crates (85% lines, `docs/engineering-rules.md`): `dc-api` 89.60%, `dc-core` 97.25%,
    `dc-protocol` 98.26%, all above. Other crates: `dc-cli` 86.97%, `dc-transport` 72.98%
    (`bluez.rs` is 51% because it needs a real BlueZ; the hardware check above covers it).
  - Cross-target: `cargo check --workspace` passes for `x86_64-pc-windows-gnu`,
    `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`; `--all-targets` also passes on
    `aarch64-apple-darwin`. The BlueZ backend is already cfg-gated.
  - Still only checkable on real Windows or macOS: linking, running the tests, and any behaviour
    of the CLI there. Neither platform had a Bluetooth backend then; both have
    one since 0.1.8 (`winrt.rs`, `iobluetooth.rs`, RFCOMM only), not checked on hardware.

## Before M2 (app shell)

- Done 2026-11-30 (6f0d286): add `ReadError::NotReadYet`. During init, readings are `Error(NotConnected)` under a Connected
  link, so `dcx watch` shows "not connected" for a moment. `select::settled` uses that state as its
  waiting marker.
- Done 2026-11-30 (6f0d286, `NotReadYet`): an `Error(NotReported)` from an earlier link carries over a link loss without its age. Map it
  the way busy readings are mapped.
- Open: `request()` / `mark_pending` take a stale value as `last_confirmed` for the EQ preset bands
  and noise control. dc-app only writes from fresh readings, but the API still allows a stale one.
- Done 2026-11-30 (Task 4, `replay` feature): the `testing` feature is enabled on dc-cli's normal dependency, so it unifies into every front
  end. Add a dc-cli `replay` feature.
- Open: removing a device does not end its running session or cancel an in-flight open. A re-listed
  device's new supervisor can then see a real `ProfileBusy` from our own old link and show
  `ControlChannelBusy` until a backoff retry. Race the open and the session against removal.
- Open (M3): `jiff` `TimeZone::system()` silently falls back to UTC without zoneinfo (Windows).
- Open: `dcx --replay` still creates the real device-id key file. The app is fixed (it does not
  create the file under replay); the CLI is not.
- Open: `dcx watch` never prints a line for a value that disappears.
- Open, owner's call: the WI-C100 / WI-SP600N device class (earbuds or neckband). The mock has no
  neckband, so M2 does not settle it.
- Manager lifecycle:
  - Done 2026-11-30 (test `drop_without_shutdown_closes_links`; no code change was needed):
    dropping the manager without calling shutdown is untested.
  - Done 2026-11-30 (test `busy_then_device_gone_is_removed`; no code change was needed): a busy
    channel followed by the device going away is untested.
  - Done 2026-11-30 (`shutdown_cancels_listing_in_flight`): shutdown does not cancel listing calls
    already in flight. The manager's and the supervisors' listings now race the shutdown.
  - Done 2026-11-30 (`relisted_device_gets_one_supervisor`): a device that is removed and
    re-listed gets a second supervisor. An ending supervisor now touches only the entry it served.
  - Done 2026-11-30 (`event_stream_ends_after_shutdown_start_on`): the `start_on` event stream
    never ends. The manager closes its event hub once every supervisor has ended.
- Open: the device-id key file is written after it is created. A temp file plus a no-replace link
  would avoid a 0-byte read on two simultaneous first runs.
- M5 (release builds): build each shipped binary with `cargo build --release -p <crate>
  --no-default-features`. dc-cli and dc-app both default to the `replay` feature, which enables
  `dc-api/testing`; a release must not carry that seam. `crates/dc-app` also has `test-seams`
  and `snapshots`, which are never part of a release.

## Protocol and transport, when convenient

- Frame:
  - encode has no size cap.
  - Unescape is lenient, which matches upstream.
  - `TooShort` is also used for frames that are too long.
  - The proptest covers only a narrow range of sequence numbers and frame kinds.
  - The `Decoder::push` doc does not mention resync.
- `OutOfRange.raw` shows a negative EQ band in two's complement.
- Battery status ≥ 0x04 decodes to charging `None`.
- Battery frames accept trailing bytes.
- `SONY_MODEL_COUNT` duplicates the table length.
- `BtAddr` has a public field.
- Fixture `render` can emit text that `parse` rejects.
- BlueZ:
  - The "busy" substring check is broad.
  - `events()` is blind to devices whose follow fails and to adapters added later.
  - A stuck write is noticed late.
  - `Os("BlueZ released the profile")` is stringly typed.
  - bluer logs device paths via `log`; cap that target if a log bridge is ever added.
- Scrubber:
  - A hex-colon run longer than 17 bytes is masked from its first match.
  - On v2, host names outside the paired-host layout are not masked.
  - Personal data other than addresses and known names is not masked (documented).
- Spec §5.4 says reads are re-asked on upstream's schedule, but the code asks most reads once.
  This is recorded in `docs/upstream-sync.md`; update the spec or the code.
- The `device_id.rs` BLAKE3 test vector uses an address outside `02:00:00:xx:xx:xx`.
  Changing it needs new provenance for the expected value.
- The provenance label for too-short frames should be worded more tightly.

## XM4 remaining settings (plan `2026-11-29-xm4-remaining-settings`)

- Done (the mock and the app have an on/off "Auto power off" row): mock change for the XM4 auto power off: on/off, no duration (the XM4 has "when taken off", not
  timed power off).
- Connect, disconnect and unpair of paired hosts are sensitive actions and need their own plan.
- The DSEE/codec indicator is not built from the Sony protocol. The app shows the sound codec the system uses (Linux, 0.1.8).
- Owner steps: the hardware check and the observed fixture (`dcx record`), then narrow the DSEE
  type byte to the observed one (`docs/devices.md`, XM4 settings checklist).
- Stale seq comments in `dc-cli` `tests/cli.rs`.
- The REFRESH comment ("same values", `settings.rs`) is wrong for hosts.
- The appended host frames (`frames.rs`, `cli.rs` `record_masks`) are out of order and reuse device
  seq 0.
- The `xm4_xm3()` test helper is misnamed.
- `write.rs`: the unreachable Protocol, Support, Firmware and Battery arms fall back to
  `nc_asm_read` (pre-existing).
- A read-back that differs from the request is tested for DSEE only.
- Done (`wait_for_write` prints it only once the change is in flight): the CLI prints "Waiting for … to confirm" before an async refusal (`dc-cli/src/main.rs:~180`), although nothing was sent.
- Command 2 messages match on opcode alone; the voice sub-type is not checked. Paired hosts check the length before the `01` sub-type, so a short unrelated `37/39` message turns the reading into an error. Revisit once there are captures.
- The `speak-to-chat-config` CLI wording on models without it (XM3) says "Give both" before refusing; a kept `Unknown` part produces a refusal naming a part the user did not give.
- A setting whose reading is `NoReply` cannot be written, even with on/off. The copy says "Try again in a moment", but only a refresh helps. The owner decides whether on/off writes are allowed from an error state.
- The new write tests for speak-to-chat config and auto power off write the value init already reports; use a different target value.
- Host names reach the terminal raw. Escape control characters in text the device sends.
- The paired-host gate uses `dual_connection.is_some()`; consider `routing_indicator`.
- Task 6: the CLI refusal test asserts `!Confirmed` only, with no frame-level proof that nothing was written.
- Task 6: README `--replay` sentence needs a reflow; `refuses_unknown_part` takes about 5 s.
- Task 3: no test for a `pb != 0` that matches no host, or for conn 0 with `pb != 0`; the non-01 sub-type Unknown and debug-redaction tests lack provenance comments; decode returns Empty before the kind check (harmless).
- Task 1: per-row provenance in `every_model_matches_upstream_new_caps` omits the commit (the header carries it).
- Task 2: a DSEE reply whose parameter type is neither 01 nor 02 decodes to `Unknown`, untested.
- Task 2: the four private `PARAM_*` consts in `v1.rs` share one doc comment.
- Task 2: with timed power off, a reply whose state and time bytes differ uses the time byte (as upstream does), untested.

## Sony v2 (plan `2026-11-30-sony-v2`)

Not in that plan, each still to do:

- Ten-band equalizer: done for the WH-1000XM6 (2026-12-21). Still to do: writing it on the WF-1000XM6, and choosing a preset
  (`docs/sony-id-audit.md` says what is missing).
- Writing noise control on the noise-adaptation ASM type `0x19`: done for the WH-1000XM6 (2026-12-21). Still to do: LinkBuds Fit,
  WF-1000XM6.
- Listening mode / BGM.
- Done 2026-12-06 (touch controls, `dcx` and the app, G124): button modes and the ambient sound button (`68 30`).
- Voice-notification volume.
- The codec and upscaling indicators (`12 02`, `12 03`).
- Pairing mode.
- M2 screen brief: offer no noise-control mode change on a device whose list names the `0x19`
  type (the CLI already answers `NotSupported` before any byte).
- Owner decision: whether the T2 support list must be exactly `3 + 2n` bytes while nothing reads
  its contents (`docs/upstream-sync.md`).
- Code shape: v1 keeps its noise-control type in `Session::asm_type`, v2 in `Protocol::V2`;
  folding v1's into `Protocol::V1 { asm_type }` would finish the seam.
- Connect, disconnect and unpair of hosts; source switch.
- Speak-to-chat focus on voice; quick access; power off from phone.
- App screens: Touch Controls is in the app; the other v2 settings are in `dcx` only.

Owner: run the v2 hardware checklist in `docs/devices.md`, then observed v2 fixtures replace the
derived ones (record with `dcx record`, fill in firmware, OS and date, and swap the synthetic
support lists in the tests for the observed ones, marked `// observed: …`). Until then the v2
models stay Untested.

## Galaxy Buds (plan `2026-11-30-galaxy-buds`)

- Owner check: Task 10, the Buds Pro hardware checklist in `docs/devices.md`. It also decides
  whether the write confirmation of plan call 1 works at all (does the Pro answer a second 0x61).
- Find my buds / ring (0xA0, 0xA1, 0xA6) behind a sensitive-action confirmation (rule A4: hearing
  risk, the confirmation says to take the buds out first, naming device, model and part). No ring
  encoder exists.
- Done in 0.1.17, except that the Buds Core, Buds3 and later show batteries and the noise control they push only: each unported extended-status layout, each with its own derived-upstream fixture before it is
  ported: the original Buds (legacy header and layout), Buds+, Buds Live, Buds Core, Buds FE,
  Buds2, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4, Buds4 Pro. Their rows in `docs/devices.md`
  say "detection only" until then.
- Advanced touch controls on the pinch models (Buds3 Pro, Buds4, Buds4 Pro): the touch lock of
  every model with `advanced_touch_lock` reads and writes as "not ported".
- The noise cycle on models with `noiseTouchAndHoldNewVersion` (FE, Buds3 Pro, Buds3 FE, Buds4
  Pro) is refused as not ported; see the FE row in `docs/upstream-sync.md` for the read and write
  encodings that disagree.
- Charging state: decoded since 0.1.17 on the Buds2, Buds2 Pro and Buds FE; the other models of
  `chargingState` (Buds Core, Buds3 and later) still show charging as unknown.
- Debug serial (0x29, cradle serial 0xCD): never asked (plan call 6). A later plan may show it
  behind an opt-in, with the scrubber already masking it in recordings.
- Windows and macOS transport: both have an RFCOMM backend since 0.1.8, not checked on hardware.
- Owner-approved interim copy (2026-11-30); revisit after the Buds Pro hardware check:
  - wear phrases "not connected", "out of the case, not worn", "in closed case";
  - "Off (flat)" (equalizer), "none" (an empty cycle set), "other" (a touch action),
    "N of 32" (stereo balance) and the noise-cycle sentence "Left ...; right ...".
- Galaxy label overflow: "Noise control with one earbud" is 29 characters, past the 26-column
  label width, so its value is pushed right of the others. Owner-approved interim (2026-11-30);
  revisit with the copy above.
- Busy channel: a Galaxy session now says "Another app is using the earbuds' control channel; close
  it and try again" (owner-approved copy, 2026-11-30); Sony keeps the `sonyd` text. The choice is
  by `DeviceSnapshot::galaxy`, not by a brand type (dc-core `Brand` had Sony only then; it has every brand now).
- Host names of Sony devices reach the terminal raw (see above). The Galaxy firmware string is
  not part of that: `firmware()` accepts only printable ASCII.
- No v2 test covers a refresh after a completed init being a plain read (v1 has settings.rs:343).

## Google Pixel Buds (plan `2026-11-30-brand-pixel`)

- Owner check: Task 13, the Pixel Buds hardware checklist in `docs/devices.md`. Published captures already
  show what the Pro and the Pro 2 send (`docs/pixel-id-audit.md`); no other model was seen.
- `dcx` sets the equalizer in whole dB; the buds take tenths.
- Per-model identification: there is one generic "Pixel Buds" entry, matched by the Maestro UUID.
  Split it when captures show per-model differences (which noise modes, which settings are refused).
- Add-flow name hint: a Pixel Buds model is not named before pairing, so the scan shows no brand
  hint for it. Add a name pattern once real advertised names are captured.
- App screens: Pixel Buds are listed with battery only. The device page and its sub pages wait for
  a mock (`docs/m2-mock-gaps.md`).
- The gesture-loop write (which noise modes the touch gesture cycles through) is read but never
  written; no encoder exists.
- Windows and macOS transport: both have an RFCOMM backend since 0.1.8, not checked on hardware.

## OPPO, OnePlus and Realme (plan `2026-11-30-brand-oppo`)

- Owner check: the OPPO-family hardware checklist in `docs/devices.md`.
- Read only until a capture shows what confirms a change: every setting of the Buds Wireless 3 (`200005`) and high-res audio
  (`docs/oppo-id-audit.md`). Dual connection left this list on 2026-12-17: `dcx` changes it on the rows whose owner line names it.
- Vocal enhancement exists on the Buds Air 8 but is not offered there.
- The Buds 4 can report noise control as `00 02` or `02 00`, which shows as an unknown value.
- App screens: built for some confirmed models (G105 in `docs/m2-mock-gaps.md`) and, values only, for the unconfirmed ones (G125). The other models wait.

## Nothing and CMF (plan `2026-11-30-brand-nothing`)

- Not ported: the custom equalizer curve (fixed-point bands), gestures, LED colours, the
  paired-device list for multipoint, the serial number, find my earbuds, the fit test and
  firmware update. Ring and fit test need the A4 design (a confirmation naming device, part and
  effect) before they can be added.
- Settings page in the app: built 2026-12-21 (docs/m2-mock-gaps.md, G133).
- Hardware checks (docs/devices.md, "Hardware checklist: Nothing and CMF"): the equalizer GET
  direction first, then framing, reads, writes, and whether any model needs `UTC_TIME_SET`.
- A push of a different value while a write waits ends the write as `NotConfirmed`, the
  conservative direction; a hardware run may show pushes that arrive late and need a tolerance.
- `dcx status` on a Nothing device prints "Equalizer" where the plan's sketch said "EQ", for
  consistency with the Sony and Galaxy lines.

## Soundcore (plan `2026-11-30-brand-soundcore`)

- Owner check: the Soundcore hardware checklist in `docs/devices.md` (nobody has a device yet). It
  also decides whether the write confirmation of plan call 1 works at all (does a second `01 01`
  get an answer).
- Volume limiter writes, behind a confirmed-setting path for safety features (owner ruling 1).
- Host connect, disconnect and forget, behind a confirmation naming device, model and part.
- LDAC and multipoint (dual connection) writes across a reconnect.
- HearID writes (HearID is shown, never set).
- Name-based pairing hints, with mock art and tone first (the mock has no Soundcore art or tone,
  so the Add device page draws neutral earbuds).
- The Liberty 5 Pro's protocol (tagged state): port it once BudsLink pull request 153 is merged or a
  capture exists.
- The Rock preset's curve and the touch lock command (`04 86`): settle them with a capture of the vendor's
  app, then turn them on.
- Soundcore screens in the app (mock first, screen later): the app lists the device and says
  settings are in `dcx` (docs/m2-mock-gaps.md, G101).
- Switches that recordings change and this app does not read yet: gaming mode on the P30i / R50i NC (`01 87`) and
  surround sound on the Space A40 (`02 86`).
- The list of services of the nine models that may never be recognised (`docs/soundcore-id-audit.md`).
- Windows and macOS transport: both have an RFCOMM backend since 0.1.8, not checked on hardware.
- A battery level of 0 shows "not reported" until a capture shows what a bud in its case reports.
- A fuzz target for `soundcore::messages::decode` (the host list walk and the state offsets) and
  `SoundcoreScrubber::push`; `fuzz_targets/soundcore_frame.rs` covers only the frame decoder, as
  the Sony and Galaxy targets do (review M5).

## Bose (plan `2026-11-30-brand-bose`)

- Owner/contributor check: the Bose hardware checklist in `docs/devices.md`. Every Bose model
  stays 🟡 Untested until an observed fixture exists; observed fixtures replace the derived ones.
- Audio-mode editing and lists: get-all (`1F01`), mode config (`1F06`: names, per-mode CNC, wind,
  ANC), favourites (`1F08`), restore (`1F05`), capability (`1F02`). Current-mode read and select
  are in. Mode configs carry user-typed names (personal data in recordings).
- Buttons and gestures (`0109`, QC35 II and QC Ultra Earbuds): per-model action tables; no CLI
  design yet.
- Device management (`0401`-`040C`: list, info, connect, disconnect, remove, routing, pairing
  mode). Remove is an unpair (sensitive, rule A4) and has no confirmation design; the list and
  info replies carry host addresses and names.
- Serial number (`0007`): never asked (privacy). Product name (`0102`): upstream never asks it.
- In-ear settings (`0110`): commented out in every upstream config; auto answer, pause and
  transparency use their own functions.
- The four models whose settings are commented out upstream (QC Earbuds II, QC Ultra Earbuds 2nd
  Gen, QC Ultra Headphones and 2nd Gen) get their settings when upstream enables them.
- App screens for Bose (mock first). Windows and macOS transports: both have an RFCOMM backend since 0.1.8, not checked on hardware.
- QuietComfort Headphones (4075): added upstream after our port (`95b88ee`), with captures in BudsLink issue 163.
- Noise cancelling level on the QC Ultra Earbuds: it can be changed only by editing a mode (`1F06`, above).
- Notification block 4 is not subscribed (see `docs/upstream-sync.md`): add it back with a test
  if the buds need it.

## Fast Pair (plan `2026-11-30-brand-gfps`)

- Owner check: the Fast Pair hardware checklist in `docs/devices.md`. No device other than Pixel Buds has been
  seen answering the noise control messages (`docs/gfps-id-audit.md`).
- The battery is not asked for: a device that never sends it shows none, and its noise control is not read.
- Remaining battery time and the active components (the other `03` messages the spec defines) are
  not read.
- Ring and find my device behind a sensitive-action confirmation (rule A4: it names the device,
  the model, the part and the effect). No ring encoder exists.
- A brand model that is recognised but whose session is not ported (for example the Soundcore
  models that are recognised only) does not fall back to Fast Pair; a brand module always wins (plan call 1).
  Revisit when those models are ported.
- Windows and macOS transports: both have an RFCOMM backend since 0.1.8, not checked on hardware.
- App screens for Fast Pair devices, after a mock exists (rule F6); the app lists the device with
  its battery and the CLI notice only.
- Platform type (`03 08`), multipoint and spatial audio messages are neither read nor sent (spec
  only; derived-doc when ported).
- At every brand merge into main: check that the brand's "not mine" path ends in the
  `NotSupported => not_recognised_or_gfps` arm (a brand that returns `NotRecognised` itself would
  hide Fast Pair), and keep Fast Pair snapshots at brand `None` (never `Brand::Google`; a Fast Pair
  device's maker is unknown).
- Add device: a Fast Pair device is reported as "matches no model Device Center supports ... shows
  no controls" though `dcx` reads and sets it. It needs a mock state, then a `Recognition` variant.
- Battery count change mid-link: the owner check (Task 12) should note whether any device changes
  the count. Re-learning the parts would be a deviation decided on observed evidence.
- Plan hygiene: give `docs/superpowers/plans/2026-11-30-brand-gfps.md` an "Owner rulings" section
  naming the cross-brand rulings it is bound by (nested CLI, brand-first precedence, no owner
  device so Untested).
