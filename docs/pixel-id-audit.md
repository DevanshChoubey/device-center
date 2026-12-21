# Google Pixel Buds message audit

Every message the Pixel Buds port sends, checked against a second source: the method, the setting and the value.
Written 2026-12-05. The lists are in `crates/dc-protocol/src/pixel/guard/lists.rs` (`METHODS`, `SETTINGS`,
`NEVER_SENT`); that file is the authority and `pixel/guard/tests.rs` checks it.

**Result.** Four methods are called. Five settings are read and three of them written, all with a second source. No
setting is switched off. Seven methods are never called, and anything else is refused. The owner has tested none of this.

**What was seen on real buds.** All captures are from a Pixel Buds Pro 2 and a Pixel Buds Pro. The app has one entry,
"Pixel Buds", for every device with the Maestro service. The A-Series has no such service
([pbpctrl issue 6](https://github.com/qzed/pbpctrl/issues/6)), so it is not matched.

## Sources

BudsLink is the first source: `googleBuds/`, commit `c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5`. All the others were
read on 2026-12-05. Only names, numbers and single captured frames were taken, no code.

| Source | Commit | Licence | Independent of BudsLink? |
| :--- | :--- | :--- | :--- |
| tedsluis/opencontrolpixelbudspro2, `PROTOCOL.md` and `captures/` | `29ca74d` | AGPL-3.0 | Yes: its own captures of Google's app with a Pixel Buds Pro 2 (firmware `release_5.203`) |
| Logs posted in BudsLink pull request 44 | | | Real devices' messages (Pixel Buds Pro 2 on 4.467, Pixel Buds Pro). BudsLink sent the requests |
| qzed/pbpctrl, `maestro_pw.proto` and issues | `2620367` | Apache-2.0 | No: BudsLink's author credits it. Used for names to refuse and for owners' reports |

The frames are in `crates/dc-protocol/src/pixel/captures/`, without identifiers. `pixel/captures.rs` rebuilds the
requests the buds answered and reads the answers.

## Sent

| Message | Second source in `PROTOCOL.md` | Values |
| :--- | :--- | :--- |
| `SubscribeRuntimeInfo` | L1548 | none |
| `SubscribeToSettingsChanges` | L2982 | none |
| `ReadSetting` | L1043 | 12, 13, 15, 16 or 18 |
| `WriteSetting` 13, noise control | L910 | 1 off, 2 noise cancelling, 3 transparency, 4 adaptive |
| `WriteSetting` 15, Volume EQ | L2044 | 0 or 1 |
| `WriteSetting` 16, equalizer | L986 | five gains, -6 to 6 dB |

Setting 12 (the press-and-hold modes) and 18 (the last saved equalizer) are read only.

## What confirms a write

The buds answer a write with its call id, and the app then reads the setting back. Only an accepted answer together with
the wanted value in the read-back confirms it. Both were seen on real buds:

| Evidence | Result |
| :--- | :--- |
| BudsLink log, Pixel Buds Pro 2, 4.467 | 3 of 3 noise control writes accepted, and a read on the same link gave the new value |
| CAP-078 and CAP-079, Pixel Buds Pro 2, 5.203 | 40 of 48 noise control writes accepted, and the new value reported within 0.15 s. In CAP-078 the 4 others were refused with status 9 while nobody wore the buds |
| CAP-059, the same device | 12 of 12 equalizer writes accepted, and the next connection read the last one back |
| CAP-022, the same device | Volume EQ off accepted. No capture has a read-back of it after a write |

A report of a change never ends a write. A refusal ends it with its reason. `session/pixel/tests/confirm.rs` covers buds
that only acknowledge, that repeat old messages, that answer late and that send updates nobody asked for.

## Seen elsewhere, not done

- **Asking for the software info.** The app waits for buds to name their channel. qzed/pbpctrl `05a9f59` (2026-12-21,
  tried on a Pixel Buds Pro 2) asks with `GetSoftwareInfo` when they stay quiet. The app would then say "the device did
  not reply". Decided on 2026-12-21: it is not sent, as it has one source and rule H2 asks for two. PairFree (`0ebba78`,
  `docs/pixel/PROTOCOL.md` L61, `docs/UPSTREAM.md` L243) sends the same request but says that it follows pbpctrl, and
  that Google's app never sends it: 0 requests against 295 announcements in 80 logs. BudsLink (`a7fce99`) only waits.
  The commit names no buds that stayed quiet; the Pro 2 it was tried on does announce itself. **Missing:** a capture of
  real buds that say nothing for 5 s after the link opens and then answer `GetSoftwareInfo` (which channel, which call
  id), or a second project that found the request without pbpctrl and saw it answered.
- **Case battery state 3.** qzed/pbpctrl `ebc8275` reads it from Google's app as wireless charging. No capture shows it,
  so the app gives the level and says that charging is unknown.

## Silence check

After 60 s without a message the app sends `SubscribeRuntimeInfo` once more, and shows the buds as not responding if
nothing comes within 5 s (rule H6). The buds answer that request at any time on an open link: 8 of 8 times in CAP-063,
once after 93 s of silence with both buds in the case, and 4 of 4 times in CAP-079. That is from the notes on those
captures. The one answer committed here is from a connect (CAP-062).

This was seen only on a Pixel Buds Pro 2 with `release_5.203`, and the app cannot tell the models apart. So buds are
shown as not responding only if they answered an earlier such request since they connected. Until then a quiet device
stays connected.

## Where the app differs from BudsLink

| Finding | What the app does |
| :--- | :--- |
| BudsLink subscribes to changes with call id 4 and gets none. Call id 0 gets them | Subscribes with 0 |
| BudsLink answers streams it did not open with an error, which ends them, also for another program | Sends nothing |
| Google's app sets tenths of a dB, which BudsLink rounds to whole dB | Shows and keeps tenths. `dcx` sets whole dB |
| A Pixel Buds Pro on 4.467 sends its software info with call id 0 ([pbpctrl issue 24](https://github.com/qzed/pbpctrl/issues/24)) | Accepts it |
| Noise control state 0 means no mode can be set now (in the case, or not worn) | Says "not available right now" |
| Setting 12 is what press-and-hold cycles through, not what the buds can do | Offers Adaptive only when it is in that list or is the current mode, and says so when it refuses |

## Never called

| Method | Why |
| :--- | :--- |
| `GetHardwareInfo` | returns serial numbers |
| `SetWallclock` | sets the clock the buds keep |
| `Multipoint.ForceMultipointSwitch` | moves the audio to another device |
| `EartipFitTest.StartTest` | plays the ear tip test sound |
| `JitterBuffer.SetJitterBufferSizePreference` | changes how the buds buffer audio |
| `Dosimeter.FetchDailySummaries`, `Dosimeter.SubscribeToLiveDb` | the wearer's sound exposure (health data) |

Firmware update and every other service are refused too, because they are not on the list.
