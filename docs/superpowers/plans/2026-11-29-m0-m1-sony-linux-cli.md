# M0 + M1: core types and Sony v1 on Linux through the CLI — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The owner's Sony WH-1000XM4 reports battery, listening mode, ambient level, focus on voice, EQ and firmware, and accepts listening-mode and EQ changes, from `dc` on Linux — every value with its freshness, every change confirmed by the device.

**Architecture:** `dc-core` holds the shared types. `dc-protocol::sony` is a pure codec (framing plus v1 messages plus the Sony model table). `dc-transport` defines the `Transport` seam, a recorded-fixture transport for tests, and the BlueZ backend. `dc-api` runs one session per device on a tokio runtime and publishes snapshots. `dc-cli` is the first front end.

**Tech Stack:** Rust 2024 (1.100), tokio, bluer 0.17 (BlueZ over D-Bus, vendored libdbus), blake3, getrandom, thiserror, tracing, clap, proptest, insta, cargo-nextest, cargo-fuzz.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md` (sections 5.1–5.4, 5.6, 6, 8 M0–M1). Rules: `docs/engineering-rules.md`. Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`, files `src/lib/devices/sony/{sonyConfig,sonySocketBase,sonySocketV1,sonyDevice}.js`, `deviceConfigs/*.js`, `src/lib/devices/{profileManager,socketByProfile}.js`.

**Not in this plan (own plans later):** the Sony v2 message set (v2 devices match the table and report `Unsupported { reason: "Sony protocol v2 is not ported yet" }`); XM4 settings beyond listening mode and EQ (speak-to-chat, DSEE, auto power off, pause when taken off, voice notifications, multipoint); Windows and macOS backends; the app.

## Global Constraints

- Every crate: `edition.workspace`, `license.workspace` (GPL-3.0-or-later), `[lints] workspace = true`, `publish = false`; each new crate is added to `deny.toml` `exceptions` by name.
- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- Only `dc-transport` and `dc-api` see a Bluetooth address. Logs use `DeviceId::short()` (8 hex chars), never address or name. No raw frames in logs unless `--trace-frames`.
- Every ported file starts with: `// Ported from BudsLink (https://github.com/maniacx/BudsLink), <file(s)>, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.` then `// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.`
- Every expected value in a test carries a provenance comment: `// derived-upstream: <file>:<function>, c7d169b` or `// observed: WH-1000XM4, fw <x>, Ubuntu <y>, <date>`.
- Test addresses `02:00:00:00:00:0x`; test device names fictional ("Studio Cans").
- Gates before every commit: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo nextest run --workspace`, `cargo deny check`.
- Commits signed off (`git commit -s`), ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Bytes arrive split, joined or with noise before the first `0x3E`** → every complete frame decodes once, nothing is dropped or duplicated (Task 3, `decoder_handles_split_joined_and_noise`).
2. **Out-of-range values from the device** (battery 101–255, ambient level > 20, EQ band raw > 20, unknown mode bytes) → typed error, value not shown; BudsLink clamps or defaults to 10, we do not (Task 4, `out_of_range_values_are_errors`).
3. **Link drops while a write is pending** → setting shows `NotConfirmed` with the last confirmed value, all readings turn `Stale { since }` at once (Task 8, `link_drop_during_write`).
4. **Another program already holds the Sony control channel** (the owner runs `sonyd`) → `dc status` says which device and that another app is using the control channel; no hang, no panic (Task 7 `busy_profile_maps_to_typed_error`, Task 9 `open_busy_reports_error_reading`).
5. **Headphones switched off and on** → snapshot goes connected → lost → reconnecting → connected; values between are stale, then fresh after the new init (Task 9, `reconnect_after_disconnect`).

---

### Task 1: `dc-core` values, freshness, battery, clock

**Files:**
- Modify: `crates/dc-core/Cargo.toml`, `crates/dc-core/src/lib.rs`
- Create: `crates/dc-core/src/{time.rs,reading.rs,battery.rs,device.rs}`
- Test: unit tests in each file

**Interfaces:**
- Produces:
  - `pub struct Timestamp(i64)` (ms since Unix epoch) with `pub fn from_millis(i64) -> Self`, `pub fn as_millis(self) -> i64`; `Ord`, `Copy`.
  - `pub struct Clock` with `pub fn system() -> Self`, `pub fn fixed(start: Timestamp) -> Self`, `pub fn now(&self) -> Timestamp`, `pub fn advance(&self, ms: i64)` (no-op on system clock). Clone shares the same fixed time (`Arc<AtomicI64>`).
  - `pub enum Freshness { Live { received_at: Timestamp }, Snapshot { read_at: Timestamp }, Stale { since: Timestamp } }` with `pub fn make_stale(self, since: Timestamp) -> Freshness` (Stale stays at its first `since`).
  - `pub enum ReadError { NotConnected, ModelNotRecognised, FeatureNotOnModel, NoReply, LinkDropped, InvalidValue { what: &'static str, raw: u32 } }` (`thiserror`, user-facing messages).
  - `pub enum Reading<T> { Value { value: T, freshness: Freshness }, Unsupported { reason: String }, Error(ReadError) }` with `pub fn value(&self) -> Option<&T>`, `pub fn make_stale(self, since: Timestamp) -> Self` (only `Value` changes).
  - `pub struct Percent(u8)` with `pub fn new(u8) -> Option<Percent>` (None above 100), `pub fn get(self) -> u8`.
  - `pub struct Battery { pub percent: Percent, pub charging: Option<bool> }`.
  - `pub enum Part { Single, Left, Right, Case }`, `pub struct PartReading<T> { pub part: Part, pub reading: Reading<T> }`.
  - `pub enum DeviceClass { Headphones, Earbuds, Watch, Band, Ring, Mic, Other }`, `pub enum Brand { Sony }` (more variants as families land).
  - `pub struct DeviceId([u8; 16])` with `pub fn from_bytes([u8;16])`, `pub fn short(&self) -> String` (first 4 bytes, lowercase hex), `Display` = 32 hex chars, `FromStr` accepting 8 or 32 hex chars is **not** here (CLI resolves prefixes).

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn percent_rejects_above_100() { assert!(Percent::new(101).is_none()); assert_eq!(Percent::new(100).map(Percent::get), Some(100)); }
#[test] fn stale_keeps_first_since() {
    let f = Freshness::Live { received_at: Timestamp::from_millis(10) }
        .make_stale(Timestamp::from_millis(20)).make_stale(Timestamp::from_millis(30));
    assert_eq!(f, Freshness::Stale { since: Timestamp::from_millis(20) });
}
#[test] fn make_stale_leaves_unsupported_and_errors() {
    let r: Reading<u8> = Reading::Error(ReadError::NoReply);
    assert_eq!(r.clone().make_stale(Timestamp::from_millis(5)), r);
}
#[test] fn fixed_clock_advances_shared() { let c = Clock::fixed(Timestamp::from_millis(0)); let d = c.clone(); c.advance(250); assert_eq!(d.now(), Timestamp::from_millis(250)); }
#[test] fn device_id_short_is_8_hex() { assert_eq!(DeviceId::from_bytes([0xab; 16]).short(), "abababab"); }
```

- [ ] **Step 2:** `cargo nextest run -p dc-core` → FAIL (types missing).
- [ ] **Step 3:** Implement the types above; `lib.rs` re-exports them. No dependencies except `thiserror`.
- [ ] **Step 4:** `cargo nextest run -p dc-core` → PASS; gates pass.
- [ ] **Step 5:** Commit `dc-core: readings with freshness, battery, clock, device id`.

### Task 2: `dc-core` link state, action risk, write state

**Files:**
- Create: `crates/dc-core/src/{link.rs,write.rs,risk.rs}`

**Interfaces:**
- Consumes: `Timestamp` (Task 1).
- Produces:
  - `pub enum LinkState { Connecting, Connected { since: Timestamp }, Reconnecting { lost_at: Timestamp }, Lost { at: Timestamp }, NotConnected { last_seen: Option<Timestamp> } }`.
  - `pub enum SensitiveKind { HearingRisk, Irreversible, PersonalData }`, `pub enum ActionRisk { Read, Write, Sensitive(SensitiveKind) }`.
  - `pub enum WriteState<T> { Confirmed(T), Pending { requested: T, last_confirmed: T, since: Timestamp }, NotConfirmed { requested: T, last_confirmed: T } }` with:
    - `pub fn shown(&self) -> &T` (Confirmed value, or `last_confirmed`),
    - `pub fn request(self, value: T, now: Timestamp) -> Result<Self, WriteError>` (`WriteError::AlreadyPending` if Pending),
    - `pub fn observe(self, reported: T) -> Self` (device reported a value: becomes `Confirmed(reported)` in every state; a report that differs from `requested` while Pending also ends the write — the device is the truth),
    - `pub fn time_out(self) -> Self` (Pending → NotConfirmed; others unchanged).

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn pending_then_matching_report_confirms() {
    let s = WriteState::Confirmed(1u8).request(2, Timestamp::from_millis(0)).unwrap();
    assert_eq!(s.shown(), &1); assert_eq!(s.observe(2), WriteState::Confirmed(2));
}
#[test] fn timeout_keeps_last_confirmed() {
    let s = WriteState::Confirmed(1u8).request(2, Timestamp::from_millis(0)).unwrap().time_out();
    assert_eq!(s, WriteState::NotConfirmed { requested: 2, last_confirmed: 1 }); assert_eq!(s.shown(), &1);
}
#[test] fn second_request_while_pending_is_refused() {
    let s = WriteState::Confirmed(1u8).request(2, Timestamp::from_millis(0)).unwrap();
    assert_eq!(s.request(3, Timestamp::from_millis(1)), Err(WriteError::AlreadyPending));
}
#[test] fn different_report_while_pending_wins() {
    let s = WriteState::Confirmed(1u8).request(2, Timestamp::from_millis(0)).unwrap();
    assert_eq!(s.observe(3), WriteState::Confirmed(3));
}
```

- [ ] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** run → PASS, gates.
- [ ] **Step 5:** Commit `dc-core: link state, action risk and the write state machine (rule A5)`.

### Task 3: `dc-protocol` crate and Sony framing

**Files:**
- Create: `crates/dc-protocol/{Cargo.toml,src/lib.rs,src/sony/mod.rs,src/sony/frame.rs}`
- Create: `fuzz/Cargo.toml`, `fuzz/fuzz_targets/sony_frame.rs`
- Modify: `deny.toml` (exception `dc-protocol`), root `Cargo.toml` workspace deps (`thiserror`, `proptest`)

**Interfaces:**
- Produces (in `dc_protocol::sony::frame`):
  - `pub enum MessageType { Ack, Command1, Command2, Unknown(u8) }` with `from_byte`/`to_byte` (0x01, 0x0C, 0x0E).
  - `pub struct Frame { pub kind: MessageType, pub seq: u8, pub payload: Vec<u8> }`.
  - `pub fn encode(frame: &Frame) -> Vec<u8>`.
  - `pub struct Decoder` with `pub fn new() -> Self`, `pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Frame, FrameError>>`.
  - `pub enum FrameError { BadChecksum { expected: u8, got: u8 }, BadLength { declared: u32, actual: usize }, DanglingEscape, TooShort, TooLong }`.
- Values (derived-upstream: `sonyConfig.js` `Checksum`, `sonySocketBase.js` `_encodeSonyMessage`/`_decodeSonyMessage`/`_escapeBytes`/`_unescapeBytes`/`processData`):
  - Start `0x3E`, end `0x3C`, escape `0x3D`. Escape: byte `b` ∈ {3E,3C,3D} → `3D, b & 0xEF`. Unescape: `3D, x` → `x | 0x10`.
  - Body = `kind, seq, len (u32 big-endian), payload`. Checksum = sum of body bytes mod 256, appended after the body, escaped like the body. Frame = `3E ‖ esc(body) ‖ esc(checksum) ‖ 3C`.
  - Decoder: discard bytes until `3E`; a frame ends at the next `3C`; keep an unfinished frame for the next `push`. Cap a pending frame at 4096 bytes (`TooLong`, then resync at the next `3E`) — our limit (rule D5), not upstream.
  - Declared length must equal the unescaped payload length (BudsLink trusts the slice; we verify, A8).

- [ ] **Step 1: Write failing tests**

```rust
// derived-upstream: sonySocketV1.js _getProtocolInfo + sonySocketBase.js _encodeSonyMessage, c7d169b
#[test] fn encodes_get_protocol_info() {
    let f = Frame { kind: MessageType::Command1, seq: 0, payload: vec![0x00, 0x00] };
    assert_eq!(encode(&f), vec![0x3E, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x0E, 0x3C]);
}
// derived-upstream: sonySocketBase.js _escapeBytes, c7d169b
#[test] fn escapes_reserved_bytes_in_payload() {
    let f = Frame { kind: MessageType::Command1, seq: 1, payload: vec![0x3C] };
    // body 0C 01 00 00 00 01 3C, checksum 0C+01+01+3C = 0x4A
    assert_eq!(encode(&f), vec![0x3E, 0x0C, 0x01, 0x00, 0x00, 0x00, 0x01, 0x3D, 0x2C, 0x4A, 0x3C]);
}
#[test] fn decoder_handles_split_joined_and_noise() {
    let a = encode(&Frame { kind: MessageType::Ack, seq: 1, payload: vec![] });
    let b = encode(&Frame { kind: MessageType::Command1, seq: 0, payload: vec![0x11, 0x00, 0x48, 0x00] });
    let mut bytes = vec![0x00, 0x99]; bytes.extend(&a); bytes.extend(&b);
    let mut d = Decoder::new();
    let (first, rest) = bytes.split_at(5);
    let mut out = d.push(first); out.extend(d.push(rest));
    assert_eq!(out.len(), 2);
    assert!(matches!(&out[1], Ok(f) if f.payload == vec![0x11, 0x00, 0x48, 0x00]));
}
#[test] fn bad_checksum_is_an_error_and_decoder_continues() { /* flip checksum byte of one frame, follow with a good frame: [Err(BadChecksum{..}), Ok(_)] */ }
#[test] fn declared_length_mismatch_is_an_error() { /* hand-built frame declaring len 3 with 2 payload bytes → Err(BadLength{declared:3, actual:2}) */ }
proptest! { #[test] fn roundtrip(kind in prop_oneof![Just(0x01u8), Just(0x0C), Just(0x0E)], seq in 0u8..2, payload in proptest::collection::vec(any::<u8>(), 0..300)) {
    let f = Frame { kind: MessageType::from_byte(kind), seq, payload };
    let mut d = Decoder::new(); prop_assert_eq!(d.push(&encode(&f)), vec![Ok(f)]);
}}
```

- [ ] **Step 2:** `cargo nextest run -p dc-protocol` → FAIL.
- [ ] **Step 3:** Implement `frame.rs` (ported header per Global Constraints). Fuzz target feeds arbitrary chunks to one `Decoder` and must not panic.
- [ ] **Step 4:** tests PASS; `cargo +nightly fuzz run sony_frame -- -max_total_time=60` → no crash; gates.
- [ ] **Step 5:** Commit `dc-protocol: Sony frame codec (ported from BudsLink sonySocketBase)`.

### Task 4: Sony v1 messages

**Files:**
- Create: `crates/dc-protocol/src/sony/v1.rs`
- Test: unit tests + `insta` snapshots in `v1.rs`

**Interfaces:**
- Consumes: `Frame`, `MessageType` (Task 3).
- Produces (in `dc_protocol::sony::v1`):
  - `pub enum Request { ProtocolInfo, Firmware, SupportFunctions, Battery(BatteryKind), Equalizer, NcAsm { asm_type: u8 }, SetNcAsm(NcAsmSetting), SetEqPreset(EqPreset), SetEqBands { preset: EqPreset, bands: [i8; 6] } }` with `pub fn validate(&self) -> Result<(), MessageError>` (ambient level > 20 or a band outside −10..=10 → `OutOfRange`), `pub fn payload(&self, wind_supported: bool) -> Vec<u8>` (callers validate first; the session refuses invalid requests before sending) and `pub fn message_type(&self) -> MessageType` (all `Command1` in this plan).
  - `dc-protocol` depends on `dc-core` for `Part`, `Battery`, `Percent`, `DeviceClass` (both are headless and pure; rule C1 allows it).
  - `pub enum BatteryKind { Single, Dual, Case }` (0x00, 0x01, 0x02).
  - `pub enum ListeningMode { NoiseCancelling, Ambient, Wind, Off }`.
  - `pub struct NcAsmSetting { pub mode: ListeningMode, pub focus_on_voice: bool, pub ambient_level: u8 }` (`ambient_level` 0..=20).
  - `pub enum EqPreset { Off, Bright, Excited, Mellow, Relaxed, Vocal, TrebleBoost, BassBoost, Speech, Manual, Custom1, Custom2, Unknown(u8) }` (codes 00,10–17,A0,A1,A2).
  - `pub enum Message { ProtocolInfo { major: u8, minor: u8 }, Firmware(String), SupportFunctions(Vec<u8>), Battery { kind: BatteryKind, pushed: bool, parts: Vec<(Part, Option<Battery>)> }, NcAsm { setting: NcAsmSetting, pushed: bool }, Equalizer { preset: EqPreset, bands: [i8; 6], pushed: bool }, Unknown { opcode: u8, len: usize } }`; `pushed` = notification (NTFY) rather than reply (RET).
  - `pub fn decode(payload: &[u8]) -> Result<Message, MessageError>`; `pub enum MessageError { Empty, TooShort { opcode: u8, len: usize }, OutOfRange { what: &'static str, raw: u8 }, UnknownMode { m0: u8, m1: u8, m2: u8 }, BadUtf8 }`.
  - `pub fn asm_type_for(support: &[u8]) -> u8`.
- Values (derived-upstream: `sonyConfig.js` `PayloadTypeV1T1`, `BatteryType`, `BatteryStatus`, `EqualizerPreset`, `FunctionTypeV1T1`; `sonySocketV1.js` functions named in brackets):
  - Requests: ProtocolInfo `[00,00]`; Firmware `[04,02]`; SupportFunctions `[06,00]`; Battery `[10,kind]`; Equalizer `[56,01]`; NcAsm `[66,asm_type]` [`_getAmbientSoundControl`].
  - SetNcAsm [`setAmbientSoundControl`]: `[68, 02, on, wnr, code, 01, voice, level]` where `on` = 00 if Off else 11; `wnr` = 02 if `wind_supported` else 00; `code` = (wind supported: NC 02, Wind 01, else 00) / (not supported: NC 01, else 00); `level` = `max(1, ambient_level)` for Off and Ambient, else 00.
  - SetEqPreset `[58,01,preset,00]`; SetEqBands `[58,01,preset,06,b0+10..b5+10]` (bands −10..=10, checked by `validate`).
  - Decode RET/NTFY: 01 protocol info `[01, maj, min]`; 05 device info with `payload[1]==02`: `[05,02,len,bytes]` UTF-8 firmware; 07 support `[07,?,n,ids…]`; 11/13 battery: Single/Case `[op,kind,level,status]`, Dual `[op,01,l,ls,r,rs]` — a dual level of 0 means "not reported" → `None` (not 0%); status 00 → `Some(false)`, 01 → `Some(true)`, 03 (charged) → `Some(false)`, 02 → `None`; level > 100 → `OutOfRange`. Single → `Part::Single`; Case → `Part::Case`; Dual → Left, Right.
  - 67/69 NC/ASM, payload exactly 8 bytes [`_parseAmbientSoundControl`]: `m0=p[2], m1=p[3], m2=p[4]`; m0 00 → Off; m0 01 & m1 00 → m2 00 Ambient else NC; m0 01 & m1 02 → m2 00 Ambient, 01 Wind, 02 NC; anything else → `UnknownMode`; voice `p[6]==01`; level `p[7]`, > 20 → `OutOfRange` (**deviation:** BudsLink substitutes 10).
  - 57/59 EQ, payload exactly 10 bytes, `p[3]==6`: preset `p[2]`, bands `p[4..10]` raw 0..=20 → raw−10, else `OutOfRange`.
  - Any other opcode → `Unknown { opcode, len }`.
  - `asm_type_for`: contains 0x62 → 0x02; else 0x63 → 0x03; else 0x61 → 0x01; else 0x02 [`_getCurrentState`].

- [ ] **Step 1: Write failing tests** (each with a derived-upstream comment)

```rust
#[test] fn set_nc_on_xm4() { let r = Request::SetNcAsm(NcAsmSetting { mode: ListeningMode::NoiseCancelling, focus_on_voice: false, ambient_level: 12 });
    assert_eq!(r.payload(true), vec![0x68, 0x02, 0x11, 0x02, 0x02, 0x01, 0x00, 0x00]); }
#[test] fn set_ambient_12_voice_xm4() { /* → [68,02,11,02,00,01,01,0C] */ }
#[test] fn set_off_keeps_level_at_least_1() { /* Off, level 0 → [68,02,00,02,00,01,00,01] */ }
#[test] fn set_nc_without_wind() { /* payload(false) NC → [68,02,11,00,01,01,00,00] */ }
#[test] fn decodes_single_battery_reply() { assert_eq!(decode(&[0x11, 0x00, 0x48, 0x00]).unwrap(),
    Message::Battery { kind: BatteryKind::Single, pushed: false, parts: vec![(Part::Single, Some(Battery { percent: Percent::new(72).unwrap(), charging: Some(false) }))] }); }
#[test] fn dual_zero_level_is_not_reported() { /* [13,01,00,00,3D,01] → pushed:true, Left None, Right 61% charging */ }
#[test] fn decodes_nc_asm_ambient() { /* [67,02,01,02,00,01,01,0C] → Ambient, voice true, level 12 */ }
#[test] fn decodes_nc_asm_wind_and_nc() { /* m2 01 → Wind; m2 02 → NC */ }
#[test] fn out_of_range_values_are_errors() {
    assert!(matches!(decode(&[0x11, 0x00, 0x65, 0x00]), Err(MessageError::OutOfRange { what: "battery level", raw: 0x65 })));
    assert!(matches!(decode(&[0x69, 0x02, 0x01, 0x02, 0x00, 0x01, 0x00, 0x15]), Err(MessageError::OutOfRange { what: "ambient level", raw: 0x15 })));
    assert!(matches!(decode(&[0x57, 0x01, 0xA0, 0x06, 0, 0, 21, 0, 0, 0]), Err(MessageError::OutOfRange { what: "eq band", .. })));
    assert!(matches!(decode(&[0x67, 0x02, 0x01, 0x05, 0x00, 0x01, 0x00, 0x00]), Err(MessageError::UnknownMode { .. })));
}
#[test] fn decodes_eq_and_unknown_preset() { /* [57,01,A1,06,0A,0C,0D,0A,09,0B] → Custom1, [0,2,3,0,-1,1]; preset 0x77 → Unknown(0x77) */ }
#[test] fn decodes_firmware_and_protocol_info() { /* [05,02,05,'2','.','5','.','0'] → "2.5.0"; [01,02,00] → 2.0; invalid UTF-8 → BadUtf8 */ }
#[test] fn unknown_opcode_is_kept() { assert_eq!(decode(&[0xEE, 1, 2]).unwrap(), Message::Unknown { opcode: 0xEE, len: 3 }); }
#[test] fn validate_refuses_out_of_range_requests() { /* SetEqBands bands [11,0,0,0,0,0] → Err(OutOfRange{what:"eq band",..}); SetNcAsm level 21 → Err(OutOfRange{what:"ambient level",..}) */ }
#[test] fn asm_type_selection() { assert_eq!(asm_type_for(&[0x11, 0x62, 0x63]), 0x02); assert_eq!(asm_type_for(&[0x63]), 0x03); assert_eq!(asm_type_for(&[0x61]), 0x01); assert_eq!(asm_type_for(&[]), 0x02); }
proptest! { #[test] fn decode_never_panics(p in proptest::collection::vec(any::<u8>(), 0..64)) { let _ = decode(&p); } }
```

- [ ] **Step 2:** run → FAIL. **Step 3:** implement `v1.rs`. **Step 4:** PASS, gates.
- [ ] **Step 5:** Commit `dc-protocol: Sony v1 messages for battery, listening mode, EQ, device info`.

### Task 5: Sony model table and matching

**Files:**
- Create: `crates/dc-protocol/src/sony/models.rs`, `crates/dc-protocol/src/model.rs`

**Interfaces:**
- Consumes: `DeviceClass`, `Part` (dc-core).
- Produces:
  - In `dc_protocol::model`: `pub struct DeviceFacts<'a> { pub name: Option<&'a str>, pub modalias: Option<&'a str>, pub uuids: &'a [Uuid128] }` (`pub struct Uuid128(pub [u8; 16])` with `pub const fn parse(&str) -> Option<Self>`); `pub enum Family { SonyV1, SonyV2 }`; `pub struct ModelMatch { pub model: &'static ModelEntry, pub family: Family, pub profile_uuid: Uuid128 }`; `pub enum MatchResult { Matched(ModelMatch), NotSupported, NeedsModalias }`; `pub fn match_device(facts: &DeviceFacts<'_>) -> MatchResult`.
  - `pub struct ModelEntry { pub name: &'static str, pub class: DeviceClass, pub modalias_prefix: Option<&'static str>, pub name_contains: &'static str, pub parts: &'static [Part], pub caps: SonyCaps }`; `pub struct SonyCaps { pub ambient_sound_control: bool, pub wind_noise_reduction: bool, pub equalizer_six_bands: bool, pub equalizer_ten_bands: bool, pub speak_to_chat: bool, pub audio_upsampling: bool, pub auto_power_off_when_taken_off: bool, pub pause_when_taken_off: bool, pub voice_notifications: bool, pub dual_connection: bool, pub no_noise_cancelling: bool }`.
  - `pub static SONY_MODELS: [ModelEntry; 23]`.
- Values (derived-upstream: `sonyDevice.js` `isSony`, `SonyUUIDv1`, `SonyUUIDv2`; `deviceConfigs/*.js`):
  - v1 UUID `96cc203e-5068-46ad-b32d-e316f5e069ba`, v2 UUID `956c7b26-d49a-4ba8-b03f-b17d393cb6e2`. The family is the UUID the device advertises (v1 checked first).
  - Matching: Sony UUID absent → `NotSupported`; present but no modalias → `NeedsModalias` (BudsLink "pending"); else first entry whose `modalias_prefix` is a substring of the modalias, or whose `name_contains` is a substring of the name (BudsLink regex `/.*X.*/` = substring).
  - Parts: `batterySingle` → `[Single]`; `batteryDual` → `[Left, Right]`, plus `Case` if `batteryCase`. Class: names starting `WH-` → Headphones; `WF-`, `LinkBuds` → Earbuds; `WI-` → Earbuds (neckband; revisit with the mock); `Sony-ULT` → per its config.
  - The 23 entries, translated one per file: LinkBuds, LinkBudsFit, LinkBudsS, Sony-ULT, WF-1000XM3, WF-1000XM4, WF-1000XM5, WF-1000XM6, WF-C500, WF-C510, WF-C700N, WF-C710N, WF-SP800N, WH-1000XM2, WH-1000XM3, WH-1000XM4, WH-1000XM5, WH-1000XM6, WH-CH720N, WH-XB900N, WH-XB910N, WI-C100, WI-SP600N. Each entry gets a `// derived-upstream: deviceConfigs/<file>.js, c7d169b` comment. WH-1000XM4: prefix `v054Cp0D58`, parts `[Single]`, caps ambient, wind, six-band EQ, speak-to-chat, upsampling, auto power off when taken off, pause when taken off, voice notifications, dual connection.

- [ ] **Step 1: Write failing tests**

```rust
const V1: &str = "96cc203e-5068-46ad-b32d-e316f5e069ba";
#[test] fn xm4_matches_by_modalias_on_v1() {
    let u = [Uuid128::parse(V1).unwrap()];
    let r = match_device(&DeviceFacts { name: Some("Studio Cans"), modalias: Some("bluetooth:v054Cp0D58d0C00"), uuids: &u });
    assert!(matches!(r, MatchResult::Matched(m) if m.model.name == "WH-1000XM4" && m.family == Family::SonyV1));
}
#[test] fn name_match_when_modalias_unknown_prefix() { /* name "WH-1000XM4", modalias "bluetooth:v0000p0000" → WH-1000XM4 */ }
#[test] fn no_sony_uuid_is_not_supported() { /* uuids [] → NotSupported */ }
#[test] fn missing_modalias_needs_modalias() { /* v1 uuid, modalias None → NeedsModalias */ }
#[test] fn v2_uuid_selects_v2_family() { /* v2 uuid + "v054Cp0DF0" → WH-1000XM5, Family::SonyV2 */ }
#[test] fn table_has_23_unique_names() { /* names unique, len 23 */ }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement (model table is one coherent table; may exceed 800 lines, rule C7). **Step 4:** PASS, gates.
- [ ] **Step 5:** Commit `dc-protocol: Sony model table (23 models) and device matching`.

### Task 6: `dc-transport` seam and the recorded transport

**Files:**
- Create: `crates/dc-transport/{Cargo.toml,src/lib.rs,src/link.rs,src/recorded.rs,src/fixture.rs}`
- Modify: `deny.toml`, workspace deps (`tokio` with `rt-multi-thread,macros,sync,time`, `futures-core`)

**Interfaces:**
- Consumes: `Uuid128` (Task 5). `dc-transport` depends on `dc-protocol` for `Uuid128` only.
- Produces:
  - `pub struct BtAddr([u8; 6])` (`Display` only inside this crate and `dc-api`; `Debug` prints `**:**:**:**:**:**`).
  - `pub struct PairedDevice { pub addr: BtAddr, pub name: Option<String>, pub modalias: Option<String>, pub uuids: Vec<Uuid128>, pub connected: bool }`.
  - `pub enum LinkProfile { Rfcomm { service: Uuid128 } }`.
  - `pub struct Link { pub rx: tokio::sync::mpsc::Receiver<Vec<u8>>, pub tx: tokio::sync::mpsc::Sender<Vec<u8>> }` — the link is closed when `rx` yields `None`; dropping `Link` closes it.
  - `pub enum TransportEvent { Connected(BtAddr), Disconnected(BtAddr), Changed(BtAddr) }`.
  - `pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;`
  - `pub trait Transport: Send + Sync { fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>>; fn open(&self, addr: BtAddr, profile: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>>; fn events(&self) -> tokio::sync::mpsc::Receiver<TransportEvent>; }` (boxed futures keep it dyn-compatible).
  - `pub enum TransportError { AdapterMissing, AdapterOff, NotPaired, NotConnected, ProfileBusy, Timeout, Os(String) }`.
  - `pub struct Fixture { pub header: Vec<(String, String)>, pub lines: Vec<FixtureLine> }`, `pub struct FixtureLine { pub at_ms: u64, pub dir: Dir, pub bytes: Vec<u8> }`, `pub enum Dir { In, Out }`; `pub fn parse(text: &str) -> Result<Fixture, FixtureError>`, `pub fn render(&Fixture) -> String`.
  - Format: `# key: value` header lines (`provenance`, `model`, `firmware`, `os`, `date`, `address: 02:00:00:00:00:01`, `name: Studio Cans`), then `<ms> in|out <hex bytes separated by spaces>`.
  - `pub struct RecordedTransport` with `pub fn new(device: PairedDevice, fixture: Fixture) -> Self`, `pub fn disconnect_at(self, ms: u64) -> Self`, `pub fn busy(self) -> Self` (open fails `ProfileBusy`). `open` returns a `Link` whose `rx` delivers each `in` line when tokio time reaches `at_ms`, and checks every chunk written to `tx` against the next `out` line in order; a mismatch closes the link and records `pub fn mismatches(&self) -> Vec<String>`.

- [ ] **Step 1: Write failing tests** (`#[tokio::test(start_paused = true)]`)

```rust
#[test] fn fixture_roundtrip() { let t = "# provenance: derived-upstream\n0 out 3e 0c 00\n120 in 3e 01 3c\n"; assert_eq!(render(&parse(t).unwrap()), t); }
#[tokio::test(start_paused = true)] async fn replays_in_lines_on_time_and_checks_out() { /* write the expected out, advance 120ms, receive in bytes; mismatches() empty */ }
#[tokio::test(start_paused = true)] async fn wrong_write_is_recorded_and_closes() { /* write other bytes → rx yields None, mismatches().len()==1 */ }
#[tokio::test(start_paused = true)] async fn disconnect_at_closes_link_and_emits_event() { /* events() yields Disconnected */ }
#[tokio::test] async fn busy_open_fails() { /* open → Err(TransportError::ProfileBusy) */ }
#[test] fn addr_debug_is_masked() { assert_eq!(format!("{:?}", BtAddr([2,0,0,0,0,1])), "**:**:**:**:**:**"); }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS, gates.
- [ ] **Step 5:** Commit `dc-transport: the Transport seam, fixtures and the recorded transport`.

### Task 7: BlueZ backend (Linux)

**Files:**
- Create: `crates/dc-transport/src/bluez.rs` (`#[cfg(target_os = "linux")]`)
- Modify: `crates/dc-transport/Cargo.toml` (`[target.'cfg(target_os = "linux")'.dependencies] bluer = { version = "0.17", features = ["bluetoothd", "rfcomm"] }`, `dbus = { version = "0.9", features = ["vendored"] }`)

**Interfaces:**
- Consumes: Task 6 types.
- Produces: `pub struct BluezTransport` with `pub async fn new() -> Result<Self, TransportError>` implementing `Transport`; `pub(crate) fn modalias_string(source: &str, vendor: u32, product: u32, device: u32) -> String`; `pub(crate) fn map_bluer_error(e: &bluer::Error) -> TransportError`.
- Behaviour (derived-upstream: `profileManager.js` `_registerProfile`, `acquireFd`; `socketByProfile.js` `startSocket`):
  - `paired_devices`: default adapter (missing → `AdapterMissing`, powered off → `AdapterOff`); devices with `is_paired()`; name, UUIDs, `connected`, modalias string `bluetooth:v{vendor:04X}p{product:04X}d{device:04X}` (format of BlueZ `Modalias`, which BudsLink matches by substring).
  - `open(addr, Rfcomm { service })`: register a BlueZ profile for `service` with role client, `require_authentication: false`, `require_authorization: false`; call `device.connect_profile(&service)`; accept the incoming connect request → `bluer::rfcomm::Stream`; spawn a reader task (chunks up to 1024 bytes → `rx`, bounded channel 64) and a writer task (`tx` → stream). EOF or error closes `rx`. Timeout 10 s → `Timeout`.
  - Error mapping: BlueZ `org.bluez.Error.InProgress`/`AlreadyConnected`/`NotAvailable` on `connect_profile` and "profile already registered" → `ProfileBusy`; `NotConnected` → `NotConnected`; others → `Os(message)` with no address in the message.
  - `events`: adapter device events for paired devices → `TransportEvent`.

- [ ] **Step 1: Write failing tests** (pure helpers only; no hardware, rule E5)

```rust
#[test] fn modalias_format_matches_bluez() { assert_eq!(modalias_string("bluetooth", 0x054C, 0x0D58, 0x0C00), "bluetooth:v054Cp0D58d0C00"); }
#[test] fn busy_profile_maps_to_typed_error() { /* construct bluer::Error { kind: ErrorKind::InProgress/AlreadyConnected, .. } → ProfileBusy */ }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; `cargo check -p dc-transport --target x86_64-pc-windows-msvc` and `--target aarch64-apple-darwin` still pass (backend is cfg-gated); gates.
- [ ] **Step 5:** Commit `dc-transport: BlueZ RFCOMM backend over D-Bus (bluer, vendored libdbus)`.

### Task 8: `dc-api` Sony v1 session

**Files:**
- Create: `crates/dc-api/{Cargo.toml,src/lib.rs,src/snapshot.rs,src/session/mod.rs,src/session/sony_v1.rs}`
- Create: `crates/dc-api/tests/fixtures/xm4_init_derived.txt` (hand-written from BudsLink, `provenance: derived-upstream`)
- Test: `crates/dc-api/tests/sony_v1_session.rs`

**Interfaces:**
- Consumes: Tasks 1–6.
- Produces:
  - `pub struct DeviceSnapshot { pub id: DeviceId, pub name: Option<String>, pub model: Option<&'static str>, pub class: Option<DeviceClass>, pub link: LinkState, pub battery: Vec<PartReading<Battery>>, pub listening: Reading<WriteState<NcAsmSetting>>, pub equalizer: Reading<WriteState<Equalizer>>, pub firmware: Reading<String> }`, `pub struct Equalizer { pub preset: EqPreset, pub bands: [i8; 6] }` (re-exported types from `dc-protocol` are wrapped/re-exported by `dc-api` so front ends never import `dc-protocol`).
  - `pub enum Setting { Listening(NcAsmSetting), EqPreset(EqPreset), EqBands([i8; 6]) }`.
  - `pub enum WriteOutcome { Confirmed, NotConfirmed }`.
  - `pub(crate) async fn run_sony_v1(link: Link, model: &'static ModelEntry, clock: Clock, state: watch::Sender<DeviceSnapshot>, commands: mpsc::Receiver<SessionCommand>)`; `pub(crate) enum SessionCommand { Set(Setting, oneshot::Sender<Result<WriteOutcome, ApiError>>), Refresh, Close }`.
- Behaviour (derived-upstream: `sonySocketV1.js` `sendInit`, `_requestDeviceInfoSupportFunctions`, `_getCurrentState`, `handleMessageType1`; `sonySocketBase.js` `_sendAndWaitAck`, `_encodeAck`, `waitForResponse`):
  - Sequence: our outgoing frames alternate seq 0,1,0… starting at 0. Every incoming `Command1`/`Command2` frame is answered with an `Ack` frame carrying `1 - seq` and empty payload.
  - One request in flight: send, wait up to **300 ms** for an `Ack`; then the next.
  - Init: ProtocolInfo, wait for reply (opcode 01) up to **5 s**, re-asked up to **3** attempts (reads may be re-asked); Firmware; SupportFunctions, same 5 s × 3; then reads for each part kind in the model (`Single`/`Dual`/`Case`), `Equalizer` if `equalizer_six_bands`, `NcAsm { asm_type_for(support) }` if `ambient_sound_control`. Features off in the model → `Reading::Unsupported { reason: "<feature> is not on <model>" }`. Init failure → `firmware`/`battery`/... `Error(NoReply)`.
  - Freshness: reply (`pushed: false`) → `Snapshot { read_at: clock.now() }`; notification → `Live { received_at }`. Decode errors on one message → that reading becomes `Error(InvalidValue { .. })`; the session continues (A9).
  - Write: refuse if the feature is not in the model (`ApiError::FeatureNotOnModel`), the device is not connected, or `Request::validate` fails (`ApiError::InvalidValue`); `WriteState::request`; send the SET once; wait 300 ms for `Ack`; then send the matching GET (a read) and wait up to 5 s for the reply or a notification; on a report `observe(value)` and answer `Confirmed` if it equals the request, else `NotConfirmed`; on timeout `time_out()` → `NotConfirmed`. **Never resend the SET** (A5; deviation from BudsLink recorded in Task 10).
  - Link closed: every `Value` becomes `make_stale(now)`; Pending writes → `time_out()`; `link = Lost { at }`; the session returns.
  - Spans: `tracing::info_span!("session", device = %id.short())`; no frame bytes in logs.

- [ ] **Step 1: Write failing tests** (`start_paused`, fixed clock, `RecordedTransport`)

```rust
#[tokio::test(start_paused = true)] async fn init_reads_battery_mode_eq_firmware() {
    // fixture: init exchange for WH-1000XM4 (derived-upstream); expect battery Single 72% Snapshot,
    // listening Confirmed(NC, voice false, level 0), EQ Confirmed(Custom1 [0,2,3,0,-1,1]), firmware "2.5.0"; no mismatches.
}
#[tokio::test(start_paused = true)] async fn acks_every_incoming_command() { /* incoming NTFY seq 0 → we write Ack seq 1 */ }
#[tokio::test(start_paused = true)] async fn notification_is_live() { /* NTFY battery 0x13 at t=2000 → Live { received_at: 2000 } */ }
#[tokio::test(start_paused = true)] async fn write_confirmed_by_read_back() { /* Set Ambient 12 → Pending; Ack; GET; reply matches → Confirmed, outcome Confirmed */ }
#[tokio::test(start_paused = true)] async fn write_without_answer_is_not_confirmed_and_not_resent() { /* no reply → after 5 s NotConfirmed { last_confirmed: NC }; fixture shows exactly one SET out line */ }
#[tokio::test(start_paused = true)] async fn link_drop_during_write() { /* disconnect_at mid-write → listening NotConfirmed, battery Stale { since: drop time }, link Lost */ }
#[tokio::test(start_paused = true)] async fn feature_not_on_model_is_refused() { /* model entry with equalizer_six_bands=false: EqPreset → Err(FeatureNotOnModel), equalizer Unsupported */ }
#[tokio::test(start_paused = true)] async fn bad_value_marks_reading_error_and_continues() { /* battery level 0x65 → battery Error(InvalidValue), later valid NTFY → Live value */ }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; coverage `cargo llvm-cov -p dc-api` ≥ 85% lines; gates.
- [ ] **Step 5:** Commit `dc-api: Sony v1 session with confirmed writes and stale-on-drop`.

### Task 9: `dc-api` device manager, tickets, device ids

**Files:**
- Create: `crates/dc-api/src/{manager.rs,ticket.rs,device_id.rs,error.rs}`
- Test: `crates/dc-api/tests/manager.rs`

**Interfaces:**
- Consumes: Task 8, `Transport`.
- Produces:
  - `pub struct ManagerConfig { pub id_key: [u8; 32], pub reconnect_backoff_ms: Vec<u64> }` (default backoff `[1000, 2000, 5000, 10000, 30000]`, repeating the last).
  - `pub fn load_or_create_id_key(dir: &Path) -> Result<[u8; 32], ApiError>` (file `device-key`, 32 random bytes from `getrandom`, mode 0600 on Unix).
  - `pub(crate) fn device_id(key: &[u8; 32], addr: &BtAddr) -> DeviceId` = first 16 bytes of `blake3::keyed_hash(key, addr bytes)`.
  - `pub type Repaint = Arc<dyn Fn() + Send + Sync>`.
  - `pub struct DeviceManager` with `pub fn start(transport: Arc<dyn Transport>, clock: Clock, repaint: Repaint, config: ManagerConfig) -> Result<Self, ApiError>` (spawns its own multi-thread runtime, 2 workers), `pub fn devices(&self) -> Vec<DeviceSnapshot>` (non-blocking, sorted by name then id, rule A7), `pub fn subscribe(&self) -> mpsc::Receiver<DeviceEvent>` (bounded 256; full → oldest change coalesced, never blocks a session), `pub fn set(&self, id: &DeviceId, s: Setting) -> Ticket<WriteOutcome>`, `pub fn refresh(&self, id: &DeviceId) -> Ticket<()>`, `pub fn shutdown(self) -> Ticket<()>` (closes every link).
  - `pub struct Ticket<T>` with `pub fn poll(&self) -> Option<Result<T, ApiError>>` and `pub fn wait(self) -> Result<T, ApiError>` (blocking; documented "never on a UI thread").
  - `pub enum DeviceEvent { Changed(DeviceId) }`.
  - `pub enum ApiError { DeviceUnknown, NotConnected, FeatureNotOnModel { feature: &'static str, model: &'static str }, WritePending, InvalidValue { what: &'static str }, ControlChannelBusy, Transport(String), Shutdown }`.
- Behaviour:
  - At start and on `TransportEvent`: list paired devices; `match_device`; `NotSupported` devices are listed with `model: None` and all readings `Error(ModelNotRecognised)`; `NeedsModalias` re-checked on `Changed`; `SonyV2` → readings `Unsupported { reason: "Sony protocol v2 is not ported yet" }`; connected `SonyV1` → `open(Rfcomm { service: profile_uuid })` and run the session.
  - `ProfileBusy` → readings `Error(..)`, `ApiError::ControlChannelBusy` for writes, snapshot keeps `link = Connected` (audio is connected) and retries the open on the backoff schedule.
  - Disconnect → `Lost { at }` then `Reconnecting` while the device is connected per BlueZ; reopen on backoff; cancel on shutdown.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn device_id_is_keyed_and_stable() { /* same key+addr → same id; other key → different id */ }
#[tokio::test(start_paused = true)] async fn lists_and_runs_xm4() { /* recorded transport → devices()[0].model == Some("WH-1000XM4"), battery Snapshot */ }
#[tokio::test(start_paused = true)] async fn unknown_device_is_listed_not_recognised() { /* PairedDevice without Sony uuid → ModelNotRecognised */ }
#[tokio::test(start_paused = true)] async fn open_busy_reports_error_reading() { /* busy() → readings Error, set() → Err(ControlChannelBusy) */ }
#[tokio::test(start_paused = true)] async fn reconnect_after_disconnect() { /* disconnect_at 3000 → Lost then Reconnecting, values Stale; after backoff and a second init → Connected, fresh Snapshot */ }
#[tokio::test(start_paused = true)] async fn repaint_called_on_change() { /* counter in repaint closure increases after init */ }
#[tokio::test(start_paused = true)] async fn shutdown_closes_links() { /* after shutdown().wait(), recorded link observed closed */ }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS, gates.
- [ ] **Step 5:** Commit `dc-api: device manager, keyed device ids, tickets, reconnect`.

### Task 10: `dc-cli`, recording, first observed fixtures

**Files:**
- Create: `crates/dc-cli/{Cargo.toml,src/main.rs,src/render.rs,src/args.rs}`
- Create: `crates/dc-cli/tests/cli.rs` (uses `--replay`)
- Create: `fixtures/sony/wh-1000xm4/` (observed recordings, Step 7)
- Modify: `deny.toml`, `docs/devices.md`, `docs/upstream-sync.md`, `README.md` (usage section)

**Interfaces:**
- Consumes: `dc-api`, `dc-core` only (rule C1; the CI boundaries check enforces it).
- Produces (`dc` binary, clap):
  - `dc list` — one line per paired device: short id, name, model or "not recognised", link state.
  - `dc status <device>` — battery per part, listening mode, ambient level, focus on voice, EQ, firmware; every value followed by its freshness (`live, 14:32:05` / `read 14:31:50` / `stale since 14:29:10`), `—` and the reason for unknown/unsupported/error.
  - `dc set <device> mode nc|ambient|wind|off [--level 0-20] [--voice on|off]`, `dc set <device> eq <preset>`, `dc set <device> eq-bands <b1..b6>` — prints `Waiting for <name> to confirm…`, then `Confirmed` or `Not confirmed: still on <value>` (exit code 3).
  - `dc watch <device>` — prints a line on every change until Ctrl-C.
  - `dc record <device> --out <file>` — like `watch`, but also writes every frame in both directions to a fixture with address and name replaced (`02:00:00:00:00:01`, `Studio Cans`) and a header the user completes (`firmware`, `os`, `date`); prints a reminder to check the file before committing.
  - Global: `--replay <fixture>` (uses `RecordedTransport`, exposed by `dc-api` as `dc_api::testing::recorded(fixture_text)`), `--trace-frames` (logs frames, says so on start).
  - `<device>` = id prefix (≥ 4 hex chars) or exact name; ambiguous → error listing candidates by short id.
- Copy: messages name device, model and part; errors say what to do (`Another app is using the control channel of Studio Cans (WH-1000XM4). Close it (for example: systemctl --user stop sonyd) and try again.`).

- [ ] **Step 1: Write failing tests** (`assert_cmd`, fixtures from Task 8)

```rust
#[test] fn status_shows_freshness_for_every_value() { /* dc --replay xm4_init_derived.txt status studio → contains "72%  read" and "Noise Cancelling" and "2.5.0" */ }
#[test] fn set_not_confirmed_exits_3() { /* replay fixture without read-back → stdout "Not confirmed: still on Noise Cancelling", code 3 */ }
#[test] fn ambiguous_device_lists_candidates() { /* two devices named alike → exit 2, lists short ids */ }
#[test] fn busy_channel_message() { /* busy replay → message above */ }
```

- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS, gates.
- [ ] **Step 5: Docs.** `docs/upstream-sync.md`: brand module row `sony (frame, v1, models)` → BudsLink files, synced to `c7d169b`; deviations table rows: (1) writes never re-sent, confirmed by read-back (BudsLink re-sends pending requests up to 4 times and moves on after a 300 ms missed ack); (2) out-of-range ambient level / battery / EQ band are errors (BudsLink substitutes 10 or clamps); (3) declared frame length verified. `docs/devices.md`: 23 Sony rows, v1 models 🟡 Untested on Linux, v2 models — Not ported. Commit `dc-cli: list, status, set, watch, record, replay`.
- [ ] **Step 6: Hardware check (owner, Linux).** Stop sonyd first:

```bash
systemctl --user stop sonyd
```

Then: `dc list` shows the XM4 as WH-1000XM4; `dc status` shows battery and mode marked `read …`; `dc set <xm4> mode ambient --level 12` → `Confirmed` and the headphones switch; `dc set <xm4> eq bass_boost` → `Confirmed`; switch the headphones off → `dc watch` shows `stale since …`, on again → fresh values. Afterwards `systemctl --user start sonyd`.
- [ ] **Step 7: Observed fixtures.** `dc record <xm4> --out fixtures/sony/wh-1000xm4/init-and-mode.txt` during Step 6; owner fills firmware/OS/date; check no real address or name; add a test in `crates/dc-api/tests/sony_v1_session.rs` replaying it (`// observed: WH-1000XM4, fw <x>, Ubuntu <y>, 2026-xx-xx`). Mark WH-1000XM4 ✅ Verified on Linux in `docs/devices.md` with what was checked. Commit `Observed WH-1000XM4 fixtures; mark it Verified on Linux`.

---

## After this plan

Next plans, in order: XM4 remaining settings (speak-to-chat, DSEE, auto power off, pause when taken off, voice notifications, multipoint indicator); Sony v2 messages; M2 app shell (preceded by the two approved mock changes: Linux no-blur state, Inter font).
