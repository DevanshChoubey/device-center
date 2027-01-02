# Soundcore command id audit

Every command the Soundcore port sends, checked against a second source: the id, and the bytes after
it. Written 2026-12-05; the other earbuds and the headphones added 2026-12-18, a newer PairFree read 2026-12-21. The lists are in `crates/dc-protocol/src/soundcore/guard/lists.rs` (`SENT_IDS`,
`OTHER_SENT_IDS`, `MODEL_SENDS`, `NEVER_SENT`, `OFF_MODELS`, `OFF_PRESETS`, `OFF_FLAGS`); that file is the authority and `soundcore/guard/tests.rs`
checks it.

**Result.** 16 command ids are sent to the Liberty 4 NC, all with a second source. 29 models take some settings, each with the evidence of rule H2 for that model: the Space A40, P40i, Liberty 3 Pro, P30i / R50i NC, A20i, P20i / P25i / R50i, R50i VI, Liberty 4, Liberty 5, Sport X20, Liberty 4 Pro, Life P3, V20i, Liberty Air 2 Pro, Life Dot 2 NC, Life A2 NC, Life Q30 / Q30, Life Tune, Life Q35, Life Tune Pro, Q20i, Space One, Space Q45, Space One Pro, Space 2, P31i, R60i NC, A30i and Life Q20+ ("Settings that can be changed" and "Changes opened since 2026-12-25"). 12 models are read only: the Life P2 Mini, Life Note 3S, Life Note 3, AeroClip, C50i, Liberty 2 Pro, Liberty 2 Pro+, Life Dot 2S, Life 2 Neo, Q11i, Sleep A30 and Life Note C are sent the state request (`0x0101`) and nothing else. 2 more model codes have no published recording and are recognised and sent nothing, as is the Liberty 5 Pro. Touch lock (`0x0486`) and, on the earbuds, one equalizer preset (Rock) are shown but not set. The low battery prompt is off on firmware that does not have it. 16 ids or ranges are never sent, and any id that is on no list is refused. The owner has no Soundcore hardware but for one `soundcore R50i VI`, whose state was read (below); no change was tried.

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
| OpenSCQ30 `lib/src/devices/soundcore/`, every file of another earbud and of the headphones | `b9d2bab` | GPL-3.0 | Not from BudsLink, which does not have these models. Read 2026-12-18 |
| PairFree `data/soundcore/reports/A3004_05.08.txt` | `46e760b` | GPL-3.0 | Yes: a user's Q20i, with a recording of the vendor's app. Read 2026-12-18 |
| PairFree `data/soundcore/reports/A3388_02.49.txt` and `A3959_01.65.txt`, `SoundcoreA3953Test.kt`, `docs/soundcore/PROTOCOL.md` | `46e760b` | GPL-3.0 | The two reports and the A3953 layout, yes: users' recordings, and the vendor's parser. Its other layouts come from OpenSCQ30. Used to look for contradictions. Read 2026-12-18 |
| PairFree `docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md`, `PROTOCOL.md`, `VIRTUAL_TESTING.md`, `data/soundcore/emulator_vectors.json`, `devices.json`, `reports/A3029_03.50.txt` | `0ebba78` | GPL-3.0 | Per part, see "Five models without a recording of the vendor's app". Read 2026-12-21 |
| PairFree `docs/soundcore/PROTOCOL.md` and `data/soundcore/devices.json` | `67877f4` | GPL-3.0 | Names Soundcore 2.9.9 and 5.0.35 and its A3933/A3951 state parsers and A3951 noise-control writer; no real-device write is claimed for the newly opened models. Read 2026-12-29 |
| ncr/omarchy-headphones `docs/captures/soundcore-life-q30.txt`, `soundcore-life-q30-bluetoothctl.txt`, `tests/pins/soundcore/life-q30.json`, `PROTOCOL.md` | `a342576` | MIT | An owner's Q30 with firmware 05.24, 2026-09-18: the services, two states and a change of the mode. Its own bytes; its field names are partly OpenSCQ30's. Read 2026-12-22 |
| Owners' states in OpenSCQ30's issues [177](https://github.com/Oppzippy/OpenSCQ30/issues/177), [198](https://github.com/Oppzippy/OpenSCQ30/issues/198), [204](https://github.com/Oppzippy/OpenSCQ30/issues/204), [205](https://github.com/Oppzippy/OpenSCQ30/issues/205), [206](https://github.com/Oppzippy/OpenSCQ30/issues/206), [213](https://github.com/Oppzippy/OpenSCQ30/issues/213), [237](https://github.com/Oppzippy/OpenSCQ30/issues/237), [249](https://github.com/Oppzippy/OpenSCQ30/issues/249), [268](https://github.com/Oppzippy/OpenSCQ30/issues/268), [311](https://github.com/Oppzippy/OpenSCQ30/issues/311), [363](https://github.com/Oppzippy/OpenSCQ30/issues/363), [449](https://github.com/Oppzippy/OpenSCQ30/issues/449) | | | Real devices' bytes. Read 2026-12-25 |
| Gadgetbridge (mirror pschmitt/Gadgetbridge), the Soundcore coordinators and protocols | `a96c488` | AGPL-3.0 | Its Soundcore code does not name OpenSCQ30, and it has other shapes for some blocks. Whether each model was tried is not said. Read 2026-12-25 |
| ncr/omarchy-headphones, the Liberty 5, Space 2 and Liberty 4 Pro | `beb14a2` | MIT | Owners' frames. Read 2026-12-25 |
| Hazaru65/soundcore-liberty5-windows `docs/protocol-notes.md` | `66b6848` | none stated, facts only | A recording of the vendor's app, and an own Liberty 5, firmware 04.90. Read 2026-12-25 |
| dewly-justice/r60i-control `docs/protocol.md` | `2719f54` | none stated, facts only | **Its bytes are OpenSCQ30's**; its section 7.5 sets each on a real R60i NC, firmware 03.89, and reads it back. Read 2026-12-25 |
| ikramulkayes/HeadphoneCatalyst `Sources/SoundcoreDriver.swift` | `943c229` | GPL-3.0 | **Its bytes are OpenSCQ30's**; its author confirmed the state, the noise modes and the presets on a real Space One, firmware 05.94. Read 2026-12-25 |
| gmallios/SoundcoreManager | `131ac40` | GPL-3.0-or-later | Its own states of a Space Q45, firmware 06.34, and its own encoder. Read 2026-12-25 |
| binoverfl0w/SoundCoreLifeP3 `src/LifeP3Client.py` | `1709b0b` | none stated, facts only | Recorded frames of the vendor's app with a Life P3. Read 2026-12-25 |
| MHMTTPRLK/tuneport | `4a80140` | GPL-3.0 | An own Life P3, firmware 12.14: a state, and an equalizer frame it took and played. Read 2026-12-25 |
| DamienStaebler/SoundcoreDesktop `SoundcoreAPI.py` | `afbcb0c` | GPL-3.0 | The program of an owner of a Life Q30. Read 2026-12-25 |
| SckraT/SoundcoreNext | `c1bf3e6` | GPL-3.0 | An own Liberty 4 Pro, firmware 04.29, and Space One Pro, 04.39: each setting written, read back and restored. Read 2026-12-25 |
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
| `0x1281` | `SET_IMMERSIVE_EXPERIENCE` | `set_immersive_experience` (OpenSCQ30) | [outbound.rs L15-L17](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3955/packets/outbound.rs#L15-L17) | P40i only: one byte, 0 to 2 (the Soundcore app) |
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

**The first request may be repeated.** Some earbuds do not answer the state request right after the connection. While
nothing has answered on a link, it is sent again after 1.5 s, at most twice; after the first answer never. OpenSCQ30
sends it up to three times, 0.5 and 1 s apart (`packet_io_controller.rs:120-134`, b9d2bab); the longer wait is our rule. It is a read. A write is never repeated, and a model tried by its name is asked once.

## The models BudsLink does not have

Most of these are read only; "Settings that can be changed" lists the others. The rows are in `crates/dc-protocol/src/soundcore/models/rows/`, one file per series.
The layout is OpenSCQ30's, checked against one state a user of each model posted, which OpenSCQ30 keeps in
its tests. Those states are committed with the serial number and any hearing data replaced
(`crates/dc-protocol/src/soundcore/captures/`), and `captures/states.rs` decodes them.

| Model | State | Capture | How sure |
| :--- | :--- | :--- | :--- |
| Space A40 (A3936) | 143 bytes | [firmware 05.33, issue 157](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3936/packets/state_update_packet.rs#L226-L236) | a whole frame, its length and checksum agree |
| P40i (A3955) | 153 bytes | [firmware 01.61, issue 159](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3955.rs#L150-L173) | OpenSCQ30's `a3955/example_bytes.txt` has the whole frame, its length and checksum agree |
| Liberty 3 Pro (A3952) | 153 bytes | [firmware 04.96, issue 134](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3952.rs#L292-L310) | the body only: no frame to check the length against. OpenSCQ30's test names the A3959 as its device, see below |

**Sent:** `0x0101`, and to the Space A40 also what "Settings that can be changed" lists. OpenSCQ30 sends `0x0101` to each of these models, and the capture is the answer. The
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
| Case battery | yes, a percentage | yes | yes |
| Touch tone, auto power off, noise control cycle | yes | yes | yes |
| Other switches | gaming mode | play and pause when worn, wearing tone | |
| Low battery prompt | | | no: no source says which firmware has it |
| LDAC | yes, from the state | yes, from the state | does not have it |
| Dual connection (on or off) | yes | does not have it | yes |
| Volume limit | | | yes |
| Noise control, touch controls, equalizer | yes | yes | yes |

- **An earbud that is not connected.** The first two state bytes are the host earbud (0 left, 1 right) and whether the
  other earbud is connected (0 or 1):
  [`tws_status.rs`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/common/structures/tws_status.rs#L12-L58).
  A second P40i state (firmware 01.72, issue 241, `captures/a3955_01.72_one_earbud.txt`) starts `01 00`: its left
  charging and firmware bytes are all `0xff`, while its level is still 5. The rows of the earbuds read the two bytes. The battery
  of an earbud that is not connected is "not reported", and the firmware is the other earbud's. OpenSCQ30 takes any
  flag but 1 as not connected; here a value other than 0 and 1 is unknown, and the level is not shown.
- **Liberty 3 Pro capture.** The test that holds it is in `a3952.rs`, uses that file's device and has a serial
  number that starts with `3952`, but the model name it passes is `SoundcoreA3959`. We take that for a copying
  slip. Nobody here has read the issue itself.
- **Space A40 case battery.** OpenSCQ30 reads the byte as 0 to 10. The captured state has `0x55` (85) there.
  PairFree saw 15 while Google Fast Pair showed the case at 15 % (`docs/soundcore/PROTOCOL.md`, `46e760b`), and its recording has that 15. So
  it is a percentage, and is shown as one. `0xff` is "not reported". Older firmware counts to 10: a user's Space A40 on firmware 04.19 sent 9
  ([issue 152](https://github.com/Oppzippy/OpenSCQ30/issues/152), shown there as 180 % of 5), the same earbuds' other state has 8
  (`captures/a3936_04.19.txt`), and the user says that the vendor's app shows ten steps. So a level up to 10 is a step up to firmware 04.19, a
  percentage from 05.33 on, and not shown between them. *Missing:* a state of firmware 04.20 to 05.32.
- **Space A40 vendor UUID.** This app uses the prefix and the model code, `…d6832e7b3936` (PN-SC-1). The same
  source has a second constant for this model, `…d6832e7e6b2c`, which does not follow that scheme (PN-SC-2).
  It is not used. Settled on 2026-12-18: a recording of the vendor's app with a Space A40 opens `…d6832e7b3936`
  (PairFree `data/soundcore/reports/A3936_06.43.txt`, `46e760b`), and PairFree's `docs/soundcore/PROTOCOL.md` section 1
  says the same.
- **P30i / R50i NC vendor UUID.** Only `…d6832e7b3959`, which follows the scheme, is recognised. OpenSCQ30's simulator has another one,
  `…d6832e7b395b`
  ([`a3959.toml`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/tools/soundcore-device-faker/devices/a3959.toml#L3)),
  and it is left out: that file is the only source, no recording shows the UUID, and a device with it would be sent every command of
  the P30i. PairFree says that a variant of a model can have an id that is not its code, and gives `…d6832e7b395d` to a charging
  case, so an id near 3959 proves nothing. A recording of a P30i or R50i NC that lists the UUID and answers the state request would
  bring it back.
- **Liberty 3 Pro and P40i vendor UUIDs** follow from the same scheme and are not seen anywhere: OpenSCQ30 looks
  only at the first part of the UUID and lets the user pick the model.
- **Vendor UUIDs of the D series.** The last five hex digits of the vendor UUID name the model, and a D series code can
  have `d` where the A series has `b`: the C50i (D1101) is `…d6832e7d1101` (PN-SC-1). The letter of
  the product does not settle it: PairFree's `docs/soundcore/PROTOCOL.md` (`46e760b`, line 831) gives a D series
  charging case, the D1204-Box, `…d6832e7b395d`. So a D series model is recognised only when a source gives its own UUID. For the Space 2 (D1402) that is a device file of
  OpenSCQ30's simulator ([`d1402.toml`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/tools/soundcore-device-faker/devices/d1402.toml#L3), `…d6832e7d1402`). It is weak: the file also has a made-up address, and
  no recording shows the UUID. The same folder has files for three more earbuds, whose states owners have posted since (issues 205, 237, 268 and 311), without a list of services:
  [`d1202.toml`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/tools/soundcore-device-faker/devices/d1202.toml#L3)
  (P31i, `0CF12D31-FAC3-4553-BD80-D6832E7D1202`),
  [`d1202c.toml`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/tools/soundcore-device-faker/devices/d1202c.toml#L3)
  (R60i NC, `…D6832E71202C`) and
  [`d1301.toml`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/tools/soundcore-device-faker/devices/d1301.toml#L3)
  (Sleep A30, `…D6832E7D1301`). How strong this is, honestly:
  - Each UUID has one source, a device simulator, as the Space 2's. All three files have a made-up address and a state the
    simulator answers with. No recording of the vendor's app, and no PairFree report, shows any of the three UUIDs. PairFree
    (`data/soundcore/devices.json`, `docs/soundcore/PROTOCOL.md` section 14, `46e760b`) names the three models and reads the
    P31i / R60i NC sound mode block from the vendor's app 5.0.35, and gives no UUID for them. The private clone lists the
    three models and no UUID (derived-private: PN-SC-8), and its two demo states are copies of OpenSCQ30's (PN-SC-9), so it is
    not a second source.
  - The rule "the last five hex digits name the model" holds for the three: `d1202` and `d1301` are `d` and the code. The R60i NC's
    are `1202c`: the code and its letter, with no `d` in front (`d1202c` would be six digits). So byte 13 of its UUID is `0x71`, not `0x7b`
    or `0x7d`, and the row says so (`Series::NoLetter`, code bytes `20 2c`). Its UUID is not the P31i's, and no `d` or `b`
    row can match it, since a row matches only its own full UUID. `is_vendor_uuid` keeps the high half of byte 13 (`0x7`) and
    leaves the low half open, so it lets `0x71` through: nothing drops it, and a link on it is recorded with the Soundcore scrubber.
  - A row is recognised only. OpenSCQ30's states for these models are not recordings we can use. The P31i's state
    (`d1202.rs`, its tests) and the simulator's are the same bytes, with a serial number and firmware 01.83; its
    test is called `settings_match_soundcore_app` and no source says that a device sent it. The R60i NC's simulator state is
    empty. The Sleep A30 has three states that its parser's test file calls captured from a device on firmware 01.91
    (`d1301/packets/inbound/state_update.rs`), and the test of `d1301.rs` has another one that is made up (serial
    `1301000000000000`, firmware 81.00). The three captured ones are the only real state of the three models, they
    differ in a few bytes only (150 bytes each), and they were not committed here: they hold a real serial number, and no source says which
    other bytes of the state are personal. So none of the three has a
    layout, a display-only row or a capture file, and a follow-up that commits the Sleep A30 states with a scrubbed serial number could
    make it display only. No command id is new and nothing is written.
- **Space A40 gaming mode** is set with `0x0187`, not the Liberty 4 NC's `0x1085`.

### The other rows with a capture

Read from OpenSCQ30's layout and checked against the capture named here, as above. Noise control,
touch controls and the equalizer have their own sections below. The low battery prompt is shown on a P30i / R50i NC with firmware 01.65 alone: for the rest no source says which firmware has it.

| Model | State | Capture | Batteries | Read besides firmware, link bytes and auto power off |
| :--- | :--- | :--- | :--- | :--- |
| P30i / R50i NC (A3959) | 91 bytes | [firmware 01.64, issue 149](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3959.rs#L154-L160) | earbuds, 0 to 10; the state has no case level | touch tone, surround sound, gaming mode (from firmware 01.60 on), low battery prompt (firmware 01.65), dual connection, noise control cycle |
| Liberty 4 (A3953) | 158 bytes | [firmware 03.23, called a real capture; no issue named](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953.rs#L161-L171) | not shown, see below | play and pause when worn, wearing tone, LDAC, dual connection, noise control cycle |
| Liberty 5 (A3957) | 154 bytes | [firmware 03.90, issue 226](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3957.rs#L170-L184) | earbuds and case, 0 to 9 for 10 to 100 % | wearing tone, sound leak compensation, play and pause when worn, touch tone, gaming mode, LDAC, dual connection, volume limit, noise control cycle |
| Sport X20 (A3968) | 143 bytes | [firmware 01.65, issue 170](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3968.rs#L143-L153) | earbuds and case, 0 to 5 | surround sound, touch tone, dual connection, noise control cycle |
| AeroClip (A3388) | 66 bytes | [firmware 01.49, issue 349](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3388.rs#L220-L225) and [firmware 01.49, out of the case](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3388.rs#L251-L256) | earbuds and case, 0 to 9 for 10 to 100 %; no charging bytes | touch tone, dual connection; it has no auto power off in its state |
| Liberty 2 Pro (A3909) | 36 bytes | [firmware 01.28, issue 264](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3909.rs#L152-L155); the test names the A3957 as its device, see below | earbuds, 0 to 5; the state has no case level | nothing: it has no firmware, serial number, switches or auto power off |

- **P30i / R50i NC.** Gaming mode (byte 78) and the low battery prompt (byte 77) need a certain firmware (`FLAG_FIRMWARE` in `models.rs`), see
  "Settings that can be changed". The charging bytes are `0xff` in the capture, so charging is unknown.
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
  write (`0x0387`) of the Liberty 4 NC carries the same test and is masked too; the Space A40's is kept only without a test, and zeroed otherwise. On the Liberty 4 NC and the Liberty 5 Pro
  no source names byte 59, which the other rows have as the age, so it is masked in case it is
  the age (also in the committed capture), with its copy in the write (body byte 25) and the gender before that copy (24). The app still carries the byte back
  to the earbuds as they reported it.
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

**Sent to these models:** `0x0101`, for the reasons given for the first three, and to the P30i also what "Settings that can be changed" lists. OpenSCQ30 sends it to each of them,
and the capture is the answer; PairFree's reports show the AeroClip and the P30i answering it too. These captures are
packet bodies, so no frame with the command id was seen for the other four. The Liberty 4 also takes the noise control mode; the others
take no setting.

### Headphones

One battery and one firmware version; no case and no second side, so the app shows neither. Read from OpenSCQ30's layout
and checked against the capture named here. Noise control, touch controls and the
equalizer have their own sections below.

| Model | State | Capture | Battery | Read besides the firmware |
| :--- | :--- | :--- | :--- | :--- |
| Life Q30 / Q30 (A3028) | 60, 67 or 70 bytes | [firmware 03.50, issue 123](https://github.com/Oppzippy/OpenSCQ30/issues/123) (rebuilt from a summary of the issue, not observed), [firmware 04.33, issue 141](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3028/packets/state_update_packet.rs#L354-L374) and [firmware 05.19, issue 34 of its Flathub package](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3028/packets/state_update_packet.rs#L378-L386) and [firmware 05.24, an owner's Q30](https://github.com/ncr/omarchy-headphones/blob/a342576091b6c62deb84c007ad58bae988bbf7c5/docs/captures/soundcore-life-q30.txt) | 0 to 5 | auto power off |
| Life Tune (A3029) | 60 bytes | [firmware 03.50, a user's report in PairFree](https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/data/soundcore/reports/A3029_03.50.txt) | 0 to 5 | nothing |
| Q20i (A3004) | 61 bytes | [firmware 05.08, a user's report in PairFree](https://github.com/Omega-Destroyer/PairFree/blob/46e760b52cf5f172083491f3366afd7da3ee820b/data/soundcore/reports/A3004_05.08.txt) | 0 to 5 | nothing |
| Space One Pro (A3062) | 95 bytes | [firmware 03.37, issue 194](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3062.rs#L89-L103) | 0 to 9 for 10 to 100 % | LDAC, dual connection, auto power off, volume limit, noise control cycle |
| Space 2 (D1402) | 103 bytes | [firmware 02.59](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/d1402.rs#L91-L98) and [01.59](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/d1402.rs#L100-L108), both issue 313 | 0 to 9 for 10 to 100 % | surround sound, play and pause when worn, LDAC, dual connection, auto power off, volume limit, noise control cycle |

- **Battery scales.** Those of the Q20i, the Space One Pro and the Space 2 rest on OpenSCQ30 alone.
- **Life Q30.** Only these three lengths are read. The state of firmware 03.50 was rebuilt from a summary of issue 123: the issue itself could
  not be read, so the bytes are not compared with it. It ends after the serial number, so it does not give the automatic power
  off, and its kind of place, transparency kind and level are all `ff`: they are not shown, and the noise control mode is not changed there. What the three more bytes of firmware 05.19 and 05.24 mean is not known. With 05.24 a level of 1 came with 20 % from BlueZ, so the scale is seen on a real one. OpenSCQ30
  also parses a touch control switch and dual connection, and shows neither; nor do we.
- **Life Tune.** OpenSCQ30 reads it with the Life Q30's code (`device_model.rs:98`). Its state ends after the serial number, where the Life Q30's has the
  automatic power off, so the app says that the status does not give it. The report has the serial number masked, so the code in it is not seen. PairFree's app
  reached these headphones on the standard serial port.
- **Q20i.** OpenSCQ30 describes 39 bytes, and PairFree reads two more as noise control (`docs/soundcore/PROTOCOL.md`,
  section 12), so the block has six bytes, as in the vendor's app's own `0x0681`. No source says what the last 20 hold, so a recording keeps only the bytes
  this app reads. The report has the vendor's app asking `0x0101`, and names this model's vendor UUID, `…d6832e7b3004`.
- **Space One Pro.** The charging byte is `0xff` in the capture, so charging is unknown.
- **Space 2.** One of the two states had a real hearing test, with its time and the age of the user. The committed copy has
  blank values there. No source says what the last five bytes hold. They are `0xff` in
  both states, like an age that is not set, so a recording blanks them too.
- **The low battery prompt** is read on the last two and not shown, as above.

**Sent to these models:** `0x0101`, and to the Q20i, the Life Q30 and the Space One Pro also what "Settings that can be changed" lists. The captures from OpenSCQ30 are packet
bodies, except the Life Q30's first one, which is a whole frame with a checksum that agrees. The Life Tune also takes the noise-control changes described below.

### Noise control

Byte 0 of the block is noise cancelling (0), transparency (1) or normal (2) on every model. What follows differs, so each row
names its format (`messages/modes.rs`, `ModesFormat`). A field that a format does not have is "not available", never off.
`captures/features.rs` decodes the block of every capture. It expects what OpenSCQ30 asserts for the same packet; for the A3936, A3028
and A3004, and the P40i with one earbud, OpenSCQ30 asserts nothing and the values are the bytes in its field order.

| Model | At, length | Shown | Carried, not shown |
| :--- | :--- | :--- | :--- |
| Space A40, Liberty 3 Pro, Sport X20 | 117, 121, 117; 6 | type (manual, adaptive), levels 1 to 3, adaptive level, transparency, wind noise | byte 5: a sensitivity, or not known |
| Liberty 4 | 121; 6 | wind noise | the rest: the vendor's app does not offer it ([`a3953/structures.rs`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953/structures.rs)) |
| P40i | 119; 7 | type (manual, adaptive, multi scene), levels 1 to 5, adaptive level, transparency, wind noise, scene | byte 5 |
| P30i / R50i NC | 64; 7 | the same without transparency | byte 2; byte 5, where `ff` goes back as 0, as recorded |
| Liberty 5 | 119; 7 | type (manual, adaptive, transportation), levels 1 to 5, adaptive level, transparency, wind noise, plane or car | byte 5 |
| Life Q30 / Q30, Life Tune | 35; 4 | type (transportation, outdoor, indoor, manual), levels 0 to 10, transparency | |
| Q20i | 35; 6 | wind noise | bytes 1 to 3 and 5, see below |
| Space One Pro | 69; 6 | type (manual, adaptive), levels 1 to 5, adaptive level, wind noise | byte 5, a transparency level |
| Space 2 | 71; 6 | levels 1 to 5 | the rest: no source names it |

- **Wind noise.** Bit 0 is the setting and bit 1 says that wind is heard, so a byte of 2 or 3 is not an error. OpenSCQ30 and
  PairFree's reading of the vendor's app agree. On the Space A40 and the P30i / R50i NC a write that does not change wind noise sends the
  byte back as reported, and a change of wind noise on the P30i / R50i NC changes bit 0 alone. OpenSCQ30 sends bit 1 back too
  ([`wind_noise.rs`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/common/structures/wind_noise.rs#L29-L31));
  the recordings of these two have only 0 and 1 there. The Q20i and the Liberty 4 are the exceptions, see below. The Liberty 4 NC keeps its 0 or 1 (BudsLink), and so does the Space One Pro.
  - **Open on the Liberty 4 NC:** its byte is read as 0 or 1 only. If it sets bit 1 as its siblings do, a 2 or 3 is an unknown value, and noise
    control cannot be changed while wind is heard. Its recordings have only 0 and 1 there, so nothing shows that it does, and nothing wrong would be sent. A state with
    wind heard would settle it.
- **Q20i.** OpenSCQ30 reads bytes 1 to 3 as it does the Life Q30's, PairFree (from the vendor's app) as the Space A40's. They are
  carried and the app says that it cannot read them.
- **AeroClip and Liberty 2 Pro** have no such block in the sources.
- **P30i / R50i NC, options that need a mode.** The type is taken while noise cancelling is on, the level and the kind of place only
  with the type they belong to (manual, multi-scene), and wind noise in noise cancelling and transparency
  (OpenSCQ30 `a3959/structures/sound_modes.rs:21-43`, b9d2bab). The recording of the vendor's app changes them in these modes
  alone. In another mode the app refuses the change with the reason (`noise_option_off`) and sends nothing.

### Touch controls

An action byte holds two actions: the low four bits are for both earbuds in use, the high four for one alone. The link
flag (state byte 1) picks the half, and a flag that is neither 0 nor 1 picks none, so nothing is shown. `0xF` is "nothing". The formats
are in `messages/buttons.rs` (`ButtonFormat`), and `captures/features.rs` decodes the gestures of every capture. It expects what OpenSCQ30 asserts
for the same packet; for the A3936, the A3953, the one-earbud P40i and the AeroClip out of its case OpenSCQ30 asserts nothing, and the values are the
bytes read by hand.

| Model | At | Format |
| :--- | :--- | :--- |
| Space A40, Liberty 3 Pro | 104 | an "on" byte with the same two halves, then the action: a touch that is off still has an action. Action 9 is gaming mode, on the Space A40 only |
| Liberty 4 | 104 | the same two bytes, with the "on" byte not used. The long press (112 to 115) is skipped: its app hides it and it does nothing |
| P40i, Liberty 5, Sport X20 | 110 | one byte |
| P30i / R50i NC | 55 | one byte |
| AeroClip | 37 | one byte; double and triple press only, as its app offers. The switch for all touch controls (byte 48) is not shown |
| Liberty 2 Pro | 31 | one byte with one action for both cases: volume, track and voice assistant |

- **Not read.** The one button of the Space One Pro and the Space 2 (double press, and long press on the Space 2): this app shows a
  touch control with a side, and these have none. The sources have no touch controls for the Life Q30, the Life Tune and the Q20i.

### Equalizer

The preset is two bytes, low byte first (`fefe`: a custom curve), then each band as tenths of a dB plus 120. The app shows the first
eight bands. While HearID is on, the hearing curve plays and not the preset, so the app shows HearID, and a switch that is neither 0 nor 1
leaves the equalizer unknown. The formats are in `eq/shown.rs` (`EqFormat`), and `captures/features.rs` decodes every capture.

| Model | At | Channels and bands | HearID switch |
| :--- | :--- | :--- | :--- |
| Space A40, Liberty 3 Pro, Liberty 4 | 32 | 2 of 10 | 55 |
| P40i, Liberty 5, Sport X20 | 38 | 2 of 10 | 61 |
| P30i / R50i NC | 32 | 1 of 10 | none in the sources |
| AeroClip | 50 | 1 of 10 | none in the sources |
| Q20i | 23 | 1 of 10 | none in the sources |
| Space One Pro, Space 2 | 23 | 1 of 10 | 37 |
| Life Q30, Life Tune | 2 | 1 of 8 | 14 |

- **Preset names.** The ids are the Liberty 4 NC's. Bass Booster is `7e7e` in place of 2 on the Q20i, the Space One Pro and the Space 2
  (PairFree `eq_presets.json`; the vendor's app sends it to the Q20i). The curve behind a name can differ: the Liberty 3 Pro has 13 of its own. Only the name
  is shown. The AeroClip out of its case reports preset 30, which no source names, so the number is shown.
- **Liberty 2 Pro.** Not read: the state has only a preset id, and it does not follow the earbuds.
- **Recordings.** The HearID switch, the HearID type and the favourite genre stay in a recording made with `dcx record`, on the Liberty 4 NC too: they are readings. The
  HearID curves, their time, the gender and the age are masked.

### Settings that can be changed

Three models have a recording of the vendor's app changing their settings, published by PairFree (46e760b, `data/soundcore/reports/`).
That is a source of its own, and OpenSCQ30's commands are the other. `captures/writes.rs` builds every recorded write that this app has from the
state before it and gets the same bytes. Each write is sent once and confirmed by the state, or shown as not confirmed.

| Command | Setting | Space A40 | P30i / R50i NC | Q20i |
| :--- | :--- | :--- | :--- | :--- |
| `0x0681` | noise control | the mode only, see below | yes, see below | the mode only, see below |
| `0x0481` | what a touch control does | yes | yes | no touch controls |
| `0x0682` | the modes a touch goes through | not recorded | yes | none |
| `0x0183` | touch tone | yes | yes | none |
| `0x0187` | gaming mode | yes | yes, from firmware 01.60 on, see below | none |
| `0x0286` | surround sound | recorded, and no byte of the state is known, see below; this app does not read or change it yet, and says so | yes | none |
| `0x0186` | automatic power off | not recorded | yes, and off; not 60 minutes, see below | none |
| `0x0283` | equalizer | other command (`0x0387`) | yes | yes |
| `0x1082` | low battery prompt | none | yes, on firmware 01.65 alone, see below | none |
| `0x0387` | equalizer with HearID | yes, 92 bytes, on earbuds without HearID data only, see below | other command | other command |

`0x0681` carries the whole noise control block, so the second source is needed for each field of it (`guard/lists.rs`, `MODE_FIELDS`). "Recording" means that the
recording changes the field. A field with one source is shown, and refused before anything is sent.

| Field of `0x0681` | Space A40 | P30i / R50i NC | Q20i |
| :--- | :--- | :--- | :--- |
| Mode (byte 0) | **changed**: OpenSCQ30, recording | **changed**: OpenSCQ30, recording | **changed**: OpenSCQ30, recording |
| Type (byte 3) | shown: OpenSCQ30 only | **changed**: OpenSCQ30, recording | not shown: the sources differ |
| Manual level (byte 1, high half) | shown: OpenSCQ30 only | **changed**: OpenSCQ30, recording | not shown: the sources differ |
| Adaptive level (byte 1, low half) | shown; a reading, no setting | shown; a reading, no setting | not shown: the sources differ |
| Transparency type (byte 2) | shown: OpenSCQ30 only | not shown, carried | not shown: the sources differ |
| Wind noise (byte 4) | shown: OpenSCQ30 only | **changed**: OpenSCQ30, recording | shown: PairFree only |
| Kind of place (byte 6) | none | **changed**: OpenSCQ30, recording | none |

- **Space A40 fields.** PairFree is no second source for them: its `docs/soundcore/PROTOCOL.md`, section 6, says that what it has on this model is from
  OpenSCQ30, and lists only byte 0 of the block as confirmed on the owner's pair. `A3936State.kt` names and changes byte 0 alone.
- **Q20i wind noise.** PairFree read it in the vendor's app (section 12). OpenSCQ30's `a3004` reads a block of four bytes and has no wind noise.
- **Space A40.** The recordings of `0x0187` and of five of the seven `0x0681` are of PairFree's own app, with the earbuds' states after them; the other two `0x0681`, `0x0481`
  and `0x0183` are of the vendor's app. Turning a
  touch on or off takes `0x0483`, which is in the range this app never sends, so a touch that is off stays off.
- **Space A40 equalizer (`0x0387`, 92 bytes).** The recording has seven writes of the vendor's app 6.4.0 to firmware 06.43: six custom curves (flat, +6 dB on
  the first band, -6 dB on the eighth) and preset 0. The other source is OpenSCQ30 (`a3936.rs:49`, `set_equalizer_and_custom_hear_id.rs:51-113`, `b9d2bab`).
  All seven are built byte for byte from the state before them (`eq/hearing.rs`, `captures/writes.rs`). The body, and where each byte comes from:

  | Bytes | What | From |
  | :--- | :--- | :--- |
  | 0-1 | preset, or `fe fe` | the change |
  | 2-3 | HearID genre | state, bytes 101-102 |
  | 4-23 | the curve, once for each earbud: eight bands, then `78 78` for a custom curve and `78 00` for a preset | the change; both sources |
  | 24 | gender | **no state reports it**; `ff` in all seven, 0 in OpenSCQ30 |
  | 25 | age | state, byte 54 |
  | 26 | HearID on (OpenSCQ30: an unknown 0; PairFree from the vendor's app, `PROTOCOL.md` "The write", `0ebba78`: the switch) | state, byte 55 |
  | 27-46, 47-50, 51, 52-71 | HearID curves, time, type, custom curves | state, bytes 56-100 |
  | 72-91 | the curve after compression, once for each earbud, each ending in `78 00` | `apply_drc` of OpenSCQ30, in whole numbers (`eq.rs`); +6 and -6 dB are recorded |

  - **Refused with any other HearID data.** The recorded earbuds have no hearing test: age `ff`, the switch, time, type and genre 0, and each curve `ff` nine times and
    a 0. The write is built only on exactly those 49 bytes. With a hearing test the gender is not known, and the sources do not settle it: OpenSCQ30 sends 0 to
    everyone, and PairFree (`equalizerWrite`, `A3936State.kt`, `0ebba78`) `ff` to everyone. A wrong one would change someone's hearing profile. The state of
    firmware 05.33 (`captures/a3936_05.33.txt`) also has age `ff`, but 0 in the curves, and is refused too, as no recording has a write to such earbuds.
    *Missing:* a recording of the vendor's app changing the equalizer of a Space A40 that holds a HearID profile, and of one with the zero curves.
  - **Presets.** Only preset 0 is recorded on it. For the rest the sources are OpenSCQ30's table for this model (`a3936.rs:50`, `common_settings_type_2`) and the vendor's app
    3.3.0, whose table PairFree read for this very model (`A3936CmdService`, `docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md:127-147`): 21 of 22 agree and are set. Rock is refused.
  - **Confirmation.** By the state, as for every write. No state with a custom curve is recorded; where OpenSCQ30 reads it is where this app does. If the earbuds
    report it otherwise the change shows as not confirmed.
  - **One earbud alone.** Refused: the recording has both connected, and OpenSCQ30 changes nothing without both (`setting_handler.rs:168`).
  - **Recordings by `dcx record`** keep these bytes when they say that there is no hearing test, so that the write can be replayed, and mask them otherwise.
- **P30i noise control, byte 5.** Both recorded states have `ff` there and every recorded write has `00`, so `ff` goes back as `00`. No recording has another
  value: any other goes back as it was reported. PairFree read in the vendor's app that it is environment detection, written as 1 or 0; OpenSCQ30 calls it an
  adaptive sensitivity. It is not shown.
- **P30i gaming mode and low battery prompt.** The writes are one byte, 1 or 0: OpenSCQ30 (`a3959.rs:58-59`, `common/packet/outbound.rs:43` and `:50`,
  b9d2bab) and the recording of the vendor's app, with 1 and 0 for each. The state bytes that confirm them are 78 and 77: OpenSCQ30
  (`a3959/packets/inbound/state_update.rs:87-88`), and PairFree, which read the vendor's parser class of this model for its A30i row
  (`data/soundcore/devices.json:3950-3994`, 0ebba78). PairFree's row for the P30i itself is OpenSCQ30's and does not count. The recording has no
  state after these writes; the ones before them have 00 and 01 there, and the vendor's app then turns gaming mode on first and the
  prompt off first. If a byte were wrong, the write would end as not confirmed.
- **P30i firmware.** Gaming mode is from 01.60 on, on each earbud that is there: OpenSCQ30 alone says so (`state_update.rs:125-126`; PairFree's `min_firmware` is
  taken from it), and it only refuses more. For the low battery prompt no source names a firmware. The vendor's app changes it on 01.65, so it is shown and
  changed there and on no other: on the Liberty 4 NC a newer number (04.00 to 04.80) lacks it.
- **P30i automatic power off.** "Off" is sent as `00 03`, byte for byte what the vendor's app sends, with the index at 2 before it. OpenSCQ30 sends `00` with the
  index of the state: both have 0 as the switch, and the vendor's own call takes a switch and an index (PairFree `docs/soundcore/CMM2_COMMANDS.md:24`). The state
  confirms it by the switch, whatever its index. 10, 20 and 30 minutes are recorded. 60 minutes is not set: no recording has it, and
  its index in OpenSCQ30, 3, is the one the vendor's app sends with "off". PairFree offers it and names this recording as the source
  (`SoundcoreSession.kt:598`, 0ebba78), but the recording has no `01 03`; its 10, 20, 30, 60 from the vendor's app is for the P42i
  (`docs/soundcore/PROTOCOL.md:666`). Missing: a recording of the vendor's app with 60 minutes on a P30i.
- **P30i touch controls.** The recording has no state after the last touch control writes, so only the answer `0x0481` shows that they were taken.
- **Space A40 surround sound.** The recording has `02 86` with 1 and 0, and OpenSCQ30 has the command on other models, not on this one. No source says which byte
  of the state holds it: OpenSCQ30's `a3936` has no such field, PairFree says that it is not known (`docs/soundcore/PROTOCOL.md:255-256`, 0ebba78), and no
  published state is said to have it on. A change could not be confirmed, so it is refused. Missing: a state read with it on.
- **Space A40 automatic power off.** The state is shown. OpenSCQ30 alone has the write for this model: PairFree's page takes it from there, and no recording has it.
- **Q20i.** The wind noise byte goes back as the switch alone (`8d` as `01`), and the last byte as reported, as in the recording. Rock ends in
  +4 and +5 dB there, so it is set on this model although it is disputed for the others.
- **Touch actions.** The ids are one table for all models. Recorded on the P30i: 0 to 6 (volume, track, noise control, voice assistant, play) and `f` (none); OpenSCQ30
  has the same on each of its presses (`a3959.rs`, `COMMON_ACTIONS`). All are set there. On the Space A40, 1 and 3 are recorded, for a left single tap; the others are named by
  OpenSCQ30 for this model and by the P30i's recording for the shared table. So these are set: 0, 1, 2, 3 and 6 on every press, and 4 and 5 on a double tap and a long press. These are
  refused: 4 and 5 on a single tap (OpenSCQ30 does not offer them there), 9 (gaming mode, OpenSCQ30 only) and turning a press on or off.
- **P30i presets.** Seven are recorded on it (0, 2, 3, 8, 10, 20, 21). For the rest the sources are OpenSCQ30's table for this model (`common_settings_type_2`, `a3959.rs:44`) and the
  vendor's app 3.3.0 as PairFree read it, for the table of five other models, which is the same (`docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md`): they agree on 21 of 22 curves, and those are set. Rock is
  the one they differ on, and it is refused.
- **One earbud alone.** The write sets the action for both earbuds, so it is refused while one is used alone.
- **The reasons.** A setting whose command has one source says so. The Space A40's equalizer has two, and is refused for the HearID data of the earbuds, so it has a reason of its own.
  The read only models say only that this app cannot change their settings yet, and the two with the mode alone say that it is the only setting changed yet: some of what is
  left has two sources (the Life Q30's equalizer), so a missing source is not the reason for every one of them.
  "Not available on" is kept for what no source has on the model: a switch that a recording changes there is never answered so
  (`a_recorded_switch_is_never_called_missing`). A setting that is not shown on a firmware is refused for the reason its reading gives.
- **The other models** stay read only: see "What is missing for the others". Find device (`0x1089`) is in the P30i's recording and on the never-sent list: it plays a loud sound, and OpenSCQ30 does not
  have it.

### Changes opened since 2026-12-25

The owner's rule since 2026-12-25 (H2 in `engineering-rules.md`): one **official** source is enough, the maker's app or a published reading of it that names the app and the
place in it. Only where nothing official exists, two **separate** sources must agree on the command, its values and that this model takes it. What a real device does beats both.
Each entry of `guard/lists.rs` names its kind (`SourceKind`: `Official` with the app and the place, `Seen` on a real device, `Separate`), and
`every_entry_says_what_kind_of_source_it_has` fails without it. `captures/sources.rs` compares our bytes with those of the sources, opened again at the line.

**One judgement to know about** (accepted by the coordinator, 2026-12-25). r60i-control and HeadphoneCatalyst took their bytes from OpenSCQ30. They count only for what they
name on that model and say a real one took: the device answered, and the state showed it. A general "works" does not count.

OpenSCQ30 alone is an ordinary source. Only its Liberty 4 notes name the place in the maker's app, and they are official for that model.

| Model | Opened | Second source, and its kind | Tried on a real one? |
| :--- | :--- | :--- | :--- |
| Liberty 4 (A3953) | wind noise | **official**: Soundcore 6.4.0, `A3953CmdService.G1` (OpenSCQ30 `a3953/structures.rs:14-46`), and 3.3.0, `q1` (PairFree, below): the same six bytes | not said |
| | touch controls (single, double, triple press) | **official**: Soundcore 6.4.0, `CmmBtCmdService.t2` called by `BaseControllerSelectVM.sendClickTypeCmd` (OpenSCQ30 `a3953.rs:30-39`) | yes, 2026-09-14 |
| Liberty 5 (A3957) | noise control mode | omarchy-headphones: an owner's frames, read back | yes, 03.97 |
| | gaming mode, `10 85` | soundcore-liberty5-windows: the vendor's app recorded, and sent to an own pair. It found that `01 87` is not known to them | yes, 04.90 |
| Space 2 (D1402) | noise control mode | omarchy-headphones: an owner's frames | yes |
| Space Q45 (A3040) | noise control mode | SoundcoreManager: an own encoder, by someone with the states of a real one | the author had one; [an owner](https://github.com/maniacx/Bluetooth-Battery-Meter/issues/121) confirms the command |
| Liberty 4 Pro (A3954) | wind noise, automatic power off, wearing detection; the low battery prompt on 04.29 | SoundcoreNext: set, read back and restored | yes, 04.29 |
| | equalizer: 22 presets and an own curve, only when byte 66 of the state is `ff` (below: no state we know of has that) | **official**: two `03 87` frames of the maker's app are recorded; SoundcoreNext set two presets and a curve and read them back | yes, 04.29 |
| Space One Pro (A3062) | equalizer: 21 presets and an own curve | SoundcoreNext: the state before and after a write is recorded | yes, 04.39 |
| | automatic power off | SoundcoreNext: moved, read back and restored | yes, 04.39 |
| Life P3 (A3939) | noise control mode, kind of place, transparency kind | SoundCoreLifeP3: recorded frames of the vendor's app | yes |
| | 21 presets and an own curve, `02 83` with two channels | SoundCoreLifeP3 and tuneport. OpenSCQ30 sends `02 81`: tuneport's real one keeps that and plays nothing of it, so OpenSCQ30 is no source here | yes, 12.14 |
| Life Q30 / Q30 (A3028) | kind of place; 21 presets and an own curve, `02 81` | SoundcoreDesktop: its owner's program | yes, firmware not said |
| R60i NC (D1202C) | noise control (every part), touch controls, automatic power off, touch tone; the low battery prompt on 03.89 | r60i-control | yes, 03.89 |
| | equalizer: 21 presets and an own curve, only when byte 60 of the state is 0 (below) | r60i-control | yes, 03.89 |
| Space One (A3035) | noise control mode, type, level | HeadphoneCatalyst | yes, 05.94 |
| | equalizer: 21 presets, no own curve, only when bytes 35 and 36 of the state are `ff` (below: neither published state has that) | HeadphoneCatalyst: its author chose presets on a real one and does not name a curve | yes, 05.94 |
| Liberty 3 Pro (A3952) | noise control (every part), touch controls, touch tone, wearing detection, wearing tone | Gadgetbridge lists the model with each | **not known** |
| Sport X20 (A3968) | touch controls, touch tone, surround sound, automatic power off | Gadgetbridge lists the model with each | **not known** |
| V20i (A3876) | touch controls, gaming mode, automatic power off | Gadgetbridge lists the model with each | **not known** |

The app and `dcx` say on the last three that nobody has tried the changes on the model yet (`NOT_TRIED`).

- **Automatic power off "off"** carries a time index that means nothing. Each model gets the one its second source sent: 3 for the Sport X20 and the V20i, 2 for the Liberty 4 Pro, 0 for the others.
- **Options that need a mode** (the type, the level, the place) are held back until the device is in that mode, as on the P30i: a Space One refuses them otherwise.
- **While HearID is on**, the equalizer of the Life P3 and the Life Q30 is not changed: no source shows what they play then.
- **Rock** stays off on both: +3 and +3 dB at its end in the recorded frames, +4 and +5 dB in OpenSCQ30.
- **Gadgetbridge has another shape for the Life P3's and the Sport X20's noise control** (five bytes). It marks its Life P3 as experimental, and three sources agree on four bytes. For the Sport X20 it stands against
  OpenSCQ30 alone, so its noise control stays closed.
- **Models read since then:** the Life P2 Mini, C50i, Q11i, P31i and Sleep A30 are read only (the A20i and the P20i / P25i / R50i were, until "The R50i and the R50i VI"), and the Life P3, V20i, Space One, Space Q45 and R60i NC are read too. The question and the
  layout are OpenSCQ30's, and the state is an owner's (`captures/issues.rs`); a state of another length, or whose serial number names another model, shows nothing. One owner's Life P2 Mini
  ([issue 386](https://github.com/Oppzippy/OpenSCQ30/issues/386)) sends another state, which is not read. The equalizer of the V20i is not named: its presets have other numbers.

#### The equalizer that carries HearID

The write `03 87` of these four models holds the `HearID` bytes, the result of a hearing test, as that of the Space A40 does. The rules, in `eq/hearing.rs`:

- From the switch to the genre every `HearID` byte goes back as it was read. `nothing_but_the_bands_differs_and_no_hearing_test_is_written_over` compares two writes on one state for each model, and changes every byte of the state from the end of the curves to the genre in turn.
- Nothing is sent when `HearID` is on, when there is a hearing test (any curve, time or genre), or when the block is too short to read whole: the page says that it is not known how
  to send that data back. The write also has a byte that no state reports, so a profile could not be kept whole.
- The byte before the switch is in the state and in the write, and the write has a constant there. Where the state has another value, nothing is sent. On the
  **Liberty 4 Pro** the maker's app sends `ff` and every state we know of has 0 (SoundcoreNext's, omarchy-headphones' and those of cetio/soundcore-a3954-dump `73196a5`). SoundcoreNext wrote `ff` to a real one, and its notes do
  not say what byte 66 was afterwards. In cetio's states it is still 0 after five presets chosen in the maker's app, but those earbuds have a hearing test and what the app sent there is not recorded. So no
  Liberty 4 Pro we know of can have its equalizer changed yet. One state read after such a write settles it. On the **R60i NC** both sources send 0, and the state has `ff`
  until the first such write (r60i-control saw it change to 0). The one recorded state has `ff`, so many owners will see the reason instead of the control. A recording of
  the maker's app choosing a preset on an R60i NC would settle what it sends there.
- The Space One and the Space One Pro have both bytes in the state (35 and 36), and both are compared, with one exception: byte 35 of the **Space One Pro**. The write sends 0 there, and a real
  one had `1e` before it and after it (SoundcoreNext `core/data/a3062-eq-custom.json`), so it keeps its own. On the **Space One** the write sends `ff`, both published states have another value in byte 35
  (OpenSCQ30's `a3035.rs`, firmware 06.87, and its issue 206, 06.90, where our copy has `ff` because the byte may be personal), and no source shows it after a write. So no Space One we know of can
  have its equalizer changed yet. One state read after such a write settles it. The Space A40, the Liberty 4 Pro and the R60i NC report only the byte before the switch, and nobody can compare the other.
- On the Liberty 4 Pro and the R60i NC an equalizer change turns **spatial audio** off. The app has no reading for it, so nothing is sent while the state has it on.
- With one earbud in the case nothing is sent, as on the Space A40.
- An own curve of the Space One Pro ends in 0 for a band that is not shown; OpenSCQ30 has 120, and the real headphones decide.
- Rock is set on the Liberty 4 Pro: the maker's app sent it there, with +4 and +5 dB at its end.

Stays closed, and why:

| Model | Setting | Why |
| :--- | :--- | :--- |
| Liberty 4 Pro | sound leak compensation | `10 9A` in SoundcoreNext, which turned it on and off on a real one and read it back; `10 86` in OpenSCQ30. `10 9A` is not on the list of ids we send: adding it is a decision of its own |
| | the modes a touch goes through | both sources write 0 for one earbud alone, where the state has a set: that would drop it |
| | the strength on the scale | omarchy-headphones names `A3954CmdService.M0` for it and set it on a real one; OpenSCQ30 has the scale the other way round. The mode and the strength are one scale of 11, so it needs a mock first |
| Space Q45 | type and level | the owner in issue 121 found other values than OpenSCQ30; wind noise: that owner alone |
| Space One | wind noise, automatic power off, play and pause | no source says that a real one took them |
| Liberty 5 | the other parts of noise control, touch controls | OpenSCQ30 alone |
| Space 2, Space One Pro | level, type, wind noise | OpenSCQ30 alone |
| R60i NC | the modes a touch goes through | r60i-control alone: OpenSCQ30's module for it has no such write |
| Space One | an own equalizer curve | OpenSCQ30 alone |
| Liberty 4 | equalizer | the maker's app sends the longer body there too (`Cmm2CmdData.p1`); not built |
| P31i | touch controls, touch tone, auto power off and the other switches | OpenSCQ30 alone; the R60i NC is a sister model and no source for it. The noise control is open since 2027-01-01 (below) |
| P40i, AeroClip, Liberty 2 Pro, C50i, Q11i, Life P2 Mini, Sleep A30 | any change | OpenSCQ30 alone. The noise control mode of the P40i can be tried (`docs/try-it.md`) |
| Life Tune | settings other than noise control | no evidence opens those writes |

### The P31i and the Life P2 Mini (2027-01-01)

Two models have a published reading of the maker's app that had not been used.

- **P31i, noise control (`06 81`).** PairFree `67877f4`, `docs/soundcore/PROTOCOL.md` L733-L739, names `D1202AnalysisService.y3` and `D1202CmdService.M0` of Soundcore 5.0.35: eight bytes, the mode, the manual and adaptive levels, the side tone switch, the kind of noise cancelling, wind noise, a carried byte, the multi-scene setting and one more carried byte. That is official. Changed here: the mode, the manual level, the kind, the scene and wind noise. The side tone is carried and has no row, so the app no longer shows a transparency kind for this model (the R60i NC keeps it: r60i-control set it on a real one). As on the P30i, an option waits for its mode. Nobody is known to have tried it, and the app says so. Its trial ("Try it") is gone, as it is not needed.
- **Life P2 Mini, touch tone and touch controls: closed** (2027-01-01, after review). The cited place shows that the maker's app builds the A3944 with the A3948's service and state classes, and the same reading says that this does not prove equal abilities; OpenSCQ30's entry is then the only source that names the two settings for this model. PairFree's tables are read from OpenSCQ30 and Gadgetbridge's entry for these earbuds is a guess, so there is no second one.
- **Left closed, and why.** Gadgetbridge (`a96c488`) now has entries for the P40i, P31i, P2 Mini and others. Their author says that they do not own them, and the list of the P2 Mini has noise control, which these earbuds do not have, so those entries are guesses and count for nothing. For the A3033, A3926, A3930, A3933, A3945 and A3909 the 2.9.9 reading names the state parser, but not the command the app writes the setting with, and PairFree's touch tables are read from OpenSCQ30, so they are not a second source. The Liberty 5 Pro (its reading in PairFree is of D1203, a newer product) and the C30i and Vortex (no recorded state) stay as they are.

### The R50i and the R50i VI

Read 2026-12-31. The R50i VI (A3969) is a model of its own. The maker's app builds it with the service and state classes of the A3948,
as it does the A3949 (PairFree `docs/soundcore/PROTOCOL.md:642`, `67877f4`, a reading of Soundcore 5.0.35), so both rows share a layout and take the same
changes. The A20i (A3948) takes them too, but for gaming mode, which it does not have: those classes are its own, and OpenSCQ30
`a3948.rs` has the same settings. On the R50i VI the equalizer was changed and read back on a real pair; its touch tone and touch
actions, and every change of the other two, are not known to have been tried. All three stay on `NOT_TRIED`.

**Seen on real devices.** The owner's `soundcore R50i VI` on Linux, 2026-12-31, firmware 18.46, the right earbud alone
(`captures/a3969_18.46_one_earbud.txt`): 88 bytes in the layout of the A3948, and a serial number that starts with `3948`, the A20i's
code, not `3969`. So for that exact name `3948` and `3969` both name the R50i VI; without it `3948` stays the A20i. It reported
gaming mode off and the touch tone on. With one earbud the touch controls that apply are those for one earbud alone, which had
nothing for each left press; a write then would change those (OpenSCQ30 `button_configuration.rs`), but none is recorded, so no
touch control is changed until both earbuds are linked.

**Changed on the real pair**, 2027-01-01, firmware 18.46, both earbuds (`captures/a3969_18.46_equalizer.txt`). The equalizer
(`0x0283`) was changed and read back. The earbuds acknowledge it within 60 ms (once after 540 ms), and a state asked for 250 ms
after the change may still hold the old equalizer, so a state with the old value is asked for again (below). Gaming mode (`0x0187`)
was read back once without an acknowledgement: the app sent "off" right after "on", and its switch sends the opposite of what the
state last said; the byte itself is cut from the report. Touch tone and touch actions are not tried yet.

A state with the value from before the change does not decide it, on every Soundcore model: the state is asked for again after
0.5, 1 and 2 s, within one reply wait (5 s) of the first request. Only the read is repeated, never the change. A state with
the wanted value confirms at once, one with a third value is the answer, and an acknowledgement alone never confirms.

| Command | Setting | Evidence |
| :--- | :--- | :--- |
| `0x0283` | equalizer presets with the DRC packet, two channels | official: `CmmBtCmdService.q6` through `A3948CmdService`, Soundcore 5.0.35 (PairFree `data/completeness.json`, `soundcore-openscq30-layouts-vs-app`); the bytes for Piano are those of OpenSCQ30 `r50i_set_eq_matches_soundcore_app`, `b9d2bab` |
| `0x0187` | gaming mode | official: the switch as `A3948AnalysisService.e1` reads it, the command in the app's `Cmm2CmdData` table (3.3.0 and 5.0.35); OpenSCQ30 `a3949.rs` sends the same |
| `0x0183` | touch tone | as gaming mode |
| `0x0481` | touch actions per side: single, double and long press | the block as `A3948AnalysisService.e1` reads it, the command in the `Cmm2CmdData` table; OpenSCQ30 `a3949.rs` sends the same. PairFree notes that it did not compare the command services of every button layout |

The preset tables that PairFree gives the A3969 (`a3949`) and the A3948 (`type_2`) have the same 22 presets byte for byte
(`data/soundcore/eq_presets.json`, `67877f4`); they differ in the own curve, which the A3948 has and the A3949 does not. So the
R50i VI is offered every preset (but Rock) and no curve of its own, and the A20i a curve of its own too (OpenSCQ30 `a3948.rs`,
`common_settings_type_2`; preset `fefe` with the DRC curve, as on the other models). Gaming mode is in the A3969's entry alone.

Stays closed: an equalizer curve of one's own on the P20i row and the R50i VI, the Rock preset (its bytes are disputed), noise control as a touch action (they have
none), resetting the touch controls (`0x0482`, never sent), and everything else.

### Four models without a recording of the vendor's app

The three models above have a recording of the vendor's app changing a setting of a real device. The Liberty 4, the Life Q30 and the Space One Pro
do not, and the one of the Liberty 4 Pro lacks the answers. They were the first to take a setting without it, the noise control mode, `0x0681`. The section above has what was added since, and
these points still hold for it:

1. two sources that did not take it from each other have the id and every byte of the body for this model;
2. a real state shows the byte that changes, and the state is read again after the write, so a write that does nothing is `Not confirmed`;
3. the write can be undone from the app and on the device, and changes nothing but the mode;
4. the rest of the block goes back only with values that both sources send (`ModeFields::carried`): any other is refused before anything is sent.

| | Liberty 4 (A3953) | Life Q30 / Q30 (A3028) |
| :--- | :--- | :--- |
| Body | mode, level and option, transparency option, automation, wind noise, sensitivity | mode, kind of place, transparency kind, level |
| Source 1, OpenSCQ30 `b9d2bab` | [`a3953/structures.rs:14-46`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3953/structures.rs#L14-L46): `A3953CmdService.G1` of the vendor's app 6.4.0 | [`common/structures/sound_modes.rs:51-98`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/common/structures/sound_modes.rs#L51-L98), and `a3028.rs:25` |
| Source 2, PairFree `0ebba78` | [`PROTOCOL_RESEARCH_2026_11_13.md:97-122`](https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/docs/soundcore/PROTOCOL_RESEARCH_2026_11_13.md#L97-L122): `A3953CmdService.q1` of the app 3.3.0, run on its own | [`emulator_vectors.json:285-324`](https://github.com/Omega-Destroyer/PairFree/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/data/soundcore/emulator_vectors.json#L285-L324): what the unchanged app 2.9.9 sent over Bluetooth |
| Real states | three of one device, firmware 03.23, with the mode changed in the vendor's app: only byte 121 differs (`a3953.rs:287`) | three, firmware 04.33, 05.19 and 05.24 |
| Carried | level 1 to 6, transparency option 0 to 2, the rest as reported | kind 0 to 3, transparency 0 or 1, level 0 to 10 or 255 |

- **How independent they are.** For the Life Q30: PairFree's layout of the state says that it is OpenSCQ30's, but the frames are not. They were taken
  from the vendor's app itself (`VIRTUAL_TESTING.md`). The headphones there were simulated, so the frames show what the app sends and not what
  the headphones do. For the Liberty 4: two readers of the vendor's app, in two releases of it. Neither cites the other. They share the
  vendor as their origin, so an error in the app itself would be in both; the three states of a real device stand apart from it and agree on the mode.
- **A second real state of the Liberty 4,** firmware 04.23 ([issue 231](https://github.com/Oppzippy/OpenSCQ30/issues/231), read 2026-12-21): 158 bytes, 18 at byte 103,
  and `02 11 00 00 01 01` at 121, which this app would carry back.
- **The Life Q30 has taken this write.** An owner's Q30 with firmware 05.24 got `01 01 00 00`, sent by another project's program and not by the vendor's app, and
  answered `06 01` with the same four bytes: the mode changed and the three next to it stayed (`captures/a3028_05.24.txt`). That project says that off, noise cancelling and
  ambient sound were each set and read back ([`PROTOCOL.md`](https://github.com/ncr/omarchy-headphones/blob/a342576091b6c62deb84c007ad58bae988bbf7c5/PROTOCOL.md#L1916-L1990)); the frame is shown for ambient sound only.
- **What nobody has shown:** a real Liberty 4 taking it. OpenSCQ30 says so of its touch controls only
  (`a3953.rs:33-38`). A look at OpenSCQ30's issues and pull requests on 2026-12-21 found no report of one refusing it either.
- **Wind noise on the Liberty 4** goes back as the setting alone, 0 or 1, as both sources have it, and not as reported.
- **A transparency kind of 2 on the Life Q30** is allowed by the vendor's app and becomes 0 in OpenSCQ30. They differ, so such a block is not sent.
- **Open since** (above): wind noise on the Liberty 4. The kind of place (0 to 2; the vendor's app hides 3 on this model) and the presets of the Life Q30 are open too.
  The recording of 05.24 changes nothing here: its owner did not try the kind of place or the
  equalizer. A write of six bytes there did put `1f ff` in the kind of place and the transparency kind, so the headphones store what they are sent without checking it.
  That is one more reason to carry back known values only.

**The Space One Pro and the Space 2** (looked at again on 2026-12-25; the Space 2 is open since, with another source: above):

| | Space One Pro (A3062) | Space 2 (D1402) |
| :--- | :--- | :--- |
| Body | mode, manual and adaptive level, transparency kind, type, wind noise, transparency level | mode, level and `f`, four bytes that nobody names |
| Source 1, OpenSCQ30 `b9d2bab` | [`a3062/structures.rs:42-53`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/a3062/structures.rs#L42-L53) | [`d1402/structures.rs:36-70`](https://github.com/Oppzippy/OpenSCQ30/blob/b9d2bab0ce94dfd4cfe24ecded80b8c50150f817/lib/src/devices/soundcore/d1402/structures.rs#L36-L70): values "captured from hardware, before any probing", and what the headphones do with the level outside noise cancelling |
| Source 2 | [SoundcoreNext `c1bf3e6`, `01-sound-mode-core.md:32-66`](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/windows-sound-modes/issues/01-sound-mode-core.md#L32-L66) (GPL-3.0): a real one, firmware 04.39. Each mode was sent as `[mode, 51, 01, 01, 00, 05]`, answered with an empty `06 81`, and read again at byte 69 | [PairFree `629c134`, `devices.json:7176`](https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/data/soundcore/devices.json#L7176) (GPL-3.0): the vendor's app 5.0.35, "not from OpenSCQ30 and not tried on the headphones": the write is the Space One Pro's |
| Carried | both levels as OpenSCQ30 has them, kind 1, type and wind noise 0 or 1, transparency level 1 to 5 | only what real ones reported: level 1 to 5 with `f`, then `ff 00 00 01` |

- **How independent they are.** The author of SoundcoreNext knew OpenSCQ30, so the shape of the body may be from there. The place, the three values and the answer were
  measured on their own headphones, and the five other bytes stayed. The mode is a single byte that real states show, and it is read again after the write.
- **The Space 2** needed a record of a change on a real one: neither source of this table has it, and omarchy-headphones does.
- **Of noise control only the mode** is changed on the Space One Pro. The empty answer proves nothing, so the state decides.

**The Liberty 4 Pro (A3954)** (2026-12-25; until then it was recognised only):

- **State:** 165 bytes, from SoundcoreNext `c1bf3e6` (GPL-3.0) [`a3954-state.json`](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/core/data/a3954-state.json),
  a capture of a real one with firmware 04.29, and [`01-core-a3954.md:45-91`](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/01-core-a3954.md#L45-L91)
  for what each byte is. PairFree `629c134` [`PROTOCOL.md:709-711`](https://github.com/Omega-Destroyer/PairFree/blob/629c1344a354dc25a29b02ee1e3cf8718f97fafa/docs/soundcore/PROTOCOL.md#L709-L711)
  found the layout "field by field" in the vendor's app 5.0.35. OpenSCQ30 has the same offsets. It holds **two** serial numbers, 16 to 31 and 38 to 43 (the case), and both are masked.
- **Battery:** a percentage for the earbuds, steps of ten for the case, where 0 is one step and `ff` is not available.
- **Noise control:** `06 81` with five bytes: mode, place on a scale of 1 to 11, pressure update, wind noise, `ff`. The vendor's app sent all eleven places in the capture: 1 to 5 with
  transparency, 6 with normal, 7 to 11 with noise cancelling. The owner [set 1, 6 and 11 and read each back](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L36-L45),
  so these three are what this app sends with a new mode. PairFree has the five bytes from the app, and another owner's pair for the direction of the scale.
  **OpenSCQ30 has four bytes and the scale the other way round. It is wrong here and not followed.**
- **Airplane mode:** the real one reported place 13 ([`README.md:39`](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/README.md#L39)). No mode is shown then and nothing is sent.
- **350 ms between two commands:** they drop one that comes sooner than 250 ms after the last ([`04-live-acceptance.md:73-81`](https://github.com/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/.scratch/a3954-settings/issues/04-live-acceptance.md#L73-L81)).
- **Not settled:** which end of each side is the strongest. The capture has no answers of the earbuds to the writes.

### An absent equalizer channel

Earbuds with one equalizer curve report the second channel as `ff`. The set command (`0x0387`) also carries a compressed copy of each channel, and there the absent one is filled
from the present one, as BudsLink does and as the vendor's app does in the recording (`liberty_4_nc_08.61.txt`). With no channel at all the change is refused.
This matters: [PairFree issue 474](https://github.com/Omega-Destroyer/PairFree/issues/474) (read 2026-12-21) reports a loud grating noise on a Liberty 4 NC with firmware 08.61 after
its sound curves were switched, and PairFree sends `ff` in the compressed copy of the absent channel. That this is the cause is our reading, not the report's.
`eq/tests.rs` (`the_compressed_copy_of_an_absent_channel_is_that_of_the_present_one`) holds it.

### What is missing for the others

For every change in "Stays closed" above: a recording of the vendor's app making it, or a second source that lists the model with it and gives the same bytes.

### Eight models that may never be recognised

This app recognises a Soundcore device by its vendor UUID. For eight rows that UUID is only the scheme (prefix and code): no
source shows it. PairFree read in the vendor's app that it opens the standard serial port for them, not a vendor service
(`docs/soundcore/PROTOCOL.md:22-42`, `46e760b`), and for four of them OpenSCQ30's simulator files have the serial port too
(`tools/soundcore-device-faker/devices/`, b9d2bab).

| Model | Standard serial port, says | In this app |
| :--- | :--- | :--- |
| Liberty 2 Pro (A3909) | PairFree, OpenSCQ30 | state read |
| Liberty 2 Pro+ (A3930) | PairFree, OpenSCQ30 | state read |
| Life Dot 2 NC (A3931) | PairFree, OpenSCQ30 | state read, noise control |
| Life A2 NC (A3935) | PairFree | state read, noise control |
| Liberty Air 2 Pro (A3951) | PairFree, OpenSCQ30 | state read, noise control |
| Life Q35 (A3027) | PairFree | state read, noise control |
| Life Tune (A3029) | PairFree, and a user's report that reached them there (`reports/A3029_03.50.txt`, `0ebba78`) | state read, noise control |
| Life Tune Pro (A3030) | PairFree | state read, noise control |

If such a model does not list the vendor UUID, it is never recognised, but for the Life Tune ("Models tried by their name"): it is listed as a
device this app does not know, no link is opened and nothing is sent. So these eight must not be called
supported until someone with one of them shows its list of services. The serial port UUID alone is not used, as devices of
every brand have it and it does not name the model.

### Services that do not end in the model's code

The Life Q30 was the ninth of those models until 2026-12-22. An owner's Q30, firmware 05.24, lists `…d6832e7b302a` next to the serial port
([`soundcore-life-q30-bluetoothctl.txt`](https://github.com/ncr/omarchy-headphones/blob/a342576091b6c62deb84c007ad58bae988bbf7c5/docs/captures/soundcore-life-q30-bluetoothctl.txt)), while its serial
number starts with `3028`. So the row has two services (`OTHER_SERVICES` in `models.rs`): `302a`, which was seen, and `3028`, the scheme. The link is opened on the one the
device lists, on every system, and the serial number is checked against `3028` as before. Which other firmware or hardware lists it is not known; one that lists neither is still
tried by its name (below).

The P25i and the R50i, both of the A3949, list services of their own, `394A` and `394B`: the maker's app opens them (`A3949P25ProductModel` and `A3949R50ProductModel`,
`getSppUUID`, as PairFree's reading names them; `docs/soundcore/PROTOCOL.md:33-41`, `67877f4`). That is one official reading, so both are matched.

PairFree names two more variants with a service of their own (`data/soundcore/devices.json:2098-2101`, `0ebba78`): `392B` (of the A3926) and `393C` (the A3935W). No
official reading names their class, no second source and no list of services of a real one shows them, so they are not matched. Such a
device is not recognised, and nothing is sent to it.

**The R50i VI's service is not known.** No source names the one the maker's app opens for the A3969. The scheme says `…d6832e7b3969`, which is not taken
as proof: a device is not recognised by it alone. The R50i VI is tried by its name (below).

### Models tried by their name

The Life Tune, of the table above, and the Life Q30 are tried on the standard serial port without the vendor UUID, when the Bluetooth name is exactly
the one a source shows and the device lists the serial port. So are the R50i and the R50i VI:

| Model | Name | Source |
| :--- | :--- | :--- |
| Life Q30 / Q30 | `Soundcore Life Q30` | OpenSCQ30 `tools/soundcore-device-faker/devices/a3028.toml:1-3`, b9d2bab; PairFree `docs/soundcore/VIRTUAL_TESTING.md:14`, `0ebba78` |
| Life Tune | `Soundcore Tune` | a user's report, PairFree `data/soundcore/reports/A3029_03.50.txt`, `0ebba78` |
| P20i / P25i / R50i | `Soundcore R50i`, `soundcore R50i` | the maker's product name; a device that lists no vendor service |
| R50i VI | `soundcore R50i VI` | an owner's pair; also tried on a vendor service it lists that no model is known by, and on the serial port where that does not open |

- The name recognises nothing. The app sends one state request (`0x0101`), and the device is that model only when the serial number
  in its state starts with the model's code. Until then its link is still being set up and it is "not identified yet", with nothing
  of the model, no battery and no setting, in the app and in `dcx`.
- With another code, or no answer in the reply wait, it ends as not recognised. Nothing more is sent on that connection.
- Every other brand goes first: a device with the service of another brand or another Soundcore model is never tried. A Life Q30 or
  Life Tune with Fast Pair is not tried either. A vendor service is only ever opened on a device with one of these exact names.
- **The R50i names** (`Soundcore R50i`, `soundcore R50i`, `soundcore R50i VI`):
  - are asked for their state before Fast Pair is used. When no state names the model, the device is read over Fast Pair as before.
  - open a Soundcore service that no model is known by, if they list one. When it does not open, says nothing or closes, the
    serial port is tried. Each is tried once on a connection.
  - without the serial port in their list of services, are tried only when they list exactly one Soundcore service and no model is
    known by it. That one is tried, and the serial port is not.
  - A state of another length is not read. When its serial number names the model, the model is shown with the reason; otherwise the
    reason alone. Nothing is changed. A recording keeps such a state for these names up to the 88 bytes of the published
    layout, with every run of eight or more capitals and digits masked but for the model code (the earbuds of this layout report no
    hearing test, age or gender); any bytes after those are zeroed, as a new firmware may hold something personal there.
- **`soundcore R50i VI` and a shared service.** For this name a service of the P20i, P25i, R50i or A20i does not decide the model,
  as the maker's app builds these models with the same classes. The state's serial number picks the row: `3948` (as the owner's pair
  has) or `3969` the R50i VI, `3949` the P20i row. Any other leaves the device unread.
- A Life Q30 that lists a vendor service is recognised by that and does not need its name: the one that was seen is called `soundcore  Q30`, which is not tried.
- The Liberty 2 Pro is not tried: its state does not name it, so the answer could not be checked. The other six are not tried by name.

### State layouts without a published capture

PairFree's reading of Soundcore 2.9.9 and 5.0.35 confirms the state layouts of the Life Note 3S, Life Note 3, Liberty 2 Pro+, Liberty Air 2 Pro, Life Dot 2S, Life Dot 2 NC, Life A2 NC, Life Q35, Life Tune Pro and Life 2 Neo. They are read when recognised, with no claim that a device has been tested. The Life Note 3's equalizer write stays closed: a real Life P3 accepted the corresponding command without changing its sound. C30i and Vortex remain recognised only.

For the Life Tune, Life Q35, Life Tune Pro, Liberty Air 2 Pro, Life Dot 2 NC and Life A2 NC the app also permits noise-control changes. PairFree's [reading of Soundcore's A3951DeviceManager](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/soundcore/PROTOCOL.md#L395-L421) names the app, model-specific controls and `06 81` bytes. These writes have not been tried on these models; a change is shown as applied only after the device reports it back. Touch-control writes remain closed. The Life Q35 and Life Tune Pro support the three ANC scenes; the three earbuds also expose transparency kinds, and the Liberty Air 2 Pro exposes the custom ANC level.

The Liberty Air 2 Pro is read only at its 84- and 86-byte state lengths; its 88-byte variant uses a different battery scale and remains unread. Some of the earbuds' state layouts contain no model serial number. The app does not identify them by name or by a generic serial port alone; the names that are tried are under "Models tried by their name". Models in the table above may not be recognised if they do not advertise a matching vendor UUID. Unknown state lengths and values are refused rather than guessed.

**Shared codes.** The P20i, P25i and R50i have one code (A3949), and so have the P30i and R50i NC (A3959), and the Life
Q30 and Q30 (A3028). The UUID
cannot tell them apart, so the row and the app name them all.

## Off

| What | Why |
| :--- | :--- |
| Everything on the Liberty 5 Pro (A3956) | BudsLink gives it the Liberty 4 NC's 159-byte state. BudsLink's own [pull request 153](https://github.com/maniacx/BudsLink/pull/153) (tested on firmware 03.52), PairFree, DeskHub and soundcore-easychat-pause all have a tagged state of another length, and other sound mode bytes |
| Changing touch lock (`0x0486`) | The id is in BudsLink, OpenSCQ30 and PairFree (which follows OpenSCQ30), not in the vendor's table; Gadgetbridge uses `0x0483`. The captured earbuds answer `0x0486`, but no capture shows the setting change. BudsLink's independence of OpenSCQ30 is not shown for it |
| Setting the Rock preset (17), except on the Q20i | The last two bands are +4 and +5 dB in BudsLink, OpenSCQ30 and Gadgetbridge, and +3 and +3 dB in the vendor's app 3.3.0. The name is shown. The other 21 presets agree |
| The low battery prompt of the Liberty 4 NC, except on firmware 03.81 to 03.99 and 04.81 or newer | The vendor's app has it only there |
| The low battery prompt of the P30i / R50i NC, except on firmware 01.65, of the Liberty 4 Pro except on 04.29, and of the R60i NC except on 03.89 | It was changed there on a real one, and no source says which other firmware has it |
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

- **The model code in the state.** The serial number in a state starts with the model code (PairFree
  `docs/soundcore/PROTOCOL.md:118`, `46e760b`, for the Space A40; the packets in OpenSCQ30's tests, `b9d2bab`, for that model and
  ten others). A state that starts it with another code is not read, and nothing is written, as two models can have states of one
  length (the P40i and the Liberty 3 Pro, 153 bytes). This holds for every model with a recorded state that BudsLink does not have, but for the Liberty 2 Pro.
  - **R60i NC:** its serial number starts with `1202`, as the P31i's, and not with the digits of its code: two owners' states have it so.
  - **Q20i:** the code itself is not seen. Its one report has the 16 characters masked, so only their place is known (after the firmware, as
    OpenSCQ30's order has it). If its serial number starts otherwise, every reading says that the device reports another model number.
  - **Life Tune:** the same: its one report has the 16 characters masked.
  - **Liberty 2 Pro:** its state has no serial number, so there is nothing to check. It is only shown.
  - **Liberty 4 NC:** it is not checked. That is released behaviour, and it would need a change of its own.
  - A recording keeps the four digits of the code and masks the rest of the serial number: without them it could not be read again.
- The vendor UUIDs of the models added on 2026-12-18 follow from the scheme. Only the Space A40's, the AeroClip's and the
  Q20i's (PairFree's reports) and the C50i's (PN-SC-1) were seen written out by a source of a real device or the vendor's
  app. OpenSCQ30's simulator files (`tools/soundcore-device-faker/devices/`) have the same ones for many of the others,
  but for the P30i / R50i NC they have `…d6832e7b395b`, which is not recognised (see "P30i / R50i NC vendor UUID"), and the standard serial port for the Q20i, whose report names the vendor UUID, and for
  four of the eight models above and the Life Q30, of which a real one lists `…302a`. A wrong one means that the device is not recognised.
- What full is on the Liberty 4: a state with a battery that is not full would show it.
- A recording of any model under "Recognised, sent nothing" turns its row into a layout.
- Whether the earbuds answer a second `01 01` on one link, which confirms a write. In the log every one
  follows a new connection. If they do not, writes show `Not confirmed` (`docs/devices.md`, step 1).
- An earbud that is not connected, on the Liberty 4 NC. Its state starts with the same two link bytes as its siblings'
  (OpenSCQ30 `a3947/packets/state_update.rs:89`, `b9d2bab`), and the two states users sent have values that fit (`01 01` with firmware
  08.61, `00 01` with 04.88). No recording has one earbud alone, so what else changes in that state is not seen.
- Older firmware may send a shorter state (PairFree infers it from the vendor's app; no recording). Every
  reading would then say the layout is not supported, and nothing would be written.

## Searched again 2027-01-01

PairFree `67877f4`, OpenSCQ30 `b9d2bab`, Gadgetbridge `a96c488`, SonyHeadphonesClient `04fedec`, GalaxyBudsClient `b5906c4`, and web searches. gadgetbridge.org was not reachable. No maker's app was downloaded. Nothing here was tried on hardware.

- **A30i, Life Note C and Life Q20+ (added 2027-01-02).** The Soundcore app 5.0.35 builds each with the classes of another model (PairFree `67877f47`, `docs/soundcore/PROTOCOL.md` L640-L645 and `data/soundcore/devices.json` `A3958`, `A3943`, `A3045`, **official**): the A30i as the P30i, the Life Note C as the Life P2 Mini, the Life Q20+ as the Life Q30. Each is found by its name alone (no source names its service), also where it lists a Soundcore service that no row knows, and is a model only once its state names it by serial number; it is read as that model. The Life Q20+ takes a state of 67 or 60 bytes, not the 70 seen on a Life Q30. The A30i's sixth noise byte goes back as 1 or 0, as the app writes it (L721-L722): an `ff` there does not stop a change. No real one was recorded, and nobody is known to have tried a change.
  **Opened (the coordinator, 2027-01-02: a published reading of the app that gives the setting, its bytes and values for the model is enough):** the noise control of the A30i (`06 81`, the seven bytes of the P30i family, read from `A3958AnalysisService.y3` and `A3958CmdService.M0`, L721-L722; state byte 64) and the mode of the Life Q20+ (`06 81` of the A3951 manager, which the app builds it with, L403-L415; state byte 35; the app has no scenes or transparency kinds for it).
  **Still closed, and what is missing:** the Life Note C's settings (its sister, the Life P2 Mini, is read only here); the A30i's equalizer, touch controls, surround sound, automatic power off and other switches, and the Life Q20+'s equalizer and automatic power off: the reading gives those bytes for the sister model and says that the classes are shared, but no reading of them for the model itself, and no state of a real one to hold the layout against.
- **P40i immersive experience (`12 81`), built 2027-01-02.** 0 off, 1 game mode, 2 movie mode (`CmmBtCmdService.Z`,
  `HomeImmersiveItemBinder.r`, PairFree `67877f47`, `docs/soundcore/PROTOCOL.md` L1051, **official**; OpenSCQ30 `b9d2bab`
  sends the same command). Read back from state byte 141, the byte after the auto power off bytes: the status in its high four
  bits, the last mode in its low four (the recorded P40i has `02`). A status the app does not have is not written over. Nobody is
  known to have tried it. It is the P40i's one change here: its noise control stays as above.
  Whether game or movie mode also changes other settings (equalizer, gaming mode, noise control, dual connection): no source
  read says so (PairFree `67877f47` writes the one byte and notes nothing else, OpenSCQ30 `b9d2bab` changes nothing but this
  value), so the page says nothing of it.
- **Sources allow, not built:** V20i lights (`0E 82` to `0E 87`).
- **Models not in this list that the reading has:** others than the three above, not looked at one by one. Their service UUIDs for recognition were not checked.
- **Life Note 3, P3 and Liberty 2 Pro:** the reading does name app classes for touch controls (`A3933DeviceManager`, `A3909DeviceManager`), but the action numbers are still only OpenSCQ30's.
