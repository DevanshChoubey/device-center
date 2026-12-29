# Google Pixel Buds message audit

Every message the Pixel Buds port sends, checked against a second source: the method, the setting and the value.
Written 2026-12-05. The lists are in `crates/dc-protocol/src/pixel/guard/lists.rs` (`METHODS`, `SETTINGS`,
`NEVER_SENT`); that file is the authority and `pixel/guard/tests.rs` checks it.

**Result.** Four methods are called. On every Pixel Buds with the Maestro service five settings are read and three of
them written. On a Pixel Buds Pro, Pro 2 or 2a eleven more are read, and which ones are written depends on the model (see
"Settings beyond BudsLink", added 2026-12-21). All have a second source. Seven methods are never called, and anything
else is refused. The owner has tested none of this.

**What was seen on real buds.** All captures are from a Pixel Buds Pro 2 and a Pixel Buds Pro.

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

Added 2026-12-21, read that day. Again only names, numbers and single frames were taken, no code.

| Source | Commit | Licence | Independent? |
| :--- | :--- | :--- | :--- |
| tedsluis/opencontrolpixelbudspro2, the same project | `29ca74d` | AGPL-3.0 | Yes, as above |
| qzed/pbpctrl, `maestro_pw.proto` and `libmaestro/src/service/settings.rs` | `4a59c34` | Apache-2.0 or MIT | Yes for these settings, which BudsLink does not have. It is for the Pixel Buds Pro. tedsluis compares its own captures and reading of Google's app with it |
| Allobrogis/kbuds, `proto/maestro_pw/settings.proto`, `kbuds-protocol/src/settings.rs` and `models.rs` | `cc4c762` | GPL-3.0-or-later | It says its messages come from its own study of Google's app, uses its own names and does not mention pbpctrl. Tried on a Pixel Buds Pro with firmware 575 |
| steam3d/MagicPodsCore, `src/sdk/pbp/enums/PixelBudsModelIds.h` | `31714b4` | GPL-3.0 | Used for the product ids only. Its message part comes from pbpctrl |

## Models

A device is a Pixel Buds when it has the Maestro service. The product id in its modalias (vendor `00E0`) names the model.

| Model | Product id | Source of the id | What the app does |
| :--- | :--- | :--- | :--- |
| Pixel Buds Pro (2022) | `3004` | MagicPodsCore, and an owner's report ([pbpctrl issue 24](https://github.com/qzed/pbpctrl/issues/24)) | Reads all 16 settings, writes the ones in the table below |
| Pixel Buds Pro 2 (2024) | `3005` | MagicPodsCore, and an owner's modalias `v00E0p3005d0100` ([BudsLink PR 44](https://github.com/maniacx/BudsLink/pull/44)) | The same |
| Pixel Buds 2a (2025) | `3006` | MagicPodsCore only | Reads all 16 settings, and writes what a Pro 2 takes: Google's app has one settings table for the Pro, Pro 2 and 2a ([PairFree L131](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L131)). No owner has reported trying any of it, and the app and `dcx` say so. An owner's pair answered on the Maestro service in another app, but its channel kept closing within 8 s, cause unknown ([PairFree issue 378](https://github.com/Omega-Destroyer/PairFree/issues/378)) |
| Any other with the service, or no modalias | | | "Pixel Buds": five settings read, three written |
| Pixel Buds A-Series (2021) | `3003` | MagicPodsCore only | Has no Maestro service ([pbpctrl issue 6](https://github.com/qzed/pbpctrl/issues/6)), but an older one of its own: battery and settings since 2026-12-29, [earbuds-id-audit.md](earbuds-id-audit.md), "Older Pixel Buds". The id is not used |
| Pixel Buds (2020) | none found | no public source | The same older service and page |
| Pixel Buds (2017) | none found | no public source | Nothing |

An id with one source only picks the name and which settings are offered. A setting is still written only after the buds
themselves reported it on the same link.

## Sent

| Message | Second source in `PROTOCOL.md` | Values |
| :--- | :--- | :--- |
| `SubscribeRuntimeInfo` | L1548 | none |
| `SubscribeToSettingsChanges` | L2982 | none |
| `ReadSetting` | L1043 | 12, 13, 15, 16 or 18, and the settings of the next section |
| `WriteSetting` 13, noise control | L910 | 1 off, 2 noise cancelling, 3 transparency, 4 adaptive |
| `WriteSetting` 15, Volume EQ | L2044 | 0 or 1 |
| `WriteSetting` 16, equalizer | L986 | five gains, -6 to 6 dB |

Setting 18 (the last saved equalizer) is read only.

## Settings beyond BudsLink

The first source of each id and value is pbpctrl, the second is tedsluis. "Captured" means a write of it to a real
Pixel Buds Pro 2 was answered with status OK there, and a report or a later read gave the new value. The frames are in
`crates/dc-protocol/src/pixel/captures/pro2_settings.txt`, and `pixel/captures.rs` checks that ours have the same payload.

| Setting | Values | Second source | Written on a Pro 2 | Written on a Pro |
| :--- | :--- | :--- | :--- | :--- |
| 2, in-ear detection | 0 or 1 | [L1977](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1977) | Captured | pbpctrl, kbuds (tried on a Pro) |
| 4, touch controls | 0 or 1 | [L1886](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1886) | Captured | pbpctrl, kbuds (from the app) |
| 7, press and hold | per bud 5 noise control, 6 voice assistant | [CAP-021](https://github.com/tedsluis/opencontrolpixelbudspro2/tree/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/captures) | Captured, one bud in each write | pbpctrl, kbuds (tried on a Pro), both buds in each write |
| 11, multipoint | 0 or 1 | [L1813](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1813) | Captured | pbpctrl, kbuds (tried on a Pro) |
| 12, press-and-hold modes | four flags: noise cancelling, off, transparency, adaptive; at least two on | [L1899](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1899) | Captured | No, see below |
| 17, balance | 0 to 200; even is left, odd is right | [L2095](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2095) | Captured | pbpctrl, kbuds (from the app) |
| 19, mono | 0 or 1 | [CAP-022](https://github.com/tedsluis/opencontrolpixelbudspro2/tree/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/captures) | Captured | pbpctrl, kbuds (from the app) |
| 21, volume notifications | 0 or 1 | [L2145](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2145) | Never | Never |
| 22, conversation detection | 0 or 1 | [L1772](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1772) | Captured | pbpctrl, kbuds (tried on a Pro) |
| 27, case alerts | 0 or 1 | [L2134](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2134) | Captured | No, see below |
| 28, case return sound | 0 or 1 | [L2131](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L2131) | Captured | No, see below |
| 29, head gestures | 1 off, 2 on | [L1943](https://github.com/tedsluis/opencontrolpixelbudspro2/blob/29ca74da0b8bd4767b5b19b76ddfa3c952c74487/PROTOCOL.md#L1943) | Captured | No, see below |

What is not written, and what is missing:

- **21, volume notifications.** Turning it off silences a notice that protects the wearer's hearing. It is shown only.
- **12 on a Pro.** Its firmware 575 reports three flags and not the one for adaptive (kbuds). Nothing shows it taking four.
- **27, 28 and 29 on a Pro.** Firmware 575 answers a read of them with status 2, unknown (kbuds).
- **On a 2a** everything written on a Pro 2 is written since 2026-12-29. One official source is enough (rule H2): PairFree reads
  Google's app, whose settings writer for the family "Allegro" serves device types 4, 5 (Pro), 6 (Pro 2) and 9 (2a)
  ([L131](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L131), [L234](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L234)). A setting is
  still changed only after the buds reported it. Nobody has published a write or a capture.
- **36, 37 and 38** (bedtime mode, live translation, tap to mute). Only pbpctrl has them, and tedsluis' Pro 2 answers
  "unknown". They are not asked for. 37 also needs the translation of the phone.
- **Ringing the buds, the ear tip test, the sound exposure history.** Not looked into further; see "Never called".

A press-and-hold action the app does not know is shown as such. It is never written back, so on a Pro, where a write
names both buds, a change is refused while the other bud has one. After one of these reads gets no reply, the rest are
not asked.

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

This was seen only on a Pixel Buds Pro 2 with `release_5.203`, and other models may differ. So buds are
shown as not responding only if they answered an earlier such request since they connected. Until then a quiet device
stays connected.

## Where the app differs from BudsLink

| Finding | What the app does |
| :--- | :--- |
| BudsLink subscribes to changes with call id 4 and gets none. Call id 0 gets them | Subscribes with 0 |
| BudsLink answers streams it did not open with an error, which ends them, also for another program | Sends nothing |
| Google's app sets tenths of a dB, which BudsLink rounds to whole dB | Shows and keeps tenths. The sliders and `dcx` move in steps of 0.5 dB, as in Google's app ([PairFree L200](https://github.com/Omega-Destroyer/PairFree/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/docs/pixel/PROTOCOL.md#L208)) |
| BudsLink's preset table is rounded too: Light Bass is -5, -1, 0, 0, 0 and Balanced -3, 1, 1, -1, 3 (`googleBudsConfig.js:67-68`). Real buds hold -5, -1.5, 0, 0, 0 and -3.5, 0.5, 1, -1, 2.5: a Pro 2 (tedsluis/opencontrolpixelbudspro2 `29ca74d`, `PROTOCOL.md:979-980`) and a Pro (nikhil-prabhu/BarBuds `dd376d8`, `core/src/drivers/pixel_buds_pro/fixtures.rs:97-100`). The other four are the same everywhere | Writes and recognises Google's curves (Bass Reducer and Balanced). Buds that hold a rounded one show Custom |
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
