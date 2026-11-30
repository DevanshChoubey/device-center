# Galaxy Buds screens and in-app pairing: design

Status: **mock approved by the owner, revised after the truth review (mock-galaxy-review.md), 2026-11-30.** Nothing here is built yet. The mock is
`design/mock/index.html` (open it from disk; the "Mock states" panel reaches every new state);
screenshots of every new state, both themes, are in `design/mock/review/`. Rules F6 and F7 apply:
no screen is built until the owner approves this mock, and then it is matched point to point.

## 1. Intent

Two things the owner wants before 0.1.0:

1. Use a Galaxy Buds Pro in the GUI. The Buds Pro is read and written by `dc-api` on `main` and
   by the CLI; the app has no screen for it.
2. Pair devices from the app. The sidebar's "Add device" button is drawn but inactive (gap G12).

Both reuse the approved language: hero, listening-mode segments, rows, sub pages, banners, the
freshness line, the confirm dialog. Nothing is shown that `dc-api` cannot back (rule A10, A1).

## 2. Prerequisites

- **`main` is not merged into `m2-app`.** The Galaxy readings (`GalaxyReadings`,
  `GalaxySetting`, `Setting::Galaxy`) are on `main` only. `brand`, `forget` and `Confirmation` are
  on `m2-app` only. The Galaxy screens need `main` merged into `m2-app` first. Every Galaxy source
  below was read with `git show origin/main:<path>`.
- Pairing needs the transport and `dc-api` additions in section 5, filed as interface requests
  (rule C8) before any code.

## 3. Changes to approved screens (called out, as asked)

Everything else in the mock is untouched.

| Where | Change | Why |
| --- | --- | --- |
| Sidebar, Home cards, tray | A new device, "Galaxy Buds Pro", is listed (Connected group). Home's "connected" count, the sidebar group count and the tray follow | the owner asked for the Galaxy device in the device list |
| Home, Needs attention | New rows for that device only: link lost, a bud at or below 15% (as the Studio Cans), control channel in use. A case that is not reported is not an alert. The sidebar badge counts them. The existing "Commute Buds case" row is unchanged | truthful alerts for the new device |
| Add device page (`pageAdd`) | Replaced by the scan list and the flow (section 4.2). The old page drew "Running Band, supported", which `dc-api` cannot back. Its approved subtitle changed from "Only devices you choose are connected" to "... are paired", and its footnote changed | G12 closes with this change |
| `write()` | Records the value being replaced; the Galaxy "still ..." text is read from the device's current value at render time, not from that record. No new panel option: the earlier "Refuses the change" was removed (review I1) | Galaxy has many non-mode settings (G18) |
| `modesBlock()` | One extra branch: a mode the device reports that Device Center does not know is drawn as a note instead of a label. No output change for any existing device | review I4 |
| Home, Needs attention | The "did not confirm" row for the Galaxy device reads "<setting>: still <value>". The existing "Still on ..." row for the Studio Cans is unchanged | review I5 |
| `freshness()`, nav row, Home card | Extra wording for four link cases (connecting, control channel in use, model not ported, not connected with nothing read) through optional fields; existing cases are unchanged | gap G8 states |
| `batteries()` | A part with no value shows a reason ("not reported", "not read", "not ported yet") instead of the fixed "not reported" | the reason differs |
| Forget dialog | Gains a "Part: Whole device" fact line (rule A4), as the pairing dialogs have. Nothing else in it changes. Applies to every device (G38c) | decided by the owner |
| Banner buttons | The new Galaxy banners carry Connect, Reconnect or Stop like the approved ones; they have no dc-api call, tracked as G6 (nothing new drawn that G6 does not cover) | G6 |
| Segmented controls | The dimmed look for a disabled segment applies only to the Galaxy page (class `seg g`); every existing segmented control is as approved. New `.chip`, `.tag` and `.tag.likely` styles are used only by new screens | review I7 |
| Mock panel | Scrolls when taller than the window; new sections for Galaxy and Add device; URL hash presets (`#theme=light&view=gbp&sub=g-sound&glink=stale`) for review | mock tooling, not part of the app |

Not changed here, to flag in `docs/m2-mock-gaps.md`: the approved Studio Cans and Gym Buds "not connected, last seen yesterday" mock shows values dc-api cannot have (it has no persistence). While a Galaxy device reconnects after a drop in this run, the existing "Reconnecting" state already shows its values as stale; the new "Connecting" state is only for a first connection.

**Conflict to decide (open question 1):** the existing "Commute Buds" is labelled "Samsung Galaxy
Buds Pro" but draws Find My Buds, Ear Detection, charging notifications and a codec, none of which
`dc-api` has for the Buds Pro. It is left as it was; the new page is the Buds Pro contract.

## 4. Screens

### 4.1 Galaxy Buds Pro

The page follows the earbuds page: hero, banner, groups. Where each value comes from (all
`DeviceSnapshot` fields, `dc-api` on `main`, `crates/dc-api/src/galaxy_snapshot.rs`):

| On screen | dc-api | Notes |
| --- | --- | --- |
| Name, "Samsung Galaxy Buds Pro" | `name`, `brand` (m2-app), `model` | |
| Left, Right, Case battery | `battery: Vec<PartReading<Battery>>`, `parts` (L, R, Case for the Pro: `caseBattery`) | A bud at 0 and a case at 0 or above 100 are `Error(NotReported)`: "—", "not reported". **No charging bolt and no "charging" label: the Pro has no charging state** (`charging: None`) |
| Freshness line, banners | `link: LinkState`, each reading's `Freshness` | same words as the headphones page |
| Earbuds group: left, right "In ear / Out of the case, not worn / In the case / In the closed case / Not connected" | `galaxy.wear: Vec<PartReading<WearState>>` | per bud; stale values are marked "as of 14:29" |
| Listening mode: Noise Cancelling, Ambient Sound, Off | `galaxy.noise_control` (`NoiseControl`); the Pro has no Adaptive (`adaptive_noise_control` off), so no fourth segment | pending and not-confirmed as on the XM4 |
| Noise cancelling level: Level 0, Level 1 | `galaxy.anc_level`, range 0 to `noise_reduction_levels` = 1 | shown with Noise Cancelling. **The levels have no names in `dc-api`; none are invented** |
| Ambient level slider, 0 to 3 | `galaxy.ambient_level`, range 0 to `ambient_volume_max` = 3 | shown with Ambient Sound. No "Focus on voice": `ambient_voice_focus` is off for the Pro |
| Noise Control sub page: Voice detection, wait 5 / 10 / 15 s, Noise control with one earbud | `detect_conversations`, `conversation_timeout`, `one_earbud` | |
| Sound sub page: six presets (Off (flat), Bass boost, Soft, Dynamic, Clear, Treble boost); Balance 0 to 32 | `galaxy.eq` (`GalaxyEq`), `stereo_balance` | **no band sliders**: `dc-api` has none for Galaxy. Balance is shown as "n of 32", as the CLI does, with no "centre" claim |
| Ambient Sound sub page: Custom ambient sound (switch, left and right volume 0 to 4, tone 0 to 4), Sidetone | `ambient_custom` (`AmbientCustom`, written as one set), `sidetone` | |
| Controls & Gestures: Lock the touchpad, Double tap the outside edge for volume | `touch_lock`, `outside_double_tap` | the advanced touch lock is "not ported", not offered |
| Touch and hold per earbud: Assistant, Noise control, Volume, Spotify, Other (left or right action) | `touch_and_hold` (`TouchHold`, `TouchAction`) | "Other" is app-defined upstream; the page says Device Center cannot show what it does |
| Noise control cycle per earbud (Off, Ambient, Noise cancelling) | `noise_cycle` (`NoiseCycle`, `CycleSet`) | a side with no mode is refused (`OutOfRange`), the mock shows that refusal |
| About: Model, Firmware | `model`, `firmware` | no serial, codec or "verified" row: not in `dc-api` |
| Forget This Device | `DeviceManager::forget` (m2-app) | the approved dialog, unchanged |

**Not shown, because `dc-api` has nothing for it:** Find My Buds (`fmg_ring_while_wearing` is off
and no request exists), an Ear Detection setting (wear is read-only), charging state, battery
notifications, codec, multipoint, paired hosts, firmware update, lighting, adaptive noise control,
ambient voice focus.

**States the panel reaches** (every one has a screenshot): live; snapshot; stale; reconnecting; not
connected; connecting; control channel in use (`ReadError::ControlChannelBusy`); Galaxy Buds2 whose
layout is not ported (every reading `Unsupported` with "Galaxy Buds2 support is not ported yet");
right bud in the case; both in the closed case; right bud not reported; case not reported; a low
bud; a firmware that lacks some readings ("Not reported by this firmware": one earbud, custom
ambient, sidetone; `Field::NotInRevision`); "the earbuds did not answer" (the Galaxy session has no per-setting read: when the 0x61 extended status goes unanswered, `NoReply` marks every status-only reading, that is level, EQ, balance, voice detection and wait, one earbud, sidetone, double tap, custom ambient and the cycle; readings a push already delivered keep their values: battery, wear, firmware, noise control, ambient level, touch lock, touch and hold); "paired, not connected, nothing read this run" (no last-seen time, every value "—"; dc-api has no persistence, so values from "yesterday" can never exist; the stale variant is only for a drop earlier in this run, with a same-day time); values the earbuds report outside our tables ("Unrecognised value (n)" for mode, equalizer, wait, touch action and wear, and "Out of range (n)" for a level and balance, `ReadError::InvalidValue`: no option is on, the value is named, and the control stays writable only where dc-api allows it); firmware not reported yet (`NotReported` until the 0x68 push); and for each control type (mode segment, level segment, slider, preset, switch, touch and hold, cycle chips, custom ambient set) pending and not confirmed. A reading with no value disables its control, as dc-api would refuse the write with `StateUnknown`; this includes an out-of-range balance, which is drawn like the out-of-range level ("—", the reason, no slider). While a write waits, every control on the page is disabled (segments, presets, chips, toggles, sliders, the mode buttons), so `WritePending` is unreachable. Two no-answer variants are drawn: one where battery, wear, firmware, noise control, ambient level, touch lock and touch and hold have already arrived by push, and the rarer one where only battery and wear have, so mode, touch lock and touch and hold also read "The earbuds did not answer" until a push arrives (ambient level is shown only in Ambient Sound mode). Writes follow rule A5: the confirmed value stays on screen,
the setting shows pending, and "did not confirm" lists on Home (G18's placeholder is replaced by
a value label in the mock; the app needs the same labels). "Still <value>" always comes from the snapshot's `shown()` value at render time, never from a label captured when the write began: a report that differs from the request makes the reading `Confirmed(reported)`.

**What a write can end as, and what is drawn.** Confirmed; not confirmed (report differs or 5 s pass); or refused by dc-api before any byte is sent (`FeatureNotOnModel`, `InvalidValue`, `NotSupported`, `StateUnknown`, `WritePending`, `ControlChannelBusy`, `NotConnected`). The earbuds never refuse (the 0x42 ACK carries no value), so the mock has no "the device refused" state. The page only offers values in the model's range, so `InvalidValue` cannot be reached. Controls are disabled while a write waits (so `WritePending` is not reachable) and while the link or a reading is not usable (`StateUnknown`, `NotConnected`). The one refusal drawn is Device Center's own rule: a noise control cycle with an empty side (`OutOfRange`), worded "Each earbud needs at least one mode. Device Center did not send this change." A `ControlChannelBusy` or `NotConnected` race on a click turns the page into the states above.

**Noise control cycle** is a multi-select, so it is drawn as per-earbud toggle chips (Off, Ambient Sound, Noise Cancelling), not a segmented control. **Touch and hold "Other"** is two dc-api values: the left earbud offers "Other (left action)" (`OtherLeft`, raw 5) and the right "Other (right action)" (`OtherRight`, raw 6). dc-api accepts either on either side; a cross-reported value is drawn with the other side's label.

### 4.2 Add device (in-app pairing)

Linux (BlueZ) first; the copy names no OS.

Flow and states (panel: Add device > State; click-through works with "Paired with this computer: No"):

1. **Open.** Sidebar "Add device" (now active). Scanning starts; the page says "Nearby · scanning"
   and that scanning stops when you leave the page.
2. **No adapter state.** "Bluetooth is off", "No Bluetooth adapter found", "The Bluetooth service is
   not running" (with the `ApiError::Transport` text). No scan is started. The page rescans by itself
   when the adapter appears or powers on. It has no button that changes system Bluetooth settings
   (open question 4).
3. **Scanning.** A list of devices **seen in this scan** (an RSSI reading or a discovery event
   during this scan; devices BlueZ merely remembers, or has paired and cannot see, are not listed,
   see I8 below). Each row: name, a label, a button. **Before pairing, every label is a hint from
   the name, never a fact**, because dc-api's matchers need more than an unpaired device usually
   exposes: `match_galaxy` needs both Galaxy UUIDs, and `match_device` needs a Sony UUID and a
   modalias. So today's `Kind::of` on a scan result returns "not recognised" or `NeedsModalias`.
   - **Likely <model>** (own tag style, not the green "Supported"): the name matches a model in
     dc-api's table, for Galaxy as well as Sony. Sub line: "From its name only. Confirmed as <model>,
     or not, once it is paired." Button "Pair". If that model's controls are not ported (Galaxy Buds2
     and the other Galaxy models), the sub line says so and the button is "Pair as audio".
   - **Not recognised**: the name matches nothing. Button "Pair as audio".
   - **"Supported" is shown only after pairing**, once `Kind::of` runs on the paired device and the
     model match succeeds (step 7). Rows and the success page say "Untested on hardware" until
     `docs/devices.md` says Verified (rule E2, the house word is "Untested").
   - A device already paired shows "Paired" and an Open button, not Pair.
   - **Show all nearby:** the list shows audio-looking devices (class of device Audio/Video) by default. A "Show all nearby" button also lists other devices seen in this scan, labelled "Not an audio device"; "Show audio devices only" returns. Panel state: "Scanning, all nearby devices shown".
   - "Nothing found yet" is its own state, with a hint, not an empty box.
4. **Choose one and confirm.** Pairing is sensitive, so a dialog names Device, Model, Controls,
   Part ("Whole device") and Effect ("Pairs it with this computer, marks it trusted and connects it. You can unpair it later."), in
   one fixed, platform-neutral sentence that becomes a `PAIR_EFFECT` constant like `FORGET_EFFECT`.
   Model reads "Likely <model> (from its name)" and Controls "Only if it is confirmed as that model once paired. Untested on hardware." Cancel or Pair (Pair as Audio for a model with no controls).
5. **Pairing in progress.** The hero with a progress list ("Found", "Pairing with this computer...",
   "Connecting to read battery and settings"). Cancel is always there. Stops by itself after 60
   seconds (our timer, open question 7).
6. **Passkey, when the OS asks.** One dialog per request, never shown unless asked:
   compare a six digit code ("Does this code match?" They match / They don't match);
   type a code (PIN or passkey, with Sony's documented 0000 hint on a Sony headset only; the XM5 guide says to enter 0000 if asked);
   type a code on the device (the code shown, Cancel only). The code is never logged.
7. **Success.** "Paired", then "Recognised as <model>" with "Controls are untested on hardware" once the model match succeeds, with the device in the sidebar and a primary "Open <device>" that opens
   its page (it then shows "Connecting..." until the first reading). Not shown as connected before it is.
7b. **Paired, model not decided or not supported.** Three outcomes, none shown as final before dc-api has decided:
   - **Checking the model...** while matching waits (`NeedsModalias`: Sony UUIDs present, modalias not delivered yet; dc-api re-checks on every device event). Shows no controls until it resolves. Galaxy (`match_galaxy`, UUIDs only) is decided once its UUIDs are known. Right after pairing BlueZ may not have
     the service list yet, and dc-api then says "not recognised" too early, so for every device this state lasts until
     BlueZ reports `ServicesResolved` (bluer 0.17.4 `Device::is_services_resolved`) and the match is decided.
   - **Matches no supported model:** a definite no-match. Audio-only, no controls.
   - **Model information not reported:** still waiting 15 seconds after pairing succeeded (an app timer; dc-api never
     decides this on its own). It says so and does not claim a mismatch. Audio-only, no controls. If the model resolves
     later, the page updates to "Recognised as <model>" or "Matches no supported model".
8. **Failure**, each with a banner, the reason and what to do, and Try again / Back:
   - **Timed out**: "did not finish pairing within 60 seconds".
   - **Rejected**: "refused the pairing, or did not accept the code it was given".
   - **You said the codes did not match**: our own agent rejection ("They don't match") is its own state, not the device refusing. It maps to `Cancelled` with a reason, not to `Rejected`.
   - **Could not reach**: "may be switched off, out of range or not in pairing mode. Device
     Center cannot tell which." BlueZ reports one error (`ConnectionAttemptFailed`) for all three, so the
     app never claims "not in pairing mode" as fact.
   - Each failure shows a pairing-mode tip keyed by **model**, with its source, below.
9. **Cancel.** Back to the list with "Pairing cancelled. <device> was not paired." Cancel stops the
   attempt and removes a half-made bond (section 5.4).
10. **Remove or unpair.** Already covered: the approved Forget row and dialog
   (`DeviceManager::forget`, "Unpaired from this computer only"). No second flow. The pairing
   dialog says "You can unpair it later" and means that.

**Pairing-mode tips** (derived-doc: public manufacturer pages, read 2026-11-30; keyed by model
because the steps differ, for example the WH-1000XM4 hold is about 7 seconds and the WH-1000XM5
about 5):

| Model | Tip | Source |
| --- | --- | --- |
| Galaxy Buds Pro | Put both earbuds in your ears. Touch and hold both touchpads for a few seconds until they enter pairing mode. | Samsung support, "How to connect your Samsung Galaxy earbuds", <https://www.samsung.com/us/support/answer/ANS10001319/> |
| Sony WH-1000XM5 | No pairing information: turning it on starts pairing mode. Otherwise hold the power button about 5 seconds until the blue indicator flashes twice in a row, repeatedly, and a voice says "Pairing". Pairing mode ends after 5 minutes. Passkey 0000 if asked. | Sony help guide, <https://helpguide.sony.net/mdr/wh1000xm5/v1/en/contents/TP1000534541.html> |
| Sony WH-1000XM4 | Same, hold the power button about 7 seconds; voice says "Bluetooth pairing"; 5 minutes. Passkey 0000 if asked. | Sony help guide, <https://helpguide.sony.net/mdr/wh1000xm4/v1/en/contents/TP0002752780.html> |
| any other | "Check the device's manual for how to start pairing mode." | none claimed |

The Samsung UK page covers Buds and Buds+ (not the Pro) and says 3 minutes, so it is not cited for
the Pro. No duration is claimed for the Buds Pro. Only the XM5 tip is drawn in the mock (the XM4 is
already paired there); the XM4 row is the table's.

## 5. What pairing needs (interface requests, rule C8)

Today `Transport` has `paired_devices`, `open`, `forget`, `events`. `DeviceManager` has `forget`.
Nothing scans or pairs. Proposed, all additive, to file in `docs/interface-requests.md`:

### 5.1 `dc-transport`

- `adapter_state() -> AdapterState { NoAdapter, PoweredOff, Ready }` and a `TransportEvent` for
  changes. Each empty state maps to one signal: "service not running" is the bus name `org.bluez`
  not being owned (`ServiceUnknown`); "off" is `Adapter1.Powered = false`, which includes an rfkill
  block (BlueZ `PowerState` "off-blocked"); "no adapter" is no `Adapter1` object.
- `scan() -> ScanSession`: a bounded stream of `ScanEvent { Found(Nearby), Changed(Nearby),
  Gone(BtAddr) }`. Dropping or cancelling it stops discovery (rule D4). `Nearby` carries address (inside
  the crates only), name, class if known, UUIDs, modalias if known, paired flag, and **RSSI or a
  "seen in this scan" flag**. `bluer`'s `discover_devices` first emits every device BlueZ already
  knows, including ones out of range and ones already paired, and discovery is shared with other
  clients, so a `Nearby` row is listed only once it has an RSSI or a discovery event from this scan;
  a `Gone` rule removes it when it stops being seen. The scan sets the discovery filter to
  `transport: BrEdr`, or dual-mode buds also appear as LE entries with a random address.
- `pair(addr) -> PairSession`: events `PairEvent::Prompt(Prompt)` and `PairEvent::Done(Result<(),
  PairError>)`; methods `answer(Answer)` and `cancel()`. `Prompt` is `ConfirmNumber { passkey }`,
  `EnterCode { kind: Pin | Passkey }`, `ShowCode { code, entered }`; `Answer` is
  `Yes | No | Code(String)`.
- `PairError`: `TimedOut`, `Rejected`, `NotReached`, `AlreadyPaired`, `Cancelled`, `Busy`,
  `Transport(String)`.
- Linux (`bluer`/BlueZ over D-Bus): `Adapter1.StartDiscovery` / `StopDiscovery` (shared between
  clients; filter with `SetDiscoveryFilter`), `Adapter1.Powered` and `Discovering`; `Device1.Pair`
  with an `Agent1` registered for the session (Pair fails if no agent exists), `Device1.CancelPairing`,
  `Device1.Paired` and `Bonded`, `Adapter1.RemoveDevice` for forgetting.
  Agent callbacks to prompts: `RequestConfirmation` to `ConfirmNumber`; `RequestPasskey` and
  `RequestPinCode` to `EnterCode`; `DisplayPasskey` and `DisplayPinCode` to `ShowCode`;
  `RequestAuthorization` and `AuthorizeService` are rejected by our agent (they are for incoming requests, never for a pairing we start), so `Prompt` has no `Authorize` variant; `Cancel` ends the prompt. Our own "They don't match" answer is `Answer::No`, and the resulting `AuthenticationRejected` is reported as `Cancelled { reason: UserRejectedCode }`, not as the device refusing. `Pair` errors: `AuthenticationTimeout` to
  `TimedOut`; `AuthenticationRejected` and `AuthenticationFailed` to `Rejected`;
  `AuthenticationCanceled` to `Cancelled` when we cancelled, else `Rejected`; `ConnectionAttemptFailed` to
  `NotReached`; `AlreadyExists` to `AlreadyPaired`; `Failed` and `InProgress` to `Transport` or `Busy`.
- Windows (later): `DeviceWatcher` for scan; `DeviceInformationCustomPairing.PairAsync` with the
  `PairingRequested` event (confirm, display, provide PIN) for pair; `DeviceInformationPairing.UnpairAsync`
  for forget. macOS (later): `IOBluetoothDeviceInquiry` for scan; `IOBluetoothDevicePair` with its delegate
  callbacks for pair and `stop` for cancel. Neither OS needs more than the same four calls and the
  same `Prompt` and `Answer` types. The Windows pairing class was read at the URL below; the macOS
  and Windows unpair names are from memory and must be checked before building (the Apple page did
  not load for this read).

### 5.2 `dc-api`

- `DeviceManager::scan() -> Scan`: a bounded stream of `Nearby` rows, each with a `Hint` (below)
  and `paired: Option<DeviceId>`. No address leaves the crate. **A scan row never carries
  `Supported`:** `Kind::of` needs the Galaxy UUID pair or a Sony UUID plus modalias, which an
  unpaired device rarely exposes.
- **New, dc-protocol (interface request): `likely_model_by_name(name: &str) -> Option<Hint>`**, a
  pure, name-only matcher over the Galaxy and Sony model tables. `Hint { model, ported: bool }`;
  the UI draws it as "Likely <model>" and, if `ported` is false, "controls not ported yet". It is a
  hint, never a `Kind`, and must not feed any code path that opens a device. Its expected values need
  provenance (rule A6): the names come from the same upstream model tables the matchers use.
- After pairing, `Kind::of` runs on the paired device (UUIDs and modalias are known then). Only a
  successful match produces "Recognised as <model>" and `Supported`; a miss produces the "paired,
  model not confirmed" state and an audio-only device.
- `DeviceManager::pair(&NearbyId, Confirmation) -> Pairing`: sensitive (rule A4), so it takes a
  `Confirmation` naming device, model, part and effect (`PAIR_EFFECT`). `Pairing` streams
  `Progress`, `Prompt` and the final `Result<DeviceId, PairError>`; `answer()` and `cancel()`.
  The 60 s timer lives here.
- `ApiError` and `ReadError` gain nothing; `PairError` is new and typed, each variant with the
  user-facing sentences shown in the mock.
- On success the manager lists the device (the existing listing path) and the app opens its page.

### 5.3 `dc-app`

The Add device page, the three prompt dialogs and the confirm dialog. Everything async goes through tickets or
streams; the UI thread never blocks (rule D1).

### 5.4 Cancel and half-made bonds

`cancel()` calls `CancelPairing` (or the OS equivalent). If the device became paired before the
cancel landed, the device was not paired before this attempt, and the user chose Cancel, it is removed again, so
"Cancelling ... removes anything half-paired" is true. A device that was already paired is never removed
by a pairing attempt or its cancel. Leaving the page during pairing cancels it (open question 12).

### 5.5 Privacy

Addresses never reach the UI or logs in full. Passkeys and PINs are never logged. Device names in
the list are shown to the user only; logs use the short hash (rule D7).

### 5.6 Sources (read 2026-11-30)

- BlueZ `org.bluez.Device`: <https://github.com/bluez/bluez/blob/master/doc/org.bluez.Device.rst>
- BlueZ `org.bluez.Agent`: <https://github.com/bluez/bluez/blob/master/doc/org.bluez.Agent.rst>
- BlueZ `org.bluez.Adapter`: <https://github.com/bluez/bluez/blob/master/doc/org.bluez.Adapter.rst>
- Windows `DeviceInformationCustomPairing`: <https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceinformationcustompairing>
- macOS `IOBluetoothDevicePair`: <https://developer.apple.com/documentation/iobluetooth/iobluetoothdevicepair> (page did not load; names unverified)

## 6. Tests the build will need (not written now)

Fixture-backed (rule E1): scan and pairing run against a recorded D-Bus-level fake with the
agent answering each prompt; cancellation stops promptly and leaves no bond (rule D4); every
`PairError` mapping has `derived-doc` provenance from the BlueZ page above. UI tests per state id in
`docs/m2-mock-checklist.md` style (`add.<state>.<theme>`, `galaxy.<state>.<theme>`).

## 7. Open questions for the owner

1. **Commute Buds.** (Review: relabel it as a model whose drawn controls exist, or mark it illustrative.) The existing mock device claims to be a Galaxy Buds Pro with controls
   `dc-api` does not have. Retire it, or relabel it as a model it can be (for example the Galaxy
   Buds Live, whose caps differ)? Recommend relabel; the new page is the Buds Pro contract.
2. **Level names.** Decided: numbers only, until an `observed` or `derived-doc` source gives names.
3. **Noise cancelling level** is shown only while Noise Cancelling is on (like the XM4's ambient
   slider). Show it always instead?
4. **Bluetooth off.** The page tells the user to turn it on in system settings. Do you want a
   "Turn on" button (it changes a system setting, so it would be confirmed)?
5. **Labels before pairing.** Decided (review C1): "Likely <model>" from the name for every match, Galaxy included; "Supported" only after pairing.
6. **Which devices to list.** Decided: audio-looking devices by default, with a "Show all nearby" button for the rest.
7. **Timeout.** 60 seconds, or other?
8. **Pair as audio.** Should Device Center pair devices it cannot control at all, or only link to
   the system settings for them?
9. **Trust and connect.** Decided: after pairing the app marks the device trusted and connects it; the confirm dialog says so.
10. **Part fact.** Decided: the pairing dialogs and the Forget dialog both name "Part: Whole device".
11. **Wording.** Decided: "Untested on hardware", as `docs/devices.md` says.
12. **Leaving during pairing** cancels it in the mock. Keep, or let it finish in the background?
13. **Touch and hold "Other".** Decided: per-side values (`OtherLeft` on the left, `OtherRight` on the right). Open: show it only when the device reports it?
14. **Sub pages.** Decided by the owner: four Galaxy sub pages plus About, as approved.
15. **Galaxy tone colour** (pink) and the new `.tag` pill style are additions to the visual language.
    Accept, or restyle?

## 8. How to review

Open `design/mock/index.html`. Panel sections "Galaxy Buds Pro" and "Add device" switch every
state; both themes and both window materials work. A URL hash sets a state directly, for example
`index.html#view=add&add=fail-timeout&theme=light`. The mock's `:NNN` line references in
`docs/m2-mock-gaps.md` predate this change and are now off by the added lines.
