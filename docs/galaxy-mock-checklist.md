# Galaxy mock checklist

Every Galaxy and Add-flow state the mock (`design/mock/index.html`, commit `ad7aa27`) can draw, as one
matrix row per id and theme. Task 14 fills the Result column after comparing the app's snapshot with the
mock, point to point. Ids follow `galaxy-<page>.<theme>[.<variant>]` and `add-<state>.<theme>`.
Tasks 12 (`all_add_state_ids`) and 16 (`all_galaxy_state_ids`) build exactly these ids.

Panel settings are the mock's debug panel controls (`m-glink`, `m-gwear`, `m-gread`, `m-gmodel`, `m-write`)
that reproduce the state. Cells naming mock line numbers or click steps (pending, failed, refused, ambient, off, idle, home failed) were derived by reading the mock's JS, not by driving the panel; Task 14 confirms them. `first-read` (ruling 15) and `unported-off` have no panel control.

| id | mock anchor | panel settings | result |
| --- | --- | --- | --- |
| `galaxy-device.dark` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-device.dark.snapshot` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.snapshot.dark.png` | m-glink: Snapshot (polled) | ❌ polled state drawn as live: capsule "Connected · live, updated 1 min ago" with a green dot; mock "Connected · last read 2 min ago" with a grey dot |
| `galaxy-device.dark.stale` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.stale.dark.png` | m-glink: Stale (link dropped) | ✅ with gap G6, G37 |
| `galaxy-device.dark.reconnecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.reconnecting.dark.png` | m-glink: Reconnecting | ✅ with gap G6, G37 |
| `galaxy-device.dark.unread` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-connected.dark.png` | m-glink: Not connected (nothing read this run) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-device.dark.connecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.connecting.dark.png` | m-glink: Connecting | ✅ with gap G56 |
| `galaxy-device.dark.busy` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.channel-busy.dark.png` | m-glink: Control channel in use | ✅ with gap G56 |
| `galaxy-device.dark.unported` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-ported.dark.png` | m-gmodel: Galaxy Buds2 (not ported) | ✅ with gap G56 |
| `galaxy-device.dark.one-case` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-in-case.dark.png` | m-gwear: Right bud in case | ✅ with gap G55 |
| `galaxy-device.dark.both-closed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.both-closed-case.dark.png` | m-gwear: Both in closed case | ✅ with gap G55 |
| `galaxy-device.dark.bud-off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-bud-not-reported.dark.png` | m-gwear: Right bud not reported | ✅ with gap G55 |
| `galaxy-device.dark.case-nr` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.case-not-reported.dark.png` | m-gwear: Case not reported | ✅ with gap G55 |
| `galaxy-device.dark.low-bud` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.bud-low.dark.png` | m-gwear: Left bud low (12%) | ✅ match |
| `galaxy-device.dark.firmware` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.firmware-not-reported.dark.png` | m-gread: Firmware lacks some | ✅ with gap G55 |
| `galaxy-device.dark.noreply` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer.dark.png` | m-gread: The earbuds did not answer | ✅ with gap G55 |
| `galaxy-device.dark.noreply2` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer-nothing-pushed.dark.png` | m-gread: The earbuds did not answer (no pushes yet) | ❌ More > About sub line reads "Firmware: the device did not reply"; mock reads "Firmware R190XXU0AWA1" |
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
| `galaxy-device.dark.unported-off` | mock :962-987, :997-1003, :1040-1067 | none: ruling 3 (unported model, link off) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-device.light` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-device.light.snapshot` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.snapshot.light.png` | m-glink: Snapshot (polled) | ❌ polled state drawn as live: capsule "Connected · live, updated 1 min ago" with a green dot; mock "Connected · last read 2 min ago" with a grey dot |
| `galaxy-device.light.stale` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.stale.light.png` | m-glink: Stale (link dropped) | ✅ with gap G6, G37 |
| `galaxy-device.light.reconnecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.reconnecting.light.png` | m-glink: Reconnecting | ✅ with gap G6, G37 |
| `galaxy-device.light.unread` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-connected.light.png` | m-glink: Not connected (nothing read this run) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-device.light.connecting` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.connecting.light.png` | m-glink: Connecting | ✅ with gap G56 |
| `galaxy-device.light.busy` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.channel-busy.light.png` | m-glink: Control channel in use | ✅ with gap G56 |
| `galaxy-device.light.unported` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.not-ported.light.png` | m-gmodel: Galaxy Buds2 (not ported) | ✅ with gap G56 |
| `galaxy-device.light.one-case` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-in-case.light.png` | m-gwear: Right bud in case | ✅ with gap G55 |
| `galaxy-device.light.both-closed` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.both-closed-case.light.png` | m-gwear: Both in closed case | ✅ with gap G55 |
| `galaxy-device.light.bud-off` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.right-bud-not-reported.light.png` | m-gwear: Right bud not reported | ✅ with gap G55 |
| `galaxy-device.light.case-nr` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.case-not-reported.light.png` | m-gwear: Case not reported | ✅ with gap G55 |
| `galaxy-device.light.low-bud` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.bud-low.light.png` | m-gwear: Left bud low (12%) | ✅ match |
| `galaxy-device.light.firmware` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.firmware-not-reported.light.png` | m-gread: Firmware lacks some | ✅ with gap G55 |
| `galaxy-device.light.noreply` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer.light.png` | m-gread: The earbuds did not answer | ✅ with gap G55 |
| `galaxy-device.light.noreply2` | mock :962-987, :997-1003, :1040-1067; review `design/mock/review/galaxy.no-answer-nothing-pushed.light.png` | m-gread: The earbuds did not answer (no pushes yet) | ❌ More > About sub line reads "Firmware: the device did not reply"; mock reads "Firmware R190XXU0AWA1" |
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
| `galaxy-device.light.unported-off` | mock :962-987, :997-1003, :1040-1067 | none: ruling 3 (unported model, link off) | blocked: PENDING_REQUEST, no Reading::NotRead on the interface (docs/interface-requests.md) |
| `galaxy-home.dark` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.busy` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-busy.dark.png` | m-glink: Control channel in use | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.stale` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-stale.dark.png` | m-glink: Stale (link dropped) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.low-bud` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-low-battery.dark.png` | m-gwear: Left bud low (12%) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.failed` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-failed.dark.png` | m-write: Never confirms; on the device page click a setting (mode button), wait for state `failed` (:548, :662, :1322), go to Home | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.unrec` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: Unrecognised values | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.noreply2` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: The earbuds did not answer (no pushes yet) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.unported` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gmodel: Galaxy Buds2 (not ported) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.connecting` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Connecting | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.dark.unread` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Not connected (nothing read this run) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home); also PENDING_REQUEST |
| `galaxy-home.light` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.busy` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-busy.light.png` | m-glink: Control channel in use | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.stale` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-stale.light.png` | m-glink: Stale (link dropped) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.low-bud` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-low-battery.light.png` | m-gwear: Left bud low (12%) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.failed` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996; review `design/mock/review/home.galaxy-failed.light.png` | m-write: Never confirms; on the device page click a setting (mode button), wait for state `failed` (:548, :662, :1322), go to Home | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.unrec` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: Unrecognised values | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.noreply2` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gread: The earbuds did not answer (no pushes yet) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.unported` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-gmodel: Galaxy Buds2 (not ported) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.connecting` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Connecting | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home) |
| `galaxy-home.light.unread` | mock :600, :656, :662-663, :840, :846, :980-983, :988-996 | m-glink: Not connected (nothing read this run) | blocked: no galaxy_home_* snapshot is produced (rig builds only the XM4 home); also PENDING_REQUEST |
| `galaxy-noise.dark` | mock :1078-1081 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-noise.dark.firmware` | mock :1078-1081 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-noise.dark.noreply` | mock :1078-1081 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-noise.dark.unrec` | mock :1078-1081 | m-gread: Unrecognised values | ✅ match |
| `galaxy-noise.dark.stale` | mock :1078-1081 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6 |
| `galaxy-noise.dark.detect-pending` | mock :1078-1081 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-noise.dark.tmo-failed` | mock :1078-1081 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-noise.light` | mock :1078-1081 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-noise.light.firmware` | mock :1078-1081 | m-gread: Firmware lacks some | ✅ match |
| `galaxy-noise.light.noreply` | mock :1078-1081 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-noise.light.unrec` | mock :1078-1081 | m-gread: Unrecognised values | ✅ match |
| `galaxy-noise.light.stale` | mock :1078-1081 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6 |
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
| `galaxy-sound.dark` | mock :1082-1083 | defaults (Live, All read, Galaxy Buds Pro) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.dark.noreply` | mock :1082-1083 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-sound.dark.unrec` | mock :1082-1083 | m-gread: Unrecognised values | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.dark.invalid` | mock :1082-1083 | m-gread: Values out of range | ✅ match |
| `galaxy-sound.dark.stale` | mock :1082-1083 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6; balance value also one line (mock wraps) |
| `galaxy-sound.dark.eq-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.dark.eq-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.dark.bal-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | blocked: no snapshot, the rig cannot drag a slider with a Step |
| `galaxy-sound.dark.bal-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | blocked: no snapshot, the rig cannot drag a slider with a Step |
| `galaxy-sound.light` | mock :1082-1083 | defaults (Live, All read, Galaxy Buds Pro) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.light.noreply` | mock :1082-1083 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-sound.light.unrec` | mock :1082-1083 | m-gread: Unrecognised values | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.light.invalid` | mock :1082-1083 | m-gread: Values out of range | ✅ match |
| `galaxy-sound.light.stale` | mock :1082-1083 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6; balance value also one line (mock wraps) |
| `galaxy-sound.light.eq-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.light.eq-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | ❌ Balance value "16 of 32" is one line; mock wraps it to two ("16 of" / "32", 52 px .val) |
| `galaxy-sound.light.bal-pending` | mock :1082-1083 | m-write: Never confirms (write waiting) | blocked: no snapshot, the rig cannot drag a slider with a Step |
| `galaxy-sound.light.bal-failed` | mock :1082-1083 | m-write: Never confirms (after the wait) | blocked: no snapshot, the rig cannot drag a slider with a Step |
| `galaxy-controls.dark` | mock :1088-1090 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-controls.dark.noreply` | mock :1088-1090 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-controls.dark.noreply2` | mock :1088-1090 | m-gread: The earbuds did not answer (no pushes yet) | ✅ match |
| `galaxy-controls.dark.unrec` | mock :1088-1090 | m-gread: Unrecognised values | ✅ match |
| `galaxy-controls.dark.stale` | mock :1088-1090 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6 |
| `galaxy-controls.dark.touch-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ❌ only the Left earbud "Other" is ringed; mock also rings the Right earbud "Noise control" |
| `galaxy-controls.dark.touch-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.dark.cycle-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.dark.cycle-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ❌ "Try again" is one line; mock wraps it to two lines (mock flex shrink, likely a mock quirk) |
| `galaxy-controls.dark.cycle-refused` | mock :1088-1090 | on Controls & Gestures clear every chip of one earbud's cycle (:1266): state `refused`; no write is sent, m-write irrelevant | ❌ Right earbud "Ambient Sound" drawn unticked (the refused draft); mock keeps the confirmed ticks and shows only the error |
| `galaxy-controls.dark.lock-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.dark.lock-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.light` | mock :1088-1090 | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-controls.light.noreply` | mock :1088-1090 | m-gread: The earbuds did not answer | ✅ match |
| `galaxy-controls.light.noreply2` | mock :1088-1090 | m-gread: The earbuds did not answer (no pushes yet) | ✅ match |
| `galaxy-controls.light.unrec` | mock :1088-1090 | m-gread: Unrecognised values | ✅ match |
| `galaxy-controls.light.stale` | mock :1088-1090 | m-glink: Stale (link dropped) | ❌ stale: app adds "as of 14:29" sub lines the mock does not draw (no recorded gap); banner Reconnect button is G6 |
| `galaxy-controls.light.touch-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ❌ only the Left earbud "Other" is ringed; mock also rings the Right earbud "Noise control" |
| `galaxy-controls.light.touch-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-controls.light.cycle-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.light.cycle-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ❌ "Try again" is one line; mock wraps it to two lines (mock flex shrink, likely a mock quirk) |
| `galaxy-controls.light.cycle-refused` | mock :1088-1090 | on Controls & Gestures clear every chip of one earbud's cycle (:1266): state `refused`; no write is sent, m-write irrelevant | ❌ Right earbud "Ambient Sound" drawn unticked (the refused draft); mock keeps the confirmed ticks and shows only the error |
| `galaxy-controls.light.lock-pending` | mock :1088-1090 | m-write: Never confirms (write waiting) | ✅ match |
| `galaxy-controls.light.lock-failed` | mock :1088-1090 | m-write: Never confirms (after the wait) | ✅ match |
| `galaxy-about.dark` | mock :1041, :1091; review `design/mock/review/about.galaxy.dark.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-about.dark.nofw` | mock :1041, :1091 | m-gread: Firmware not reported yet | ✅ match |
| `galaxy-about.dark.busy` | mock :1041, :1091 | m-glink: Control channel in use | ❌ no "Another app is using the control channel" banner above the About card; mock draws it |
| `galaxy-about.light` | mock :1041, :1091; review `design/mock/review/about.galaxy.light.png` | defaults (Live, All read, Galaxy Buds Pro) | ✅ match |
| `galaxy-about.light.nofw` | mock :1041, :1091 | m-gread: Firmware not reported yet | ✅ match |
| `galaxy-about.light.busy` | mock :1041, :1091 | m-glink: Control channel in use | ❌ no "Another app is using the control channel" banner above the About card; mock draws it |
| `add-scan.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-galaxy-already-paired.dark.png`, `design/mock/review/add.scan.dark.png` | add state `scan` (default; Galaxy Buds Pro already paired: Paired and Open) | |
| `add-scan.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-galaxy-already-paired.light.png`, `design/mock/review/add.scan.light.png` | add state `scan` (default; Galaxy Buds Pro already paired: Paired and Open) | |
| `add-scan-unpaired.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: a variant of `scan` with the Galaxy Buds Pro row not paired; set the default `scan` state and read the Galaxy row in its unpaired form (addRow :1129) | |
| `add-scan-unpaired.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: a variant of `scan` with the Galaxy Buds Pro row not paired; set the default `scan` state and read the Galaxy row in its unpaired form (addRow :1129) | |
| `add-confirm-buds2.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the `confirm-galaxy` state with TARGETS target `buds2` (mock :1105-1106) | |
| `add-confirm-buds2.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the `confirm-galaxy` state with TARGETS target `buds2` (mock :1105-1106) | |
| `add-confirm-xm5.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the confirm state with TARGETS target `xm5` (ruling 16, G52; the mock's own XM5 confirm is the one being corrected) | |
| `add-confirm-xm5.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET) | no mock ADD_STATES value: the confirm state with TARGETS target `xm5` (ruling 16, G52; the mock's own XM5 confirm is the one being corrected) | |
| `add-not-on-this-platform.dark` | no mock anchor: mock :1099-1106 only for the state list | not in the mock at all (G62): no panel setting; the row is built from Task 12's copy table | |
| `add-not-on-this-platform.light` | no mock anchor: mock :1099-1106 only for the state list | not in the mock at all (G62): no panel setting; the row is built from Task 12's copy table | |
| `add-scan-all.dark` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-all.dark.png` | add state `scan-all` | |
| `add-scan-all.light` | mock :1152-1156 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-all.light.png` | add state `scan-all` | |
| `add-scan-empty.dark` | mock :1160 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-empty.dark.png` | add state `scan-empty` | |
| `add-scan-empty.light` | mock :1160 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.scan-empty.light.png` | add state `scan-empty` | |
| `add-bt-off.dark` | mock :1157 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-off.dark.png` | add state `bt-off` | |
| `add-bt-off.light` | mock :1157 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-off.light.png` | add state `bt-off` | |
| `add-no-adapter.dark` | mock :1158 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.no-adapter.dark.png` | add state `no-adapter` | |
| `add-no-adapter.light` | mock :1158 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.no-adapter.light.png` | add state `no-adapter` | |
| `add-bt-unavailable.dark` | mock :1159 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-unavailable.dark.png` | add state `bt-unavailable` | |
| `add-bt-unavailable.light` | mock :1159 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.bt-unavailable.light.png` | add state `bt-unavailable` | |
| `add-confirm-galaxy.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-galaxy.dark.png` | add state `confirm-galaxy` | |
| `add-confirm-galaxy.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-galaxy.light.png` | add state `confirm-galaxy` | |
| `add-confirm-audio.dark` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-audio.dark.png` | add state `confirm-audio` | |
| `add-confirm-audio.light` | mock :1192-1200 (addDialog) (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.confirm-audio.light.png` | add state `confirm-audio` | |
| `add-pairing.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.pairing.dark.png` | add state `pairing` | |
| `add-pairing.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.pairing.light.png` | add state `pairing` | |
| `add-passkey-compare.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-compare.dark.png` | add state `passkey-compare` | |
| `add-passkey-compare.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-compare.light.png` | add state `passkey-compare` | |
| `add-passkey-enter.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-enter.dark.png` | add state `passkey-enter` | |
| `add-passkey-enter.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-enter.light.png` | add state `passkey-enter` | |
| `add-passkey-show.dark` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-show.dark.png` | add state `passkey-show` | |
| `add-passkey-show.light` | mock :1161-1167 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.passkey-show.light.png` | add state `passkey-show` | |
| `add-success.dark` | mock :1168-1170 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success.dark.png` | add state `success` | |
| `add-success.light` | mock :1168-1170 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success.light.png` | add state `success` | |
| `add-success-checking.dark` | mock :1171-1173 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-checking.dark.png` | add state `success-checking` | |
| `add-success-checking.light` | mock :1171-1173 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-checking.light.png` | add state `success-checking` | |
| `add-success-nomatch.dark` | mock :1174-1177 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-nomatch.dark.png` | add state `success-nomatch` | |
| `add-success-nomatch.light` | mock :1174-1177 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-nomatch.light.png` | add state `success-nomatch` | |
| `add-success-noinfo.dark` | mock :1178-1181 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-noinfo.dark.png` | add state `success-noinfo` | |
| `add-success-noinfo.light` | mock :1178-1181 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.success-noinfo.light.png` | add state `success-noinfo` | |
| `add-fail-mismatch.dark` | mock :1182 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-mismatch.dark.png` | add state `fail-mismatch` | |
| `add-fail-mismatch.light` | mock :1182 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-mismatch.light.png` | add state `fail-mismatch` | |
| `add-fail-timeout.dark` | mock :1183 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-timeout.dark.png` | add state `fail-timeout` | |
| `add-fail-timeout.light` | mock :1183 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-timeout.light.png` | add state `fail-timeout` | |
| `add-fail-rejected.dark` | mock :1184 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-rejected.dark.png` | add state `fail-rejected` | |
| `add-fail-rejected.light` | mock :1184 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-rejected.light.png` | add state `fail-rejected` | |
| `add-fail-notmode-galaxy.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-galaxy.dark.png` | add state `fail-notmode-galaxy` | |
| `add-fail-notmode-galaxy.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-galaxy.light.png` | add state `fail-notmode-galaxy` | |
| `add-fail-notmode-xm5.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-xm5.dark.png` | add state `fail-notmode-xm5` | |
| `add-fail-notmode-xm5.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-xm5.light.png` | add state `fail-notmode-xm5` | |
| `add-fail-notmode-other.dark` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-other.dark.png` | add state `fail-notmode-other` | |
| `add-fail-notmode-other.light` | mock :1185 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.fail-notmode-other.light.png` | add state `fail-notmode-other` | |
| `add-cancelled.dark` | mock :1186-1200 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.cancelled.dark.png` | add state `cancelled` | |
| `add-cancelled.light` | mock :1186-1200 (renderer), :1099-1106 (ADD_STATES, DEFAULT_TARGET); review `design/mock/review/add.cancelled.light.png` | add state `cancelled` | |
