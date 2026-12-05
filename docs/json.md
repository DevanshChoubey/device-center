# `dcx --json`

`dcx list`, `dcx status <device>` and `dcx watch <device>` print JSON with `--json`. Messages and errors
go to stderr, and the exit codes are the same as without it.

- `list` prints `{"format": 1, "devices": [...]}`, without readings.
- `status` prints `{"format": 1, "device": {...}}`.
- `watch` prints the same object as `status` on one line, now and after every change. When the device is no
  longer paired it prints `{"format": 1, "removed": "<id>"}` and ends.

`format` changes when something that exists is renamed, removed or changes meaning. New readings, words and
fields can appear without it, so ignore what you do not know.

## A device

| Field | Meaning |
| --- | --- |
| `id` | An id for this computer, which `dcx` accepts as `<device>`. It is not the Bluetooth address, which is never printed |
| `name`, `model`, `maker`, `kind` | Left out when not known |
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
| `error` | `error`, `message` | There is no value. `error` is a fixed word such as `not-connected`, `not-read-yet`, `not-reported` or `control-channel-busy` |

A setting that is being changed also has `change`, with `requested` and a `state` of `pending` or
`not-confirmed`. `value` is still the last one the device confirmed.

A code this version does not know is `{"unknown": <code>}`.

```json
{
  "battery_left": { "state": "live", "at_ms": 1796432513492, "value": { "percent": 87, "charging": false } },
  "battery_case": { "state": "error", "error": "not-reported", "message": "the device did not report this part" }
}
```
