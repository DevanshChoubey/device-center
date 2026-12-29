# Cambridge Audio message audit

Every message the Melomania A100 port sends or reads, checked against a second source. Written 2026-12-05. The lists
are in `crates/dc-protocol/src/cambridge/guard.rs` (`SENT`, `NEVER_SENT`); that file is the authority and its tests
check it.

**Result.** Three commands are sent: change noise control, read mono and change mono. The battery message is read and
never asked for. Everything else BudsLink supports is left out, because only BudsLink has it. The owner has tested none
of this.

## Sources

| Source | Commit | Licence | Where its facts come from |
| :--- | :--- | :--- | :--- |
| BudsLink, `cambridgeBuds/` | `c7d169b` | GPL-3.0-or-later | **Not stated.** Its contributor (pull request 117) does not say where the ids come from |
| Sa1-t/a100-anc-widget | `9583b51` | MIT | The maker's Android app (Melomania Connect 2.6.0), then tried on one real A100 on 2026-11-06 and 2026-11-07 |

Both were read on 2026-12-05. From the second one only names, numbers and single frames were taken, no code. The maker's
app was not opened for this audit. If BudsLink's ids also came from that app, the two sources are not independent; the
test on real earbuds is what stands apart. PairFree does not count either: its A100
ids come from BudsLink, and its table of other models (below) from the maker's app, like the second source.

## Sent

The payloads are the same in both sources. Frames have version `03`, as in the second source; BudsLink sends `04`.

| Command | Name | Payload | Second source |
| :--- | :--- | :--- | :--- |
| `000E` | Change noise control | `00` off, `01` noise cancelling, `02` transparency | `docs/single-ear-mode.md` L66, L76-L78 |
| `0209` | Read mono | none | `docs/audio-features.md` L34 |
| `0208` | Change mono | `00` off, `01` on | `docs/audio-features.md` L35-L36 |

`000E` with `03` (toggle) is refused: nobody can say beforehand which mode it ends in. `000F` is on the never-sent list:
real earbuds neither answered it nor changed their mode. Commands of other GAIA vendors, such as Qualcomm's firmware
update, cannot be built at all.

## Read

| Message | Layout | Evidence |
| :--- | :--- | :--- |
| `010E` | The mode that was asked for | Seen from a real A100 for all three modes (`GaiaClient.kt`) |
| `0309` | `00` off, `01` on | From the maker's app. The author says the question works on a real A100, but published no answer |
| `0103` | Byte 1 to 3: charging (left, right, case). Byte 4 to 6: percent. 9 bytes | A published message of a real A100, `docs/battery-protocol.md` L48. BudsLink reads the same percent bytes |

Charging `02` ("MIS_CHARGING", not explained) and `FF` are shown as unknown. A level of `FF` means that there is
none, as in BudsLink. `00` is shown as "not reported" too, to be safe: both sources read it as 0%, but BudsLink's shared
helper (`deviceUtils.js:66`) takes it for no level when it combines the two earbuds.

## What confirms a write

| Setting | Confirmed by | Limits |
| :--- | :--- | :--- |
| Noise control | `010E` with the mode that was asked for, within 5 s | Nothing shows whether the byte is the new mode or a copy of the request. The command that did nothing (`000F`) got no answer, so an answer is not automatic |
| Mono | Reading it back (`0209`) after the change, within 5 s. Its acknowledgement does not count | Refused unless the earbuds answered that question since they connected |

The earbuds never say which noise control mode is on (`0010` gets no answer, and only BudsLink has `000D`), and a touch on
an earbud changes it. So the app confirms a change and shows no current mode. A write is sent once. The tests in
`session/cambridge/tests.rs` cover earbuds that only acknowledge, that repeat old messages, that answer late and that
send updates nobody asked for.

## Other models

Read 2026-12-21: PairFree, `data/identify.json`, `data/cambridge/devices.json` and `docs/cambridge/PROTOCOL.md` L253
onwards, commit `0ebba78`. Only names were taken.

Only the 1+ and Touch remain name-only models when all Qualcomm services are present. Their older
protocol has no public description. The five Connect models below require the serial port and all
four Qualcomm service UUIDs. A name alone never opens a control connection.

**No new A100 setting.** The equalizer, gaming mode and the rest have BudsLink, whose origin is not stated, and
sources that read the maker's app. Those may be one origin, and no capture shows a payload.

## Open

- **Current noise control mode.** `000D` is no longer BudsLink's word alone. In a user's log of a real A100 on firmware
  1.2.2 (BudsLink pull request 117, read 2026-12-21) `000D` with no payload is answered `010D 00`. That is one capture of
  one mode, after BudsLink's greeting and subscriptions, so it is not sent yet.

- **Greeting.** BudsLink first greets the earbuds and subscribes to their reports. The second source sends a greeting
  (`FF 01 00 00 00 0A 03 00`) only if an answer does not come within a second, and found that noise control works without
  it. The app never sends it. If some firmware needs it, mono shows "no reply" and noise control "not confirmed".
- **Silence check.** None (rule H6): nobody has shown that idle earbuds answer a request. Quiet earbuds stay connected.
- **Battery updates.** The battery message is known to come after connecting. If it does not come again, the levels stay
  as they were then; `dcx status` shows the time they were received.
- **One connection.** The earbuds accept one control connection. The maker's phone app must be closed.

### Melomania Connect model scope

The A100 SE, M100 (T100), P100, P100 SE and X100 use the Connect custom API documented from Melomania Connect 2.6.0 in PairFree `data/cambridge/commands.json` and `data/cambridge/devices.json` ([revision 67877f47, section 9](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/cambridge/PROTOCOL.md#9-melomania-connect-260-the-vendor-app-for-a100-m100-and-p100-2026-11-12)). The protocol guard allows only these five names and their per-model controls. Mono and sleep are limited to A100 SE and M100; loudness to A100 SE and P100 SE; side tone to P100 and P100 SE. The X100 has no optional controls in the source config. Noise, gaming, wear and power-off are common controls.

The user approved ambient mode writes including ANC strength on these five; values 0 through 6 are allowed. A change must be confirmed by reading the reported setting back; it is not established by sending a frame. The original A100 remains on its existing guard, where command `000F` is forbidden. These five have no known third-party hardware verification; app-derived protocol facts and local tests are not device evidence.
