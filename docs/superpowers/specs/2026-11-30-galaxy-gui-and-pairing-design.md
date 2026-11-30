# Galaxy Buds screens and in-app pairing: design

Status: **mock for approval, 2026-11-30.** Nothing here is built. The mock is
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
| Home, Needs attention | New rows for that device only: link lost, case not reported, control channel in use. The sidebar badge counts them. The existing "Commute Buds case" row is unchanged | truthful alerts for the new device |
| Add device page (`pageAdd`) | Replaced by the scan list and the flow (section 4.2). The old page drew "Running Band, supported", which `dc-api` cannot back | G12 closes with this change |
| `sw()` | A switch whose change was refused is not dimmed (only a waiting one is) | a refusal is not pending |
| `write()` | Records a label for the value being replaced (needed for "Still on ..." on settings that are not modes, gap G18), and a new panel option "Refuses the change" | Galaxy has many non-mode settings |
| `freshness()`, nav row, Home card | Extra wording for three link cases (connecting, control channel in use, model not ported) through optional fields; existing cases are unchanged | gap G8 states |
| `batteries()` | A part with no value shows a reason ("not reported", "not read", "not ported yet") instead of the fixed "not reported" | the reason differs |
| Mock panel | Scrolls when taller than the window; new sections for Galaxy and Add device; URL hash presets (`#theme=light&view=gbp&sub=g-sound&glink=stale`) for review | mock tooling, not part of the app |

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
| Touch and hold per earbud: Assistant, Noise control, Volume, Spotify, Other | `touch_and_hold` (`TouchHold`, `TouchAction`) | "Other" is app-defined upstream; the page says Device Center cannot show what it does |
| Noise control cycle per earbud (Off, Ambient, Noise cancelling) | `noise_cycle` (`NoiseCycle`, `CycleSet`) | a side with no mode is refused (`OutOfRange`), the mock shows that refusal |
| About: Model, Firmware | `model`, `firmware` | no serial, codec or "verified" row: not in `dc-api` |
| Forget This Device | `DeviceManager::forget` (m2-app) | the approved dialog, unchanged |

**Not shown, because `dc-api` has nothing for it:** Find My Buds (`fmg_ring_while_wearing` is off
and no request exists), an Ear Detection setting (wear is read-only), charging state, battery
notifications, codec, multipoint, paired hosts, firmware update, lighting, adaptive noise control,
ambient voice focus, ambient tone outside custom ambient.

**States the panel reaches** (every one has a screenshot): live; snapshot; stale; reconnecting; not
connected; connecting; control channel in use (`ReadError::ControlChannelBusy`); Galaxy Buds2 whose
layout is not ported (every reading `Unsupported` with "Galaxy Buds2 support is not ported yet");
right bud in the case; both in the closed case; right bud not reported; case not reported; a low
bud; a firmware that lacks some readings ("Not reported by this firmware": one earbud, custom
ambient, sidetone; `Field::NotInRevision`); an equalizer with no reply; and for each control type
(mode segment, level segment, slider, preset, switch, touch and hold, cycle, custom ambient set)
pending, not confirmed and refused. Writes follow rule A5: the confirmed value stays on screen,
the setting shows pending, and "did not confirm" lists on Home (G18's placeholder is replaced by
a value label in the mock; the app needs the same labels).

### 4.2 Add device (in-app pairing)

Linux (BlueZ) first; the copy names no OS.

Flow and states (panel: Add device > State; click-through works with "Paired with this computer: No"):

1. **Open.** Sidebar "Add device" (now active). Scanning starts; the page says "Nearby · scanning"
   and that scanning stops when you leave the page.
2. **No adapter state.** "Bluetooth is off", "No Bluetooth adapter found", "The Bluetooth service is
   not running" (with the `ApiError::Transport` text). No scan is started. The page rescans by itself
   when the adapter appears or powers on. It has no button that changes system Bluetooth settings
   (open question 4).
3. **Scanning.** A list of nearby devices. Each row: name, a label from the model table, and a
   button. Labels, from `dc-api`'s `Kind`:
   - **Supported**: a ported model (Galaxy Buds Pro; Sony v1 and v2 models). Rows say
     "not yet verified on hardware" until `docs/devices.md` says Verified (rule E2).
   - **Likely supported**: matched by name, confirmed once paired. Sony models are matched by
     modalias (`NeedsModalias`), which BlueZ may not expose for an unpaired device (open question 5).
   - **Not supported yet**: recognised, not ported (Galaxy Buds2 and the other 11 Galaxy models).
     Button "Pair as audio".
   - **Not recognised**: "No controls for this model yet". Button "Pair as audio".
   - A device already paired shows "Paired" and an Open button, not Pair.
   - "Nothing found yet" is its own state, with a hint, not an empty box.
4. **Choose one and confirm.** Pairing is sensitive, so a dialog names Device, Model, Controls,
   Part ("Whole device") and Effect ("Pairs it with this computer. You can unpair it later."), in
   one fixed, platform-neutral sentence that becomes a `PAIR_EFFECT` constant like `FORGET_EFFECT`.
   Cancel or Pair (Pair as Audio for the two lower labels).
5. **Pairing in progress.** The hero with a progress list ("Found", "Pairing with this computer...",
   "Connecting to read battery and settings"). Cancel is always there. Stops by itself after 60
   seconds (our timer, open question 7).
6. **Passkey, when the OS asks.** One dialog per request, never shown unless asked:
   compare a six digit code ("Does this code match?" They match / They don't match);
   type a code (PIN or passkey, with Sony's documented 0000 hint on a Sony headset only);
   type a code on the device (the code shown, Cancel only). The code is never logged.
7. **Success.** "Paired" with the device in the sidebar and a primary "Open <device>" that opens
   its page (it then shows "Connecting..." until the first reading). Not shown as connected before it is.
8. **Failure**, each with a banner, the reason and what to do, and Try again / Back:
   - **Timed out**: "did not finish pairing within 60 seconds".
   - **Rejected**: "refused the pairing, or did not accept the code".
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
| Sony WH-1000XM5 | No pairing information: turning it on starts pairing mode. Otherwise hold the power button about 5 seconds until the blue indicator flashes twice in a row, repeatedly, and a voice says "Pairing". Pairing mode ends after 5 minutes. | Sony help guide, <https://helpguide.sony.net/mdr/wh1000xm5/v1/en/contents/TP1000534541.html> |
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
  changes.
- `scan() -> ScanSession`: a bounded stream of `ScanEvent { Found(Nearby), Changed(Nearby),
  Gone(BtAddr) }`. Dropping or cancelling it stops discovery (rule D4). `Nearby` carries address (inside
  the crates only), name, class if known, UUIDs, modalias if known, paired flag.
- `pair(addr) -> PairSession`: events `PairEvent::Prompt(Prompt)` and `PairEvent::Done(Result<(),
  PairError>)`; methods `answer(Answer)` and `cancel()`. `Prompt` is `ConfirmNumber { passkey }`,
  `EnterCode { kind: Pin | Passkey }`, `ShowCode { code, entered }`, `Authorize`; `Answer` is
  `Yes | No | Code(String)`.
- `PairError`: `TimedOut`, `Rejected`, `NotReached`, `AlreadyPaired`, `Cancelled`, `Busy`,
  `Transport(String)`.
- Linux (`bluer`/BlueZ over D-Bus): `Adapter1.StartDiscovery` / `StopDiscovery` (shared between
  clients; filter with `SetDiscoveryFilter`), `Adapter1.Powered` and `Discovering`; `Device1.Pair`
  with an `Agent1` registered for the session (Pair fails if no agent exists), `Device1.CancelPairing`,
  `Device1.Paired` and `Bonded`, `Adapter1.RemoveDevice` for forgetting.
  Agent callbacks to prompts: `RequestConfirmation` to `ConfirmNumber`; `RequestPasskey` and
  `RequestPinCode` to `EnterCode`; `DisplayPasskey` and `DisplayPinCode` to `ShowCode`;
  `RequestAuthorization` to `Authorize`; `Cancel` ends the prompt. `Pair` errors: `AuthenticationTimeout` to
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

- `DeviceManager::scan() -> Scan`: a bounded stream of `Nearby` rows with a `Support` label built
  from the model table (`Kind`): `Supported { model, verified }`, `Likely { model }`,
  `NotPorted { model }`, `NotRecognised`, plus `paired: Option<DeviceId>`. No address leaves the crate.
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

1. **Commute Buds.** The existing mock device claims to be a Galaxy Buds Pro with controls
   `dc-api` does not have. Retire it, or relabel it as a model it can be (for example the Galaxy
   Buds Live, whose caps differ)? Recommend relabel; the new page is the Buds Pro contract.
2. **Level names.** Noise cancelling level 0 and 1 and ambient 0 to 3 have no names in `dc-api`.
   Keep numbers, or take names from upstream or hardware?
3. **Noise cancelling level** is shown only while Noise Cancelling is on (like the XM4's ambient
   slider). Show it always instead?
4. **Bluetooth off.** The page tells the user to turn it on in system settings. Do you want a
   "Turn on" button (it changes a system setting, so it would be confirmed)?
5. **Labels before pairing.** BlueZ may not expose UUIDs or modalias for an unpaired device. Is
   "Likely supported" (by name) acceptable, or show only "Not yet known" until paired?
6. **Which devices to list.** The mock lists every audio-looking device. Hide others, or add a
   "Show all nearby devices" switch?
7. **Timeout.** 60 seconds, or other?
8. **Pair as audio.** Should Device Center pair devices it cannot control at all, or only link to
   the system settings for them?
9. **Trust and connect.** After pairing, mark trusted and connect for the audio profile, or leave it to the user?
10. **Part fact.** The confirm dialogs name "Part: Whole device", as rule A4 says. The approved
    Forget dialog has no Part line (G38c). Add it there too?
11. **"Not yet verified"** on Supported rows: right wording, given brands.md says Untested?
12. **Leaving during pairing** cancels it in the mock. Keep, or let it finish in the background?
13. **Touch and hold "Other".** Offer it as a choice, or only show it when the device reports it?
14. **Sub pages.** Four Galaxy sub pages (Noise Control, Sound, Ambient Sound, Controls) plus About.
    Fewer, larger pages?
15. **Galaxy tone colour** (pink) and the new `.tag` pill style are additions to the visual language.
    Accept, or restyle?

## 8. How to review

Open `design/mock/index.html`. Panel sections "Galaxy Buds Pro" and "Add device" switch every
state; both themes and both window materials work. A URL hash sets a state directly, for example
`index.html#view=add&add=fail-timeout&theme=light`. The mock's `:NNN` line references in
`docs/m2-mock-gaps.md` predate this change and are now off by the added lines.
