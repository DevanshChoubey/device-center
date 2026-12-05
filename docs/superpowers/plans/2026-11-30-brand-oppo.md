# OPPO, OnePlus and Realme earbuds — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dcx` recognises the six OPPO-family earbuds upstream lists (one OnePlus, five Realme).
For each one it shows battery, firmware, noise control, EQ preset, bass level and the on/off
feature switches the model has, and changes them. Every value carries its freshness. A change counts
as applied only when the buds report the new value. The app lists these earbuds with battery and
connection, and says their settings are not in the app yet (use `dcx`), as Sony v2 does.

**Architecture:** OPPO follows the Galaxy path, with its own module at each layer.
- `dc-protocol::oppo` is pure. It holds the model table, the frame codec (an `AA` header with a
  length, a 16-bit command and a sequence number, no checksum) with a streaming decoder, the
  messages and a `dcx record` scrubber.
- `dc-transport` does not change. OPPO opens `LinkProfile::Rfcomm` on the vendor service UUID
  `0000079a-d102-11e1-9b23-00025b00a5a5`, through the existing BlueZ Profile1 path.
- `dc-api` gets an OPPO session (`session/oppo*`), a `Kind::Oppo`, and one new field and one new
  `Setting` variant on the snapshot types.
- `dc-cli` gets `dcx set <device> oppo …` subcommands and status lines, in new files.
- `dc-core` gets two `Brand` variants (OnePlus, Realme), through an interface request.

**Tech Stack:** as before: Rust 1.100, tokio, clap, thiserror, cargo-nextest, proptest, cargo-fuzz.
No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 (one module per family, `encode` plus a stateful `Decoder`, model tables as data,
  `Unknown { … }` for unknown messages)
- §5.4 (writes)
- §6 (unit, proptest and fuzz tests)
- §8 M6 (the rest of the brands)

Rules: `docs/engineering-rules.md`. Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/opoBuds/{opoBudsConfig,opoBudsDevice,opoBudsSocket}.js`
- `src/lib/devices/opoBuds/deviceConfigs/*.js` (6 files)
- `src/lib/devices/deviceUtils.js` (`isInvalid` battery rule, :66)
- `src/lib/socketByProfile.js` (`acquireFd` on the profile UUID, :37-47)
- `src/lib/enhancedDeviceSupportManager.js` (detection order, :103-180)
- `src/preferences/devices/opoBuds/configureWindow.js` (preset labels :314-326, bass range :773)

Before writing protocol code, clone that commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

Every byte below that says "computed by hand" was computed from upstream's `_encode`
(opoBudsSocket.js:150-176). The implementer re-derives each one with a scratch encoder written
from that function (not from our code) before using it as an expected value.

**Builds on:** `main` after the Galaxy Buds and Sony v2 merges (PR #10, PR #12): `TapScrubber`,
`SettingsSupport::CliOnly`, `Setting::Galaxy`, the Galaxy session layout and `galaxy_snapshot.rs`.
If another M6 brand lands first, rebase. Every shared edit below is one arm or one line.

## Models covered

All from `src/lib/devices/opoBuds/deviceConfigs/` (model list: opoBudsConfig.js:10-17). The
product id is the 3-byte id in the `PRODUCT_ID` reply, printed upstream as 6 upper-case hex digits.

| Brand | Model (our name) | Product id | Upstream config | Batteries | Noise control |
|---|---|---|---|---|---|
| OnePlus | Buds 4 | `065414` | `OnePlusBuds4.js` | left, right, case | off, transparency, ANC auto/low/mid/high, adaptive |
| Realme | Buds Air 7 | `064812` | `RealmeBudsAir7.js` | left, right, case | off, transparency, ANC auto/low/mid/high |
| Realme | Buds Air 7 Pro | `064C12` | `RealmeBudsAir7Pro.js` | left, right, case | as Air 7 |
| Realme | Buds Air 8 | `066812` | `RealmeBudsAir8.js` | left, right, case | as Air 7 |
| Realme | Buds Wireless 3 | `200005` | `RealmeBudsWireless3.js` | one (neckband) | off, transparency, ANC (no levels) |
| Realme | Buds Wireless 5 ANC | `051412` | `RealmeBudsWireless5ANC.js` | one (neckband) | as Air 7 |

No OPPO-branded model is in upstream's table. An OPPO earbud that answers on this UUID is listed
by family (call 1) and reads as "not in the model table".

## Left out on purpose

| Upstream feature | Where | Why it is left out |
|---|---|---|
| Find buds (ring) `0x0400` | opoBudsSocket.js:987-994 | Sensitive action (A4: loud tone in the ear). No confirmation design for it yet, as Galaxy left it out. |
| Fit test `0x0405` and its `0x0204`/`04` events | :1184-1222 | Plays tones in the ear (A4) and needs a result screen. |
| Multi-connect list and operate (`0x0112`, `0x040B`, events `06 0D 12 13 16`) | :996-1102 | Carries paired-host addresses and names (D7), and operate disconnects hosts. Follow-up with its own privacy design. |
| Custom EQ list, add, modify, delete (`0x0122`, `0x0418`, `0x0506`) | :642-759 | Delete removes on-device data (A4). Large; follow-up. Presets only here. |
| ANC cycle | :1155-1182 | Upstream reads cycle type 1 but writes type 2 on Air 7, Air 7 Pro and Air 8, so the write cannot be confirmed by read-back (A5). |
| 3-band dynamic audio EQ | :594-603 | Write-only upstream: no read, so no confirmation (A5). |
| Gestures / key functions (`0x0108`, `0x0401`, events `F1 F2`) | :1104-1153 | Per-model key tables; follow-up. |
| In-ear wear events (`0x0204`/`02`) | :420-505 | Upstream uses them only for the fit test. |
| `broadcastEvents`, feature-byte overrides, `ancCycleType: 'both'`, `SET_KEY_FUNCTION_BULK` | opoBudsConfig.js:146-175 | No config at c7d169b uses them (dead paths). |

## Shared files

Every file outside the new OPPO modules that this plan touches. Each edit is one line or one arm
unless noted.

- `crates/dc-core/src/device.rs`: `Brand::OnePlus`, `Brand::Realme` (Task 1).
- `crates/dc-protocol/src/lib.rs`: `pub mod oppo;` (Task 2).
- `crates/dc-protocol/src/model.rs`: `OPPO_UUID` const (Task 2).
- `fuzz/Cargo.toml`: one `[[bin]]` for `oppo_frame` (Task 3).
- `crates/dc-api/src/lib.rs`: `mod oppo_snapshot;` and one `pub use oppo_snapshot::{…}` line
  (Task 6). Front ends import only `dc-api` and `dc-core`, so `oppo_snapshot.rs` re-exports
  `NoiseMode`, `AncLevel`, `OppoEqPreset` and `Feature` from `dc_protocol::oppo::models`, as
  `galaxy_snapshot.rs` re-exports Galaxy's types (:12-15).
- `crates/dc-api/src/snapshot.rs`: `DeviceSnapshot::oppo` field, `make_stale` visit,
  `not_connected` sets `None`, `Setting::Oppo` variant (Task 6).
- `crates/dc-api/src/manager.rs`: `Kind::Oppo` and its arms in `Kind::of`, `unreadable`,
  `snapshot`, `upsert`, `session_of`, `protocol_header` (`None`) and the unsupported-start arm
  (Task 6).
- `crates/dc-api/src/manager/supervisor.rs`: `SessionKind::Oppo` arms in `profile`, `run`,
  `unreadable` (Task 6, `run` body in Task 7).
- `crates/dc-api/src/frames.rs`: `TapScrubber::Oppo`, chosen when `service == OPPO_UUID` (Task 5).
- `crates/dc-api/src/testing.rs`: the `model` fixture header accepts an OPPO model as
  "<brand> <name>" (for example "Realme Buds Air 7", never the bare "Buds Air 7", which other
  brands may share) or the family label, and advertises `OPPO_UUID` (Task 6). Checked after
  `galaxy_uuids` and before the Sony table.
- `crates/dc-api/src/pairing.rs`: `Kind::Oppo` arm in `recognise` (Task 6).
- `crates/dc-api/src/session/mod.rs`: `pub(crate) mod oppo;` and a doc line on the "model known
  after connect" contract (Task 6).
- `crates/dc-api/src/session/sony_v1/write.rs` and `crates/dc-api/src/session/galaxy/write.rs`:
  `Setting::Oppo(_)` refused with `FeatureNotOnModel` (Task 6).
- `crates/dc-cli/src/args.rs`: `Change::Oppo` nested subcommand (Task 9).
- `crates/dc-cli/src/main.rs`: `Change::Oppo` arm and the `not_confirmed` `Setting::Oppo` arm
  (Task 9).
- `crates/dc-cli/src/render.rs`: `if let Some(oppo) = &s.oppo { return render_oppo::lines(…) }`
  and skip the Sony lines when `s.oppo.is_some()` (Task 9).
- `crates/dc-cli/src/pair.rs`: brand labels for the two new `Brand` variants (Task 1).
- `crates/dc-app/src/view/add.rs`: art and tone arms for the new brands (Task 1).
- `crates/dc-app/src/view/device.rs`: `brand_label` arms (Task 1).
- `docs/brands.md` (both the "OPPO and OnePlus" and the "Realme" rows), `docs/devices.md`,
  `docs/upstream-sync.md`, `docs/interface-requests.md`, `CHANGELOG.md` (Tasks 1, 11).

## Interface requests

- **Transport: none.** Upstream opens the vendor service with `profileManager.acquireFd` on
  `0000079a-d102-11e1-9b23-00025b00a5a5` and has no fallback (opoBudsDevice.js:16,71;
  opoBudsSocket.js:20; socketByProfile.js:37-47). That is the existing
  `LinkProfile::Rfcomm { service }` BlueZ Profile1 path; Windows and macOS open RFCOMM by service
  UUID as they do for Sony and Galaxy.
- **dc-core: `Brand::OnePlus` and `Brand::Realme`** (Task 1). One row in
  `docs/interface-requests.md`, as `Brand::Samsung` was added.

## Not in this plan

- Every feature in **Left out on purpose**.
- App screens for OPPO settings (mock first). The app lists the device only.
- Observed fixtures. Owner records them after the hardware check (Task 12).
- OPPO-branded models (none upstream). They are listed by family and read as "not in the model
  table" until a product id is observed and added.

## Calls made in this plan (owner to check)

1. **The model is known only after connect.** The UUID names the family, not the model; the
   model comes from the `PRODUCT_ID` reply (opoBudsSocket.js:321-329).
   - Listing: a paired device whose UUIDs include `OPPO_UUID` is `Kind::Oppo`. It is checked
     after Galaxy and after Sony's `match_device` says NotSupported, in upstream's order
     (enhancedDeviceSupportManager.js:103-180).
   - Before connect the snapshot shows `model: Some("OPPO, OnePlus or Realme earbuds")`
     (`FAMILY_LABEL`), brand `None`, class Earbuds, settings `CliOnly`, every reading
     `Error(NotConnected)` or `Error(NotReadYet)`.
   - On the product-id reply the session sets model (table name), brand, class and parts.
   - An unknown product id leaves the family label, and every reading is
     `Unsupported { reason: "this OPPO-family model (product id 0x……) is not in the model table" }`.
   - The session keeps the model in the snapshot (`model`, `brand`). Re-listing does not
     overwrite it: `upsert` rebuilds the snapshot only when `Kind` changes (manager.rs:890), and
     `Kind::Oppo` does not. On a link drop `oppo_unreadable` finds the model again from the
     snapshot's brand and name (`model_by_label`), so "not on <model>" readings stay
     `Unsupported`.
   - Pairing: the `Kind::Oppo` arm of `recognise` reads the listed snapshot. A brand → `Model {
     name, brand, support: CliOnly }`. The unknown-product-id reason, or `Error(NoReply)` on the
     model, → `NoMatch`. Otherwise `Checking`, which the front end already bounds
     (pairing.rs:46-54). This is the path every OPPO-branded earbud takes.
2. **Two new brands, names without the brand.** `Brand::OnePlus`, `Brand::Realme`; table names
   "Buds 4", "Buds Air 7", … so `model_label` reads "Realme Buds Air 7". No `Brand::Oppo` until an
   OPPO model is in the table. App art Earbuds, tone Neutral.
3. **Class Earbuds for every model**, the two neckbands too (there is no neckband class). Parts:
   left, right and case for the three-battery models; `Single` for the two neckbands.
4. **Write confirmation.**
   - The SET is sent once. Its `0x84xx` response with the same seq only completes the request,
     as upstream (:262-270). Its payload is not read, so an empty or any other payload is fine
     (hardware checklist: what does it carry?).
   - Then the session sends the matching GET. The write is `Confirmed` when that reply, or a push,
     reports exactly the requested value within 5 s (Galaxy's window). Otherwise `NotConfirmed`.
     Never re-sent.
   - Noise control compares the model's **event** bytes, not the set bytes (they differ on Buds 4).
   - Feature read-back is the init GET with the model's whole list, as upstream asks
     (:858-985).
   - Spatial audio sends `0x0403 [1B, v]` then `0x041E [v]`, as upstream (:954-961), and confirms
     on the feature read-back.
   - Bass level is refused unless dynamic bass is confirmed on and fresh (upstream guard,
     opoBudsDevice.js:790-796). Upstream's bass resend on a dynamic-bass toggle
     (opoBudsDevice.js:765-773) is not copied.
   - EQ writes only the model's table presets; `Unknown(raw)` (a custom EQ) is refused.
5. **Frame strictness (deviations from upstream).**
   - `payLen + 7 != totalLen` is a typed error and the frame is skipped (upstream only logs, :254).
   - Bytes 2-3 are ignored, as upstream (hardware checklist).
   - A battery list shorter than its count is `TooShort` (upstream keeps the partial list, :541).
   - Seq starts at 1 and wraps 250 → 1 (:150-176). Response wait 500 ms, no retry (:97-148).
   - A reply matches a request only when `cmd == request | 0x8000` and seq matches (:262-270).
6. **Battery.**
   - Level 0 is `NotReported` (deviceUtils.js:66 `isInvalid`); level > 100 is
     `InvalidValue`.
   - A part missing from a reply is `NotReported`. A push updates only the parts it carries.
   - The neckbands map the first of component 1, 2, 3 present to `Single`
     (opoBudsDevice.js:573-602).
7. **Status bytes and odd values.** A GET reply with a non-zero status is
   `Error(InvalidValue { what: "<feature> status", raw })`. Unknown noise event bytes are
   `InvalidValue`. A feature byte outside `00`/`01`, or a bass level outside the reported
   `[min, max]`, is `InvalidValue`.
8. **Init (ours, upstream order).** HANDSHAKE, REGISTER_NOTIFICATION, PRODUCT_ID (one re-ask
   after 2 s, :76-82), VERSION; then battery, noise control `[01 01]` (models with noise control),
   feature switches (the model's list), EQ preset, bass (models with `dynamicBassOpo`). Custom EQ,
   gestures, multi-connect and the ANC-cycle GET `0x010C [02 01]` (:761-764, read only for the
   cycle) are skipped (deviation row). A request with no reply
   in 500 ms leaves its readings `Error(NoReply)`; the session does not retry by itself.
9. **Scrubber is a whitelist.** Known non-personal payloads are kept; every other payload
   (multi-connect, custom EQ, key functions, unknown commands) is masked in place, plus the
   ASCII-address rules every scrubber applies.
10. **CLI is nested:** `dcx set <device> oppo <change>`. Flattening would collide with Galaxy's
    `noise-control` and `eq-preset`.

## Global Constraints

- **Library crates:**
  - no `unwrap`/`expect`/`panic!`/indexing/`todo!`
  - `thiserror` errors; every public item documented; no `f32`/`f64`
  - no `_ =>` over our enums; open device values keep `Unknown(raw)`
- **`dc-protocol`:** no I/O, no async, no clock, no OS crates. Each `oppo/*.rs` file starts with a
  port header naming the upstream file(s) it ports and commit c7d169b (rule G1).
- **Privacy:**
  - Only `dc-transport` and `dc-api` see a Bluetooth address.
  - Logs use `DeviceId::short()`, never an address or a name. Product ids and firmware text may be
    logged.
- **Provenance:** every expected value in a test carries a provenance comment:
  - `// derived-upstream: opoBudsSocket.js:<function> (:<line>), c7d169b`. Add ", computed by hand
    from the algorithm" when the bytes were computed by hand.
  - `// derived-doc: …` or `// observed: …`.

  Our own output is never an expected value.
- **Synthetic inputs:** battery levels, firmware text and setting values in the fixtures are inputs
  chosen by us. Each fixture header says so, and says that push frames carry seq `00` (synthetic)
  and that ACK payloads are `00` (synthetic).
- **Test data:** addresses `02:00:00:xx:xx:xx`; names "Studio Cans", "Desk Laptop", "Pocket Phone".
- **Writes:** applied only on device confirmation, never re-sent, never built from a stale or
  unknown value.
- **Gates before every commit:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  - `cargo nextest run --workspace`
  - `cargo deny check`
  - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`
- **Tests:** new behaviour starts with a failing test, committed with the code that makes it pass.
  Never delete, ignore or loosen a test.
- **Commits:** `git commit -s`, with no co-author trailer.
- **Ordering:** Task 5 (scrubber) lands before Task 7 (session routing). Otherwise there is a
  commit where `dcx record` of an OPPO device writes multi-connect payloads unmasked.

## Review Focus

1. **Unknown product id.** Every reading is `Unsupported` with the product-id reason; no
   setting GET or SET is sent; `dcx set` is refused before any byte.
   - Owner: Task 7 `unknown_product_id_is_unsupported`.
2. **No `PRODUCT_ID` reply after the re-ask.** Model stays the family label, every reading is
   `Error(NoReply)`, nothing is guessed from the UUID.
   - Owner: Task 7 `product_id_unanswered_leaves_family_label`.
3. **Noise control on Buds 4, whose set and event bytes differ.** The write confirms on the event
   bytes; a read-back that reports the set bytes is not taken as confirmation.
   - Owner: Task 8 `buds4_transparency_confirms_on_event_bytes`.
4. **A disconnected OPPO device.** No reading stays `Value` with the old freshness; the snapshot is
   made stale and the model keeps its table name.
   - Owner: Task 7 `link_drop_makes_every_reading_stale`.
5. **`dcx record` of a multi-connect reply with real-looking addresses and host names.** Masked in
   place, frame lengths unchanged.
   - Owner: Task 5 `masks_multi_connect_payload`.
6. **A feature the model lacks** (for example volume enhancer on Air 8). `Unsupported` with
   "not on Buds Air 8"; it is never in the GET list; `dcx set` refuses it.
   - Owner: Task 7 `air8_has_no_volume_enhancer`, Task 4 `feature_get_lists_model_features_only`.

---

## Task order and dependencies

| Task | Depends on | Can run with |
|---|---|---|
| 1. dc-core brands and front-end arms | — | 2, 3 |
| 2. dc-protocol models and UUID | — | 1, 3 |
| 3. dc-protocol frame codec and fuzz | — | 1, 2 |
| 4. dc-protocol messages | 2, 3 | 1 |
| 5. dc-protocol scrubber and `TapScrubber::Oppo` | 3, 4 | 6 |
| 6. dc-api snapshot types, `Kind::Oppo`, wiring | 1, 2 | 5 |
| 7. dc-api session init and reads, fixtures | 4, 5, 6 | — |
| 8. dc-api confirmed writes | 7 | 10, 11 |
| 9. dc-cli status and set | 8 | 10, 11 |
| 10. dc-app listing test | 7 | 8, 9, 11 |
| 11. docs | 7 (rows), 9 (CLI text) | 10 |
| 12. owner hardware check | all | — |

---

### Task 1: dc-core: `Brand::OnePlus` and `Brand::Realme`, and their front-end arms

**Files:**
- Modify: `crates/dc-core/src/device.rs`, `crates/dc-cli/src/pair.rs` (:183-185),
  `crates/dc-app/src/view/add.rs` (:121-139), `crates/dc-app/src/view/device.rs` (:649-664),
  `docs/interface-requests.md`

**Interfaces:**
```rust
pub enum Brand { Sony, Samsung, OnePlus, Realme }
```

- [ ] **Step 1: failing tests.**
  - dc-core `brand_names_are_display_names`: `OnePlus` → "OnePlus", `Realme` → "Realme" (if the
    enum has a name method; otherwise the label tests below).
  - dc-app `brand_label_names_new_brands` in `view/device.rs` tests: `brand_label(Brand::Realme)`
    is "Realme"; `model_label` with brand Realme and model "Buds Air 7" is "Realme Buds Air 7".
  - dc-cli pair label test for both.
- [ ] **Step 2:** Add the variants and every exhaustive arm the compiler names (add.rs art
  `Earbuds`, tone `Neutral`). No `_ =>`.
- [ ] **Step 3:** `docs/interface-requests.md` row: "dc-core | `Brand::OnePlus`, `Brand::Realme` |
  OPPO-family port | accepted".
- [ ] **Step 4:** Commit `dc-core: OnePlus and Realme brands`.

### Task 2: dc-protocol: OPPO model table and service UUID

**Files:**
- Create: `crates/dc-protocol/src/oppo/mod.rs`, `crates/dc-protocol/src/oppo/models.rs`
- Modify: `crates/dc-protocol/src/lib.rs` (`pub mod oppo;`), `crates/dc-protocol/src/model.rs`

**Interfaces:**
```rust
/// Vendor RFCOMM service (opoBudsDevice.js:16).
pub const OPPO_UUID: Uuid = /* 0000079a-d102-11e1-9b23-00025b00a5a5 */;
pub const FAMILY_LABEL: &str = "OPPO, OnePlus or Realme earbuds";

pub enum NoiseMode { Off, Transparency, NoiseCancelling { level: Option<AncLevel> }, Adaptive }
pub enum AncLevel { Auto, Low, Mid, High }
pub enum OppoEqPreset { Balanced, DeepBass, Vocal, ClearBass, Bass, Unknown(u8) }
pub enum Feature { InEarDetection, GameMode, DualConnection, WindNoise, VolumeEnhancer,
                   SpatialAudio, HighRes, DynamicBass, AutoAnswer, FindMyPhone }
impl Feature { pub const fn id(self) -> u8; pub fn from_id(id: u8) -> Option<Feature>; }

pub struct NoiseBytes { pub mode: NoiseMode, pub set: &'static [u8], pub event: &'static [u8] }
pub struct OppoModel {
    pub product_id: u32,            // 0x064812
    pub name: &'static str,         // "Buds Air 7"
    pub brand: Brand,
    pub left_right_case: bool,      // false = one battery
    pub noise: &'static [NoiseBytes],
    pub eq_presets: &'static [(OppoEqPreset, u8)],
    pub features: &'static [Feature],   // in FEATURE_CONFIG_MAP order
    pub bass_level: bool,           // dynamicBassOpo
}
pub const OPPO_MODELS: [OppoModel; 6];
pub fn model_by_product_id(id: u32) -> Option<&'static OppoModel>;
```

Feature ids (opoBudsConfig.js:118-129): in-ear `04`, game mode `06`, auto answer `08`, volume
enhancer `09`, dual connection `11`, high-res `18`, wind noise `1A`, spatial `1B`, dynamic bass
`1D`, find my phone `26`. Order (FEATURE_CONFIG_MAP :132-143): in-ear, game mode, dual, wind,
volume enhancer, spatial, high-res, dynamic bass, auto answer, find my phone.

- [ ] **Step 1: failing tests** in `models.rs`, each with `// derived-upstream: deviceConfigs/<file>.js:<lines>, c7d169b`:
  - `product_ids_match_upstream`: `064812`, `064C12`, `066812`, `200005`, `051412`, `065414`.
  - `air7_features_in_upstream_order`: `[InEar, GameMode, Dual, Wind, VolumeEnhancer, Spatial,
    HighRes, DynamicBass, AutoAnswer, FindMyPhone]` (ids `04 06 11 1a 09 1b 18 1d 08 26`); Air 7
    Pro equal.
  - `air8_features`: ids `04 06 11 1a 1b 18 08 26` (no volume enhancer, no dynamic bass).
  - `wireless5_features`: `06 11 1a 09 1b 1d 08 26`.
  - `wireless3_features`: `06 1b 1d`; `wireless3_noise_has_no_levels`: NC set/event `[08]`, off
    `[01]`, transparency `[02]`.
  - `buds4_features`: `04 06 11 1b 18 1d`.
  - `air7_noise_bytes`: off `[01]`, transparency `[02]`, auto `[20]`, low `[04]`, mid `[10]`,
    high `[08]`, set equal to event.
  - `buds4_noise_bytes`: off set `[01]` event `[08 00]`; transparency `[04]`/`[00 01]`; auto
    `[80]`/`[80 00]`; low `[40]`/`[40 00]`; mid `[20]`/`[20 00]`; high `[10]`/`[10 00]`;
    adaptive `[00 08]`/`[00 08]`.
  - `realme_presets`: Balanced 0, DeepBass 1, Vocal 2, ClearBass 3 (labels:
    configureWindow.js:314-326); `buds4_presets`: Balanced 0, Vocal 1, Bass 2.
  - `bass_level_models`: Buds 4 and Wireless 3 only (`dynamicBassOpo`).
  - `lr_case_models`: Buds 4, Air 7, Air 7 Pro, Air 8; neckbands single.
  - `oppo_uuid_is_upstream`: string form `0000079a-d102-11e1-9b23-00025b00a5a5`
    (opoBudsDevice.js:16).
  - `no_other_family_shares_the_uuid` in `model.rs`: `OPPO_UUID` differs from the Sony and Galaxy
    UUIDs.
- [ ] **Step 2:** Implement the table as data; one `const` per model.
- [ ] **Step 3:** Commit `dc-protocol: OPPO-family model table`.

### Task 3: dc-protocol: frame codec, proptest and fuzz

**Files:**
- Create: `crates/dc-protocol/src/oppo/frame.rs`, `fuzz/fuzz_targets/oppo_frame.rs`
- Modify: `fuzz/Cargo.toml` (one `[[bin]]`)

**Interfaces:**
```rust
pub const SOF: u8 = 0xAA;
pub const MAX_PAYLOAD: usize = 248;
pub struct Frame { pub command: u16, pub seq: u8, pub payload: Vec<u8> }
pub fn encode(command: u16, seq: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError>;
pub fn next_seq(seq: u8) -> u8;       // 0 → 1, 250 → 1, n → n + 1
pub struct Decoder { /* buffer */ }
impl Decoder { pub fn new() -> Self; pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>; }
pub enum FrameError { PayloadTooLong { len: usize }, LengthMismatch { total: u8, payload: u16 }, TooShort }
```

Layout (opoBudsSocket.js:150-176): `AA, 7 + payLen, 00, 00, cmd lo, cmd hi, seq, payLen lo,
payLen hi, payload…`; the frame is `totalLen + 2` bytes; no checksum.

- [ ] **Step 1: failing tests** (`// derived-upstream: opoBudsSocket.js:_encode (:150-176), c7d169b, computed by hand from the algorithm`):
  - `encodes_handshake`: `encode(0x0100, 1, &[])` = `aa 07 00 00 00 01 01 00 00`.
  - `encodes_register_notification`: `encode(0x0205, 2, &[0x0c, 01 02 03 04 05 06 0d 0e 0f 10 f1 f2])`
    = `aa 14 00 00 05 02 02 0d 00 0c 01 02 03 04 05 06 0d 0e 0f 10 f1 f2`
    (events: DefaultBroadcastEvents, opoBudsConfig.js:162-175; count 12, :41-84).
  - `encodes_product_id`: `encode(0x0103, 3, &[])` = `aa 07 00 00 03 01 03 00 00`.
  - `refuses_payload_over_248` (:160).
  - `seq_wraps_250_to_1`: `next_seq(250) == 1`, `next_seq(0) == 1`, `next_seq(7) == 8`.
  - `decodes_product_id_reply`: `aa 0b 00 00 03 81 03 04 00 00 12 48 06` → command `0x8103`,
    seq 3, payload `00 12 48 06`.
  - `decodes_split_and_concatenated_frames`: the reply split at every offset, and two replies
    back to back, give the same frames.
  - `skips_garbage_before_sof` (:214-230): leading `00 ff` dropped.
  - `drops_byte_when_total_below_7` (:236-240): `aa 03 …` skips one byte and resyncs.
  - `length_mismatch_is_an_error` (call 5; upstream logs only, :254): `aa 0b 00 00 03 81 03 05 00 …`
    gives `LengthMismatch` and the decoder resumes at the next frame.
- [ ] **Step 2: proptest** `roundtrip_any_payload`: for any `command`, `seq` and payload ≤ 248,
  `Decoder::push(encode(..))` yields exactly that frame; `decoder_never_panics` on any bytes.
- [ ] **Step 3: fuzz** `oppo_frame`: feeds arbitrary bytes to `Decoder::push`, as `galaxy_frame`
  does.
- [ ] **Step 4:** Commit `dc-protocol: OPPO frame codec`.

### Task 4: dc-protocol: messages

Depends on Tasks 2 and 3.

**Files:**
- Create: `crates/dc-protocol/src/oppo/messages.rs`

**Interfaces:**
```rust
pub enum Request {
    Handshake, RegisterNotification, ProductId, Version, Battery, NoiseControl,
    FeatureSwitches(&'static [Feature]), EqPreset, BassLevel,
    SetNoiseControl(&'static [u8]), SetFeatureSwitch(Feature, bool), SetSpatial(bool),
    SetEqPreset(u8), SetBassLevel(i8),
}
impl Request { pub const fn command(&self) -> u16; pub fn payload(&self) -> Vec<u8>; }

pub struct BatteryEntry { pub component: u8, pub level: u8, pub charging: bool }
pub enum Message {
    HandshakeAck, NotificationAck,
    ProductId { id: u32 },
    Version { text: String },               // selected part, see below
    Battery(Vec<BatteryEntry>),             // reply or push
    NoiseControl { event: Vec<u8> },        // reply or push
    FeatureSwitches(Vec<(u8, u8)>),         // (id, value), reply or 0x0503 push
    EqPreset(u8),                           // reply or 0x0504 push
    BassLevel { min: i8, max: i8, current: i8 }, // reply or 0x0508 push
    GameMode(bool), Spatial(bool), HighRes(bool), // 0x0204 events 05, 0F, 10
    WriteAck { command: u16, status: u8 },
    Unknown { command: u16, len: usize },
}
pub fn decode(frame: &Frame) -> Result<Message, MessageError>;
pub enum MessageError { TooShort { command: u16 }, Status { command: u16, status: u8 } }
```

Commands (opoBudsConfig.js:19-101): GET `0x0100 0x0103 0x0105 0x0106 0x010C 0x010D 0x010F
0x0124`, `0x0205`; SET `0x0403 0x0404 0x0406 0x041B 0x041E`; replies are `cmd | 0x8000`; pushes
`0x0204` (event code first, :420-505), `0x0503`, `0x0504`, `0x0508`.

- [ ] **Step 1: failing tests** (each `// derived-upstream: opoBudsSocket.js:<function> (:<lines>), c7d169b`; byte strings "computed by hand from the algorithm"):
  - `product_id_reply`: payload `00 12 48 06` → `ProductId { id: 0x064812 }`; `00 14 54 06` →
    `0x065414`; `00 05 00 20` → `0x200005` (:321-329).
  - `product_id_bad_status`: `01 12 48 06` → `Status`.
  - `version_selects_dotted_part` (:507-520): payload `00 00` + ASCII `"BT,1.2.3.4\0\0"` →
    `"1.2.3.4"`; `version_falls_back_to_first_part`: `"abc,def"` → `"abc"`.
  - `battery_reply` (:522-565): `aa 0f 00 00 06 81 05 08 00 00 03 01 48 02 c1 03 28` → left 72
    not charging, right 65 charging, case 40.
  - `battery_push`: `0x0204` payload `01 03 01 47 02 41 03 28` → left 71, right 65, case 40.
  - `battery_short_list_is_too_short` (call 5): count 3 with two entries → `TooShort`.
  - `noise_get_payload`: `Request::NoiseControl` frame at seq 6 = `aa 09 00 00 0c 01 06 02 00 01 01`.
  - `noise_reply_uses_bytes_from_3` (:761-856): `00 01 01 08` → `event [08]`;
    `noise_reply_short_uses_byte_2`: `00 01 08` → `[08]`.
  - `noise_push` (event `03`): `03 01 00 08 00` → `event [08 00]` (len ≥ 3 → `[2..]`).
  - `set_noise_transparency_air7`: `SetNoiseControl(&[02])` at seq SS = `aa 0a 00 00 04 04 SS 03 00 01 01 02`.
  - `feature_get_lists_model_features_only`: Air 7 at seq 7 =
    `aa 12 00 00 0d 01 07 0b 00 0a 04 06 11 1a 09 1b 18 1d 08 26`.
  - `feature_reply` (:858-985): `00 02 04 01 06 00` → `[(04,1),(06,0)]`; `feature_push_0503`:
    `02 04 01 06 00` → same.
  - `set_feature`: `SetFeatureSwitch(GameMode, true)` payload `06 01`; `set_spatial` payload `01`
    on `0x041E`.
  - `eq_reply` (:567-592): `aa 09 00 00 0f 81 08 02 00 00 01` → `EqPreset(1)`;
    `eq_push_0504`: `00 02` → `2`, `03` → `3`.
  - `bass_reply` (:605-640): `00 fb 05 02` → `{ min: -5, max: 5, current: 2 }`;
    `bass_push_no_status`: `fb 05 ff` → `{ -5, 5, -1 }`; `set_bass` payload `fb 05 02`.
  - `game_mode_event`: `0x0204` `05 01` → `GameMode(true)`; spatial `0f 00`; high-res `10 01`.
  - `write_ack`: `0x8404` payload `00` → `WriteAck { command: 0x0404, status: 0 }`.
  - `unknown_command_is_unknown`: `0x8112` → `Unknown { command: 0x8112, len }` (rule A9).
  - `unknown_event_code_is_unknown`: `0x0204` `0e …` → `Unknown`.
- [ ] **Step 2:** proptest `decode_never_panics` over any `Frame`.
- [ ] **Step 3:** Commit `dc-protocol: OPPO messages`.

### Task 5: dc-protocol: `dcx record` scrubber, and `TapScrubber::Oppo`

Depends on Tasks 3 and 4.

**Files:**
- Create: `crates/dc-protocol/src/oppo/scrub.rs`
- Modify: `crates/dc-api/src/frames.rs`

**Interfaces:**
```rust
pub struct OppoScrubber { decoder: Decoder }
impl OppoScrubber { pub fn new() -> Self; pub fn scrub(&mut self, bytes: &[u8]) -> Vec<u8>; }
// frames.rs
enum TapScrubber { Sony(..), Galaxy(..), Oppo(OppoScrubber) }
```

Whitelist (call 9): payload kept for `0x8100 0x8103 0x8106 0x810C 0x810D 0x810F 0x8124 0x8205`,
`0x84xx` ACKs, `0x0204` codes `01 03 05 0F 10`, `0x0503 0x0504 0x0508`, and every request we send.
`0x8105` is rewritten to the selected version part with both length fields fixed. Every other
payload is masked in place (same length, bytes `00`), then the shared ASCII address rules run.

- [ ] **Step 1: failing tests:**
  - `keeps_battery_reply` (bytes from Task 4).
  - `masks_multi_connect_payload`: a `0x8112` frame carrying `02:00:00:aa:bb:cc` reversed and
    "Desk Laptop" → same length, payload all `00`, header unchanged.
  - `masks_unknown_commands`, `masks_custom_eq_0506`.
  - `version_keeps_only_selected_part`: `"BT,1.2.3.4"` becomes `"1.2.3.4"`; `totalLen` and
    `payLen` re-encode; the result decodes to the same `Version`.
  - `scrub_split_frames`: a frame split across two calls is scrubbed the same.
  - frames.rs `oppo_service_picks_oppo_scrubber`: `service == OPPO_UUID` → `TapScrubber::Oppo`.
- [ ] **Step 2:** Commit `dc-protocol: OPPO record scrubber`.

### Task 6: dc-api: snapshot types, `Kind::Oppo` and wiring

Depends on Tasks 1 and 2. No session behaviour yet: `SessionKind::Oppo::run` returns after
marking readings `Error(NotReadYet)` until Task 7.

**Files:**
- Create: `crates/dc-api/src/oppo_snapshot.rs`
- Modify: the dc-api shared files listed above.

**Interfaces:**
```rust
pub struct OppoReadings {
    pub noise_control: Reading<WriteState<NoiseMode>>,
    pub eq_preset: Reading<WriteState<OppoEqPreset>>,
    pub bass_level: Reading<WriteState<i8>>,
    pub in_ear_detection: Reading<WriteState<bool>>,
    pub game_mode: Reading<WriteState<bool>>,
    pub dual_connection: Reading<WriteState<bool>>,
    pub wind_noise: Reading<WriteState<bool>>,
    pub volume_enhancer: Reading<WriteState<bool>>,
    pub spatial_audio: Reading<WriteState<bool>>,
    pub high_res: Reading<WriteState<bool>>,
    pub dynamic_bass: Reading<WriteState<bool>>,
    pub auto_answer: Reading<WriteState<bool>>,
    pub find_my_phone: Reading<WriteState<bool>>,
}
pub enum OppoSetting { NoiseControl(NoiseMode), EqPreset(OppoEqPreset), BassLevel(i8), Switch(Feature, bool) }
pub(crate) fn oppo_unreadable(s: &mut DeviceSnapshot, error: &ReadError); // model from s.brand + s.model
pub fn model_by_label(brand: Brand, name: &str) -> Option<&'static OppoModel>; // dc-protocol models.rs
pub use dc_protocol::oppo::models::{AncLevel, Feature, NoiseMode, OppoEqPreset}; // as galaxy_snapshot.rs:12-15
// snapshot.rs
pub struct DeviceSnapshot { …, pub oppo: Option<OppoReadings> }
pub enum Setting { …, Oppo(OppoSetting) }
// manager.rs
enum Kind { …, Oppo { profile: Uuid } }
// supervisor.rs
enum SessionKind { …, Oppo { profile: Uuid } }
```

- [ ] **Step 1: failing tests:**
  - `oppo_snapshot.rs` `a_feature_the_model_lacks_is_unsupported`: Air 8 `volume_enhancer` and
    `dynamic_bass` are `Unsupported { reason: "not on Buds Air 8" }`; the rest carry the error.
    `// derived-upstream: deviceConfigs/RealmeBudsAir8.js, c7d169b`.
  - `no_model_means_every_reading_errors`: with model `FAMILY_LABEL` and no brand,
    `oppo_unreadable(s, NotConnected)` gives `Error(NotConnected)` everywhere, no `Unsupported`.
  - `unreadable_keeps_unsupported_for_known_model`: Air 8 snapshot, `LinkDropped` → volume
    enhancer still `Unsupported`.
  - manager `relisting_keeps_session_model`: after the session set "Buds Air 7", a new paired-list
    event leaves model, brand and parts as they are.
  - `wireless3_has_no_case_and_no_levels`: parts `[Single]`.
  - manager `oppo_uuid_lists_as_family`: a paired device advertising `OPPO_UUID` lists with model
    `FAMILY_LABEL`, brand `None`, settings `CliOnly`, `oppo: Some(..)`, Sony fields `Unsupported`.
  - manager `galaxy_uuid_wins_over_oppo`: a device advertising both is `Kind::Galaxy`
    (enhancedDeviceSupportManager.js:103-180).
  - `make_stale_visits_oppo`: every `Value` in `oppo` becomes stale.
  - `sony_and_galaxy_refuse_oppo_settings`: `Setting::Oppo(..)` on each gives
    `FeatureNotOnModel`.
  - pairing `oppo_without_brand_is_checking`, `oppo_with_brand_is_cli_only_model`,
    `oppo_unknown_product_id_is_no_match`, `oppo_model_no_reply_is_no_match`.
  - testing.rs `model_header_realme_buds_air_7_advertises_oppo_uuid`, and `FAMILY_LABEL` likewise.
- [ ] **Step 2:** Implement; every match arm explicit. `session/mod.rs` doc line: "OPPO-family
  sessions set `model`, `brand` and `parts` from the device's product-id reply."
- [ ] **Step 3:** Commit `dc-api: OPPO snapshot types and listing`.

### Task 7: dc-api: session init and reads, with derived fixtures

Depends on Tasks 4, 5 and 6.

**Files:**
- Create: `crates/dc-api/src/session/oppo.rs`, `session/oppo/values.rs`, `session/oppo/tests.rs`
  (port header: `opoBudsSocket.js`, `opoBudsDevice.js`, c7d169b)
- Create fixtures: `crates/dc-api/tests/fixtures/oppo_air7_init_derived.txt`,
  `oppo_buds4_init_derived.txt`, `oppo_wireless3_init_derived.txt`
- Modify: `crates/dc-api/src/manager/supervisor.rs` (`run` arm)

**Interfaces:**
```rust
pub(crate) async fn run(t: &mut dyn Transport, id: DeviceId, out: &Sender<..>, cancel: ..) -> Result<(), SessionError>;
fn apply(s: &mut DeviceSnapshot, model: &OppoModel, msg: &Message, now: Instant);
```

Init order: call 8. Fixture header lines: `# provenance: derived-upstream`, `# upstream:
opoBudsSocket.js:postConnectInitialization (:41-84), _onModelInitialized (:272-315), c7d169b`,
`# model: Realme Buds Air 7` (or `OnePlus Buds 4`, `Realme Buds Wireless 3`), `# address: 02:00:00:00:00:01`, `# name: Studio Cans`, `# note: levels, firmware and
settings are synthetic inputs; push seq 00 and ACK payload 00 are synthetic`.

Air 7 fixture outbound frames (computed by hand): handshake, register, product id (Task 3 bytes);
`aa 07 00 00 05 01 04 00 00` (version); `aa 07 00 00 06 01 05 00 00` (battery);
`aa 09 00 00 0c 01 06 02 00 01 01` (noise); the feature GET (Task 4); `aa 07 00 00 0f 01 08 00 00`
(EQ). Inbound: product id `00 12 48 06`, version `"1.2.3.4"`, battery reply (Task 4), noise reply
`aa 0b 00 00 0c 81 06 04 00 00 01 01 08`, feature reply with all ten on except game mode (`totalLen
0x1d`), EQ reply `01`, then the battery push.

- [ ] **Step 1: failing tests** (`session/oppo/tests.rs`, recorded-stream):
  - `air7_init_sends_upstream_order`: the outbound frames equal the fixture's, byte for byte.
  - `air7_reads`: model "Buds Air 7", brand Realme, parts `[Left, Right, Case]`, battery left 72,
    right 65 charging, case 40, firmware "1.2.3.4", noise `NoiseCancelling { level: Some(High) }`,
    EQ `DeepBass`, game mode off, the other nine on, bass `Unsupported { "not on Buds Air 7" }`.
  - `air7_battery_push_updates`: after the push, left 71 with a newer freshness.
  - `buds4_reads`: noise event `[10 00]` → `NoiseCancelling { High }`; bass level read
    (`00 fb 05 02` → 2); presets Balanced/Vocal/Bass; wind noise `Unsupported`.
  - `wireless3_reads`: parts `[Single]`, battery from component 1; noise `[08]` →
    `NoiseCancelling { level: None }`; three features only.
  - `level_zero_is_not_reported` (call 6; deviceUtils.js:66).
  - `missing_case_is_not_reported`: reply with left and right only.
  - `unknown_product_id_is_unsupported`: id `0x123456` → reason names `0x123456`; no GET after
    VERSION.
  - `product_id_unanswered_leaves_family_label`: no reply, one re-ask after 2 s (:76-82), then
    `Error(NoReply)` and model `FAMILY_LABEL`.
  - `unknown_noise_bytes_is_invalid_value`: event `[77]` → `Error(InvalidValue { what: "noise
    control", raw: 0x77 })`.
  - `non_zero_status_is_invalid_value` (call 7).
  - `reply_with_wrong_seq_is_not_matched` (call 5).
  - `link_drop_makes_every_reading_stale`.
  - `air8_has_no_volume_enhancer`.
- [ ] **Step 2:** Route `SessionKind::Oppo` in the supervisor to `session::oppo::run`.
- [ ] **Step 3:** Commit `dc-api: OPPO session reads`.

### Task 8: dc-api: confirmed writes

Depends on Task 7.

**Files:**
- Create: `crates/dc-api/src/session/oppo/write.rs`

**Interfaces:**
```rust
pub(crate) fn request_for(setting: &OppoSetting, model: &OppoModel, current: &OppoReadings) -> Result<Vec<Request>, ApiError>;
const CONFIRM_WINDOW: Duration = Duration::from_secs(5);
```

- [ ] **Step 1: failing tests** (call 4):
  - `air7_transparency_confirms_on_read_back`: SET `aa 0a 00 00 04 04 SS 03 00 01 01 02`, ACK
    `0x8404` `00`, GET noise, reply event `[02]` → `Confirmed`.
  - `buds4_transparency_confirms_on_event_bytes`: SET payload `01 01 04`; read-back event `[00 01]`
    → `Confirmed`; read-back `[04]` → `NotConfirmed`.
  - `empty_ack_payload_still_reads_back`: an ACK with payload length 0 completes the request and
    the GET follows.
  - `no_read_back_within_5s_is_not_confirmed`; nothing re-sent (outbound count checked).
  - `push_within_window_confirms`: a `0x0204`/`03` push with the requested bytes confirms.
  - `feature_write_reads_back_model_list`: `SetFeatureSwitch(GameMode, true)` (payload `06 01`)
    then the Air 7 feature GET from Task 4.
  - `spatial_sends_both_commands`: `0x0403 [1b 01]` then `0x041E [01]` (:954-961).
  - `bass_refused_without_dynamic_bass_on`: `ApiError::StateUnknown` (or `FeatureNotOnModel` when
    the model lacks bass), no byte sent (opoBudsDevice.js:790-796).
  - `bass_out_of_range_refused`: 6 with range `[-5, 5]`.
  - `eq_unknown_preset_refused`; `eq_preset_not_on_model_refused` (DeepBass on Buds 4).
  - `feature_not_on_model_refused` (volume enhancer on Air 8).
  - `write_on_unknown_model_refused`.
  - `pending_shows_last_confirmed`: during the window the reading is
    `Pending { requested, last_confirmed }`.
- [ ] **Step 2:** Commit `dc-api: OPPO confirmed writes`.

### Task 9: dc-cli: status lines and `dcx set <device> oppo …`

Depends on Task 8.

**Files:**
- Create: `crates/dc-cli/src/oppo.rs` (`OppoChange`), `crates/dc-cli/src/render_oppo.rs`
- Modify: `crates/dc-cli/src/args.rs`, `main.rs`, `render.rs`

**Interfaces:**
```rust
#[derive(Subcommand)]
pub enum OppoChange {
    NoiseControl { mode: NoiseArg },  // off | transparency | anc | anc-auto | anc-low | anc-mid | anc-high | adaptive
    EqPreset { preset: PresetArg },   // balanced | deep-bass | vocal | clear-bass | bass
    BassLevel { #[arg(allow_hyphen_values = true)] level: i8 },  // -5..=5 (configureWindow.js:773)
    InEarDetection { state: OnOff }, GameMode { state: OnOff }, DualConnection { state: OnOff },
    WindNoise { state: OnOff }, VolumeEnhancer { state: OnOff }, SpatialAudio { state: OnOff },
    HighRes { state: OnOff }, DynamicBass { state: OnOff }, AutoAnswer { state: OnOff },
    FindMyPhone { state: OnOff },
}
impl OppoChange { pub fn setting(&self) -> Setting; }
pub fn lines(r: &OppoReadings) -> Vec<String>;
```

No setting here is a sensitive action (A4), so none prompts. Find buds and fit test are not
ported.

- [ ] **Step 1: failing tests:**
  - args `parses_oppo_noise_control`: `dcx set studio oppo noise-control anc-high` →
    `NoiseControl(NoiseCancelling { level: Some(High) })`.
  - `parses_negative_bass_level`: `bass-level -3`.
  - `galaxy_and_oppo_do_not_collide`: `dcx set x noise-control anc` still parses as Galaxy.
  - render `oppo_status_lines`: Air 7 snapshot from Task 7 → lines "noise control: ANC (high)",
    "EQ preset: Deep Bass", "game mode: off", "bass level: not on Buds Air 7"; no Sony lines.
  - render `family_label_shows_before_connect`: "model: OPPO, OnePlus or Realme earbuds".
  - main `not_confirmed_names_oppo_setting`.
  - replay test `dc_status_on_oppo_air7_fixture` runs `dcx status` on the Task 7 fixture.
- [ ] **Step 2:** Commit `dc-cli: OPPO status and set`.

### Task 10: dc-app: the OPPO device is listed, settings in `dcx`

Depends on Task 7.

**Files:**
- Create: `crates/dc-app/tests/oppo.rs`, fixture copy `crates/dc-app/tests/fixtures/oppo_air7_init_derived.txt`

- [ ] **Step 1: failing test** `oppo_device_listed_with_cli_notice`, mirroring
  `tests/sony_v2.rs`: the rig replays the Air 7 fixture; home lists "Realme Buds Air 7" with
  battery 72 / 65 / 40 and Connected; the device screen shows the notice "Settings for this model
  aren't in the app yet; use the `dcx` CLI". No new screen or widget.
- [ ] **Step 2:** If the test passes without app code (it should, through `SettingsSupport::CliOnly`),
  commit the test alone. Commit `dc-app: list OPPO-family earbuds`.

### Task 11: docs

Depends on Task 7 (rows) and Task 9 (CLI text).

**Files:**
- Modify: `docs/devices.md`, `docs/brands.md`, `docs/upstream-sync.md`, `CHANGELOG.md`

- [ ] **Step 1: `docs/devices.md`.** Six rows **Untested** (table above), each noting: settings in
  `dcx` only; find buds, fit test, custom EQ, gestures and multi-connect not ported. Hardware
  checklist for the first owner:
  - Does the product id match the table?
  - Are bytes 2-3 of every frame `00 00`?
  - Is level 0 ever sent for a present part?
  - Does a push carry only changed parts?
  - Does each write confirm by read-back within 5 s?
  - What does the `0x84xx` write response carry?
- [ ] **Step 2: `docs/brands.md`.** Both rows ("OPPO and OnePlus", "Realme") → "Supported
  (Untested)", noting `dcx` only. The OPPO and OnePlus row says "OnePlus Buds 4 only; no OPPO model
  upstream".
- [ ] **Step 3: `docs/upstream-sync.md`.** Module row `opoBuds` at c7d169b: "battery, firmware,
  noise control, EQ presets, bass level, feature switches; not find buds, fit test, custom EQ,
  gestures, multi-connect, ANC cycle, dynamic audio EQ". Deviation rows: calls 4 (read-back
  confirmation, no bass resend), 5, 6, 7, 8 (skipped reads, including the ANC-cycle GET `[02 01]`).
- [ ] **Step 4: `CHANGELOG.md`.** Add an `## Unreleased` heading if missing, and under it:
  "OnePlus Buds 4 and Realme Buds Air 7, Air 7 Pro, Air 8, Wireless 3 and Wireless 5 ANC in `dcx`
  (untested on hardware); the app lists them."
- [ ] **Step 5:** Commit `docs: OPPO-family models untested, deviations`.

### Task 12: owner hardware check

- [ ] Any listed model: `dcx status` shows every line marked `read …`; toggle each setting and see
  `Confirmed`; work through the Task 11 checklist.
- [ ] `dcx record` a session, fill in firmware, OS and date, commit it as an observed fixture, and
  add one test marked `// observed: …` over it.

## Owner rulings (2026-11-30)

These override anything above that disagrees.

1. **OPPO row:** accepted. "OPPO and OnePlus" ships as Supported (Untested) with OnePlus Buds 4 as its only model; an unknown model on this UUID reads "not in the model table".
2. **Pre-connect label:** "OPPO, OnePlus or Realme earbuds" accepted.
3. **Sensitive switches:** find my phone is a sensitive action (it makes the phone ring) — leave it out of this port with ring/find. Dual connection and volume enhancer are ordinary settings, no prompt.
4. **Scope:** the left-out list is accepted.
5. **Confirmation window:** 5 s, as Galaxy; the immediate reply shape stays on the hardware checklist. No owner device; Supported (Untested). **CLI:** `dcx set <device> oppo …`. The brand wins over Fast Pair.
