# Galaxy mock checklist

Every Galaxy and Add-flow state the mock (`design/mock/index.html`, commit `ad7aa27`) can draw, as one
matrix row per id and theme. Task 14 fills the Result column after comparing the app's snapshot with the
mock, point to point. Ids follow `galaxy-<page>.<theme>[.<variant>]` and `add-<state>.<theme>`.
Tasks 12 (`all_add_state_ids`) and 16 (`all_galaxy_state_ids`) build exactly these ids.

Panel settings are the mock's debug panel controls (`m-glink`, `m-gwear`, `m-gread`, `m-gmodel`, `m-write`)
that reproduce the state. Cells naming mock line numbers or click steps (pending, failed, refused, ambient, off, idle, home failed) were derived by reading the mock's JS, not by driving the panel; Task 14 confirms them. `first-read` (ruling 15) has no panel control.

Removed 2026-12-18: every `unported` and `unported-off` state. Every Galaxy model has a session now, so
no model is drawn as one whose protocol is not ported.

Removed 2026-12-01 (galaxy-rf-hotfix): `galaxy-sound.<theme>.eq-pending` and `.eq-failed`. Equalizer
changes are turned off (the id BudsLink uses for them is Samsung's RF test command), so an equalizer
write can no longer wait or fail; the presets are read-only with the reason under them.

Added 2026-12-21 (gap G129, approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval): the
`galaxy-device.<theme>.find*` rows. The other scenes of `galaxy-find*` have no replay id: `-wait` and `-stop-unsent`
last until the session answers, `-failed`, `-back`, `-away`, `-unknown`, `-worn`, `-model` and `-nc` are checked on
the view (`tests/galaxy_find.rs`). The new row is also on every `galaxy-device.*` state below, above Disconnect; the
default state has both earbuds worn, so it says "Both earbuds are in your ears. Take them out first."

Added 2026-12-21 (G127, G128, G130): the `adaptive*` states of the device page and the `eq*` and `latency*` states of
the Sound page, on the Buds4 Pro, Buds3 FE and Buds2 Pro. The equalizer states are back for a model whose presets can
be set; the Buds Pro keeps the read-only presets. The mock draws the low latency scenes on the Buds Pro, where dc-api
refuses the change, so the app draws them on the Buds2 Pro. The `galaxy-sound.*` rows of the Buds Pro now also draw its
low latency as a value with the reason, and `galaxy-device.*.stale` and `.reconnecting` now date the mode as the mock does
(:905): compare those again.

Deviation (rule F7), resolved 2026-12-01: the mock (`design/mock/index.html`, `NOTES.md`) now draws the Galaxy Sound presets read-only with the reason line under them, by the controller's ruling, so the `galaxy-sound.*` rows below match the mock again.

| id | mock anchor | panel settings | result |
| --- | --- | --- | --- |
| `galaxy-device.dark` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-device.dark.snapshot` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.snapshot.dark.png` | m-glink: Snapshot (polled) | ✅ with gap G80 (part 2b: after #61 the capsule reads "Connected · last read 1 min ago" with a grey dot, as the mock; the age is the fixture's 1 min against the mock's 2 min; sidebar lists one device, G80) |
| `galaxy-device.dark.stale` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.stale.dark.png` | m-glink: Stale (link dropped) | ✅ with gap G6, G37 |
| `galaxy-device.dark.reconnecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.reconnecting.dark.png` | m-glink: Reconnecting | ✅ with gap G6, G37 |
| `galaxy-device.dark.unread` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-connected.dark.png` | m-glink: Not connected (nothing read this run) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-device.dark.connecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.connecting.dark.png` | m-glink: Connecting | ✅ with gap G56 |
| `galaxy-device.dark.busy` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.channel-busy.dark.png` | m-glink: Control channel in use | ✅ with gap G56 |
| `galaxy-device.dark.one-case` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-in-case.dark.png` | m-gwear: Right bud in case | ✅ with gap G55 |
| `galaxy-device.dark.both-closed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.both-closed-case.dark.png` | m-gwear: Both in closed case | ✅ with gap G55 |
| `galaxy-device.dark.bud-off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-bud-not-reported.dark.png` | m-gwear: Right bud not reported | ✅ with gap G55 |
| `galaxy-device.dark.case-nr` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.case-not-reported.dark.png` | m-gwear: Case not reported | ✅ with gap G55 |
| `galaxy-device.dark.low-bud` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.bud-low.dark.png` | m-gwear: Left bud low (12%) | ✅ match |
| `galaxy-device.dark.firmware` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.firmware-not-reported.dark.png` | m-gread: Firmware lacks some | ✅ with gap G55 |
| `galaxy-device.dark.noreply` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer.dark.png` | m-gread: The earbuds did not answer | ✅ with gap G55 |
| `galaxy-device.dark.noreply2` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer-nothing-pushed.dark.png` | m-gread: The earbuds did not answer (no pushes yet) | ✅ with gap G77 |
| `galaxy-device.dark.unrec` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.unrecognised.dark.png` | m-gread: Unrecognised values | ✅ with gap G55 |
| `galaxy-device.dark.invalid` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.out-of-range.dark.png` | m-gread: Values out of range | ✅ with gap G55 |
| `galaxy-device.dark.ambient` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.ambient.dark.png` | m-write: Confirms; on the device page click the Listening mode button Ambient Sound | ✅ with gap G47 |
| `galaxy-device.dark.off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-off.dark.png` | m-write: Confirms; on the device page click the Listening mode button Off | ✅ with gap G47 |
| `galaxy-device.dark.mode-pending` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-pending.dark.png` | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); click a Listening mode button | ✅ with gap G67 |
| `galaxy-device.dark.mode-failed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-failed.dark.png` | m-write: Never confirms; after the wait the state is `failed`; click a Listening mode button | ✅ match |
| `galaxy-device.dark.anc-pending` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.anc-pending.dark.png` | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); switch the ANC level control on the page | ✅ with gap G67 |
| `galaxy-device.dark.anc-failed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.anc-failed.dark.png` | m-write: Never confirms; after the wait the state is `failed`; switch the ANC level control on the page | ✅ match |
| `galaxy-device.dark.amb-pending` | mock :962-987, :997-1003, :1040-1067 | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); move the Ambient level slider | ✅ with gap G22, G67 |
| `galaxy-device.dark.amb-failed` | mock :962-987, :997-1003, :1040-1067 | m-write: Never confirms; after the wait the state is `failed`; move the Ambient level slider | ✅ match |
| `galaxy-device.dark.nofw` | mock :962-987, :997-1003, :1040-1067 | m-gread: Firmware not reported yet | ✅ with gap G55 |
| `galaxy-device.dark.forget` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.forget.dark.png` | Forget This Device… dialog open | ✅ match |
| `galaxy-device.dark.idle` | mock :962-987, :997-1003, :1040-1067 | defaults; m-write: Confirms; wait for any pending write to finish (nothing in flight) | ✅ match |
| `galaxy-device.dark.first-read` | mock :962-987, :997-1003, :1040-1067 | none: ruling 15 (first read in flight) | ✅ match |
| `galaxy-device.dark.find` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find` | row, both earbuds out | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-confirm` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-confirm` | click Find My Buds… | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-sent` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-ringing` | confirm: the sound was sent | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-stopping` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-stop-wait` | click Stop; the earbuds have not answered | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-unconfirmed` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-stop-failed` | as above, after the wait | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-put-in` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-refused` | an earbud goes in while the dialog is open, then Play Sound | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.find-lost` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-lost` | the link drops after the start | built; not compared yet (no snapshot made) |
| `galaxy-device.dark.adaptive` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive.dark.png` | scene `galaxy-adaptive` | not compared yet |
| `galaxy-device.dark.adaptive-on` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-on.dark.png` | scene `galaxy-adaptive-on` | not compared yet |
| `galaxy-device.dark.adaptive-pending` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-wait.dark.png` | scene `galaxy-adaptive-wait` | not compared yet |
| `galaxy-device.dark.adaptive-failed` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-failed.dark.png` | scene `galaxy-adaptive-failed` | not compared yet |
| `galaxy-device.dark.adaptive-stale` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-stale.dark.png` | scene `galaxy-adaptive-stale` | not compared yet |
| `galaxy-device.dark.adaptive-model` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-model.dark.png` | scene `galaxy-adaptive-model` | not compared yet |
| `galaxy-device.dark.adaptive-unconf` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-unconf.dark.png` | scene `galaxy-adaptive-unconf` | not compared yet |
| `galaxy-device.dark.adaptive-unconf-on` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-unconf-on.dark.png` | scene `galaxy-adaptive-unconf-on` | not compared yet |
| `galaxy-device.light` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-device.light.snapshot` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.snapshot.light.png` | m-glink: Snapshot (polled) | ✅ with gap G80 (part 2b: after #61 the capsule reads "Connected · last read 1 min ago" with a grey dot, as the mock; the age is the fixture's 1 min against the mock's 2 min; sidebar lists one device, G80) |
| `galaxy-device.light.stale` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.stale.light.png` | m-glink: Stale (link dropped) | ✅ with gap G6, G37 |
| `galaxy-device.light.reconnecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.reconnecting.light.png` | m-glink: Reconnecting | ✅ with gap G6, G37 |
| `galaxy-device.light.unread` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-connected.light.png` | m-glink: Not connected (nothing read this run) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-device.light.connecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.connecting.light.png` | m-glink: Connecting | ✅ with gap G56 |
| `galaxy-device.light.busy` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.channel-busy.light.png` | m-glink: Control channel in use | ✅ with gap G56 |
| `galaxy-device.light.one-case` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-in-case.light.png` | m-gwear: Right bud in case | ✅ with gap G55 |
| `galaxy-device.light.both-closed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.both-closed-case.light.png` | m-gwear: Both in closed case | ✅ with gap G55 |
| `galaxy-device.light.bud-off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-bud-not-reported.light.png` | m-gwear: Right bud not reported | ✅ with gap G55 |
| `galaxy-device.light.case-nr` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.case-not-reported.light.png` | m-gwear: Case not reported | ✅ with gap G55 |
| `galaxy-device.light.low-bud` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.bud-low.light.png` | m-gwear: Left bud low (12%) | ✅ match |
| `galaxy-device.light.firmware` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.firmware-not-reported.light.png` | m-gread: Firmware lacks some | ✅ with gap G55 |
| `galaxy-device.light.noreply` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer.light.png` | m-gread: The earbuds did not answer | ✅ with gap G55 |
| `galaxy-device.light.noreply2` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer-nothing-pushed.light.png` | m-gread: The earbuds did not answer (no pushes yet) | ✅ with gap G77 |
| `galaxy-device.light.unrec` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.unrecognised.light.png` | m-gread: Unrecognised values | ✅ with gap G55 |
| `galaxy-device.light.invalid` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.out-of-range.light.png` | m-gread: Values out of range | ✅ with gap G55 |
| `galaxy-device.light.ambient` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.ambient.light.png` | m-write: Confirms; on the device page click the Listening mode button Ambient Sound | ✅ with gap G47 |
| `galaxy-device.light.off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-off.light.png` | m-write: Confirms; on the device page click the Listening mode button Off | ✅ with gap G47 |
| `galaxy-device.light.mode-pending` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-pending.light.png` | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); click a Listening mode button | ✅ with gap G67 |
| `galaxy-device.light.mode-failed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.mode-failed.light.png` | m-write: Never confirms; after the wait the state is `failed`; click a Listening mode button | ✅ match |
| `galaxy-device.light.anc-pending` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.anc-pending.light.png` | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); switch the ANC level control on the page | ✅ with gap G67 |
| `galaxy-device.light.anc-failed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.anc-failed.light.png` | m-write: Never confirms; after the wait the state is `failed`; switch the ANC level control on the page | ✅ match |
| `galaxy-device.light.amb-pending` | mock :962-987, :997-1003, :1040-1067 | m-write: Never confirms (write waiting; the state is `pending` until the wait ends); move the Ambient level slider | ✅ with gap G22, G67 |
| `galaxy-device.light.amb-failed` | mock :962-987, :997-1003, :1040-1067 | m-write: Never confirms; after the wait the state is `failed`; move the Ambient level slider | ✅ match |
| `galaxy-device.light.nofw` | mock :962-987, :997-1003, :1040-1067 | m-gread: Firmware not reported yet | ✅ with gap G55 |
| `galaxy-device.light.forget` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.forget.light.png` | Forget This Device… dialog open | ✅ match |
| `galaxy-device.light.idle` | mock :962-987, :997-1003, :1040-1067 | defaults; m-write: Confirms; wait for any pending write to finish (nothing in flight) | ✅ match |
| `galaxy-device.light.first-read` | mock :962-987, :997-1003, :1040-1067 | none: ruling 15 (first read in flight) | ✅ match |
| `galaxy-device.light.find` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find` | row, both earbuds out | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-confirm` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-confirm` | click Find My Buds… | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-sent` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-ringing` | confirm: the sound was sent | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-stopping` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-stop-wait` | click Stop; the earbuds have not answered | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-unconfirmed` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-stop-failed` | as above, after the wait | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-put-in` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-refused` | an earbud goes in while the dialog is open, then Play Sound | built; not compared yet (no snapshot made) |
| `galaxy-device.light.find-lost` | mock `gxFindRow`, `gxBanner`, `gxFindDialog` (G129); scene `galaxy-find-lost` | the link drops after the start | built; not compared yet (no snapshot made) |
| `galaxy-device.light.adaptive` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive.light.png` | scene `galaxy-adaptive` | not compared yet |
| `galaxy-device.light.adaptive-on` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-on.light.png` | scene `galaxy-adaptive-on` | not compared yet |
| `galaxy-device.light.adaptive-pending` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-wait.light.png` | scene `galaxy-adaptive-wait` | not compared yet |
| `galaxy-device.light.adaptive-failed` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-failed.light.png` | scene `galaxy-adaptive-failed` | not compared yet |
| `galaxy-device.light.adaptive-stale` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-stale.light.png` | scene `galaxy-adaptive-stale` | not compared yet |
| `galaxy-device.light.adaptive-model` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-model.light.png` | scene `galaxy-adaptive-model` | not compared yet |
| `galaxy-device.light.adaptive-unconf` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-unconf.light.png` | scene `galaxy-adaptive-unconf` | not compared yet |
| `galaxy-device.light.adaptive-unconf-on` | mock `gxView`, `gxModeNote` (G127); review `design/mock/review/galaxy-adaptive-unconf-on.light.png` | scene `galaxy-adaptive-unconf-on` | not compared yet |
| `galaxy-home.dark` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ with gap G80 |
| `galaxy-home.dark.busy` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-busy.dark.png` | m-glink: Control channel in use | ✅ with gap G80 (part 2b: the Needs attention row now draws the red warning triangle, as mock :990; row text, card, sidebar and badge match) |
| `galaxy-home.dark.stale` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-stale.dark.png` | m-glink: Stale (link dropped) | ✅ with gap G80 |
| `galaxy-home.dark.low-bud` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-low-battery.dark.png` | m-gwear: Left bud low (12%) | ✅ with gap G80 |
| `galaxy-home.dark.failed` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-failed.dark.png` | m-write: Never confirms; on the device page click a setting (mode button), wait for state `failed` (:548, :662, :1322), go to Home | blocked: snapshot not yet added (no galaxy_home_failed_* PNG; the Home test builds the not-confirmed state by hand, Task 6 screens make it); Task 14 part 2b |
| `galaxy-home.dark.unrec` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: Unrecognised values | ✅ with gap G80 |
| `galaxy-home.dark.noreply2` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: The earbuds did not answer (no pushes yet) | ✅ with gap G80 |
| `galaxy-home.dark.connecting` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Connecting | ✅ with gap G80 |
| `galaxy-home.dark.unread` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Not connected (nothing read this run) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home); also PENDING_REQUEST ; Task 5 merged, still blocked on the interface request (part 2a) |
| `galaxy-home.light` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ with gap G80 |
| `galaxy-home.light.busy` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-busy.light.png` | m-glink: Control channel in use | ✅ with gap G80 (part 2b: the Needs attention row now draws the red warning triangle, as mock :990; row text, card, sidebar and badge match) |
| `galaxy-home.light.stale` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-stale.light.png` | m-glink: Stale (link dropped) | ✅ with gap G80 |
| `galaxy-home.light.low-bud` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-low-battery.light.png` | m-gwear: Left bud low (12%) | ✅ with gap G80 |
| `galaxy-home.light.failed` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-failed.light.png` | m-write: Never confirms; on the device page click a setting (mode button), wait for state `failed` (:548, :662, :1322), go to Home | blocked: snapshot not yet added (no galaxy_home_failed_* PNG; the Home test builds the not-confirmed state by hand, Task 6 screens make it); Task 14 part 2b |
| `galaxy-home.light.unrec` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: Unrecognised values | ✅ with gap G80 |
| `galaxy-home.light.noreply2` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: The earbuds did not answer (no pushes yet) | ✅ with gap G80 |
| `galaxy-home.light.connecting` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Connecting | ✅ with gap G80 |
| `galaxy-home.light.unread` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Not connected (nothing read this run) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home); also PENDING_REQUEST ; Task 5 merged, still blocked on the interface request (part 2a) |
| `galaxy-noise.dark` | mock :1078-1081 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-noise.dark.firmware` | mock :1078-1081 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-noise.dark.noreply` | mock :1078-1081 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-noise.dark.unrec` | mock :1078-1081 | m-gread: Unrecognised values | ✅ match |
| `galaxy-noise.dark.stale` | mock :1078-1081 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 |
| `galaxy-noise.dark.detect-pending` | mock :1078-1081 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-noise.dark.tmo-failed` | mock :1078-1081 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-noise.light` | mock :1078-1081 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-noise.light.firmware` | mock :1078-1081 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-noise.light.noreply` | mock :1078-1081 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-noise.light.unrec` | mock :1078-1081 | m-gread: Unrecognised values | ✅ match |
| `galaxy-noise.light.stale` | mock :1078-1081 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 |
| `galaxy-noise.light.detect-pending` | mock :1078-1081 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-noise.light.tmo-failed` | mock :1078-1081 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-ambient.dark` | mock :1084-1087; no review screenshot of this sub page (`galaxy.ambient` is the device page) | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-ambient.dark.firmware` | mock :1084-1087 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-ambient.dark.custom-pending` | mock :1084-1087; review `design/mock/review/galaxy.ambient-level-pending.dark.png` | m-write: Never confirms (write waiting) | ✅ with gap G22, G67 |
| `galaxy-ambient.dark.custom-failed` | mock :1084-1087; review `design/mock/review/galaxy.ambient-level-failed.dark.png` | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-ambient.dark.sidetone-failed` | mock :1084-1087 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-ambient.light` | mock :1084-1087; no review screenshot of this sub page (`galaxy.ambient` is the device page) | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-ambient.light.firmware` | mock :1084-1087 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-ambient.light.custom-pending` | mock :1084-1087; review `design/mock/review/galaxy.ambient-level-pending.light.png` | m-write: Never confirms (write waiting) | ✅ with gap G22, G67 |
| `galaxy-ambient.light.custom-failed` | mock :1084-1087; review `design/mock/review/galaxy.ambient-level-failed.light.png` | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-ambient.light.sidetone-failed` | mock :1084-1087 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-sound.dark` | mock :1082-1083 | defaults (Live, All read, Galaxy Buds Pro) | ✅ with gap G79 |
| `galaxy-sound.dark.noreply` | mock :1082-1083 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-sound.dark.unrec` | mock :1082-1083 | m-gread: Unrecognised values | ✅ with gap G79 |
| `galaxy-sound.dark.invalid` | mock :1082-1083 | m-gread: Values out of range | ✅ match |
| `galaxy-sound.dark.stale` | mock :1082-1083 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 (sound: also G79) |
| `galaxy-sound.dark.bal-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | blocked: rig cannot drag; covered by the drag tests `bal_pending_slider_disabled` and `bal_failed_still` in tests/galaxy_sound_about.rs |
| `galaxy-sound.dark.bal-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | blocked: rig cannot drag; covered by the drag tests `bal_pending_slider_disabled` and `bal_failed_still` in tests/galaxy_sound_about.rs |
| `galaxy-sound.dark.eq` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq.dark.png` | scene `galaxy-eq` | not compared yet |
| `galaxy-sound.dark.eq-pending` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-wait.dark.png` | scene `galaxy-eq-wait` | not compared yet |
| `galaxy-sound.dark.eq-failed` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-failed.dark.png` | scene `galaxy-eq-failed` | not compared yet |
| `galaxy-sound.dark.eq-stale` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-stale.dark.png` | scene `galaxy-eq-stale` | not compared yet |
| `galaxy-sound.dark.eq-unrec` | mock `gxEq` (G130) with the unrecognised line of :1082 | no scene: scene `galaxy-eq` with the equalizer value 9 | not compared yet |
| `galaxy-sound.dark.latency` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency.dark.png` | scene `galaxy-latency` | not compared yet |
| `galaxy-sound.dark.latency-on` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-on.dark.png` | scene `galaxy-latency-on` | not compared yet |
| `galaxy-sound.dark.latency-pending` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-wait.dark.png` | scene `galaxy-latency-wait` | not compared yet |
| `galaxy-sound.dark.latency-failed` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-failed.dark.png` | scene `galaxy-latency-failed` | not compared yet |
| `galaxy-sound.dark.latency-stale` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-stale.dark.png` | scene `galaxy-latency-stale` | not compared yet |
| `galaxy-sound.dark.latency-noanswer` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-noanswer.dark.png` | scene `galaxy-latency-noanswer` | not compared yet |
| `galaxy-sound.light` | mock :1082-1083 | defaults (Live, All read, Galaxy Buds Pro) | ✅ with gap G79 |
| `galaxy-sound.light.noreply` | mock :1082-1083 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-sound.light.unrec` | mock :1082-1083 | m-gread: Unrecognised values | ✅ with gap G79 |
| `galaxy-sound.light.invalid` | mock :1082-1083 | m-gread: Values out of range | ✅ match |
| `galaxy-sound.light.stale` | mock :1082-1083 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 (sound: also G79) |
| `galaxy-sound.light.bal-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | blocked: rig cannot drag; covered by the drag tests `bal_pending_slider_disabled` and `bal_failed_still` in tests/galaxy_sound_about.rs |
| `galaxy-sound.light.bal-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | blocked: rig cannot drag; covered by the drag tests `bal_pending_slider_disabled` and `bal_failed_still` in tests/galaxy_sound_about.rs |
| `galaxy-sound.light.eq` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq.light.png` | scene `galaxy-eq` | not compared yet |
| `galaxy-sound.light.eq-pending` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-wait.light.png` | scene `galaxy-eq-wait` | not compared yet |
| `galaxy-sound.light.eq-failed` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-failed.light.png` | scene `galaxy-eq-failed` | not compared yet |
| `galaxy-sound.light.eq-stale` | mock `gxEq` (G130); review `design/mock/review/galaxy-eq-stale.light.png` | scene `galaxy-eq-stale` | not compared yet |
| `galaxy-sound.light.eq-unrec` | mock `gxEq` (G130) with the unrecognised line of :1082 | no scene: scene `galaxy-eq` with the equalizer value 9 | not compared yet |
| `galaxy-sound.light.latency` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency.light.png` | scene `galaxy-latency` | not compared yet |
| `galaxy-sound.light.latency-on` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-on.light.png` | scene `galaxy-latency-on` | not compared yet |
| `galaxy-sound.light.latency-pending` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-wait.light.png` | scene `galaxy-latency-wait` | not compared yet |
| `galaxy-sound.light.latency-failed` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-failed.light.png` | scene `galaxy-latency-failed` | not compared yet |
| `galaxy-sound.light.latency-stale` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-stale.light.png` | scene `galaxy-latency-stale` | not compared yet |
| `galaxy-sound.light.latency-noanswer` | mock `gxLatency` (G128); review `design/mock/review/galaxy-latency-noanswer.light.png` | scene `galaxy-latency-noanswer` | not compared yet |
| `galaxy-controls.dark` | mock :1088-1090 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-controls.dark.noreply` | mock :1088-1090 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-controls.dark.noreply2` | mock :1088-1090 | m-gread: The earbuds did not answer (no pushes yet) | ✅ match |
| `galaxy-controls.dark.unrec` | mock :1088-1090 | m-gread: Unrecognised values | ✅ match |
| `galaxy-controls.dark.stale` | mock :1088-1090 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 |
| `galaxy-controls.dark.touch-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ with gap G67 (part 2b: both Left "Other" and Right "Noise control" carry the dashed pending ring, as the mock; the app also dims the rest of the page while the write is pending, G67) |
| `galaxy-controls.dark.touch-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.dark.cycle-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.dark.cycle-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ with gap G79 |
| `galaxy-controls.dark.cycle-refused` | mock :1088-1090 | on Controls & Gestures clear every chip of one earbud's cycle (:1266): state `refused`; no write is sent, m-write irrelevant | ✅ with gap G81 (part 2b: no draft leak. The refused change is not drawn as applied: the error "Each earbud needs at least one mode. Device Center did not send this change." shows and the ticks are the confirmed ones. The Right earbud draws only Noise Cancelling ticked because the fixture's right cycle is {anc}; mock :520 has {amb, anc}) |
| `galaxy-controls.dark.lock-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.dark.lock-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.light` | mock :1088-1090 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-controls.light.noreply` | mock :1088-1090 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-controls.light.noreply2` | mock :1088-1090 | m-gread: The earbuds did not answer (no pushes yet) | ✅ match |
| `galaxy-controls.light.unrec` | mock :1088-1090 | m-gread: Unrecognised values | ✅ match |
| `galaxy-controls.light.stale` | mock :1088-1090 | m-glink: Stale (link dropped) | ✅ with gap G6, G78 |
| `galaxy-controls.light.touch-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ with gap G67 (part 2b: both Left "Other" and Right "Noise control" carry the dashed pending ring, as the mock; the app also dims the rest of the page while the write is pending, G67) |
| `galaxy-controls.light.touch-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.light.cycle-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.light.cycle-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ with gap G79 |
| `galaxy-controls.light.cycle-refused` | mock :1088-1090 | on Controls & Gestures clear every chip of one earbud's cycle (:1266): state `refused`; no write is sent, m-write irrelevant | ✅ with gap G81 (part 2b: no draft leak. The refused change is not drawn as applied: the error "Each earbud needs at least one mode. Device Center did not send this change." shows and the ticks are the confirmed ones. The Right earbud draws only Noise Cancelling ticked because the fixture's right cycle is {anc}; mock :520 has {amb, anc}) |
| `galaxy-controls.light.lock-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.light.lock-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-about.dark` | mock :1041, :1091; review `design/mock/review/about.galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-about.dark.nofw` | mock :1041, :1091 | m-gread: Firmware not reported yet | ✅ match |
| `galaxy-about.dark.busy` | mock :1041, :1091 | m-glink: Control channel in use | ✅ match (part 2b: the "Another app is using the control channel" banner is now drawn above the About card, text as mock :998) |
| `galaxy-about.light` | mock :1041, :1091; review `design/mock/review/about.galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-about.light.nofw` | mock :1041, :1091 | m-gread: Firmware not reported yet | ✅ match |
| `galaxy-about.light.busy` | mock :1041, :1091 | m-glink: Control channel in use | ✅ match (part 2b: the "Another app is using the control channel" banner is now drawn above the About card, text as mock :998) |
| `add-scan.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-galaxy-already-paired.dark.png`, `design/mock/review/add.scan.dark.png` | add state `scan` (default; Galaxy Buds Pro already paired: Paired and Open) | ✅ match (sidebar lists one device, G80; underlay rows as the mock) |
| `add-scan.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-galaxy-already-paired.light.png`, `design/mock/review/add.scan.light.png` | add state `scan` (default; Galaxy Buds Pro already paired: Paired and Open) | ✅ match (sidebar lists one device, G80; underlay rows as the mock) |
| `add-scan-unpaired.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: a variant of `scan` with the Galaxy Buds Pro row not paired; set the default `scan` state and read the Galaxy row in its unpaired form (addRow :1129) | ✅ with gap G52(d) (the Galaxy Buds Pro row says "Samsung Galaxy Buds Pro" and wraps to two lines); sidebar G80 |
| `add-scan-unpaired.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: a variant of `scan` with the Galaxy Buds Pro row not paired; set the default `scan` state and read the Galaxy row in its unpaired form (addRow :1129) | ✅ with gap G52(d) (the Galaxy Buds Pro row says "Samsung Galaxy Buds Pro" and wraps to two lines); sidebar G80 |
| `add-confirm-buds2.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the `confirm-galaxy` state with TARGETS target `buds2` (mock :1105-1106) | ✅ with gap G83 (the dialog matches the mock point to point; the blurred row under it is the unpaired Galaxy row, the mock draws it paired) |
| `add-confirm-buds2.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the `confirm-galaxy` state with TARGETS target `buds2` (mock :1105-1106) | ✅ with gap G83 (the dialog matches the mock point to point; the blurred row under it is the unpaired Galaxy row, the mock draws it paired) |
| `add-confirm-xm5.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the confirm state with TARGETS target `xm5` (ruling 16, G52; the mock's own XM5 confirm is the one being corrected) | ✅ with gap G52(b), G83 (Controls line "In the dcx command-line tool for now, once it is confirmed as that model. Untested on hardware."; underlay as G83) |
| `add-confirm-xm5.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the confirm state with TARGETS target `xm5` (ruling 16, G52; the mock's own XM5 confirm is the one being corrected) | ✅ with gap G52(b), G83 (Controls line "In the dcx command-line tool for now, once it is confirmed as that model. Untested on hardware."; underlay as G83) |
| `add-not-on-this-platform.dark` | no mock anchor: mock :1099-1106 only for the state list | not in the mock at all (G62): no panel setting; the row is built from Task 12's copy table | ✅ with gap G62 (g-t12 docs/m2-mock-gaps.md): not in the mock, so there is nothing to compare; the info banner is Task 12's copy |
| `add-not-on-this-platform.light` | no mock anchor: mock :1099-1106 only for the state list | not in the mock at all (G62): no panel setting; the row is built from Task 12's copy table | ✅ with gap G62 (g-t12 docs/m2-mock-gaps.md): not in the mock, so there is nothing to compare; the info banner is Task 12's copy |
| `add-scan-all.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-all.dark.png` | add state `scan-all` | ✅ match (sidebar lists one device, G80) |
| `add-scan-all.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-all.light.png` | add state `scan-all` | ✅ match (sidebar lists one device, G80) |
| `add-scan-le.dark` | mock `ADD_LE_ROWS`, `ADD_PAIRED`, `ADD_HELP` (NOTES.md "Add a device: all devices", approved 2027-01-01) | add state `scan-le` | compared with the mock's copy by `tests/add.rs`; not compared pixel by pixel |
| `add-scan-le.light` | mock `ADD_LE_ROWS`, `ADD_PAIRED`, `ADD_HELP` (NOTES.md "Add a device: all devices", approved 2027-01-01) | add state `scan-le` | compared with the mock's copy by `tests/add.rs`; not compared pixel by pixel |
| `add-scan-empty.dark` | mock :1160 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-empty.dark.png` | add state `scan-empty` | ✅ with gap G82 (the app draws a spinner beside the "Nearby · scanning" title as well as in the row; the mock draws the title with none) |
| `add-scan-empty.light` | mock :1160 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-empty.light.png` | add state `scan-empty` | ✅ with gap G82 (the app draws a spinner beside the "Nearby · scanning" title as well as in the row; the mock draws the title with none) |
| `add-bt-off.dark` | mock :1157 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-off.dark.png` | add state `bt-off` | ✅ match (sidebar G80) |
| `add-bt-off.light` | mock :1157 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-off.light.png` | add state `bt-off` | ✅ match (sidebar G80) |
| `add-no-adapter.dark` | mock :1158 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.no-adapter.dark.png` | add state `no-adapter` | ✅ match (sidebar G80) |
| `add-no-adapter.light` | mock :1158 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.no-adapter.light.png` | add state `no-adapter` | ✅ match (sidebar G80) |
| `add-bt-unavailable.dark` | mock :1159 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-unavailable.dark.png` | add state `bt-unavailable` | ✅ match (sidebar G80) |
| `add-bt-unavailable.light` | mock :1159 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-unavailable.light.png` | add state `bt-unavailable` | ✅ match (sidebar G80) |
| `add-confirm-galaxy.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-galaxy.dark.png` | add state `confirm-galaxy` | ✅ with gap G83 (the dialog matches point to point, Model "Likely Samsung Galaxy Buds Pro (from its name)"; the blurred Galaxy row under it is unpaired, the mock draws it paired) |
| `add-confirm-galaxy.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-galaxy.light.png` | add state `confirm-galaxy` | ✅ with gap G83 (the dialog matches point to point, Model "Likely Samsung Galaxy Buds Pro (from its name)"; the blurred Galaxy row under it is unpaired, the mock draws it paired) |
| `add-confirm-audio.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-audio.dark.png` | add state `confirm-audio` | ✅ with gap G83 (dialog matches; underlay row as G83) |
| `add-confirm-audio.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-audio.light.png` | add state `confirm-audio` | ✅ with gap G83 (dialog matches; underlay row as G83) |
| `add-pairing.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.pairing.dark.png` | add state `pairing` | ✅ with gap G52(c) (hero sub line "Likely Samsung Galaxy Buds Pro"; mock "Samsung Galaxy Buds Pro") |
| `add-pairing.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.pairing.light.png` | add state `pairing` | ✅ with gap G52(c) (hero sub line "Likely Samsung Galaxy Buds Pro"; mock "Samsung Galaxy Buds Pro") |
| `add-passkey-compare.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-compare.dark.png` | add state `passkey-compare` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5"; the dialog matches) |
| `add-passkey-compare.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-compare.light.png` | add state `passkey-compare` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5"; the dialog matches) |
| `add-passkey-enter.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-enter.dark.png` | add state `passkey-enter` | ✅ with gap G52(c), G82 (hero "Likely"; Continue is disabled until a code is typed, the mock draws it enabled) |
| `add-passkey-enter.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-enter.light.png` | add state `passkey-enter` | ✅ with gap G52(c), G82 (hero "Likely"; Continue is disabled until a code is typed, the mock draws it enabled) |
| `add-passkey-show.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-show.dark.png` | add state `passkey-show` | ✅ match (hero "Not recognised" as the mock; dialog and code match) |
| `add-passkey-show.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-show.light.png` | add state `passkey-show` | ✅ match (hero "Not recognised" as the mock; dialog and code match) |
| `add-success.dark` | mock :1168-1170 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success.dark.png` | add state `success` | ✅ match (sidebar G80: it shows the new device "Not connected · not read yet", never values it has not read; the mock draws 61% there) |
| `add-success.light` | mock :1168-1170 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success.light.png` | add state `success` | ✅ match (sidebar G80: it shows the new device "Not connected · not read yet", never values it has not read; the mock draws 61% there) |
| `add-success-checking.dark` | mock :1171-1173 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-checking.dark.png` | add state `success-checking` | ✅ match |
| `add-success-checking.light` | mock :1171-1173 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-checking.light.png` | add state `success-checking` | ✅ match |
| `add-success-nomatch.dark` | mock :1174-1177 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-nomatch.dark.png` | add state `success-nomatch` | ✅ match |
| `add-success-nomatch.light` | mock :1174-1177 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-nomatch.light.png` | add state `success-nomatch` | ✅ match |
| `add-success-noinfo.dark` | mock :1178-1181 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-noinfo.dark.png` | add state `success-noinfo` | ✅ match |
| `add-success-noinfo.light` | mock :1178-1181 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-noinfo.light.png` | add state `success-noinfo` | ✅ match |
| `add-fail-mismatch.dark` | mock :1182 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-mismatch.dark.png` | add state `fail-mismatch` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5") |
| `add-fail-mismatch.light` | mock :1182 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-mismatch.light.png` | add state `fail-mismatch` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5") |
| `add-fail-timeout.dark` | mock :1183 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-timeout.dark.png` | add state `fail-timeout` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-timeout.light` | mock :1183 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-timeout.light.png` | add state `fail-timeout` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-rejected.dark` | mock :1184 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-rejected.dark.png` | add state `fail-rejected` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-rejected.light` | mock :1184 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-rejected.light.png` | add state `fail-rejected` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-notmode-galaxy.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-galaxy.dark.png` | add state `fail-notmode-galaxy` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-notmode-galaxy.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-galaxy.light.png` | add state `fail-notmode-galaxy` | ✅ with gap G52(c) (hero "Likely Samsung Galaxy Buds Pro") |
| `add-fail-notmode-xm5.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-xm5.dark.png` | add state `fail-notmode-xm5` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5") |
| `add-fail-notmode-xm5.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-xm5.light.png` | add state `fail-notmode-xm5` | ✅ with gap G52(c) (hero "Likely Sony WH-1000XM5") |
| `add-fail-notmode-other.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-other.dark.png` | add state `fail-notmode-other` | ✅ match |
| `add-fail-notmode-other.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-other.light.png` | add state `fail-notmode-other` | ✅ match |
| `add-cancelled.dark` | mock :1186-1200 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.cancelled.dark.png` | add state `cancelled` | ✅ with gap G83, G52(d) (the Galaxy row under the banner is unpaired and says "Samsung Galaxy Buds Pro"; the mock draws it paired, "Open") |
| `add-cancelled.light` | mock :1186-1200 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.cancelled.light.png` | add state `cancelled` | ✅ with gap G83, G52(d) (the Galaxy row under the banner is unpaired and says "Samsung Galaxy Buds Pro"; the mock draws it paired, "Open") |
