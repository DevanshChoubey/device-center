# XM4 remaining settings — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** From `dc`, the owner's WH-1000XM4 shows and changes speak-to-chat (on/off, sensitivity,
duration), DSEE, pause when taken off, auto power off and voice notifications, and shows which
paired devices are connected and which one is playing. Every value carries its freshness, and a
change is applied only when the device confirms it.

**Architecture:** this plan follows the M0+M1 path end to end.
- `dc-protocol::sony::v1` gains the messages for these settings and a channel-aware `decode`.
  Voice notifications and the paired-host list travel on Command 2.
- The model table gains the capability flags upstream uses for these features.
- The `dc-api` Sony v1 session reads them at init, stores them as
  `Reading<WriteState<_>>`, writes them with read-back confirmation, and publishes them in
  `DeviceSnapshot`.
- `dc-cli` adds `set` subcommands and status lines.

**Tech Stack:** as M0+M1: Rust 1.100, tokio, clap, thiserror, cargo-nextest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-29-device-center-design.md`:
- §5.2 and the XM4 caps line at :131-133
- §5.4 (writes)
- §6 (testing)
- §8 M1

Rules: `docs/engineering-rules.md`. Upstream: BudsLink `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`:
- `src/lib/devices/sony/{sonyConfig,sonySocketBase,sonySocketV1,sonyDevice}.js`
- `src/lib/devices/sony/deviceConfigs/*.js`
- `src/lib/devices/deviceUtils.js`

Before writing protocol code, clone that commit into a scratch directory outside the repo:

```bash
git clone https://github.com/maniacx/BudsLink.git <scratch>/budslink
git -C <scratch>/budslink checkout c7d169b
```

**Builds on:** branch `m0-m1-sony-linux` (PR DevanshChoubey/device-center#2). Work on the branch
`xm4-settings`, cut from it.

**Not in this plan:**
- Connect, disconnect and unpair of paired hosts. Unpair is a sensitive action under rule A4, so
  it gets its own plan.
- Pairing mode.
- The DSEE/codec indicator (`14 00`).
- Voice-notification volume (not on the XM4).
- The Sony v2 message set.
- The app screens.

## Calls made in this plan (owner to check)

1. **DSEE reply type byte.**
   - Upstream sends GET `E6 02` and SET `E8 02 00 vv`, but its dispatcher parses `E7/E9` only
     when `payload[1] == 0x01` (sonySocketV1.js:494-526, 876-882). So upstream never decodes a
     DSEE reply.
   - We accept both `01` and `02` as the DSEE inquired type and record this as a deviation.
   - The owner's hardware check settles which byte is right, and the observed capture then narrows
     it to one.
   - Cost if wrong: an unrelated `E7 01` reply would be shown as DSEE.
2. **Auto power off is read at init.**
   - Upstream v1 never reads it: `_getCurrentState` tests a field it never assigns
     (sonySocketV1.js:61, 1015).
   - We read `F6 04`, and record this as a deviation.
3. **The paired-host list is asked once at init** (`36 01` on Command 2), on models with the
   routing indicator.
   - Upstream v1 never asks; it only takes pushes. Upstream v2 asks at init.
   - The response is untested on a v1 device, so it is a hardware-checklist item.
   - With no reply, the reading is `Error(NoReply)` and nothing else changes.
4. **Read order.** We keep the existing battery, EQ, NC order and then add: voice notifications,
   DSEE, pause when taken off, auto power off, speak-to-chat, speak-to-chat config, paired hosts.
   - Upstream reads voice notifications before EQ.
   - Reads are independent, and keeping the order leaves every existing fixture untouched.
5. **Unnamed constant bytes are not checked on decode, but are sent as upstream sends them.**
   These are `payload[2]` (and `[4]`) in SYSTEM replies and `payload[1..3]` in voice
   notifications, which upstream does not check either.
   - A value byte outside its known set is a typed error.
   - Booleans outside `00/01` are `OutOfRange`.
   - Enums keep `Unknown(raw)` and are refused on write.
   - Upstream silently drops such messages. We show the error instead.
6. **The mock is wrong for the XM4.**
   - `design/mock/index.html:438, 629, 718` shows "Auto power off: After 30 minutes".
   - The XM4 has on/off only (deviceConfigs/WH-1000XM4.js:18 has no `automaticPowerOffByTime`).
   - This plan does not touch the mock. Task 6 adds the needed mock change to
     `docs/m1-follow-ups.md`, to be made and approved before M2 builds that screen.
7. **Timed auto power off is implemented in protocol and session** even though the XM4 lacks it,
   because the WH-1000XM3 (the other v1 model) has it. It lands Untested, like every model except
   the XM4.

## Global Constraints

- Library crates: no `unwrap`/`expect`/`panic!`/indexing/`todo!`; `thiserror` errors; every public
  item documented; no `f32`/`f64`; no `_ =>` over our enums; open device values keep `Unknown(raw)`.
- `dc-protocol`: no I/O, no async, no clock, no OS crates.
- Only `dc-transport` and `dc-api` see a Bluetooth address. Paired-host addresses never leave
  `dc-api`. Logs use `DeviceId::short()`, never an address or name, the paired-host names included.
  No raw frames in logs unless `--trace-frames`.
- Every expected value in a test carries a provenance comment: `// derived-upstream: <file>:<function>, c7d169b`
  (add ", computed by hand from the algorithm" where bytes were hand-computed) or `// observed: …`.
- Test addresses `02:00:00:xx:xx:xx`; test names fictional ("Studio Cans", hosts "Desk Laptop",
  "Pocket Phone").
- A write is applied only on device confirmation (read-back or report equal to the target). It is
  never re-sent, and never built from a stale or unknown value.
- Gates before every commit: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`,
  `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps`.
- Bug fixes and new behaviour start with a failing test, committed before the code that makes it
  pass. Never delete, ignore or loosen a test.
- Commits signed off (`git commit -s`), ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **A setting byte outside its known set** (pause `02`, speak-to-chat sensitivity `07`, auto power
   off state `12`): shown as an error or `Unknown` with a reason, never guessed as on or off. Owner:
   Task 2 `out_of_set_values_are_errors`.
2. **A CMD1 frame with opcode `47`** (VPT) **versus a CMD2 frame with `47`** (voice notifications):
   only the CMD2 frame becomes voice notifications. Owner: Task 3 `voice_notifications_only_on_command_2`.
3. **The device never answers one of the new reads** (the DSEE byte is unsettled, and v1 was never
   asked for the host list): only that reading is `Error(NoReply)`. Every other reading is fresh,
   and init completes in the same 5 s window. Owner: Task 4 `unanswered_new_read_is_no_reply_only`.
4. **A model without a feature** (WH-1000XM3 has no speak-to-chat or pause): status says it is not
   on this model, and `set` is refused before any byte is sent. Owner: Task 5
   `set_refused_when_not_on_model`.
5. **The paired-host list carries addresses and names:** the snapshot exposes names and
   connected/playing only. The address never appears in a public dc-api type, an error or a log.
   Owner: Task 4 `paired_hosts_expose_no_address`.

---

### Task 1: model capabilities for the new settings

**Files:**
- Modify: `crates/dc-protocol/src/model.rs` (`SonyCaps`, `NONE`)
- Modify: `crates/dc-protocol/src/sony/models.rs` (all 23 entries)
- Test: the existing model tests in `model.rs` / `models.rs`

**Interfaces:**
- Produces, on `SonyCaps`:
  - `pub speak_to_chat_config: bool` (upstream `speakToChatConfig`)
  - `pub auto_power_off_by_time: bool` (upstream `automaticPowerOffByTime`)
  - The field `dual_connection: bool` is replaced by `pub dual_connection: Option<DualConnection>`,
    with `pub struct DualConnection { pub routing_indicator: bool, pub routing_control: bool, pub active_fix: bool }`
    (upstream `dualConnection.{hasRoutingIndicator, hasRoutingControl, hasActiveFix}`).
  - Each field is documented with its upstream name.

- [ ] **Step 1: Write failing tests.** Expected values come from the upstream configs. The
  executor derives the full 23-row table from `deviceConfigs/*.js` and cites the file per row.

```rust
// derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b
#[test] fn xm4_new_caps() {
    let c = sony_model("WH-1000XM4").caps;
    assert!(c.speak_to_chat && c.speak_to_chat_config && !c.auto_power_off_by_time);
    assert_eq!(c.dual_connection, Some(DualConnection { routing_indicator: true, routing_control: false, active_fix: false }));
}
// derived-upstream: deviceConfigs/WH-1000XM3.js, c7d169b
#[test] fn xm3_has_timed_power_off_and_no_speak_to_chat() {
    let c = sony_model("WH-1000XM3").caps;
    assert!(c.auto_power_off_by_time && !c.speak_to_chat && !c.pause_when_taken_off && c.dual_connection.is_none());
}
#[test] fn every_model_matches_upstream_new_caps() { /* table: name -> (s2c_cfg, apo_time, dual) for all 23 */ }
```

- [ ] **Step 2:** `cargo nextest run -p dc-protocol` → FAIL (fields missing).
- [ ] **Step 3:** Add the fields and fill every entry. `xm4_entry_is_translated` keeps its meaning;
  update it only to name the new fields.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Sony caps for speak-to-chat config, timed power off, multipoint indicator`.

### Task 2: SYSTEM and AUDIO family messages (speak-to-chat, pause, auto power off, DSEE)

**Files:**
- Modify: `crates/dc-protocol/src/sony/v1.rs`
- Test: `v1.rs` tests

**Interfaces:**
- Produces (in `v1.rs`, re-exported through `dc-api::snapshot` like `NcAsmSetting`):
  - `pub enum Speak2ChatSensitivity { Auto, High, Low, Unknown(u8) }` with codes 00/01/02.
  - `pub enum Speak2ChatTimeout { Short, Standard, Long, Off, Unknown(u8) }` with codes 00/01/02/03.
  - `pub struct SpeakToChatConfig { pub sensitivity: Speak2ChatSensitivity, pub timeout: Speak2ChatTimeout }`.
  - `pub enum PowerOffTime { Min5, Min30, Hour1, Hour3, Unknown(u8) }` with codes 00/01/02/03.
  - `pub enum AutoPowerOff { Off, WhenTakenOff, After(PowerOffTime) }`.
- New `Request` variants:
  - `SpeakToChat`, `SetSpeakToChat(bool)`
  - `SpeakToChatConfig`, `SetSpeakToChatConfig(SpeakToChatConfig)`
  - `PauseWhenTakenOff`, `SetPauseWhenTakenOff(bool)`
  - `AutoPowerOff`, `SetAutoPowerOff(AutoPowerOff)`
  - `Dsee`, `SetDsee(bool)`
- New `Message` variants, each with `pushed: bool`:
  - `SpeakToChat { enabled }`
  - `SpeakToChatConfig { config }`
  - `PauseWhenTakenOff { enabled }`
  - `AutoPowerOff { state: u8, time: u8 }` (raw bytes; see the byte rules below)
  - `Dsee { enabled }`
- `Request::payload(&self, caps: &SonyCaps) -> Result<Vec<u8>, MessageError>`. This replaces the
  `wind_supported: bool` parameter: the new writes need `auto_power_off_by_time`, so `payload`
  takes the caps. Update the one caller in `dc-api`.
- `AutoPowerOff` validation against the model:
  - `After(_)` without `auto_power_off_by_time` → `NotOnModel { what: "timed auto power off" }`.
  - `WhenTakenOff` with `auto_power_off_by_time` → `NotOnModel { what: "auto power off when taken off" }`.
- Writing any `Unknown` → `OutOfRange`.

Bytes (payload only, all CMD1; derived-upstream: sonySocketV1.js, the functions named):

| Message | GET | SET | RET/NTFY decoded |
| --- | --- | --- | --- |
| speak-to-chat (`_getSpeakToChatEnabled`/`setSpeakToChatEnabled`/`_parseSpeakToChatEnable`) | `F6 05` | `F8 05 01 vv` | `F7\|F9 05 xx vv`, len 4 |
| speak-to-chat config (`…Config`) | `FA 05` | `FC 05 00 ss 00 tt` | `FB\|FD 05 xx ss xx tt`, len 6 |
| pause (`…PauseWhenTakenOff`) | `F6 03` | `F8 03 00 vv` | `F7\|F9 03 xx vv`, len 4 |
| auto power off (`…AutomaticPowerOff`) | `F6 04` | `F8 04 01 st tm` | `F7\|F9 04 xx st tm`, len 5 |
| DSEE (`…AudioUpsampling`) | `E6 02` | `E8 02 00 vv` | `E7\|E9 (01\|02) xx vv`, len 4 (call 1) |

Auto power off byte rules (sonySocketV1.js:571-633, sonyConfig.js:191-201):
- Without timed power off, `st` is `10` (on, `WhenTakenOff`) or `11` (`Off`), and `tm` is `00`.
- With timed power off, `st` is `11` (`Off`) or a time code, and `tm` is the time code. On the way
  out, `After(t)` encodes as `st = tm = t.code()`.
- Decoding depends on caps, so `decode` stays caps-free: `Message::AutoPowerOff` carries the raw
  `state` and `time` bytes, and the session interprets them with
  `pub fn auto_power_off_from(state: u8, time: u8, by_time: bool) -> Result<AutoPowerOff, MessageError>`.

- [ ] **Step 1: Write failing tests:**
  - `speak_to_chat_roundtrip`
  - `speak_to_chat_config_roundtrip`
  - `pause_roundtrip`
  - `auto_power_off_on_off_only`: `WhenTakenOff` → `F8 04 01 10 00`, and `Off` → `F8 04 01 11 00`.
  - `auto_power_off_by_time`: `After(Min30)` → `F8 04 01 01 01`, and `Off` → `F8 04 01 11 00`.
  - `dsee_reply_accepts_type_01_and_02`
  - `set_payloads_match_upstream`: one assertion per SET row above.
  - `out_of_set_values_are_errors`: pause `F7 03 00 02` → `OutOfRange`; sensitivity `07` →
    `Unknown(7)` and a write of it is refused; APO state `12` without timed power off → error.
  - `timed_power_off_not_on_model`
  - `wrong_length_is_an_error` for each new message.

  Each test carries its derived-upstream comment.
- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement. Opcode consts sit beside the existing ones. Every match over the new
  enums is exhaustive.
- [ ] **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-protocol: Sony v1 speak-to-chat, pause, auto power off and DSEE messages`.

### Task 3: Command 2: channel-aware decode, voice notifications, paired hosts

**Files:**
- Modify: `crates/dc-protocol/src/sony/v1.rs`
- Modify: `crates/dc-protocol/src/sony/scrub.rs`, only to reuse one shared host-list parser if
  that is simpler. The scrub tests must keep passing unchanged.
- Test: `v1.rs` tests

**Interfaces:**
- `pub fn decode(kind: MessageType, payload: &[u8]) -> Result<Message, MessageError>` replaces
  `decode(payload)`.
  - Command1 keeps today's dispatch.
  - Command2 dispatches `47|49` → voice notifications and `37|39` → paired hosts.
  - Every other Command2 opcode → `Unknown { opcode, len }`.
  - Update every caller.
- `Request::message_type()` returns `Command2` for `VoiceNotifications`,
  `SetVoiceNotifications(bool)` and `PairedHosts`, and `Command1` otherwise. The match stays
  exhaustive.
- Voice notifications (sonySocketV1.js:459-492):
  - GET `46 01 01`
  - SET `48 01 01 vv`
  - RET/NTFY `47|49 xx xx vv`, len 4 → `Message::VoiceNotifications { enabled, pushed }`
- Paired hosts (sonySocketV1.js:716-774):
  - GET `36 01`
  - RET/NTFY `37|39 01 nn { addr[17 ASCII] conn nameLen name }*nn pb`; the total length must
    equal the parsed end plus 1.
  - Decodes to `Message::PairedHosts { hosts: Vec<PairedHostRaw>, pushed }`, with
    `pub struct PairedHostRaw { pub address: [u8; 17], pub name: String, pub connected: bool, pub playing: bool }`.
  - `connected = conn != 0`. `playing = conn == pb` for the host whose `conn` equals the trailing
    byte, and only when `pb != 0`.
  - A name that is not UTF-8 → `BadUtf8`.

- [ ] **Step 1: Write failing tests:**
  - `voice_notifications_only_on_command_2`: CMD2 `47 01 01 01` → voice on; CMD1 `47 01 01 01` → `Unknown`.
  - `voice_notifications_set_bytes`
  - `paired_hosts_two_hosts_one_playing`, built from the upstream layout with test addresses and
    names.
  - `paired_hosts_bad_length_is_error`
  - `paired_hosts_zero_hosts`
  - `request_channels`: every `Request` variant maps to its `MessageType`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; the scrub tests are unchanged; gates.
- [ ] **Step 5:** Commit `dc-protocol: decode by channel; voice notifications and paired hosts on command 2`.

### Task 4: session reads and snapshot fields

**Files:**
- Modify: `crates/dc-api/src/session/sony_v1.rs` (`read_state`, `handle_frame`, `apply`,
  `apply_error`, `unreadable`, `start`, `finish`)
- Modify: `crates/dc-api/src/session/sony_v1/values.rs` (`Want`, `Replies`)
- Modify: `crates/dc-api/src/snapshot.rs`, `crates/dc-api/src/lib.rs` (re-exports)
- Create: `crates/dc-api/tests/fixtures/xm4_settings_init_derived.txt`
- Test: `crates/dc-api/src/session/sony_v1/tests/settings.rs` (new module beside `buds.rs`)

**Interfaces:**
- Produces new `DeviceSnapshot` fields, each `Unsupported { reason }` when the model lacks the
  feature:
  - `speak_to_chat: Reading<WriteState<bool>>`
  - `speak_to_chat_config: Reading<WriteState<SpeakToChatConfig>>`
  - `dsee: Reading<WriteState<bool>>`
  - `pause_when_taken_off: Reading<WriteState<bool>>`
  - `auto_power_off: Reading<WriteState<AutoPowerOff>>`
  - `voice_notifications: Reading<WriteState<bool>>`
  - `paired_hosts: Reading<Vec<PairedHost>>`, with
    `pub struct PairedHost { pub name: String, pub connected: bool, pub playing: bool }`. There is
    no address field.
- New `Want` variants, one per reading above. `Replies` keeps exhaustive matches.
- `handle_frame` passes the frame kind to `decode`, so Command 2 frames are applied instead of
  dropped.
- `finish` makes the new readings stale the same way as the existing ones. An
  `Error(NotReported)` is not used for these readings.

- [ ] **Step 1: Write failing tests** over a new derived-upstream fixture. The init exchange is the
  existing XM4 init followed by the new reads in the call-4 order, each answered.
  - `settings_read_at_init`: every new field is a `Snapshot` value equal to the fixture's reply.
    Each value is commented derived-upstream with the parse function.
  - `pushed_setting_is_live`: a NTFY `F9 03 00 00` after init → `pause_when_taken_off` is `Live`
    and false.
  - `unanswered_new_read_is_no_reply_only`: the fixture omits the DSEE reply. Then `dsee` is
    `Error(NoReply)`, every other reading is fresh, and init ends within 5 s.
  - `paired_hosts_expose_no_address`: the `Debug` of the snapshot contains no fixture address.
    `PairedHost` has no address field (compile-time; assert by constructing one).
  - `features_missing_on_model_are_unsupported`: a WH-1000XM3-caps test model gets `Unsupported`
    for speak-to-chat, the config, pause and paired hosts, and no GET for them is written (lockstep
    mismatches stay 0).
  - `link_drop_makes_new_settings_stale`.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS. The existing session tests pass
  unchanged; the existing fixtures are not edited. Gates.
- [ ] **Step 5:** Commit `dc-api: read XM4 speak-to-chat, DSEE, pause, auto power off, voice notifications, paired hosts`.

### Task 5: session writes with read-back confirmation

**Files:**
- Modify: `crates/dc-api/src/session/sony_v1/write.rs` (`Target`, `prepare`, `mark_pending`, the
  read-back `match want`, `conclude`, `confirmed_value`)
- Modify: `crates/dc-api/src/snapshot.rs` (`Setting`)
- Test: `crates/dc-api/src/session/sony_v1/tests/settings.rs`

**Interfaces:**
- New `Setting` variants:
  - `SpeakToChat(bool)`
  - `SpeakToChatConfig(SpeakToChatConfig)`
  - `Dsee(bool)`
  - `PauseWhenTakenOff(bool)`
  - `AutoPowerOff(AutoPowerOff)`
  - `VoiceNotifications(bool)`
- A matching `Target` variant for each. The read-back GET for each is its own `Request`; no arm
  falls back to the NC read.
- Model check before anything is sent: a feature the model lacks → `ApiError::FeatureNotOnModel`.
  `NotOnModel` and `OutOfRange` from `payload` map through the existing `refusal()`.
- `SpeakToChatConfig` is written whole. The CLI fills a missing part from a `Live`/`Snapshot`
  value only (Task 6). The session refuses with `StateUnknown` if there is no confirmed value.

- [ ] **Step 1: Write failing tests:**
  - `pause_write_confirmed_by_read_back`: SET, ACK, GET `F6 03`, RET equal → `Confirmed`. Exactly
    one SET is written.
  - `voice_notifications_write_on_command_2`: the SET and GET frames are Command 2.
  - `dsee_write_not_confirmed_when_reply_differs`: RET `E7 02 00 00` after SET on → `NotConfirmed`,
    the last confirmed value is shown, and nothing is re-sent.
  - `auto_power_off_write_on_xm4`: `WhenTakenOff` → `F8 04 01 10 00`.
  - `set_refused_when_not_on_model`: an XM3 model with `SpeakToChat(true)` → `FeatureNotOnModel`,
    and no frame is written.
  - `timed_power_off_refused_on_xm4`: `After(Min30)` → refused, no frame.
  - `speak_to_chat_config_write`: `FC 05 00 01 00 02` (High, Long) confirmed.
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5:** Commit `dc-api: confirmed writes for the XM4 settings`.

### Task 6: CLI, docs

**Files:**
- Modify: `crates/dc-cli/src/{args.rs,main.rs,render.rs}`
- Test: `crates/dc-cli/tests/cli.rs` (replaying Task 4's fixture)
- Modify: `docs/upstream-sync.md`, `docs/devices.md`, `docs/m1-follow-ups.md`, `README.md` (usage)

**Interfaces:**
- Consumes: Task 4 snapshot fields, Task 5 `Setting` variants.
- `dc set <device>` gains these subcommands, all reusing `OnOff`:
  - `speak-to-chat on|off`
  - `speak-to-chat-config [--sensitivity auto|high|low] [--duration short|standard|long|off]`. At
    least one flag is required. A missing part is taken only from a `Live`/`Snapshot` value;
    otherwise it is refused with the reason, like `mode`.
  - `dsee on|off`
  - `pause-when-taken-off on|off`
  - `auto-power-off off|on|5m|30m|1h|3h`. `on` means `WhenTakenOff`; the times mean `After`.
  - `voice-notifications on|off`
- `dc status` adds these lines, with stable labels that `watch` diffs on:
  - `Speak-to-chat`
  - `Speak-to-chat sensitivity`
  - `Speak-to-chat duration`
  - `DSEE`
  - `Pause when taken off`
  - `Auto power off`
  - `Voice notifications`
  - `Paired devices`
- Value copy:
  - `On`/`Off`
  - `Auto`/`High`/`Low`
  - `Short`/`Standard`/`Long`/`Off`
  - auto power off: `When taken off`, `After 5 minutes` / `30 minutes` / `1 hour` / `3 hours`, or `Off`
  - paired devices: `Desk Laptop (playing), Pocket Phone` (connected hosts only; `none connected`
    when empty)
  - `Unknown(n)` renders as `unrecognised value 0xNN`.
- Not-confirmed copy follows the existing form: `Not confirmed: still on <value>`, exit 3.

- [ ] **Step 1: Write failing tests:**
  - `status_shows_new_settings_with_freshness`
  - `set_pause_confirmed`
  - `set_speak_to_chat_config_keeps_known_part`
  - `set_speak_to_chat_config_refuses_unknown_part`
  - `auto_power_off_times_refused_on_xm4`: exit 1 with the existing `… is not available on
    WH-1000XM4.` copy, and nothing is written.
  - `paired_devices_line_has_no_address`
- [ ] **Step 2:** FAIL. **Step 3:** implement. **Step 4:** PASS; gates.
- [ ] **Step 5: Docs.**
  - `upstream-sync.md`, a deviation row each for:
    1. the DSEE reply type accepted as 01 or 02 (call 1)
    2. auto power off read at init (call 2)
    3. the paired-host list asked at init on v1 (call 3)
    4. read order (call 4)
    5. out-of-set values shown as errors rather than dropped (call 5)
    6. writes confirmed by read-back, where upstream trusts the 300 ms ACK
  - `devices.md` hardware checklist lines for the XM4:
    - Which DSEE reply type byte arrives.
    - Does `36 01` get a host list?
    - Does auto power off read back?
    - Does every new setting confirm by read-back?
    - Does the speak-to-chat duration "Off" behave as upstream labels it?
  - `m1-follow-ups.md`:
    - The mock change for XM4 auto power off (on/off, no duration; call 6).
    - Connect, disconnect and unpair of paired hosts (sensitive; own plan).
    - The DSEE/codec indicator.
  - Commit `dc-cli: set and show the XM4 settings; docs`.
- [ ] **Step 6: Hardware check (owner, Linux).** First:

  ```bash
  systemctl --user stop sonyd
  ```

  Then:
  - `dc status` shows every new line marked `read …`.
  - Toggle each setting with `dc set` and see `Confirmed`, with the headphones' behaviour matching
    (for example, pause stops when the headphones come off).
  - Connect a phone and the laptop together, and see `Paired devices` mark the playing one.

  Afterwards: `systemctl --user start sonyd`.
- [ ] **Step 7: Observed fixture (owner).** Run `dc record` during Step 6 and fill in firmware,
  OS and date. Narrow the DSEE type byte to the observed one, with its test changed to
  `// observed: …`. Commit `Observed XM4 settings fixture`.
