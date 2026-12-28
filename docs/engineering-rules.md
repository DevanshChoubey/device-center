# Engineering rules

These rules apply to every crate in this repo. Where a rule can be checked by a tool, the tool is
the authority: `[workspace.lints]` in `Cargo.toml`, `clippy.toml`, `rustfmt.toml`, `deny.toml` and
`.github/workflows/ci.yml`. A change that weakens one of those files needs the reason in the commit
message and the owner's agreement.

The product's one promise: **never show stale, partial or guessed device state as current, and
never change a device in a way the user did not ask for or confirm.** Section A exists to keep it.

device-center covers personal Bluetooth devices of every kind: headphones and earbuds first
(ported from BudsLink), then watches, fitness bands, rings and other gadgets. "Part" below means
a separately reported piece of one device: left bud, right bud, case, or the watch itself.

The rules adapt lens-oss's (`DevanshChoubey/lens-oss`, `docs/engineering-rules.md`), which adapt
Ledgerly's (`DevanshChoubey/tally-oss`). device-center is a Rust port of BudsLink
(`maniacx/BudsLink`, GPL-3.0-or-later) for audio devices; section G covers that relationship
and any later upstream.

## A. Correctness: truthful device state, confirmed changes

1. Every reading returns exactly one of: a value with its freshness, `Unsupported { reason }`
   naming what is not handled, or a typed error. "Not connected", "model not recognised",
   "feature not on this model", "device did not reply" and "link dropped" are distinct results.
   An unknown battery level is never shown as 0%, and a missing reading is never a default value.
2. Freshness is part of the value (`dc_core::Freshness`): live (pushed by the device, with the
   time received), snapshot (polled, with the time read), or stale (link dropped, with the time it
   dropped). A device that disconnected never keeps showing its last battery or mode as current.
   Which device and which part (left bud, right bud, case) a reading belongs to is always visible.
3. No wildcard (`_ =>`) match arms over the closed domain enums in `dc-core` and `dc-api`
   (`Freshness`, `ActionRisk`, `LinkState`, `Brand`, `DeviceClass` and any later ones). A new variant must fail
   to compile until every match handles it. Enums mirroring open device values (opcodes, mode
   ids, EQ presets or watch faces a device may add in firmware) keep an explicit `Unknown(raw)` variant instead
   of a wildcard.
4. Every device-changing action has an `ActionRisk`: read, write (a reversible setting such as
   noise control or EQ), or sensitive. Sensitive actions need a confirmation that names the
   device, model, part and effect, in the app and the CLI alike:
   - hearing risk: "find my buds" / ring tones, and anything that can play loud sound in the ear
     (the confirmation says to take the buds out first);
   - irreversible or disruptive: factory reset, unpair, rename, firmware update, deleting data
     stored on the device (activity history, alarms, watch faces), disabling a safety feature
     (volume limiter, hearing protection, fall detection).
   - sending personal data to a device (contacts, notifications, calendar) is opt-in per
     device and per data type, and the app says exactly what it will send.
5. A write is shown as applied only after the device confirms it (an acknowledgement or a state
   notification that matches). Until then the setting shows as pending; if no confirmation comes
   within the protocol's timeout it shows as "not confirmed" with the last confirmed value. No
   optimistic UI. Writes are never retried silently.
6. Every expected value in a test carries provenance, recorded next to it:
   - `observed`: captured from a real device (brand, model, firmware version, OS, date), stored as
     a byte-stream fixture under `fixtures/`; or
   - `derived-upstream`: read from an upstream project's source (BudsLink or another listed in
     `docs/upstream-sync.md`; file path and commit), with the reasoning written in the test; or
   - `derived-doc`: read from a published specification (Bluetooth SIG, a vendor document; URL
     and date read); or
   - `derived-private`: from the owner's private source notes, kept outside the repo; key
     `PN-<BRAND>-<n>`.
   Expected values never come from running our own code and copying the output. A case without
   provenance is `pending`, and the feature it covers counts as unverified.
7. Results are deterministic: same input, same output, regardless of thread count, hash seed,
   locale, time zone or platform. Collections that reach output are ordered (`BTreeMap`, sorted
   `Vec`), never `HashMap` iteration order.
8. Protocol frames are parsed exactly: lengths and checksums are verified, integers are integers.
   A frame with a bad length, checksum or sequence number is a typed error and is never partly
   applied. `f32` and `f64` are banned in headless crates (clippy `float_arithmetic` denied);
   `dc-app` may use them for layout and display-only ratios, with a reason.
9. Unknown frames and fields are kept or skipped, never fatal: an unrecognised opcode is recorded
   (opcode and length only, rule D7) and ignored; it never crashes, desyncs or resets the link.
10. Per-model capabilities are data, not code paths: one table per model saying which features it
    has. The UI shows a control only if the model's table lists it; it never probes by sending
    writes.

## B. Code quality

1. `unsafe` is forbidden (`unsafe_code = "forbid"`) in every crate except the named platform FFI
   crates (`dc-transport-linux`, `dc-transport-macos`, `dc-transport-windows`, `dc-desktop-macos`,
   `dc-desktop-windows`, created only when needed). Every `unsafe` block there has a
   `// SAFETY:` comment, and the safe wrapper is the only public surface.
2. Library crates do not panic on any input: no `unwrap`, `expect`, `panic!`, `unreachable!`,
   `todo!`, `unimplemented!`, or panicking indexing/slicing/arithmetic on outside data. Every
   byte from a device is outside data. Tests, benches and build scripts may use them.
3. Errors are typed per crate (`thiserror`). `anyhow` only in binaries. A user-facing error says
   what failed, where (device, model, part, feature) and what the user can do.
4. `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --check` pass. No
   stubs, `todo!` or commented-out code is merged.
5. Every `#[allow(...)]` has a `reason = "..."`. Prefer `#[expect(...)]`.
6. Public items in library crates are documented (`missing_docs`).
7. Dependencies are checked by `cargo-deny`: permissive licences compatible with GPL-3.0 and
   AGPL-3.0 only (MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-3.0, MPL-2.0), no known advisories,
   crates.io sources only. AGPL-3.0-or-later is allowed for our own workspace crates, named one by
   one.
8. C/C++ dependencies must build on Windows, macOS and Linux in CI with no manual install step
   (vendored/bundled features). On Linux, BlueZ is reached over D-Bus (`bluer` or `zbus`), not
   by linking `libbluetooth`.

## C. Complexity and structure

1. The crates, and what each may depend on:
   - `dc-core`: shared types (`Freshness`, `ActionRisk`, `Battery`, `DeviceId`, `DeviceClass`,
     `Clock`).
     Depends on nothing of ours.
   - `dc-protocol`: pure codecs, one module per brand or protocol family: bytes in, typed messages out, and
     back. No I/O, no async, no OS crates.
   - `dc-transport`: the `Transport` trait and the per-OS backends (BlueZ, WinRT,
     IOBluetooth), classic (RFCOMM, L2CAP) and Bluetooth LE (GATT), behind `cfg(target_os)`.
   - `dc-api`: the device manager the app and CLI talk to. Owns the async runtime, matches
     devices to models, runs reconnects.
   - `dc-app` (egui) and `dc-cli`: front ends. They import `dc-api` and
     `dc-core` only, never `dc-protocol` or `dc-transport`.
   Crates are created when their first real code lands, not as empty shells (B4).
2. Headless crates (everything except `dc-app`) never depend on egui/eframe/wgpu/winit or any
   UI crate. CI checks this with `cargo tree`.
3. One trait per seam: `Transport` (`dc-api` ↔ the OS Bluetooth stack), so every protocol
   and device-manager test runs against recorded byte streams. No other traits or generics until
   a second implementation exists.
4. Limits: cognitive complexity 25, function length 80 lines, 7 arguments, type complexity 250.
   Exceeding one needs an `#[expect]` with a reason.
5. One query path for device state: every battery figure, reading, mode and setting on screen comes from
   `dc-api`. The UI never decodes frames or derives state.
6. No global mutable state. Configuration and the clock (`Clock` value) are passed in.
   One exception: `dc_core::constants` keeps one copy of each constant text or list read back from the running
   app. It is bounded, and only ever answers with a value equal to the one it was given.
7. Modules over 800 lines get split, unless generated or one coherent table of cases (a model
   capability table may be one).
8. Crate boundaries are frozen per wave: a task may not change another crate's public interface;
   it files the need in `docs/interface-requests.md` and the wave reviewer decides.

## D. Production grade

1. The UI thread never blocks or awaits: no Bluetooth call, scan, connect or file I/O on it.
   `dc-api` owns one async runtime on background threads. A request returns a ticket the
   screen polls each frame.
2. Device events (battery, mode changes, ear detection, step and heart-rate updates) deliver through bounded channels and wake
   the UI through a repaint callback (`Fn() + Send + Sync`), so `dc-api` never depends on
   egui. Many devices can be connected at once; none blocks another.
3. Link state is visible. Connecting, connected, reconnecting and lost are shown as such, with the
   time of the last frame. A dropped link is never hidden behind cached values (A2).
4. Every connection, scan and long operation can be cancelled, and cancellation is tested (stops
   promptly, closes the socket, leaves no partial state). Closing the app releases every
   Bluetooth socket so the phone or another app can connect.
5. Bytes from devices, OS Bluetooth events, device names and config files are untrusted input.
   Parsers are fuzzed (`cargo-fuzz`) and never panic, hang or allocate without bound.
6. No telemetry, no accounts, no cloud. The app talks to the Bluetooth devices the user paired.
   The one use of the network is the update check (`dc-update`, `docs/updates.md`): HTTPS GETs
   to GitHub for the newest release and its files, on by default and turned off in Settings,
   sending nothing about the user, the computer or devices. `dcx` asks only when told to
   (`dcx update check`). Flatpak, Snap and distribution packages never ask, and a replay never
   does. A downloaded file is installed only when a signature of the project's key covers it.
7. Privacy: Bluetooth addresses and device names ("Priya's Buds") are personal data. They never
   reach logs in full by default (log a short stable hash), crash reports or issue templates.
   Health and activity data (heart rate, sleep, steps, SpO2, location tracks) is sensitive: it is
   stored only on this machine, in the user's data directory, never logged, and leaves the
   machine only through an explicit user export.
8. Logging and tracing use `tracing`, with spans around every connection, request and write.
   Logs never contain raw frames by default; a `--trace-frames` debug option may, and says so.
9. Power: no busy polling. Poll intervals are bounded and follow what the device pushes; the app
   never keeps a device awake that would otherwise sleep.
10. CI runs the tests on Linux (x86_64 and aarch64), Windows and macOS, and type-checks the
    Windows and macOS targets from Linux as well.

## E. Tests

1. Layers, each with a home: unit tests next to the code; `insta` snapshots for decoded messages
   and view models; `proptest` for encode/decode round-trips and invariants; recorded byte-stream
   fixtures behind `Transport`; UI tests with `egui_kittest`; a manual hardware checklist per
   model (`docs/devices.md`).
2. A model is "Verified" in `docs/devices.md` only once a person reports it working on real
   hardware (model, firmware, OS, date, what they checked). Ported but untried is "Untested".
3. A bug fix starts with a test that fails without the fix.
4. Never delete, `#[ignore]`, loosen or rewrite a test's expected value to get CI green. If an
   expected value is wrong, fix it with new provenance (A6) in a separate, explained change.
5. Tests are hermetic: no Bluetooth hardware, no network, no wall clock (inject `Clock`), no
   machine-specific paths.
6. Coverage floor: 85% line coverage on `dc-core`, `dc-protocol` and `dc-api`
   (checked with `cargo-llvm-cov`), once implemented.
7. Snapshot changes need a reason in the commit.
8. Test data is fictional: Bluetooth addresses from the locally administered range
   (`02:00:00:xx:xx:xx`), made-up device names, no real serial numbers, and no real health or
   activity data (synthetic series only).

## F. Process

1. Small changes: one concern per change, ideally under 400 changed lines excluding snapshots
   and model tables.
2. Review: a fresh reviewer reads the diff itself, not the author's summary.
3. Commits explain why. Breaking a rule above requires saying so in the commit message.
4. CI must be green before merge.
5. Brand names appear only as factual compatibility labels. No manufacturer logos, product
   artwork or screenshots from vendor apps are used. device-center is not affiliated with BudsLink or
   any manufacturer.
6. Mock first, screen later. The mock (`design/mock/index.html`, notes in
   `design/mock/NOTES.md`) is the design contract. No screen is built until its mock exists and
   the owner has approved it.
7. Screens match the mock point to point: layout, spacing, type, colours, icons, copy, states
   (loading, empty, unknown, stale, error, pending, not confirmed) and interactions. A difference
   is a bug in the screen, unless the mock is changed first, in its own approved change. UI pull
   requests include a screenshot of the screen beside the same mock state.

## G. Upstream (BudsLink and later sources)

1. device-center ports BudsLink's device protocols, so the ported code is a derivative work of
   BudsLink, which is GPL-3.0-or-later. Some of that code traces through BudsLink to AGPL-3.0
   projects (Gadgetbridge for Sony, ear-web and earctl for Nothing), so the whole work, every
   crate and binary, is AGPL-3.0-or-later (`LICENSING.md`). Every file that contains ported logic
   starts with a header naming the BudsLink source file(s) and commit it was ported from, and
   keeps the upstream copyright line, which states the upstream file's licence. A ported file
   with expressions also found in an AGPL-3.0 project adds a line naming it (see `NOTICE`).
2. Port the behaviour, not the structure. Frame layouts, opcodes, checksums, timeouts and model
   tables are translated faithfully; the Rust structure is ours.
3. `docs/upstream-sync.md` records the BudsLink commit each brand module was last synced to.
   Syncing to a newer upstream commit is its own change, and its commit summarises the upstream
   changes it brings in.
4. A bug found in upstream behaviour is reported to BudsLink (issue or pull request) and the link
   recorded in `docs/upstream-sync.md`. A local deviation from upstream is listed there with its
   reason until upstream agrees or rejects it.
5. BudsLink's copyright notice is kept in `NOTICE` and credited in the README, with the AGPL-3.0
   projects its Sony and Nothing code traces to.
6. Other device classes (watches, bands, rings) may port from other open-source projects. Before
   the first line is ported from a new upstream, its licence is checked and the owner agrees in
   writing in `docs/upstream-sync.md`. Sources must be compatible with AGPL-3.0-or-later (for
   example GPL-3.0 or AGPL-3.0 projects such as Gadgetbridge, or permissive ones); the owner
   decided on 2026-12-05 that the whole work is AGPL-3.0-or-later. Each upstream gets its own
   NOTICE entry and rows in `docs/upstream-sync.md`.

## H. Wire safety

Written after v0.1.3 sent Samsung's RF test command as "equalizer"
(`docs/incidents/2026-12-01-galaxy-rf-test-mode.md`). A wrong byte on a real device can brick it, so
what we may send is data, checked in production.

1. Every protocol has a production allowlist of the commands it sends and a denylist of commands it
   must never send, both enforced at the encode path. A command on neither list is refused (fail
   closed), with a typed error, never a panic. Galaxy: `galaxy/guard.rs`. Sony: `sony/guard.rs`.
   Nothing: `nothing/guard.rs`. Soundcore: `soundcore/guard.rs`. Bose: `bose/guard.rs`.
   Fast Pair: `gfps/guard.rs`. Pixel Buds: `pixel/guard.rs`. OPPO family: `oppo/guard.rs`.
   Cambridge Audio: `cambridge/guard.rs`. Xiaomi and Redmi: `xiaomi/guard.rs`. Sennheiser:
   `sennheiser/guard.rs`. AirPods and Beats: `airpods/guard.rs`.
   Edifier: `edifier/guard.rs`.
   vivo and iQOO: `vivo/guard.rs`.
   JBL: `jbl/guard.rs`.
   Huawei and Honor: `huawei/guard.rs`, one list of sent commands each.
   Jabra: `jabra/guard.rs`.
   SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, QCY and TOZO: `earbuds/guard.rs`.
   Gaming headsets with a USB dongle: `headsets/guard.rs`; only its `Frame` can be written.
   Mice and keyboards on USB: `input/guard.rs`; only its `Frame` can be sent.
   Game controllers: `controllers/ask.rs`; only its `Frame` can be sent, one question for the battery and nothing else.
   Each new brand adds its own before its first write.
2. Every id we send, a read as well, needs a source besides BudsLink: an official one, a second separate one, or an
   observed capture from a real device (rule G). A change is offered on a model when **one official source** says it, or,
   only where nothing official exists, when **two separate sources agree**. Decided by the owner on 2026-12-25 for every kind of device: "if we have some
   official app or official docs then that is also act as a source, the only way we need two is when there is
   nothing official". Before, every change needed two separate sources, and until 2026-12-24 one of
   them had to be a capture or a read-back from real hardware.
   - **Official** is the maker's own app, its data files (model lists, catalogues, configuration), its documents, its
     published source code or its firmware. Somebody's published reading of the maker's app counts as official when it can be
     followed: it names the app and the place in it (file, table, class or constant), or it is the maker's data file
     itself. A project that only says "from the app", or gives numbers without an origin, is an ordinary source.
   - **What it must say:** that this model (by id or name) has this setting, and the command and its values, for this model or
     for the protocol the app uses for it. A command proven on a sister model says nothing about this model.
   - **Two separate sources** do not come from each other: copies of one another are one source.
   - **A real device beats the official source.** Where a recording or an owner's test says otherwise, or the model is known
     not to do it or to be harmed by it, it stays closed.
   - Two public readings of the same app that disagree on a number or a value: closed until settled, as one was read wrongly.
     Two ordinary sources that disagree: closed too.
   - We use what is published. We do not download, unpack or decompile a maker's app or firmware ourselves, and we take facts, not
     code. Private protocol notes are not an official source by themselves; a public reading beside them is.
   - The device must first answer the read in the expected form, and where it lists what it has, only that is offered. A
     change counts when the device confirms it (H5). The value before it is kept and can be put back.
   - Where nobody is known to have tried a change on the model, the app and `dcx` say so. "Confirmed by an owner" and "in the
     maker's list, nobody has tried it" are two different texts.
   - Known harm stays closed: a command on a never-sent list needs a new yes from the owner. Never firmware,
     reset, pairing, calibration, renaming, a raised volume limit, a hearing warning turned off, a health test or a
     sound in the ear, nor a change that restarts the device or drops its link, unless the app already handles it.
     One source can have a wrong number: `docs/incidents/2026-12-01-galaxy-rf-test-mode.md`.
   - Each entry says in the code which kind its source is (official, with the app and the place in it; or the two separate
     ones), and so does the brand's audit. A test fails for an entry with neither.

   **Try it** (the owner, 2026-12-26: "Build all three"). A setting that only one ordinary source describes, or on whose value the
   sources disagree, may be tried by the person on their own device, when no harm from it is known on the model or a sister model:
   - The person starts it, after reading what is not certain, what will happen and that the old value goes back.
   - The old value is read and is on the disk before anything is sent. What cannot be read cannot be tried. Where the sources disagree on
     how to read it, a trial proves nothing: closed.
   - One value is written and read back. If it is not that value, or no answer comes, the old one goes back and is read again.
   - Then the person is asked whether it worked, for 30 seconds. Only a yes keeps it. After a crash the next start offers the old value.
   - A yes opens the setting on this device alone, for this model and firmware, and can be taken back.
   - What may be tried is a list of its own, apart from the allowlist. Each entry has its source and why it is uncertain. The guard lets
     such a command through only with a permit for a trial, for putting back, or for a device whose person said yes. A test fails for an
     entry without a source, and for one on a never-sent list.
   - Never a block that holds more than the setting, unless the rest goes back byte for byte.
   - Only one trial runs at a time, and while it runs nothing else is written to that device: no scene, action, One colour or other page.
   - Setting changes that cannot be seen or heard within the time are not tried.
   - The result goes into a report that only the person can send. It never has a serial number or an address.

   **Send** (the owner, the same day). A device that cannot say how a setting is may be sent a value, when the command itself has the source
   that this rule asks for. The page and `dcx` show no state, say that the result cannot be checked, and never show what was sent as what the
   device has. This is the one exception to A5 and H5. Not where harm is known.

   The source (the official one, or the second one: GalaxyBudsClient, Gadgetbridge,
   mos9527/SonyHeadphonesClient or a capture) is stored beside the id as data (`wire::Source`), and
   a test per brand fails if an entry lacks it or two disagree. `docs/galaxy-id-audit.md` and
   `docs/sony-id-audit.md` list every id and its sources.
3. A new write stays disabled (a typed `Disabled` with a reason shown in the app and CLI) until it
   is verified on hardware or has the source H2 asks for. Where another source disagrees or names something
   else, we do not guess a corrected value: the command stays disabled until a capture settles it.
4. The guard tests are never loosened, skipped or deleted to get green. Adding a command to an
   allowlist is a reviewed safety decision in its own change, with its source named (H2).
5. A write is confirmed only by a message the device is known to send: an observed capture, or a
   second source, must show that it answers the read-back on demand after connecting, or which
   acknowledgement carries the value. v0.1.5 waited for a status the Galaxy Buds Pro never send, so
   every change that worked was reported as failed. Each brand's session tests cover a device that
   only acknowledges, one that resends old messages, one that answers late and one that sends
   updates nobody asked for.
6. A device is shown as not responding only after it left unanswered a request it is known to answer
   at any time on a link, shown by a capture or a second source (named in the session's `probe.rs`).
   Without one, the session has no silence check: a quiet device is connected until the link drops.
   v0.1.5 asked the Galaxy Buds Pro for a status they never send on request and turned their controls
   off. No test recording may invent the reply that such a check waits for.
