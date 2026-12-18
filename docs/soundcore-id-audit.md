# Soundcore command id audit

Every command the Soundcore port sends, checked against a second source: the id, and the bytes after
it. Written 2026-12-05; the other earbuds added 2026-12-18. The lists are in `crates/dc-protocol/src/soundcore/guard/lists.rs` (`SENT_IDS`,
`MODEL_SENDS`, `NEVER_SENT`, `OFF_MODELS`, `OFF_PRESETS`, `OFF_FLAGS`); that file is the authority and `soundcore/guard/tests.rs`
checks it.

**Result.** 15 command ids are sent to the Liberty 4 NC, all with a second source. Nine models are read only: the Space
A40, Liberty 3 Pro, P40i, AeroClip, Liberty 2 Pro, Liberty 4, Liberty 5, P30i / R50i NC and Sport X20 are sent the state
request (`0x0101`) and nothing else. 15 more model codes have no published recording: they are recognised and sent
nothing, and so is the Liberty 5 Pro. Touch lock (`0x0486`) and one equalizer preset (Rock) are shown but
not set. The low battery prompt is off on firmware that does not have it. 16 ids or ranges are never sent, and any id that is on
no list is refused. No device of ours has answered any of this: the owner has no Soundcore hardware.

The guard works in two steps: the id lists for every frame to the earbuds (`frame::encode`), then the
model, preset and setting lists (`Request::frame`, which the session uses for every frame). The model list
(`MODEL_SENDS`) fails closed: a model that is not on it is sent nothing. Only the recording
scrubber builds frames without the id lists (`frame::assemble`): it must be able to mask a recorded
command that we never send.

## Sources

BudsLink is the first source: `soundcore/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the
others were read on 2026-12-05. Only names, values and captured frames were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| PairFree `docs/soundcore/CMM2_COMMANDS.md`, `PROTOCOL_RESEARCH_2026_11_13.md` | `46e760b` | GPL-3.0 | Yes: read from the vendor's app 3.3.0 |
| PairFree `data/soundcore/reports/A3947_04.88.txt` | `46e760b` | GPL-3.0 | Yes: the state of a user's Liberty 4 NC, firmware 04.88 |
| A published log of a Liberty 4 NC, firmware 08.61, Linux, 2026-10-13 ([file](https://github.com/user-attachments/files/33368475/runtime-soundcore-liberty4nc-raw.log), from [BudsLink pull request 130](https://github.com/maniacx/BudsLink/pull/130)) | | | A real device's answers. BudsLink sent the commands, so it shows what the earbuds accept, not what else they might |
| Gadgetbridge (Codeberg) `SoundcoreProtocolImplV1.java`, `SoundcoreLiberty4NCProtocol.java` | `87c7c32` | AGPL-3.0 | Appears so |
| OpenSCQ30 `lib/src/devices/soundcore/a3947*` | `c395747` | GPL-3.0 | **No** for the equalizer: BudsLink's is ported from it. Used only to find contradictions |
| OpenSCQ30 `lib/src/devices/soundcore/`, every file of another earbud | `b9d2bab` | GPL-3.0 | Not from BudsLink, which does not have these models. Read 2026-12-18 |
| PairFree `data/soundcore/reports/A3388_02.49.txt` and `A3959_01.65.txt`, `SoundcoreA3953Test.kt`, `docs/soundcore/PROTOCOL.md` | `46e760b` | GPL-3.0 | The two reports and the A3953 layout, yes: users' recordings, and the vendor's parser. Its other layouts come from OpenSCQ30. Used to look for contradictions. Read 2026-12-18 |
| `derived-private: PN-SC-1` to `PN-SC-6` | | | **No** for the byte layouts: it takes them from OpenSCQ30. Used to look for contradictions |
| chaika1h/DeskHub, gauss256/soundcore-easychat-pause | `27befc9`, `7bab934` | AGPL-3.0, none stated | Used only for the Liberty 5 Pro |

A masked excerpt of the log is committed as
`crates/dc-protocol/src/soundcore/captures/liberty_4_nc_08.61.txt`; its header says what was changed and
left out. `soundcore/captures.rs` rebuilds every write in it with our encoders.

## Sent

"Where" is the line in PairFree's copy of the vendor's command table. The last column is how the bytes
after the id were checked.

| Id | BudsLink name | Vendor's name | Where | Bytes |
| :--- | :--- | :--- | :--- | :--- |
| `0x0101` | `GET_STATE` | x, a0() | [L9](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L9) | empty |
| `0x017F` | `GET_LDAC` | getDeviceSoundQualityCallBack | [L20](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L20) | empty |
| `0x0B01` | `GET_DEVICES` | S0, L() | [L83](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L83) | empty |
| `0x0681` | `SET_SOUND_MODES` | setAncDetailsCallback | [L75](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L75) | 7 bytes: capture, and the vendor's A3947 builder field by field |
| `0x0186` | `SET_AUTO_POWER_OFF` | setMoreAutoPowerOffCallback | [L24](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L24) | on, time index: capture (`01 02` is 30 minutes) |
| `0x0481` | `SET_BUTTON_ACTION` | setCustomBtnDetailsCallback | [L64](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L64) | side, press, action: capture, all four presses and both sides |
| `0x0682` | `SET_AMBIENT_CYCLE` | setCustomBtnAncSelectedCallback | [L76](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L76) | the modes in the low half, the high half as reported: capture, and see below |
| `0x0387` | `SET_EQUALIZER` | N0, o() | [L61](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L61) | 93 bytes with the compressed curve: capture, 7 frames rebuilt byte for byte |
| `0x1086` | `sound-leak-compensation` | setLeakySwitchCallback | [L116](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L116) | one byte, 0 or 1: capture |
| `0x1085` | `gaming-mode` | setMediaModeSwitchCallback | [L115](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L115) | one byte, 0 or 1: capture |
| `0x0183` | `touch-tone` | setMoreTouchToneCallback | [L22](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L22) | one byte, 0 or 1: capture |
| `0x0286` | `surround-sound` | set3DEffectCallback | [L53](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L53) | one byte, 0 or 1: capture |
| `0x0181` | `auto-play-pause` | setMoreWearDetectionCallback | [L21](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L21) | one byte, 0 or 1: capture |
| `0x018C` | `wearing-tone` | setInEarToneCallback | [L26](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L26) | one byte, 0 or 1: capture |
| `0x1082` | `low-battery-prompt` | setLowBatteryAlertSwitchCallback | [L112](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/docs/soundcore/CMM2_COMMANDS.md#L112) | one byte, 0 or 1: capture |

The high half of the `0x0682` byte is the noise cycle for one earbud alone (OpenSCQ30), and a Liberty 4 NC
reported different halves (`37`, PairFree). BudsLink overwrites both with the same modes; we keep the high
half as reported, so a change does not touch what the user did not ask for.

An equalizer write turns HearID off, as upstream and OpenSCQ30 do. The hearing profile is sent back as
the earbuds reported it. `dcx set … soundcore --help` says so.

## The state (`0x0101`, 159 bytes)

Two captured Liberty 4 NC states (firmware 04.88 and 08.61) are 159 bytes and decode sensibly. How each
offset is known:

- **Seen changing in the log after a write of that setting:** the equalizer block, the sound modes, dual
  connection (147), the volume limit (150).
- **Checked by PairFree against the vendor's parser for this model:** the rest, up to the touch lock byte
  (156) in app 3.3.0 and the low battery prompt (157) in 5.0.35.
- **Never seen changing:** the eight on/off bytes and the touch controls. In the log each was set back before
  the next state. If an offset were wrong, the write would show `Not confirmed`.

## The read-only models

BudsLink does not have these models. The rows are in `crates/dc-protocol/src/soundcore/models/rows/`, one file per series.
The layout is OpenSCQ30's, checked against one state a user of each model posted, which OpenSCQ30 keeps in
its tests. Those three states are committed with the serial number and any hearing data replaced
(`crates/dc-protocol/src/soundcore/captures/`), and `captures/states.rs` decodes them.

| Model | State | Capture | How sure |
| :--- | :--- | :--- | :--- |
| Space A40 (A3936) | 143 bytes | [firmware 05.33, issue 157](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3936/packets/state_update_packet.rs#L226-L236) | a whole frame, its length and checksum agree |
| P40i (A3955) | 153 bytes | [firmware 01.61, issue 159](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3955.rs#L150-L173) | OpenSCQ30's `a3955/example_bytes.txt` has the whole frame, its length and checksum agree |
| Liberty 3 Pro (A3952) | 153 bytes | [firmware 04.96, issue 134](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3952.rs#L292-L310) | the body only: no frame to check the length against. OpenSCQ30's test names the A3959 as its device, see below |

**Sent:** `0x0101` only. OpenSCQ30 sends it to each of these models, and the capture is the answer. The
Liberty 3 Pro entry is weaker than the other two: its capture is a packet body only, so no frame with the command
id was seen, and the upstream test that holds it names the A3959. It is kept because the serial number, the length
and the case battery (which the A3959 does not have) match the A3952.

**The captures are second hand.** They come from OpenSCQ30's tests, which name the GitHub issue. We did not read the
issues, and the operating system and the date are not stated.

**Not sent, and why.** Every published capture of these models is a state. OpenSCQ30's other test frames are
what its own code builds, so they do not count as a second source. No write has one, so the app refuses
every setting before anything is sent. The same goes for the host list (`0x0B01`) and the LDAC request
(`0x017F`). As no request is known to be answered at any time, there is no silence check either (rule H6).

| Read | Space A40 | Liberty 3 Pro | P40i |
| :--- | :--- | :--- | :--- |
| Earbud batteries, firmware | yes | yes | yes |
| Case battery | no, see below | yes | yes |
| Touch tone, auto power off, noise control cycle | yes | yes | yes |
| Other switches | gaming mode | play and pause when worn, wearing tone | |
| Low battery prompt | | | no: no source says which firmware has it |
| LDAC | yes, from the state | yes, from the state | does not have it |
| Dual connection (on or off) | yes | does not have it | yes |
| Volume limit | | | yes |
| Noise control, equalizer, touch controls | not ported yet | not ported yet | not ported yet |

- **An earbud that is not connected.** The first two state bytes are the host earbud (0 left, 1 right) and whether the
  other earbud is connected (0 or 1):
  [`tws_status.rs`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/common/structures/tws_status.rs#L12-L58).
  A second P40i state (firmware 01.72, issue 241, `captures/a3955_01.72_one_earbud.txt`) starts `01 00`: its left
  charging and firmware bytes are all `0xff`, while its level is still 5. The three rows read the two bytes. The battery
  of an earbud that is not connected is "not reported", and the firmware is the other earbud's. OpenSCQ30 takes any
  flag but 1 as not connected; here a value other than 0 and 1 is unknown, and the level is not shown.
- **Liberty 3 Pro capture.** The test that holds it is in `a3952.rs`, uses that file's device and has a serial
  number that starts with `3952`, but the model name it passes is `SoundcoreA3959`. We take that for a copying
  slip. Nobody here has read the issue itself.
- **Space A40 case battery.** OpenSCQ30 reads the byte as 0 to 10. The captured state has `0x55` (85) there,
  which may be a percentage. One sample cannot settle it, so the level is not shown.
- **Space A40 vendor UUID.** This app uses the prefix and the model code, `…d6832e7b3936` (PN-SC-1). The same
  source has a second constant for this model, `…d6832e7e6b2c`, which does not follow that scheme (PN-SC-2).
  It is not used. If it is the right one, the earbuds are listed as not recognised.
- **Liberty 3 Pro and P40i vendor UUIDs** follow from the same scheme and are not seen anywhere: OpenSCQ30 looks
  only at the first part of the UUID and lets the user pick the model.
- **Vendor UUIDs of the D series.** The last five hex digits of the vendor UUID name the model, and a D series code can
  have `d` where the A series has `b`: the C50i (D1101) is `…d6832e7d1101` (PN-SC-1). The letter of
  the product does not settle it: PairFree's `docs/soundcore/PROTOCOL.md` (`46e760b`, line 831) gives a D series
  charging case, the D1204-Box, `…d6832e7b395d`. So a D series model is recognised only when a source gives its own UUID. The P31i (D1202), the R60i NC (D1202C) and the Sleep A30
  (D1301) have none and are not recognised.
- **Space A40 gaming mode** is set with `0x0187`, not the Liberty 4 NC's `0x1085`. `0x0187` is not on the list
  of sent ids.
- **Touch controls.** The Space A40 and the Liberty 3 Pro have an "on" half-byte and an action for each
  connection state, the P40i one byte per touch. Read as a Liberty 4 NC, a touch that is off would show an action.

### The other rows with a capture

Read from OpenSCQ30's layout and checked against the capture named here, as above. None of them reads noise control,
the equalizer or touch controls yet. The low battery prompt is never shown: no source says which firmware has it.

| Model | State | Capture | Batteries | Read besides firmware, link bytes and auto power off |
| :--- | :--- | :--- | :--- | :--- |
| P30i / R50i NC (A3959) | 91 bytes | [firmware 01.64, issue 149](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3959.rs#L154-L160) | earbuds, 0 to 10; the state has no case level | touch tone, surround sound, dual connection, noise control cycle |
| Liberty 4 (A3953) | 158 bytes | [firmware 03.23, called a real capture; no issue named](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953.rs#L161-L171) | not shown, see below | play and pause when worn, wearing tone, LDAC, dual connection, noise control cycle |
| Liberty 5 (A3957) | 154 bytes | [firmware 03.90, issue 226](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3957.rs#L170-L184) | earbuds and case, 0 to 9 for 10 to 100 % | wearing tone, sound leak compensation, play and pause when worn, touch tone, gaming mode, LDAC, dual connection, volume limit, noise control cycle |
| Sport X20 (A3968) | 143 bytes | [firmware 01.65, issue 170](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3968.rs#L143-L153) | earbuds and case, 0 to 5 | surround sound, touch tone, dual connection, noise control cycle |
| AeroClip (A3388) | 66 bytes | [firmware 01.49, issue 349](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3388.rs#L220-L225) and [firmware 01.49, out of the case](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3388.rs#L251-L256) | earbuds and case, 0 to 9 for 10 to 100 %; no charging bytes | touch tone, dual connection; it has no auto power off in its state |
| Liberty 2 Pro (A3909) | 36 bytes | [firmware 01.28, issue 264](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3909.rs#L152-L155); the test names the A3957 as its device, see below | earbuds, 0 to 5; the state has no case level | nothing: it has no firmware, serial number, switches or auto power off |

- **P30i / R50i NC.** OpenSCQ30 also reads gaming mode (byte 78, set with `0x0187`), but only from firmware 01.60 on.
  The row cannot say that yet, so it is left out. The charging bytes are `0xff` in the capture, so charging is unknown.
  PairFree has a recording of the vendor's app with a P30i (firmware 01.65, `data/soundcore/reports/A3959_01.65.txt`,
  `46e760b`): the app asks `0x0101` and the state starts the same way.

- **Liberty 4 batteries.** OpenSCQ30 takes 5 as full and says that this is an assumption: it has seen only 5 of 5, and the
  vendor's app allows 0 to 9 ([`a3953.rs`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953.rs#L109-L119)). So no level is shown.
- **Liberty 4 layout.** Byte 103 is the length of the block after it, and every later field moves with it. The row reads a
  state only when it is 18, as in the capture. PairFree reads the same fields from the vendor's app 3.3.0
  (`SoundcoreA3953Test.kt`, `46e760b`), with 26 there and every later offset 8 higher, which agrees.
- **Personal data.** Besides the serial number a state can hold a hearing test with its time, a gender and an age. Each row
  says where (`StateLayout::personal`), from OpenSCQ30's parser of the model, and `dcx record` writes blank values
  there. For the P30i / R50i NC no source says it, so a recording keeps only the bytes this app reads. The equalizer
  write (`0x0387`) of the Liberty 4 NC carries the same test and is masked too.
- **Sport X20.** The noise control cycle byte holds two sets: the low half for both earbuds, the high half for a
  single one. The row says so (`cycle_by_link`), and the link flag picks the half, as in OpenSCQ30. Another flag
  value picks neither, and the cycle is not shown.

- **AeroClip.** The case level is `0xff` while the earbuds are out of the case, shown as "not reported". OpenSCQ30 also
  reads a switch for all touch controls (byte 48), and calls byte 49 a bass mode it does not use. Neither is shown: we
  have no such setting. A third state, from a PairFree user (firmware 02.49, `data/soundcore/reports/A3388_02.49.txt`,
  `46e760b`), has the same length and fits the same layout, and shows the vendor UUID of this model, `…d6832e7b3388`.

- **Liberty 2 Pro capture.** The test that holds it passes `SoundcoreA3957` as the model name, as the Liberty 3 Pro's
  passes another one. It is in `a3909.rs`, uses that file's device, and the serial number in the reply next to it starts
  with `3909`. Its left earbud is not connected and has a level of `0xff`.
- **Liberty 2 Pro firmware.** It is in the reply to `0x0105`, which is not on the list of sent ids. The app says so. The
  equalizer preset in the state does not follow the earbuds, OpenSCQ30's changelog says.

**Sent to these models:** `0x0101` only, for the reasons given for the first three. OpenSCQ30 sends it to each of them,
and the capture is the answer; PairFree's reports show the AeroClip and the P30i answering it too. These captures are
packet bodies, so no frame with the command id was seen for the other four. No write has a recording, so every setting
is refused.

### Recognised, sent nothing

OpenSCQ30 has these models, but no packet in its tests is marked as a recording of one. A packet its own code builds is
not a second source. So they are recognised by UUID and nothing else: no link is opened, and every reading says that no
published recording shows how the model answers. The state is where OpenSCQ30 looks for it; it is not in our table.

| Model | OpenSCQ30 | State |
| :--- | :--- | :--- |
| Life P2 Mini (A3944) | [`a3944`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3944.rs) | 88 bytes |
| Life Note 3S (A3945) | [`a3945`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3945.rs) | 72 bytes |
| A20i (A3948) | [`a3948`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3948.rs) | 88 bytes |
| P20i / P25i / R50i (A3949) | [`a3949`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3949.rs) | 88 bytes. Two packets are named after the vendor's app, not marked as recordings |
| Life Note 3 (A3933) and Life P3 (A3939) | [`a3933`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3933.rs) | 122 or 132 bytes, one layout for both |
| Liberty 4 Pro (A3954) | [`a3954`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3954.rs) | longer than the others; it also holds the serial number of the case, which a capture must mask |
| C30i (A3330) | [`a3330`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3330.rs) | starts as the AeroClip's |
| V20i (A3876) | [`a3876`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3876.rs) | starts as the AeroClip's. One test packet is called known, not a recording |
| C50i (D1101) | [`d1101`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/d1101.rs) | starts as the AeroClip's |
| Liberty 2 Pro+ (A3930) | [`a3930`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3930.rs) | 82 or 84 bytes, no firmware or serial number. OpenSCQ30 opens the plain serial port for it, not the vendor service, so a recording has to show which one answers |
| Liberty Air 2 Pro (A3951) | [`a3951`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3951.rs) | 84, 86 or 88 bytes, no firmware or serial number |
| Life Dot 2S (A3926) | [`a3926`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3926.rs) | 59 bytes, no firmware or serial number |
| Life Dot 2 NC (A3931) and Life A2 NC (A3935) | [`a3931`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3931.rs) | 44 bytes, one layout for both, no firmware or serial number |

**Shared codes.** The P20i, P25i and R50i have one code (A3949), and so have the P30i and R50i NC (A3959). The UUID
cannot tell them apart, so the row and the app name them all.

## Off

| What | Why |
| :--- | :--- |
| Everything on the Liberty 5 Pro (A3956) | BudsLink gives it the Liberty 4 NC's 159-byte state. BudsLink's own [pull request 153](https://github.com/maniacx/BudsLink/pull/153) (tested on firmware 03.52), PairFree, DeskHub and soundcore-easychat-pause all have a tagged state of another length, and other sound mode bytes |
| Changing touch lock (`0x0486`) | The id is in BudsLink, OpenSCQ30 and PairFree (which follows OpenSCQ30), not in the vendor's table; Gadgetbridge uses `0x0483`. The captured earbuds answer `0x0486`, but no capture shows the setting change. BudsLink's independence of OpenSCQ30 is not shown for it |
| Setting the Rock preset (17) | The last two bands are +4 and +5 dB in BudsLink, OpenSCQ30 and Gadgetbridge, and +3 and +3 dB in the vendor's app 3.3.0. The name is shown. The other 21 presets agree |
| The low battery prompt, except on firmware 03.81 to 03.99 and 04.81 or newer | The vendor's app has it only there |
| Volume limit, LDAC, dual connection and paired devices | Read only (owner ruling, 2026-11-30) |

## Never sent

| Id | Name | What it does |
| :--- | :--- | :--- |
| `0x018F` | setPowerOffCallback | power off |
| `0x0189` | CMD_POWER_OFF | power off |
| `0x01B0` | resetSleepTimeCallback | resets the sleep record |
| `0x01FF` | setSoundQualityCallBack | switches LDAC; the earbuds reconnect |
| `0x0382` to `0x0386` | setHearIdDetails to the HearID write 03 86 | writes, tests or resets the HearID hearing profile |
| `0x0388` to `0x0389` | startOrCancelPersonalAnc, resetPersonalAnc | runs or resets the personal noise cancelling test |
| `0x0482` to `0x0484` | resetCustomBtn, setCustomBtnResponse, setOldCustomBtn | resets or replaces every touch control |
| `0x0502` | getDeviceReportLogCallback | asks for the earbuds' log |
| `0x0581` to `0x0582` | deleteUserData | deletes user data |
| `0x0B81` to `0x0B85` | disconnectMacDevice to makeDeviceSearchedStatus | disconnects, connects or forgets a paired device, switches dual connection, or makes the earbuds discoverable |
| `0x0D81` to `0x0D89` | setDailyCare and setNeckPosture commands | health tracking of other models |
| `0x0F81` to `0x0F86` | editDongleName to setDongleLPWRSwitch | changes the pairing of a dongle |
| `0x1084` | startInEarCalibrateCallback | starts an in-ear calibration |
| `0x1089` | setFindDeviceCallback | plays a loud sound from the earbuds |
| `0x2081` to `0x2086` | setHearProtect commands, getWearCheckTest | changes the hearing protection (volume limiter) |
| `0xFF01` to `0xFFFF` | BetaDataCollection, IrSensor and charging box commands | factory and beta test commands |

The names are the vendor's, from the same table, except `0x0189`, which is Gadgetbridge's. `0x0581` is the
deletion of user data in the vendor's app; Gadgetbridge sends it at connect as a "session init". We do not.

## Not settled

- The vendor UUIDs of the models added on 2026-12-18 follow from the scheme. Only the Space A40's, the C50i's (PN-SC-1) and
  the AeroClip's (PairFree's report) were seen written out. A wrong one means that the earbuds are not recognised.
- What full is on the Liberty 4: a state with a battery that is not full would show it.
- A recording of any model under "Recognised, sent nothing" turns its row into a layout.
- Whether the earbuds answer a second `01 01` on one link, which confirms a write. In the log every one
  follows a new connection. If they do not, writes show `Not confirmed` (`docs/devices.md`, step 1).
- An earbud that is not connected, on the Liberty 4 NC and the Liberty 5 Pro layout. Their rows do not read the two
  link bytes (see "An earbud that is not connected"), so an absent earbud of a Liberty 4 NC would be shown at its last
  level. That is released behaviour and needs a change of its own.
- Older firmware may send a shorter state (PairFree infers it from the vendor's app; no recording). Every
  reading would then say the layout is not supported, and nothing would be written.
