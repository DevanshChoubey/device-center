# `dcx --json`

`dcx list`, `dcx status <device>` and `dcx watch <device>` print JSON with `--json`. Messages and errors
go to stderr, and the exit codes are the same as without it.

- `list` prints `{"format": 1, "devices": [...]}`, without readings.
- `status` prints `{"format": 1, "device": {...}}`.
- `watch` prints the same object as `status` on one line, now and after every change. When the device is no
  longer paired it prints `{"format": 1, "removed": "<id>"}` and ends.

`dcx batteries` prints the batteries of every wireless device ([below](#batteries)); with `--watch --json`, the
same object on one line, now and after every change.

`dcx input` prints mice and keyboards on USB with their settings ([below](#settings-of-mice-and-keyboards)).

`format` changes when something that exists is renamed, removed or changes meaning. New readings, words and
fields can appear without it, so ignore what you do not know.

## A device

| Field | Meaning |
| --- | --- |
| `id` | An id for this computer, which `dcx` accepts as `<device>`. It is not the Bluetooth address, which is never printed |
| `name`, `model` | Text, left out when not known |
| `identified` | `false` while the system has not read what identifies the device: its model is not known yet, which is not the same as not recognised. Left out otherwise |
| `maker` | `sony`, `samsung`, `google`, `nothing`, `soundcore`, `bose`, `oneplus`, `realme`, `cambridge-audio`, `xiaomi`, `sennheiser`, `apple`, `edifier`, `oppo`, `dizo`, `vivo`, `iqoo`, `huawei`, `honor`, `jbl`, `jabra`, `soundpeats`, `truefree`, `earfun`, `1more`, `technics`, `moondrop`, `motorola`, `baseus`, left out when not known |
| `kind` | `headphones`, `earbuds`, `watch`, `band`, `ring`, `mic`, `other`, left out when not known |
| `link` | `state` is `connecting`, `connected`, `not-responding`, `reconnecting`, `lost` or `not-connected`. `at_ms` is since when, or when it was last heard |
| `readings` | Every reading the device can have, by name |

All times are milliseconds since 1970 (UTC).

## A reading

`state` says what the reading is. Check it before you use `value`.

| `state` | Other fields | Meaning |
| --- | --- | --- |
| `live` | `value`, `at_ms` | The device sent it at that time |
| `read` | `value`, `at_ms` | It was asked for and answered at that time |
| `stale` | `value`, `at_ms` | The last known value. It has not been current since that time |
| `unsupported` | `reason` | Not available on this device |
| `error` | `error`, `message` | There is no value. `error` is a fixed word such as `not-connected`, `not-read-yet`, `not-reported`, `control-channel-busy`, `held-by-system` (the computer's own Bluetooth service holds the channel), `connection-refused` (by the device) or `app-not-running` (`dcx batteries --passive` only) |

A setting that is being changed also has `change`, with `requested` and a `state` of `pending` or
`not-confirmed`. `value` is still the last one the device confirmed.

A code this version does not know is `{"unknown": <code>}`.

```json
{
  "battery_left": { "state": "live", "at_ms": 1796432513492, "value": { "percent": 87, "charging": false } },
  "battery_case": { "state": "error", "error": "not-reported", "message": "the device did not report this part" }
}
```

## Batteries

`dcx batteries --json` prints `{"format": 1, "devices": [...], "system": {"state": "listed"}}`: the devices this app runs over Bluetooth, then
the other wireless devices (mouse, keyboard, headset, game controller) that the system or a headset's own
dongle reports, and the mice and keyboards this app reads over USB. A device this app runs is not listed a second time.

| Field | Meaning |
| --- | --- |
| `id` | An opaque id for this computer. It holds no serial number and no address. `dcx` accepts it as `<device>` only when `source` is `bluetooth` |
| `name` | Text, left out when not known |
| `kind` | `mouse`, `keyboard`, `headset`, `game-controller`, `tablet`, `stylus`, `speaker`, `phone` or `other`. With `source` `bluetooth`, the kinds of [a device](#a-device), left out when not known |
| `source` | `bluetooth` (this app's own connection), `system` (the operating system), `headset-dongle`, `input-device` (a mouse or keyboard, by its own receiver or cable) or `game-controller` (one this app reads itself, on Windows and macOS; on Linux they are `system`) |
| `link` | As in [a device](#a-device). `not-connected`: the device is gone. `lost`, for `system`: the system stopped answering, so whether the device is there is not known. In both its values are `stale` |
| `may_be_off` | `true` on a `headset-dongle` whose base does not say whether its headset is on: the values may be from when it last was. The same for a `game-controller` whose receiver may answer for a controller that is off. Left out otherwise |
| `parts` | One entry per battery: `part` (`single`, `left`, `right`, `case`, or `earbud_1` and `earbud_2` where the earbuds do not say which ear is which) and `reading`, [a reading](#a-reading) |
| `noise` | [A reading](#a-reading) of the noise control mode, with `source` `bluetooth` only: `noise-cancelling`, `ambient`, `transparency`, `adaptive`, `wind` or `off`. It is the mode the device reported, never one being changed to. Left out when the model has none, and in a mode none of the words fits |

The makers' own names are kept: `ambient` is what Sony, Samsung, JBL and Edifier call ambient sound, `transparency` what the others call
transparency, awareness or hear-through (Bose: the mode Aware). Every level of noise cancelling is `noise-cancelling`. Left out: JBL's
TalkThru, Bose's Immersion and the modes a user made, "not right now" on the Pixel Buds, and any code this version does not know.

The `value` of a battery has **either** `percent` (0 to 100) **or** `level`, and `charging` where the device says.
`level` is `critical`, `low`, `normal`, `high` or `full`: such a device says only that word, so there is no
percentage, and none should be made up from it. A battery whose level is not known is an `error`
(`not-reported`), never 0.

The Linux driver of a PlayStation controller starts at 100% until the controller's first report. Its charging state is
unknown until then, and a level with an unknown charging state is `not-reported`. If the system passes that 100% on with
a charging state, it looks the same as a real one, so 100% just after the controller connects may be wrong. Not
tested on hardware.

`system` beside `devices` says whether the system's list of other devices could be read: `state`, and a `message` for people
unless the list is complete. It is left out with `--replay`. States can be added; take one you do not know as "not complete".

| `state` | Meaning |
| --- | --- |
| `listed` | It was read. No other devices in `devices` means there are none |
| `not-read-yet` | The first answer is not there yet (`--watch`) |
| `without-service` | The system's battery service (UPower) is missing. The kernel's list is used, and some Bluetooth devices may be missing |
| `service-missing` | The battery service is missing and there is no other list |
| `not-answering` | The battery service did not answer. Its devices are the last known, `stale` |
| `not-on-this-system` | Not available yet on Windows and macOS. Game controllers are in `devices` all the same: this app reads them itself |

An empty list with `state` `listed` means there is no such device. When the other devices cannot be read
(no system service, or a system this is not available on yet: Windows and macOS), stderr says so and only this
app's own devices are listed; without Bluetooth, only the other ones. When neither can be read, the exit code
is 1 and nothing is printed. With `--watch`, a value that is read again unchanged from the system is not
printed again.

### Game controllers

`kind` `game-controller`: only the battery is read ([controller-id-audit.md](controller-id-audit.md)). On Linux they come from the system. On Windows and
macOS their `source` is `game-controller`, and they are looked at once a minute. One that is there and does not tell its level is `connected` with an
`unsupported` reading whose `reason` says why: for example a PlayStation controller on Bluetooth that no game has switched to its full reports.
One that says nothing is not listed, or `not-connected` with `stale` values if it was there before. On Windows an Xbox controller on its cable is not listed: Windows gives no level for it then.

### Mice and keyboards on USB

`source` `input-device`: a listed mouse or keyboard (`docs/input-id-audit.md`), asked by its receiver or cable, or a Logitech one by Bluetooth. On Linux, Windows and macOS.
Asking for the battery changes nothing on it; for its settings see [below](#settings-of-mice-and-keyboards). One receiver can give two entries, a keyboard and a mouse, and a `name` can be a family's, such
as `MonsGeek or Akko keyboard`.

| What it is | `link` | the battery's `reading` |
| --- | --- | --- |
| On | `connected` | `read`, or the error `not-reported` or `invalid-value` |
| Asleep, switched off or out of reach | `not-connected` | `stale` with the level from before, else the error `not-connected` |
| Unplugged | `not-connected` | the same |
| Plugged in, no usable answer | `not-connected` | `stale` with the level from before, else the error `no-reply` |
| The system does not let this user open it | `connected` | `unsupported`, with what to do as `reason` |

A device that is plugged in by its cable and whose receiver is plugged in too is listed once, by the one that reaches it. So is a Logitech device that is off at its receiver and connected by Bluetooth.

A device is asked every 5 minutes, or every minute while it is asleep or gives no answer.

The system's own list may have the same mouse or keyboard. On Linux the kernel says which device an entry belongs to where it runs a
Logitech receiver itself (by the slot of the receiver), or has the battery of a device on its cable: that alone counts then, whatever the
system calls the device. Where the kernel reads the battery of a receiver's devices, the entry is `input-device` with the system's level.
Elsewhere an entry is taken for it only when both have the same name and kind (the system may also not know the kind), and there is
exactly one of each. Then it is listed once: as `input-device`, or as `system` while this app has no current level, the system has one,
and the device has not said that it is asleep. Otherwise both are listed.

### `--passive`

For a program that runs all the time beside the app, such as a widget. `dcx batteries --passive`, with or without
`--watch` and `--json`, never opens a device's control channel, so it is never in the app's way.

- While Device Center runs, the devices are the app's, as without `--passive`.
- While it does not, a device of ours has only what the system knows: its link, and a battery the system itself reports, as the
  part `single`, beside the parts the model has. What only the app can read is the error `app-not-running`; no old value is shown.
- A headset on a USB dongle (`source` `headset-dongle`) is asked over its dongle only while Device Center runs. While it does not, the
  dongle is not opened: the headset has the level the system itself reports, or the error `app-not-running`, and its `link` is
  the dongle's.
- A mouse or keyboard on USB (`source` `input-device`) is asked only while Device Center runs, as a headset dongle is. While it
  does not, nothing is opened: it has the error `app-not-running`, unless the system lists it with a level (see above). Of a Logitech
  receiver that the kernel runs, only the system's entries are listed then.
- With `--watch` it goes over by itself when the app starts and when it closes. The stream does not end, and a device keeps
  its `id`. On Linux it sleeps until the app's socket or a battery changes, and looks for dongles, mice and keyboards once a minute; on Windows and macOS it looks for the app every 30 seconds.

```json
{ "part": "left", "reading": { "state": "error", "error": "app-not-running", "message": "only Device Center can read this, and it is not running" } }
```

### Sample

One device of each state (`crates/dc-api/tests/fixtures/batteries_sample.json`; made up, printed here on many
lines):

```json
{
  "format": 1,
  "devices": [
    {
      "id": "11111111111111111111111111111111", "name": "Studio Buds", "kind": "earbuds", "source": "bluetooth",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "left", "reading": { "state": "live", "at_ms": 1797900060000, "value": { "percent": 80, "charging": false } } },
        { "part": "right", "reading": { "state": "live", "at_ms": 1797900060000, "value": { "percent": 75, "charging": false } } },
        { "part": "case", "reading": { "state": "error", "error": "not-reported", "message": "the device did not report this part" } }
      ],
      "noise": { "state": "live", "at_ms": 1797900060000, "value": "noise-cancelling" }
    },
    {
      "id": "21212121212121212121212121212121", "name": "Desk Mouse", "kind": "mouse", "source": "system",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "single", "reading": { "state": "read", "at_ms": 1797900030000, "value": { "percent": 62, "charging": false } } }
      ]
    },
    {
      "id": "22222222222222222222222222222222", "name": "Desk Keyboard", "kind": "keyboard", "source": "system",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "single", "reading": { "state": "read", "at_ms": 1797900030000, "value": { "level": "low" } } }
      ]
    },
    {
      "id": "23232323232323232323232323232323", "name": "Sofa Controller", "kind": "game-controller", "source": "system",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "single", "reading": { "state": "read", "at_ms": 1797900030000, "value": { "percent": 35, "charging": true } } }
      ]
    },
    {
      "id": "24242424242424242424242424242424", "name": "Drawing Pen", "kind": "stylus", "source": "system",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "single", "reading": { "state": "error", "error": "not-reported", "message": "the device did not report this part" } }
      ]
    },
    {
      "id": "25252525252525252525252525252525", "name": "Travel Mouse", "kind": "mouse", "source": "system",
      "link": { "state": "not-connected", "at_ms": 1797900045000 },
      "parts": [
        { "part": "single", "reading": { "state": "stale", "at_ms": 1797900045000, "value": { "percent": 48, "charging": false } } }
      ]
    },
    {
      "id": "26262626262626262626262626262626", "name": "Game Headset", "kind": "headset", "source": "headset-dongle",
      "link": { "state": "connected", "at_ms": 1797900000000 },
      "parts": [
        { "part": "single", "reading": { "state": "read", "at_ms": 1797900030000, "value": { "percent": 90, "charging": false } } }
      ]
    }
  ],
  "system": { "state": "listed" }
}
```

## Updates

`dcx update check --json` asks GitHub once and prints one line:

```json
{"format": 1, "current": "0.1.20", "managed": false, "latest": "0.1.21", "newer": true,
 "page": "https://github.com/DevanshChoubey/device-center/releases/tag/v0.1.21"}
```

`current` is this `dcx`. `latest` is the newest published release, or `null` when GitHub's answer is a draft or a
pre-release. `newer` is whether `latest` is higher than `current`, and `page` is its release page then, else
`null`. `managed` is `true` where something else updates the program (Flatpak, a distribution's package):
nothing is asked then. A check that fails prints nothing on stdout and exits 1.

## Settings of mice and keyboards

`dcx input` reads and changes the settings of a mouse or keyboard on USB (`docs/input-id-audit.md`). On Linux, Windows and macOS.

- `dcx input list --json` prints `{"format": 1, "devices": [...]}`, without settings.
- `dcx input status <device> --json` prints `{"format": 1, "device": {...}}`.
- `dcx input set <device> <setting> <value> --json` prints `{"format": 1, "outcome": "confirmed", "device": {...}}`.
  `outcome` is `confirmed` only when the device was asked again and gave exactly the value that was asked for, else
  `not-confirmed`. When nothing was sent, nothing is printed but the reason on stderr.
  For the buttons of an ASUS mouse it can also be `not-stored` (added 2027-01-02): the button does it now, and the mouse did not
  say that it stored it. The exit code is then that of `not-confirmed`.

| Exit code | Meaning |
| --- | --- |
| 0 | Done. For `set`: confirmed |
| 1 | It failed: the device is asleep or unplugged, may not be opened, gave no answer, has no known settings, or the setting is read only |
| 2 | The command is wrong: no such device or setting, or a value the device does not take. stderr says which it takes |
| 3 | The device did not confirm the change |

`status` prints what is known also when it fails with 1. `settings` is then left out.

A device has the fields of an entry of [`dcx batteries`](#batteries), and those below. `parts` is empty for one without a
battery: `dcx input` lists it, `dcx batteries` does not. A battery that the system reads is the system's level here too.

| Field | Meaning |
| --- | --- |
| `state` | `on`, `off` (asleep, off or out of reach), `no-answer`, `no-access` (the system does not let this user open it), `unplugged`, `failed` or `not-read-yet` |
| `by` | `cable`, `receiver` or `bluetooth` |
| `keys` | [What its keys do](#keys), only in the answers of `keys` and `key` |
| `settings` | The settings it has, in the order they are shown. Empty when it has none that is known. Left out by `list`, and when they could not be read |
| `kept_settings` | Only for a mouse that takes all its settings in one block, when there is something to say of the saved copy: `put-back` (`dcx input put-settings-back`), `cut-off` (writing was broken off; also `keep-settings`), `cut-off-unknown` (broken off, and it holds something not written here: only `keep-settings`), `others-changed` (other settings differ from before too; `keep-settings` dismisses it) or `damaged` (the copy cannot be read: `keep-settings` moves it aside). Left out otherwise |
| `left_out` | A sentence on what a sister model has and is neither asked nor shown on this one. Left out when there is nothing |

Each of the `settings` has:

| Field | Meaning |
| --- | --- |
| `setting` | Its name, as `dcx input set` takes it |
| `key` | For `key-off`: `caps-lock`, `num-lock`, `scroll-lock`, `insert` or `windows` |
| `while` | For `lit-for`: `hands-away`, `hands-near` or `charging` |
| `timer` | For `sleep`: `lights-receiver`, `lights-bluetooth` (its lights go off), `deep-receiver` or `deep-bluetooth` (it sleeps) |
| `zone` | For `light` and `brightness`: `whole`, `logo`, `wheel`, `strip`, `keys`, `sides`, `below` or `dpi-lights` |
| `reading` | [A reading](#a-reading), with `change` when the last change was not confirmed |
| `takes` | The values it takes |
| `read_only` | Why it cannot be changed. Left out when it can |
| `not_tried` | `true` when the maker's own source or two separate ones say how to change it, and we know of nobody who tried it on this model. Left out otherwise |
| `effects_not_tried` | Of a `light` that somebody changed on this model: the effects we know of nobody who chose. Left out when there is none |
| `kept` | `false` when the device can forget a change once it is switched off or unplugged. Left out otherwise |
| `lights` | For `profile`: the colour of the light the device shows for each, such as `{"1": "white", "2": "red"}`. Left out when not known |

| `setting` | `value` | `takes` |
| --- | --- | --- |
| `dpi` | `x`, `y` | `min`, `max`, `step`, `stages` (1) |
| `dpi-stages` | `stages`, a list of `x`, `y`, and `active`, the one in use, from 1 | `min`, `max`, `step`, `stages` (the most it can have), `fewest_stages` (the same number where none can be added or removed) |
| `stage-colours` | The colour of each stage, a list such as `"#ff8000"` | `colours`: `true` |
| `dpi-shift`, `dpi-start` | The number of a stage, from 1: the one used while a button with `dpi-shift` is held, and the one the mouse begins with | `one_of` |
| `polling-rate` | Hz | `one_of`, or `min`, `max` and `step` |
| `sleep-after` | Seconds; 0 is never | the same |
| `sleep` | Seconds, for one `timer`; 0 is never | the same |
| `debounce` | Milliseconds | the same |
| `lift-off` | How high the mouse can be lifted before it stops: `low`, `medium` or `high`; on a mouse with a scale a number, in millimetres | `one_of`; or `min`, `max`, `step` |
| `straight-lines` | `true` or `false`: the mouse straightens what you move | `one_of` |
| `motion-sync` | `true` or `false`: the sensor reads in step with the reports to the computer | `one_of` |
| `ripple-control` | `true` or `false`: the mouse smooths small trembling at a high DPI | `one_of` |
| `profile` | Its number, from 1 | the same |
| `brightness` | Percent | the same |
| `layers` | How many layers its keys have. Read only | `one_of` or a range, without meaning |
| `layout-options` | The firmware's own number; what a bit means differs per model. Read only | the same |
| `wheel` | `steps`, `free`, or on some wheels `fine-steps` | `one_of` |
| `wheel-acceleration`, `smart-reel`, `arrow-swap` | `true` or `false` | `one_of` |
| `wheel-release` | How fast a turn must be to free the wheel, in quarter turns a second, or `"never"` | `one_of` |
| `wheel-force` | How strongly the wheel holds between its steps, in percent of the most it can | `min`, `max` and `step` |
| `keys-lit` | `true` or `false`: whether the light of an office keyboard is on at all, on one whose level cannot be chosen | `one_of` |
| `performance-mode` | `true`: the mouse reacts as fast as it can and uses more battery. `false`: it saves the battery | `one_of` |
| `key-light` | `"automatic"`, or a level: 0 is dark. Only read: `{"by_hand": 5}`, set with the keyboard's own keys, and `"switched-off"`, by another program | `one_of` |
| `wheel-stage` | The number of the wheel's stage, from 1. What each feels like is set in the maker's app | `one_of` |
| `scroll-reversed`, `thumb-wheel-reversed` | `true`: that wheel scrolls the other way round | `one_of` |
| `pointer-speed` | Percent of the usual speed | `min`, `max` and `step` |
| `fn-keys-first` | `true`: F1 to F12 are those keys without Fn. `false`: they do what is printed beside it | `one_of` |
| `key-off` | `true`: that `key` of an office keyboard does nothing | `one_of` |
| `key-system` | The systems the keys are for, a list such as `["Windows", "Linux"]` | `one_of`: each way of the keys as a list like that |
| `lit-for` | Seconds until the light of an office keyboard goes off by itself, for one `while` | `one_of` |
| `haptics` | How strongly the mouse shakes, in percent of the most it can; 0 is not at all | `one_of` |
| `rapid-all-the-way` | `true`: a key with rapid trigger goes on with it until it is let go all the way | `one_of` |
| `rotation` | How far the sensor is turned, in degrees; 0 is not turned | `min`, `max` and `step` |
| `dynamic-sensitivity` | `true`: the pointer goes further when the mouse is moved faster | `one_of` |
| `sensitivity-curve` | How it does that: `classic`, `natural` or `jump` | `one_of` |
| `receiver-lamp` | What the lamp of the receiver shows: `nothing`, `battery`, `low-battery`, `connection`, `polling-rate` or `dpi-stage` | `one_of` |
| `receiver-lamps` | The same of a receiver with three lamps: a list of three, from left to right | `one_of`, for each lamp |
| `screen-brightness` | How bright the small screen of a keyboard is, in percent | `min`, `max` and `step` |
| `dial` | What the dial of a keyboard does: `volume`, `tracks`, `screen`, `light`, `programs`, `zoom`, `within-track`, `scroll`, `scroll-sideways` | `one_of` |
| `typing-presses` | Whether a keyboard tells two presses apart as is best for typing | `one_of` |
| `dim-on-battery` | After how many seconds without a key the light gets darker while the keyboard runs on its battery, or `never` | `one_of` |
| `long-range` | Whether the radio of a mouse and its receiver reaches further | `one_of` |
| `crown-smooth` | `true`: the crown of a keyboard turns smoothly. `false`: in steps | `one_of` |
| `onboard-profiles` | `true`: the mouse's profiles decide its DPI and polling rate. `false`: the computer does, until the mouse is switched off | `one_of` |
| `light` | `effect` (`off`, `static`, `breathing`, `spectrum`, `wave`, `reactive`, `breathing-two`, `breathing-random`, `wave-back`, `starlight`, `ripple`, `other`, which has no name here, or `{"unknown": n}`; the last two cannot be set), and `colour` (`#rrggbb`), `second_colour` for `breathing-two`, and `speed` where the effect uses them and the device reports them | `effects`, `speeds`, the highest speed (0: it cannot be chosen), `with_speed`, the effects that have one, where it is not all, and `colours`, whether a colour can be chosen |

```json
{
  "setting": "polling-rate",
  "reading": { "state": "read", "at_ms": 1797900030000, "value": 500, "change": { "state": "not-confirmed", "requested": 1000 } },
  "takes": { "one_of": [125, 500, 1000] }
}
```

### Keys

- `dcx input screen <device> picture.png --json` waits for the release request before printing
  `{"format":1,"picture_sent":true,"release_sent":true,"can_confirm":false}`. With `--restore`
  in place of the path, `picture_sent` is false. The keyboard gives no display readback.
- `dcx input lights-all <colour|off|put-back> --json` prints one object for all devices, whether or not `--yes` is given:
  `{"format": 1, "asked": "#2f6bff", "sent": false, "kept_since": null, "error": null, "devices": [...]}`. `kept_since` is when the oldest light that can be put
  back was read before this command, in milliseconds since 1970. `error` says why the file of what the lights showed could not be read or written during the
  run. Each device has `id`, `name`, `plan` (`changes`, `tells`, `nothing-to-do` or `left-out`), `shows` (the colour it will report, `off`, or `null`), `can_be_put_back`,
  `changed_elsewhere` (only for `put-back`), `outcome` (`null` when nothing was tried, else `confirmed`, `nothing-to-do`, `refused`, `no-answer`, `not-confirmed`,
  `unplugged`, `sent` or `left-out`) and `text`, a sentence for people. A keyboard that never says which colours it has is `tells`, and then `sent`: that is not confirmed, and does not change the exit code. The exit code is 3 when a device that was sent something did not confirm it, or when
  `put-back --yes` left one as it is, and 1 when all is well but `error` is set.
  `put-back` leaves out a device whose lights something else changed since, also with `--yes`, until `--changed-elsewhere <device>` names it. A light that shows
  something that cannot be set again is only changed when `--no-way-back <device>` names its device. What was kept at another port or by another connection can be of
  a device that is here: `text` says so, and `--same-device <device>` with `put-back` says that it is the same one.
- `dcx input lights-all forget --json` names what would be given up: `{"format": 1, "asked": "forget", "forgotten": false, "devices": [...]}`, each with `id`,
  `name` and `had`. Only with `--yes` it is given up, for good; nothing is sent to a device.
- `dcx input keys <device> --json` prints `{"format": 1, "device": {...}}`, with `keys` in place of `settings`.
- `dcx input key <device> <key> <action> --json` changes one key, and `dcx input keys <device> restore --json` puts all of
  them back. Both print what `set` prints: `outcome` and `device`. The exit codes are the same.
- `dcx input depth <device> <key> <millimetres> --json` changes how far a magnetic key is pressed until it counts;
  `original` puts it and rapid trigger back. It prints the same.
  On the wired Q1 HE 8K with version 5, `all` refers to the profile default. When available, `keys.profile_depth`
  gives `at`, `min`, `max` and optionally `original` in hundredths of a millimetre.
  A per-key entry in `keys.depths` can include `inherited` with four booleans, `press`, `rapid`, `down` and `up`.
  Each true field follows the profile. With a matching backup, `original_inherited` gives its saved flags and
  `override_changed` includes changes in inheritance even when the effective depth stayed the same.
- `dcx input rapid-trigger <device> <key> on --json` turns rapid trigger of a magnetic key on or off. It prints the same.
- `dcx input colours <device>` prints text only; there is no JSON for the colours of single keys yet.
- `dcx input dead-zone <device> <key> <millimetres> --json` changes the dead zone at the bottom of a magnetic key, where `depths` has one: `letting_go` and `dead_zone` as `{"count": .., "per_mm": ..}`, and `dead_zone_most`, the most it
  can be here in hundredths of a millimetre, or `null` when it stays as it is. `dcx input depth <device> <key> original` puts it back, too. It prints the same.
- `dcx input dead-zone <device> <key> <millimetres> --top --json` changes the one at the top of one key, once `keys` has `"dead_zone_top_open": true`; `depths` then has it as `dead_zone_top`. It prints the same.
- `dcx input let-go <device> <key> <millimetres> --json` changes the number for letting go of one magnetic key, once `keys` has `"letting_go_open": true`: after a yes in `dcx input try`. It prints the same.
- `dcx input job <device> <key> last-wins <other> --json`, `one-of <other> this|other|deeper|neither`, `tap-hold <key> [--within MS]`, `stays [--repeat]`, `by-depth <key>=<four words>… [--at <first mm> <second mm>]` or `off` gives a magnetic key a second job or takes it off. It prints the same.
- `dcx input second-press <device> <key> <mm|bottom> --json` sets where a second press of a magnetic key starts, and `dcx input guard <device> <key> on`, `off`, `deeper <mm>` or `lasts <ms>` its guard against slips; the time is for every key. A device that has them has `deeper` in `keys`: for each key `position`, `second_press` (hundredths of a millimetre, `"bottom"` or `"other"`), `guarded` and `guard_deeper` (hundredths of a millimetre, or `null`), and beside it `guard_ms`. What a second press does is in `map` and `places` with "Layer 2" in the name. `deeper_not_tried`: `true`, or the names of what nobody is known to have changed on this model.
- In place of `<key>`, `depth`, `rapid-trigger`, `rapid-distances` and `dead-zone` take several keys with a comma between them (`w,a,s,d`), or `all` for every key that can
  take the change. It is one change: a key of the list that cannot take it stops it before anything is sent, and the error names it.
- `dcx input keys <device> use-copy <copy> --json` chooses between copies (below) and prints what `keys` prints.

Before the first change of a profile, `dcx` and the app keep one copy of what all its keys do, in the folder `key-backups` of the
app's data folder. `original` and `restore` go back to it. When it cannot be written, nothing is changed.

A copy belongs to the device as it was connected then. At another USB port, or on its cable instead of its receiver, a device
counts as another one. When there is a copy of the same model and profile from such a time, and the keys do something else now,
it is in `older_copies`, and nothing is changed or put back until somebody chooses: `use-copy <id>` for that copy, `use-copy new`
for a new one of what the keys do now, or `restore --copy <id>`. No copy is ever replaced or deleted.

| Field of `keys` | Meaning |
| --- | --- |
| `map` | [A reading](#a-reading). Its `value` has `profile`, the one in use as the device counts them, and `keys`, each with `position` and `does` |
| `functions` | What a button can do to the mouse itself: the words below that this mouse takes. With one of `dpi-400` and `dpi-800` it takes any DPI from 100 to 6400. Left out when there are none |
| `layers` | `count`, how many layers the keyboard says it has, and `places`, how many positions one has. Then keys can lead to a layer, and be something else while held. Left out otherwise |
| `places` | The keys in the order they are shown: `position`, `name`, and `read_only`, why it cannot be changed, left out when it can |
| `not_tried`, `depths_not_tried`, `rapid_not_tried` | `true` when two separate sources say how to change the keys (how deep they are pressed, rapid trigger), and we know of nobody who tried it on this model. Left out otherwise |
| `layer_unsure` | `true` when the second layer of a mouse is neither shown nor changed, because some mice of its kind answer for the first one when they are asked about it. Left out otherwise |
| `kept` | `false` when the device can forget a change once it is switched off or unplugged. Left out otherwise |
| `has_copy` | Whether there is a copy of this profile to put back |
| `changed_settings` | The settings that the mouse stores with its buttons and that differ from the copy, such as `dpi-stages` and `polling-rate`. `restore` puts them back too. Left out when there are none |
| `older_copies` | Left out when there are none. Each has `id`, `made_ms` (left out when not known) and `differing`, the positions of the keys that are different now |
| `cut_off` | `true` when a change of several keys was cut off in the middle, so `depths` may not be in effect. Left out otherwise |
| `jobs` | The second jobs that a key can get: of `last-wins`, `tap-hold`, `stays`, `repeats`, `one-of`. Left out when there are none |
| `jobs_not_tried` | `true` when we know of nobody who said how they work on this model. Left out otherwise |
| `pairs_by_letter` | `all`, how many pairs of keys the keyboard has room for, and `free`. There a pair belongs to two letters and not to two keys, and `key_jobs` has each key with one: `position`, and `job` as in `depths`. Left out on other keyboards |
| `depth_limits` | `min` and `max`, in hundredths of a millimetre. Left out when depths cannot be changed |
| `depths` | For magnetic keys: `position`, `press` (how far until it counts, in hundredths of a millimetre) and `rapid`, whether it also reacts when it changes direction further down. `job`, left out when it was not read, is `null` for none, `"other"` for one that is only shown, or an object: `kind`, and for `last-wins` the position of the other key in `with`, for `one-of` the same and in `counts` which key counts while both are held (`this`, `other`, `deeper`, `neither`), for `tap-hold` what a tap types in `tap` and its longest time in `within_ms`, for `by-depth` the first and the second point in `points` (hundredths of a millimetre; `null` on a keyboard that does not say them) and what is typed in `typed`: for each `key` what it `does` at the first point down, the second down, the second up and the first up (`nothing`, `tap`, `press`, `let-go`) |
| `change` | Left out when the last change was confirmed. `state` is `pending` or `not-confirmed`, and `differing` lists the positions that do something else than was asked. An empty list: the device did not say. `other-changed`: another key was changed than the one that was asked for, `changed` lists which, and no key of the device is changed any more |

`does` is what `dcx input key` takes as the action, or `{"other": "..."}` for what cannot be chosen: `dpi`, `profile`, `wheel-mode`,
`wheel-tilt`, `layer`, `repeat`, `macro`, `by-press` or `unknown`. A mouse with a second layer has its buttons twice: the `position` of the second is 256 higher, and its `name`
starts with `Layer 2, `. The actions are:

- `off`
- `mouse-left`, `mouse-right`, `mouse-middle`, `mouse-back`, `mouse-forward`, `wheel-up`, `wheel-down`
- `volume-up`, `volume-down`, `mute`, `play-pause`, `next-track`, `previous-track`, `stop`
- `dpi-up`, `dpi-down`, `dpi-next`, `dpi-shift`, `next-profile`, `previous-profile`, `scroll-left`, `scroll-right`, `layer-2` (the other buttons do what they have in the
  second layer while it is held), and `dpi-400` for another DPI while held: only those in `functions`
- `screen-brighter`, `screen-darker`, `browser`, `mail`, `calculator`, and on keyboards `computer-sleep` and `computer-wake`: only those in `functions`
- on a keyboard with `layers`: `hold-layer-2` (that layer while the key is held), `toggle-layer-2` (on and off), `layer-below` (the same as in the layer below), and what a tap types with
  what it is while held, such as `a/hold-ctrl` or `a/hold-layer-2`. Layers are counted from 1. `layer-below` can also be shown where it cannot be chosen
- a key, named after its place on a US keyboard, such as `a`, `f5`, `enter`, `arrow-up` or `keypad-1`; or what is held with it
  (`ctrl`, `shift`, `alt`, `win`, each also with `right-` before it), as in `ctrl+shift+c`

```json
{
  "map": { "state": "read", "at_ms": 1797900030000, "value": { "profile": 1, "keys": [{ "position": 4, "does": "ctrl+c" }] } },
  "places": [{ "position": 4, "name": "Back button" }],
  "has_copy": true
}
```

### Macros

Macros that a Logitech or Razer mouse stores and plays by itself. Nobody here has tried it on a device.

- `dcx input macros <device> --json` prints `{"format": 1, "device": {...}}`, with `macros` in the device.
- `dcx input macros <device> store <button> <step>... --json` stores one and gives it to the button; `give <button> <macro>` gives a
  button one that is there; `delete <macro> --yes` deletes one that was stored from here;
  `hide <macro>` only takes one from the list that is not in the mouse any more, and sends nothing; it is shown again when it turns up. They print `outcome` and `device`.

| `outcome` | Meaning | Exit code |
| --- | --- | --- |
| `confirmed` | The mouse gave the macro back unchanged, and confirmed the button; or the macro is gone, or its entry is hidden | 0 |
| `not-kept` | The mouse stayed busy, or gave something else back. No button was changed, and what is there may still take a place | 3 |
| `cut-off` | The mouse could not be asked any more. No button was changed, and a part of the macro may be there | 3 |
| `button-not-confirmed` | The macro is stored. The mouse did not confirm the button | 3 |
| `button-refused` | The macro is stored. The button was not changed; `reason` says why | 3 |

| Field of `macros` | Meaning |
| --- | --- |
| `reading` | [A reading](#a-reading). `unsupported` when the mouse has no memory for them. When something is only not certain now, the command fails with the reason |
| `not_tried` | `true` when we know of nobody who stored a macro on this model, or one with modifiers or clicks. Left out otherwise |

The `value` of the reading has `most` and `free`, how many macros there can be and how many more; `unread`, whether a place could not be
read, which then counts as used; `others`, how many are from other programs; and `stored`, those from here. Each of them has:

| Field | Meaning |
| --- | --- |
| `id`, `name` | What names it here. The mouse has neither |
| `steps`, `plays` | How many steps it has, and `{"times": 2}` or `"while-held"`. What it presses is not in the output: only `show <macro>` prints it, without `--json` |
| `there` | `whole`; `part` when storing it was cut off; `other` when another program wrote in its place; `gone` when it is not in this mouse any more; `unsure` when it could not be read now; `damaged` when its place in the mouse is damaged |
| `on` | The buttons that play it, each with `profile` and `position`. Profile 0 is what the mouse does now without having stored it |
| `can_delete` | Whether `delete` can be asked for. The mouse is read again before it is done |

Before anything is sent, `dcx` and the app keep a copy of the macro in the folder `macro-copies` of the app's data folder, which only this user can read.
Only what is byte for byte such a copy is ever deleted.

## Scenes

`dcx --json scene list` prints one object:

```json
{"format":1,"library":{"format":"device-center-scenes","version":1,"scenes":[],"keys":[],"equalizers":[]}}
```

`library` is the file that `dcx scene export` and the app's Export write, so it can be saved and taken in again on
another computer. It names models. It has no address, serial number, id or name of a device, of a person or of a
computer; a device whose model is not known is left out.

| Member | What it is |
|---|---|
| `scenes`, `keys`, `equalizers` | Lists of sets, each with `name`, `devices` and, for a scene, `programs` |
| `games` | The same for the games, only there when there are some: `name`, `devices` and `game`, which is `{"steam":{"number":620,"folder":"Portal 2"}}` or `{"program":"supertuxkart"}`. Whether one is switched on is not in the file |
| `devices[].by` | How the device is reached: `bluetooth`, `headset` (a USB dongle) or `input` (mouse or keyboard) |
| `devices[].model` | The model, as the app names it |
| `devices[].settings[]` | One setting, as the crates name it. `dcx scene list` without `--json` has them in words |

A file is taken whole or not at all: at most 512 KB, at most 50 sets of a kind, no field this version does not know, no
value out of range, and only settings a scene may hold (nothing that rings, resets, unpairs or updates a device).
Importing never sends anything to a device.

## Actions

`dcx --json action list` prints what a button can do. A text and what a program is started with are only counted:

```json
{"format":1,"actions":[
  {"name":"Open Files","on":true,"key":"f16","does":"installed","program":"Files","entry":"org.gnome.Nautilus.desktop"},
  {"name":"Sign-off","on":true,"key":null,"does":"text","letters":44}
]}
```

| Member | What it is |
|---|---|
| `on` | Whether its button does it. One from a file is off until the person turns it on in the app |
| `key` | The key its button sends, or `null` when no button was given it |
| `does` | `installed` (`program`, `entry`), `program` (`program`, `arguments`: how many), `file`, `web`, `text` (`letters`), `keys` (`keys`, `times`) or `scene` (`scene`) |

`dcx --json action show NAME` prints `{"format":1,"action":{…}}` with one more member, `in_full`: lines with **all** it does, also its text and arguments. In a text
↵ marks a new line, `[Tab]` a tab, `[special space]` a blank that is not the usual one, and `[joins]` and `[keeps apart]` signs between letters that
nobody sees.
The last line says it when a terminal would run a command, because Enter, Ctrl + M or Ctrl + J is pressed.

`dcx --json action run NAME` prints how it ended. The exit code is 0 for `started` and `typed`:

```json
{"format":1,"name":"Sign-off","result":"typed","text":"Typed. All 44 letters were handed to your system."}
```

`result` is `started`, `typed`, `stopped`, `failed` or `busy` (another action is being done). An action that puts a scene on prints what `dcx scene use` prints.

## Readings

Every device has `firmware` (text) and a `battery`, or `battery_left`, `battery_right` and `battery_case`, or, for
earbuds whose report does not say which ear is which (Baseus), `battery_earbud_1` and `battery_earbud_2`:
`percent`, and `charging` where the device says. "On or off" below is `true` or `false`. Where a value is an
object, its fields are listed. A setting the model does not have is `unsupported`.

### Sony, and devices that are not recognised

| Name | Value |
| --- | --- |
| `listening` | `mode` (`noise-cancelling`, `ambient`, `wind`, `off`), `ambient_level` (0 to 20), `focus_on_voice` |
| `equalizer` | `preset` (`off`, `bright`, `excited`, `mellow`, `relaxed`, `vocal`, `treble-boost`, `bass-boost`, `speech`, `manual`, `custom-1`, `custom-2`), `bands` (six, -10 to 10) |
| `speak_to_chat`, `dsee`, `pause_when_taken_off`, `voice_notifications` | On or off |
| `speak_to_chat_config` | `sensitivity` (`auto`, `high`, `low`), `duration` (`short`, `standard`, `long`, `off`) |
| `auto_power_off` | `off`, `when-taken-off`, or `after` (`5-min`, `30-min`, `1-h`, `3-h`) |
| `paired_devices` | List of `name`, `connected`, `playing` |
| `touch_functions` | `left`, `right`, each `noise-control`, `noise-control-quick-access`, `volume`, `playback` or `nothing` (protocol v2 earbuds); since 2026-12-29 also `tracks`, `quick-access`, `listening-mode-quick-access` and `noise-control-listening-mode` |
| `noise_control_cycle` | `noise-cancelling-ambient-off`, `noise-cancelling-ambient`, `noise-cancelling-off` or `ambient-off` (protocol v2) |
| `touch_controls`, `voice_in_calls`, `head_gestures`, `adaptive_volume`, `vibration`, `battery_care`, `power_saving`, `background_music`, `cinema`, `voice_boost`, `less_leakage` | On or off. Only what the device lists itself (protocol v2). Added 2026-12-28 |
| `codec_in_use`, `room`, `tap_sensitivity` | A word: the codec, `small`, `medium` or `large`, `low` or `high`; `{"unknown": n}` for a value we do not know. Only what the device lists itself. Added 2026-12-28 |

### Samsung Galaxy Buds

| Name | Value |
| --- | --- |
| `wear_left`, `wear_right` | `in-ear`, `out-of-case`, `in-case`, `in-closed-case`, `not-connected` |
| `noise_control` | `off`, `noise-cancelling`, `ambient`, `adaptive` |
| `ambient_level`, `noise_cancelling_level` | Number |
| `noise_control_cycle` | `left` and `right`, each with `off`, `ambient`, `noise_cancelling` on or off |
| `conversation_timeout` | `5-s`, `10-s`, `15-s` |
| `equalizer` | `off`, `bass-boost`, `soft`, `dynamic`, `clear`, `treble-boost`, and `own-curve` since 2026-12-29 |
| `equalizer_curve` | List of nine steps, -10 to 10, for 63 Hz to 16 kHz. Only on a model with an own curve. Added 2026-12-29 |
| `stereo_balance` | 0 to 32 |
| `touch_and_hold` | `left` and `right`: `voice-assistant`, `noise-control`, `volume`, `spotify`, `other` |
| `ambient_customization` | `enabled`, `left`, `right`, `tone` |
| `detect_conversations`, `touch_lock`, `sidetone`, `noise_control_with_one_earbud`, `double_tap_volume` | On or off |
| `low_latency` | On or off: the switch the earbuds keep (Samsung's "Gaming mode"), not a measured delay. Added 2026-12-21. Not on the first Galaxy Buds |
| `pause_when_taken_out`, `calls_when_worn`, `clearer_calls`, `siren_detection`, `adaptive_volume`, `fit_sound_to_ear`, `voice_boost`, `even_volume`, `conversation_boost`, `single_tap`, `double_tap`, `triple_tap`, `touch_and_hold_gesture`, `double_tap_in_calls`, `touch_and_hold_in_calls`, `swipe` | On or off. Only the ones the model has. Added 2026-12-29 |

### Google Pixel Buds

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `transparency`, `noise-cancelling`, `adaptive`, or `unavailable` (not right now) |
| `noise_control_modes` | List of the modes that can be set |
| `volume_eq` | On or off |
| `equalizer`, `last_saved_equalizer` | `tenths_of_db` (five) |
| `equalizer_preset` | `default`, `bass-boost`, `bass-reducer`, `balanced`, `vocal-boost`, `clarity`, `last-saved`, `custom` |
| `hold_modes` | `off`, `transparency`, `noise_cancelling`, `adaptive`, each on or off: what press and hold cycles through. Added 2026-12-21 |
| `hold_actions` | `left` and `right`: `noise-control`, `voice-assistant`. Added 2026-12-21 |
| `stereo_balance` | -100 (only the left bud) to 100 (only the right one). Added 2026-12-21 |
| `in_ear_detection`, `touch_controls`, `multipoint`, `mono`, `volume_notifications`, `conversation_detection`, `case_alerts`, `case_return_sound`, `head_gestures` | On or off. Added 2026-12-21. These, `hold_actions` and `stereo_balance` are `unsupported` when the app cannot tell which Pixel Buds model it is |

### OnePlus and Realme

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `transparency`, `adaptive`, `noise-cancelling`, or `noise-cancelling-` with `auto`, `low`, `mid` or `high` |
| `equalizer` | `balanced`, `deep-bass`, `vocal`, `clear-bass`, `bass`, `bold`, `ultimate-sound`, `hd-clarity`, `thundering-bass`, `dynaudio`, `bass-boost`, `natural-inspiration`, `classic`, `dynamic-bass`, `clear`, `vibrant`, `crisp-highs`, `dynaudio-original`, `dynaudio-high-res`, `default`, `dynaudio-simple-clear`, `dynaudio-warm-soft`, `gentle`, `reno-dawn`, `reno-sunrise-glow`, `reno-purple-galaxy`, `galactic-monologue` |
| `bass_level` | Number, below zero for less bass |
| `dynamic_bass_levels` | The three levels of the realme models that have them: `{"low": n, "middle": n, "high": n}`, below zero for less. Added 2026-12-29 |
| `dynamic_bass`, `vocal_enhancement`, `wind_noise_reduction`, `spatial_audio`, `high_res_audio`, `game_mode`, `in_ear_detection`, `dual_connection`, `auto_answer`, `hearing_profile` | On or off (`hearing_profile`: whether the earbuds apply the hearing record they hold; added 2026-12-17) |
| `custom_equalizer` | Added 2026-12-17; a saved curve can be changed since 2027-01-01. The custom presets the earbuds keep, in their order: a list of `{"id": n, "name": "…", "selected": true or false, "min": n, "max": n, "bands": [{"hz": n, "gain": n}, …]}`. Gains are the earbuds' own steps between `min` and `max`, not dB. `unsupported` with a reason where the link's capabilities do not list it or were not read |
| `dual_connection_devices` | Read only (added 2026-12-17). The devices the earbuds list for dual connection, in their order: a list of `{"name": "…", "state": "connected" or "not-connected" or {"unknown": n}, "this_device": true or false, "main_audio": true or false, "playing": true or false}`. No address. `this_device` is the device asking (this computer). State `01` is `{"unknown": 1}`: the sources disagree on it. `unsupported` with a reason where the link's capabilities do not list it or were not read |
| `gesture_left_single_tap`, `gesture_left_double_tap`, `gesture_left_triple_tap`, `gesture_left_long_press`, and the same with `right` | What the gesture does: `none`, `play-pause`, `voice-assistant`, `previous-track`, `next-track`, `noise-control-cycle`, `volume-up`, `volume-down`, `game-mode`, or `{"unknown": n}` (switch device, whose byte is disputed, is `{"unknown": 13}`) |

### Cambridge Audio

| Name | Value |
| --- | --- |
| `noise_control` | Always unsupported: the earbuds do not say which mode is on |
| `mono` | On or off |

### Xiaomi and Redmi

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `noise-cancelling`, `transparency`, or `{"unknown": n}`; read only |
| `equalizer` | `standard`, `voice`, `bass`, `treble`, `boost-volume`, `custom`, or `{"unknown": n}` |
| `low_latency` | On or off |
| `noise_level` | Of the mode in use: `light`, `balanced`, `deep` or `{"step": n, "of": n}`; in transparency `regular`, `voices`, `surroundings`; or `{"unknown": n}`. Added 2026-12-29 |
| `automatic_noise_cancelling`, `auto_answer` | On or off. Added 2026-12-29 |
| `gestures` | A list of `gesture` (`single-tap`, `double-tap`, `triple-tap`, `touch-and-hold`), `left` and `right` (`play-pause`, `previous-track`, `next-track`, `volume-up`, `volume-down`, `none`, or `{"unknown": n}`) |

### Sennheiser

| Name | Value |
| --- | --- |
| `noise_mode` | `noise-cancelling`, `transparency`, `off`: what is heard (the True Wireless models, the Momentum Sport and the Accentum Wireless; left out on the others) |
| `noise_cancelling`, `adaptive` | On or off. Where there is a `noise_mode`, noise cancelling can be on while only transparency is heard |
| `anti_wind` | `off`, `max`, `auto` |
| `transparency`, `pause_in_transparency` | On or off |
| `transparency_level` | 0 to 100 |
| `on_head_detection`, `smart_pause`, `auto_answer`, `comfort_call`, `bass_boost` | On or off |
| `auto_power_off` | `off`, or `{"after_minutes": n}` |
| `sidetone` | 0 (off) to 4 |
| `sound_mode` | `off`, `equalizer`, `speech-clarity`, `personal` (a mode of the maker's app) |
| `equalizer` | The gain of each of the five bands (eight on the Momentum 5), lowest first, in tenths of a decibel |
| `touch_controls`, `battery_protection`, `low_latency`, `immersive_audio`, `head_tracking` | On or off |
| `voice_prompts` | `off`, `tones`, `voice` |
| `tap_sensitivity` | `high`, `medium`, `low` |
| `left_single_tap`, `left_double_tap`, `left_triple_tap`, `left_hold`, and the same with `right` | `play-pause`, `next-track`, `previous-track`, `volume-up`, `volume-down`, `noise-cancelling`, `transparency`, `noise-mode`, `voice-assistant`, `lock`, `sound-mode`, `bass-boost` or `none`; only the taps the model has. Added 2026-12-29 |
| `noise_cancelling_mode` | `off`, `airplane`, `outdoors` or `home` on the Momentum 3; `off`, `on` or `adaptive` on the PXC 550 and 550-II. This and the next five rows are there only on a model that has them, and were added 2026-12-29 |
| `sound_preset` | `neutral`, `club`, `movie`, `speech`, `director` |
| `sound_boost` | `off`, `rumble`, `thump`, `voice` |
| `virtual_speakers`, `reverb` | `off`, `near`, `medium`, `far`; `off`, `low`, `medium`, `high` |
| `call_enhancement`, `dynamic_loudness` | On or off |
| `voice_language` | `english`, `german`, `french`, `spanish`, `chinese`, `japanese`, `russian`, `korean` |
| `codec_in_use` | The name of the codec when it was asked, such as `aptX HD`; `None` while no sound is sent |

What a model does not have is `unsupported`. The names of the paired devices are not in the JSON.

### Apple AirPods and Beats

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `noise-cancelling`, `transparency`, `adaptive` (models with noise control only; adaptive is read, never set) |
| `conversational_awareness`, `one_bud_noise_cancelling`, `personalized_volume`, `volume_swipe` | On or off, on the models that have them; read when the link opens |
| `press_speed` | `default`, `slower`, `slowest`; `volume_swipe_length`: `default`, `longer`, `longest` |
| `own_link` | macOS only: `{"state": "off"}`, `"on"`, or `"stopped"` with `reason`: whether Device Center's own link to the earbuds is chosen (`dcx airpods-link`) |
| `ear_detection` | Two of `in-ear`, `out-of-ear`, `in-case`, `not-connected`, the most worn first; the earbuds do not say which is the left one (earbuds that report it only; not read until an earbud moves) |

### Edifier

| Name | Value |
| --- | --- |
| `noise_control` | `noise-cancelling`, `ambient`, `off`, or on named models also `noise-cancelling-` with `deep`, `comfort`, `light`, `broadband` or `adaptive`, and `wind` (`unsupported` when the mode group is not the one known for the model, or the X5 Pro's when the model is not known) |
| `sound_mode` | `music`, `game`, `spatial`. Left out on models not known to have it |
| `equalizer` | `classic`, `pop`, `classical`, `rock`, `dynamic`, `vocal`, `bass`, `treble`, `custom`. Left out on models not known to have it |
| `ldac` | `off`, `48-khz`, `96-khz`. Left out on models not known to have it |

### vivo and iQOO

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `noise-cancelling`, `transparency` |
| `noise_cancelling_level` | `adaptive`, `mild`, `standard`, `deep`, `plane`, `metro`, `bus`, or `{"unknown": n}` |
| `transparency` | `standard`, `voice`, or `{"unknown": n}` |
| `equalizer` | `standard`, `vocal`, `bass`, `treble`, `audiobook`, `master-hi-fi`, or `{"unknown": n}` |
| `game_mode`, `wear_detection` | On or off |
| `wear` | `left` and `right`: `worn`, `in-case`, `out` |

### SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, QCY and TOZO

Only the settings that the model has are there, each under its own name. A value this app does not know is `{"unknown": n}`.

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `noise-cancelling`, `transparency`, and on some models also `adaptive`, `wind`, `level-1`, `level-2` (EarFun), `strong`, `mild`, `voice`, `full` (1MORE), `indoor`, `outdoor`, `commuting`, `travelling` (Baseus) |
| `noise_cancelling` | The kind: `standard`, `balanced`, `adaptive`, `ear-adaptive`, `indoor`, `outdoor`, `traffic`, `wind`, `level-1` to `level-4` |
| `transparency` | `standard`, `voice`, `full`, `natural`, `attention` |
| `equalizer` | The preset, such as `studio`, `more-bass`, `vocal`, `balanced`, `preset-1` or `custom`; `off` on some Technics models |
| `adaptive_noise_cancelling` | `on` or `off` |
| `connection` | `standard`, `game-mode`, `high-quality` (LDAC) |
| `audio_delay` | `automatic`, `music`, `video` |
| `taken_out` | What an earbud taken out does: `pause`, `pause-and-play`, `nothing` |
| `game_mode`, `movie_mode`, `spatial_audio`, `dynamic_equalizer`, `bass_boost`, `two_devices`, `wind_noise_reduction`, `in_ear_detection`, `touch_controls` | `on` or `off` |
| `microphone` | `automatic`, `left`, `right` |
| `auto_power_off` | `never`, or the minutes as text: `5` to `120` |
| `left_single`, `left_double`, `left_triple`, `left_hold`, and the same with `right` | `nothing`, `play-pause`, `next`, `previous`, `volume-up`, `volume-down`, `assistant`, `game-mode`, `noise-control`, `noise-switch`, `spatial-audio`, `redial` |

### JBL

| Name | Value |
| --- | --- |
| `noise_control` | `noise-cancelling`, `ambient-aware`, `talkthru`, `off` |
| `noise_cancelling_level` | 1 to 7 |
| `equalizer` | `off`, `jazz`, `vocal`, `bass`, `club`, `studio`, `extreme-bass`, `custom` |
| `spatial_sound` | `off`, `music`, `movie`, `game` |
| `low_volume_equalizer` | On or off |
| `voice_prompts` | On or off: spoken, or tones |
| `voice_aware` | `off`, `low`, `medium`, `high` |
| `balance` | -15 (left) to 15 (right), 0 is the middle |
| `auto_power_off` | `off`, or `after_minutes` |
| `adaptive_noise_cancelling`, `auto_compensation` | On or off |
| `auto_play_pause` | On or off: pause when taken off, play again when put on |
| `left_touch`, `right_touch` | What the touch controls of the earbud are for: `playback`, `noise-control`, `volume`, `nothing`, or `other` for something this version does not know. Added 2026-12-29 |

Which model has which is in [jbl-id-audit.md](jbl-id-audit.md). What is not verified on a model is `unsupported`. A JBL device that is read over Google Fast Pair has the readings of a Fast Pair device
instead, and `jbl_control_link`, always `unsupported`, whose reason says why its own control link is not used.

### Huawei and Honor

A reading the model lacks is `unsupported` with the reason.

| Name | Value |
| --- | --- |
| `noise_control` | `noise-cancelling`, `awareness`, `off` |
| `noise_cancelling_level` | `dynamic`, `cozy`, `general`, `ultra`; on Honor `intelligent`, `cozy`, `moderate`, `ultra` (`unsupported` while noise cancelling is not on) |
| `in_ear_left`, `in_ear_right` | Whether the earbud is worn, true or false. The earbuds say it only when it changes: an error with `not-reported` until then |
| `wear_detection`, `low_latency` | On or off |
| `equalizer` | `default`, `bass`, `treble`, `voice`, `sport`, `movie`, `game`, `podcast`, `adaptive` |
| `ai_awareness` | On or off. This and what follows: HONOR Earbuds 3 Pro |
| `ai_awareness_time` | `5-seconds`, `10-seconds`, `30-seconds` |
| `double_tap_left`, `double_tap_right` | `play-pause`, `next-track`, `previous-track`, `voice-assistant`, `none` |
| `press_and_hold` | `noise-control`, `none` |
| `press_and_hold_modes` | `all`, `noise-cancelling-awareness`, `noise-cancelling-off`, `off-awareness` |
| `gesture_` and the gesture: `double_tap`, `triple_tap`, `press_and_hold`, `press_and_hold_modes`, `swipe`, `pinch_hold`, each with `_left` or `_right` where every earbud has its own; `pinch_once`, `pinch_twice`, `pinch_three_times` | On Huawei models that have it: `play-pause`, `next-track`, `previous-track`, `voice-assistant`, `noise-control`, `volume-up`, `volume-down`, `game-mode`, `volume`, `track`, `none`; the modes are `all-modes`, `noise-cancelling-awareness`, `noise-cancelling-off`, `off-awareness`. `left` and `right` when one setting for both earbuds has two values. Added 2026-12-29 |

### Jabra

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `hear-through`, `noise-cancelling` |
| `hear_through_level` | Number from 0 (lets in the least sound) to 4 (the most) |
| `equalizer` | `preset`: `neutral`, `bass-boost`, `smooth`, `speech`, `treble-boost`, `energize` or `custom`; `gains` with `custom` only, five numbers from the lowest band to the highest, in sixtieths of a decibel. The earbuds do not say whether the equalizer is on |
| `equalizer_bands` | Only from earbuds that say their bands (Elite 2 to 5 and Connect 5t): `hertz`, the centre of each, and `highest_gains`, how far each can be raised or lowered, in sixtieths of a decibel. Added 2026-12-29 |
| `in_ear_detection` | On or off |
| `auto_pause` | On or off: pauses when an earbud is taken out; needs in-ear detection |
| `reduce_wind` | On or off |
| `one_earbud_hear_through`, `call_volume`, `answer_by_wearing`, `mute_by_taking_out`, `mute_reminder` | On or off. These and all below are there only on a model that has them. Added 2026-12-28 |
| `hear_through_music` | `plays on` or `muted` |
| `button_modes` | `all three`, `hearthrough and off` or `hearthrough and noise cancelling` |
| `sidetone` | `off`, or `1` to `6`; `off` or `on` on the Elite 2 to 5 and Connect 5t |
| `call_sound` | `neutral`, `bass` or `treble` |
| `sleep_timer` | `never`, `15 minutes`, `30 minutes`, `1 hour` or `2 hours`, on some also `4 hours`, `6 hours` or `8 hours` |
| `announcements` | `voice`, `tones` or `none` |
| `older_noise_control` | `off`, `noise cancelling`, `hearthrough` or `hearthrough with music`, on a model without `noise_control`; the Elite 2 to 5 and Connect 5t have the first three. This and all below added 2026-12-29 |
| `noise_cancelling` | On or off, on a model without HearThrough |
| `noise_cancelling_level` | `1` to `5`, 5 the strongest |
| `older_hear_through` | `off`, `with music` or `without music`; `off` or `on` on the Elite 2 to 5 and Connect 5t |
| `older_hear_through_level` | `1` to `6` or `7` |
| `pause_when_apart`, `voice_prompts`, `caller_name`, `vibration`, `button_sounds`, `busy_light`, `ringtone` | On or off |

### Nothing and CMF

| Name | Value |
| --- | --- |
| `model_id` | Text |
| `noise_control` | `off`, `transparency`, `noise-cancelling`, or `noise-cancelling-` with `low`, `mid`, `high` or `adaptive` |
| `equalizer` | `balanced`, `voice`, `more-treble`, `more-bass`, `custom`, `advanced`, `dirac`, `pop`, `rock`, `electronic`, `enhance-vocals`, `classical` |
| `enhanced_bass` | `enabled`, `level`. `level` is left out on models where its meaning is not known yet |
| `personalised_noise_cancelling`, `low_latency`, `in_ear_detection`, `spatial_audio`, `multipoint` | On or off |
| `custom_equalizer` | `bass`, `mid`, `treble`, each -6 to 6 dB. Left out on models where it is not supported yet |
| `gestures` | List of `control` (`left`, `right`, `case-dial`, `case-dial-in-call`, `wheel`, `button`), `press` (`single`, `double`, `triple`, `hold`, `double-hold`, `rotate`) and `action` (as `dcx set … nothing gesture` spells it, or `news`, `channel-hop`, `essential-space`, or `{"unknown": n}`). Left out on models where it is not supported yet |
| `paired_devices` | `devices`, a list of `name`, `this_computer`, `connected` (`null` when the headset does not say); `more`, whether it has others. Left out on models where it is not supported yet |

### Soundcore

| Name | Value |
| --- | --- |
| `noise_control` | `noise-cancelling`, `transparency`, `normal` |
| `noise_cancelling_type` | `manual`, `adaptive`, `transportation`, `multi-scene`, `outdoor`, `indoor` |
| `noise_cancelling_level` | Number: 1 to 5; 1 to 3 on the Space A40, Liberty 3 Pro and Sport X20; 0 to 10 on the Life Q30 / Q30 |
| `adaptive_level` | Number |
| `transparency` | `full`, `vocal` |
| `transport` | `plane`, `train`, `bus`, `car`, `transport`, `outdoor`, `indoor` |
| `equalizer` | One of `preset` (the name in lower case, such as `bass-booster`, `hip-hop` or `r-and-b`), `tenths_of_db`, or `hear_id` (`test-result`, `custom`, `genre`) |
| `single_press_left` and so on: `single`, `double`, `triple` or `long`, `left` or `right` | `volume-up`, `volume-down`, `previous-track`, `next-track`, `noise-control`, `voice-assistant`, `play-pause`, `gaming-mode`, `none` |
| `noise_control_cycle` | `noise_cancelling`, `transparency`, `normal`, each on or off |
| `auto_power_off` | `off`, or `after_minutes` |
| `volume_limit` | `enabled`, `db`, `refresh` (`real-time`, `10-s`, `1-min`) |
| `paired_devices` | List of `name`, `connected` |
| `wind_noise_reduction`, `environment_detection`, `sound_leak_compensation`, `gaming_mode`, `touch_tone`, `surround_sound`, `auto_play_pause`, `wearing_tone`, `touch_lock`, `low_battery_prompt`, `ldac`, `multipoint` | On or off |

### Bose

| Name | Value |
| --- | --- |
| `in_ear_left`, `in_ear_right` | `true` when in the ear |
| `noise_cancelling` | `off`, `low`, `high` |
| `noise_cancelling_level` | `level`, `enabled` |
| `mode` | `index`, and `name` where it is known |
| `equalizer` | Bass, mid and treble, each with `gain`, `min`, `max` |
| `spatial_audio` | `off`, `still`, `motion` |
| `sidetone` | `off`, `low`, `medium`, `high` |
| `voice_prompts` | `enabled`, `language` (a code such as `en-US`), and `battery_announce` where the device says |
| `auto_power_off` | `off`, or `after_minutes` |
| `multipoint`, `auto_answer`, `auto_pause`, `auto_transparency` | On or off |
| `adaptive_volume`, `keep_level`, `touch_controls`, `ring_for_calls`, `vibrate_for_calls`, `notice_when_worn`, `pause_when_taken_off`, `answer_by_wearing`, `let_sound_in`, `off_when_upside_down`, `off_when_still` | On or off. Only what the device answers for. Added 2026-12-28 |
| `shortcut`, `shortcut_left`, `shortcut_right` | What the button does, such as `voice assistant`, `battery level` or `nothing`; `{"unknown": n}` for one we do not know. Only what the device answers for. Added 2026-12-28 |

### Other Google Fast Pair devices

| Name | Value |
| --- | --- |
| `noise_control` | `off`, `transparency`, `adaptive`, `noise-cancelling` |
| `noise_control_modes` | List of the modes the device offers |
| `fast_pair_model_id` | Number |
