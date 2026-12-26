# Galaxy Buds Pro screens and in-app pairing — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc-app` shows a Galaxy Buds Pro the way the approved mock does: Home card and alerts,
sidebar row, device page, four sub pages plus About, every reachable state. It can also pair a new
device from the app on Linux, and the `dc` CLI can too (`dc scan`, `dc pair`), with the same
confirmation. Exit: every state id in `docs/galaxy-mock-checklist.md` matches the mock point to
point, except the gaps the owner accepts in `docs/m2-mock-gaps.md`.

**Architecture:**
- Two tracks after the shared tasks. They touch disjoint files.
  - **Galaxy screens:** `view/galaxy/*` (pure view models from `DeviceSnapshot`) plus
    `screens/galaxy*` (drawing). One screen task per page group, run in parallel.
  - **Pairing:** `dc-transport` grows `scan` and `pair` on the `Transport` trait, with
    BlueZ and a scripted `FakeRadio`. `dc-api` wraps them in `Scan` and `Pairing` handles,
    with the name hint, the 60 s timer and half-bond removal. `dc-app` draws the Add device flow,
    and `dc-cli` adds `dc scan` and `dc pair`.
- Pairing is sensitive (rule A4). `DeviceManager::pair` takes only a `PairConfirmation` built from
  the row the user saw, the same way `forget` takes a `Confirmation`.
- Front ends never see a `BtAddr`. A nearby row's id is a `DeviceId`, derived with the same key
  as paired devices, so a row and its later paired device have the same id.

**Tech Stack:** Rust 1.100; egui, eframe and egui_kittest 0.36.x; bluer 0.17.4 (features
`bluetoothd`, `rfcomm`); tokio (paused clock in tests); clap; thiserror; cargo-nextest. Python 3
only for the fixture generator.

**Spec:** `docs/superpowers/specs/2026-11-30-galaxy-gui-and-pairing-design.md` at commit
`ad7aa27` (PR #25; the newest commit on `m2-mock-galaxy` on 2026-11-30 is `a3b71d1`, which only renumbers the gap row to G48, so the spec and mock are unchanged since `ad7aa27`): §3 (changes to approved screens), §4.1 (Galaxy page, value table, states,
writes), §4.2 (Add flow, ten steps, tips table), §5 (interface requests), §6 (tests), §7 (open
questions). Section 4.2 step 7b at `ad7aa27` decides the model check: "Checking the model…"
lasts until BlueZ reports `ServicesResolved`, and "Model information not reported" comes from a
15 s app timer.

**Contract:** `design/mock/index.html` at commit `ad7aa27`. That is the mock after the truth
review fixes C1 and I1–I8 and the re-review fixes of `153c786` (balance, model-check states,
no-answer, locked writes); the file is unchanged since `6196e65`. In this plan, **"mock :N"**
means `design/mock/index.html:N, commit ad7aa27`. Notes:
`design/mock/NOTES.md`. Truth review:
`m2-app/.superpowers/sdd/2026-11-30-m2-app-shell/mock-galaxy-review.md`.

**Base:** `origin/m2-app` at `97a47b8`. PR #26 (Galaxy `dc-api` and `dc-protocol` from `main`,
last commit `bea33d4`) and PR #25 (the mock and the spec; `design/mock/index.html` and the spec
are byte-identical to `ad7aa27`) are both merged. Every path and line in this plan was read there.
That base has:
- the Galaxy session start and `NotBusy` seeding `NotReadYet` on a live link;
- `SettingsSupport { Full, CliOnly, NotSupported }` (`crates/dc-api/src/snapshot.rs:58`):
  `CliOnly` for the Galaxy Buds Pro **and** Sony v2 (`manager.rs:219`, `:231`), `NotSupported`
  for other Galaxy models;
- `settings_in_app` and `settings_notice` (`crates/dc-app/src/view/device.rs:407`, `:415`), with
  the "use the `dc` CLI" notice `NOT_IN_APP_YET` for `CliOnly` and `NOT_SUPPORTED_YET` for
  `NotSupported`;
- gap rows G49 (the Galaxy interim notices) and G66 (Sony v2 waits for a dc-api mode list and an
  approved mock).

The Sony v2 pages keep the `NOT_IN_APP_YET` notice through this whole plan.

**Not in this plan:**
- The tray (M4). The mock draws Galaxy tray rows (mock :869-876), but `dc-app` has no tray.
  Gap row G50.
- Windows and macOS scan and pair. Their `Transport` impls inherit the default methods, which
  report `NotOnThisPlatform` (M3 fills them).
- A "Turn on Bluetooth" button (spec §7 q4, not drawn).
- The Commute Buds mock device (spec §7 q1: it is not built).

## Calls made in this plan (rulings, owner to check)

1. **The approved mock and the owner's rulings at `6039c1c` settle spec §7.** The owner decided
   q6 (Show all nearby), q9 (trust and connect) and q10 (a Part line on Forget too). The mock
   draws the answers to questions 3, 7, 8, 12 and 13:
   - q3: the noise cancelling level shows only with Noise Cancelling.
   - q7: the timeout is 60 s.
   - q8: Pair as audio is offered.
   - q12: leaving the page cancels pairing.
   - q13: "Other" is always offered, per side.
   - These are built as drawn.
2. **Trust and connect (q9, decided by the owner).** After `Pair` succeeds, BlueZ marks the
   device `Trusted` and calls `Connect`. `PAIR_EFFECT` says so (mock :1200). A failed connect is
   not a pairing failure: the page shows success and the device page shows its link state.
3. **What "audio-looking" means for Show all nearby (q6, decided by the owner; mock
   :1187-1188).** By default, a row is listed if it is seen in this scan and either its major
   Class of Device is Audio/Video (0x04) or its name has a hint. A device with a name hint counts
   as audio-looking even when its class is unknown. Every other row seen in this scan appears only
   after "Show all nearby". It is tagged "Not an audio device" with the sub line "Seen in this
   scan. Does not look like an audio device. Pairs without controls." (mock :1112).
4. **The Galaxy name hint needs the brand word.** A name gets a Galaxy hint only if it contains
   "galaxy" (case-insensitive) and then matches upstream `model_for_name`. Upstream only applies
   those rules after the MEP UUID matched; without that, "Pixel Buds Pro" would read as "Likely
   Galaxy Buds Pro". Sony name rules are used as they are: they are exact model codes.
5. **Waiting and not-confirmed lines name the device by its name.** The mock text "Galaxy Buds
   Pro" (mock :1023-1024) equals `D.gbp.name`, and the XM4's mode line uses `d.name` (mock :683).
   So the line reads "Waiting for <name> to confirm <field>…". With no name, the model is used.
6. **A recognised but unported model after pairing** (for example a Galaxy Buds2 whose name was
   hinted correctly) shows the success state with interim copy. The step reads "Recognised as
   Samsung Galaxy Buds2" with the sub line "Controls for this model are not ported yet.". The sub
   line reuses the copy at mock :1111, the mock draws no such success, and it is recorded as gap
   G51.
7. **The passkey-enter dialog shows the 0000 sentence only when the hint's brand is Sony**
   (spec §4.2 step 6).
8. **The CLI prompt (rule A4 parity):**
   - `dc pair` prints the same five facts as the dialog (Device, Model, Controls, Part, Effect),
     then asks `Pair <name> with this computer? [y/N] `. Only `y` or `yes` (case-insensitive)
     proceeds.
   - When stdin is not a terminal, it refuses with exit code 2 and
     `dc pair needs a terminal to confirm; nothing was paired`.
   - There is no `--yes` flag. Passkey prompts are asked on the terminal with the dialogs' words.
9. **The Galaxy `snapshot` link variant is built.** The Galaxy session already answers the
   0x61 status with `Freshness::Snapshot { read_at }` (`session/galaxy/tests/mod.rs:66` on
   PR #26), so `galaxy-device.*.snapshot` is in the checklist.
10. **"Unported" is read from `SettingsSupport::NotSupported`, not from a reason string.** dc-api
    already gives every reading of a Galaxy model without a session
    `Unsupported { "<model> support is not ported yet" }` through `Why::NotPorted`
    (`galaxy_snapshot.rs:296-305`) and sets `settings = NotSupported` (`manager.rs:229-233`). The
    plan adds no constant and changes no reason; the test `an_unported_layout_ignores_the_error`
    stays as it is.
11. **Galaxy state ids get their own checklist**, `docs/galaxy-mock-checklist.md`, and their own
    rig modules. The M2 checklist and its 52-id test stay untouched.
12. **The model check after pairing (spec §4.2 7b at `ad7aa27`) is split by owner.**
    - `dc-api` reports only what it has decided: `Checking` until the transport reports
      `ServicesResolved` and `Kind::of` is no longer `NeedsModalias`; after that, `Model` or
      `NoMatch`. It re-checks on every device event and never decides "not reported" itself.
    - `dc-app` starts a 15 s timer (`MODEL_NOT_REPORTED_AFTER`) when pairing succeeds. While
      still `Checking` after it fires, the page shows "Model information not reported". When the
      model resolves later, the page switches to success or no-match.
    - `dc pair` waits up to the same 15 s and prints the matching sentence.
13. **The banners' Connect, Reconnect and Stop buttons follow G6** (spec §3 "Banner buttons"): the
    app draws the Galaxy banners without them, as it does the approved ones.
14. **Galaxy tone and tags (spec §7 q15).** A Galaxy device is drawn in its family tone
    `GALAXY_TONE = #ec6aa5` (mock :516) at any sidebar position, wherever a Sony device takes its
    positional tone (`tone_for`): sidebar dot, card, hero, Add-flow hero. A device that is not live
    takes `OFF_TONE` whatever its family. Tags use the pill styles of mock :367-374 as drawn.
15. **Two link cases the mock draws only one way.**
    - An unported model shows "Connected · controls not ported yet" only while the link is
      `Connected`. Otherwise its freshness line and capsule are the normal link line (for example
      "Not connected · last seen …"); the part note stays "not ported yet", the nav note "Not
      supported yet" and the banner "<model> support is not ported yet." (it is a fact about the
      model, not the link).
    - A link that is `Connected` with no reading a `Value` yet (every reading `NotReadYet`, the
      seed PR #26 makes) is drawn as the mock's `connecting` state ("Connecting…"), not as a page
      of "—". The rule is named `first_read_pending`.
16. **Sony v2 is `CliOnly`, so the XM5's Add-flow copy names the CLI.** The mock's XM5 confirm
    ("Only if it is confirmed as that model once paired. Untested on hardware.") and success
    ("Controls are untested on hardware.") promise in-app controls a v2 model does not have.
    `Hint` and `Recognition` carry a `Support` level taken from the model's family, and the copy
    follows it; the fixed XM5 copy is a mock correction in gap G52 (Task 12 copy table).
17. **The mock's confirm Model line for a device with no hint is wrong.** For "Living room TV" it
    reads "Likely Not recognised (from its name)" (mock :1200). The app writes "Not recognised"
    for every row without a hint. The pairing hero names the hinted model as a fact (mock
    :1139-1141 `flowHero`); the app prefixes it "Likely", as the confirm does. Both are mock
    corrections in G52.
18. **The row sub-line names the model the way the mock does, by brand.** A Samsung hint uses the
    table name ("Confirmed as a Galaxy Buds Pro, or not, once it is paired."); a Sony hint uses
    "Sony <name>" ("Confirmed as a Sony WH-1000XM5, or not, once it is paired.") (mock
    :1109-1110). This reproduces the mock exactly; no gap.
19. **The noise control cycle refusal is client-side, as in the mock.** The view refuses an
    empty side before sending anything. Any other refused write (`ControlChannelBusy`,
    `NotConnected`, `StateUnknown`, `WritePending`, `InvalidValue { what }`) shows the
    `ApiError`'s own sentence as a red status line under its group with no Try again, the rule of
    G40 (a).
20. **Pairing entry checks.** `DeviceManager::pair` refuses before any transport call:
    `ApiError::InvalidValue { what: "confirmation" }` for a token whose effect is not
    `PAIR_EFFECT` or that names a row of another scan, and `ApiError::DeviceUnknown` for a row that
    is not in the current scan (the scan was dropped or the row went `Gone`). The app draws
    `DeviceUnknown` as the "Could not reach <name>." failure. These reuse the refusals `forget`
    already has (`manager.rs:535-544`); no `ApiError` variant is added.
21. **`dc pair` takes a typed code visibly.** Hiding input needs a new dependency, and the codes
    are one-time pairing codes. The prompt says so: "Enter the code for <name> (shown as you
    type):". No dependency is added.

## Global Constraints

- Gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`. Locally run only the targeted checks; full
  gates run on GitHub Actions through each task's PR (owner rule).
- Library crates have no `unwrap`, `expect`, `panic!`, `todo!` or `unsafe`, use `thiserror` errors,
  and document every public item. Tests may use `#[expect(clippy::unwrap_used, reason = "…")]`, as
  the existing tests do.
- No `_ =>` arm over a domain enum (rule A3). This covers `NoiseControl`, `WearState`,
  `GalaxyEq`, `ConversationTimeout`, `TouchAction`, `ReadError`, `PairError`, `PairFailure`,
  `Prompt`, `AdapterState` and `Route`. Unknown raw values are drawn as "Unrecognised value (n)",
  and `InvalidValue` as "Out of range (n)".
- Never show stale, partial or guessed state as current (A1). A reading with no value draws "—"
  plus its reason, and its control is disabled.
- A write is applied only when the device confirms it (A5). The confirmed value stays on screen.
  "Still <value>" is read from `WriteState::shown()` at render time, never captured when the write
  began. Nothing is retried except by Try again.
- Sensitive actions (pair; unpair is the existing Forget) are confirmed naming Device, Model, Part
  and Effect, in the app and the CLI alike. `PAIR_EFFECT = "Pairs it with this computer, marks it
  trusted and connects it. You can unpair it later."` (mock :1200). Forget names "Part: Whole
  device" too (owner ruling q10, Task 15).
- Every expected value carries provenance (A6). Use `derived-upstream` (BudsLink file and commit
  `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`), `derived-doc` (URL and date read; BlueZ docs per
  spec §5.6, read 2026-11-30) or a mock line (mock :N). Never copy our own output.
- Never delete, ignore or loosen a test to get green. Superseding a test (the interim Galaxy notice)
  is a separate commit that says which approved mock line replaces it (rule E4). The interim tests
  in `crates/dc-app/tests/galaxy.rs` (one of them moved unchanged to `tests/galaxy_home.rs` by
  Task 3) and `search_and_add_device_are_drawn_and_inactive`
  (`tests/shell.rs:232`) are superseded that way, each in the task that changes the behaviour.
- Test-only seams never ship. Nothing test-only goes under a default feature (`dc-cli`'s `replay`
  is a default feature): tests use `#[cfg(test)]` code or the non-default `dc-api` `testing`
  feature as a dev-dependency.
- `Debug` never prints a device name, a full address or a code. `Nearby`, `NearbyRow`,
  `PairConfirmation`, `Prompt`, `Answer`, `PairEvent` and `PairView` get hand-written `Debug`
  impls: the address as its short hash, a name as `<n chars>`, a passkey or code as `***`.
- `dc-protocol` stays pure. `Transport` is the only seam to BlueZ. Front ends import only `dc-api`
  and `dc-core`, so `dc-api` re-exports `Prompt`, `Answer`, `CodeKind` and `CancelReason`.
- The UI thread never blocks (D1). Scan and pairing state reach the app through `tokio::sync::watch`
  handles plus the manager's `Repaint`. Dropping a `Scan` stops discovery; dropping a `Pairing`
  before `Bonded` cancels it, and after `Bonded` only stops the model watch (D4). Channels are
  bounded: `SCAN_EVENTS = 64`, `PAIR_EVENTS = 16`.
- Privacy (D7, spec §5.5): addresses never reach the UI or logs in full; logs use the short hash.
  Passkeys, PINs and typed codes are never logged at any level. Device names are shown, never
  logged.
- Copy follows the mock character for character, including "…" (U+2026), "·" and curly quotes.
  The house word is "Untested".
- Snapshot tests run under feature `snapshots`, in both themes, at the rig's 1140×780 on the
  paused clock starting 14:28:00Z. Names follow `galaxy_<page>_<variant>_<theme>` and
  `add_<state>_<theme>`.
- Commits are signed off (`git commit -s`) as DevanshChoubey <devanshchoubey@gmail.com>, with no
  co-author or generated-by lines. There is one draft PR per task, based on `m2-app`.

## Review Focus

1. **Galaxy values after the manager stops.** `DeviceSnapshot::make_stale`
   (`crates/dc-api/src/snapshot.rs:132`) does not touch `snapshot.galaxy`, and `dc-app` `core.rs`
   calls it after a shutdown. Wear, mode and every Galaxy setting would then stay drawn as live.
   Expected: every Galaxy reading turns `Stale { since }`. Task 2 test
   `make_stale_marks_galaxy_readings`; Task 4 test `galaxy_values_after_shutdown_are_old`.
2. **Cancel races the bond.** The user presses Cancel and BlueZ finishes `Pair` anyway. Expected:
   a device that was not paired before this attempt is removed again (`forget` called once). A
   device paired before the attempt (BlueZ answers `AlreadyExists`, or a bond made elsewhere
   between scan and pair) is never removed, and a bond that has succeeded is never removed by the
   timer. Task 11 tests `cancel_after_bond_removes_the_half_made_bond`,
   `already_exists_then_cancel_keeps_the_device` and `connect_stalling_past_60_s_keeps_the_bond`.
3. **Devices BlueZ only remembers.** `discover_devices` first emits every known device, including
   ones out of range and ones already paired. Expected: a row appears only after an RSSI reading
   or a discovery event during this scan, and leaves when the device is gone. Task 17 tests
   `remembered_devices_are_not_listed_until_seen` and `gone_removes_the_row`.
4. **A non-Samsung "Buds Pro".** "Pixel Buds Pro" or "Nothing Buds Pro" must not read "Likely
   Galaxy Buds Pro". Expected: no hint (ruling 4). Task 11 test
   `other_brands_buds_pro_get_no_galaxy_hint`.
5. **The timeout fires while a prompt dialog is open.** Expected: the dialog closes, the page shows
   "Pairing timed out.", the agent's pending request is answered `No`, and nothing stays bonded.
   Task 11 test `timeout_during_a_prompt_ends_it_and_leaves_no_bond`; Task 12 test
   `timeout_closes_the_passkey_dialog`.

---

## Tasks and parallelism

Three waves. Wave 0 has no code dependency between its tasks. Task 3 is the shared scaffolding:
every type, enum variant, empty module, hook, icon and rig stub the later tasks need, so the
screen track and the pairing track both start the moment it lands.

| # | Task | Track | Runs after | Parallel with |
| --- | --- | --- | --- | --- |
| 1 | Interface requests, gaps, checklist | docs | m2-app (97a47b8) | 2, 3, 15 |
| 2 | dc-api Galaxy fixes, `Brand::Samsung`, `brand_label` | shared | m2-app | 1, 3, 15, and every later task |
| 3 | Shared scaffolding: radio types, routes, tones, hooks, icons, stubs | shared | m2-app | 1, 2, 15 |
| 15 | Forget dialog Part line (owner ruling q10; running on `g-t15`) | shared | m2-app | 1, 2, 3 |
| 16 | dc-app Galaxy view core, widgets, rig, fixtures | screens | 2, 3 | 9, 10, 11, 17 |
| 4 | Galaxy device page (supersedes the interim page tests) | screens | 16, 15 | 5–8, 9–13, 17 |
| 5 | Galaxy on Home and in the sidebar (supersedes the interim Home test) | screens | 16 | 4, 6–8, 9–13, 17 |
| 6 | Noise Control and Ambient Sound sub pages | screens | 16 | 4, 5, 7, 8, 9–13, 17 |
| 7 | Sound and About sub pages | screens | 16 | 4–6, 8, 9–13, 17 |
| 8 | Controls & Gestures sub page | screens | 16 | 4–7, 9–13, 17 |
| 9 | dc-transport: FakeRadio | pairing | 3 | 10, 16, 17, 4–8 |
| 17 | dc-transport: BlueZ scan and adapter supervisor | pairing | 3 | 9, 10, 11–13, 16, 4–8 |
| 10 | dc-transport: BlueZ agent and pair | pairing | 3 | 9, 11–13, 16, 17, 4–8 |
| 11 | dc-api: name hint, `Scan`, `Pairing`, timer, half bonds | pairing | 2, 9 | 10, 16, 17, 4–8 |
| 12 | dc-app: Add device flow | pairing | 3, 11, 15 | 4–8, 10, 13, 17 |
| 13 | dc-cli: `dc scan`, `dc pair` | pairing | 11 | 4–8, 10, 12, 17 |
| 14 | Mock comparison, checklist, owner hardware check | final | all | — |

The critical paths are 3 → 16 → (4 to 8) and 3 → 9 → 11 → (12, 13). Splitting Task 16 further
would not shorten the first: Tasks 4–8 all consume its view core. Task 10 and Task 17 are off
both paths; the owner hardware check (Task 14) needs them.

Why the pairs are safe. No two tasks in one row's "Parallel with" share a file, and none needs the
other's interface:
- Wave 0. Task 1 writes only `docs/`, and only its own rows of `docs/m2-mock-gaps.md` (Task 15
  edits only the G38 row). Task 2 writes `dc-core/src/device.rs`, `dc-api` `manager.rs`,
  `snapshot.rs`, `session/galaxy/{values,mod}.rs`, `view/device.rs`, `dc-cli/src/render.rs` and
  `tests/manager/galaxy.rs`; Task 3 writes none of them. Task 15 writes `screens/confirm.rs`,
  `tests/confirm.rs` and the `forget_*` snapshots; Tasks 2 and 3 write none of them.
- Task 3 creates every file a later task fills, and every `mod`/`pub mod` line, Cargo feature,
  enum variant and hook: no later task edits a `mod.rs`, `lib.rs`, `route.rs`, `shell.rs`,
  `core.rs` or `Cargo.toml` that another later task also edits.
- Tasks 9, 10 and 17 each own one dc-transport file (`fake_radio.rs`, `bluez_pair.rs`,
  `bluez_scan.rs`); Task 3 already wrote the delegating lines in `bluez.rs` and the re-exports.
- Task 11 writes `dc-protocol` `hint.rs`, `models.rs`, `model.rs`, `lib.rs` and `dc-api`
  `scan.rs`, `pairing.rs`, `confirm.rs`, `manager.rs`, `lib.rs`, `testing.rs`; Task 2 has landed
  before it (both touch `manager.rs`), and no screen task touches a crate other than `dc-app`.
- Task 16 owns `view/galaxy/mod.rs`, `widgets/{chips,status_line,seg,modes}.rs`,
  `screens/galaxy_sub/mod.rs` and `tests/rig/galaxy.rs`; Tasks 4–8 each own their own
  `view/galaxy/<page>.rs` and `screens/galaxy*/<page>.rs`.
- Task 4 owns `tests/galaxy.rs` and `screens/galaxy.rs`; Task 5 owns `tests/galaxy_home.rs`
  (Task 3 moved the interim Home test there), `view/home.rs`, `view/nav.rs` and
  `view/galaxy/home.rs`. Neither touches `view/device.rs` or the Sony screens: `settings_in_app`
  and `settings_notice` stay, and the Sony v2 `CliOnly` notice keeps working. Between the two
  landings the Home card may show the Galaxy mode while the device page is still the interim one;
  both land before v0.1.0.
- Task 12 owns `add.rs`, `screens/add*.rs`, `view/add.rs`, `widgets/{tag,step_row,empty_state,passkey}.rs`,
  `tests/rig/add.rs` (with `Rig::with_radio` in it) and a new entry point in `widgets/dialog.rs`. It
  runs after Task 15, which extends `DialogSpec` in the same file.
- Task 13 owns `dc-cli` `args.rs`, `app.rs`, `pair.rs` and `tests/cli.rs`'s one new test (Task 3
  already added the `fake-radio` dev-dependency).
- Task 4's `galaxy-device.forget` snapshot draws the Forget dialog, so Task 15 lands before Task 4.

File ownership is exclusive. A file is written only by the task that lists it. When a later
task needs a hook in a shared file, the earlier task creates that hook. There is one exception,
`docs/m2-mock-gaps.md`. Task 1 writes a placeholder row for every reserved number ("reserved:
Task N"), and each task edits only its own rows; a row is closed by the task that lands the work
(Task 12 closes G12; Task 15, already running on `g-t15`, closes the G38 Forget "Part" item
itself, and no other task touches that item).

---

### Task 1: Interface requests (C8), gaps and the Galaxy checklist

**Files:**
- Modify: `docs/interface-requests.md` (append rows)
- Modify: `docs/m2-mock-gaps.md` (append G50–G52, and reserve G53–G65 by task, as below; G48 is
  the "last seen yesterday" row from PR #25, renumbered at `a3b71d1`; G49 (Galaxy settings page)
  and G66 (Sony v2 page) are PR #26's rows)
- Modify: `docs/brands.md` (Samsung row: Galaxy Buds Pro "in app, untested")
- Create: `docs/galaxy-mock-checklist.md`

**Interfaces:**
- Produces the checklist's state ids, which Task 16 (`all_galaxy_state_ids`) and Task 12
  (`all_add_state_ids`) build exactly.
- Placeholder gap rows, which Task 1 writes now. The numbers each task may use: Tasks 3 and 16 G53–G54, Task 4 G55–G56, Task 5 G57, Task 6 G58, Task 7
  G59, Task 8 G60, Task 12 G61–G64, Task 13 G65.

- [ ] **Step 1: File the interface requests.** One row each, in the format `| Date | From task |
  Crate | Request | Decision |`, date 2026-11-30, decision "accepted (spec §5, PR #25)":
  - dc-core: `Brand::Samsung`.
  - dc-protocol: `pub fn likely_model_by_name(name: &str) -> Option<NameMatch>`, with
    `pub enum NameMatch { Sony(&'static ModelEntry), Galaxy(&'static GalaxyModel) }`.
  - dc-transport: `AdapterState`, `Nearby`, `ScanEvent`, `ScanSession`, `Prompt`, `CodeKind`,
    `Answer`, `PairEvent`, `Paired`, `PairError`, `CancelReason`, `PairSession`. `Transport`
    gains `scan` and `pair` with default bodies, and `FakeRadio` is added. Signatures are in Task 9.
  - dc-api: `DeviceManager::scan`, `Scan`, `ScanView`, `AdapterView`, `NearbyRow`, `Hint`,
    `Support`, `likely_model_by_name`; `DeviceManager::pair`, `PairConfirmation`, `PAIR_EFFECT`,
    `PAIR_TIMEOUT`, `LISTED_WITHIN`, `Pairing`, `PairView`, `PairDone`, `Recognition` and
    `PairFailure`; `testing::radio`. Signatures are in Task 11.
- [ ] **Step 2: Add the gap rows** in the existing column format:
  - G50, the tray (M4): mock :869-876 draws Galaxy rows.
  - One placeholder row per reserved number G53–G65: `| G<n> | reserved: Task <N> | — | open |`.
    The owning task overwrites its row or marks it "unused".
  - G51, the recognised-but-unported success: ruling 6.
  - G52, Add-flow mock corrections (rulings 16 and 17): the confirm Model line for a row with no
    hint, the XM5 (`Support::CliOnly`) confirm Controls line and success sub line, and "Likely"
    on the pairing hero. The fixed strings are in Task 12's copy table. Owner: fix the mock or
    accept.
  - Add a line to G6: the Galaxy banners follow it (ruling 13).
  - Add a line to G49: "Galaxy Buds Pro page planned in `docs/superpowers/plans/2026-11-30-galaxy-gui-and-pairing.md`
    (Tasks 4–8)". Its status changes only when Task 4 lands. G12 is not touched here, and neither
    is the G38 Forget "Part" item: Task 15 (running on `g-t15`) closes it itself.
- [ ] **Step 3: Write `docs/galaxy-mock-checklist.md`.**
  - Grammar: `galaxy-<page>.<theme>[.<variant>]` and `add-<state>.<theme>`.
  - Each id is one matrix row: `` | `id` | mock anchor | panel settings | result | ``. Result is
    left empty for Task 14.
  - The ids are exactly the tables below, each in `dark` and `light`: 77 Galaxy and 27 Add
    states, times two themes, 208 ids.
  - Each anchor names the mock lines and, where one exists, the review screenshot
    `design/mock/review/<name>.<theme>.png` at `ad7aa27` (for example `galaxy.anc-failed`).

  **Galaxy ids**. Each id's panel setting is the mock control (`m-glink`, `m-gwear`, `m-gread`,
  `m-gmodel`, `m-write`) that reproduces it. `first-read` (ruling 15) and `unported-off` have no
  panel control; their anchor names the ruling.

  | page | variants (beyond the default) | anchor |
  | --- | --- | --- |
  | `galaxy-device` | `snapshot`, `stale`, `reconnecting`, `unread`, `connecting`, `busy`, `unported`, `one-case`, `both-closed`, `bud-off`, `case-nr`, `low-bud`, `firmware`, `noreply`, `noreply2`, `unrec`, `invalid`, `ambient`, `off`, `mode-pending`, `mode-failed`, `anc-pending`, `anc-failed`, `amb-pending`, `amb-failed`, `nofw`, `forget`, `idle`, `first-read`, `unported-off` | mock :962-987, :997-1003, :1040-1067 |
  | `galaxy-home` | `busy`, `stale`, `low-bud`, `failed`, `unrec`, `noreply2`, `unported`, `connecting`, `unread` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 |
  | `galaxy-noise` | `firmware`, `noreply`, `unrec`, `stale`, `detect-pending`, `tmo-failed` | mock :1078-1081 |
  | `galaxy-ambient` | `firmware`, `custom-pending`, `custom-failed`, `sidetone-failed` | mock :1084-1087 |
  | `galaxy-sound` | `noreply`, `unrec`, `invalid`, `stale`, `eq-pending`, `eq-failed`, `bal-pending`, `bal-failed` | mock :1082-1083 |
  | `galaxy-controls` | `noreply`, `noreply2`, `unrec`, `stale`, `touch-pending`, `touch-failed`, `cycle-pending`, `cycle-failed`, `cycle-refused`, `lock-pending`, `lock-failed` | mock :1088-1090 |
  | `galaxy-about` | `nofw`, `busy` | mock :1041, :1091 |

  **Add ids**: `add-scan` (Galaxy Buds Pro already paired: "Paired" and Open), `add-scan-unpaired`,
  `add-confirm-buds2` (the Buds2 row's confirm), `add-confirm-xm5` (ruling 16, G52),
  `add-not-on-this-platform` (G62), and the other twenty-two `ADD_STATES` of mock :1099-1104
  (`scan-all`, `scan-empty`, `bt-off`,
  `no-adapter`, `bt-unavailable`, `confirm-galaxy`, `confirm-audio`, `pairing`, `passkey-compare`,
  `passkey-enter`, `passkey-show`, `success`, `success-checking`, `success-nomatch`,
  `success-noinfo`, `fail-mismatch`, `fail-timeout`,
  `fail-rejected`, `fail-notmode-galaxy`, `fail-notmode-xm5`, `fail-notmode-other`,
  `cancelled`). Each is prefixed `add-`, and its target is `DEFAULT_TARGET` (mock :1105-1106).
- [ ] **Step 4: Check.** Each checklist row has an anchor, and each gap row number is unique:
  `grep -c '^| `' docs/galaxy-mock-checklist.md` prints the count above.
- [ ] **Step 5: Commit** `docs: Galaxy GUI and pairing interface requests, gaps, checklist`.

### Task 2: dc-api Galaxy fixes, `Brand::Samsung` and `brand_label`

**Files:**
- Modify: `crates/dc-core/src/device.rs` (`Brand` gains `Samsung`)
- Modify: `crates/dc-api/src/manager.rs` (`Kind::snapshot` sets `brand: Some(Brand::Samsung)`
  for both Galaxy arms)
- Modify: `crates/dc-api/src/session/galaxy/values.rs`: split the Galaxy half of `visit` into
  `pub(crate) fn visit_galaxy(g: &mut GalaxyReadings, v: &mut impl Visitor)`, which `visit` calls;
  `Visitor` and `Stale` become `pub(crate)`. Nothing else in the file changes.
- Modify: `crates/dc-api/src/session/galaxy/mod.rs` (re-export those three `pub(crate)`)
- Modify: `crates/dc-api/src/snapshot.rs` (`make_stale` covers `galaxy`)
- Modify: `crates/dc-app/src/view/device.rs`: `brand_label` becomes `pub` and gains
  `Brand::Samsung => "Samsung"` (mock :516). Nothing else in the file changes.
- Modify: `crates/dc-cli/src/render.rs` (any exhaustive `Brand` match)
- Test: `crates/dc-api/src/snapshot.rs` (unit) and `crates/dc-api/tests/manager/galaxy.rs`

**Interfaces:**
- Produces: `Brand::Samsung`; `pub fn brand_label(Brand) -> &'static str` in
  `dc_app::view::device`; `make_stale` covering `galaxy`.
- Not this task (PR #26 has it): `NotReadYet` on a fresh live link; the unported reason
  "<model> support is not ported yet" and `SettingsSupport::NotSupported` (ruling 10). The
  `SettingsSupport` doc notes parked by the controller (R2: `CliOnly` is a front-end fact; R4:
  `not_connected` defaults to `Full`) are not touched, because this task does not edit that enum.

- [ ] **Step 1: Failing tests:**
  - `make_stale_marks_galaxy_readings`: a snapshot whose `galaxy` has
    `noise_control = Value(Confirmed(NoiseReduction), Live)` and `wear[0] = Value(Wearing, Live)`.
    After `make_stale(T)`, both are `Freshness::Stale { since: T }`, and
    `ambient_custom = Unsupported{..}` is unchanged.
  - `make_stale_times_out_a_pending_galaxy_write` (rule A5: a write is never shown as applied):
    `eq = Value(Pending { requested: Clear, last_confirmed: Dynamic }, Live)` becomes
    `Value(NotConfirmed { requested: Clear, last_confirmed: Dynamic }, Stale { since: T })`, the
    same result the session's `Stale` visitor gives when a link drops.
  - `galaxy_brand_is_samsung`: the Buds Pro fixture lists with `brand == Some(Brand::Samsung)`,
    and so does the Buds Live fixture (no session).
- [ ] **Step 2: Run** `cargo nextest run -p dc-api galaxy make_stale`. Expected: the three FAIL.
- [ ] **Step 3: Implement.** `make_stale` keeps its Sony body and adds
  `if let Some(g) = self.galaxy.as_mut() { visit_galaxy(g, &mut Stale(since)) }`. One code path
  marks Galaxy readings stale, the session's.
- [ ] **Step 4: Run** the same command. Expected: PASS. Then run `cargo check -p dc-app -j 4` and
  `cargo check -p dc-cli -j 4`.
- [ ] **Step 5: Commit** `dc-api: Galaxy brand and stale marking`.

### Task 3: Shared scaffolding (dc-transport types; dc-app routes, tones, hooks, stubs)

**Files** (the shared scaffolding: every empty module, enum variant, hook, icon and type the
screen and pairing tracks need, so all of them start when this task lands; no screen logic):
- dc-transport (types only; Tasks 9, 10 and 17 fill the bodies):
  - Create `crates/dc-transport/src/radio.rs`: every type and constant of Task 9's interface
    block, with the redacting `Debug` impls (D7) and no logic.
  - Modify `crates/dc-transport/src/link.rs`: `Transport` gains `scan` and `pair` with the default
    bodies of Task 9's block.
  - Modify `crates/dc-transport/src/lib.rs`: `mod radio;`, `#[cfg(target_os = "linux")] mod
    bluez_scan;` and `#[cfg(target_os = "linux")] mod bluez_pair;` (the same gate as `bluez`,
    `lib.rs:9`; bluer is Linux-only), `#[cfg(feature = "fake")] mod fake_radio;` and the
    re-exports. `radio` and `fake_radio` are not OS-gated.
  - Modify `crates/dc-transport/src/bluez.rs`: `BluezTransport` gains the field
    `pair_slot: bluez_pair::PairSlot` (set with `Default` in `new`), and `scan` and `pair`
    delegate with these fixed signatures, which Tasks 17 and 10 fill without touching `bluez.rs`:
    - `bluez_scan::scan(session: &Session, runtime: &Handle) -> BoxFuture<'_, ScanSession>`;
    - `bluez_pair::pair<'a>(session: &'a Session, runtime: &'a Handle, slot: &'a PairSlot,
      addr: BtAddr) -> BoxFuture<'a, Result<PairSession, PairError>>`.
  - Create `crates/dc-transport/src/{bluez_scan,bluez_pair}.rs`, whose stub bodies return the
    trait's defaults (`Adapter(NotOnThisPlatform)`, `Err(NotOnThisPlatform)`), so nothing claims
    a scan it cannot do; Task 17 and Task 10 own them afterwards. The `bluez_pair.rs` stub also
    declares `#[derive(Default)] pub(crate) struct PairSlot(tokio::sync::Mutex<()>)`. Create
    `crates/dc-transport/src/fake_radio.rs` (empty; Task 9 owns it).
  - In `radio.rs`, the session handles carry private control fields, `pub(crate)` constructors
    and the drop/cancel protocol, so Tasks 9, 10 and 17 build them without editing `radio.rs`:
    - `pub(crate) enum PairCtl { Answer(Answer), Cancel }`;
    - `PairSession { pub events: mpsc::Receiver<PairEvent>, ctl: mpsc::Sender<PairCtl> }` with
      `pub(crate) fn new(events, ctl) -> Self`; `answer` and `cancel` send on `ctl`. A closed
      `ctl` (the handle dropped) means cancel before `Bonded`, otherwise stop watching;
    - `ScanSession { pub events: mpsc::Receiver<ScanEvent>, discovering: watch::Sender<bool> }`
      with `pub(crate) fn new(events, discovering) -> Self`; `set_discovering` sends on the
      watch. A closed watch (the handle dropped) means stop discovery.
  - Modify `crates/dc-transport/Cargo.toml` (`fake = []`, not default).
  - Modify `crates/dc-api/Cargo.toml`: a new feature `fake-radio = ["testing",
    "dc-transport/fake"]`; `testing` itself does **not** enable `dc-transport/fake`. dc-api's
    self dev-dependency gains `fake-radio`. `testing::radio` and the FakeRadio re-exports are
    behind `fake-radio`.
  - Modify `crates/dc-app/Cargo.toml` and `crates/dc-cli/Cargo.toml`: a `[dev-dependencies]`
    line `dc-api = { path = "../dc-api", features = ["fake-radio"] }`. Both crates' default
    `replay = ["dc-api/testing"]` stays as it is, so with resolver 2 no normal or release build
    of `dc` or the app carries `FakeRadio`.
  - Test: `crates/dc-transport/tests/radio_types.rs`.
- dc-app, the rest of this list:
- Modify: `crates/dc-app/src/route.rs`:
  - `SubPage` gains `GalaxyNoise`, `GalaxySound`, `GalaxyAmbient` and `GalaxyControls`. `About`
    is shared and dispatched by family.
  - `Route` gains `AddDevice`.
- Modify: `crates/dc-app/src/screens/mod.rs`:
  - `Intent::Add(crate::add::AddIntent)`.
  - `pub mod galaxy; pub mod galaxy_sub; pub mod add;`.
- Modify: `crates/dc-app/src/screens/shell.rs`:
  - Every exhaustive match over the new variants (`back_of`, `route_kind`, `bar_of`, screen
    dispatch).
  - The four Galaxy sub pages (`GalaxyNoise`, `GalaxySound`, `GalaxyAmbient`,
    `GalaxyControls`) on a device that `is_galaxy` go to `galaxy_sub::show`, whose Task 3 stubs
    draw the title capsule and the `settings_notice` banner.
  - The hook `screens::galaxy::owns(device: &DeviceSnapshot) -> bool`, which Task 3's stub answers
    `false`, gates only `Route::Device`, `Route::Sub(id, About)` and the Sony-page redirect below.
    While it is `false`, a Galaxy device keeps today's interim pages (`headphones::show` and
    `sub::show` with the `settings_notice` banner), so the PR #26 tests in `tests/galaxy.rs` stay
    green. When it is `true` (Task 4): `Route::Device` goes to `galaxy::show` and
    `Route::Sub(id, About)` to `galaxy_sub::show`.
  - Mismatched routes redirect to `Route::Device(id)` (a device re-classified by a relist, see
    `manager::upsert`): a Galaxy sub page on a device that is not Galaxy, and `Sound`, `Controls`
    or `Battery` on a device `galaxy::owns`.
  - The sidebar "Add device" button goes to `Route::AddDevice`, with the active style there
    (`.add-btn.active`, mock :138, :438).
  - `Intent::Add` is forwarded to `core.add`.
- Modify: `crates/dc-app/src/theme/tokens.rs`: `pub const GALAXY_TONE: Color32 =
  Color32::from_rgb(0xec, 0x6a, 0xa5)` (mock :516, ruling 14), `pub enum ToneFamily { Galaxy,
  Positional }` and `pub fn device_tone(family: ToneFamily, index: usize) -> Color32`
  (`Galaxy` gives `GALAXY_TONE`; `Positional` gives `tone_for(index)`).
- Modify: `crates/dc-app/src/view/nav.rs`, `crates/dc-app/src/view/home.rs` and
  `crates/dc-app/src/view/headphones.rs`: each `tone_for(i)` becomes
  `device_tone(tone_family(s), i)`; `OFF_TONE` still wins while not live. Nothing else changes in
  these files here (Task 5 owns `nav.rs` and `home.rs` afterwards).
- Modify: `crates/dc-app/tests/shell.rs`: the superseding commit below (rule E4).
- Modify: `crates/dc-app/tests/tokens.rs`: the Galaxy tone tests below.
- Modify: `crates/dc-app/tests/rig/mod.rs` (Task 3 is its only writer): `mod galaxy; mod add;`
  and `Plan::of(id)` trying `rig::galaxy::plan_of(id) -> Option<Plan>` first, so a Galaxy id
  builds through the existing `Plan` and `Rig::build`. Create `tests/rig/galaxy.rs` (a `plan_of`
  that answers `None`; Task 16 owns it and writes only that file) and `tests/rig/add.rs` (empty;
  Task 12 owns it and puts `Rig::with_radio` there as an `impl Rig` block, which a child module
  may write against the parent's private fields).
- Modify: `crates/dc-app/src/widgets/mod.rs`: `pub mod` lines for `chips`, `status_line`, `tag`,
  `step_row`, `empty_state` and `passkey`, each created here as an empty module (Task 16 owns the
  first two, Task 12 the other four).
- Modify: `crates/dc-app/src/paint/svg.rs` and `crates/dc-app/assets/icons/`: the `bt`, `check`,
  `cross` and `dot` paths of mock :1123-1128 (`I2`). Each asset file is the mock text plus
  `xmlns`, so `icon_sources_appear_verbatim_in_mock` and `every_asset_file_is_used` keep passing.
- Modify: `crates/dc-app/tests/icons.rs`: the superseding commit below (rule E4) for
  `variants_are_the_mocks_27_icons_and_4_drawings`.
- Move (rule E4 does not apply: no assertion changes): `home_lists_the_device_and_says_nothing_of_a_mode`
  from `crates/dc-app/tests/galaxy.rs` to a new `crates/dc-app/tests/galaxy_home.rs`, unchanged,
  with any helper it uses copied. Afterwards Task 4 owns `tests/galaxy.rs` and Task 5 owns
  `tests/galaxy_home.rs`, so the two run side by side.
- Modify: `crates/dc-app/src/view/labels.rs` (`sub_title` for the new sub pages: "Noise Control",
  "Sound", "Ambient Sound", "Controls & Gestures", the More row titles at mock :1060-1063)
- Modify: `crates/dc-app/src/view/sub.rs` (`stale_since` arms)
- Modify: `crates/dc-app/src/screens/headphones.rs` (the exhaustive `SubPage` match at :363, the
  More-row icons: each Galaxy page gets a named arm with its own icon and title, no `_ =>`; the
  More rows never list a Galaxy page) and `crates/dc-app/src/screens/sub.rs` (the exhaustive
  `SubPage` match at :117: a named arm per Galaxy page that draws nothing, with a comment that the
  shell sends those routes to `galaxy_sub::show`, so the arm is never reached).
- Modify: `crates/dc-app/src/core.rs`:
  - `pub add: crate::add::AddFlow`.
  - `AddFlow::enter(self.manager.as_ref())` and `AddFlow::leave()` are called (in `go`) when the
    route enters or leaves `AddDevice`. `AppCore.manager` is `Option<DeviceManager>` (`core.rs:55`,
    `None` while booting): when boot finishes while the route is `AddDevice`, `AppCore` calls
    `enter` again with `Some`.
  - The `Intent::Add(i)` forward calls `self.add.apply(i, self.manager.as_ref())`.
  - `AddFlow::poll()` runs each frame.
- Modify: `crates/dc-app/src/lib.rs` (`mod add;`)
- Modify: `crates/dc-app/src/view/mod.rs` (`pub mod galaxy; pub mod add;`)
- Modify: `crates/dc-app/src/screens/mod.rs`, in addition to the above: `pub mod add_dialogs;`.
  `shell.rs` calls `add_dialogs::show(ctx, core, svgs, pal) -> Option<Intent>`
  (the signature of `confirm::show`) over the page on `Route::AddDevice`,
  in the same place `confirm::show` is called.
- Create:
  - `crates/dc-app/src/add.rs`: `AddFlow` and `AddIntent`, stub bodies. Task 12 owns them
    afterwards.
  - `crates/dc-app/src/screens/add.rs`: draws only the head, "Add a device" / "Put the device in
    pairing mode. Only devices you choose are paired." (mock :1154). Task 12 owns it afterwards.
  - `crates/dc-app/src/screens/add_dialogs.rs` (draws nothing) and `crates/dc-app/src/view/add.rs`
    (an empty module). Task 12 owns both afterwards.
  - `crates/dc-app/src/view/galaxy/mod.rs`: only `is_galaxy` (`s.galaxy.is_some()`) and
    `tone_family`; Task 16 owns the file afterwards and adds the view core.
  - `crates/dc-app/src/view/galaxy/{page,home,noise,ambient,sound,about,controls}.rs`: empty
    module stubs. Each is owned by the task named in its doc line.
  - `crates/dc-app/src/screens/galaxy.rs`: `pub fn owns(device) -> bool` answering `false`, and
    a `show` that calls `headphones::show` (unreachable until `owns` is true). Task 4 owns it
    afterwards.
  - `crates/dc-app/src/screens/galaxy_sub/mod.rs`: the dispatch to `noise`, `ambient`, `sound`,
    `about` and `controls`. Task 16 adds the frame helpers.
  - `crates/dc-app/src/screens/galaxy_sub/{noise,ambient,sound,about,controls}.rs`: stubs that
    draw the `settings_notice` banner, so a sub page that Task 4's More rows reach
    before its own task lands says what the interim pages say.
- Test: `crates/dc-app/tests/tokens.rs`, `crates/dc-app/tests/shell.rs`, `crates/dc-app/tests/icons.rs`
  and a new `crates/dc-app/tests/galaxy_shell.rs` (it copies the `galaxy()` rig helper from
  `tests/galaxy.rs:34`)

**Interfaces:**
- Produces (dc-transport): the types, constants and `Transport` defaults of Task 9's interface
  block, as definitions. Tasks 9, 10, 11 and 17 consume them.
- Produces (`view/galaxy/mod.rs`): `pub fn is_galaxy(s: &DeviceSnapshot) -> bool` and
  `pub fn tone_family(s: &DeviceSnapshot) -> ToneFamily`.
- Produces (`add.rs`, signatures with stub bodies; Task 12 fills the bodies):
  - `pub enum AddIntent { Pick(DeviceId), ConfirmPair, CancelConfirm, CancelPairing, BackToList,
    TryAgain, AddAnother, ShowAll, AudioOnly, Open(DeviceId), Answer(AddAnswer), Code(String) }` and
    `pub enum AddAnswer { Yes, No }`, app-local so this task needs no pairing type; Task 12 maps
    it to `dc_api::Answer`.
  - `pub struct AddFlow`, with `pub fn enter(&mut self, m: Option<&DeviceManager>)`,
    `pub fn leave(&mut self)`, `pub fn poll(&mut self)` and
    `pub fn apply(&mut self, i: AddIntent, m: Option<&DeviceManager>) -> Option<Route>`.
    `DeviceManager` is not `Clone` (`manager.rs:362`), so the flow never keeps one. With `None`
    the flow waits (boot not finished) and calls nothing.
- Produces the hooks named in Files: `screens::galaxy::owns`, the `galaxy_sub` dispatch, the
  empty widget and rig modules, the four icons.

- [ ] **Step 1: Failing test** in `crates/dc-transport/tests/radio_types.rs`:
  `debug_redacts_names_and_addresses`: `format!("{:?}", nearby)` contains neither the name nor the
  address, and `format!("{:?}", Prompt::ConfirmNumber{passkey: 482915})` has no "482915" (D7).
  `debug_redacts_codes_in_answers_and_events`: `format!("{:?}", Answer::Code("1234".into()))` has
  no "1234", and `format!("{:?}", PairEvent::Prompt(Prompt::ShowCode{code: "519047".into(),
  entered: Some(2)}))` has no "519047".
  `default_transport_reports_not_on_this_platform`: `RecordedTransport::scan()` yields
  `Adapter(NotOnThisPlatform)`, and `pair()` gives `Err(NotOnThisPlatform)`.
- [ ] **Step 2: Failing tests** in `tests/tokens.rs` (ruling 14; derived-doc mock :516 at
  `ad7aa27`):
  - `galaxy_takes_its_family_tone_at_any_position`: `device_tone(Galaxy, i) == GALAXY_TONE` for
    `i` in 0..200.
  - `positional_tones_are_unchanged`: `device_tone(Positional, i) == tone_for(i)` for 0..200, and
    the existing `tone_order` test is untouched.
- [ ] **Step 3: Failing tests** in `tests/galaxy_shell.rs`:
  - `shell_routes_galaxy_pages`: clicking the Galaxy sidebar row gives `Route::Device(id)`, which
    still shows the interim `settings_notice` (`owns` is false). `Route::Sub(id, GalaxySound)`
    shows the title capsule "Sound" and the same notice.
  - `add_device_button_opens_add_page`: it gives `Route::AddDevice`, the button is active, and
    the head reads "Add a device".
  - `galaxy_sub_page_on_a_sony_device_redirects`: `Route::Sub(xm4, GalaxySound)` shows the XM4
    device page. (The other direction needs `owns` true and is Task 4's test.)
  - The PR #26 tests in `tests/galaxy.rs` still pass unchanged.
- [ ] **Step 4: Run** `cargo nextest run -p dc-transport radio_types` and
  `cargo nextest run -p dc-app tokens galaxy_shell`. Expected: FAIL.
- [ ] **Step 5: Implement** the types, stubs, hooks, routes, tones and icons. Run the Step 4
  commands: PASS.
- [ ] **Step 6: Commit** `shared scaffolding: radio types, Galaxy routes, tones, hooks, icons and stubs`.
- [ ] **Step 7: Superseding commit (rule E4)** in `tests/shell.rs`.
  `search_and_add_device_are_drawn_and_inactive` becomes two tests:
  `search_is_drawn_and_inactive` (unchanged assertions for Search) and
  `add_device_is_active_and_opens_the_add_page` (drawn, takes a click, gets the `.add-btn.active`
  look on `Route::AddDevice`). The message says: "supersede the inactive Add device (G12): the
  approved mock opens the Add page, mock :138, :438, commit ad7aa27".
- [ ] **Step 8: Superseding commit (rule E4)** in `tests/icons.rs`.
  `variants_are_the_mocks_27_icons_and_4_drawings` becomes
  `variants_are_the_mocks_31_icons_and_4_drawings` (27 plus `bt`, `check`, `cross`, `dot`). The
  message says: "supersede the icon count: the approved mock adds the Add-flow icons, mock
  :1123-1128 (`I2`), commit ad7aa27".
- [ ] **Step 9: Run** `cargo nextest run -p dc-transport`, `cargo nextest run -p dc-app` (every
  PR #26 test, the moved Home test included, passes unchanged) and `--features snapshots` (no
  existing snapshot moves); `cargo check -p dc-api -j 4` and `cargo check -p dc-cli -j 4`.
  Expected: PASS.


### Task 16: dc-app Galaxy view core, widgets, rig and fixtures

Runs after Tasks 2 and 3. Tasks 4–8 start when it lands.

**Files:**
- Modify (owns, after Task 3's stub): `crates/dc-app/src/view/galaxy/mod.rs`: the shared view
  core, below.
- Modify (owns, after Task 3's stubs): `crates/dc-app/src/screens/galaxy_sub/mod.rs`
  (the frame: banner, group helper `grp`, write line under a group, footnote; for a `gs` state,
  every sub page draws the device page's About group, mock :1076); `crates/dc-app/tests/rig/galaxy.rs`.
- Modify: `crates/dc-app/src/widgets/seg.rs` (a `galaxy` style flag: disabled segments at 0.4
  opacity, mock :372; a pending segment gets a 2 px dashed tone outline, mock :371, and stays at
  full opacity while disabled, mock :373; a `wrap` flag, mock :381)
- Modify: `crates/dc-app/src/widgets/modes.rs` (the same `galaxy` flag: while a Galaxy write
  waits, every mode button is disabled and the pending one keeps full opacity, mock :373, :677;
  XM4 drawing unchanged)
- Fill (owns, after Task 3's empty modules) and create:
  - `crates/dc-app/src/widgets/chips.rs`: toggle chips (mock :375-380): 28 px tall, radius 999,
    1 px `line` border. When pressed: a 22 % tone fill, a tone border and a leading "✓" at 11 px.
    A pending chip has a dashed outline offset 1. Disabled is 0.4.
  - `crates/dc-app/src/widgets/status_line.rs`: mock :385-386. Padding 10/20/0, 12 px, `text-2`,
    `red` when it is an error, an optional 14 px spinner and an optional "Try again" small button.
  - `crates/dc-app/tests/fixtures/gen_galaxy.py` and its `galaxy_mock_*_derived.txt` outputs.
  - `crates/dc-app/tests/galaxy_states.rs`.
- Test: `crates/dc-app/tests/galaxy_view.rs` (the view core) and `crates/dc-app/tests/galaxy_states.rs`

**Interfaces:**
- Consumes (Task 2): `Brand::Samsung`, `brand_label`; from PR #26: `SettingsSupport`,
  readings `NotReadYet` on a fresh link.
- Produces (`view/galaxy/mod.rs`, all pure, no egui):
  - `is_galaxy` and `tone_family` already exist (Task 3); this task adds the rest of the module.
  - `pub enum GalaxyStatus { Ready, Unported, Busy, Connecting, Unread }` and
    `pub fn status(s: &DeviceSnapshot) -> Option<GalaxyStatus>`. `None` means the device is not
    Galaxy. The rules, from the `gs` logic at mock :976-986, in this order:
    - `Unported`: `s.settings == SettingsSupport::NotSupported` (ruling 10).
    - `Busy`: any reading is `Error(ControlChannelBusy)`. `LinkState` has no busy variant
      (`crates/dc-core/src/link.rs`: `Connecting`, `Connected`, `Reconnecting`, `Lost`,
      `NotConnected`).
    - `Connecting`: `link == LinkState::Connecting` and no reading is a `Value`, or
      `first_read_pending(s)`: `link == LinkState::Connected { .. }` and no reading is a `Value`
      (ruling 15).
    - `Unread`: `link == LinkState::NotConnected { last_seen: None }` and no reading is a
      `Value`.
    - Otherwise `Ready`.
  - `pub struct StatusCopy { pub part_note, pub fresh_text, pub fresh_short, pub nav_note:
    &'static str }` and `pub fn status_copy(s: &DeviceSnapshot, st: GalaxyStatus) ->
    Option<StatusCopy>`. The four rows are copied from mock :980-983; `Ready` has none. For
    `Unported` the `fresh_text` and `fresh_short` of mock :980 apply only while the link is
    `Connected`; otherwise they are `None` and the screen draws the normal link line (ruling 15),
    so the fields are `Option<&'static str>`.
  - `pub enum Field { Mode, Anc, Amb, Eq, Detect, Tmo, OneBud, Lock, Dtap, Sidetone, Bal, Touch,
    Cycle, Custom }`.
    - `pub fn field_name(Field) -> &'static str` follows the GN table (mock :943-945).
    - `pub fn field_of(&GalaxySetting) -> Field` is exhaustive.
  - `pub fn value_label(&GalaxySetting) -> String` follows `gval` (mock :948-961), e.g.
    `AncLevel(1)` gives "level 1", `StereoBalance(16)` "16 of 32" and `TouchAndHold` "left noise
    control, right noise control". `Unknown(n)` gives "unrecognised value (n)".
  - `pub fn shown_setting(g: &GalaxyReadings, f: Field) -> Option<GalaxySetting>` returns the
    `shown()` value of that reading, as a setting.
  - `pub enum Cell<T> { Value(T), Unrecognised(u8), OutOfRange(u32), Missing(&'static str) }`
    (`ReadError::InvalidValue.raw` is `u32`, `dc-core/src/reading.rs:73`), with
    `pub fn cell<T: Clone>(r: &Reading<WriteState<T>>) -> Cell<T>`,
    `pub fn cell_enum<T: Clone>(r: &Reading<WriteState<T>>, unknown: impl Fn(&T) -> Option<u8>) ->
    Cell<T>` and `pub fn wear_cell(r: &Reading<WearState>) -> Cell<WearState>`.
    - `Missing` carries "Not reported by this firmware" for `Unsupported{"not reported by this
      firmware"}` and "The earbuds did not answer" for `Error(NoReply)` (mock :1005-1011).
    - Other errors get the device page's own reasons (`not read yet`, and so on).
    - `Unrecognised` is built by each enum's `Unknown(n)`, via `cell_enum`. `OutOfRange` comes
      from `Error(InvalidValue{raw})`.
  - `pub fn unrecognised(n: u8) -> String` gives "Unrecognised value (n)", and
    `pub fn out_of_range(n: u32) -> String` gives "Out of range (n)" (mock :938).
  - `pub enum WriteLine { None, Waiting(String), NotConfirmed { text: String }, Refused(String) }`
    and `pub fn write_line(s, g, refusal: Option<&ApiError>, fields: &[Field]) -> WriteLine`:
    - `Waiting`: "Waiting for <name> to confirm <field>…" (ruling 5).
    - `NotConfirmed`: "<name> did not confirm <field>. Still <value_label(shown)>." The "Try
      again" button is drawn by the screen.
    - `Refused`: the `ApiError`'s `Display` text for a write the manager refused (ruling 19).
    - `Field::Mode` returns `None`, because the mode uses the existing mode status (mock :1022).
  - `pub const CYCLE_REFUSED: &str = "Each earbud needs at least one mode. Device Center did not
    send this change."` (mock :1266) and `pub fn cycle_toggle(shown: NoiseCycle, side: Side, mode:
    CycleMode) -> Result<NoiseCycle, &'static str>`: the client-side check; an empty side gives
    `Err(CYCLE_REFUSED)` and nothing is sent (ruling 19).
  - `pub fn can_change(s, r, writes) -> bool` is `view::device::can_write` and no write is
    pending on the device. While any write waits, **every** control on every Galaxy page is
    disabled: segments, presets, chips, switches, sliders and the mode buttons (spec §4.1 at
    `ad7aa27`; mock :1012, :1032, :1236). The pending control keeps full opacity (mock :373).
- Produces (rig): `GalaxyPlan { fixture, opts, steps, theme }`, the same shape as `Plan`, with
  `Rig::state(id)` accepting Galaxy ids. `all_galaxy_state_ids() -> Vec<String>` lists exactly
  the checklist's `galaxy-*` ids. How a variant is built:
  - data variants (`one-case` … `nofw`, `idle`, `unported`, `ambient`, `off`) load their fixture;
  - `first-read` loads `base` cut before the first `in 61` frame, on a connected link;
  - `unported-off` loads `unported` and drops the link;
  - `<field>-pending` (`mode`, `anc`, `amb`, `detect`, `custom`, `eq`, `bal`, `touch`, `cycle`,
    `lock`) makes that page's write against the never-answering ack, holding it;
  - `<field>-failed` does the same and advances the clock 5 s;
  - `cycle-refused` unticks the last mode on the right (a click that sends nothing; Task 8 adds
    this step and its test, since Task 8 draws the control);
  - `stale` loads `base` and drops the link at 14:29; `reconnecting` drops it and holds the retry;
  - `forget` clicks "Forget This Device…";
  - `busy`, `connecting`, `unread` set the matching link state on an empty fixture;
  - `galaxy-home.*` ids are the same data on the Home route.

- [ ] **Step 1: Write the fixture generator** `gen_galaxy.py`, modelled on `gen.py`.
  - Source: `crates/dc-app/tests/fixtures/galaxy_buds_pro_init_derived.txt`.
  - Frames: SPP framing from upstream `galaxyBudsSocket.js` :142-232 and :507-690, commit c7d169b
    (start `fd`, length, id, payload, CRC16, end `dd`). Never use our encoder. Check the
    unmodified source's round trip first.
  - Values come from mock :515-522: L64 R61 Case82, noise reduction, anc 1, amb 2, eq Dynamic,
    detect off, timeout 10 s, one earbud on, lock off, double tap on, sidetone off, balance 16,
    touch noise control on both sides, cycle per side {ambient, anc}, custom {off, 2, 2, 2},
    firmware `R190XXU0AWA1`, name "Galaxy Buds Pro".
  - One fixture per data variant: `base`, `one_case`, `both_closed`, `bud_off`, `case_nr`,
    `low_bud` (L12), `firmware` (an older revision so one earbud, custom and sidetone are
    `NotInRevision`), `noreply` (no `in 61`; battery, wear, firmware, noise control, ambient
    level, touch lock and touch and hold arrive by push), `noreply2` (no `in 61`, and only the
    battery and wear push, so mode, touch lock and touch and hold also read `NoReply`; spec §4.1
    at `ad7aa27`), `unrec` (mode 7, eq 9, timeout 20, touch left 9,
    wear right 5), `invalid` (anc 4, balance 40), `nofw` (no `in 68`), `idle` (right wear
    `Idle`), `unported` (Buds2 colour
    id), `ambient`, `off`, and the write variants (a `0x42` ack that never answers, and one that
    answers with a different value).
  - `--check` mode fails on any byte difference. Each file carries `# provenance: derived-upstream`
    and its upstream line.
- [ ] **Step 2: Failing tests** in `tests/galaxy_view.rs`:
  - `status_of_each_link_case`: Busy, Connecting, Unread, Unported and Ready from the matching
    fixtures.
  - `connected_with_nothing_read_is_connecting` (ruling 15): the `first-read` fixture gives
    `Connecting`, and its copy is "Connecting…".
  - `unported_off_link_uses_the_link_line` (ruling 15): `unported-off` gives `Unported` with
    `fresh_text == None`, part note "not ported yet" and nav note "Not supported yet"; connected
    gives "Connected · controls not ported yet".
  - `cycle_toggle_refuses_an_empty_side`: unticking the last mode on the right gives
    `Err(CYCLE_REFUSED)`.
  - `refused_write_shows_the_api_sentence`: `ApiError::ControlChannelBusy` gives
    `Refused(ApiError::ControlChannelBusy.to_string())`, with no Try again.
  - `status_copy_matches_mock`: assert the four rows of mock :980-983 exactly, for example
    `Busy` gives ("not read", "Connected for audio · control channel in use", "Controls in use
    elsewhere", "Control channel in use").
  - `field_names_match_mock`: every `Field` against the GN table, mock :943-945.
  - `value_labels_match_gval`:
    - `TouchAndHold{left: OtherLeft, right: OtherRight}` gives "left other (left action), right
      other (right action)".
    - `NoiseCycle{left: {amb, anc}, right: {off}}` gives "left Ambient Sound, Noise Cancelling;
      right Off".
    - `AmbientCustom{enabled: true, left: 2, right: 3, tone: 1}` gives "on, left 2, right 3,
      tone 1".
    - `ConversationTimeout::Seconds10` gives "10 seconds".
    - `GalaxyEq::BassBoost` gives "Bass boost".
  - `every_control_locked_while_a_write_waits`: with a balance write pending, `can_change` is
    false for every `Field`, the mode included.
  - `cells_name_their_reason`: `NoReply` gives `Missing("The earbuds did not answer")`;
    `InvalidValue{raw: 40}` gives `OutOfRange(40)`; `GalaxyEq::Unknown(9)` gives
    `Unrecognised(9)`.
  - `still_comes_from_the_current_value`: a `NotConfirmed{requested: 20, last_confirmed: 16}`
    balance reads "… did not confirm stereo balance. Still 16 of 32.". Then a report of 18 turns
    it `Confirmed(18)`, and the line is `None` (spec §4.1).
  - `empty_cycle_side_is_refused_with_mock_text`.
- [ ] **Step 3: Failing test** in `tests/galaxy_states.rs` (ruling 14):
  - `galaxy_row_is_pink_in_the_sidebar`: the Buds Pro at sidebar
    position 1 draws its dot in `#ec6aa5`, and the XM4 at position 0 keeps `TONES[0]`.
- [ ] **Step 3b: Failing tests** in `tests/galaxy_states.rs`:
  - `the_rig_knows_exactly_the_galaxy_checklists_states` (the checklist's `galaxy-` rows ==
    `all_galaxy_state_ids()`).
  - `every_galaxy_state_builds_before_ui`: `Rig::state_before_ui(id)` for each id builds without
    a panic (the M2 convention, `rig/mod.rs:450-455`): the clicks that make `-pending`, `-failed`
    and `forget` variants need controls Tasks 4–8 draw. Each page task asserts `Rig::state(id)` for
    its own ids.
  - `galaxy_fixtures_match_the_generator` (runs `python3 gen_galaxy.py --check`; skipped with a
    printed reason when `python3` is absent, as the XM4 fixture test does).
- [ ] **Step 4: Run** `cargo nextest run -p dc-app galaxy_view galaxy_states`. Expected: FAIL.
- [ ] **Step 5: Implement** the view core, widgets, the `galaxy_sub` frame and the rig. The `galaxy` flag of `seg.rs`
  must leave every existing `seg` drawing unchanged: the M2 snapshots must not move.
- [ ] **Step 6: Run** the same command plus `cargo nextest run -p dc-app --features snapshots`.
  Expected: PASS, and no existing snapshot changes.
- [ ] **Step 7: Commit** `dc-app: Galaxy view core, chips and status line, rig and fixtures`.

### Task 4: Galaxy device page

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/page.rs` and `crates/dc-app/src/screens/galaxy.rs`
  (`owns(device)` becomes `is_galaxy(device)`)
- Modify: `crates/dc-app/tests/galaxy.rs` (superseding commit, below)
- Not touched: `view/device.rs`, `view/home.rs`, `screens/headphones.rs`, `screens/sub.rs`.
  `settings_in_app`, `settings_notice` and `NOT_IN_APP_YET` stay: the Sony v2 pages still draw
  the `CliOnly` notice, and `tests/sony_v2.rs` is unchanged. `NOT_SUPPORTED_YET` stays too; once
  `owns` is true, no page reaches it (only Galaxy models are `NotSupported`), which Step 6
  records in G49.
- Test: `crates/dc-app/tests/galaxy_device.rs`

**Interfaces:**
- Consumes (Task 16): `status`, `status_copy`, `cell`, `write_line`, `can_change`, `widgets::seg`
  (galaxy), `status_line`.
- Produces: `pub fn page(s: &DeviceSnapshot, writes: &Writes, now: Now) -> GalaxyPage` in
  `view/galaxy/page.rs`, with:
  - wear rows;
  - mode;
  - an `anc` segment shown only while `NoiseReduction`, an `amb` slider shown only while
    `Ambient`;
  - five More rows with their sub lines, mock :1059-1065.

- [ ] **Step 1: Failing tests:**
  - `wear_rows_use_mock_words`: the default reads "In ear" twice. `one-case` gives right "In the
    case"; `both-closed` "In the closed case" on both; `bud-off` right "Not connected"; `unrec`
    right "Unrecognised value (5)" (mock :942).
  - `stale_wear_says_as_of`: `stale` gives "In ear · as of 14:29" (mock :1045-1046).
  - `idle_wear_reads_out_of_the_case`: `idle` gives right "Out of the case, not worn" (mock :942).
  - `first_read_draws_connecting`: `first-read` gives the "Connecting…" banner and capsule, and no
    "—" rows (ruling 15).
  - `unported_off_link_keeps_the_banner`: `unported-off` shows "Galaxy Buds2 support is not ported
    yet." and the link line "Not connected · …", never "Connected · controls not ported yet".
  - `adaptive_on_a_pro_is_the_unknown_mode_note`: an `Adaptive` reading gives "Noise control:
    Adaptive, which Galaxy Buds Pro does not offer. Device Center does not know this mode." with no
    segment on.
  - `sony_sub_page_on_a_galaxy_device_redirects` (I15): `Route::Sub(galaxy, Sound)`, `Controls`
    and `Battery` show the Galaxy device page.
  - `no_charging_bolt_for_the_pro` (spec §4.1 battery row).
  - `anc_segment_only_with_noise_cancelling`: the default shows "Level 0", "Level 1" with Level 1
    on. `ambient` shows "Ambient level" with "2 of 3", and no level segment.
  - `invalid_anc_is_out_of_range_and_no_option_on`: "Out of range (4)", with neither level on.
  - `unknown_mode_note`: `unrec` gives the mode status "Noise control: unrecognised value (7).
    Device Center does not know this mode." with no segment on (mock :974, :685).
  - `more_rows_sub_lines` (default, mock :1060-1064):
    - "Voice detection: off · One earbud: on";
    - "Equalizer: Dynamic · Balance 16 of 32";
    - "Custom: off · Sidetone: off";
    - "Touch and hold: noise control · Touch lock: off";
    - "Firmware R190XXU0AWA1".
  - `firmware_variant_more_rows_say_not_reported`: "One earbud: not reported", "Custom: not
    reported", "Sidetone: not reported".
  - `gs_states_show_banner_about_forget_only`: for `busy`, `unread`, `connecting` and `unported`,
    the banner text equals mock :998-1001, About shows firmware "—" with the sub line of mock
    :1042, and there is no Listening mode group. No Connect, Reconnect or Stop button is drawn
    (G6, ruling 13).
  - `amb_pending_slider_disabled_and_line`: after dragging the ambient slider to 3 with the ack
    held, the slider is disabled and the line reads "Waiting for Galaxy Buds Pro to confirm
    ambient level…".
  - `anc_failed_still_current`: after 5 s with no confirming report, the line reads "Galaxy Buds
    Pro did not confirm noise cancelling level. Still level 1." with Try again. Clicking Try
    again sends one write.
  - `noreply2_mode_note_and_rows`: the mode status reads "Noise control: the earbuds did not
    answer", every mode button is disabled and none is on (mock :975, :681). The More rows read
    "Touch and hold: —" and "Touch lock: no answer" (mock :1038, :1053). Voice detection and one
    earbud read "no answer".
  - `every_control_disabled_while_a_write_waits`: with a noise control write held, the level
    segment, the ambient slider and the other mode buttons are disabled. The pending button keeps
    full opacity.
  - `controls_disabled_while_not_live` (stale: every segment disabled; footnote "Every setting
    shows what the earbuds last confirmed. Changes are off while not connected.").
  - `galaxy_values_after_shutdown_are_old` (Review Focus 1): after the manager shuts down, every
    wear row carries the suffix of mock :1045 for the link it now shows ("· as of HH:MM" for lost
    or reconnecting, "· last known" for not connected), never a bare live value, and no control is
    enabled.
  - `amb_failed_still_current`: after 5 s with no confirming report, the line reads "Galaxy Buds
    Pro did not confirm ambient level. Still 2." with Try again (mock :1024, gval :952).
  - `nofw_about_dash`: `nofw` gives About firmware "—" with the sub line of mock :1042.
  - `forget_opens_the_confirm_dialog`: clicking Forget opens the dialog naming Galaxy Buds Pro
    (mock :891-894); nothing is sent until it is confirmed.
  - Snapshot `galaxy_device_states` over every `galaxy-device.*` id.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app galaxy_device`. Expected: FAIL.
- [ ] **Step 3: Implement** `page()` and `screens::galaxy::show`. The mode segment reuses the
  XM4's `widgets::modes` with labels Noise Cancelling, Ambient Sound and Off. The Pro has no
  Adaptive (spec §4.1); an `Adaptive` reading on a Pro gets the note in
  `adaptive_on_a_pro_is_the_unknown_mode_note` (our copy, the mock has no such reading).
- [ ] **Step 4: Run** it again, plus the snapshots. Expected: PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Buds Pro device page`.
- [ ] **Step 6: Superseding commit (rule E4).** The flip of `owns` is in this commit, with the
  tests it supersedes. In `tests/galaxy.rs`:
  - `the_device_page_says_settings_are_not_in_the_app_yet` becomes
    `galaxy_page_replaces_the_interim_notice`: the Buds Pro page shows "Listening mode", no
    `NOT_IN_APP_YET`, and none of `SONY_ONLY` except "Listening mode".
  - `a_sub_page_of_it_says_the_same_and_draws_no_controls` becomes
    `sony_sub_pages_of_a_galaxy_device_open_its_page`: `Sound`, `Controls` and `Battery` show the
    Galaxy device page; `About` shows the "About" capsule and no `SONY_ONLY` text, which holds
    whether or not Task 7 has landed (Task 7 asserts its own page).
  - `a_galaxy_model_without_a_session_does_not_point_at_the_cli` becomes
    `unported_galaxy_shows_the_mock_banner`: the Buds Live shows "<model> support is not ported
    yet." with its `GALAXY_MODELS` name (mock :1001, model substituted), no "`dc` CLI" and no
    `NOT_SUPPORTED_YET`.
  - `a_sub_page_of_a_galaxy_model_without_a_session_says_the_same` becomes
    `unported_galaxy_sub_pages_open_its_page`.
  - `the_rig_sees_what_a_sony_page_draws` stays. `home_lists_the_device_and_says_nothing_of_a_mode`
    stays for Task 5.

  G49 gets the line "Buds Pro page and unported banner: Task 4; `NOT_SUPPORTED_YET` is no longer
  drawn". The message says: "supersede the interim Galaxy page notices (G49): the approved mock
  draws the page and the unported banner, mock :1001, :1040-1067, commit ad7aa27".

### Task 5: Galaxy on Home and in the sidebar

Runs after Task 16, side by side with Task 4: its tests live in `tests/galaxy_home.rs`.

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/home.rs`, `crates/dc-app/src/view/home.rs`
  (Galaxy alert rows, the failed row's sub line, counts, and `mode_line`: a Galaxy device is
  answered by `galaxy::home::mode_line` **before** the `settings_in_app` check, so a Sony v2
  card keeps today's empty line) and `crates/dc-app/src/view/nav.rs` (Galaxy nav note)
- Modify (owns, after Task 3 moved the interim Home test there): `crates/dc-app/tests/galaxy_home.rs`,
  with the superseding commit below and the new tests

**Interfaces:**
- Produces: `pub fn mode_line(s: &DeviceSnapshot) -> String` in `view/galaxy/home.rs`: the nav
  note when there is one, else the mode label (mock :656 for the card, :846 for the sidebar).
- Produces: `pub fn alerts(s: &DeviceSnapshot) -> Vec<Alert>`, using the `Alert` type
  `view::home` already has (`home.rs:87`). The rules, from mock :988-996:
  - `Busy` gives "<name> is in use by another app" / "Device Center keeps trying".
  - Stale or reconnecting gives "<name> lost connection at 14:29" with "Values are from before
    then." or "Values are from before then. Reconnecting automatically.".
  - The first bud with a live value of 15 % or less gives "<name> <left|right> earbud battery is
    low (n%)" / "Reported by the earbuds".
  - A case that is not reported is never an alert (spec §3).

- [ ] **Step 1: Failing tests:**
  - `low_bud_alert_at_12`: `low-bud` gives "Galaxy Buds Pro left earbud battery is low (12%)" and
    the sidebar badge count rises by one (mock :863).
  - `case_not_reported_is_no_alert`.
  - `busy_alert_and_nav_note`: the nav row reads "Control channel in use" (mock :981).
  - `failed_row_reads_setting_still_value`: a not-confirmed equalizer write gives "Galaxy Buds Pro
    did not confirm a change" / "equalizer: still Dynamic" (mock :662).
  - `unrec_nav_note_says_unrecognised_mode` (mock :974).
  - `noreply2_nav_note`: "Noise control: no answer" (mock :975).
  - `xm4_alerts_unchanged`: the existing `home.rs` expectations still pass untouched.
  - `card_mode_line`: the default card reads "Noise Cancelling"; `busy` "Control channel in use";
    `unrec` "Unrecognised mode"; `unported` "Not supported yet"; `connecting` "Connecting…";
    `unread` "Not read yet" (mock :656, :974-983). The sidebar row reads the same (mock :846).
  - `sony_v2_card_line_unchanged`: the XM5 fixture's card mode line is still empty.
  - Snapshot `galaxy_home_states` over `galaxy-home.*`.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app galaxy_home home`. Expected: the new ones
  FAIL and the old ones PASS.
- [ ] **Step 3: Implement.** Battery cells on the card use the part note from `status_copy`
  ("not read", "not ported yet") when there is no value (spec §3, `batteries()` row).
- [ ] **Step 4: Run** it again. Expected: PASS. **Step 5: Commit** `dc-app: Galaxy on Home and in the sidebar`.
- [ ] **Step 6: Superseding commit (rule E4)** in `tests/galaxy_home.rs`.
  `home_lists_the_device_and_says_nothing_of_a_mode` becomes `home_card_says_the_galaxy_mode`: the device is listed, no "not available on", and the
  card reads the mode label of the fixture's noise control reading. The message says:
  "supersede the empty Galaxy card line (G49): the approved mock draws the mode, mock :656,
  commit ad7aa27".

### Task 6: Noise Control and Ambient Sound sub pages

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/{noise,ambient}.rs` and
  `crates/dc-app/src/screens/galaxy_sub/{noise,ambient}.rs`
- Test: `crates/dc-app/tests/galaxy_noise_ambient.rs`

**Interfaces:**
- Produces:
  - `noise::page(s, writes) -> NoisePage`: Voice detection switch, timeout segment "5 s / 10 s /
    15 s", Noise control with one earbud.
  - `ambient::page(s, writes) -> AmbientPage`: Custom switch plus three sliders 0–4, Sidetone.
  - Every write is `Intent::Write(Setting::Galaxy(..))`.
  - Custom ambient sound is always written as one `AmbientCustom` set, built from the shown value
    with the one change.

- [ ] **Step 1: Failing tests:**
  - `noise_groups_and_footnote`: the groups are "Voice detection" and "Earbuds", and the footnote
    is "Each setting shows what the earbuds last confirmed. A change shows as pending until they
    confirm it." (mock :1078-1081).
  - `tmo_unrecognised_line`: `unrec` gives "Wait: Unrecognised value (20). Pick a value to set
    it.", no segment on, and the segment stays enabled.
  - `noreply_rows_dash_with_reason`: "The earbuds did not answer" and "—" for voice detection,
    wait and one earbud.
  - `firmware_one_earbud_not_reported`.
  - `detect_pending_line`.
  - `noise_stale_says_as_of_and_disabled`: `stale` gives "as of 14:29" values and every control
    disabled.
  - `tmo_failed_still_10_seconds`: "… did not confirm voice detection wait. Still 10 seconds.".
  - `custom_written_as_one_set`: moving "Right volume" to 3 sends
    `AmbientCustom{enabled: false, left: 2, right: 3, tone: 2}`. The footnote is "Custom ambient
    sound is written as one set: the switch, both volumes and the tone." (mock :1084-1087).
  - `firmware_hides_custom_sliders`: only the switch row is drawn, reading "Not reported by this
    firmware".
  - `sidetone_failed_line`.
  - `custom_failed_still_the_set`: "Galaxy Buds Pro did not confirm custom ambient sound. Still
    off, left 2, right 2, tone 2." with Try again, and the sliders show that set (mock :1024, :958).
  - Snapshot `galaxy_noise_ambient_states` over `galaxy-noise.*` and `galaxy-ambient.*`.
- [ ] **Step 2: Run** FAIL. **Step 3: Implement.** **Step 4: Run** PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Noise Control and Ambient Sound`.

### Task 7: Sound and About sub pages

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/{sound,about}.rs` and
  `crates/dc-app/src/screens/galaxy_sub/{sound,about}.rs`
- Test: `crates/dc-app/tests/galaxy_sound_about.rs`

**Interfaces:**
- Produces:
  - `sound::page`: six presets in one `modes` row (`--n:6`, 38 px tall, 12.5 px labels, mock
    :382-383) and the Balance slider 0–32.
  - `about::page`: Model and Firmware, with the footnote "Firmware updates are done in the maker's
    app for now."

- [ ] **Step 1: Failing tests:**
  - `six_presets_in_mock_order`: "Off (flat)", "Bass boost", "Soft", "Dynamic", "Clear", "Treble
    boost". Dynamic is on. The footnote reads "Galaxy Buds Pro has presets only. There are no band
    sliders." (mock :932, :1082).
  - `eq_unrecognised_no_preset_on`: "Equalizer: unrecognised value (9). No preset is selected.".
  - `eq_noreply_disables_presets`: "The earbuds did not answer. Equalizer: —".
  - `balance_out_of_range_is_a_dash_and_no_slider`: the row "Left to right" reads "Out of range
    (40)" and "—", and no slider is drawn (spec §4.1 at `ad7aa27`; mock :1083).
  - `balance_shows_n_of_32_no_centre`.
  - `eq_pending_dashed_outline` (a drawn-state assertion through `testing`).
  - `bal_failed_still`.
  - `bal_pending_slider_disabled`: with the ack held, the slider is disabled and the line reads
    "Waiting for Galaxy Buds Pro to confirm stereo balance…" (mock :1023, GN :944).
  - `eq_failed_still_dynamic`: "Galaxy Buds Pro did not confirm equalizer. Still Dynamic." with Try
    again.
  - `sound_stale_presets_disabled`: `stale` disables every preset and the slider.
  - `about_firmware_not_reported_yet`: `nofw` gives "—" with "Not reported yet. The earbuds send
    it a moment after connecting." (mock :1091).
  - `about_in_gs_state_is_device_about`: `busy` shows the device page's About group.
  - Snapshot over `galaxy-sound.*` and `galaxy-about.*`.
- [ ] **Step 2: Run** FAIL. **Step 3: Implement.** **Step 4: Run** PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Sound and About`.

### Task 8: Controls & Gestures sub page

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/controls.rs` and
  `crates/dc-app/src/screens/galaxy_sub/controls.rs`
- Test: `crates/dc-app/tests/galaxy_controls.rs`

**Interfaces:**
- Produces `controls::page(s, writes) -> ControlsPage`:
  - Touch panel: two switches.
  - Touch and hold: one wrap segment per side, five options each. Left offers "Assistant",
    "Noise control", "Volume", "Spotify", "Other (left action)"; right offers the same, ending
    "Other (right action)" (mock :933, :1074).
  - Noise control cycle: chips per side (Off, Ambient Sound, Noise Cancelling).
- Writes:
  - `TouchAndHold{left: Some(a), right: None}` for a left click (and the mirror for the right).
  - `NoiseCycle` with both sides, built from the shown value with the one toggle.

- [ ] **Step 1: Failing tests:**
  - `touch_options_per_side`.
  - `left_click_sends_only_left`: clicking "Volume" on the left sends
    `TouchAndHold{left: Some(Volume), right: None}`.
  - `cross_reported_other_uses_the_other_label`: left reports `OtherRight`. The left row shows
    "Other (right action)" as its value line, and none of the five left options is on (spec §4.1).
  - `touch_unrecognised_line`: "Left earbud: unrecognised value (9). No option is selected."
    (mock :1075).
  - `cycle_chips_pressed_with_check`.
  - `cycle_toggle_sends_both_sides`.
  - `cycle_refused_text_and_nothing_sent`: untick the last mode on the right. The page reads "Each
    earbud needs at least one mode. Device Center did not send this change.", and no bytes are
    sent: the fixture's `out` frame count is unchanged.
  - `cycle_pending_chip_dashed`.
  - `cycle_noreply_row`: "Modes in the cycle" / "The earbuds did not answer" / "—".
  - `noreply2_touch_rows`: each side reads "— · The earbuds did not answer" with no segment, and
    the lock switch row reads "The earbuds did not answer" / "—" (mock :1075, :1005-1011).
  - `every_control_disabled_while_a_write_waits`: with a touch write held, both touch segments,
    the switches and every chip are disabled.
  - `lock_failed_still_off`.
  - `lock_pending_switch_disabled`: with the ack held, the lock switch keeps full opacity and every
    other control is disabled.
  - `touch_failed_still_noise_control`: "Galaxy Buds Pro did not confirm touch and hold. Still
    left noise control, right noise control." (gval :956)
  - `cycle_failed_still_the_shown_cycle`: "Galaxy Buds Pro did not confirm noise control cycle.
    Still left Ambient Sound, Noise Cancelling; right Ambient Sound, Noise Cancelling." with Try
    again, and the chips show that cycle (gval :957).
  - `controls_stale_disabled`: `stale` disables both segments, the switches and every chip.
  - The footnotes "Other is an action the Samsung app defines for that earbud. Device Center
    cannot show what it does." and "Touch and hold steps through the modes you tick. Each earbud
    needs at least one." (mock :1089-1090).
  - `every_controls_state_builds`: `Rig::state(id)` for each `galaxy-controls.*` id.
  - Snapshot over `galaxy-controls.*`.
- The `cycle-refused` rig step (a click that unticks the last mode on the right and sends
  nothing) is added here in `tests/rig/galaxy.rs`'s step list, after Task 16 has landed.
- [ ] **Step 2: Run** FAIL. **Step 3: Implement.** **Step 4: Run** PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Controls & Gestures`.

### Task 9: dc-transport FakeRadio

**Files:**
- Modify (owns, after Task 3's empty file): `crates/dc-transport/src/fake_radio.rs`: `FakeRadio`.
- Test: `crates/dc-transport/tests/fake_radio.rs` (under `--features fake`)

**Interfaces.** The block below is the pairing track's shared reference. Task 3 defines its
types, constants and `Transport` defaults; Task 9 builds `FakeRadio` on them; Task 17 implements
the BlueZ scan rules after the block and Task 10 the pair. Used by Tasks 10, 11, 13 and 17:
```rust
pub enum AdapterState { Ready, PoweredOff, NoAdapter, ServiceUnavailable { error: String }, NotOnThisPlatform }
pub struct Nearby { pub addr: BtAddr, pub name: Option<String>, pub class: Option<u32>,
                    pub uuids: Vec<Uuid128>, pub modalias: Option<String>, pub paired: bool }
pub enum ScanEvent { Adapter(AdapterState), Found(Nearby), Changed(Nearby), Gone(BtAddr),
                     Stopped }   // discovery ended by itself (Discovering(false)); not "no devices"
pub const SCAN_EVENTS: usize = 64;
pub const ADAPTER_POLL: Duration = Duration::from_secs(2);
pub struct ScanSession { pub events: mpsc::Receiver<ScanEvent> }   // Drop stops discovery
impl ScanSession { pub fn set_discovering(&self, on: bool); }      // dc-api pauses it during Pair
pub enum CodeKind { Pin, Passkey }
pub enum Prompt { ConfirmNumber { passkey: u32 }, EnterCode { kind: CodeKind },
                  ShowCode { code: String, entered: Option<u16> } }   // entered: DisplayPasskey only
pub enum Answer { Yes, No, Code(String) }
pub enum CancelReason { ByUser, CodesDidNotMatch }
pub enum PairError { TimedOut, Rejected, NotReached, AlreadyPaired, Cancelled { reason: CancelReason },
                     Busy, NotOnThisPlatform, Transport(String) }   // Transport: the error kind only
pub struct Paired { pub trusted: bool, pub connected: bool }
pub enum PairEvent { Prompt(Prompt), PromptEnded,
                     Bonded,                      // Device::pair() returned Ok: the bond exists
                     BondedAfterCancel,           // Paired turned true within BOND_WATCH after a cancel
                     Done(Result<Paired, PairError>),   // after Bonded: trust and connect results
                     ServicesResolved }           // after Bonded: BlueZ ServicesResolved is true
pub const PAIR_EVENTS: usize = 16;
pub const BOND_WATCH: Duration = Duration::from_secs(5);
pub struct PairSession { pub events: mpsc::Receiver<PairEvent> }
impl PairSession { pub fn answer(&self, a: Answer); pub fn cancel(&self); }
// Drop or cancel before Bonded cancels the attempt; after Bonded they only stop the watch.
// Done(Err(..)) after Bonded is a trust or connect failure and never means "not paired".
// Transport (link.rs), additive:
fn scan(&self) -> BoxFuture<'_, ScanSession>;            // default: one Adapter(NotOnThisPlatform)
fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>>; // default: Err(NotOnThisPlatform)
```
**BlueZ scan rules (Task 17 implements them):**
- Adapter mapping (spec §5.1):
  - The `org.bluez` name is not owned (`ServiceUnknown`): `ServiceUnavailable { error: "the
    Bluetooth service did not answer" }` (mock :1159).
  - No `Adapter1`: `NoAdapter`.
  - `Powered == false` (including rfkill "off-blocked"): `PoweredOff`.
  - Otherwise `Ready`.
- The scan session watches the adapter. It emits `Adapter(..)` on each change and starts discovery
  (filter `transport: BrEdr`) whenever the adapter becomes `Ready`.
- Adapter supervision (bluer 0.17.4 has no name-owner watch; `Session::events` reports only
  `AdapterAdded`/`AdapterRemoved`, `session.rs:183`): while the state is not `Ready`, the session
  polls `Session::default_adapter()` and `Adapter::is_powered()` every `ADAPTER_POLL`, on a
  `tokio::time::interval` that ends when the session is dropped. The end of the
  `discover_devices` stream (it ends on `Discovering(false)`, `adapter.rs:178-181`) emits
  `Stopped`, then the session re-checks the adapter and restarts discovery if it is still
  `Ready`. The decisions are a pure `ScanSupervisor` (`fn on(&mut self, input: SupInput) ->
  Vec<SupAction>`, inputs `Lookup(Result<AdapterState, ..>)`, `StreamEnded`, `Tick`,
  `SetDiscovering(bool)`; actions `StartDiscovery`, `StopDiscovery`, `Emit(ScanEvent)`,
  `PollIn(Duration)`), unit-tested on the paused clock.
**FakeRadio (this task):**
- `FakeRadio::new(script: RadioScript)` implements all of `Transport`:
  - `RadioScript { adapter: Vec<(u64, AdapterState)>, scan: Vec<(u64, ScanEvent)>,
    pairs: Vec<(BtAddr, PairScript)>, paired: Vec<PairedDevice> }`. Times are milliseconds after
    the previous step, on the tokio clock.
  - `PairScript { steps: Vec<(u64, PairStep)> }` with `PairStep { Prompt { prompt: Prompt,
    expect: Expect }, PromptEnded, Bond, BondOnCancel, Trust(bool), Connect(Option<u64>),
    Fail(PairError), ServicesResolved, Uuids(Vec<Uuid128>), Modalias(String), PairedElsewhere }`
    and `Expect { Yes, Code(String), Nothing }`.
    - `Prompt` emits the prompt and **waits** for an answer. The expected answer continues the
      script. `Answer::No` to a `ConfirmNumber` ends with `Err(Cancelled{CodesDidNotMatch})`; any
      other unexpected answer ends with `Err(Rejected)`. `Expect::Nothing` (a `ShowCode`)
      continues after the step's delay without an answer.
    - `Bond` emits `Bonded` and adds the device to `paired_devices` (with the script's UUIDs and
      modalias) with `TransportEvent::Changed`. `Trust` and `Connect(Some(ms))` then emit
      `Done(Ok(Paired{..}))`; `Connect(None)` never finishes (a stalled connect).
    - `BondOnCancel` makes a cancel before `Bond` still create the bond and emit
      `BondedAfterCancel`. `PairedElsewhere` adds the device to `paired_devices` before `pair` is
      called (a bond made by another app between scan and pair).
    - `Uuids` and `Modalias` update the paired device's facts and emit `TransportEvent::Changed`.
  - Counters for tests: `scanning() -> bool`, `pair_calls() -> usize`, `cancels() -> usize`,
    `forget_calls() -> usize`. `open` returns `Err(NotConnected)`.
  - It is compiled only under the non-default `fake` feature of `dc-transport`, which only the
    dc-api `fake-radio` feature enables; `fake-radio` is enabled only from `[dev-dependencies]`
    (Task 3), so it never ships in a release build.

- [ ] **Step 1: Failing tests** in `tests/fake_radio.rs`, on the paused clock:
  - `fake_radio_runs_its_script_on_the_paused_clock`.
  - `fake_radio_no_to_compare_is_codes_did_not_match`.
  - `fake_radio_wrong_answer_is_rejected`.
  - `fake_radio_lists_after_bond`: `Bond` adds the device to `paired_devices` and emits `Bonded`
    and `TransportEvent::Changed`.
  - `fake_radio_connect_none_never_finishes`.
  - `fake_radio_paired_elsewhere_lists_before_pair`.
  - `dropping_the_scan_stops_it`: after the drop, the fake's `scanning()` is false within one tick.
  - `set_discovering_false_pauses_and_true_resumes` (on the fake's `scanning()`).
- [ ] **Step 2: Run** `cargo nextest run -p dc-transport --features fake fake_radio`. Expected: FAIL.
- [ ] **Step 3: Implement.** **Step 4: Run** PASS; `cargo check -p dc-api -j 4`.
- [ ] **Step 5: Commit** `dc-transport: FakeRadio for scan and pairing tests`.

### Task 17: dc-transport BlueZ scan and adapter supervisor

Runs after Task 3, side by side with Tasks 9 and 10.

**Files:**
- Modify (owns, after Task 3's stub): `crates/dc-transport/src/bluez_scan.rs`
- Test: `crates/dc-transport/src/bluez_scan.rs` (unit: the pure `SeenFilter` and
  `ScanSupervisor`)

**Interfaces:** consumes Task 3's types; implements `scan` for `BluezTransport` by the "BlueZ
scan rules" in Task 9's interface section.

- [ ] **Step 1: Failing tests:**
  - `remembered_devices_are_not_listed_until_seen` (Review Focus 3): the pure `SeenFilter` gets
    the initial `DeviceAdded` for a remembered device with no RSSI, and emits nothing. A later
    RSSI property change gives `Found`.
  - `gone_removes_the_row`: `DeviceRemoved`, or the RSSI property removed, gives `Gone(addr)`.
  - `le_only_entries_are_ignored`: an entry with `AddressType::LeRandom` is never `Found`.
  - `supervisor_polls_until_the_adapter_returns` (bluetoothd restarted or adapter plugged in):
    `Lookup(ServiceUnavailable)` gives `PollIn(ADAPTER_POLL)`; a later `Lookup(Ready)` gives
    `Emit(Adapter(Ready))` and `StartDiscovery`.
  - `stream_end_is_stopped_not_empty`: `StreamEnded` gives `Emit(Stopped)`, then a re-check, and
    never `Gone` for the listed rows.
  - `supervisor_set_discovering`: `SetDiscovering(false)` gives `StopDiscovery`; `true` gives
    `StartDiscovery` only while `Ready`.
  - Provenance of the class rule used by Task 11: derived-doc, Bluetooth Assigned Numbers,
    "Class of Device" (major service and device classes),
    <https://www.bluetooth.com/specifications/assigned-numbers/>, read 2026-11-30: the major
    device class is bits 12–8, and Audio/Video is 0x04.
- [ ] **Step 2: Run** `cargo nextest run -p dc-transport bluez_scan`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `bluez_scan` turns bluer `AdapterEvent`s and `DeviceProperty::Rssi` into the pure `SeenFilter`.
  - `class` comes from `Device::class()`.
  - The audio-looking rule (ruling 3) is in `dc-api`, not here.
  - No address or name is logged in full.
- [ ] **Step 4: Run** PASS; `cargo check -p dc-transport -j 4`.
- [ ] **Step 5: Commit** `dc-transport: BlueZ scan and adapter supervisor`.

### Task 10: dc-transport BlueZ agent and pair

**Files:**
- Modify (owns, after Task 3's stub; `bluez.rs` already delegates to it): `crates/dc-transport/src/bluez_pair.rs`
- Test: `crates/dc-transport/src/bluez_pair.rs` (unit: the error and prompt mapping as pure
  functions)

**Interfaces:**
- Consumes (Task 3): `Prompt`, `Answer`, `PairEvent`, `PairError`, `PairSession`.
- Produces:
  - `fn map_pair_error(kind: &bluer::ErrorKind, we_cancelled: bool, we_said_no: bool) ->
    PairError`. `ErrorKind` is `#[non_exhaustive]`, so the match carries the
    `#[expect(clippy::wildcard_enum_match_arm, reason = "…")]` form `bluez.rs:172` uses; every
    kind not listed below (`NotReady`, `DoesNotExist`, `NotSupported`, …) gives
    `Transport(<kind name>)`, never success.
  - `fn prompt_of(req: AgentRequest) -> Option<Prompt>` (pure), with a private `enum
    AgentRequest { Confirmation { passkey: u32 }, Passkey, PinCode, DisplayPasskey { passkey: u32,
    entered: u16 }, DisplayPinCode { code: String }, Authorization, AuthorizeService }` built from
    the bluer agent callbacks.
  - `BluezTransport::pair`, written against bluer 0.17.4 as it is
    (`~/.cargo/registry/src/*/bluer-0.17.4/src/{agent,device,session}.rs`, read 2026-11-30):
    - **One attempt at a time.** `Session::register_agent` allows one agent per application
      (`session.rs:333-334`). The transport holds a `pair_slot: tokio::sync::Mutex<()>`; `pair`
      takes it with `try_lock`, and a second call while one runs returns `Err(PairError::Busy)`.
      The `AgentHandle` lives as long as the attempt and is dropped (unregistering it) when the
      session ends.
    - The `Agent` has `request_default: false` and handlers for `request_confirmation`,
      `request_passkey`, `request_pin_code`, `display_passkey`, `display_pin_code`,
      `request_authorization` and `authorize_service`. **Every request is filtered by
      `device: Address`**: a request for any other device answers `ReqError::Rejected` and is not
      shown.
    - **Prompt end.** bluer has no Cancel callback on `Agent`. For the request handlers it runs
      through `call_with_cancel` (`agent.rs:302-317`), BlueZ's `Cancel` drops the handler's future.
      So each request future holds a drop guard that emits `PromptEnded` if it is dropped
      unanswered. `DisplayPasskey` and `DisplayPinCode` are called without that select and carry
      `cancel: oneshot::Receiver<()>`; the handler spawns a watcher on it that emits
      `PromptEnded`.
    - **DisplayPasskey repeats** with `entered` as keys are typed on the device. The session
      emits `ShowCode { code, entered: Some(n) }` only when the code or `entered` changed.
    - It calls `Device::pair()`. Dropping that future is the only way to cancel: bluer then calls
      `CancelPairing` from a spawned task (`device.rs:257-271`); there is no `cancel_pairing`
      method, and the `Pair` result is lost.
    - On `Ok`, it emits `Bonded` at once, then calls `set_trusted(true)` and `connect()`, and emits
      `Done(Ok(Paired { trusted, connected }))`. A failure of either is reported in `Paired`, not
      as a pairing failure, and never unpairs.
    - **After a cancel**, it watches `Device::events()` for `PropertyChanged(Paired(true))` for
      `BOND_WATCH`, then reads `is_paired()` once. Paired gives `BondedAfterCancel`. bluer 0.17.4
      has no `Bonded` property, so `Paired` is the signal.
    - After `Bonded`, it emits `ServicesResolved` once `is_services_resolved()` is true or a
      `PropertyChanged(ServicesResolved(true))` arrives. It stops watching when the session is
      dropped.
    - Events go through a bounded channel of `PAIR_EVENTS`; a full channel drops nothing that
      matters, because the agent waits on the answer before sending more.

- [ ] **Step 1: Failing tests.** Provenance: `derived-doc`,
  <https://github.com/bluez/bluez/blob/master/doc/org.bluez.Device.rst> and
  `org.bluez.Agent.rst`, read 2026-11-30.
  - `pair_error_mapping`, one assertion per row of spec §5.1:
    - `AuthenticationTimeout` gives `TimedOut`.
    - `AuthenticationRejected` and `AuthenticationFailed` give `Rejected`.
    - `AuthenticationRejected` with `we_said_no` gives `Cancelled{CodesDidNotMatch}`.
    - `AuthenticationCanceled` with `we_cancelled` gives `Cancelled{ByUser}`, and without it
      `Rejected`.
    - `ConnectionAttemptFailed` gives `NotReached`.
    - `AlreadyExists` gives `AlreadyPaired`.
    - `InProgress` gives `Busy`.
    - `Failed` gives `Transport(kind only)`.
  - `agent_requests_map_to_prompts`:
    - `RequestConfirmation{passkey: 482915}` gives `ConfirmNumber{482915}`.
    - `RequestPasskey` gives `EnterCode{Passkey}`.
    - `RequestPinCode` gives `EnterCode{Pin}`.
    - `DisplayPasskey{passkey: 519047, entered: 2}` gives `ShowCode{"519047", Some(2)}`,
      zero-padded to six digits.
    - `DisplayPinCode{"0000"}` gives `ShowCode{"0000", None}`.
    - `RequestAuthorization` and `AuthorizeService` give `None`, and the agent answers `Rejected`.
  - `passkeys_are_never_logged`: drive the prompt mapping and the answer path under a
    `tracing` capture subscriber at TRACE. No captured line contains "482915", "519047" or the
    typed code.
  - The session logic around bluer is a pure `PairMachine` (inputs: agent request with its
    address, answer, `pair()` result, cancel, property change, timer; outputs: events and agent
    replies), tested here:
    - `requests_for_another_device_are_rejected`: a `RequestConfirmation` for another address
      gives `Rejected` and no event.
    - `second_pair_is_busy`: a second `pair` while the slot is held gives `Err(Busy)`.
    - `dropped_request_ends_the_prompt`: a request dropped unanswered emits `PromptEnded`.
    - `display_passkey_repeats_are_deduplicated`: `entered` 0, 0, 1 gives two `ShowCode` events.
    - `bonded_is_emitted_before_trust_and_connect`: the order is `Bonded`, then
      `Done(Ok(Paired{trusted: true, connected: false}))` when `connect()` fails.
    - `paired_after_cancel_within_the_watch`: a cancel, then `Paired(true)` at 4 s gives
      `BondedAfterCancel`; at 6 s gives nothing.
    - `unlisted_error_kind_is_transport`: `NotReady` gives `Transport("NotReady")`.
- [ ] **Step 2: Run** `cargo nextest run -p dc-transport bluez_pair`. Expected: FAIL.
- [ ] **Step 3: Implement** `PairMachine` and the thin bluer shell around it. The bluer D-Bus
  timeout (120 s) is longer than dc-api's 60 s timer, so the timer always fires first.
- [ ] **Step 4: Run** PASS. **Step 5: Commit** `dc-transport: BlueZ pairing agent and pair`.

### Task 11: dc-api name hint, `Scan`, `Pairing`, timer and half bonds

**Files:**
- Create: `crates/dc-protocol/src/hint.rs`; `crates/dc-api/src/scan.rs`;
  `crates/dc-api/src/pairing.rs`
- Modify:
  - `crates/dc-protocol/src/lib.rs` (`pub mod hint`).
  - `crates/dc-protocol/src/galaxy/models.rs` (`model_for_name` becomes `pub(crate)`).
  - `crates/dc-protocol/src/model.rs` (`NameRule::matches` becomes `pub(crate)`).
  - `crates/dc-api/src/confirm.rs` (`PairConfirmation`, `PAIR_EFFECT`).
  - `crates/dc-api/src/manager.rs` (`scan`, `pair`, delegating to the new modules; `Kind` and
    `Kind::of`, `manager.rs:119` and `:140`, become `pub(crate)` so `pairing.rs` can use them;
    the scan's `DeviceId -> BtAddr` map).
  - `crates/dc-api/src/lib.rs` (re-exports).
  - `crates/dc-api/src/testing.rs` (`radio` and the re-exports, behind Task 3's `fake-radio`
    feature; managers are built with the
    existing `start_on`, `testing.rs:176`, passing the `FakeRadio` as the transport; no new
    constructor).
- Test: `crates/dc-protocol/src/hint.rs` (unit) and `crates/dc-api/tests/pairing.rs`

**Interfaces:**
- Consumes (Task 3): `Transport::scan`, `Transport::pair` and the radio types; (Task 9): `FakeRadio`.
- Produces (`dc-protocol`): `pub enum NameMatch { Sony(&'static ModelEntry), Galaxy(&'static
  GalaxyModel) }` and `pub fn likely_model_by_name(name: &str) -> Option<NameMatch>`.
  - Galaxy matches only if the lowercase name contains "galaxy" (ruling 4), then
    `model_for_name` (`models.rs:646`), which returns a `GalaxyModelId`; the entry is the
    `GALAXY_MODELS` row with that id (a missing row is `None`, never a panic).
  - Sony matches by `SONY_MODELS` `name_rule`, in table order.
  - Galaxy is tried first.
- Produces (`dc-api`):
```rust
pub enum Support { InApp, CliOnly, NotPorted }   // what the app can do once it is listed (ruling 16)
pub struct Hint { pub model: &'static str, pub brand: Brand, pub support: Support }
pub fn likely_model_by_name(name: &str) -> Option<Hint>;
// support, by family (ruling 16): Sony v1 (XM4) and Galaxy with a session (Buds Pro, drawn by
// Task 4) -> InApp; Sony v2 (XM5) -> CliOnly until G66 lands; Galaxy without a session -> NotPorted.
// It is not read from SettingsSupport, whose CliOnly for the Buds Pro is the parked R2 note.
pub struct NearbyRow { pub id: DeviceId, pub name: Option<String>, pub hint: Option<Hint>, pub paired: bool,
                       pub audio_looking: bool }   // ruling 3
pub enum AdapterView { Ready, PoweredOff, NoAdapter, ServiceUnavailable { error: String }, NotOnThisPlatform }
pub struct ScanView { pub adapter: AdapterView, pub rows: Vec<NearbyRow> }   // rows in first-seen order
pub struct Scan { .. }  impl Scan { pub fn view(&self) -> ScanView; pub async fn changed(&mut self) -> ScanView; }
impl DeviceManager { pub fn scan(&self) -> Scan;
                     pub fn pair(&self, c: PairConfirmation) -> Result<Pairing, ApiError>; }
// Err(InvalidValue{what: "confirmation"}) for a confirmation not built by `shown` for a row of a
// live scan; Err(DeviceUnknown) when the row is no longer in the scan (ruling 20).
pub const PAIR_EFFECT: &str = "Pairs it with this computer, marks it trusted and connects it. You can unpair it later.";
pub const PAIR_TIMEOUT: Duration = Duration::from_secs(60);   // until Bonded, prompts included
pub const LISTED_WITHIN: Duration = Duration::from_secs(10);  // Bonded -> listed by the manager
pub struct PairConfirmation { .. } impl PairConfirmation { pub fn shown(row: &NearbyRow, effect: &'static str) -> Self; }
pub enum Recognition { Checking, Model { name: &'static str, brand: Brand, support: Support }, NoMatch }
// "Recognised as <brand label> <name>": the view's brand_label (Samsung, Sony) plus the table name
pub struct PairDone { pub device: DeviceId, pub listed: bool, pub connected: bool,
                      pub recognised: Recognition }
// listed: false = paired, but the manager has not listed it within LISTED_WITHIN (G64)
pub enum PairFailure { TimedOut, Rejected, NotReached, AlreadyPaired, Cancelled { reason: CancelReason },
                       Busy, NotOnThisPlatform, Bluetooth { error: String } }
pub enum PairView { Starting, Pairing, Prompt(Prompt), Bonded, Done(Result<PairDone, PairFailure>) }
pub struct Pairing { .. }
impl Pairing { pub fn view(&self) -> PairView; pub async fn changed(&mut self) -> PairView;
               pub fn answer(&self, a: Answer); pub fn cancel(&self); }
// Drop or cancel before Bonded cancels; after Bonded they only stop the model watch
pub use dc_transport::{Prompt, Answer, CodeKind, CancelReason};
// testing feature:
pub fn radio(script: RadioScript) -> Arc<FakeRadio>;  // re-exports RadioScript, PairScript, PairStep
```
- The rules:
  - Row ids are `DeviceId`s derived with the manager's id key, the same as for paired devices.
    The manager keeps a `DeviceId -> BtAddr` map per scan generation; it is filled by the scan
    task and cleared when the `Scan` is dropped, so `pair` can find the address without the app
    ever holding one.
  - Every row seen in this scan is kept. `audio_looking` is true when the major class is
    Audio/Video (0x04) or the name has a hint (ruling 3); the app decides what to show.
  - `paired: true` rows come from `Nearby::paired`.
  - `pair()` on a `paired: true` row ends at once with `AlreadyPaired`, and the transport is not
    called. **Right before** calling `Transport::pair`, the task re-reads `paired_devices()`; a
    device already there (bonded elsewhere since the scan) also ends with `AlreadyPaired`, and the
    attempt is marked "not ours", so no path can forget it.
  - While a `Pairing` runs, the manager calls `ScanSession::set_discovering(false)` and calls
    `set_discovering(true)` when it ends, if the `Scan` is still held (BlueZ pairs more reliably
    with discovery off).
  - A `PairEvent::Bonded` (or `AlreadyExists` from the transport) **stops the 60 s timer** and
    shows `PairView::Bonded`. From then on, nothing in `pairing.rs` calls `forget`: a stalled
    trust or connect never removes a bond.
  - After `Bonded`, the task waits at most `LISTED_WITHIN` for the manager to list the device,
    then shows `Done(Ok)` with `listed` set either way and `connected` from `Paired`. A device
    listed later still updates `listed` and `recognised` while the handle is held.
    - It stays `Checking` until the transport has sent `ServicesResolved` **and** `Kind::of` on
      the listed `PairedDevice` is no longer `NeedsModalias` (spec §4.2 7b at `ad7aa27`).
    - It then decides once: a `Galaxy` or `Sony*` kind gives `Model { name, brand, support }`
      (`Brand::Samsung` or `Brand::Sony`), and
      `NotRecognised` gives `NoMatch`.
    - It re-checks on every `TransportEvent` for the device. It has no timer of its own: "not
      reported" belongs to the app (ruling 12).
  - The timer covers the attempt up to `Bonded`, prompts included.
  - The only `forget` in `pairing.rs` is for `BondedAfterCancel` on an attempt that is ours (the
    device was not paired at the re-check) and was cancelled before `Bonded`. After `Bonded`,
    `cancel()` and dropping the handle only stop the model watch. Only Forget removes the
    device.
  - Every `Repaint` fires on each view change.
- `PairFailure::Bluetooth.error` carries only the error kind, never OS text.

- [ ] **Step 1: Failing tests** in `hint.rs`. Provenance: derived-upstream `galaxyBudsDetector.js`
  :82-112 and the Sony `name_rule`s, c7d169b.
  - `galaxy_buds_pro_name_hints_pro`: "Galaxy Buds Pro (A1B2)" gives Galaxy BudsPro.
  - `buds2_pro_before_buds2`.
  - `other_brands_buds_pro_get_no_galaxy_hint` (Review Focus 4): "Pixel Buds Pro" and "Nothing
    Buds Pro" give `None`.
  - `sony_xm5_by_name`: "WH-1000XM5" gives Sony WH-1000XM5.
  - `speaker_gets_none`: "Speaker 3C" gives `None` (mock :1113).
- [ ] **Step 2: Failing tests** in `tests/pairing.rs`, all on `FakeRadio` and the paused clock:
  - `adapter_states_reach_the_view`: PoweredOff, NoAdapter, and ServiceUnavailable with the mock
    error text. Then Ready starts the scan with no new call.
  - `rows_have_hints_and_paired_flag`: Galaxy Buds Pro gives `Hint{"Galaxy Buds Pro", Samsung,
    InApp}`; "Galaxy Buds2" gives `NotPorted`; "WH-1000XM5" gives `CliOnly`; "WH-1000XM4"
    gives `InApp`; Speaker 3C gives `None`.
  - `hint_support_by_family`: every `GALAXY_MODELS` and `SONY_MODELS` entry gets the family's
    level (Galaxy with a session InApp, other Galaxy NotPorted, Sony v1 InApp, Sony v2 CliOnly),
    and a Galaxy model `NotPorted` here is exactly one whose snapshot is `NotSupported`.
  - `audio_looking_by_class_or_hint`: class 0x240404 (audio/video) is `true`; class 0x000540
    (peripheral, "Living room TV" in the test, mock :1112) is `false` but still listed; an
    unknown class with the name "Galaxy Buds Pro" is `true`; an unknown class with no hint is
    `false`.
  - `confirmation_names_device_model_part_effect`: `PairConfirmation::shown(row, PAIR_EFFECT)`
    has device, `model() == Some("Galaxy Buds Pro")` and `effect() == PAIR_EFFECT`.
  - `checking_until_services_resolved`: a script that pairs with no UUIDs and sends
    `ServicesResolved` 3 s later shows `Done(Ok{recognised: Checking})` until then. It never
    shows `NoMatch` before `ServicesResolved`, even though `Kind::of` would already say
    `NotRecognised`.
  - `success_recognises_by_kind`: MEP and SPP UUIDs, then `ServicesResolved`, give
    `Model{"Galaxy Buds Pro", support: InApp}`. A speaker's UUIDs (A2DP only), then
    `ServicesResolved`, give `NoMatch`.
  - `sony_waits_for_the_modalias`: a Sony UUID plus `ServicesResolved` with no modalias stays
    `Checking`. A later `Modalias("…v054Cp0DF0…")` gives `Model{"WH-1000XM5", ..}`. That prefix is
    the XM5 entry's `modalias_prefix` (derived-upstream `deviceConfigs/WH-1000XM5.js`, c7d169b).
  - `no_timer_in_dc_api`: 120 s with no `ServicesResolved` is still `Checking`.
  - `debug_redacts_rows_confirmations_and_views`: `format!("{:?}", …)` of a `NearbyRow` and a
    `PairConfirmation` for "Galaxy Buds Pro" contains neither the name nor the address, and of
    `PairView::Prompt(Prompt::ConfirmNumber{passkey: 482915})` has no "482915" (D7).
  - `compare_no_is_codes_did_not_match`.
  - `times_out_after_60_s`: advance 59.9 s and the view is still `Pairing`. At 60 s it is
    `Done(Err(TimedOut))`, and the transport session saw `cancel`.
  - `timeout_during_a_prompt_ends_it_and_leaves_no_bond` (Review Focus 5).
  - `cancel_after_bond_removes_the_half_made_bond` (Review Focus 2): with `BondOnCancel`,
    `forget_calls() == 1` and the result is `Cancelled{ByUser}`.
  - `already_exists_then_cancel_keeps_the_device` (Review Focus 2): the transport reports
    `AlreadyPaired`, then the app cancels; `forget_calls() == 0`.
  - `bond_made_elsewhere_before_pair`: `PairedElsewhere` before `pair` gives `AlreadyPaired`,
    `pair_calls() == 0` and `forget_calls() == 0`.
  - `connect_stalling_past_60_s_keeps_the_bond` (Review Focus 2): `Bond` at 5 s, then
    `Connect(None)`; at 120 s the view is `Bonded` or `Done(Ok)`, never `TimedOut`, and
    `forget_calls() == 0`.
  - `discovery_pauses_during_pairing`: with a `Scan` held, `scanning()` is false while the
    `Pairing` runs and true again after it ends; with no `Scan` held it stays false.
  - `bad_confirmation_refused`: a confirmation for a row of an earlier, dropped scan gives
    `Err(InvalidValue{what: "confirmation"})`.
  - `missing_row_is_device_unknown`: a row that went `Gone` gives `Err(DeviceUnknown)`.
  - `second_pair_is_busy`: a second `pair` while one runs gives `Done(Err(Busy))`, with
    `pair_calls() == 1`.
  - `not_listed_within_bound`: `Bond` with a fixture the manager never lists gives, at
    `LISTED_WITHIN`, `Done(Ok{listed: false})` and no forget.
  - `dropping_pairing_cancels` (before `Done`).
  - `dropping_after_success_keeps_the_bond`: `Bonded` then drop gives `forget_calls() == 0`, and
    the device stays listed. The same holds for `cancel()` after `Bonded`.
  - `not_on_this_platform`: a `RecordedTransport` manager scan gives `AdapterView::NotOnThisPlatform`.
- [ ] **Step 3: Run** `cargo nextest run -p dc-protocol hint` and
  `cargo nextest run -p dc-api --features fake-radio pairing`. Expected: FAIL.
- [ ] **Step 4: Implement.** `scan.rs` and `pairing.rs` each run one task on the manager's
  runtime and publish through a `watch` channel. Dropping the handle closes the channel; the task
  sees that, then cancels or stops.
- [ ] **Step 5: Run** PASS; `cargo check -p dc-app -j 4`.
- [ ] **Step 6: Commit** `dc-api: name hint, scan and pairing sessions with confirmation and timeout`.

### Task 12: dc-app Add device flow

**Files:**
- Modify (owns): `crates/dc-app/src/add.rs` and `crates/dc-app/src/screens/add.rs`
- Modify (owns, after Task 3's stubs): `crates/dc-app/src/view/add.rs` (pure),
  `crates/dc-app/src/screens/add_dialogs.rs` (the confirm and three passkey dialogs),
  `crates/dc-app/src/widgets/{tag,step_row,empty_state,passkey}.rs` and
  `crates/dc-app/tests/rig/add.rs` (`all_add_state_ids`, radio scripts per state).
- Modify:
  - `crates/dc-app/src/widgets/dialog.rs`: a new `pub fn dialog_with(ui, spec: &DialogSpec,
    body: impl FnOnce(&mut Ui))` entry point for the passkey and code bodies. `DialogSpec`
    (`dialog.rs:30`, a struct literal Task 15 also extends) gains no fields here, so the two tasks
    never edit the same lines.
  - `crates/dc-app/tests/rig/add.rs` (owned): `impl Rig { pub fn with_radio(script: RadioScript,
    theme: ThemeMode) -> Rig }`, built on `dc_api::testing::start_on` with the `Arc<FakeRadio>`
    as its transport. `rig/mod.rs` is not touched.
  - `crates/dc-app/src/add.rs`: the bodies (Task 3 wrote every variant and signature);
    `AddAnswer` and `AddIntent::Code` map to `dc_api::Answer`.
- Test: `crates/dc-app/tests/add.rs`

**Interfaces:**
- Consumes (Task 11): `Scan`, `ScanView`, `NearbyRow`, `Hint`, `PairConfirmation`,
  `PAIR_EFFECT`, `Pairing`, `PairView`, `PairFailure`, `Recognition`. Consumes (Task 3):
  `AddIntent`, `AddFlow` hooks, `Route::AddDevice`.
- Produces: `pub fn add_view(flow: &AddFlow) -> AddView` in `view/add.rs`, with
  `pub enum AddView { BtOff, NoAdapter, BtUnavailable { error: String }, NotOnThisPlatform,
  Scanning { rows: Vec<RowView>, all: bool, cancelled: Option<String> }, ScanEmpty, Confirm {
  target: Target, audio: bool }, Pairing { target: Target, waiting: Waiting }, Success { target:
  Target, model: &'static str, brand: Brand, support: Support, listed: bool },
  Checking { target: Target }, NoMatch { target:
  Target }, NotReported { target: Target }, Failed { target: Target, why: FailWhy } }`. Prompts draw over `Pairing` as dialogs:
  `Waiting { Pairing, Compare(String), Enter { sony: bool }, Show(String) }`.
  - `RowView`:
    - the tag "Likely <model>" (`likely`), "Likely <model>" (`warn`, when `NotPorted`), "Not
      recognised", or "Not an audio device" (shown only with `all`, ruling 3);
    - the sub line, from mock :1109-1113 with "<brand label> <model>" substituted (ruling 18);
    - the button "Pair" or "Pair as audio";
    - or the "Paired" tag (`ok`) with Open and the sub line "Already paired with this computer.
      It is in the sidebar."
  - `FailWhy { CodesDidNotMatch, TimedOut, Rejected, NotReached, Other(String) }`. `Busy`,
    `AlreadyPaired` and `Bluetooth` go to `Other`, with interim copy in gap G63.
  - `Tip` is keyed by the hint's model: Galaxy Buds Pro (`galaxy`), WH-1000XM5 (`xm5`), or
    `other` (mock :1116-1122). The WH-1000XM4 uses `other` until the owner approves an XM4 tip
    with its source (G61).
  - Hero tone: `device_tone(ToneFamily::Galaxy, 0)` (`#ec6aa5`) for a Galaxy hint, Sony indigo
    `#6c7bff` for a Sony hint, `#93a0b8` otherwise (mock :1109-1113).
- **Copy table** (exact strings; the tests assert them):

  | Where | Text | Source |
  |---|---|---|
  | Confirm title | "Pair <name> with this computer?" | mock :1197 |
  | Confirm paragraph | "Make sure it is in pairing mode and close to this computer." | mock :1198 |
  | Confirm Model, hint | "Likely <brand label> <model> (from its name)" | mock :1200 |
  | Confirm Model, no hint (TV and Speaker) | "Not recognised" | G52, ruling 17 |
  | Confirm Controls, `InApp` | "Only if it is confirmed as that model once paired. Untested on hardware." | mock :1200 |
  | Confirm Controls, `CliOnly` (XM5) | "In the dc command-line tool for now, once it is confirmed as that model. Untested on hardware." | G52, ruling 16 |
  | Confirm Controls, `NotPorted` or no hint | "None until it is recognised, normal audio device" | mock :1200 |
  | Pairing hero model, hint | "Likely <brand label> <model>" | G52, ruling 17 |
  | Waiting step, pairing | "Pairing with this computer…" / "Stops by itself after 60 seconds" | mock :1162 |
  | Waiting step, prompts | "Waiting for you…" / "Confirm the code", "Type the code", "Type the code on the device" | mock :1162 |
  | Last pairing step | "Connecting to read battery and settings" | mock :1163 |
  | Success, recognised `InApp` | "Recognised as <brand label> <model>" / "Matched by the model information it reported. Controls are untested on hardware." | mock :1167 |
  | Success, recognised `CliOnly` | "Recognised as Sony WH-1000XM5" / "Matched by the model information it reported. Its settings are in the dc command-line tool for now." | G52, ruling 16 |
  | Success, recognised `NotPorted` | ruling 6 copy | G51 |
  | Success, last step | "Connecting to read battery and settings…" | mock :1167 |
  | Success, not listed | "Paired with this computer" / "Not in the sidebar yet. It appears when Bluetooth reports it." | G64 |
  | Tips | the `TIPS` text and source line of mock :1116-1122, quoted exactly | mock |
  | Not on this platform | "Adding devices is not available on this system yet. Pair it in the system Bluetooth settings; it then appears in the sidebar." | G62 |
  | Busy | "Another pairing is in progress. Nothing was paired." | G63 |
  | Already paired | "<name> is already paired with this computer. It is in the sidebar." | G63 |
  | Bluetooth error | "Bluetooth error: <kind>. Nothing was paired." | G63 |
- `AddFlow` rules:
  - `enter` starts a `Scan`; `leave` drops the scan and any `Pairing` (q12).
  - `ShowAll` and `AudioOnly` (Task 3's `AddIntent` variants) toggle `all`.
    The footnote button reads "Show all nearby", followed by "· other devices seen in this scan
    are hidden", or "Show audio devices only" (mock :1187-1188).
  - `pub const MODEL_NOT_REPORTED_AFTER: Duration = Duration::from_secs(15)`. The timer starts
    at `Done(Ok)` on the app clock. `PairView::Bonded` keeps the pairing page with the first step
    done. `Checking` before it fires gives `AddView::Checking`; after it
    fires, `NotReported`. A later `Model` or `NoMatch` replaces either (ruling 12).
  - `Pick` opens Confirm. `ConfirmPair` builds `PairConfirmation::shown(row, PAIR_EFFECT)` and
    calls `pair`; an `Err(ApiError)` returns to the list with the ApiError's sentence in a banner
    (ruling 20).
  - `Answer` forwards. `CancelPairing` calls `cancel` and returns to the list with the Cancelled
    banner.
  - `TryAgain` re-opens Confirm for the same row.
  - `Open(id)` returns `Route::Device(id)`.

- [ ] **Step 1: Failing tests** (one per mock state, plus behaviour):
  - `head_and_footnote_match_mock` (mock :1154-1155).
  - `adapter_empty_states_copy`: the three `emptyState` texts at mock :1157-1159. bt-unavailable
    shows "Bluetooth error: the Bluetooth service did not answer.".
  - `scan_rows_match_targets`: Galaxy Buds Pro tagged "Likely Galaxy Buds Pro" with Pair;
    WH-1000XM5 the same; "Galaxy Buds2" tagged warn with "Pair as audio"; Speaker 3C "Not
    recognised" with "Pair as audio".
  - `already_paired_row_opens`: Open gives `Route::Device(id)`.
  - `scan_empty_row` (mock :1160).
  - `confirm_dialog_facts`: Device "Galaxy Buds Pro"; Model "Likely Samsung Galaxy Buds Pro (from
    its name)"; Controls "Only if it is confirmed as that model once paired. Untested on
    hardware."; Part "Whole device"; Effect `PAIR_EFFECT`. Buttons Cancel and Pair (mock :1200).
    The title is "Pair Galaxy Buds Pro with this computer?" and the paragraph "Make sure it is in
    pairing mode and close to this computer.". The audio variant (Speaker 3C) has Model "Not
    recognised", Controls "None until it is recognised, normal audio device" and the button "Pair
    as Audio".
  - `confirm_tv_model_is_not_recognised` (G52): "Living room TV" under Show all has Model "Not
    recognised", not "Likely Not recognised (from its name)".
  - `confirm_buds2_is_audio_only`: Model "Likely Samsung Galaxy Buds2 (from its name)", Controls
    "None until it is recognised, normal audio device", button "Pair as Audio".
  - `confirm_xm5_names_the_cli` (G52): Model "Likely Sony WH-1000XM5 (from its name)", Controls
    "In the dc command-line tool for now, once it is confirmed as that model. Untested on
    hardware.", button "Pair".
  - `cancel_on_confirm_sends_nothing`: radio `pair` calls == 0.
  - `pairing_progress_rows` (mock :1162-1166): "Found Galaxy Buds Pro", "Pairing with this
    computer…" / "Stops by itself after 60 seconds", "Connecting to read battery and settings", and
    the footnote "Cancelling stops the attempt and removes anything half-paired." The hero model
    reads "Likely Samsung Galaxy Buds Pro" (G52).
  - `prompt_states_show_waiting_for_you`: compare, enter and show give the step "Waiting for
    you…" with "Confirm the code", "Type the code" and "Type the code on the device".
  - `compare_dialog_and_answers`: "Does this code match?" with 482 915. "They match" sends
    `Answer::Yes`; "They don't match" ends on the mismatch failure.
  - `enter_dialog_sony_hint_only_for_sony` (ruling 7).
  - `show_dialog_closes_itself` on `PromptEnded`.
  - `success_recognised`: "Paired with this computer" / "It is now in the sidebar", then
    "Recognised as Samsung Galaxy Buds Pro" / "Matched by the model information it reported.
    Controls are untested on hardware.", then the busy step "Connecting to read battery and
    settings…". "Open Galaxy Buds Pro" gives the device route.
  - `success_xm5_names_the_cli` (G52): "Recognised as Sony WH-1000XM5" / "Matched by the model
    information it reported. Its settings are in the dc command-line tool for now."
  - `success_not_listed_yet` (G64): `Done(Ok{listed: false})` shows "Not in the sidebar yet. It
    appears when Bluetooth reports it." and no Open button.
  - `pair_refused_shows_the_api_sentence`: a `pair` returning `Err(DeviceUnknown)` returns to the
    list with that error's sentence.
  - `not_on_this_platform_copy` (G62).
  - `success_checking_rows` (mock :1171-1173): the hero model reads "Checking the model…", the
    capsule "Paired · checking the model", and the step is "Checking the model…" / "Waiting for
    the model information the device reports. Device Center shows no controls until it knows."
    Only "Add another device" is offered.
  - `success_nomatch_banner` (mock :1174-1177): "Paired. WH-1000XM5 matches no model Device
    Center supports." and the step "No supported model" / "The model information it reported
    matches no supported model".
  - `not_reported_after_15_s` (mock :1178-1181): `Checking` at 14.9 s; at 15 s "Paired. WH-1000XM5
    did not report its model." and the step "Model information not reported" / "The device did
    not send it".
  - `late_model_replaces_not_reported`: at 20 s `Model{"WH-1000XM5"}` arrives, and the page
    shows the success state with "Recognised as Sony WH-1000XM5".
  - `show_all_lists_other_devices`: the default scan hides "Living room TV". "Show all nearby"
    shows it tagged "Not an audio device" with "Pair as audio" and the sub line of mock :1112.
    "Show audio devices only" hides it again.
  - `failure_banners_and_tips`: each of the five failures has the banner text of mock
    :1182-1185 ending "Nothing was paired.", the tip keyed by model, the source footnote, and
    Back / Try again.
  - `cancel_returns_with_banner`: "Pairing cancelled. Galaxy Buds Pro was not paired."
  - `leaving_the_page_cancels`: route Home during Pairing makes the radio see a cancel.
  - `open_after_success_keeps_the_device`: "Open Galaxy Buds Pro" or leaving the success page
    gives `forget_calls() == 0`, and the device stays in the sidebar.
  - `timeout_closes_the_passkey_dialog` (Review Focus 5).
  - `the_rig_knows_exactly_the_add_states` (the checklist's `add-` rows == `all_add_state_ids()`).
  - Snapshot `add_states` over every `add-*` id. The tag pill follows mock :367-374 and the step
    icons mock :393-396.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app add`. Expected: FAIL.
- [ ] **Step 3: Implement.** Dialogs reuse `widgets::dialog` and `dialog_with`; icons are Task 3's. The Bluetooth `dialog-icon bt` uses
  the `bt` path of mock :1124. The code field for EnterCode is a single-line `TextEdit` whose
  value is cleared on submit and never logged.
- [ ] **Step 4: Run** PASS. Close G12 (the Add button and page) and overwrite G61–G64 with
  their final wording. **Step 5: Commit** `dc-app: Add device — scan, confirm, pair, passkey,
  result`.

### Task 13: dc-cli `dc scan` and `dc pair`

**Files:**
- Modify: `crates/dc-cli/src/args.rs` (`Command::Scan { seconds: u64 = 10, all: bool }`,
  `Command::Pair { device: String }`)
- Modify: `crates/dc-cli/src/app.rs` (dispatch)
- Create: `crates/dc-cli/src/pair.rs` (scan and pair runners, facts block, prompts)
- Test: unit tests in `crates/dc-cli/src/pair.rs` (`#[cfg(test)]`, paused clock, `FakeRadio`),
  and one binary test in `crates/dc-cli/tests/cli.rs` for the non-TTY refusal

**Interfaces:**
- Consumes (Task 11): `scan`, `pair`, `PairConfirmation`, `PAIR_EFFECT`, `PairView`, `Hint`.
- Produces:
  - `dc scan` prints one line per row: `<id 8 hex>  <name>  <Likely … | Not recognised | Paired>`.
    It stops after `--seconds` or on Ctrl-C.
  - The runners take an injected terminal, so tests need no pseudo-TTY and no test flag ships:
    ```rust
    pub(crate) trait Terminal { fn is_tty(&self) -> bool; fn read_line(&mut self) -> io::Result<String>;
                                fn write(&mut self, s: &str) -> io::Result<()>; }
    pub(crate) async fn run_pair(m: &DeviceManager, target: &str, t: &mut impl Terminal) -> ExitCode;
    ```
    `main` passes the real stdin/stdout terminal (`std::io::IsTerminal`); tests pass a scripted
    one.
  - `dc pair <id prefix | exact name>` scans until the row appears (up to 10 s). A name or prefix
    matching more than one row refuses with exit 2 and lists the matching ids and names. It then
    prints the facts:
    ```
    Device    Galaxy Buds Pro
    Model     Likely Samsung Galaxy Buds Pro (from its name)
    Controls  Only if it is confirmed as that model once paired. Untested on hardware.
    Part      Whole device
    Effect    Pairs it with this computer, marks it trusted and connects it. You can unpair it later.
    Pair Galaxy Buds Pro with this computer? [y/N]
    ```
  - Prompts:
    - Compare: "Does this code match? 482 915 [y/N]".
    - Enter: "Enter the code for <name> (shown as you type):" (ruling 21). The typed code is
      never logged.
    - Show: "Type this code on <name>: 519 047".
  - The result line uses the app's banner sentences without markup.
  - Exit codes: 0 when paired, 1 when pairing failed, 2 when refused (not a TTY, or answered no).

- [ ] **Step 1: Failing tests:**
  - `pair_refuses_without_a_terminal` (binary test in `tests/cli.rs`, stdin not a TTY): exit 2,
    stderr "dc pair needs a terminal to confirm; nothing was paired"; it exits before any scan.
  - The rest are unit tests on a scripted `Terminal`:
  - `pair_facts_match_the_dialog`: the five lines above, character for character.
  - `answer_no_pairs_nothing`.
  - `scan_lists_rows_with_hints`.
  - `model_check_lines`: after pairing, `dc pair` prints "Checking the model…" and then, within
    15 s, "Recognised as <model>", "Paired. <name> matches no model Device Center supports." or
    "Paired. <name> did not report its model." (ruling 12).
  - `scan_lists_only_audio_looking_unless_all`: `dc scan` hides rows that are not audio-looking
    unless `--all` is given (an added `Command::Scan { all: bool }` flag).
  - `timeout_message`: "Pairing timed out. Galaxy Buds Pro did not finish pairing within 60
    seconds. Nothing was paired."
  - `ambiguous_name_lists_ids`: two rows named "Galaxy Buds Pro" give exit 2 and both ids;
    `pair_calls() == 0`.
  - `enter_prompt_is_visible`: the prompt line is "Enter the code for Galaxy Buds Pro (shown as
    you type):".
  - `xm5_facts_name_the_cli`: the Controls line is the `CliOnly` line of Task 12's copy table.
  - G65 is marked "unused" (no test flag was needed).
- [ ] **Step 2: Run** `cargo nextest run -p dc-cli pair`. Expected: FAIL.
- [ ] **Step 3: Implement.** **Step 4: Run** PASS.
- [ ] **Step 5: Commit** `dc-cli: dc scan and dc pair, confirmed as in the app`.

### Task 14: Mock comparison, checklist and owner hardware check

**Files:**
- Modify: `docs/galaxy-mock-checklist.md` (fill each Result), `docs/m2-mock-gaps.md` (the final
  wording of G50–G65), `docs/devices.md` (Galaxy Buds Pro stays "Untested" until the owner's
  run), `CHANGELOG.md`
- Create: `docs/hardware-checks/2026-12-galaxy-pairing.md` (the owner's checklist)

- [ ] **Step 1:** For every id, compare the snapshot with the mock (panel settings from the
  checklist, both themes, 1140×780) point to point: copy, order, sizes, colours, disabled and
  pending looks. Record "match" or the gap number.
- [ ] **Step 2:** Re-run the M2 snapshots and checklist test (`the_rig_knows_exactly_the_checklists_states`):
  unchanged.
- [ ] **Step 3: Write the owner's hardware checklist.** The owner has an XM4 and runs Linux.
  There is no Buds Pro, so the Galaxy rows stay Untested. The checks:
  - Forget the XM4, then pair it from the app through each prompt BlueZ shows.
  - Cancel mid-pairing and check `bluetoothctl devices Paired`: it must not list the XM4.
  - Turn Bluetooth off and check the empty state, then on again: the scan restarts.
  - Stop `bluetooth.service` and check the empty state, then start it: the scan comes back by
    itself within a few seconds (`ADAPTER_POLL`), with no click.
  - Run `dc pair` with the same checks.
  - Check that the XM4 reconnects and shows live values after pairing.
  - Check that the model check goes from "Checking the model…" to "Recognised as Sony
    WH-1000XM4", and note how long `ServicesResolved` and the modalias took. This is the
    `observed` record for the 15 s choice.
- [ ] **Step 4: Commit** `docs: Galaxy and pairing mock comparison, hardware checklist`.

### Task 15: Forget dialog Part line (owner ruling q10)

**Files:**
- Modify: `crates/dc-app/src/screens/confirm.rs`
- Modify: `crates/dc-app/tests/confirm.rs`
- Modify: the `forget_*` snapshots under `crates/dc-app/tests/snapshots/`. They are re-accepted
  in this task's own commit, which names the mock line that changed.

**Interfaces:** none new. The dialog's facts become Device, Model, Part "Whole device", Effect
"Unpaired from this computer only" (mock :893, spec §3 "Forget dialog" at `ad7aa27`).

- [ ] **Step 1: Failing test** `forget_dialog_names_the_part`: the facts in order are Device,
  Model, Part, Effect, and Part reads "Whole device". Every existing `confirm.rs` assertion
  stays unchanged.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app confirm`. Expected: the new test FAILS.
- [ ] **Step 3: Implement** the one fact row.
- [ ] **Step 4: Run** PASS. Then re-run the snapshots under `--features snapshots`: only `forget_*`
  change.
- [ ] **Step 5: Commit** `dc-app: Forget names the part (owner ruling, mock :893, ad7aa27)`.
  The message says why the `forget_*` snapshots changed. Mark the G38 Forget "Part" item closed
  in `docs/m2-mock-gaps.md`. This task is already running on `g-t15` off m2-app and does this
  itself; no other task touches that item.
