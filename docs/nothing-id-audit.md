# Nothing and CMF command id audit

Every command the Nothing and CMF port sends, checked against a second source, like
`docs/galaxy-id-audit.md` and `docs/sony-id-audit.md`. Written 2026-12-05. The lists are in
`crates/dc-protocol/src/nothing/guard/lists.rs` (`SENT_IDS`, `OFF_ON_MODEL`, `OFF_PRESETS`,
`NEVER_SENT`); that file is the authority and `nothing/guard/tests.rs` checks it.

**Result.** 23 command ids are sent, all with a second source. No id is off everywhere.
20 feature and model pairs are off, because the bytes or the presence of the feature are disputed for
that model. Two writes go only to the two models where our bytes are checked, and some equalizer
presets are off where their number is disputed. 17 ids and two ranges of 256 are never sent. No
device of ours has answered any of this: the owner has no Nothing hardware.

A Nothing command is one 16-bit id. The bytes after it, and whether a model has the feature at all,
differ by model. So the guard works in two steps: the id lists (`frame::encode`), then the per-model
lists (`Request::frame`, which the session uses for every frame). Anything not listed is refused.

## Sources

BudsLink is the first source: `nothingBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.
All the others were read on 2026-12-05 (`derived-doc`). Only names and values were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| marc-alexis-com/nothing-toolbox `docs/PROTOCOL.md` | `eaa27f1` | MIT | Yes: confirmed on a Headphone (1), B170 |
| arslanovngc/nada `VERIFIED.md` | `415eb84` | MIT | Yes: a capture of the vendor app with a CMF Buds Pro 2, B172 |
| aneesh-pradhan/buddy `tests/test_protocol.cpp` | `9a6aec9` | MIT | Yes: captured B172 frames |
| LikelyLucid/nothing-headphone-cli `commands.py` | `e72aa20` | MIT | Yes: names and values taken from the vendor app (Nothing X 3.6.0) |
| SoaOaoS/something-x `nothing_app/protocol.py` | `b9fa63e` | MIT | Yes: from the vendor app |
| chukfinley/nada `docs/PROTOCOL.md` | `4e7b1a7` | MIT | Yes: from the vendor app 3.6.1, checked on a B184 |
| Gadgetbridge (Codeberg) `devices/nothing`, `Ear1Support.java` | `e550703` | AGPL-3.0 | Appears so |
| SebastienDuruz/nothing-ear-linux `docs/PROTOCOL.md` | `613c0c4` | MIT | Reads checked on an Ear, B171 |
| Zyrecx/noctalia-plugins `nothing-ear/PROTOCOL.md` | `3018710` | MIT | Partly: written from ear-web and earctl, then rows confirmed on an Ear (2), B155. Only confirmed rows are used |
| ear-web | `108c854` | AGPL-3.0 | **No.** BudsLink credits it. Used only to find contradictions, never as agreement. It also carries a copy of the vendor app's model config ("vendor config" below) |

earctl, ear-native, OtoControl and two smaller clients follow ear-web or BudsLink and were not used.

## Sent: the sources agree on the id

| Id | BudsLink name | Second source names it | Where |
| :--- | :--- | :--- | :--- |
| `0xC001` | `PROTOCOL_GET` | _CMD_PROTO_VERSION | [SoaOaoS/something-x L38](https://github.com/SoaOaoS/something-x/blob/b9fa63eba739f56064bce7e4ab664279795ae17f/nothing_app/protocol.py#L38) |
| `0xF001` | `PROTOCOL_SET` | _CMD_SET_ACTIVATED | [SoaOaoS/something-x L47](https://github.com/SoaOaoS/something-x/blob/b9fa63eba739f56064bce7e4ab664279795ae17f/nothing_app/protocol.py#L47) |
| `0xC01C` | `DEVICE_MODEL_GET` | C01C model | [marc-alexis-com/nothing-toolbox L97](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L97) |
| `0xC007` | `BATTERY_GET` | C007 | [marc-alexis-com/nothing-toolbox L85](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L85) |
| `0xC042` | `FIRMWARE_GET` | C042 firmware | [marc-alexis-com/nothing-toolbox L98](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L98) |
| `0xC01E` | `ANC_GET` | C01E | [marc-alexis-com/nothing-toolbox L73](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L73) |
| `0xC020` | `PERSONALIZED_ANC_GET` | Personalized ANC 0xC020 | [Zyrecx/noctalia-plugins L108](https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L108) |
| `0xC01F` | `EQ_GET` | EQ preset C01F | [marc-alexis-com/nothing-toolbox L115](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L115) |
| `0xC050` | `LISTENING_MODE_GET` | QUERY_DIRAC_OPTEO_EQ | [LikelyLucid/nothing-headphone-cli L88](https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L88) |
| `0xC04E` | `ENHANCED_BASS_GET` | Bass boost C04E | [marc-alexis-com/nothing-toolbox L119](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L119) |
| `0xC041` | `LATENCY_GET` | Low latency C041 | [marc-alexis-com/nothing-toolbox L121](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L121) |
| `0xC00E` | `IN_EAR_GET` | Extra features C00E | [marc-alexis-com/nothing-toolbox L123](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L123) |
| `0xC04F` | `SPATIAL_AUDIO_GET` | QUERY_SPATIAL_AUDIO | [LikelyLucid/nothing-headphone-cli L87](https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L87) |
| `0xC027` | `DUAL_CONNECTION_GET` | Multipoint C027 | [marc-alexis-com/nothing-toolbox L122](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L122) |
| `0xF00F` | `ANC_SET` | F00F | [marc-alexis-com/nothing-toolbox L74](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L74) |
| `0xF011` | `PERSONALIZED_ANC_SET` | Personalized ANC 0xF011 | [Zyrecx/noctalia-plugins L108](https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L108) |
| `0xF010` | `EQ_SET` | EQ preset 0xF010 | [Zyrecx/noctalia-plugins L103](https://github.com/Zyrecx/noctalia-plugins/blob/3018710d9118389eae96754216f5030395ea8744/nothing-ear/PROTOCOL.md#L103) |
| `0xF01D` | `LISTENING_MODE_SET` | Set EQ preset 0xF01D | [arslanovngc/nada L48](https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L48) |
| `0xF051` | `ENHANCED_BASS_SET` | Bass boost F051 | [marc-alexis-com/nothing-toolbox L119](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L119) |
| `0xF040` | `LATENCY_SET` | Low latency F040 | [marc-alexis-com/nothing-toolbox L121](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L121) |
| `0xF004` | `IN_EAR_SET` | Extra features F004 | [marc-alexis-com/nothing-toolbox L123](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L123) |
| `0xF052` | `SPATIAL_AUDIO_SET` | SET_SPATIAL_AUDIO | [LikelyLucid/nothing-headphone-cli L166](https://github.com/LikelyLucid/nothing-headphone-cli/blob/e72aa20ddf476fb48a46984a0a52b2d113ab002d/src/nothing_cli/commands.py#L166) |
| `0xF01A` | `DUAL_CONNECTION_SET` | Multipoint F01A | [marc-alexis-com/nothing-toolbox L122](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L122) |

Three of these (`0xC050`, `0xC04F`, `0xF052`) rest on the vendor app's own table in the cited row.
Devices were also seen answering them: a B172 (`0xC050`, `0xC04F`; arslanovngc/nada `VERIFIED.md`)
and a B170 (`0xF052`; nothing-toolbox). Two (`0xC001`, `0xF001`) are the connection handshake;
something-x lists `0xF001` with no payload, as we send it.

## The bytes after the id

The table above is about the id. The payload was compared separately.

| Id | We send | Other sources | Decision |
| :--- | :--- | :--- | :--- |
| `0xC01E` | nothing | Gadgetbridge (`Ear1Support.java` L378): nothing. nothing-toolbox, arslanovngc/nada, the vendor app: `03` | Kept: a read, and one independent source sends the same |
| `0xF010` | `preset 00` | noctalia-plugins (a real B155, L168), nothing-ear-linux (B171): the same. nothing-toolbox (a real B170), the vendor app: one byte | Written on B155 and B171 only; read elsewhere |
| `0xF040` | `01` or `02`, then `00` | noctalia-plugins (a real B155, L242), nothing-ear-linux (B171): the same. nothing-toolbox (a real B170), Gadgetbridge, the vendor app: one byte | Written on B155 and B171 only; read elsewhere |
| `0xF00F` | `01 mode 00` | the same everywhere | Sent |
| `0xF01D` | `preset 00` | arslanovngc/nada (captured), Gadgetbridge: the same | Sent |
| `0xF051` | `on`, twice the level | nothing-toolbox, Gadgetbridge: the same | Sent, except where listed below |
| `0xF004` | `01 01 on` | nothing-toolbox, Gadgetbridge: the same | Sent, except where listed below |
| `0xF01A`, `0xF011` | `on` | nothing-toolbox, noctalia-plugins: the same | Sent, except where listed below |
| `0xF052` | `on` | Gadgetbridge: the same. ear-web: two bytes | Sent on B179 and B184 only |

All other reads have an empty payload.

## Off on some models

The id is fine; the model is the problem. These are neither read nor written. `dcx status` and
`dcx set` give the reason.

| Model | Id | Feature | What the sources say |
| :--- | :--- | :--- | :--- |
| Ear (Stick) | `B157` | noise control | BudsLink: off 01, noise cancelling 04. ear-web: off 05, noise cancelling 01 |
| CMF Buds | `B168` | noise control | BudsLink: noise cancelling 04. ear-web and the vendor mask (49): 01 |
| CMF Buds 2a | `B185` | noise control | BudsLink: noise cancelling 04. Gadgetbridge, ear-web and the vendor mask (49): 01 |
| CMF Buds Neo | `B193` | noise control | No second source for this model; its BudsLink table has the 04 disputed on B168 and B185 |
| Nothing Ear | `B171` | personalised noise cancelling | BudsLink lists it. The vendor config does not, and a real one does not answer C020 (SebastienDuruz/nothing-ear-linux) |
| Nothing Ear (3) | `B173` | personalised noise cancelling | BudsLink lists it. The vendor config does not |
| CMF Headphone Pro | `B175` | equalizer | BudsLink: C01F and F010. ear-web: C050 and F01D |
| CMF Buds Neo | `B193` | equalizer | No second source for this model |
| CMF Headphone Pro | `B175` | enhanced bass | BudsLink lists five levels. The vendor config has no bass enhancement for it |
| Nothing Headphone (a) | `B186` | enhanced bass | BudsLink: twice the level (02, 04, 06). ear-web: 00, 05, 0A |
| Nothing Headphone (a) | `B198` | enhanced bass | As B186: the vendor config gives both bass type 3 |
| CMF Buds Neo | `B193` | enhanced bass | No second source for this model; models next to it use bass type 3 |
| CMF Headphone Pro | `B175` | in-ear detection | BudsLink lists it. The vendor config says the model has none |
| Neckband Pro | `B164` | spatial audio | BudsLink: one byte. ear-web: two |
| CMF Buds Pro 2 | `B172` | spatial audio | BudsLink: one byte. ear-web: two; Gadgetbridge has none for it |
| Nothing Ear (3) | `B173` | spatial audio | BudsLink: one byte. ear-web: two |
| CMF Buds Pro 2 | `B187` | spatial audio | BudsLink: one byte. ear-web: two |
| Nothing Ear (3a) | `B190` | spatial audio | BudsLink: one byte. ear-web: two |
| CMF Buds Neo | `B193` | spatial audio | No second source for this model |
| CMF Buds Neo | `B193` | multipoint | No second source says whether changing it restarts this model |
| CMF Buds 2, CMF Buds Pro 2 | `B179`, `B187` | the Dirac preset | BudsLink and ear-web: 00. Gadgetbridge: 07. A capture settles 00 for B172 only |
| CMF Buds | `B168` | the Dirac preset | BudsLink: 00 is Dirac. something-x: 00 is Balanced |
| All models on `0xC01F` except B155, B170 and B175 | 12 ids | the Voice and More bass presets | BudsLink: 01 voice, 03 more bass. something-x (and nothing-ear-linux for B171): the other way round. Real devices settle BudsLink's order for B155 and B170 only |

Two of these are known to be real mistakes in BudsLink, not just disagreements: an owner of a CMF
Headphone Pro reported that the equalizer and bass commands BudsLink lists do nothing on it
(noctalia-plugins, "Hardware feedback", B175).

Spatial audio stays on for the CMF Buds 2 and 2 Plus, where Gadgetbridge sends the same single byte
as BudsLink; ear-web sends two there too. chukfinley/nada reports the one-byte form working on a
B184. A preset that is off is not shown as the current one either: `dcx` gives its number.

## Never sent

Names and values: LikelyLucid/nothing-headphone-cli `commands.py` L123-284, commit `e72aa20`.

| Id | Vendor name | What it does |
| :--- | :--- | :--- |
| `0xF002` | `SET_FIND_DEVICE` | rings the buds |
| `0xF008` | `SET_HIGH_VOLUME_GAIN_LEVEL` | raises the volume limit |
| `0xF00A` | `SET_UTC_TIME` | sets the device clock (owner ruling 3) |
| `0xF00B` | `SET_AUTO_POWER_OFF_TIME` | powers the device off after a time |
| `0xF00E` | `SET_NOISE_REDUCTION_CONFIGURATION` | noise cancelling tuning |
| `0xF012` | `SET_CALIBRATION` | calibration |
| `0xF013` | `SET_CALIBRATION_FORCE` | calibration |
| `0xF014` | `SET_LEAK_DETECT` | ear tip test tone |
| `0xF01B` | `SET_CONNECT_DEVICE` | connects or disconnects a paired device |
| `0xF01C` | `SET_HIGH_QUALITY_AUDIO` | changes the codec and restarts the device |
| `0xF03D` | `SET_RESTORE_FACTORY_SETTING` | factory reset |
| `0xF044` | `SET_OTA_FIND_NEW_VERSION` | firmware update |
| `0xF045` | `SET_OTA_DOWNLOADED_NEW_VERSION` | firmware update |
| `0xF046` | `SET_OTA_STOP_ERROR` | firmware update |
| `0xF066` | `SET_DUAL_DEVICE_DELETE_ITEMS` | unpairs a paired device |
| `0xF068` | `SET_LONG_POWER_MODE` | restarts the device |
| `0xF06F` | `SET_DCCALIB_TRIGGER` | calibration |
| `0xF800` to `0xF8FF` | `FIRMWARE_*` | firmware update |
| `0xFC00` to `0xFCFF` | `DEBUG_*`, `RECORDING_*`, `ALERT_TONE_*` | test modes, logs, recordings and file transfer |

Every other id, including the serial number (`0xC006`) and the paired-device list (`0xC028`), is on
no list and is refused too.

## Found on the way: replies BudsLink misreads

Each was fixed here with a failing test first (`nothing/frame/tests.rs`, `nothing/message/tests.rs`).
The last two were added on 2026-12-21, with tests written from the captures.

- The CMF Buds Pro 2 sends a CRC over the payload alone. We dropped every such reply.
- The noise mode is the reply group of type 1. BudsLink reads a fixed byte, which is the last level
  on a device that sends that group first.
- In-ear detection is the pair with id 1, not the first pair.
- The ear (1) (B181) sets the CRC bit on its replies and sends no CRC. We dropped every reply, so
  nothing could be read. Two clients run on an ear (1) say so: `Shaykhy/NothingBar` (`3dada21`,
  capture, firmware 0.6700.1.88) and `iamsaqibs/EarPanel` (`5577f55`).
- The Headphone (a) (B186) pushes a noise mode changed on the headset as `0x6003`, not `0xE003`. We
  ignored it and kept showing the old mode. `bestK1ngArthur/swift-nothing-ear` (`24f3891`, three
  captured frames).

## Known and not changed

- We send a SET and its read-back GET with no gap, and the first three requests of a link too. The
  CMF Buds Pro 2 (B172) drops requests that arrive back to back, and a GET right after a SET can
  still return the old value: `faustyu1/nothinx` (`fd7b9c3`, waits 150 ms) and `Daaarlis/MuggleBuds`
  (waits 300 ms), both run on real buds. A change that worked can then end as "not confirmed".
  Pacing the requests changes the write ordering rule in `session/nothing/write.rs`, so it needs a
  decision first.
- The CMF Buds 2a (B185) bass level is `level x 2` in one client and one of `00`, `05`, `0a` in
  another (`goesbyabhi/cmf_buds_control`), each checked on real buds. A reply of `05` is shown as an
  invalid value here. Missing: a capture of the vendor app at its middle level.
