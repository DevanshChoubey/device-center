# Nothing and CMF command id audit

Every command the Nothing and CMF port sends, checked against a second source, like
`docs/galaxy-id-audit.md` and `docs/sony-id-audit.md`. Written 2026-12-05, extended
2026-12-21. The lists are in
`crates/dc-protocol/src/nothing/guard/lists.rs` (`SENT_IDS`, `OFF_ON_MODEL`, `OFF_PRESETS`,
`READS_BY_MODEL`, `WRITES_BY_MODEL`, `WRITES_OFF`, `ONE_BYTE`, `NEVER_SENT`); that file is the authority and `nothing/guard/tests.rs` checks it.

**Result.** 28 command ids are sent, all with a second source. No id is off everywhere.
18 feature and model pairs are off, because the bytes or the presence of the feature are disputed for
that model. Four writes go only to the models where our bytes are checked, one is off on one model, three readings only to
the models where a reply was seen, and some equalizer presets are off where their number is disputed. 17 ids and two ranges of 256 are never sent. No
device of ours has answered any of this: the owner has no Nothing hardware.

A Nothing command is one 16-bit id. The bytes after it, and whether a model has the feature at all,
differ by model. So the guard works in two steps: the id lists (`frame::encode`), then the per-model
lists (`Request::frame`, which the session uses for every frame). Anything not listed is refused.

## Sources

BudsLink is the first source: `nothingBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`.
The others were read on 2026-12-05 and again on 2026-12-21 (`derived-doc`). Only names and values
were taken, no code.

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
| bestK1ngArthur/swift-nothing-ear | `24f3891` | GPL-3.0 | **No**: it credits ear-web, and carries the model list of the vendor app 3.10.6. Used for model names only |
| Dospacite/NothingLinux | `a23369a` | GPL-3.0-or-later | Says it follows traffic seen on an Ear, B171. Used for the find command only |

Looked for on 2026-12-21 and not reachable: earctl (its repositories are gone) and the current
Gadgetbridge on Codeberg.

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
| `0xC044` | `CUSTOM_EQ_GET` | Custom EQ (3 bands) C044 | [marc-alexis-com/nothing-toolbox L117](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L117) |
| `0xC018` | `GESTURES_GET` | C018 | [marc-alexis-com/nothing-toolbox L147](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L147) |
| `0xC028` | `DUAL_CONNECTION_DEVICES_GET` | C028 <packet> paired devices | [marc-alexis-com/nothing-toolbox L102](https://github.com/marc-alexis-com/nothing-toolbox/blob/eaa27f1872b46c3b0fae73d0ec5f3d0f8a339180/docs/PROTOCOL.md#L102) |
| `0xF041` | `CUSTOM_EQ_SET` | Custom EQ 0xF041 | [arslanovngc/nada L51](https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L51) |
| `0xF003` | `GESTURES_SET` | Set gestures 0xF003 | [arslanovngc/nada L55](https://github.com/arslanovngc/nada/blob/415eb848461126d9576febfbf8bd11ddcdc83b44/VERIFIED.md#L55) |

Three of these (`0xC050`, `0xC04F`, `0xF052`) rest on the vendor app's own table in the cited row.
Devices were also seen answering them: a B172 (`0xC050`, `0xC04F`; arslanovngc/nada `VERIFIED.md`)
and a B170 (`0xF052`; nothing-toolbox). Two (`0xC001`, `0xF001`) are the connection handshake;
something-x lists `0xF001` with no payload, as we send it.

## The bytes after the id

The table above is about the id. The payload was compared separately.

| Id | We send | Other sources | Decision |
| :--- | :--- | :--- | :--- |
| `0xC01E` | nothing | Gadgetbridge (`Ear1Support.java` L378): nothing. nothing-toolbox, arslanovngc/nada, the vendor app: `03` | Kept: a read, and one independent source sends the same |
| `0xF010` | `preset 00` | noctalia-plugins (a real B155, L168), nothing-ear-linux (B171): the same. nothing-toolbox (a real B170), the vendor app: one byte | Two bytes on B155 and B171, one on B170 (`ONE_BYTE`); read elsewhere |
| `0xF040` | `01` or `02`, then `00` | noctalia-plugins (a real B155, L242), nothing-ear-linux (B171): the same. nothing-toolbox (a real B170), Gadgetbridge, the vendor app: one byte. ncr/omarchy-headphones `docs/captures` (`a342576`): one byte set and read back on a real B173, B175 and B179. lucaciuc/NothingX `PROTOCOL.md` L106-108 (`95fddec`): the same on a B184. An owner of a B175 reports that two bytes work too (noctalia-plugins L377); the capture wins | Two bytes on B155, B162, B168, B171, B181, B185 and B193; one elsewhere (`ONE_BYTE`), as the app itself sent it |
| `0xF00F` | `01 mode 00` | the same everywhere | Sent; a mode the model's table does not have is refused |
| `0xF01D` | `preset 00` | arslanovngc/nada (captured), Gadgetbridge: the same | Sent |
| `0xF051` | `on`, twice the level | nothing-toolbox, Gadgetbridge: the same. Ear (3), B173: the maker's list has bass boost for it (PairFree `67877f4`, `data/nothing/devices.json` L1021); the app's class sends twice the level (openbuds `80cc97a`, `PROTOCOL.md` L143), and a real one read back `01 06` for level 3 (oneydef `ac52783`, `LINEUP.md` L36), against PairFree, which has the level itself (`PROTOCOL.md` L183) | Sent, except where listed below |
| `0xF004` | `01 01 on` | nothing-toolbox, Gadgetbridge: the same | Sent, except where listed below |
| `0xF01A`, `0xF011` | `on` | nothing-toolbox, noctalia-plugins: the same | Sent, except where listed below |
| `0xF052` | `on 00`; `on` alone on B184 and B187 | see "Opened on 2026-12-25" | Sent on B173, B179, B184, B187 and B190 |
| `0xC028` | `00`, the number of the packet | nothing-toolbox, arslanovngc/nada (B172, live): the same | Sent on B170 and B172 only |
| `0xF041` | 53 bytes, see "Custom equalizer" | see there | Written on the models of "Custom equalizer" only |
| `0xF003` | count, then four bytes for each press, see "Gestures" | see there | Written on the models named there |

All other reads have an empty payload.

## Custom equalizer

`0xC044` answers with, and `0xF041` takes: `03`, the overall gain, then for each band its type, gain,
frequency and Q, then nine zero bytes. Numbers are little-endian 32-bit floats. The write has the
bands in the order mid (type 1), treble (2), bass (0). The overall gain is minus the highest boost,
and `00 00 00 80` when nothing is boosted. Gains are whole decibels from -6 to 6; bass is 140 Hz with
Q 0.8, mid 980 Hz, treble Q 1. A reply of zeros means that no curve was saved. Writing a curve does
not select the custom preset. A reply that is not whole decibels is an invalid value, not rounded.

| Model | Mid Q, treble | Evidence | Decision |
| :--- | :--- | :--- | :--- |
| B172 | 0.66, 3500 Hz | arslanovngc/nada `command.rs` L383-413: eight captured writes of the vendor app. ear-web says 0.7 and 6900 Hz; the capture wins | Read and written |
| B155 | 0.7, 3400 Hz | noctalia-plugins L420-429: written to a real one and read back; ear-web has the same | Read and written |
| B170 | disputed | nothing-toolbox (L117) read 6900 Hz and wrote curves; the vendor config says 3500 | Read only |
| B175 | 0.66, 3500 Hz | see "Opened on 2026-12-25" | Read and written |
| B184 | 0.66, 3500 Hz | two real ones return them (NothingX `95fddec`, buds-tray `da48332`) | Read only: both programs send 44 bytes where the vendor app's own form has 53, and they disagree on the overall gain |
| B185 | 0.7, 6900 Hz | see "Opened on 2026-12-25" | Read and written |
| B173, B183 | 0.7, 3400 Hz | the maker's list; its app has no equalizer screen of their own for them. A real B173 took a curve and gave it back | Read and written |
| B187 | 0.7, 6900 Hz | the same | Read and written |
| B186, B192, B198 | 0.7, 3500 Hz | the same | Read and written |
| B171 | disputed | nothing-ear-linux: 0.66 and 3500 Hz on a real one; ear-web: 0.7 and 3400 | Off, see "The Nothing Ear" |
| others | ear-web only | no reply from a real device | Off |

## Advanced equalizer: closed

Looked at on 2027-01-01 (`C04C`/`F04F` the switch, `C04D`/`F050` eight parametric bands). The maker's data marks the models (`advancedEq` in
radiance-project/ear-web `res/js/ear_config_file.json`), and three readings of the app agree on the layout (PairFree `67877f47`
`docs/nothing/PROTOCOL.md` section 6.1; ear-web `res/js/bluetooth_socket.js`; H1B0B0/nothing-x-web `src/device/bands.ts`). They **disagree on the total
gain** that goes with a curve: ear-web and nothing-x-web send minus the highest boost, PairFree, reading `EQAlgorithm`, minus one more than the whole
dB of the curve's highest point as the filters add up. No recording has a curve with a raised band. Readings of one app that disagree are closed (H2), and
a wrong total gain could make the curve louder than the app makes it. **What would open it:** one recording of Nothing X raising a band in the advanced
equalizer.

**"Try it" does not carry it (looked at 2027-01-01, coordinator's question).** Sending the quieter of the two total gains keeps a trial from being louder than the app makes it, but `docs/try-it.md` does not fit:

- A trial sends one value and asks "did it work". No ear tells which total gain is right, so a yes would open a gain nobody checked.
- An equalizer trial takes only one of the device's own presets, none that boosts bass or treble ("never louder than before"). A curve of eight parametric bands is no preset.
- The old state is the switch, the whole curve and its gain, put back with two commands; the trial of earbuds holds one value.

It stays closed; the recording named above is still what would open it.

## Gestures

`0xC018` answers with, and `0xF003` takes: a count, then `device, context, gesture, action` for each
press.

| Byte | Values |
| :--- | :--- |
| device | 02 left, 03 right, 04 the dial on the case, 06 headphone |
| context | 01 normal, 09 in a call; on a headphone the control: 01 wheel, 0A button |
| gesture | 01 single, 02 double, 03 triple, 07 hold, 09 double and hold, 0A rotate |
| action | 01 none, 02 play/pause, 08 back, 09 forward, 0A noise control cycle, 0B assistant, 11 low latency, 12 and 13 volume up and down, 14 noise cancelling/off, 15 transparency/off, 16 noise cancelling/transparency, 17 volume, 19 mute microphone, 1A hang up, 1B spatial audio, 1D mute microphone (headphone), 1F news, 20 channel hop, 21 Essential Space, 22 next equalizer preset |

| Model | Evidence | Decision |
| :--- | :--- | :--- |
| B172 | arslanovngc/nada `gesture.rs` L128-190 and L220-269: 37 captured changes through every menu, the table read live. Only the changed press is written, and press and hold for both earbuds at once | Read and written |
| B170 | nothing-toolbox L145-162 and `src/decode.rs` L437-447: every action offered was written and read back, always with the whole table of three. BudsLink sends one entry; we send the tested form | Read and written |
| B155 | noctalia-plugins L217-222 read the table of a real one: the right earbud is 03. The maker's list and app have 03 too. ear2ctl (`f90f450`) and BudsLink have it otherwise | Read and written, one press at a time |
| B171 | nothing-ear-linux read it; the write is disputed by nobody but not confirmed | Off, see "The Nothing Ear" |
| B162, B173, B175, B179, B184, B185, B187 | see "Opened on 2026-12-25" | Read and written, one press at a time |
| B174, B193 | since 2026-12-24, `guard/lists.rs` | Read and written |
| B157, B163, B168, B181, B183, B186, B189, B192, B198 | the maker's list, see "One official source" | Read and written, one press at a time |
| B190 | ezvk/nadamas `4b3b3d9`: a real one keeps the change, reads it back and goes on doing the old thing | Off |
| B164 | the maker's list: its button would be called a wheel here | Off, needs a word of its own |

`gesture::accepted` holds the actions of each press, per model; any other is refused. The actions 1F,
20 and 21 drive a Nothing phone: they are shown when set and never offered.

## Paired devices

`0xC028` answers with `packets, index, count` and for each device `flags, address (6), length, name`;
bit 7 of the length marks a name cut short. Confirmed on a B170 (nothing-toolbox L102) and a B172
(arslanovngc/nada `command.rs` L418-431, `VERIFIED.md` L66). The high half of the flags is the device
that asks. The low half is "connected" on a B170; on a B172 it was also set for a phone that was off,
so there we do not say whether another device is connected. The addresses are not kept, and the
recorder masks the whole reply. Connecting (`0xF01B`) and unpairing (`0xF066`) stay never sent.

## The Nothing Ear (B171)

The recorded connection our tests replay is a Nothing Ear's, request by request, and it holds none of
the three requests above. They stay off on it until there is a new recording. The evidence is good
enough for the gestures; the curve needs its frequencies settled first.

## Find my earbuds

Not sent. `0xF002` stays on the never-sent list.

| Source | Payload |
| :--- | :--- |
| chukfinley/nada (vendor app 3.6.1) | `side on`, or `on` alone on some models |
| ear-web | `02 on`, `03 on`; `06 on` on headphones; `on` on the Ear (1) |
| Dospacite/NothingLinux (B171) | `02 on`, `03 on` |
| nothing-ear-linux (B171, marked unconfirmed) | the same; 01 for both |

No capture and no confirmed run on any model, and one source disagrees. It plays a loud tone, so it
needs one of those first, then the confirmation the OPPO family's find feature has, and a check that
the earbuds are not worn (`0xC00A`). A Nothing Ear is the best candidate.

## Newer models

| Model | Id | What we do |
| :--- | :--- | :--- |
| Ear (3), Ear (a), Headphone (1), Headphone (a), Ear (3a), CMF Buds 2, 2 Plus, 2a, CMF Headphone Pro | see the lists | Supported from BudsLink's tables, within the limits on this page |
| CMF Clip Pro | `B189` | Since 2026-12-25, from the maker's list alone: presets Rock to Classical, low latency, multipoint, gestures. No real one is on record |
| Nothing Headphone (1) Pro | `B192` | The same: noise control, presets, own curve, in-ear detection, low latency, multipoint, gestures |
| Nothing Ear (note) | `B191` | No public source for its connection: it may use another app and need a sign-in |
| Unnamed ids | `B182`, `B195`, `B197`, `B201`, `B220` | In one list only, as variants of models above. Recognised by name, not by id |
| CMF speakers | `E494`, `E495` | Not earbuds |

## Off on some models

The id is fine; the model is the problem. These are neither read nor written. `dcx status` and
`dcx set` give the reason.

| Model | Id | Feature | What the sources say |
| :--- | :--- | :--- | :--- |
| Ear (Stick) | `B157` | noise control | BudsLink: off 01, noise cancelling 04. ear-web: off 05, noise cancelling 01 |
| Nothing Ear | `B171` | personalised noise cancelling | BudsLink lists it. The vendor config does not, and a real one does not answer C020 (SebastienDuruz/nothing-ear-linux) |
| Nothing Ear (3) | `B173` | personalised noise cancelling | BudsLink lists it. The vendor config does not |
| CMF Buds Neo | `B193` | the Dirac and custom presets | 06: BudsLink has it as custom, a real pair said it while the maker's app showed Immersion Boost (kbmod/earlink). 00: BudsLink alone |
| CMF Headphone Pro | `B175` | enhanced bass | BudsLink lists five levels. The vendor config has no bass enhancement for it |
| Nothing Headphone (a) | `B186` | enhanced bass | BudsLink: twice the level (02, 04, 06). ear-web: 00, 05, 0A |
| Nothing Headphone (a) | `B198` | enhanced bass | As B186: the vendor config gives both bass type 3 |
| CMF Headphone Pro | `B175` | in-ear detection | BudsLink lists it. The vendor config says the model has none |
| Neckband Pro | `B164` | spatial audio | BudsLink: one byte. ear-web: two |
| CMF Buds Pro 2 | `B172` | spatial audio | BudsLink: one byte. ear-web, FizzyGS/cmf-buds-control (`b0e6ff2`) and the vendor app: two. The real one that ignores two bytes is the other id, B187 |
| CMF Buds Neo | `B193` | spatial audio | BudsLink: one byte, and a real pair answers with one. kbmod/earlink: two |
| CMF Clip Pro | `B189` | spatial audio | On the maker's list; two readings of its app differ on one byte or two |
| CMF Clip Pro | `B189` | enhanced bass, the Dirac and custom presets | Another scale (type 3), as on the Neo; the Neo of the same app version differs on the presets |
| Nothing Headphone (1) Pro | `B192` | spatial audio | Three choices (off, on, with head tracking); our switch has two |

### Opened on 2026-12-25

"Real" is an owner who changed it on that model and saw it reported back; "app" is a reading of the maker's own app; "program" is
another program's code for that model that nobody says was tried. Two readings of the same app count as one source. "PairFree" is Omega-Destroyer/PairFree `629c134` (GPL-3.0), which publishes the vendor app's own frames
(`data/nothing/emulator_vectors.json`) and its list of what each model has (`devices.json`). Lines and commits are at the entries of `guard/lists.rs` and
`gesture.rs`. Nothing was tried by us.

| Setting | Models | Source A | Source B |
| :--- | :--- | :--- | :--- |
| Presets Voice (`01`) and More bass (`03`) | 12 ids on `0xC01F` | BudsLink (program) | the vendor app's own frames, `emulator_vectors.json` L36-58 (app). something-x has the order of the app's screen |
| Choosing a preset, `preset 00` | B162, B181 | BudsLink | Louis15c/eartray `194c938` (real B162), Shaykhy/NothingBar `3dada21` (real B181) |
| the same | B157, B163, B164, B173, B174, B183, B186, B198 | BudsLink (program) | PairFree, frames and lists (app). **Nobody is known to have tried these** |
| Dirac (`00`) | B168, B179, B187 | BudsLink | PairFree; read back on a B179 (usamabinshahid97/cmf-companion `817e027`), answered by a B187 (Abberate/nothing-x-app-macos `693163a`). Not tried on a B168 |
| Low latency | B162, B181 (two bytes), B190 (one) | BudsLink; for B190 PairFree | eartray, NothingBar, ezvk/nadamas `4b3b3d9` (real) |
| Noise control | B168 | YTArmen/cmf-buds-linux `1e4dc03` (real) | PairFree and ear-web (app): `01`, `05`, `07`. The weaker strengths `02`, `03` of the real pair have one source: a person can try them (`docs/try-it.md`) |
| Spatial audio, `on 00` | B173, B190 | PairFree; lucaciuc/NothingX `95fddec` L93-98 (app) | DaanHessen/earctl `e31159c` (real B173), nadamas `README.md` L93 (real B190) |
| the same: **a correction** | B179 | the app, and cmf-companion | it got one byte until now, which no real one was seen to take |
| Own curve | B175 | vishnu-v-a/CMF-Headphones-Companion `79f88d9` (six recorded writes of the app) | Garlics07/Nothing-Headphones `afe76a4` (real) |
| the same | B185 | FRSRD/BudsControl `85150a0` (real) | PairFree: the vendor's list, and the curve a real pair returned |
| Gestures, one press at a time | B162, B173, B175, B179, B184, B185, B187 | PairFree's list for each model (app) | eartray, oneydef/EarA-linux issue 29, Kaizeur-io/simple-nothing-macos `617d3ff`, cmf-companion, NothingX, abhinavbahadursingh/cmfBuds2 `9772e36`, VesselWave/nothing-x `f16f157` (real, read back) |

**Noise control of the CMF Buds (B168)** uses `01`, approved on 2026-12-25: a real pair (YTArmen/cmf-buds-linux) and the maker's own mask agree on `01`, and
BudsLink's `04` is the one that is out.

#### One official source

Later on 2026-12-25 the owner decided that one official source is enough (`docs/engineering-rules.md`, H2). Here it is the list Nothing X 3.10.5 carries, `ear_white_list.json`:
Omega-Destroyer/PairFree publishes it (`data/nothing/devices.json`), and lucaciuc/NothingX read the same file. The commands are the app's too, named by class or recorded as it sent
them. `guard/rests_on.rs` has a row for each model and command with the line, and a test compares the rows with the list. **Nobody is known to have tried them on the model**, unless said.

| Setting | Models | Kind | Command |
| :--- | :--- | :--- | :--- |
| Low latency, one byte | B157, B163, B164, B172, B183, B186, B187, B189, B192, B198 | official | `F040 01` or `02`, recorded from the app |
| In-ear detection | B179, B181, B192 | official | `F004 01 01 on`, recorded. The device's own list of features decides whether it is shown |
| Multipoint | B174, B189, B192 | official | `F01A on`; only where the list has no restart. A real B174 answers the reading |
| Own curve | B173, B183, B186, B187, B192, B198 | official | `F041`; only models the app has no other equalizer screen for |
| Gestures | B155, B157, B163, B168, B181, B183, B186, B189, B192, B198 | official | `F003`, one press. Real ones took it on the B155 (left earbud) and B168 |
| Presets | B189 (`F01D`, 1 to 5), B192 (`F010`) | official | recorded from the app for `F010` |
| Noise control | B192 | official | `F00F 01 mode 00`, recorded |
| Enhanced bass, twice the level | B173 | seen on a real one | oneydef/EarA-linux issue 29 (`F051 01 06`, read back) |
| Spatial audio, one byte | B187 | two separate | ezvk/nadamas (a real one ignores two bytes), BudsLink |

**Still closed and why:** the own curve of B162, B164, B168, B170,
B171, B174 and B179 (the list and the product's own screen differ), of B190 (its presets are closed, so it could not be heard) and of B184 (the length differs); bass of B186, B189, B193, B195 and B198 (scales differ); bass and in-ear detection of the B175 and personal
noise cancelling of B171 and B173 (not there, or no answer: closed for good); noise control of the B157 (only its newest firmware has it, and the sources differ); multipoint of the
B190 (BudsLink says it restarts, the list does not); spatial audio of B164, B172, B189 and B193 (one byte or two); spatial audio of B170, B175, B186, B192 and B198 (more choices than a switch);
gestures of the B190 (kept and not acted on) and the presets of the B190 (their order is disputed on a real one).

**Opened on 2026-12-24** (sources, commits and lines: `guard/lists.rs`, `models.rs`, `gesture.rs` and [unblock.md](research/unblock.md)). CMF Buds
Neo (B193): noise control with six modes, equalizer 1 to 5, low latency, two devices, gestures. CMF Buds (B168): low
latency. CMF Buds 2a (B185): bass and low latency. Ear (open) (B174): low latency and gestures. Nothing was
tried by us.

The CMF Buds 2a (B185) was here for noise control until 2026-12-21. BudsLink has 04 for noise
cancelling; on real ones the buds' own gesture reports 01 and 04 does not cancel noise
(`abhinavbahadursingh/cmfBuds2` `CLAUDE.md` L91-92, `9772e36`, firmware 1.0.1.60), and
`goesbyabhi/cmf_buds_control` (`a0b81ea`), Gadgetbridge, ear-web and the vendor mask have 01 too. We
send 01, 05 (off) and 07 (transparency).

Two of these are known to be real mistakes in BudsLink, not just disagreements: an owner of a CMF
Headphone Pro reported that the equalizer and bass commands BudsLink lists do nothing on it
(noctalia-plugins, "Hardware feedback", B175). The same owner reports that the presets work through
`0xC050` and `0xF01D` (L377-384, L408), as ear-web has them, so the equalizer follows that and not
BudsLink's table.

Spatial audio on the CMF Buds 2 and 2 Plus:

- **B184 (CMF Buds 2 Plus):** both forms work on a real one. One byte: chukfinley/nada (`4e7b1a7`, `docs/PROTOCOL.md` L103-109) measured that a bass
  write is ignored while spatial audio is on, and takes effect after `F052 [00]`; its app sends one byte for on too, and its README says that it was
  verified end to end on this model. Two bytes: lucaciuc/NothingX (`95fddec`, `PROTOCOL.md` L92-99), `00 00` and `01 00`. It stays on, with one byte.
- **B179 (CMF Buds 2):** two bytes since 2026-12-25, see above.
- While spatial audio is on, a B184 accepts a bass write and ignores it (nada, above). That shows as not confirmed too.

 A preset that is off is not shown as the current one either: `dcx` gives its number.

## Never sent

Names and values: LikelyLucid/nothing-headphone-cli `commands.py` L123-284, commit `e72aa20`.

| Id | Vendor name | What it does |
| :--- | :--- | :--- |
| `0xF002` | `SET_FIND_DEVICE` | rings the buds |
| `0xF008` | `SET_HIGH_VOLUME_GAIN_LEVEL` | raises the volume limit |
| `0xF00A` | `SET_UTC_TIME` | sets the device clock (owner ruling 3) |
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

Every other id, including the serial number (`0xC006`), is on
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

## Pauses between requests

Some models drop a request that arrives right after another, or still report the old value just after
a change, so a change that worked ended as "not confirmed". Read 2026-12-21; each client was run on
real devices.

| Where | Pause | Evidence |
| :--- | :--- | :--- |
| After each of the first two requests of a link, every model (the model is not known yet) | 150 ms | `faustyu1/nothinx` `BudsConnection.swift` L64-66 (`fd7b9c3`, B172, firmware 1.0.1.74); `romangobb/nothing-buds-windows` (`c75ef96`, B172) and `yaay/open-headphones-connect` `nothing_link.rs` L14 (`d0694a8`, Buds Pro 2) wait the same |
| Between a change and its read-back, CMF Buds Pro 2 (B172, B187) | 300 ms | `Daaarlis/MuggleBuds` `CmfBudsHeadset.cs` L27-28 (`54a8b5e`); nothinx `BudsController.swift` L105-108: a read right after a change can return the old mode |
| The same, CMF Headphone Pro (B175) | 500 ms | `SoftARV/cmfctl` `cli.py` (`4476a04`: requests back to back are ignored); `Garlics07/Nothing-Headphones` `session.py` L180-201 (`afe76a4`: reads back until the value settles) |
| The same, other models | none | No source shows the problem. On a Headphone (1) (B170) a read right after a change returns the new value (ear-web issue 172) |

A push in the pause that shows the new value confirms the change, and nothing is read. On the models
with a pause, a read-back that still shows the old value is followed by one more `GET`. **That is a
read, not a write:** the `SET` is sent once and never again, one change is in flight at a time, and
all of it ends within the same 5 s.

## Known and not changed

- **Bass on the CMF Buds Neo (B193) is read and not written** (`WRITES_OFF`). BudsLink and kbmod/earlink have twice the level; a real
  pair answered `00 05` (PairFree `B193_1.0.1.69_0.24.2.txt`), which is no level times two. So on or off is shown, not the level.
  Missing: a phone's Bluetooth log of the maker's app at each of its levels.
- **Bass on the CMF Buds 2a (B185) can be changed since 2026-12-24**, as twice the level: two owners' programs write it
  (`abhinavbahadursingh/cmfBuds2`, `9772e36`, which read level 3 back as `06`; `FRSRD/BudsControl`, `85150a0`), and a real pair
  answered `01 0A`. Two others still differ: `goesbyabhi/cmf_buds_control` has `00`, `05`, `0A` and names no read-back;
  `howsillyistoosilly/nothingBluetooth` has the level itself, which `0A` on a scale to 5 rules out. A change is read back.
- **CMF Buds (B168):** `YTArmen/cmf-buds-linux` (`1e4dc03`, a real one) also uses `02` and `03` for weaker noise cancelling; the maker's
  list has one strength. Only `01`, `05` and `07` are offered.
- **No other row shows a value whose meaning is disputed on that model** (checked 2026-12-21): the noise
  control of B157 is not read at all, and a disputed preset number is shown as a number,
  not a name. Bass levels elsewhere are twice the level in every source run on those models (the vendor config gives the other scheme to
  B186, B189, B195, B197 and B198 only). On the B168 `YTArmen/cmf-buds-linux` reads the equalizer through
  another command (`0xC01F`) with other names, marked not verified; we read `0xC050`, where BudsLink and
  something-x agree on `01` to `06`.
- ear-web's issue list was read in full (181 issues) on 2026-12-21. Issue 54 says that low latency goes
  back to off at every connection on the Buds Pro 2: the buds do that, and we show what they report.
  None of the others has bytes that change a row here.

## The timed power off of the CMF Headphone Pro (`C011`, `F00B`)

Opened by the owner on 2027-01-02 (relayed by the coordinator). PairFree `67877f47`, a reading of Nothing X 3.4.15's Dart code
(**official**): `docs/nothing/PROTOCOL.md` L313-L314 and `NothingSession.kt` L211, L606-L611. `C011` answers `[mode, minutes, low
byte first]`, mode 0 shut down or 1 standby; `F00B` takes the same. Half an hour to four hours (30, 60, 120, 180, 240); the source
has no "never", so none is offered. The mode read is sent back unchanged. Read right before a change, the value from before the
first one is kept on this computer and offered as "Put back" (`dcx`: `power-off-timer-put-back`), and a change counts only when it
is read back. Another number or mode is not shown as a value and not written over. **Nobody is known to have tried it**; the app and
`dcx` say so.

**Readings disagree for the two Headphone (a)** (`B186`, `B198`): their rows of the maker's list, as PairFree copies it
(`data/nothing/devices.json`), have `power_off_time`, and the reading of the app says that only the CMF Headphone Pro's has
`powerOffTime`. They stay closed.

Whether the time also runs while music plays is not in the reading of the app. PairFree's own screen calls it "Power off when idle",
"after this long without use" (`android/app/src/main/res/values/strings.xml` L1432-L1433, `67877f47`), with nothing that shows
where that comes from, so the page says that we do not know.
