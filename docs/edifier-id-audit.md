# Edifier frame audit

Every frame the Edifier port sends or reads, checked against a second source. Written 2026-12-05. The lists are in
`crates/dc-protocol/src/edifier/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests check it.

**Update of 2026-12-21.** Headphones and earbuds whose Bluetooth name is one of the models in
`crates/dc-protocol/src/edifier/catalog.rs` are read and changed as that model: see "Named models" below. Everything
before that section is about a device whose model is not known, an X5 Pro among them.

**Result.** Four commands are sent: the firmware version, the device state, the noise control query and the noise
control change. Each is in an observed X5 Pro log, with the X5 Pro's answers. The batteries (left, right, case) and
the firmware version are read, and noise control in group `17` (noise cancelling, ambient, off) is read and changed
in `dcx`. The link is a GATT link on a second, LE address of the earbuds, a new kind of link for this app. The model
is not known, so the device is listed as "Edifier headphones or earbuds". The owner has no Edifier device, and
nothing here has been tried on a real device by us.

## Sources

BudsLink says its Edifier numbers were recovered from Edifier's app. As with Sennheiser, only numbers and layouts
are taken from it, as facts, and the code is written fresh. Every command we send is also in frames of a real
device.

| Source | Commit | Licence | What it gives |
| :--- | :--- | :--- | :--- |
| BudsLink, `edifierBuds/` | `c7d169b` | GPL-3.0-or-later | The frame layout, the commands, the device state and noise control layouts, the GATT characteristics, the manufacturer id. Its numbers come from Edifier's app (its own note) |
| An X5 Pro log, `runtime.log` of BudsLink pull request 76 | 2026-08-17 | (a log, facts) | **Observed**: firmware 1.0.1, Linux, BudsLink over GATT. Every request we send, the answers at connect and three noise control changes with the reports that follow. Committed as `crates/dc-api/tests/fixtures/edifier_x5_pro_observed.txt` (F2, CC, C6 and C1 frames only; the now playing frames carry song titles and are left out) |
| silverpoetry/HyperEars, `docs/edifier-bes-protocol.md` | `361d279` | GPL-3.0 | Frames of a real W860NB PRO and 花再 Evo Pro: the V2 layout with the `A5` XOR, the device state, noise control in groups `10` and `1B` (whose modes differ from the X5 Pro's), the requests |
| marcwgls/earbuds-tray-windows, `docs/PROTOCOLS_EDIFIER.md` | `858eefc` | GPL-3.0 | Frames of a real NeoBuds Pro 3 over RFCOMM: the device state, byte 4 being the case's presence (not charging), the earbuds pushing the device state on their own, and the commands that must never be sent (L95-L106) |
| wh201906/mEDIFIER | `10056b5` | MIT | The serial service UUID (`Qt/comms/commrfcomm.h:22`) and the GATT characteristics (`Qt/comms/commble.cpp:180-190`) |
| TIANLI0/EncoDeck, `EdifierProfiles.Tws.cs` | `5749513` | GPL-3.0 | Its X5 Pro profile says the X5 Pro has no serial (SPP) control link (`hasSpp: false`); a vendor database, so a hint only |

All were read on 2026-12-05. No code was copied from any of them.

## Link

The X5 Pro log is a GATT log: BudsLink writes frames to characteristic `48090002-1a48-11e9-ab14-d663bd873d93`
(without response) and reads them from notifications of `48090001-1a48-11e9-ab14-d663bd873d93` (BudsLink
`edifierBudsConfig.js:60-62`, mEDIFIER `commble.cpp`). EncoDeck's profile also says the X5 Pro has no serial control
link. So the port opens the GATT link and not RFCOMM, although the NeoBuds Pro 3 answers the same frames over RFCOMM
(marcwgls): that route has evidence only on other models.

The characteristics are not on the classic (audio) device. The earbuds advertise a second, LE address whose
manufacturer data (company `0x07E0`) starts with the six bytes of the classic address (BudsLink
`edifierBudsDevice.js`). `dc-transport` (`LinkProfile::Gatt`, Linux) opens the link only when BlueZ says the classic
device is connected. It takes a known LE peer whose manufacturer data names the classic address and that is in range
(BlueZ has its signal strength or is connected to it), or else, when the open may discover, runs LE discovery for up
to 30 s for one that is in range too: BlueZ first lists the addresses it remembers, and one it no longer hears blocked
the X5 Pro's connect in pull request 76. It never picks a peer by name or by the tail of an address. It connects (15 s limit), finds the two
characteristics, subscribes to notifications and, when the link closes, disconnects the LE peer it connected.
Windows and macOS have no transport yet.

The family is recognised by Edifier's serial service `edf00000-edfe-dfed-fedf-edfedfedfedf` on the classic device
(BudsLink `edifierBudsDevice.js:19-22`, mEDIFIER, HyperEars). BudsLink keys off that record alone, and the X5 Pro
log (`runtime.log` line 5) shows it making the X5 Pro an Edifier device, so the X5 Pro lists the record. That does
not contradict EncoDeck: the record is there, but the control link is served over GATT, not on it. Families matched
earlier (Galaxy, Bose, AirPods, Nothing, Pixel, Soundcore, OPPO, Cambridge, Xiaomi) still win; the service decides
before the Sony table and Fast Pair. Edifier headphones that list the same service are listed as "Edifier headphones
or earbuds" too, and their link opens only if they have the same LE peer.

LE discovery can disturb the audio, so it runs at most once per connection of the classic device (owner ruling on
pull request 156). The manager's first open after the device connects may discover; later opens (after a failed
connect or a dropped link) use only an LE address BlueZ already hears, or else, once per link, the address the last
open used, with the same 15 s limit. The second was added on 2026-12-22: BlueZ forgets the signal strength of every
address when discovery stops (bluez `fc302ab` `src/adapter.c` `discovery_cleanup`; BudsLink `socketByGatt.js` at
`c7d169b` notes the same and discovers again), so a later open practically never heard its address. When no LE address claims the device, or it
lacks the characteristics, the transport answers `ServiceNotFound`: the device is shown connected, every reading is
`Unsupported` ("no Edifier control channel found; reconnect the device to try again"), and nothing is opened again
until the classic device disconnects and connects. Known limitation: a device that lists both this service and Fast
Pair (an RFCOMM-only Edifier model, such as the NeoBuds Pro 3 may be) is still taken for Edifier and does not get
its Fast Pair readings; handing it to the Fast Pair module would change its kind after listing, which is not a
contained change.

## Frames

Version 2 frames: `AA EC` (from us) or `BB EC` / `CC EC` (from the device), the command, the payload length (two
bytes, big endian), the payload with every byte XOR-ed with `A5`, and the low byte of the sum of every byte before
it as sent. The X5 Pro log, HyperEars and marcwgls all show this layout. Version 1 frames and plain payloads exist
on other models (marcwgls, BudsLink); a device whose model is not known is spoken to in neither, and the port does not
read the advertisement byte BudsLink uses to choose between them.

**A plain payload from an unknown model is an error.** Questions have no payload, so a model that does not XOR
understands them and answers plain: the Atom Max (edifier-atom-max `investigacao-edifier-atom-max.md` L54, same GATT
characteristics) and the Fit900NB (edifier-fit900nb `docs/fit900nb-protocol.md` L23, L280). Un-XORed, a version `1.0.1`
would read "164.165.164". The first payload byte of `C6`, `F2`, `CC` and `C1` is always small (a version number, a
type `03` or `04`, a group `10` to `20`), and the XOR sets its top bit on the wire. An answer whose first byte lacks
that bit is shown as `InvalidValue` ("payload encoding") for what it was about. Noise control then has no reported
value, so a change is refused.

| Command | Sent | Read | Layout (payload after the XOR) | Sources |
| :--- | :--- | :--- | :--- | :--- |
| `C6` version | yes, empty | yes | One number per byte, shown joined with dots ("1.0.1"); 1 to 8 bytes | BudsLink `edifierBudsConfig.js:75`; X5 Pro log; HyperEars L194 |
| `F2` device state | yes, empty | yes | `04`, two bytes, the one battery of headphones, two bytes (edifier-fit900nb L197, NeoBuds-Connect `MECHANICS.md` L63). Otherwise exactly 6 bytes: `03`, left, right, case, case presence, `11`. A level of 0 is `NotReported`, above 100 `InvalidValue`; another length is `InvalidValue` for every part | BudsLink `edifierBudsConfig.js:80`; X5 Pro log; HyperEars L193; marcwgls (NeoBuds Pro 3) |
| `CC` noise control | yes, empty | yes | `[group, mode]` or `[group, mode, level]` | BudsLink `edifierBudsConfig.js:69`; X5 Pro log; HyperEars L92, L103 |
| `C1` noise control change | yes, `[17, mode]` | the answer only | The device answers with the same payload | BudsLink `edifierBudsConfig.js:70`; X5 Pro log (modes 1, 2, 3); HyperEars L72 |

Noise control modes of group `17`, the X5 Pro's: `01` noise cancelling, `02` ambient, `03` off. What each byte means
is from BudsLink alone (`edifierBudsConfig.js:107-111`, from Edifier's app; `deviceConfigs/X5Pro.js` names the
group). The X5 Pro log shows the earbuds taking each of the three bytes and reporting it back, but not what the user
heard. **The labels are not verified by ear**: like the vendor-derived Sony values the owner approved, they rest on
Edifier's app through BudsLink (owner ruling on pull request 156). HyperEars shows other groups (`10` with modes 1
to 5, `1B` with modes 1 to 6) whose modes mean something else, and marcwgls saw a `CC` of group `20` mode `06` on a
NeoBuds Pro 3 when an earbud came out. A report of another group is shown as `Unsupported` ("these earbuds use noise
control modes device-center does not know") and is never changed; a mode of group `17` that is not one of the three
is `InvalidValue`.

Charging is not read: BudsLink reads byte 4 of the device state as charging, but marcwgls showed on a NeoBuds Pro 3
that it is the case's presence (`02` an earbud in the open case, `03` none), and that the device state carries no
charging at all.

## What confirms a change

The X5 Pro log shows the earbuds sending a `CC` report of the new mode on their own, before their `C1` answer, for
each of the three changes. A change is confirmed only by a `CC` report of the mode asked for within 5 s. The `C1`
answer confirms nothing; if the change is not confirmed when it comes, the session asks `CC` once. A report of
another mode leaves the change waiting and, at 5 s, it is not confirmed and the reported mode is shown. A change is
refused when noise control has not been reported on this link (`StateUnknown`), when the reported group is not `17`
(`FeatureNotOnModel`) or while another change waits (`WritePending`). A mode already reported is confirmed without
sending anything.

## Freshness

The batteries and noise control are `Live`: the X5 Pro log and marcwgls show the earbuds sending both on their own
when they change. The firmware version only answers our request, so it is `Snapshot`. What has no answer 5 s after
connect is `NoReply`. A refresh asks for the device state and noise control again. There is no silence check (rule
H6): nobody showed that idle earbuds answer anything.

## Named models

Read 2026-12-21. The name is compared without case, spaces and the maker's name, and must match whole. A model's
protocol says how it frames messages, which link it uses, what is asked and which values may be set.

**Rule for a change.** A value may be set only when two authors with their own devices agree on the command and the
payload for that model, or a capture of that model shows it. What has less is read, or left out.

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| wh201906/mEDIFIER, `doc/KnownCommands/W820NB_Double_Gold.txt` | `10056b5` | MIT | **Capture** of Edifier's app with real W820NB Double Gold headphones |
| SimpleEdifier, `commands.xml` | `475d102` | none | W820NB Double Gold frames, by another author |
| rxliuli/earlink, `docs/protocol.md` | `e0c8f93` | GPL-3.0 | A real W820NB |
| edifier-proto, `models/w820nb.md` | `23fce8a` | none | A real W820NB, another author |
| edifier-control (mechanig) | `08a4f96` | MIT | A real W820NB Plus |
| portal-anc, `portal-anc.ps1` | `5a536ce` | MIT | A real W820NB Plus, another author |
| devicePEQ, `EDIFIER_W830NB_FINDINGS.md` | `f4630d2` | 0BSD | **Capture** of a W830NB |
| TIANLI0/EncoDeck, `EdifierSettings.cs` | `50f492e` | GPL-3.0 | Recordings of a W830NB, and a table from Edifier's app |
| silverpoetry/HyperEars, `docs/edifier-bes-protocol.md` | `4b5ab1a` | GPL-3.0 | Frames of a real W860NB PRO, 花再 Evo Pro, FitBuds Turbo and FitClip Ultra |
| OldWooood/edifier-fit900nb, `docs/fit900nb-protocol.md` | `259d49b` | non-commercial, its own | **Capture** of a Fit900NB, and the mode tables of Edifier's app (L149-L152) |
| xandroalmeida/edifier-atom-max | `b8dd216` | none | **Capture** of an Atom Max |
| NeoBuds-Connect, `MECHANICS.md` | `302ec81` | MIT | Tried on real NeoBuds Evo, firmware 1.2.0; part of it from the app alone |
| marcwgls/earbuds-tray-windows | `858eefc` | GPL-3.0 | **Capture** of NeoBuds Pro 3 |
| remEDIFIER | `6c4b99f` | none | The names and kinds of models, from Edifier's app |
| BudsLink, `edifierBudsConfig.js` | `a7fce99` | GPL-3.0-or-later | The numbers of `D0`, `08`, `09`, `D5`, `C4`, `48`, from Edifier's app |

Only numbers, names and layouts were taken. Sources that read Edifier's app agree with each other because the app is
their one origin, so two of them count as one.

**Links and frames.** Version 1 frames: `AA` (from us) or `BB` / `CC`, the length of command and data, the command,
the data, and a 16-bit sum, big endian, that starts at `2019`. "V2 plain" is version 2 without the XOR. All named
models with a protocol of their own use the serial service, except the Atom Max (GATT). They are asked one question
every 350 ms: an Atom Max left a question unanswered when they came together (L56).

New commands, sent only to a model listed with them:

| Command | What | Layout | Sources |
| :--- | :--- | :--- | :--- |
| `D0` | battery of headphones | asked empty; one byte, percent | Double Gold L172-L173; edifier-fit900nb L177 |
| `08` | sound mode | asked empty; `[mode]` or `[mode, menu]` | Double Gold L179; edifier-fit900nb L235 |
| `09` | change the sound mode | `[mode]`: `00` music, `01` game, `02` spatial | earlink and edifier-proto (W820NB); edifier-fit900nb L239-L257 |
| `D5` | equalizer preset | asked empty; one byte, `FF` none in use (remEDIFIER `EqualizerValue.cs` L55) | Double Gold L111, L194; devicePEQ L68 |
| `C4` | change the equalizer preset | `[preset]`, `00` to `03` | Double Gold L102-L127; SimpleEdifier L28 |
| `48` | LDAC | asked empty; `00` off, `01` 48 kHz, `02` 96 kHz | Double Gold L114, L194; BudsLink |

| Model | Frames | Read | May be set |
| :--- | :--- | :--- | :--- |
| W820NB | V1 | battery, version, noise control, game mode | noise control `C1 [01]` off, `[02]` noise cancelling, `[03]` ambient; game mode `09 [00]`, `[01]` (earlink L57-L84 and edifier-proto L10-L56) |
| W820NB Double Gold | V1 | the same, equalizer, LDAC | the same, and `C4 [00]` to `[03]` (its capture and SimpleEdifier) |
| W820NB Plus | V2 XOR | battery, version, noise control group `10`, sound mode, equalizer | modes 1, 2, 4, 5 (edifier-control L58-L70, portal-anc L106-L248). Mode 3 has no meaning here: one owner's headphones say wind, as Edifier's app has it for group 16 (PairFree `67877f4`, `EdifierModeTables.kt` L37), the other's a call. Two real devices disagree, so it stays closed. Since 2026-12-24 scenes 0, 1, 2 and equalizer presets 0 to 4 (edifier-control `README.md` L65-L68, set and read back; Edifier's app in Blackcat-guo/edifier-connect-next `59cf291`, `core/src/tables.rs` L264-L271). Preset 5 has two names: read only |
| W830NB | V2 XOR | battery, noise control group `1B`, sound mode | modes 1, 2, 3, 4, 6. Not ambient: one source sends a level with it, the other none. Since 2026-12-24 scenes 0, 1, 2 (EncoDeck `8ee8018`, `EdifierDeviceController.cs` L423-L430, set and read back) |
| W860NB PRO | V2 XOR | battery, version, noise control group `10` | modes 1 to 5 (HyperEars L70-L112, edifier-fit900nb's table) |
| Fit900NB | V2 plain | battery, version, noise control group `10`, sound mode | modes 1 to 5 (`10 03` in its capture, the others in its table and in HyperEars on the same group); scenes 0, 1, 2 (its capture). Since 2026-12-24 equalizer presets 0 to 3 (pgntgz/QuietFlow `f861e06`, `docs/protocol-fit900nb.md` L54-L56, another owner's capture; edifier-connect-next L152) |
| Atom Max | V2 plain, GATT | battery, version, noise control group `10` | `10 01` and `10 05` only (its capture L83, L90); it infers the others |
| 花再 Evo Pro | V2 XOR | batteries, version, noise control group `1B` | modes 1 to 6 (HyperEars L113-L150, edifier-fit900nb L150) |
| FitBuds Turbo | V2 plain | batteries, noise control group `1B`, game mode | modes 1 to 6 (HyperEars L152-L168, edifier-fit900nb L150) |
| NeoBuds Evo | V2 XOR | batteries, version, noise control group `1F`, game mode, equalizer | modes 1 to 6 (NeoBuds-Connect L70-L90, edifier-fit900nb L151). Since 2026-12-26 equalizer presets 0 to 2 and game mode: **official**, NeoBuds-Connect L144-L145 names Edifier's app 8.5.6 with class and address (`guard::FROM_THE_APP`). Nobody is known to have tried them, and the app says so. Preset 3 is a person's own curve: read only |
| W200BT Plus | V1 | battery, version, equalizer | nothing: one source. The presets can be tried (`docs/try-it.md`) |
| FitClip Ultra | V2 XOR | batteries, game mode | nothing. Noise control is never asked for: the earbuds drop the link at `CC` (EncoDeck `EdifierProfiles.cs` L86) |
| NeoBuds Pro 3 | V2 XOR | batteries, noise control group `20` | since 2026-12-29 modes 1 adaptive, 2 deep, 3 comfort, 4 ambient, 5 wind, 6 off: **official**, Edifier Connect 8.5.8, `ProtocolConfigurations.getANC`, group 32 (PairFree `67877f4`, `EdifierModeTables.kt` L53; `guard::FROM_THE_APP`). Real ones reported `20 06` while that app showed off (earbuds-tray-windows L88). Nobody is known to have asked them for noise control (`CC`) or changed it, and the app says so. **Weak point:** a FitClip Ultra, which has no noise control, drops the link at that question |

**From the maker's list, not seen (2026-12-28).** Until 0.1.31 these 19 were spoken to like the X5 Pro, over Bluetooth LE with the XOR. The product list in Edifier Connect 8.5.8, as PairFree
`67877f47` reads it (`data/edifier/commands.json`, `EdifierDevices.kt` L10 and L13, `docs/edifier/PROTOCOL.md` sections 1, 2 and 4; **official**), says otherwise, so they probably
never answered. Nobody reported that. Now they are asked as the list says, for batteries and firmware only:

| Link, frames | Headphones, battery `D0` | Earbuds, device state `F2` |
| :--- | :--- | :--- |
| Serial, V2 plain | WH950NB, WH700NB, WH500 | NeoBuds Pro 2, X2s, X3 Lite, X3 Pro, X5 Lite, XS3, W240TN, W320TN |
| Serial, V2 XOR | Stax Spirit S3, S5 | Stax Spirit S10, NeoBuds Planar, NeoDots, LolliClip |
| Serial, V1 | | NeoBuds Pro |
| Bluetooth LE, V2 plain | W800BT Plus | |

- They are not asked for noise control: a FitClip Ultra drops the link at that question, and the list does not say which mode group each has.
- **Weak point:** the same list calls the X5 Pro serial and plain, and the W820NB Plus plain, while real ones use the XOR, and a real X5 Pro was seen on Bluetooth LE. Those keep what was recorded. So the
  list can be wrong for one of the 19, too. That shows no false value: a question carries no payload, and in the wrong reading a percentage is over 100, which is an error.
- The XS3 may need a greeting first (earlink), which we do not send.

**Named only.** WH700NB Pro, W800BT Pro and SE, ES850NB, NeoBuds Plus, Comfo C and Flex, X1 Lite and W260NC: the list does not have them by these names. They are treated like a device whose
model is not known. Missing for each: a capture of the app reading the battery and changing noise control.

**What confirms a change.** Noise control as above. The sound mode and the equalizer are confirmed by the answer to a
question (`08`, `D5`) with the value asked for; the answer to the change makes the session ask once. The battery of
`D0`, the sound mode, the equalizer and LDAC only answer a question, so they are `Snapshot`.

**Uncertain.** None of this was tried by us. A model that also answers on GATT was tried there before and now uses the
serial service. Headphones may stay silent during a voice prompt; a quick second change can then be "not confirmed".

**Left out, and what is missing.** LDAC changes (they interrupt the audio; one capture, no confirmation). The
equalizer of the W830NB (only value 0 is on record) and the FitBuds Turbo, and the sound mode of the latter (one source each). Custom
equalizer curves, touch controls, the ambient level.

## Never sent

From marcwgls (L95-L106): `07` factory reset, `CA` rename, `CD` disconnect, `CE` power off, `CF` start pairing
again, `D1` to `D3` the power-off timers (opened on 2027-01-02, see below). The guard refuses to build them, and builds nothing that is not on `SENT`.

## Left out

- Everything BudsLink reads or sets beyond the above: game mode, the EQ, the touch controls, the ambient level, the
  wear and find features, the device name and the now playing frames (`50`, song titles; the scrubber zeroes them).
  None has a second source on an X5 Pro.
- The model of an X5 Pro: BudsLink names every such device "X5 Pro", and the LE service that would tell models apart is not on
  the classic device. The device is listed as "Edifier headphones or earbuds".
- Version 1 frames, plain payloads and RFCOMM, except for the named models.

## Captures

`dcx record` on an Edifier link uses the Edifier scrubber: the device state, noise control, its change and the
version pass when their length is the one read; every other payload is set to zero (its sum made again), counted as
masked. Bytes outside a frame are zeroed and counted as not masked.
A recording of the serial service takes both frame versions, and passes the battery, sound mode, equalizer and LDAC
commands too.

## Looked at again 2027-01-01: settings besides noise control

Source: PairFree `67877f47`, `docs/edifier/PROTOCOL.md` section 4 (Edifier Connect 8.5.8).

- **Touch controls, built 2027-01-02.** The models from the maker's list are asked `D8` already; byte 16 of the answer is the group of their taps and holds (PairFree `67877f47`, `docs/edifier/PROTOCOL.md` L286-L309, a reading of Edifier Connect's `DeviceFunctionQueryResponse.tap` and `ProtocolConfigurations.getControl`, **official**). 82 groups have a list (`edifier/touch.rs`, made from `EdifierModeTables.TOUCH_CONTROL`); 17, 26, 31, 39, 42, 48, 49, 64, 71 and 72 have none there and are not asked. `F0 [gesture]` reads, `F1 [gesture, action]` changes, and a change counts only when the read says it. An action that names an entry of a list of the earbuds' own (noise control, scene and game mode) is shown and never written, and a tap that is set to one is not changed, as it could not be put back. "Connection mode" and "Bluetooth mode" are shown and never written: no source says what they switch, and it may be pairing. Before each change the gesture is read again; what it did before the first change is kept on this computer and offered as "Put back" (`dcx`: `touch-put-back`) until the earbuds show it again. An answer that cannot be read stops changes of that gesture. After a reconnect nothing is said about the taps before `D8` answers. Nobody is known to have tried one; the app and `dcx` say so. Whether listed models answer `D8` with byte 16 is not known from any recording. What the action the app calls `MonitorSwitch` does (group 1) is not known: no source says, so the maker's word is shown ("Monitor mode").
- **Noise control of the models from the maker's list (2027-01-01, changed after review).** These models are first asked the capability question `D8` (PairFree `67877f47`, `docs/edifier/PROTOCOL.md` L126-L131: Edifier Connect reads it on connect; `silverpoetry/HyperEars` has the same id). `CC` is asked only when the low four bits of its first byte name a group that the app has a menu for, as the reading has it (`DeviceFunctionQueryResponse.ncGroupIndex`). No source says which listed model has noise control, and a FitClip Ultra drops the link at `CC`. Earbuds that answer with no group, or not at all, are never asked and never changed. **Limit:** a group of 16 or more has 0 in those four bits and is not asked about; a recording of a real capability answer would settle it. The clips are not asked `D8` or `CC`. The NeoBuds Pro (its older frame names no group) and the LolliClip are not asked. Nobody is known to have tried one; the app and `dcx` say so.
- **Power-off timer (`D1` to `D3`): opened by the owner on 2027-01-02** (relayed by the coordinator). PairFree `67877f47`, a reading of Edifier Connect 8.5.8 (**official**): `D3` reads the minutes (two bytes, high byte first), `D1` sets them, `D2` turns the timer off; byte 9 of the `D8` answer names the menu: 1 is 10, 20, 30, 60, 90; 2 is 5, 15, 30, 60, 180; 3 is 10, 20, 30, 60, 120, 180 (`docs/edifier/PROTOCOL.md` L119-L134, `EdifierSession.kt` `AUTO_POWER_OFF_MENUS`). Only the listed models that are asked `D8` and answer with one of these. The timer is read right before a change, what it said before the first one is kept on this computer and offered as "Put back" (`dcx`: `power-off-timer-put-back`), and a change counts only when `D3` says it. A number outside the menu is shown as read, in minutes, and is never kept as the value from before or written back. It is written over (by a change, by "never" or by the put back) only where our own countdown explains it: we sent W minutes to this device, and the number lies between W less the whole minutes since then, less one, and W. W and the time are kept on this computer, so this holds after a restart; a clock that went backwards explains nothing. Anything else is refused, with the number read and "change it in Edifier's app". A number of the menu that our countdown explains is never taken as the value from before. Once more than W + 1 minutes have passed since it was sent, the countdown has run out and explains nothing: only "never" and numbers of the menu may be changed then. The last time read back and a later one that was not are both kept, and either may explain a number within its own time. Any reading of "never" ends both. **Where a timer set here can only be cancelled in Edifier's app:** where the count paused or began again, so that a number outside the menu is still read after more than W + 1 minutes, and where this computer's clock was set back to before the sending. A number of the menu and "never" can be changed here as ever. A change that is not read back says what the earbuds report, not that it failed. `CE` (power off now), `CD`, `CF`, `07` and `CA` stay on the never-sent list. **Nobody is known to have tried it**; the app and `dcx` say so. Neither says whether the time also runs while music plays: the reading names a separate switch for turning off with no audio (`214`/`215`), and nothing about the timer; the page says that we do not know. No recording shows an answer to `D3`: whether it is the set time or what is left of it is not known. **"Put back" rests on this:** if `D3` gives the time left, a number of the menu can appear by chance and be kept as the value from before.
- **Voice prompts, LHDC, wind noise reduction, power off without audio, status light, two devices, LDAC, in-ear detection: closed.** No source says which model has which.
