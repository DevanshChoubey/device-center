# Nothing and CMF — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dc` recognises every Nothing and CMF model upstream lists (19 names, 22 model ids). On
a connected device it shows battery (left, right, case, or one battery for headphones and the
neckband), firmware, noise control, EQ preset, enhanced bass, low latency, in-ear detection,
personalised ANC, spatial audio and multipoint, each only where the model has it, and changes
them. Every value carries its freshness. A change counts as applied only when the device reports
the new value. The app lists the device with battery and link state and says its settings are not
in the app yet (use `dc`), as Sony v2 does.

**Architecture:** Nothing follows the Galaxy path, with its own module at each layer.
- `dc-protocol::nothing` is pure: the model table and name rules, the frame codec
  (CRC-16/MODBUS and a streaming decoder), the messages and a `dc record` scrubber.
- `dc-transport` does not change. Nothing opens `LinkProfile::Rfcomm { service: NOTHING_UUID }`
  through the existing BlueZ Profile1 path.
- `dc-core` gets `Brand::Nothing` (one variant).
- `dc-api` gets a Nothing session (`session/nothing*`), `Kind::Nothing`, `SessionKind::Nothing`,
  one snapshot field (`nothing`) and one `Setting` variant (`Setting::Nothing`).
- `dc-cli` gets a nested `dc set <device> nothing <setting> <value>` subcommand and status lines,
  in new files.
- `dc-app` gets no new screen: brand arms, a model-label helper and a test.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 (one module per family, `encode` plus a stateful `Decoder`, model tables as data,
  `Unknown { id, len }` for unknown messages)
- §5.4 (writes)
- §6 (unit, proptest and fuzz tests)
- §8 M6 (brands after Galaxy)

Rules: `docs/engineering-rules.md`. Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/nothingBuds/{nothingBudsConfig,nothingBudsDevice,nothingBudsSocket}.js`
- `src/lib/devices/nothingBuds/deviceConfigs/*.js` (19 files)
- `src/lib/devices/deviceUtils.js` (`isValidByte`, `booleanFromByte`, :9-22)
- `src/preferences/devices/nothingBuds/configureWindow.js` (value ranges and labels)
- `src/lib/notifier.js:31` (the upstream brand label "Nothing / CMF")

Read-only clone at `/media/devansh/Experiment/playground/upstream/BudsLink` (already at
`c7d169b`). Otherwise clone that commit into a scratch directory outside the repo.

**Builds on:** `main` at `c9a8ba1`. Work on the branch `brand-nothing` (integration branch; one
PR per task into it).

**Parallel work:** ten other brand plans land in the same crates at the same time. Every shared
file gets small, additive edits only (a variant, an arm, a `mod` line, a table row). The brand's
code lives in its own files.

## Models covered

All 22 ids in `nothingBudsConfig.js:26-49`, in that list order (the name-fallback order). Names
are upstream's, verbatim (`deviceConfigs/<File>.js`, `name`).

| # | Model (upstream name) | Id | Config file | Battery |
| :-- | :--- | :--- | :--- | :--- |
| 1 | CMF Buds 2 Plus | B184 | `CMFBuds2Plus.js` | L, R, case |
| 2 | CMF Buds Pro 2 | B172 | `CMFBudsPro2.js` | L, R, case |
| 3 | CMF Buds Pro 2 | B187 | `CMFBudsPro2.js` | L, R, case |
| 4 | CMF Buds 2a | B185 | `CMFBuds2a.js` | L, R, case |
| 5 | CMF Buds 2 | B179 | `CMFBuds2.js` | L, R, case |
| 6 | Buds Pro | B163 | `NothingBudsPro.js` | L, R, case |
| 7 | CMF Buds | B168 | `CMFBuds.js` | L, R, case |
| 8 | CMF Buds Neo | B193 | `CMFBudsNeo.js` | L, R, case |
| 9 | CMF Headphone Pro | B175 | `CMFHeadphonePro.js` | single |
| 10 | Neckband Pro | B164 | `CMFNeckbandPro.js` | single |
| 11 | Nothing Headphone (1) | B170 | `NothingHeadphone1.js` | single |
| 12 | Nothing Ear (a) | B162 | `NothingEarA.js` | L, R, case |
| 13 | Nothing Ear (a) | B183 | `NothingEarA.js` | L, R, case |
| 14 | Nothing Ear (open) | B174 | `NothingEarOpen.js` | L, R, case |
| 15 | Nothing Ear (3a) | B190 | `NothingEar3a.js` | L, R, case |
| 16 | Nothing Ear (3) | B173 | `NothingEar3.js` | L, R, case |
| 17 | Ear (2) | B155 | `NothingEar2.js` | L, R, case |
| 18 | Nothing ear (1) | B181 | `NothingEar1.js` | L, R, case |
| 19 | Ear (Stick) | B157 | `NothingEarStick.js` | L, R, case |
| 20 | Nothing Ear | B171 | `NothingEar.js` | L, R, case |
| 21 | Nothing Headphone (a) | B198 | `NothingHeadphoneA.js` | single |
| 22 | Nothing Headphone (a) | B186 | `NothingHeadphoneA.js` | single |

The implementer checks each config file name against the upstream tree before citing it; the
`model` table is keyed by id, so a file-name slip changes no behaviour.

## Not in this plan (upstream has it; left out on purpose)

- **Custom EQ bands** (C044/F041/4044). The payload is IEEE float32, and floats are banned in
  library crates (Global Constraints). `Custom` can still be *selected* as a preset where the
  model lists it; its bands are not read or written. Follow-up needs a fixed-point design.
- **Gestures** (C018/F003/4018). Per-model slot tables, and upstream's write sends an undefined
  `buttonId` for new slots (`nothingBudsSocket.js` gesture setter). Follow-up with a
  derived-upstream table per model.
- **Ring / find my buds** (F002, `ringLegacy`) and **ear-fit test** (F014/E00D). Ring is a
  sensitive action under rule A4 and can be loud in the ear; the fit test plays tones in the ear.
  No confirmation design exists for either. No encoder is written.
- **Dual-connection device list and connect/disconnect** (C028/F01B/4028/E00E). The payload holds
  host Bluetooth addresses and names; reading it buys nothing the CLI needs today. Not requested;
  masked by the scrubber if a device pushes it.
- **Serial number** (C006/4006): never requested (privacy). Masked by the scrubber.
- **UTC time set** (F00A): upstream writes the host clock to the device on every connect unless
  `noUTCTimeUpdate`. That is an unasked change to the device; we never send it (call 4).
- **ANC configuration** (C01D): upstream sends it but never parses the reply.
- **Spatial head tracking, immersive modes, auto power off** (`spatialHeadTracking`,
  `spatialimmersiveModes`, `autoPowerOff`): config flags only; upstream's socket has no code for
  them. Nothing to port.
- **LED case colours** (C017/F00D/4017): upstream feature for Ear (1) only, cosmetic; follow-up.
- **App settings screens:** mock first. The app shows battery, link and "settings are not in the
  app yet".
- **Windows and macOS transports:** unchanged; the existing `Unsupported` path applies.

## Interface requests

**Transport: none.** Nothing uses a vendor RFCOMM service UUID
`aeac4a03-dff5-498f-843a-34487cf133eb` (`nothingBudsDevice.js:16-21`), opened through the existing
`LinkProfile::Rfcomm { service }` and BlueZ Profile1 path. Windows and macOS are unchanged.

Public interface changes to `dc-protocol`, `dc-api` and `dc-core` (rule C8 rows in
`docs/interface-requests.md`, added by the task that makes them):
- `dc-core`: `Brand::Nothing` (Task 1).
- `dc-protocol`: module `nothing` (`models`, `frame`, `message`, `scrub`) and `NOTHING_UUID`
  (Tasks 2-5); `NameMatch::Nothing` in `hint.rs` (Task 6).
- `dc-api`: `DeviceSnapshot.nothing: Option<NothingReadings>`, `Setting::Nothing(NothingSetting)`,
  and the re-exported Nothing value types (Task 6).

## Shared files

Every shared file this plan touches, with the kind of edit. Nothing else outside the brand's own
files is changed.

| File | Task | Edit |
| :--- | :--- | :--- |
| `crates/dc-core/src/device.rs` | 1 | `Brand::Nothing` variant |
| `crates/dc-app/src/view/add.rs` | 1 | `Brand::Nothing` arms (art, tone) at the existing brand matches |
| `crates/dc-app/src/view/device.rs` | 1 | `brand_label` arm; `model_label` uses the new helper |
| `crates/dc-cli/src/pair.rs` | 1 | `brand_label` arm |
| `crates/dc-protocol/src/lib.rs` | 2 | `pub mod nothing;` |
| `fuzz/Cargo.toml` | 3 | one `[[bin]]` for `nothing_frame` |
| `crates/dc-protocol/src/hint.rs` | 6 | `NameMatch::Nothing` variant and one call in the name matcher |
| `crates/dc-api/src/frames.rs` | 5 | `TapScrubber::Nothing` variant and one selection arm |
| `crates/dc-api/src/lib.rs` | 6 | re-exports |
| `crates/dc-api/src/snapshot.rs` | 6 | `nothing` field, `Setting::Nothing`, `make_stale` arm |
| `crates/dc-api/src/manager.rs` | 6 | `Kind::Nothing`, arms in `of`, `unreadable`, `snapshot` |
| `crates/dc-api/src/manager/supervisor.rs` | 6 | `SessionKind::Nothing`, arms in `profile`, `run`, `unreadable` |
| `crates/dc-api/src/session/mod.rs` | 6, 7 | `mod nothing;`; the session may set `model`/`class`/`parts` after connect (Task 7) |
| `crates/dc-api/src/session/sony_v1/write.rs` | 6 | `Setting::Nothing(_)` refusal arm |
| `crates/dc-api/src/session/galaxy/write.rs` | 6 | `Setting::Nothing(_)` refusal arm (~:388) |
| `crates/dc-api/src/testing.rs` | 6 | a Nothing model name in the `model` header presents the Nothing UUID |
| `crates/dc-api/src/scan.rs` | 6 | `NameMatch::Nothing` arm → `Support::CliOnly` hint |
| `crates/dc-api/src/pairing.rs` | 6 | `Kind::Nothing` arm in `recognise` |
| `crates/dc-app/src/view/galaxy/page.rs` | 6 | `Setting::Nothing(_)` arm in the exhaustive match (:307-319) |
| `crates/dc-cli/src/args.rs` | 9 | `Change::Nothing { #[command(subcommand)] change: NothingChange }` |
| `crates/dc-cli/src/main.rs` | 9 | arms at :303 (setting) and :366 (confirmed value) |
| `crates/dc-cli/src/render.rs` | 9 | one call into `render_nothing` beside the galaxy branch (:255) |
| `crates/dc-cli/src/select.rs` | 9 | `nothing_settled` beside `galaxy_settled` |
| `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md` | 11 | rows |
| `docs/interface-requests.md` | 1, 2-6 | rows |
| `docs/m1-follow-ups.md`, `docs/m2-mock-gaps.md` | 10, 11 | rows |
| `CHANGELOG.md` | 11 | "Unreleased" entry |

## Parallelism and execution order

```
T1 (Brand)      T2 (models)     T3 (frame codec)
   |               |   \            |      \
   |               |    T4 (messages, needs T2+T3)
   |               |        |       T5 (scrubber, needs T3)
   +-------+-------+--------+
           T6 (dc-api wiring, needs T1, T2, T4)
           T7 (session init and reads, needs T6; fixture uses T3+T4)
           /          \
   T8 (writes)     T10 (app check, needs T7)
       |               |
   T9 (CLI, needs T8)  |
       +-------+-------+
           T11 (docs, needs T9, T10; T5 merged)
           T12 (owner hardware check, needs T11)
```

- Wave 1, in parallel: **T1, T2, T3**.
- Wave 2: **T4** (after T2, T3) and **T5** (after T3).
- Wave 3: **T6** (after T1, T2, T4).
- Wave 4: **T7**.
- Wave 5, in parallel: **T8** and **T10**.
- Wave 6: **T9**. Then **T11**, then **T12**.

## Calls made in this plan (owner to check)

1. **EQ preset GET direction (deviation; first hardware item).**
   - Upstream `_getEqPreset` (`nothingBudsSocket.js:580-585`) sends EQ_GET `0xC01F` when the model
     has `eqListeningModeType` and LISTENING_MODE_GET `0xC050` otherwise.
   - Upstream's parser (`:218-225`) and setter (`:605-621`) pair them the other way:
     `eqListeningModeType` models read `0x4050` and write `0xF01D`; the others read `0x401F` and
     write `0xF010`.
   - We follow the parser and setter: GET `0xC050` on `eqListeningModeType` models, `0xC01F`
     otherwise. One of upstream's two paths has to be wrong; the parser and setter agree with
     each other, so we side with them.
   - **Risk:** if upstream's GET is the right one, our EQ reads get no reply (`NoReply`), and
     writes still confirm through the 0x401F/0x4050 notify. T12 step 1 checks this first.
   - A deviation row in `docs/upstream-sync.md`.
2. **How a write is confirmed.** Send the SET once, then the matching GET once. The write is
   `Confirmed` only if, within 5 s, a reply to that GET, a push (E001/E003/E006) or a state
   message (`0x7051` bass, `0x7040` latency) reports exactly the requested value. Otherwise
   `NotConfirmed`, never re-sent. One write in flight at a time. An empty reply to the SET is not
   confirmation (it carries no value).
3. **Model after connect.** Detection is by the vendor UUID alone (upstream has no
   pre-connect id). Before connect we know the model only by name (upstream's name rules); the
   session then asks the device (`0xC01C`), and the id it reports wins over the name. Neither id
   nor name → every reading `Error(ModelNotRecognised)` and the link stays idle (no traffic, no
   reopen loop).
4. **Never set the device clock.** Upstream sends `UTC_TIME_SET` (F00A) at every connect. We do
   not: it is a device change the user did not ask for. If a model turns out to need it (T12
   step 3), a later plan adds it as an explicit `dc set` action.
5. **Multipoint on reboot models is read-only.** Models with `dualConnectionReboot: true`
   (CMF Buds Pro 2, CMF Buds, Neckband Pro, Nothing Ear (3a), Ear (2)) reboot when multipoint
   changes; a reboot drops the link and cannot be confirmed by a read. `dc set … multipoint` is
   refused on them before a byte is sent, with the reason. Upstream never reads this flag.
6. **Bass range.** Upstream's slider is fixed to 1..=5 (`configureWindow.js:322-334`) even where
   `bassEnhanceLevel` is 3 (Nothing Headphone (a)). We allow `1..=min(5, bassEnhanceLevel)` and
   refuse larger levels before sending (deviation).
7. **Name rules.** Upstream matches names with case-sensitive "ends with" regexes. The Ear (3a)
   pattern `/^.*Nothing Ear (3a)$/` has unescaped parentheses (a capture group), so it matches
   "Nothing Ear 3a", not "Nothing Ear (3a)". We match the literal suffix "Nothing Ear (3a)"
   (deviation). A name-only scan hint additionally needs the name to contain "Nothing" or "CMF",
   or to start with "Ear (", so "Pixel Buds Pro" never hints "Buds Pro".
8. **Checksum.** Upstream computes a CRC on writes but never checks one on reads. We verify it
   when the frame says it has one (`control & 0x20`), drop bad frames with a typed error and
   resync on the next `0x55` (deviation). T12 step 2 checks real frames pass.
9. **Brand label.** `Brand::Nothing` with label "Nothing". CMF is Nothing's sub-brand and model
   names already carry "CMF". Model names already starting with the label ("Nothing Ear (a)") are
   shown without it repeated.
10. **CLI shape.** `dc set <device> nothing <setting> <value>` is nested so that eleven brands'
    flattened setting names never collide in clap. Sony and Galaxy keep their flat names.

## Global Constraints

- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public
  item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- No new dependencies. No change to `dc-transport`. `dc-core` gets only `Brand::Nothing`.
- Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()`, never an
  address, a name or a serial number. No raw frames in logs unless `--trace-frames`.
- Every expected value in a test carries a provenance comment:
  `// derived-upstream: <file>:<lines or function>, c7d169b` (add ", computed by hand from the
  algorithm (independent script)" for hand-computed bytes), `// derived-doc: <url>, <date>`, or
  `// observed: …`. Never our own output. The frame bytes below were computed by an independent
  Python script from upstream's encoder (`nothingBudsSocket.js:104-121`) and the CRC table
  (`nothingBudsConfig.js:137-178`); device-side control bytes (`60 01`) are copied from the
  encoder and are not observed.
- No derived-upstream test uses a message type upstream does not have (for example, no `0x700F`).
- Test addresses `02:00:00:xx:xx:xx`; test names fictional ("Studio Cans", "Pocket Buds"); test
  serials fictional (`SH10ABCDEF`).
- A write counts as applied only on device confirmation (call 2). It is never re-sent, and never
  built from a stale or unknown value.
- Ported files start with a header naming the upstream file(s) and `c7d169b`. Deviations go in
  `docs/upstream-sync.md`.
- Shared files get additive edits only (see Shared files).
- Gates before every commit (CI runs the full set on each PR): `cargo fmt --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`.
- New behaviour starts with a failing test, committed before the code that makes it pass. Never
  delete, ignore or loosen a test.
- Commits signed off (`git commit -s`), with no co-author trailer.

## Review Focus

1. **Model resolved after connect.** A name match before connect is replaced by the id the device
   reports; an unknown id falls back to the name; neither leaves every reading
   `Error(ModelNotRecognised)` with no further traffic. Owner: Task 7
   `reported_id_beats_name`, `unknown_id_falls_back_to_name`, `no_id_no_name_is_not_recognised`.
2. **Per-model byte tables.** Noise and EQ bytes differ by model (Ear (Stick) uses `0x01` for
   off; Buds Pro's "high" is `0x01`, CMF LMT models put Dirac at `0x00` or `0x07`). A byte not in
   the model's table is `Unknown(raw)`, never another mode. Owner: Task 2
   `every_model_matches_upstream_caps`, Task 4 `noise_byte_is_read_per_model`.
3. **Battery parts absent from a frame** are `Error(NotReported)`, never 0%; a single-battery
   device never shows L/R/case. Owner: Task 4 `absent_part_is_not_reported`,
   `single_battery_has_no_buds`.
4. **CRC and framing.** Bad CRC, a length beyond the buffer cap and garbage between frames:
   typed errors and resync, never a panic. Owner: Task 3 `bad_crc_is_rejected_and_resyncs`,
   fuzz `nothing_frame`.
5. **Scrubber.** A recording with a serial, a host address in either byte order or a host name in
   a dual-connection frame scrubs to none of them; unknown types are zeroed and the CRC re-encoded.
   Owner: Task 5 `serial_and_host_list_are_masked`, `unknown_payload_is_zeroed_and_crc_valid`.
6. **Old value in the reply** or no reply: `NotConfirmed`, old value shown, nothing re-sent.
   Owner: Task 8 `old_value_in_reply_is_not_confirmed`, `no_reply_is_not_confirmed_and_not_resent`.

---

### Task 1: `Brand::Nothing` and brand labels (no dependencies)

**Files:**
- Modify: `crates/dc-core/src/device.rs` (one variant, documented "Nothing (Nothing and CMF)")
- Modify: `crates/dc-app/src/view/add.rs` (brand arms near :105, :116-139, :666, :1044)
- Modify: `crates/dc-app/src/view/device.rs` (`brand_label`, `model_label`)
- Modify: `crates/dc-cli/src/pair.rs` (`brand_label` arm, :182)
- Test: `device.rs` (dc-app) tests, `pair.rs` tests

**Interfaces:**
- Produces: `Brand::Nothing`. `brand_label(Brand::Nothing) == "Nothing"` in app and CLI.
- Produces, in `dc-app/src/view/device.rs`:
  `fn brand_model_label(brand: Brand, model: &str) -> String`. It returns `model` alone when it
  already starts with the brand label followed by a space (case-insensitive), otherwise
  `"{brand} {model}"`. Use it at every place that formats `"{brand} {model}"` today (four sites;
  `grep -n '"{} {}"' crates/dc-app/src/view` to find them).
- `add.rs`: tone `ToneKind::Neutral`; art Headphones when the model name contains "Headphone",
  Earbuds otherwise (the neckband uses Earbuds).

- [ ] **Step 1: Write failing tests:**
  - `brand_label_nothing` (app and CLI): `"Nothing"`.
  - `model_label_does_not_repeat_brand`: `(Nothing, "Nothing Ear (a)")` → `"Nothing Ear (a)"`;
    `(Nothing, "CMF Buds 2")` → `"Nothing CMF Buds 2"`; `(Nothing, "nothing ear (1)")` →
    `"nothing ear (1)"`; `(Sony, "WH-1000XM4")` → `"Sony WH-1000XM4"` (unchanged).
  - `nothing_headphone_art_is_headphones`: "Nothing Headphone (1)" → Headphones;
    "CMF Buds Pro 2" → Earbuds.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates; interface-requests row for
  `Brand::Nothing`.
- [ ] **Step 5:** Commit `dc-core: Brand::Nothing; app and CLI brand labels`.

### Task 2: Nothing model table, caps and name rules (no dependencies)

**Files:**
- Create: `crates/dc-protocol/src/nothing/mod.rs`, `crates/dc-protocol/src/nothing/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (one line: `pub mod nothing;`)
- Test: `models.rs` tests

**Interfaces:**
- `pub const NOTHING_UUID: Uuid128` = `aeac4a03-dff5-498f-843a-34487cf133eb`
  (`nothingBudsDevice.js:16-21`).
- `pub enum BatteryLayout { Buds, Single }` (Buds = L, R, case; `nothingBudsSocket.js:456-500`).
- `pub enum NoiseMode { Off, Transparency, NoiseCancelling, AncLow, AncMid, AncHigh, AncAdaptive }`
  and `pub struct NoiseTable(pub &'static [(u8, NoiseMode)])` with
  `fn mode(&self, raw: u8) -> Option<NoiseMode>` and `fn raw(&self, NoiseMode) -> Option<u8>`.
  Empty table = no noise control.
- `pub enum EqPreset { Balanced, Voice, MoreTreble, MoreBass, Custom, Advanced, Dirac, Pop, Rock, Electronic, EnhanceVocals, Classical }`
  and `pub struct EqTable(pub &'static [(u8, EqPreset)])`, same two methods.
- `pub struct NothingCaps`, one field per upstream flag used by the socket, each documented with
  its upstream name: `eq_listening_mode_type: bool` (`eqListeningModeType`),
  `enhanced_bass: Option<u8>` (`bassEnhance` + `bassEnhanceLevel`), `personalized_anc: bool`,
  `in_ear_detection: bool` (`inEar`), `low_latency: bool`, `spatial_audio: bool`,
  `dual_connection: bool`, `dual_connection_reboot: bool`, `no_utc_time_update: bool`
  (recorded only; call 4).
- `pub struct NothingModel { pub id: u16, pub name: &'static str, pub battery: BatteryLayout, pub noise: NoiseTable, pub eq: EqTable, pub caps: NothingCaps, name_suffix: &'static str }`.
- `pub static NOTHING_MODELS: [NothingModel; 22]`, in `nothingBudsConfig.js:26-49` order.
- `pub fn model_by_id(id: u16) -> Option<&'static NothingModel>`.
- `pub fn model_by_name(name: &str) -> Option<&'static NothingModel>`: the first model in list
  order whose suffix the name ends with (case-sensitive), as `nothingBudsSocket.js:335-356`.
- `pub fn is_nothing(uuids: &[Uuid128]) -> bool`.
- `pub fn hint_by_name(name: &str) -> Option<&'static NothingModel>`: `model_by_name` gated by
  call 7 (name contains "Nothing" or "CMF", or starts with "Ear (").

Byte tables (cite the config file per row in the test):
- Level models (B184, B172, B187, B179, B175, B164, B170, B162, B183, B190, B155, B171, B198,
  B186): high `01`, mid `02`, low `03`, adaptive `04`, off `05`, transparency `07`.
- Buds Pro B163: high `01`, mid `02`, low `03`, off `05`, transparency `07` (no adaptive).
- Ear (1) B181: high `01`, low `03`, off `05`, transparency `07`.
- Single-NC models: CMF Buds 2a B185, CMF Buds B168, CMF Buds Neo B193: NC `04`, off `05`,
  transparency `07`. Ear (Stick) B157: off **`01`**, NC `04` (transparency only if its config
  lists it).
- Ear (3) B173: per its config file (levels, adaptive).
- Ear (open) B174: no noise control (empty table).
- EQ: non-LMT models balanced `00`, voice `01`, more treble `02`, more bass `03`, custom `05`,
  advanced `06` where the config lists `advance` (Ear (1) has no custom). LMT models
  (`eqListeningModeType`) use their own table; CMF Buds 2 Plus: rock `01`, electronic `02`,
  pop `03`, enhance vocals `04`, classical `05`, custom `06`, no Dirac; CMF Buds 2a Dirac `07`;
  other LMT models Dirac `00`. Copy each table from its config file.

- [ ] **Step 1: Write failing tests,** each with a provenance comment:
  - `nothing_ear_entry_is_translated`: B171 caps match `deviceConfigs/NothingEar.js` (advance,
    bass, levels + adaptive, personalised ANC, in-ear, latency, dual without reboot).
  - `cmf_buds_pro_2_entry_is_translated`: B172 matches `CMFBudsPro2.js` (LMT with Dirac `00`,
    bass, reboot `true`, spatial).
  - `every_model_matches_upstream_caps`: a table of all 22 ids, one config file per row.
  - `duplicate_ids_share_caps`: B172 = B187, B162 = B183, B198 = B186 (except `id`).
  - `ear_stick_off_is_0x01`: `NoiseTable::mode(0x01) == Some(Off)` for B157, `Some(AncHigh)` for
    B171.
  - `model_by_id_table`: `0xB171` → "Nothing Ear"; `0xB999` → `None`.
  - `name_fallback_order`: "Pocket Nothing Ear (a)" → B162 (first of the two); "CMF Buds Pro 2" →
    B172; "CMF Buds 2" → B179 (not B184); "Nothing Ear (3a)" → B190 (call 7); "Nothing Ear 3a" →
    `None`; "nothing ear (a)" → `None` (case-sensitive).
  - `hint_needs_brand_word`: "Pixel Buds Pro" → `None`; "Buds Pro" → `None`;
    "Nothing Buds Pro" → B163; "Ear (2)" → B155.
  - `uuid_detection`: `is_nothing(&[NOTHING_UUID])`; SPP UUID alone → `false`.
- [ ] **Step 2:** `cargo nextest run -p dc-protocol nothing` → FAIL.
- [ ] **Step 3:** Implement, with the upstream header.
- [ ] **Step 4:** PASS; gates; interface-requests row for `dc-protocol::nothing::models`.
- [ ] **Step 5:** Commit `dc-protocol: Nothing model table, caps and name rules`.

### Task 3: Nothing frame codec (no dependencies)

**Files:**
- Create: `crates/dc-protocol/src/nothing/frame.rs`
- Create: `fuzz/fuzz_targets/nothing_frame.rs`; modify `fuzz/Cargo.toml` (one `[[bin]]`)
- Test: `frame.rs` tests and proptests

**Interfaces:**
- `pub fn crc16(bytes: &[u8]) -> u16`: CRC-16/MODBUS (init `0xFFFF`, reflected poly `0xA001`, no
  xorout), as upstream's table `nothingBudsConfig.js:137-178` ("crc16Ansi").
- `pub struct Frame { pub control: u16, pub kind: u16, pub seq: u8, pub payload: Vec<u8> }`.
- `pub fn encode(kind: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError>`:
  `55 60 01 kindLo kindHi lenLo lenHi seq payload crcLo crcHi` (`nothingBudsSocket.js:14-16,
  104-121`). Payload over the cap → `FrameError::TooLong`.
- `pub fn next_seq(seq: u8) -> u8`: `1..=250` cycle; `next_seq(250) == 1`, start at 1
  (`nothingBudsSocket.js:55-102`).
- `pub struct Decoder` with `push(&mut self, bytes: &[u8])` and
  `next(&mut self) -> Option<Result<Frame, FrameError>>`. Control = bytes[1..3] LE; a CRC follows
  iff `control & 0x20`; length is the 16-bit LE at [5..7] (upstream reads only [5]; we read both);
  total frame capped at 1500 bytes (upstream clears its buffer beyond 1500, `:137-173`).
- `pub enum FrameError { BadCrc { kind, expected, found }, TooLong { len }, ... }`
  (`thiserror`). After any error the decoder drops one byte and resyncs on the next `0x55`.

- [ ] **Step 1: Write failing tests** (all `// derived-upstream: nothingBudsSocket.js:104-121,
  nothingBudsConfig.js:137-178, c7d169b, computed by hand from the algorithm (independent
  script)` unless noted):
  - `crc_check_value`: `crc16(b"123456789") == 0x4B37`
    (`// derived-doc: https://reveng.sourceforge.io/crc-catalogue/16.htm#crc.cat.crc-16-modbus,
    2026-11-30`).
  - `crc_table_head`: the first eight table entries `0000 C0C1 C181 0140 C301 03C0 0280 C241`
    (`nothingBudsConfig.js:137-138`).
  - `encode_init_frames`: `encode(0xC001, 1, &[])` = `55 60 01 01 c0 00 00 01 24 df`;
    `encode(0xF001, 2, &[])` = `55 60 01 01 f0 00 00 02 6b de`;
    `encode(0xC01C, 3, &[])` = `55 60 01 1c c0 00 00 03 49 1c`.
  - `encode_anc_set`: `encode(0xF00F, 0x0d, &[1, 1, 0])` = `55 60 01 0f f0 03 00 0d 01 01 00 fa 87`.
  - `decode_battery_reply`: `55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80` → kind `0x4007`,
    seq 4, payload `03 02 48 03 41 04 a8`.
  - `decode_without_crc`: control `0x0140` (no `0x20`): `55 40 01 07 40 03 00 04 01 06 50` →
    kind `0x4007`, payload `01 06 50`.
  - `bad_crc_is_rejected_and_resyncs`: the battery reply with its last byte `80` → `81`, then the
    firmware reply `55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25`: one `BadCrc`, then the
    firmware frame.
  - `split_and_joined_chunks`: the frames above fed byte by byte and all at once give the same
    frames.
  - `garbage_before_frame_is_skipped`: `00 ff 12` before a frame.
  - `oversize_length_is_rejected`: a header announcing length 1500 → `TooLong`, then resync.
  - `seq_wraps_at_250`: `next_seq(249) == 250`, `next_seq(250) == 1`.
  - proptest `encode_decode_round_trip` (any kind, seq, payload ≤ 64 bytes).
  - proptest `decoder_never_panics` on arbitrary bytes.
- [ ] **Step 2:** FAIL. **Step 3:** Implement, with the upstream header; fuzz target feeds
  arbitrary bytes into `Decoder`.
- [ ] **Step 4:** PASS; gates; `cargo +nightly fuzz build nothing_frame` (CI builds fuzz targets).
- [ ] **Step 5:** Commit `dc-protocol: Nothing frame codec (CRC-16/MODBUS)`.

### Task 4: Nothing messages (needs T2, T3)

**Files:**
- Create: `crates/dc-protocol/src/nothing/message.rs`
- Test: `message.rs` tests

**Interfaces:**
- `pub mod kind` with one `pub const` per type used here (`nothingBudsConfig.js:51-135`):
  `PROTOCOL_GET 0xC001`, `PROTOCOL_SET 0xF001`, `MODEL_GET 0xC01C`/`MODEL_RET 0x401C`,
  `BATTERY_GET 0xC007`/`BATTERY_RET 0x4007`/`BATTERY_PUSH 0xE001`,
  `FIRMWARE_GET 0xC042`/`FIRMWARE_RET 0x4042`, `ANC_GET 0xC01E`/`ANC_RET 0x401E`/`ANC_PUSH 0xE003`/
  `ANC_SET 0xF00F`, `PERSONALIZED_ANC_GET 0xC020`/`_SET 0xF011`/`_RET 0x4020`,
  `EQ_GET 0xC01F`/`EQ_SET 0xF010`/`EQ_RET 0x401F`, `LISTENING_MODE_GET 0xC050`/`_SET 0xF01D`/
  `_RET 0x4050`, `BASS_GET 0xC04E`/`_SET 0xF051`/`_RET 0x404E`/`_STATE 0x7051`,
  `LATENCY_GET 0xC041`/`_SET 0xF040`/`_RET 0x4041`/`_STATE 0x7040`,
  `IN_EAR_GET 0xC00E`/`_SET 0xF004`/`_RET 0x400E`, `SPATIAL_GET 0xC04F`/`_SET 0xF052`/`_RET 0x404F`,
  `DUAL_GET 0xC027`/`_SET 0xF01A`/`_RET 0x4027`/`_PUSH 0xE006`, and, for the scrubber only,
  `SERIAL_RET 0x4006`, `DUAL_DEVICES_RET 0x4028`, `DUAL_DEVICES_PUSH 0xE00E`,
  `DUAL_DEVICES_SET 0xF01B`.
- `pub enum Request { Protocol, ProtocolSet, Model, Battery, Firmware, Anc, PersonalizedAnc, Eq { listening_mode: bool }, Bass, Latency, InEar, Spatial, Dual, SetAnc(u8), SetPersonalizedAnc(bool), SetEq { listening_mode: bool, raw: u8 }, SetBass { on: bool, level: u8 }, SetLatency(bool), SetInEar(bool), SetSpatial(bool), SetDual(bool) }`
  with `fn kind(&self) -> u16`, `fn payload(&self) -> Vec<u8>` and
  `fn reply_kind(&self) -> u16` (= `kind & 0x7FFF`).
  Payloads: `SetAnc(m)` `[01 m 00]`; `SetEq` `[raw 00]`; `SetBass` `[on, level*2]`;
  `SetLatency` `[01 00]` on / `[02 00]` off; `SetInEar` `[01 01 en]`; `SetPersonalizedAnc`,
  `SetSpatial`, `SetDual` `[en]` (socket setters, `:580-760`).
- `pub enum Message { Model(u16), Battery(Vec<(Part, BatteryLevel)>), Firmware(String), Anc(u8), PersonalizedAnc(bool), Eq(u8), Bass { on: bool, level: u8 }, Latency(bool), InEar(bool), Spatial(bool), Dual(bool), Ack { kind: u16 }, Unknown { kind: u16, len: usize } }`
  and `pub fn decode(frame: &Frame) -> Result<Message, MessageError>`.
- `pub enum Part { Left, Right, Case, Single }` (ids `02 03 04 06`); `pub struct BatteryLevel { pub percent: u8, pub charging: bool }`.
- Decoding rules (upstream `_parseMessage`, `:200-500`; `isValidByte`/`booleanFromByte`,
  `deviceUtils.js:9-22`):
  - Model: `payload[1] << 8 | payload[0]` (`:358-377`).
  - Battery: exact length `1 + 2n` with `n = payload[0]`; level `& 0x7F`, charging `& 0x80`;
    unknown part id → `MessageError::UnknownPart`; level > 100 → `MessageError::InvalidValue`.
  - Firmware: ASCII; non-ASCII → `InvalidValue`.
  - ANC: `payload[1]` (raw byte; mapping per model in dc-api).
  - Bass: `[on, raw]`; odd `raw` → `InvalidValue`; level `raw / 2`.
  - Latency: `payload[0]` `01` → on, `00`/`02` → off, else `InvalidValue`; length ≥ 2 for
    `0x7040` (`:400-410`).
  - In-ear: `payload[2]`; booleans `00`/`01`, else `InvalidValue` (upstream drops invalid bytes).
  - Spatial, dual, personalised ANC: `payload[0]` as boolean.
  - EQ (`0x401F` or `0x4050`): `payload[0]` raw.
  - Too short → `MessageError::TooShort { kind, len }`.
  - `0x4001`, `0x7001` and other unlisted types → `Unknown { kind, len }` (no decoder upstream).

- [ ] **Step 1: Write failing tests** (frame bytes from the independent script; provenance as
  Task 3 plus the parser lines):
  - `model_reply`: `55 60 01 1c 40 02 00 03 71 b1 b4 7d` → `Model(0xB171)`; `… 99 b9 fb bb` →
    `Model(0xB999)`.
  - `battery_reply_buds`: `55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80` → L 72 not
    charging, R 65 not charging, case 40 charging.
  - `battery_push_two_parts`: `55 60 01 01 e0 05 00 21 02 02 47 03 41 1d e0` → L 71, R 65 only.
  - `battery_single`: `55 40 01 07 40 03 00 04 01 06 50` → Single 80%.
  - `battery_wrong_length_is_error`: count 3 with 2 pairs → `TooShort`.
  - `firmware_reply`: `55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25` → `"2.0.9.98"`.
  - `anc_reply_and_push`: `55 60 01 1e 40 03 00 0a 01 07 00 89 58` → `Anc(0x07)`;
    `55 60 01 03 e0 03 00 22 01 03 00 e2 a7` → `Anc(0x03)`;
    `55 60 01 1e 40 03 00 0e 01 01 00 8b c8` → `Anc(0x01)`.
  - `eq_replies`: `55 60 01 1f 40 01 00 05 03 9e 46` → `Eq(3)`;
    `55 60 01 50 40 01 00 05 00 d0 78` → `Eq(0)`.
  - `in_ear_reply`: `55 60 01 0e 40 03 00 07 01 01 01 48 98` → `InEar(true)`.
  - `latency_reply`: `55 60 01 41 40 01 00 08 02 56 68` → `Latency(false)`.
  - `personalized_anc_reply`: `55 60 01 20 40 01 00 09 00 de 48` → `PersonalizedAnc(false)`.
  - `bass_reply_and_state`: `55 60 01 4e 40 02 00 0b 01 06 23 cc` → `Bass { on: true, level: 3 }`;
    `55 60 01 51 70 02 00 0d 01 08 a9 38` → `Bass { on: true, level: 4 }`.
  - `dual_reply`: `55 60 01 27 40 01 00 0c 01 1d 6f` → `Dual(true)`.
  - `unknown_type`: `55 60 01 99 40 03 00 32 01 02 03 8e ef` → `Unknown { kind: 0x4099, len: 3 }`.
  - `request_bytes`: with `encode(req.kind(), 0x0d, &req.payload())`:
    `SetAnc(0x07)` → `55 60 01 0f f0 03 00 0d 01 07 00 f9 27`;
    `SetEq { listening_mode: false, raw: 1 }` → `55 60 01 10 f0 02 00 0d 01 00 e6 3a`;
    `SetEq { listening_mode: true, raw: 1 }` → `55 60 01 1d f0 02 00 0d 01 00 3a fa`;
    `SetBass { on: true, level: 4 }` → `55 60 01 51 f0 02 00 0d 01 08 b6 f8`;
    `SetLatency(true)` → `55 60 01 40 f0 02 00 0d 01 00 b6 3f`;
    `SetLatency(false)` → `55 60 01 40 f0 02 00 0d 02 00 b6 cf`;
    `SetInEar(false)` → `55 60 01 04 f0 03 00 0d 01 01 00 bb 34`;
    `SetPersonalizedAnc(true)` → `55 60 01 11 f0 01 00 0d 01 58 b3`;
    `SetSpatial(true)` → `55 60 01 52 f0 01 00 0d 01 56 40`;
    `SetDual(false)` → `55 60 01 1a f0 01 00 0d 00 98 08`.
  - `eq_get_follows_parser` (call 1): `Request::Eq { listening_mode: true }.kind() == 0xC050`
    (`55 60 01 50 c0 00 00 05 d8 d0` at seq 5); `listening_mode: false` → `0xC01F`
    (`55 60 01 1f c0 00 00 05 8d 1e`). Comment cites both upstream sites and the deviation.
  - `reply_kind_masks_high_bit`: `0xC01E` → `0x401E`, `0xF051` → `0x7051`.
  - `noise_byte_is_read_per_model`: with Task 2 tables, raw `0x01` is `AncHigh` on B171 and `Off`
    on B157; raw `0x06` is `None` (→ `Unknown(6)` in dc-api) everywhere.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates; interface-requests row.
- [ ] **Step 5:** Commit `dc-protocol: Nothing messages`.

### Task 5: Nothing scrubber and `dc record` (needs T3)

**Files:**
- Create: `crates/dc-protocol/src/nothing/scrub.rs`
- Modify: `crates/dc-api/src/frames.rs` (`TapScrubber::Nothing` and one arm in `Tap::open`:
  selected when the link's service is `NOTHING_UUID`)
- Test: `scrub.rs` tests, one `frames.rs` test

**Interfaces:**
- `pub struct NothingScrubber` with the same shape as the Galaxy scrubber
  (`fn new(address: [u8; 6], name: Option<&str>) -> Self`, `fn scrub(&mut self, dir, bytes) -> Vec<u8>`,
  `fn unmasked(&self) -> usize`). It decodes frames with `Decoder`, then:
  - masks the whole payload of `0x4006` (serial), `0x4028`, `0xE00E`, `0xF01B` (host MACs and
    names);
  - zeroes payloads of kinds not in `message::kind`;
  - masks the device address (both byte orders) and name anywhere else;
  - re-encodes the CRC when the frame had one; bytes that do not frame are zeroed.

- [ ] **Step 1: Write failing tests** (frames from the independent script):
  - `serial_and_host_list_are_masked`: serial frame
    `55 60 01 06 40 0f 00 30 01 31 2c 34 2c 53 48 31 30 41 42 43 44 45 46 fc c7` (fictional
    serial "SH10ABCDEF") and dual-devices frame
    `55 60 01 28 40 10 00 31 00 00 01 01 02 00 00 00 00 07 05 50 68 6f 6e 65 78 82`
    (host `02:00:00:00:00:07`, name "Phone"): the output contains neither the serial, the address
    in either order, nor "Phone".
  - `unknown_payload_is_zeroed_and_crc_valid`: `55 60 01 99 40 03 00 32 01 02 03 8e ef` → payload
    `00 00 00`, and the output decodes with a valid CRC.
  - `known_frames_pass_unchanged`: the battery reply and firmware reply are byte-identical.
  - `address_in_both_orders_is_masked` inside an otherwise known payload.
  - `frames.rs`: `nothing_service_picks_nothing_scrubber`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Nothing scrubber for dc record`.

### Task 6: dc-api Nothing wiring and snapshot (needs T1, T2, T4)

**Files:**
- Create: `crates/dc-api/src/nothing_snapshot.rs` (the reading types; keeps `snapshot.rs` edits
  to one field and one variant)
- Create: `crates/dc-api/src/session/nothing/mod.rs` (stub `run_nothing` that returns
  `SessionEnd { initialised: false }`; Task 7 fills it)
- Modify (additive): `manager.rs`, `manager/supervisor.rs`, `snapshot.rs`, `session/mod.rs`
  (`mod nothing;`), `session/sony_v1/write.rs`, `session/galaxy/write.rs`, `testing.rs`,
  `scan.rs`, `pairing.rs`, `lib.rs`; `crates/dc-protocol/src/hint.rs`;
  `crates/dc-app/src/view/galaxy/page.rs`.

**Interfaces:**
- `nothing_snapshot.rs`:
  - `pub enum NothingNoise { Off, Transparency, NoiseCancelling, AncLow, AncMid, AncHigh, AncAdaptive, Unknown(u8) }`.
  - `pub enum NothingEq { Balanced, Voice, MoreTreble, MoreBass, Custom, Advanced, Dirac, Pop, Rock, Electronic, EnhanceVocals, Classical, Unknown(u8) }`.
  - `pub struct EnhancedBass { pub enabled: bool, pub level: u8 }`.
  - `pub struct NothingReadings { pub model_id: Reading<String>, pub noise_control: Reading<WriteState<NothingNoise>>, pub personalized_anc: Reading<WriteState<bool>>, pub eq_preset: Reading<WriteState<NothingEq>>, pub enhanced_bass: Reading<WriteState<EnhancedBass>>, pub low_latency: Reading<WriteState<bool>>, pub in_ear_detection: Reading<WriteState<bool>>, pub spatial_audio: Reading<WriteState<bool>>, pub multipoint: Reading<WriteState<bool>> }`.
    A capability the model lacks is `Unsupported { reason: "<model> has no <feature>" }`.
  - `pub enum NothingSetting { NoiseControl(NothingNoise), PersonalizedAnc(bool), EqPreset(NothingEq), EnhancedBass(EnhancedBass), LowLatency(bool), InEarDetection(bool), SpatialAudio(bool), Multipoint(bool) }`.
- `snapshot.rs`: `pub nothing: Option<NothingReadings>` on `DeviceSnapshot`; `Setting::Nothing(NothingSetting)`;
  `make_stale` visits `nothing`.
- `manager.rs`: `Kind::Nothing { by_name: Option<&'static NothingModel>, profile: Uuid128 }`.
  `Kind::of` tries Galaxy, then Nothing (`is_nothing(uuids)`), then `match_device`. Before
  connect `Kind::snapshot` sets brand `Nothing`, `settings: SettingsSupport::CliOnly`, and the
  by-name model's name, class and parts (or model `None`).
- `supervisor.rs`: `SessionKind::Nothing { by_name, profile }`; `profile()` →
  `LinkProfile::Rfcomm { service: NOTHING_UUID }`; `run()` → `session::nothing::run_nothing`;
  `unreadable()` sets every `nothing` reading and battery/firmware to the error.
- `sony_v1/write.rs`, `galaxy/write.rs`, `galaxy/page.rs`: `Setting::Nothing(_)` → the existing
  "not this device's setting" refusal.
- `hint.rs`: `NameMatch::Nothing(&'static NothingModel)` from `hint_by_name`; `scan.rs` maps it to
  `Support::CliOnly`; `pairing.rs` `recognise`: `Kind::Nothing` → `Recognition::Model { name: by_name.map(|m| m.name).unwrap_or(NOTHING_DEVICE), brand: Brand::Nothing, support: CliOnly }`
  with `const NOTHING_DEVICE: &str = "device"`.
- `testing.rs`: a `model` header naming a Nothing model (for example `Nothing Ear`) presents the
  device with `NOTHING_UUID` and that name; document it in the module header list.

- [ ] **Step 1: Write failing tests:**
  - `nothing_uuid_is_nothing_kind` (manager): `NOTHING_UUID` with name "Nothing Ear (a)" →
    `Kind::Nothing { by_name: Some(B162) }`; with name "Studio Cans" → `by_name: None`; never
    `NeedsModalias`.
  - `nothing_before_connect_snapshot`: brand `Nothing`, settings `CliOnly`, model "Nothing Ear (a)",
    parts L/R/case; for "Nothing Headphone (1)" one part.
  - `nothing_profile_is_vendor_rfcomm` (supervisor).
  - `galaxy_and_sony_refuse_nothing_setting`.
  - `scan_hints_nothing_cli_only`: "Nothing Ear (2)"-style names hint CLI-only; "Pixel Buds Pro"
    does not hint Nothing.
  - `pairing_recognises_nothing`: name and `CliOnly`; unknown name → `"device"`.
  - `replay_header_presents_nothing_uuid` (testing).
  - `make_stale_marks_nothing_readings`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement (exhaustive matches only).
- [ ] **Step 4:** PASS; gates; interface-requests rows for `DeviceSnapshot.nothing`,
  `Setting::Nothing` and `NameMatch::Nothing`.
- [ ] **Step 5:** Commit `dc-api: Nothing kind, snapshot field and wiring`.

### Task 7: Nothing session — init and reads (needs T6; T3, T4)

**Files:**
- Create: `crates/dc-api/src/session/nothing/{mod,init,read}.rs`
- Create: `crates/dc-api/tests/fixtures/nothing_ear_init_derived.txt`
- Create: `crates/dc-api/tests/nothing_replay.rs`
- Modify: `crates/dc-api/src/session/mod.rs` (the session may set `model`, `class` and `parts`
  after connect; one helper, documented)

**Behaviour:**
- Init, one request in flight, each waiting up to 2 s for its reply kind (seq is checked in T12,
  not relied on): `C001`, `F001`, `C01C`. The model is `model_by_id(reported)`, else
  `by_name`, else every reading `Error(ModelNotRecognised)` and the session idles until the link
  drops (call 3). Then, each only if the model has it: battery `C007`, EQ GET (call 1), firmware
  `C042`, in-ear `C00E`, latency `C041`, personalised ANC `C020`, ANC `C01E`, bass `C04E`,
  spatial `C04F`, dual `C027`. Never sent: `C006`, `F00A`, `C018`, `C01D`, `C028`.
- No reply in 2 s → that reading `Error(NoReply)`; init goes on. A late reply still applies.
- Freshness: a reply to our GET is `Snapshot`; a push (`E001`, `E003`, `E006`) is `Live`; a link
  drop makes every value `Stale` (existing `make_stale`).
- Battery: a part absent from a frame → `Error(NotReported)` (upstream shows absent as
  disconnected); a bud or case at 0 → `Error(NotReported)`; single at 0 → 0%.
- Noise byte → `NothingNoise` via the model's table; not in the table → `Unknown(raw)`.
- `model_id` reading: `"B171"` (uppercase hex), `Snapshot`.

**Fixture** `nothing_ear_init_derived.txt` (headers `provenance: derived-upstream`,
`upstream: nothingBudsSocket.js:275-333,456-500, c7d169b, computed by hand from the algorithm
(independent script)`, `model: Nothing Ear`, `address: 02:00:00:00:00:21`, `name: Pocket Buds`,
`note: device control bytes copied from the host encoder; not observed`). Lines, in order:

```
0 out 55 60 01 01 c0 00 00 01 24 df
0 out 55 60 01 01 f0 00 00 02 6b de
0 out 55 60 01 1c c0 00 00 03 49 1c
20 in 55 60 01 1c 40 02 00 03 71 b1 b4 7d
20 out 55 60 01 07 c0 00 00 04 6c dc
40 in 55 60 01 07 40 07 00 04 03 02 48 03 41 04 a8 26 80
40 out 55 60 01 1f c0 00 00 05 8d 1e
60 in 55 60 01 1f 40 01 00 05 03 9e 46
60 out 55 60 01 42 c0 00 00 06 20 d2
80 in 55 60 01 42 40 08 00 06 32 2e 30 2e 39 2e 39 38 06 25
80 out 55 60 01 0e c0 00 00 07 f0 dc
100 in 55 60 01 0e 40 03 00 07 01 01 01 48 98
100 out 55 60 01 41 c0 00 00 08 e5 16
120 in 55 60 01 41 40 01 00 08 02 56 68
120 out 55 60 01 20 c0 00 00 09 99 1e
140 in 55 60 01 20 40 01 00 09 00 de 48
140 out 55 60 01 1e c0 00 00 0a f0 da
160 in 55 60 01 1e 40 03 00 0a 01 07 00 89 58
160 out 55 60 01 4e c0 00 00 0b f1 16
180 in 55 60 01 4e 40 02 00 0b 01 06 23 cc
180 out 55 60 01 27 c0 00 00 0c ec dd
200 in 55 60 01 27 40 01 00 0c 01 1d 6f
400 in 55 60 01 01 e0 05 00 21 02 02 47 03 41 1d e0
500 in 55 60 01 03 e0 03 00 22 01 03 00 e2 a7
```

(The Nothing Ear has no spatial audio, so no `C04F`; the implementer checks every cap against
`NothingEar.js` and drops or adds lines to match before committing.)

- [ ] **Step 1: Write failing tests** (`nothing_replay.rs`, against the fixture):
  - `init_sends_upstream_order_without_private_requests`: the `out` lines are exactly the
    fixture's; no `C006`, `F00A`, `C018`, `C01D`, `C028`.
  - `init_reads`: model "Nothing Ear", `model_id` "B171"; battery L 72, R 65, case 40 charging
    (`Snapshot`); firmware "2.0.9.98"; EQ `MoreBass`; in-ear on; latency off; personalised ANC
    off; noise `Transparency`; bass on, level 3; multipoint on; spatial `Unsupported`.
  - `battery_push_is_live_and_case_not_reported`: after 400 ms L 71, R 65 `Live`, case
    `Error(NotReported)`.
  - `anc_push_is_live`: after 500 ms noise `AncLow` `Live`.
  - `reported_id_beats_name`: same fixture with header `name: CMF Buds 2` → model "Nothing Ear".
  - `unknown_id_falls_back_to_name`: the model reply replaced by
    `55 60 01 1c 40 02 00 03 99 b9 fb bb` and name "Nothing Ear (a)" → model "Nothing Ear (a)".
  - `no_id_no_name_is_not_recognised`: unknown id, name "Studio Cans" → every reading
    `Error(ModelNotRecognised)`; no `out` after `C01C`.
  - `no_reply_is_no_reply`: drop the latency reply → latency `Error(NoReply)`, later readings
    still read.
  - `link_drop_makes_nothing_stale` (`disconnect-at-ms: 300`).
  - `dc --replay` of the fixture prints battery and the Nothing lines (smoke test in dc-cli once
    T9 lands; here only the snapshot).
- [ ] **Step 2:** FAIL. **Step 3:** Implement, with the upstream header.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Nothing session init and reads`.

### Task 8: Nothing session — confirmed writes (needs T7)

**Files:**
- Create: `crates/dc-api/src/session/nothing/write.rs`
- Create: `crates/dc-api/tests/fixtures/nothing_ear_writes_derived.txt` (init lines from Task 7,
  then the write exchanges below; same headers)
- Test: `nothing_replay.rs`

**Behaviour (call 2):** refuse before sending when: the model lacks the feature; the value is not
in the model's table (`Unknown(_)` is never written; `Advanced` is never written, as upstream's UI
offers it but the device sets it); bass level outside `1..=min(5, level cap)` (call 6); multipoint
on a reboot model (call 5); another write is in flight; the current value is not fresh. Then send
the SET once, the matching GET once, and wait 5 s for a reply, push or `0x7051`/`0x7040` that
reports the requested value.

- [ ] **Step 1: Write failing tests,** frames from the independent script:
  - `anc_write_confirmed_by_reply`: out `55 60 01 0f f0 03 00 0d 01 01 00 fa 87`, out
    `55 60 01 1e c0 00 00 0e f1 19`, in `55 60 01 1e 40 03 00 0e 01 01 00 8b c8` → `Confirmed`,
    noise `AncHigh`.
  - `bass_write_confirmed_by_state`: out `55 60 01 51 f0 02 00 0d 01 08 b6 f8`, in
    `55 60 01 51 70 02 00 0d 01 08 a9 38` → `Confirmed`, bass on level 4.
  - `old_value_in_reply_is_not_confirmed`: set ANC high, reply still `07` → `NotConfirmed`, noise
    `Transparency`, no second SET.
  - `no_reply_is_not_confirmed_and_not_resent`: after 5 s, `NotConfirmed`; exactly one SET out.
  - `eq_write_uses_model_table`: on a `CMF Buds 2 Plus` fixture variant, `Rock` →
    `55 60 01 1d f0 02 00 0d 01 00 3a fa`.
  - `refusals_send_nothing`: noise `AncAdaptive` on Buds Pro (B163); spatial on Nothing Ear;
    multipoint on CMF Buds Pro 2; bass level 4 on Nothing Headphone (a); `Advanced`; a second
    write while one is pending; any write while the reading is `Stale`. Each returns a typed
    refusal and no `out` line.
  - `latency_on_bytes`: `55 60 01 40 f0 02 00 0d 01 00 b6 3f`; `in_ear_off_bytes`:
    `55 60 01 04 f0 03 00 0d 01 01 00 bb 34`; `multipoint_off_bytes` (Nothing Ear):
    `55 60 01 1a f0 01 00 0d 00 98 08`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: Nothing confirmed writes`.

### Task 9: CLI (needs T8)

**Files:**
- Create: `crates/dc-cli/src/args_nothing.rs`, `crates/dc-cli/src/render_nothing.rs`
- Modify (additive): `args.rs`, `main.rs` (:303, :366), `render.rs` (:255), `select.rs`
- Test: CLI tests against the Task 7 and Task 8 fixtures (`dc --replay`)

**Interfaces:**
- `dc set <device> nothing noise <off|transparency|anc|anc-low|anc-mid|anc-high|adaptive>`,
  `… nothing eq <balanced|voice|more-treble|more-bass|custom|dirac|pop|rock|electronic|enhance-vocals|classical>`,
  `… nothing bass <off|1..5>`, `… nothing latency <on|off>`, `… nothing in-ear <on|off>`,
  `… nothing personalized-anc <on|off>`, `… nothing spatial <on|off>`,
  `… nothing multipoint <on|off>`.
- A value the model does not have is refused by `dc` before the call, listing the model's values.
- `dc status` prints, after battery and firmware, one line per Nothing reading that is not
  `Unsupported`, with freshness (`read …`, `live`, `stale`), as the Galaxy renderer does.
- No sensitive actions are exposed (ring, fit test and factory reset are not ported), so no
  confirmation prompt is added.

- [ ] **Step 1: Write failing tests:** `status_shows_nothing_lines` (replay of Task 7 fixture:
  "Noise control: Transparency (read)", "EQ: More bass (read)", "Enhanced bass: on, level 3",
  "Battery: L 72%, R 65%, case 40% charging"), `set_nothing_noise_confirmed` (Task 8 fixture),
  `set_unknown_value_lists_choices` ("adaptive" on Buds Pro), `set_nothing_on_sony_is_refused`,
  `help_lists_nothing_subcommand`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc: Nothing status and set`.

### Task 10: app lists Nothing devices without settings (needs T7)

**Files:**
- Test only (unless a test fails): `crates/dc-app/src/view/device.rs` / `home.rs` tests
- Modify: `docs/m2-mock-gaps.md` (one row, the G66 pattern: Nothing settings screens not mocked)

- [ ] **Step 1: Write tests:** `nothing_device_shows_battery_and_link` (snapshot from the Task 7
  replay: battery L/R/case, connected), `nothing_device_says_settings_not_in_app` (shows
  `NOT_IN_APP_YET` and the `dc` hint; `mode_line` empty), `nothing_label_not_doubled`
  ("Nothing Ear", not "Nothing Nothing Ear").
- [ ] **Step 2:** If any fails, fix in the smallest shared-list change and note it in the PR.
- [ ] **Step 3:** Gates. **Step 4:** Commit `dc-app: list Nothing devices; settings in dc`.

### Task 11: docs (needs T9, T10; T5 merged)

**Files:** `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`,
`docs/interface-requests.md` (check rows from earlier tasks), `docs/m1-follow-ups.md`,
`CHANGELOG.md`.

- [ ] **Step 1:** `devices.md`: a Nothing section, 19 names / 22 ids, each "Untested", with the
  per-model features read and set; a hardware checklist (T12).
- [ ] **Step 2:** `brands.md`: the Nothing row → "Supported (Untested)", 19 models, `dc` only.
- [ ] **Step 3:** `upstream-sync.md`: module row (`nothingBuds`, `c7d169b`, files ported) and
  deviation rows: EQ GET direction (call 1); CRC verified on reads (call 8); 16-bit length; Ear (3a)
  name pattern (call 7); no UTC time set (call 4); bass range by model (call 6); multipoint
  read-only on reboot models (call 5); serial and host list never requested.
- [ ] **Step 4:** `m1-follow-ups.md`: custom EQ (fixed-point), gestures, ring and fit test
  (needs A4 design), dual-connection device list, LED colours, settings screens.
- [ ] **Step 5:** `CHANGELOG.md` "Unreleased": "Nothing and CMF earbuds and headphones in `dc`
  (19 models, untested on hardware)".
- [ ] **Step 6:** Commit `docs: Nothing and CMF`.

### Task 12: hardware check (owner, when a Nothing or CMF device is available)

The owner does this, not an agent. Linux first, with any listed model paired. Until it is done
every model stays "Untested".

- [ ] **Step 1: EQ GET direction** (call 1). `dc --trace-frames record <id> --out <scratch>/nothing.txt`.
  Does our EQ GET get a reply? If not, send upstream's GET instead in a test build and note which
  one the device answers; file the result and fix `Request::Eq` with an observed fixture.
- [ ] **Step 2: Framing.** Do received frames carry `control & 0x20` and pass our CRC check? Does
  the reply echo our seq? Is the length ever above 255?
- [ ] **Step 3: Reads.** `dc status` shows battery, firmware and every Nothing line. Take a bud out
  and put it in the case: which pushes arrive (E001 contents with a bud in the case)? Does the
  device's clock or anything else misbehave without `UTC_TIME_SET` (call 4)?
- [ ] **Step 4: Writes.** Each `dc set … nothing …`, see `Confirmed`, and check the device behaves.
- [ ] **Step 5: Transport.** Does BlueZ connect the Profile1 client on the vendor UUID while the
  phone is also connected?
- [ ] **Step 6: Privacy check** of the recording: no address (text and both byte orders), device
  name, serial or host names; `dc record` reports `unmasked 0`.
- [ ] **Step 7: Observed fixture** `crates/dc-api/tests/fixtures/<model>_observed.txt` with
  provenance (model, firmware, OS, date), one replay test, and the model marked Verified (Linux)
  in `docs/devices.md`. Commit `Observed <model> fixture; verified on Linux`.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **Hardware:** no owner device; all models Supported (Untested); T12 is for a contributor.
2. **EQ read request:** follow upstream's parser and setter; accepted risk, first item on the hardware checklist.
3. **Device clock:** never send `UTC_TIME_SET` (an unrequested device change). Note the deviation in `docs/upstream-sync.md`.
4. **Multipoint on the 5 rebooting models:** read-only. Accepted.
5. **CLI:** `dc set <device> nothing …`. Nothing wins over Fast Pair. The left-out list is accepted.
