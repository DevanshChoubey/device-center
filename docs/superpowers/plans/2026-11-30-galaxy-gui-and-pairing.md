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

**Prerequisites (not tasks; execution starts after both are merged into `m2-app`):**
- PR #26 `m2-main-merge` (Galaxy `dc-api` and `dc-protocol` from `main`). Every path in this
  plan was read on `origin/m2-main-merge` at `115ebee`. PR #26 is being fixed before it merges:
  the Galaxy session start and `NotBusy` seed `NotReadYet` on a live link, the "use the `dc` CLI"
  notice shows only for models with a dc-api session (the Buds Pro), and Galaxy models without
  one say "recognised, not supported yet". Task 2 and Task 4 assume those fixes.
- PR #25 `m2-mock-galaxy` (the mock and the spec at `ad7aa27`).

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
   :1186-1188).** By default, a row is listed if it is seen in this scan and either its major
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
9. **The Galaxy `snapshot` link variant is built only if the Galaxy session can produce
   `Freshness::Snapshot`.** Task 3 checks `session/galaxy/values.rs`. If it cannot, the id is not
   in the checklist and gap G52 says the state is unreachable.
10. **Unported layouts are marked by a typed reason, not a new field.** Every reading of a Galaxy
    model without a session is `Unsupported { reason: NOT_PORTED }`, with
    `pub const NOT_PORTED: &str = "not ported yet"` in `dc-api` (spec §4.1: "every reading
    `Unsupported`"). The view composes "<model> support is not ported yet".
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
  is a separate commit that says which approved mock line replaces it (rule E4).
- `dc-protocol` stays pure. `Transport` is the only seam to BlueZ. Front ends import only `dc-api`
  and `dc-core`, so `dc-api` re-exports `Prompt`, `Answer`, `CodeKind` and `CancelReason`.
- The UI thread never blocks (D1). Scan and pairing state reach the app through `tokio::sync::watch`
  handles plus the manager's `Repaint`. Dropping a `Scan` stops discovery; dropping a `Pairing`
  cancels it (D4).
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
   (`crates/dc-api/src/snapshot.rs:114`) does not touch `snapshot.galaxy`, and `dc-app` `core.rs`
   calls it after a shutdown. Wear, mode and every Galaxy setting would then stay drawn as live.
   Expected: every Galaxy reading turns `Stale { since }`. Task 2 test
   `make_stale_marks_galaxy_readings`; Task 4 test `galaxy_values_after_shutdown_are_old`.
2. **Cancel races the bond.** The user presses Cancel and BlueZ finishes `Pair` anyway. Expected:
   a device that was not paired before this attempt is removed again (`forget` called once). A
   device that was already paired is never removed. Task 11 tests
   `cancel_after_bond_removes_the_half_made_bond` and `an_already_paired_device_is_never_removed`.
3. **Devices BlueZ only remembers.** `discover_devices` first emits every known device, including
   ones out of range and ones already paired. Expected: a row appears only after an RSSI reading
   or a discovery event during this scan, and leaves when the device is gone. Task 9 tests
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

| # | Task | Track | Runs after | Parallel with |
| --- | --- | --- | --- | --- |
| 1 | Interface requests, gaps, checklist | shared docs | prerequisites | — |
| 2 | dc-api Galaxy truth fixes, `Brand::Samsung` | shared | 1 | 9 |
| 3 | dc-app Galaxy scaffolding: routes, view core, widgets, rig, fixtures | shared | 2 | 9, 10, 11 |
| 4 | Galaxy device page (supersedes the interim notice) | screens | 3 | 5–8, 10–13 |
| 5 | Galaxy on Home and in the sidebar | screens | 3 | 4, 6–8, 10–13 |
| 6 | Noise Control and Ambient Sound sub pages | screens | 3 | 4, 5, 7, 8, 10–13 |
| 7 | Sound and About sub pages | screens | 3 | 4–6, 8, 10–13 |
| 8 | Controls & Gestures sub page | screens | 3 | 4–7, 10–13 |
| 9 | dc-transport: scan types, FakeRadio, BlueZ scan | pairing | 1 | 2, 3 |
| 10 | dc-transport: BlueZ agent and pair | pairing | 9 | 3–8, 11 |
| 11 | dc-api: name hint, `Scan`, `Pairing`, timer, half bonds | pairing | 2, 9 | 3–8, 10 |
| 12 | dc-app: Add device flow | pairing | 3, 11 | 4–8, 13 |
| 13 | dc-cli: `dc scan`, `dc pair` | pairing | 11 | 4–8, 12 |
| 15 | Forget dialog Part line (owner ruling q10) | shared | prerequisites | 1–13 |
| 14 | Mock comparison, checklist, owner hardware check | final | all | — |

File ownership is exclusive. A file is written only by the task that lists it. When a later
task needs a hook in a shared file, the earlier task creates that hook. There is one exception,
`docs/m2-mock-gaps.md`. Task 1 writes a placeholder row for every reserved number ("reserved:
Task N"), and each task edits only its own rows.

---

### Task 1: Interface requests (C8), gaps and the Galaxy checklist

**Files:**
- Modify: `docs/interface-requests.md` (append rows)
- Modify: `docs/m2-mock-gaps.md` (append G50–G52, and reserve G53–G65 by task, as below; G48 is
  the "last seen yesterday" row from PR #25, renumbered at `a3b71d1`, and G49 is the interim
  notice row from PR #26, filed there as G41)
- Modify: `docs/brands.md` (Samsung row: Galaxy Buds Pro "in app, untested")
- Create: `docs/galaxy-mock-checklist.md`

**Interfaces:**
- Produces the checklist's state ids, which Task 3 (`all_galaxy_state_ids`) and Task 12
  (`all_add_state_ids`) build exactly.
- Placeholder gap rows, which Task 1 writes now. The numbers each task may use: Task 3 G53–G54, Task 4 G55–G56, Task 5 G57, Task 6 G58, Task 7
  G59, Task 8 G60, Task 12 G61–G64, Task 13 G65.

- [ ] **Step 1: File the interface requests.** One row each, in the format `| Date | From task |
  Crate | Request | Decision |`, date 2026-11-30, decision "accepted (spec §5, PR #25)":
  - dc-core: `Brand::Samsung`.
  - dc-protocol: `pub fn likely_model_by_name(name: &str) -> Option<NameMatch>`, with
    `pub enum NameMatch { Sony(&'static ModelEntry), Galaxy(&'static GalaxyModel) }`.
  - dc-transport: `AdapterState`, `Nearby`, `ScanEvent`, `ScanSession`, `Prompt`, `CodeKind`,
    `Answer`, `PairEvent`, `Paired`, `PairError`, `CancelReason`, `PairSession`. `Transport`
    gains `scan` and `pair` with default bodies, and `FakeRadio` is added. Signatures are in Task 9.
  - dc-api: `NOT_PORTED`; `DeviceManager::scan`, `Scan`, `ScanView`, `AdapterView`,
    `NearbyRow`, `Hint`, `likely_model_by_name`; `DeviceManager::pair`, `PairConfirmation`,
    `PAIR_EFFECT`, `PAIR_TIMEOUT`, `Pairing`, `PairView`, `PairDone`, `Recognition` and
    `PairFailure`; `testing::radio`. Signatures are in Task 11.
- [ ] **Step 2: Add the gap rows** in the existing column format:
  - G50, the tray (M4): mock :869-876 draws Galaxy rows.
  - One placeholder row per reserved number G53–G65: `| G<n> | reserved: Task <N> | — | open |`.
    The owning task overwrites its row or marks it "unused".
  - G51, the recognised-but-unported success: ruling 6.
  - G52, the Galaxy `snapshot` variant, filled or dropped by Task 3 (ruling 9).
  - Add a line to G6: the Galaxy banners follow it (ruling 13). Mark G38c "closed by Task 15".
  - Mark G49 (the interim notice, filed as G41 in PR #26) "superseded by Task 4 of this plan" and
    G12 (Add device) "closed by Task 12". Delete neither row.
- [ ] **Step 3: Write `docs/galaxy-mock-checklist.md`.**
  - Grammar: `galaxy-<page>.<theme>[.<variant>]` and `add-<state>.<theme>`.
  - Each id is one matrix row: `` | `id` | mock anchor | panel settings | result | ``. Result is
    left empty for Task 14.
  - The ids are exactly the tables below, each in `dark` and `light`. That is 190 ids if G52
    keeps `snapshot` (188 if not): 71 Galaxy and 24 Add states, times two themes.
  - Each anchor names the mock lines and, where one exists, the review screenshot
    `design/mock/review/<name>.<theme>.png` at `ad7aa27` (for example `galaxy.anc-failed`).

  **Galaxy ids**. Each id's panel setting is the mock control (`m-glink`, `m-gwear`, `m-gread`,
  `m-gmodel`, `pend`) that reproduces it.

  | page | variants (beyond the default) | anchor |
  | --- | --- | --- |
  | `galaxy-device` | `snapshot`, `stale`, `reconnecting`, `unread`, `connecting`, `busy`, `unported`, `one-case`, `both-closed`, `bud-off`, `case-nr`, `low-bud`, `firmware`, `noreply`, `noreply2`, `unrec`, `invalid`, `ambient`, `off`, `mode-pending`, `mode-failed`, `anc-pending`, `anc-failed`, `amb-pending`, `amb-failed`, `nofw`, `forget` | mock :962-987, :997-1003, :1040-1067 |
  | `galaxy-home` | `busy`, `stale`, `low-bud`, `failed`, `unrec`, `noreply2` | mock :600, :662-663, :840, :988-996 |
  | `galaxy-noise` | `firmware`, `noreply`, `unrec`, `stale`, `detect-pending`, `tmo-failed` | mock :1078-1081 |
  | `galaxy-ambient` | `firmware`, `custom-pending`, `custom-failed`, `sidetone-failed` | mock :1084-1087 |
  | `galaxy-sound` | `noreply`, `unrec`, `invalid`, `stale`, `eq-pending`, `eq-failed`, `bal-pending`, `bal-failed` | mock :1082-1083 |
  | `galaxy-controls` | `noreply`, `noreply2`, `unrec`, `stale`, `touch-pending`, `touch-failed`, `cycle-pending`, `cycle-failed`, `cycle-refused`, `lock-pending`, `lock-failed` | mock :1088-1090 |
  | `galaxy-about` | `nofw`, `busy` | mock :1041, :1091 |

  **Add ids**: `add-scan` (Galaxy Buds Pro already paired: "Paired" and Open), `add-scan-unpaired`,
  and the other twenty-two `ADD_STATES` of mock :1099-1104 (`scan-all`, `scan-empty`, `bt-off`,
  `no-adapter`, `bt-unavailable`, `confirm-galaxy`, `confirm-audio`, `pairing`, `passkey-compare`,
  `passkey-enter`, `passkey-show`, `success`, `success-checking`, `success-nomatch`,
  `success-noinfo`, `fail-mismatch`, `fail-timeout`,
  `fail-rejected`, `fail-notmode-galaxy`, `fail-notmode-xm5`, `fail-notmode-other`,
  `cancelled`). Each is prefixed `add-`, and its target is `DEFAULT_TARGET` (mock :1105-1106).
- [ ] **Step 4: Check.** Each checklist row has an anchor, and each gap row number is unique:
  `grep -c '^| `' docs/galaxy-mock-checklist.md` prints the count above.
- [ ] **Step 5: Commit** `docs: Galaxy GUI and pairing interface requests, gaps, checklist`.

### Task 2: dc-api Galaxy truth fixes and `Brand::Samsung`

**Files:**
- Modify: `crates/dc-core/src/lib.rs` (or the file defining `Brand`): add `Samsung`
- Modify: `crates/dc-api/src/manager.rs` (`Kind::snapshot` sets `brand: Some(Brand::Samsung)`
  for Galaxy)
- Modify: `crates/dc-api/src/galaxy_snapshot.rs` (`NOT_PORTED`; unported readings)
- Modify: `crates/dc-api/src/snapshot.rs` (`make_stale` covers `galaxy`)
- Modify: `crates/dc-api/src/lib.rs` (re-export `NOT_PORTED`)
- Modify: `crates/dc-app/src/view/device.rs` (`brand_label` arm `Brand::Samsung => "Samsung"`,
  mock :516) and `crates/dc-cli/src/render.rs` (any exhaustive `Brand` match)
- Test: `crates/dc-api/src/snapshot.rs` (unit), `crates/dc-api/src/manager/galaxy_tests.rs`,
  `crates/dc-api/src/session/galaxy/tests/reads.rs`

**Interfaces:**
- Produces:
  - `Brand::Samsung`.
  - `pub const NOT_PORTED: &str = "not ported yet"`.
  - On a model without a session, every Galaxy reading and every battery part is
    `Reading::Unsupported { reason: NOT_PORTED }`. Wear entries are
    `PartReading { part, reading: Unsupported { NOT_PORTED } }`.
  - Not this task: on a live link with a session, before the first status, every reading is
    `Error(NotReadYet)`. PR #26 seeds that at session start and on `NotBusy` (review I3), and
    later tasks consume it.
  - `make_stale` turns every `Value` inside `galaxy` stale and leaves other readings alone.

- [ ] **Step 1: Failing tests:**
  - `make_stale_marks_galaxy_readings`: build a snapshot whose `galaxy` has
    `noise_control = Value(Confirmed(NoiseReduction), Live)` and
    `wear[0] = Value(Wearing, Live)`. After `make_stale(T)`, both are `Freshness::Stale { since: T }`,
    and `ambient_custom = Unsupported{..}` is unchanged.
  - `unported_model_readings_say_not_ported`: a Buds2 (`GalaxyModelId::Buds2`, a colour id in
    0x0139..=0x0141, derived-upstream `galaxyBudsDetector.js:20-78`) lists with
    `brand == Some(Brand::Samsung)`, `galaxy.noise_control == Unsupported { reason: NOT_PORTED }`
    and every battery part `Unsupported { NOT_PORTED }`.
  - `galaxy_brand_is_samsung` for the Buds Pro fixture `galaxy_buds_pro_init_derived.txt`.
- [ ] **Step 2: Run** `cargo nextest run -p dc-api galaxy make_stale`. Expected: the three FAIL.
- [ ] **Step 3: Implement.**
  - `make_stale` gets a visitor over `GalaxyReadings`. Reuse the per-reading helper the Galaxy
    session's Stale visitor in `session/galaxy/values.rs` uses; do not write a second copy.
  - `galaxy_unreadable` keeps its role for busy and gone links. A new `galaxy_not_ported(s, model)`
    applies `Why::Unsupported(NOT_PORTED)`.
- [ ] **Step 4: Run** the same command. Expected: PASS. Then run `cargo check -p dc-app -j 4` and
  `cargo check -p dc-cli -j 4`.
- [ ] **Step 5: Commit** `dc-api: Galaxy brand, not-ported reason, stale marking, not read yet`.

### Task 3: dc-app Galaxy scaffolding

**Files:**
- Modify: `crates/dc-app/src/route.rs`:
  - `SubPage` gains `GalaxyNoise`, `GalaxySound`, `GalaxyAmbient` and `GalaxyControls`. `About`
    is shared and dispatched by family.
  - `Route` gains `AddDevice`.
- Modify: `crates/dc-app/src/screens/mod.rs`:
  - `Intent::Add(crate::add::AddIntent)`.
  - `pub mod galaxy; pub mod galaxy_sub; pub mod add;`.
- Modify: `crates/dc-app/src/screens/shell.rs`:
  - Every exhaustive match over the new variants (`back_of`, `route_kind`, `bar_of`, screen
    dispatch). A Galaxy device page goes to `galaxy::show`, a Galaxy sub page (and About) to
    `galaxy_sub::show`.
  - The sidebar "Add device" button goes to `Route::AddDevice` (active style there).
  - `Intent::Add` is forwarded to `core.add`.
- Modify: `crates/dc-app/src/view/labels.rs` (`sub_title` for the new sub pages: "Noise Control",
  "Sound", "Ambient Sound", "Controls & Gestures", the More row titles at mock :1060-1063)
- Modify: `crates/dc-app/src/view/sub.rs` (`stale_since` arms)
- Modify: `crates/dc-app/src/core.rs`:
  - `pub add: crate::add::AddFlow`.
  - `AddFlow::enter(&manager)` and `AddFlow::leave()` are called when the route enters or leaves
    `AddDevice`.
  - `AddFlow::poll()` runs each frame.
- Modify: `crates/dc-app/src/lib.rs` (`mod add;`)
- Modify: `crates/dc-app/src/view/mod.rs` (`pub mod galaxy; pub mod add;`)
- Modify: `crates/dc-app/src/screens/mod.rs`, in addition to the above: `pub mod add_dialogs;`.
  `shell.rs` calls `add_dialogs::show(ctx, core, svgs, pal) -> Option<Intent>`
  (the signature of `confirm::show`) over the page on `Route::AddDevice`,
  in the same place `confirm::show` is called.
- Modify: `crates/dc-app/src/widgets/seg.rs` (a `galaxy` style flag: disabled segments at 0.4
  opacity, mock :372; a pending segment gets a 2 px dashed tone outline, mock :371, and stays at
  full opacity while disabled, mock :373; a `wrap` flag, mock :381)
- Modify: `crates/dc-app/src/widgets/modes.rs` (the same `galaxy` flag: while a Galaxy write
  waits, every mode button is disabled and the pending one keeps full opacity, mock :373, :677;
  XM4 drawing unchanged)
- Create:
  - `crates/dc-app/src/add.rs`: `AddFlow` and `AddIntent`, stub bodies. Task 12 owns them
    afterwards.
  - `crates/dc-app/src/screens/add.rs`: draws only the head, "Add a device" / "Put the device in
    pairing mode. Only devices you choose are paired." (mock :1154). Task 12 owns it afterwards.
  - `crates/dc-app/src/screens/add_dialogs.rs` (draws nothing) and `crates/dc-app/src/view/add.rs`
    (an empty module). Task 12 owns both afterwards.
  - `crates/dc-app/src/view/galaxy/mod.rs`: the shared view core, below.
  - `crates/dc-app/src/view/galaxy/{page,home,noise,ambient,sound,about,controls}.rs`: empty
    module stubs. Each is owned by the task named in its doc line.
  - `crates/dc-app/src/screens/galaxy.rs`: draws hero, banner, About and Forget, the `gs`
    fallback of mock :1041-1044. Task 4 owns it afterwards.
  - `crates/dc-app/src/screens/galaxy_sub/mod.rs`: the frame (banner, group helper `grp`, write
    line under a group, footnote); dispatch to `noise`, `ambient`, `sound`, `about` and
    `controls`. For a `gs` state, every sub page draws the device page's About group (mock :1076).
  - `crates/dc-app/src/screens/galaxy_sub/{noise,ambient,sound,about,controls}.rs`: stubs that
    draw the frame only.
  - `crates/dc-app/src/widgets/chips.rs`: toggle chips (mock :375-380): 28 px tall, radius 999,
    1 px `line` border. When pressed: a 22 % tone fill, a tone border and a leading "✓" at 11 px.
    A pending chip has a dashed outline offset 1. Disabled is 0.4.
  - `crates/dc-app/src/widgets/status_line.rs`: mock :385-386. Padding 10/20/0, 12 px, `text-2`,
    `red` when it is an error, an optional 14 px spinner and an optional "Try again" small button.
  - `crates/dc-app/tests/rig/galaxy.rs`: `GalaxyPlan::of(id)` and `all_galaxy_state_ids()`.
  - `crates/dc-app/tests/fixtures/gen_galaxy.py` and its `galaxy_mock_*_derived.txt` outputs.
  - `crates/dc-app/tests/galaxy_states.rs`.
- Test: `crates/dc-app/tests/galaxy_view.rs` (the view core) and `crates/dc-app/tests/galaxy_states.rs`

**Interfaces:**
- Consumes (Task 2): `Brand::Samsung`, `NOT_PORTED`, readings `NotReadYet` on a fresh link (PR #26).
- Produces (`view/galaxy/mod.rs`, all pure, no egui):
  - `pub enum GalaxyStatus { Ready, Unported, Busy, Connecting, Unread }` and
    `pub fn status(s: &DeviceSnapshot) -> Option<GalaxyStatus>`. `None` means the device is not
    Galaxy. The rules, from the `gs` logic at mock :976-986:
    - `Unported`: any reading is `Unsupported { NOT_PORTED }`.
    - `Busy`: the readings are `Error(ControlChannelBusy)`. `LinkState` has no busy variant
      (`crates/dc-core/src/link.rs`: `Connecting`, `Connected`, `Reconnecting`, `Lost`,
      `NotConnected`).
    - `Connecting`: `link == LinkState::Connecting` and nothing has been read.
    - `Unread`: `link == LinkState::NotConnected { last_seen: None }` and no reading is a
      `Value`.
    - Otherwise `Ready`.
  - `pub struct StatusCopy { pub part_note, pub fresh_text, pub fresh_short, pub nav_note:
    &'static str }` and `pub fn status_copy(GalaxyStatus) -> StatusCopy`. The four rows are
    copied from mock :980-983; `Ready` has none.
  - `pub enum Field { Mode, Anc, Amb, Eq, Detect, Tmo, OneBud, Lock, Dtap, Sidetone, Bal, Touch,
    Cycle, Custom }`.
    - `pub fn field_name(Field) -> &'static str` follows the GN table (mock :943-945).
    - `pub fn field_of(&GalaxySetting) -> Field` is exhaustive.
  - `pub fn value_label(&GalaxySetting) -> String` follows `gval` (mock :948-961), e.g.
    `AncLevel(1)` gives "level 1", `StereoBalance(16)` "16 of 32" and `TouchAndHold` "left noise
    control, right noise control". `Unknown(n)` gives "unrecognised value (n)".
  - `pub fn shown_setting(g: &GalaxyReadings, f: Field) -> Option<GalaxySetting>` returns the
    `shown()` value of that reading, as a setting.
  - `pub enum Cell<T> { Value(T), Unrecognised(u8), OutOfRange(i64), Missing(&'static str) }` and
    `pub fn cell<T>(r: &Reading<WriteState<T>>) -> Cell<T>`.
    - `Missing` carries "Not reported by this firmware" for `Unsupported{"not reported by this
      firmware"}` and "The earbuds did not answer" for `Error(NoReply)` (mock :1005-1011).
    - Other errors get the device page's own reasons (`not read yet`, and so on).
    - `Unrecognised` is built by each enum's `Unknown(n)`, via `cell_enum`. `OutOfRange` comes
      from `Error(InvalidValue{raw})`.
  - `pub fn unrecognised(n: u8) -> String` gives "Unrecognised value (n)", and
    `pub fn out_of_range(n: i64) -> String` gives "Out of range (n)" (mock :938).
  - `pub enum WriteLine { None, Waiting(String), NotConfirmed { text: String }, Refused(&'static
    str) }` and `pub fn write_line(s, g, writes_refusal, fields: &[Field]) -> WriteLine`:
    - `Waiting`: "Waiting for <name> to confirm <field>…" (ruling 5).
    - `NotConfirmed`: "<name> did not confirm <field>. Still <value_label(shown)>." The "Try
      again" button is drawn by the screen.
    - `Refused` for `OutOfRange` on `NoiseCycle`: "Each earbud needs at least one mode. Device
      Center did not send this change." (mock :1266).
    - `Field::Mode` returns `None`, because the mode uses the existing mode status (mock :1022).
  - `pub fn can_change(s, r, writes) -> bool` is `view::device::can_write` and no write is
    pending on the device. While any write waits, **every** control on every Galaxy page is
    disabled: segments, presets, chips, switches, sliders and the mode buttons (spec §4.1 at
    `ad7aa27`; mock :1012, :1032, :1236). The pending control keeps full opacity (mock :373).
- Produces (`add.rs`, signatures only; Task 12 fills the bodies):
  - `pub enum AddIntent { Pick(DeviceId), ConfirmPair, CancelConfirm, Answer(Answer),
    CancelPairing, BackToList, TryAgain, AddAnother, ShowAll, AudioOnly, Open(DeviceId) }`.
  - `pub struct AddFlow`, with `pub fn enter(&mut self, m: &DeviceManager)`,
    `pub fn leave(&mut self)`, `pub fn poll(&mut self)` and
    `pub fn apply(&mut self, i: AddIntent) -> Option<Route>`.
- Produces (rig): `GalaxyPlan { fixture, opts, steps, theme }`, the same shape as `Plan`, with
  `Rig::state(id)` accepting Galaxy ids. `all_galaxy_state_ids() -> Vec<String>` lists exactly
  the checklist's `galaxy-*` ids. How a variant is built:
  - data variants (`one-case` … `nofw`, `unported`, `ambient`, `off`) load their fixture;
  - `<field>-pending` (`mode`, `anc`, `amb`, `detect`, `custom`, `eq`, `bal`, `touch`, `cycle`,
    `lock`) makes that page's write against the never-answering ack, holding it;
  - `<field>-failed` does the same and advances the clock 5 s;
  - `cycle-refused` unticks the last mode on the right;
  - `stale` loads `base` and drops the link at 14:29; `reconnecting` drops it and holds the retry;
  - `forget` clicks "Forget This Device…";
  - `busy`, `connecting`, `unread` set the matching link state on an empty fixture.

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
    wear right 5), `invalid` (anc 4, balance 40), `nofw` (no `in 68`), `unported` (Buds2 colour
    id), `ambient`, `off`, and the write variants (a `0x42` ack that never answers, and one that
    answers with a different value).
  - `--check` mode fails on any byte difference. Each file carries `# provenance: derived-upstream`
    and its upstream line.
- [ ] **Step 2: Failing tests** in `tests/galaxy_view.rs`:
  - `status_of_each_link_case`: Busy, Connecting, Unread, Unported and Ready from the matching
    fixtures.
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
- [ ] **Step 3: Failing tests** in `tests/galaxy_states.rs`:
  - `the_rig_knows_exactly_the_galaxy_checklists_states` (the checklist's `galaxy-` rows ==
    `all_galaxy_state_ids()`).
  - `every_galaxy_state_builds` (`Rig::state(id)` for each id reaches its route without a panic).
  - `galaxy_fixtures_match_the_generator` (runs `python3 gen_galaxy.py --check`; skipped with a
    printed reason when `python3` is absent, as the XM4 fixture test does).
  - `shell_routes_galaxy_pages`: clicking the Galaxy sidebar row gives `Route::Device(id)`,
    drawn by `galaxy::show`. `Route::Sub(id, GalaxySound)` has the title capsule "Sound".
  - `add_device_button_opens_add_page`: it gives `Route::AddDevice`, the button is active, and
    the head reads "Add a device".
- [ ] **Step 4: Run** `cargo nextest run -p dc-app galaxy_view galaxy_states`. Expected: FAIL.
- [ ] **Step 5: Implement** the view core, widgets, stubs and rig. The `galaxy` flag of `seg.rs`
  must leave every existing `seg` drawing unchanged: the M2 snapshots must not move.
- [ ] **Step 6: Run** the same command plus `cargo nextest run -p dc-app --features snapshots`.
  Expected: PASS, and no existing snapshot changes.
- [ ] **Step 7: Commit** `dc-app: Galaxy routes, view core, chips and status line, rig and fixtures`.

### Task 4: Galaxy device page

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/page.rs` and `crates/dc-app/src/screens/galaxy.rs`
- Modify: `crates/dc-app/src/view/device.rs` (remove `settings_in_app`, `NOT_IN_APP_YET` and
  PR #26's "recognised, not supported yet" copy in the superseding commit; their only callers
  are the Galaxy paths this task replaces)
- Modify: `crates/dc-app/tests/galaxy.rs` (superseding commit, below)
- Test: `crates/dc-app/tests/galaxy_device.rs`

**Interfaces:**
- Consumes (Task 3): `status`, `status_copy`, `cell`, `write_line`, `can_change`, `widgets::seg`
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
  - `galaxy_values_after_shutdown_are_old` (Review Focus 1): after the manager shuts down, wear
    reads "· as of" and no control is enabled.
  - `amb_failed_still_current`: after 5 s with no confirming report, the line reads "Galaxy Buds
    Pro did not confirm ambient level. Still 2." with Try again (mock :1024, gval :952).
  - `nofw_about_dash`: `nofw` gives About firmware "—" with the sub line of mock :1042.
  - `forget_opens_the_confirm_dialog`: clicking Forget opens the dialog naming Galaxy Buds Pro
    (mock :891-894); nothing is sent until it is confirmed.
  - Snapshot `galaxy_device_states` over every `galaxy-device.*` id.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app galaxy_device`. Expected: FAIL.
- [ ] **Step 3: Implement** `page()` and `screens::galaxy::show`. The mode segment reuses the
  XM4's `widgets::modes` with labels Noise Cancelling, Ambient Sound and Off. The Pro has no
  Adaptive (spec §4.1), and an `Adaptive` reading on a Pro is drawn as the unknown-mode note.
- [ ] **Step 4: Run** it again, plus the snapshots. Expected: PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Buds Pro device page`.
- [ ] **Step 6: Superseding commit (rule E4).** PR #26 leaves two interim notices: "use the `dc`
  CLI" for models with a dc-api session (the Buds Pro) and "recognised, not supported yet" for
  Galaxy models without one. This commit replaces the interim tests in `tests/galaxy.rs`, as
  PR #26 leaves them, with two tests:
  - `galaxy_page_replaces_the_interim_notice`: the Buds Pro page shows "Listening mode" and
    neither notice.
  - `unported_galaxy_shows_the_mock_banner`: a Buds2 shows "Galaxy Buds2 support is not ported
    yet." (mock :1001) and no interim notice.

  It also removes `settings_in_app`, `NOT_IN_APP_YET` and the not-supported copy. The message
  says: "supersede the interim Galaxy notices (G49): the approved mock draws the page and the
  unported banner, mock :1001, :1040-1067, commit ad7aa27".

### Task 5: Galaxy on Home and in the sidebar

**Files:**
- Modify (owns): `crates/dc-app/src/view/galaxy/home.rs`, `crates/dc-app/src/view/home.rs`
  (Galaxy alert rows, the failed row's sub line, counts) and `crates/dc-app/src/view/nav.rs`
  (Galaxy nav note)
- Test: `crates/dc-app/tests/galaxy_home.rs`

**Interfaces:**
- Produces: `pub fn alerts(s: &DeviceSnapshot) -> Vec<AlertRow>`, using the `AlertRow` type
  `view::home` already uses. The rules, from mock :988-996:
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
  - Snapshot `galaxy_home_states` over `galaxy-home.*`.
- [ ] **Step 2: Run** `cargo nextest run -p dc-app galaxy_home home`. Expected: the new ones
  FAIL and the old ones PASS.
- [ ] **Step 3: Implement.** Battery cells on the card use the part note from `status_copy`
  ("not read", "not ported yet") when there is no value (spec §3, `batteries()` row).
- [ ] **Step 4: Run** it again. Expected: PASS. **Step 5: Commit** `dc-app: Galaxy on Home and in the sidebar`.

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
  - Snapshot over `galaxy-controls.*`.
- [ ] **Step 2: Run** FAIL. **Step 3: Implement.** **Step 4: Run** PASS.
- [ ] **Step 5: Commit** `dc-app: Galaxy Controls & Gestures`.

### Task 9: dc-transport scan types, FakeRadio and BlueZ scan

**Files:**
- Create:
  - `crates/dc-transport/src/radio.rs`: the types below.
  - `crates/dc-transport/src/fake_radio.rs`: `FakeRadio`.
  - `crates/dc-transport/src/bluez_scan.rs`: the BlueZ scan.
- Modify:
  - `crates/dc-transport/src/link.rs`: `Transport` gains `scan` and `pair` with default bodies.
  - `crates/dc-transport/src/lib.rs`: re-exports.
  - `crates/dc-transport/src/bluez.rs`: `scan` delegates to `bluez_scan`, and `pair` keeps the
    default until Task 10.
- Test: `crates/dc-transport/src/bluez_scan.rs` (pure `seen` filter unit tests) and
  `crates/dc-transport/tests/fake_radio.rs`

**Interfaces (produced, used by Tasks 10, 11 and 13):**
```rust
pub enum AdapterState { Ready, PoweredOff, NoAdapter, ServiceUnavailable { error: String }, NotOnThisPlatform }
pub struct Nearby { pub addr: BtAddr, pub name: Option<String>, pub class: Option<u32>,
                    pub uuids: Vec<Uuid128>, pub modalias: Option<String>, pub paired: bool }
pub enum ScanEvent { Adapter(AdapterState), Found(Nearby), Changed(Nearby), Gone(BtAddr) }
pub struct ScanSession { pub events: mpsc::Receiver<ScanEvent> /* bounded, 64 */ }  // Drop stops discovery
pub enum CodeKind { Pin, Passkey }
pub enum Prompt { ConfirmNumber { passkey: u32 }, EnterCode { kind: CodeKind }, ShowCode { code: String } }
pub enum Answer { Yes, No, Code(String) }
pub enum CancelReason { ByUser, CodesDidNotMatch }
pub enum PairError { TimedOut, Rejected, NotReached, AlreadyPaired, Cancelled { reason: CancelReason },
                     Busy, NotOnThisPlatform, Transport(String) }
pub struct Paired { pub connected: bool }
pub enum PairEvent { Prompt(Prompt), PromptEnded, BondedAfterCancel, Done(Result<Paired, PairError>),
                     ServicesResolved }   // after Done(Ok): BlueZ ServicesResolved turned true
pub struct PairSession { pub events: mpsc::Receiver<PairEvent> }
impl PairSession { pub fn answer(&self, a: Answer); pub fn cancel(&self); }
// Drop = cancel before Done; after Done(Ok), cancel and Drop only stop the model watch
// Transport (link.rs), additive:
fn scan(&self) -> BoxFuture<'_, ScanSession>;            // default: one Adapter(NotOnThisPlatform)
fn pair(&self, addr: BtAddr) -> BoxFuture<'_, Result<PairSession, PairError>>; // default: Err(NotOnThisPlatform)
```
- Adapter mapping (spec §5.1):
  - The `org.bluez` name is not owned (`ServiceUnknown`): `ServiceUnavailable { error: "the
    Bluetooth service did not answer" }` (mock :1159).
  - No `Adapter1`: `NoAdapter`.
  - `Powered == false` (including rfkill "off-blocked"): `PoweredOff`.
  - Otherwise `Ready`.
- The scan session watches the adapter. It emits `Adapter(..)` on each change and starts discovery
  (filter `transport: BrEdr`) whenever the adapter becomes `Ready`.
- `FakeRadio::new(script: RadioScript)` implements all of `Transport`:
  - `RadioScript { adapter: Vec<(u64, AdapterState)>, scan: Vec<(u64, ScanEvent)>,
    pairs: Vec<(BtAddr, PairScript)>, paired: Vec<PairedDevice> }`.
  - `PairScript { steps: Vec<(u64, PairStep)> }` with
    `PairStep { Prompt(Prompt), BondOnCancel, Done(Result<Paired, PairError>), ServicesResolved,
    Uuids(Vec<Uuid128>), Modalias(String) }`. The last two update the paired device's facts and
    emit `TransportEvent::Changed`, so a test can deliver UUIDs or the modalias late.
  - An `Answer::No` to `ConfirmNumber` ends with `Err(Cancelled{CodesDidNotMatch})`. A
    `Done(Ok)` adds the device to `paired_devices` (with the script's UUIDs and modalias) and
    emits `TransportEvent::Changed`.
  - `forget_calls() -> usize`, `open` returns `Err(NotConnected)`. Times are on the tokio clock.
  - It is used only by tests and the `dc-api` `testing` feature.

- [ ] **Step 1: Failing tests:**
  - `remembered_devices_are_not_listed_until_seen` (Review Focus 3): the pure `SeenFilter` gets
    the initial `DeviceAdded` for a remembered device with no RSSI, and emits nothing. A later
    RSSI property change gives `Found`.
  - `gone_removes_the_row`: `DeviceRemoved`, or the RSSI property removed, gives `Gone(addr)`.
  - `le_only_entries_are_ignored`: an entry with `AddressType::LeRandom` is never `Found`.
  - `default_transport_reports_not_on_this_platform`: `RecordedTransport::scan()` yields
    `Adapter(NotOnThisPlatform)`, and `pair()` gives `Err(NotOnThisPlatform)`.
  - `fake_radio_runs_its_script_on_the_paused_clock`.
  - `fake_radio_no_to_compare_is_codes_did_not_match`.
  - `fake_radio_lists_after_pairing`.
  - `dropping_the_scan_stops_it`: after the drop, the fake's `scanning()` is false within one tick.
- [ ] **Step 2: Run** `cargo nextest run -p dc-transport`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `bluez_scan` turns bluer `AdapterEvent`s and `DeviceProperty::Rssi` into the pure `SeenFilter`.
  - `class` comes from `Device::class()`.
  - The audio-looking rule (ruling 3) is in `dc-api`, not here.
  - No address or name is logged in full.
- [ ] **Step 4: Run** PASS; `cargo check -p dc-api -j 4` still builds, because the defaults
  cover the other impls.
- [ ] **Step 5: Commit** `dc-transport: scan session, pairing types, FakeRadio, BlueZ scan`.

### Task 10: dc-transport BlueZ agent and pair

**Files:**
- Create: `crates/dc-transport/src/bluez_pair.rs`
- Modify: `crates/dc-transport/src/bluez.rs` (`pair` delegates to it)
- Test: `crates/dc-transport/src/bluez_pair.rs` (unit: the error and prompt mapping as pure
  functions)

**Interfaces:**
- Consumes (Task 9): `Prompt`, `Answer`, `PairEvent`, `PairError`, `PairSession`.
- Produces:
  - `fn map_pair_error(e: &bluer::Error, we_cancelled: bool, we_said_no: bool) -> PairError`.
  - `fn prompt_of(req: AgentRequest) -> Option<Prompt>` (pure), with a private `enum
    AgentRequest { Confirmation { passkey: u32 }, Passkey, PinCode, DisplayPasskey { passkey: u32 },
    DisplayPinCode { code: String }, Authorization, AuthorizeService }` built from the bluer
    agent callbacks.
  - `BluezTransport::pair`, as follows:
    - It registers an `Agent` for the session, with `request_default: false`.
    - It calls `Device::pair()`. Dropping that future sends `CancelPairing`.
    - On `Ok`, it calls `set_trusted(true)` and then `connect()`, and reports
      `Paired { connected }`.
    - It emits `BondedAfterCancel` if `Paired` turns true after `cancel()` was called.
    - After `Done(Ok)`, the session keeps watching the device and emits `ServicesResolved` once
      `Device::is_services_resolved()` (bluer 0.17.4) is true. It may already be true at `Done`.
      It stops watching when the session is dropped.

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
    - `DisplayPasskey{passkey: 519047}` gives `ShowCode{"519047"}`, zero-padded to six digits.
    - `DisplayPinCode{"0000"}` gives `ShowCode{"0000"}`.
    - `RequestAuthorization` and `AuthorizeService` give `None`, and the agent answers `Rejected`.
  - `passkeys_are_never_logged`: drive the prompt mapping and the answer path under a
    `tracing` capture subscriber at TRACE. No captured line contains "482915", "519047" or the
    typed code.
- [ ] **Step 2: Run** `cargo nextest run -p dc-transport bluez_pair`. Expected: FAIL.
- [ ] **Step 3: Implement.** The agent forwards each request to the session's event channel and
  waits for `answer()`. A `Cancel` callback from BlueZ emits `PromptEnded`. The agent handle lives
  as long as the session. The bluer D-Bus timeout (120 s) is longer than dc-api's 60 s timer, so
  the timer always fires first.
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
  - `crates/dc-api/src/manager.rs` (`scan`, `pair`, delegating to the new modules).
  - `crates/dc-api/src/lib.rs` (re-exports).
  - `crates/dc-api/src/testing.rs` (`radio`, `start_on_radio`).
- Test: `crates/dc-protocol/src/hint.rs` (unit) and `crates/dc-api/tests/pairing.rs`

**Interfaces:**
- Consumes (Task 9): `Transport::scan`, `Transport::pair`, `FakeRadio`.
- Produces (`dc-protocol`): `pub enum NameMatch { Sony(&'static ModelEntry), Galaxy(&'static
  GalaxyModel) }` and `pub fn likely_model_by_name(name: &str) -> Option<NameMatch>`.
  - Galaxy matches only if the lowercase name contains "galaxy" (ruling 4), then
    `model_for_name`.
  - Sony matches by `SONY_MODELS` `name_rule`, in table order.
  - Galaxy is tried first.
- Produces (`dc-api`):
```rust
pub struct Hint { pub model: &'static str, pub brand: Brand, pub ported: bool }
pub fn likely_model_by_name(name: &str) -> Option<Hint>;     // ported: Sony always; Galaxy = has_session
pub struct NearbyRow { pub id: DeviceId, pub name: Option<String>, pub hint: Option<Hint>, pub paired: bool,
                       pub audio_looking: bool }   // ruling 3
pub enum AdapterView { Ready, PoweredOff, NoAdapter, ServiceUnavailable { error: String }, NotOnThisPlatform }
pub struct ScanView { pub adapter: AdapterView, pub rows: Vec<NearbyRow> }   // rows in first-seen order
pub struct Scan { .. }  impl Scan { pub fn view(&self) -> ScanView; pub async fn changed(&mut self) -> ScanView; }
impl DeviceManager { pub fn scan(&self) -> Scan; pub fn pair(&self, c: PairConfirmation) -> Pairing; }
pub const PAIR_EFFECT: &str = "Pairs it with this computer, marks it trusted and connects it. You can unpair it later.";
pub const PAIR_TIMEOUT: Duration = Duration::from_secs(60);
pub struct PairConfirmation { .. } impl PairConfirmation { pub fn shown(row: &NearbyRow, effect: &'static str) -> Self; }
pub enum Recognition { Checking, Model { name: &'static str, brand: Brand, ported: bool }, NoMatch }
// "Recognised as <brand label> <name>": the view's brand_label (Samsung, Sony) plus the table name
pub struct PairDone { pub device: DeviceId, pub recognised: Recognition }
pub enum PairFailure { TimedOut, Rejected, NotReached, AlreadyPaired, Cancelled { reason: CancelReason },
                       Busy, NotOnThisPlatform, Bluetooth { error: String } }
pub enum PairView { Starting, Pairing, Prompt(Prompt), Done(Result<PairDone, PairFailure>) }
pub struct Pairing { .. }
impl Pairing { pub fn view(&self) -> PairView; pub async fn changed(&mut self) -> PairView;
               pub fn answer(&self, a: Answer); pub fn cancel(&self); }
// Drop = cancel before Done; after Done(Ok), cancel and Drop only stop the model watch
pub use dc_transport::{Prompt, Answer, CodeKind, CancelReason};
// testing feature:
pub fn radio(script: RadioScript) -> Arc<FakeRadio>;  // re-exports RadioScript, PairScript, PairStep
```
- The rules:
  - Row ids are `DeviceId`s derived with the manager's id key, the same as for paired devices.
  - Every row seen in this scan is kept. `audio_looking` is true when the major class is
    Audio/Video (0x04) or the name has a hint (ruling 3); the app decides what to show.
  - `paired: true` rows come from `Nearby::paired`.
  - `pair()` on a `paired: true` row ends at once with `AlreadyPaired`, and the transport is not
    called.
  - `Done(Ok)` waits until the manager lists the device, with `recognised: Checking`. The
    `Pairing` task keeps running after `Done(Ok)` until the handle is dropped.
    - It stays `Checking` until the transport has sent `ServicesResolved` **and** `Kind::of` on
      the listed `PairedDevice` is no longer `NeedsModalias` (spec §4.2 7b at `ad7aa27`).
    - It then decides once: a `Galaxy` or `Sony*` kind gives `Model { name, brand, ported }`
      (`Brand::Samsung` or `Brand::Sony`), and
      `NotRecognised` gives `NoMatch`.
    - It re-checks on every `TransportEvent` for the device. It has no timer of its own: "not
      reported" belongs to the app (ruling 12).
  - The timer covers the whole attempt, prompts included, and stops at `Done`.
  - After `Done(Ok)`, nothing can unpair the device. `cancel()` and dropping the handle only
    stop the model watch. Only Forget removes the device.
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
    ported: true}`; "Galaxy Buds2" gives `ported: false`; Speaker 3C gives `None`.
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
    `Model{"Galaxy Buds Pro", ported: true}`. A speaker's UUIDs (A2DP only), then
    `ServicesResolved`, give `NoMatch`.
  - `sony_waits_for_the_modalias`: a Sony UUID plus `ServicesResolved` with no modalias stays
    `Checking`. A later `Modalias("…v054Cp0DF0…")` gives `Model{"WH-1000XM5", ..}`. That prefix is
    the XM5 entry's `modalias_prefix` (derived-upstream `deviceConfigs/WH-1000XM5.js`, c7d169b).
  - `no_timer_in_dc_api`: 120 s with no `ServicesResolved` is still `Checking`.
  - `compare_no_is_codes_did_not_match`.
  - `times_out_after_60_s`: advance 59.9 s and the view is still `Pairing`. At 60 s it is
    `Done(Err(TimedOut))`, and the transport session saw `cancel`.
  - `timeout_during_a_prompt_ends_it_and_leaves_no_bond` (Review Focus 5).
  - `cancel_after_bond_removes_the_half_made_bond` (Review Focus 2): with `BondOnCancel`,
    `forget_calls() == 1` and the result is `Cancelled{ByUser}`.
  - `an_already_paired_device_is_never_removed` (Review Focus 2): cancel on a `paired: true` row
    gives `forget_calls() == 0`.
  - `dropping_pairing_cancels` (before `Done`).
  - `dropping_after_success_keeps_the_bond`: `Done(Ok)` then drop gives `forget_calls() == 0`, and
    the device stays listed. The same holds for `cancel()` after `Done(Ok)`.
  - `not_on_this_platform`: a `RecordedTransport` manager scan gives `AdapterView::NotOnThisPlatform`.
- [ ] **Step 3: Run** `cargo nextest run -p dc-protocol hint` and
  `cargo nextest run -p dc-api --features testing pairing`. Expected: FAIL.
- [ ] **Step 4: Implement.** `scan.rs` and `pairing.rs` each run one task on the manager's
  runtime and publish through a `watch` channel. Dropping the handle closes the channel; the task
  sees that, then cancels or stops.
- [ ] **Step 5: Run** PASS; `cargo check -p dc-app -j 4`.
- [ ] **Step 6: Commit** `dc-api: name hint, scan and pairing sessions with confirmation and timeout`.

### Task 12: dc-app Add device flow

**Files:**
- Modify (owns): `crates/dc-app/src/add.rs` and `crates/dc-app/src/screens/add.rs`
- Modify (owns, after Task 3's stubs): `crates/dc-app/src/view/add.rs` (pure) and
  `crates/dc-app/src/screens/add_dialogs.rs` (the confirm and three passkey dialogs)
- Create:
  - `crates/dc-app/src/widgets/{tag,step_row,empty_state,passkey}.rs`.
  - `crates/dc-app/tests/rig/add.rs` (`all_add_state_ids`, radio scripts per state).
- Modify: `crates/dc-app/src/widgets/mod.rs` (`pub mod` lines for the four widgets only)
- Test: `crates/dc-app/tests/add.rs`

**Interfaces:**
- Consumes (Task 11): `Scan`, `ScanView`, `NearbyRow`, `Hint`, `PairConfirmation`,
  `PAIR_EFFECT`, `Pairing`, `PairView`, `PairFailure`, `Recognition`. Consumes (Task 3):
  `AddIntent`, `AddFlow` hooks, `Route::AddDevice`.
- Produces: `pub fn add_view(flow: &AddFlow) -> AddView` in `view/add.rs`, with
  `pub enum AddView { BtOff, NoAdapter, BtUnavailable { error: String }, NotOnThisPlatform,
  Scanning { rows: Vec<RowView>, all: bool, cancelled: Option<String> }, ScanEmpty, Confirm {
  target: Target, audio: bool }, Pairing { target: Target, waiting: Waiting }, Success { target:
  Target, model: &'static str, ported: bool }, Checking { target: Target }, NoMatch { target:
  Target }, NotReported { target: Target }, Failed { target: Target, why: FailWhy } }`. Prompts draw over `Pairing` as dialogs:
  `Waiting { Pairing, Compare(String), Enter { sony: bool }, Show(String) }`.
  - `RowView`:
    - the tag "Likely <model>" (`likely`), "Likely <model>" (`warn`, when not ported), "Not
      recognised", or "Not an audio device" (shown only with `all`, ruling 3);
    - the sub line, from mock :1109-1113 with the model name substituted;
    - the button "Pair" or "Pair as audio";
    - or the "Paired" tag (`ok`) with Open and the sub line "Already paired with this computer.
      It is in the sidebar."
  - `FailWhy { CodesDidNotMatch, TimedOut, Rejected, NotReached, Other(String) }`. `Busy`,
    `AlreadyPaired` and `Bluetooth` go to `Other`, with interim copy in gap G61.
  - `Tip` is keyed by the hint's model: Galaxy Buds Pro, WH-1000XM5, WH-1000XM4 (spec §4.2 tips
    table, derived-doc, read 2026-11-30), or other (mock :1116-1122).
- `AddFlow` rules:
  - `enter` starts a `Scan`; `leave` drops the scan and any `Pairing` (q12).
  - `ShowAll` and `AudioOnly` (two more `AddIntent` variants; Task 3 lists them) toggle `all`.
    The footnote button reads "Show all nearby", followed by "· other devices seen in this scan
    are hidden", or "Show audio devices only" (mock :1186-1188).
  - `pub const MODEL_NOT_REPORTED_AFTER: Duration = Duration::from_secs(15)`. The timer starts
    at `Done(Ok)` on the app clock. `Checking` before it fires gives `AddView::Checking`; after it
    fires, `NotReported`. A later `Model` or `NoMatch` replaces either (ruling 12).
  - `Pick` opens Confirm. `ConfirmPair` builds `PairConfirmation::shown(row, PAIR_EFFECT)` and
    calls `pair`.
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
    The audio variant has Model "Not recognised", Controls "None until it is recognised, normal
    audio device" and the button "Pair as Audio".
  - `cancel_on_confirm_sends_nothing`: radio `pair` calls == 0.
  - `pairing_progress_rows` (mock :1162-1166): "Found Galaxy Buds Pro", "Pairing with this
    computer…" / "Stops by itself after 60 seconds", "Connecting to read battery and settings",
    and the footnote "Cancelling stops the attempt and removes anything half-paired."
  - `compare_dialog_and_answers`: "Does this code match?" with 482 915. "They match" sends
    `Answer::Yes`; "They don't match" ends on the mismatch failure.
  - `enter_dialog_sony_hint_only_for_sony` (ruling 7).
  - `show_dialog_closes_itself` on `PromptEnded`.
  - `success_recognised`: "Paired with this computer" / "It is now in the sidebar", then
    "Recognised as Samsung Galaxy Buds Pro" / "Matched by the model information it reported.
    Controls are untested on hardware." "Open Galaxy Buds Pro" gives the device route.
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
- [ ] **Step 3: Implement.** Dialogs reuse `widgets::dialog`. The Bluetooth `dialog-icon bt` uses
  the `bt` path of mock :1124. The code field for EnterCode is a single-line `TextEdit` whose
  value is cleared on submit and never logged.
- [ ] **Step 4: Run** PASS. **Step 5: Commit** `dc-app: Add device — scan, confirm, pair, passkey, result`.

### Task 13: dc-cli `dc scan` and `dc pair`

**Files:**
- Modify: `crates/dc-cli/src/args.rs` (`Command::Scan { seconds: u64 = 10, all: bool }`,
  `Command::Pair { device: String }`)
- Modify: `crates/dc-cli/src/app.rs` (dispatch)
- Create: `crates/dc-cli/src/pair.rs` (scan and pair runners, facts block, prompts)
- Test: `crates/dc-cli/tests/pair.rs` (replay feature, `FakeRadio` via `dc-api` `testing`)

**Interfaces:**
- Consumes (Task 11): `scan`, `pair`, `PairConfirmation`, `PAIR_EFFECT`, `PairView`, `Hint`.
- Produces:
  - `dc scan` prints one line per row: `<id 8 hex>  <name>  <Likely … | Not recognised | Paired>`.
    It stops after `--seconds` or on Ctrl-C.
  - `dc pair <id prefix | exact name>` scans until the row appears (up to 10 s), then prints the
    facts:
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
    - Enter: "Enter the code for <name>:", with input not echoed.
    - Show: "Type this code on <name>: 519 047".
  - The result line uses the app's banner sentences without markup.
  - Exit codes: 0 when paired, 1 when pairing failed, 2 when refused (not a TTY, or answered no).

- [ ] **Step 1: Failing tests:**
  - `pair_refuses_without_a_terminal`: exit 2, stderr "dc pair needs a terminal to confirm;
    nothing was paired", radio `pair` calls == 0.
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
  - Use the existing pseudo-TTY test helper if there is one; otherwise a `--stdin-is-tty` hidden
    test flag under `cfg(feature = "replay")` (gap G65 if added).
- [ ] **Step 2: Run** `cargo nextest run -p dc-cli --features replay pair`. Expected: FAIL.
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
  - Stop `bluetooth.service` and check the empty state.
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
  The message says why the `forget_*` snapshots changed. Mark G38c closed in
  `docs/m2-mock-gaps.md`; Task 1 already added that wording, so this only flips its status.
