# Edifier frame audit

Every frame the Edifier port sends or reads, checked against a second source. Written 2026-12-05. The lists are in
`crates/dc-protocol/src/edifier/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests check it.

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
connect or a dropped link) use only an LE address BlueZ already hears. When no LE address claims the device, or it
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
on other models (marcwgls, BudsLink); the port speaks neither, and does not read the advertisement byte BudsLink
uses to choose between them.

| Command | Sent | Read | Layout (payload after the XOR) | Sources |
| :--- | :--- | :--- | :--- | :--- |
| `C6` version | yes, empty | yes | One number per byte, shown joined with dots ("1.0.1"); 1 to 8 bytes | BudsLink `edifierBudsConfig.js:75`; X5 Pro log; HyperEars L194 |
| `F2` device state | yes, empty | yes | Exactly 6 bytes: `03`, left, right, case, case presence, `11`. A level of 0 is `NotReported`, above 100 `InvalidValue`; another length is `InvalidValue` for every part | BudsLink `edifierBudsConfig.js:80`; X5 Pro log; HyperEars L193; marcwgls (NeoBuds Pro 3) |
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

## Never sent

From marcwgls (L95-L106): `07` factory reset, `CA` rename, `CD` disconnect, `CE` power off, `CF` start pairing
again, `D1` to `D3` the power-off timers. The guard refuses to build them, and builds nothing that is not on `SENT`.

## Left out

- Everything BudsLink reads or sets beyond the above: game mode, the EQ, the touch controls, the ambient level, the
  wear and find features, the device name and the now playing frames (`50`, song titles; the scrubber zeroes them).
  None has a second source on an X5 Pro.
- The model: BudsLink names every such device "X5 Pro", and the LE service that would tell models apart is not on
  the classic device. The device is listed as "Edifier headphones or earbuds".
- Version 1 frames, plain payloads, and RFCOMM.

## Captures

`dcx record` on an Edifier link uses the Edifier scrubber: the device state, noise control, its change and the
version pass when their length is the one read; every other payload is set to zero (its sum made again), counted as
masked. Bytes outside a frame are zeroed and counted as not masked.
