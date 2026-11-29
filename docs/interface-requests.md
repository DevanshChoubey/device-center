# Interface requests

Crate boundaries are frozen per wave (rule C8). A task that needs another crate's public
interface to change files the request here; the wave reviewer decides.

| Date | From task | Crate | Request | Decision |
| :--- | :--- | :--- | :--- | :--- |
| 2026-11-29 | Task 9 (dc-api device manager) | dc-core | Add `ReadError::ControlChannelBusy` ("another app is using the device's control channel"). When opening the control channel fails with `ProfileBusy` the device is connected for audio but cannot be read; none of the existing variants says that truthfully (`NotConnected` contradicts `link = Connected`, `NoReply` blames the device). Task 10's CLI needs to print the busy message from the snapshot alone. Added in the Task 9 commit, pending the wave reviewer's decision. | accepted (controller, 2026-11-29) |
| 2026-11-29 | Final-review fix wave (finding 2) | dc-core | Add `ReadError::NotReported` ("the device did not report this part"). A Sony earbud reports level 0 for a bud (or the case) it has no reading for; upstream skips the bud. Shown as 0% it is a guess, kept as the old value it is stale shown as current, and left out the part silently disappears. The part becomes `Error(NotReported)`. | accepted (controller, 2026-11-29) |
| 2026-11-29 | Final-review fix wave (finding 2) | dc-api | Add `DeviceSnapshot::parts: &'static [Part]`, the battery parts the matched model reports (empty when not recognised). The CLI must list every part of the model, but front ends import only `dc-api` and `dc-core` and `battery` lists a part only once it has been read, so without this a part never read silently disappears from `dc status` and `settled` cannot tell it is still waiting. Additive; `battery` keeps its meaning. Added in the fix wave, pending the reviewer's decision. | filed, pending |
