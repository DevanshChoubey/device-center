# Gaming headset audit

Every dongle, report and reading of the gaming headsets with a USB dongle, with its sources. Written 2026-12-22. The
lists are in `crates/dc-protocol/src/headsets/models.rs` (`MODELS`) and `headsets/guard.rs` (`SENT`, `NEVER_SENT`);
those files are the authority and their tests check them.

**Result.** Forty-six models are read. Since 2026-12-26 sidetone can be changed on twenty-eight, the power-off timer on twenty-seven, noise control on three. The game and chat
balance is only read, because it is a dial on the headset and no source sets it, but for the Sony INZONE H9 II and Buds and the Razer BlackShark V3 Pro, which take a change. **Nothing here was tested on hardware by us**;
the owner has none of these headsets. They are read on Linux and Windows (not
tested there either); there is no access code for macOS yet. On Windows the Cloud III S is left out: input reports are
read there only from usage pages FF00 and up, and its page is 01C0.

## Sources

All read on 2026-12-22, for facts only; no code was copied and nothing from them was run.

| Short | Repository | Commit | Licence | Hardware |
| :--- | :--- | :--- | :--- | :--- |
| HC | Sapd/HeadsetControl | `daba7f2` | GPL-3.0-or-later | A widely used tool; owners added or changed most models (the Nova 7 Gen 2 sidetone read-back is an owner's, commit `3019ba3`), and `tests/` has some of their replies |
| K | torvalds/linux, `drivers/hid`: `hid-steelseries-arctis.c`, `hid-corsair-void.c`, `hid-logitech-hidpp.c`, `hid-logitech-headset.c` | `c912c0c` (7.4 development) | GPL-2.0-or-later | Written by owners |
| G | ashkitten/g933-utils, `notes/` | `cb79d38` | MIT | **USB captures of a real G933** with the maker's app |
| S | pwr-Solaar/Solaar, `docs/devices/` | `e7304c4` | GPL-2.0-or-later | **Dumps of real headsets**: G733, G933, G935, G535, PRO X Wireless |
| L | elegos/Linux-Arctis-Manager, `daemon/device-configs/` | `ce07325` | GPL-3.0 | SteelSeries' own device specification, retold; two owners' captures (Nova 7 `22A1`, Arctis 7P+ `2212`) |
| A | loteran/Arctis-Sound-Manager | `4da851b` | GPL-3.0-or-later | The same specification; owners' replies in `tests/` |
| H | LennardKittner/HyperHeadset | `4575766` | GPL-3.0-or-later | The author's Cloud II Wireless (HP); others' Cloud III S Wireless; the maker's app, read |
| O | jurkovic-nikola/OpenLinkHub, `voideliteW`, `voidelitedongle` | `c502697` | GPL-3.0 | Not said |

Read on 2026-12-24, for the same facts (commits, lines and what is real: beside each id in `guard.rs` and `models.rs`):
HeadsetControl again (`580e62d`), Linux-Arctis-Manager again (`1ccd4e4`), Arctis-Sound-Manager again (`4a0f228`, a real Nova 5),
craftycorvid/famulus (`049be0b`, a recording of a real PRO X), mattmattmatt1/g935-linux (`d2ec7e7`, a real G935),
GabrielRoncari/Hyperx-LINUX (`a4800a8`, a real Cloud III S), 0zLloen/headset-firmware-re (`2d30dba`, a real Cloud III Wireless),
davidsantanaalves/HyperBatteryMonitor (`21083dc`), FedeltaMedia/hyperx-cloud-alpha-battery (`4ceafb2`), lbkeppler/lowerx (`a427271`, a
sister of the Cloud II), Tomlacko/cloud3s-web-control (`033125c`). What stays closed, and the record that would open it: [unblock.md](research/unblock.md).

Independence: G, S, H, O and K's Corsair driver worked from their own devices. L and A retell one specification, so they
count as **one** source. K's SteelSeries and HID++ parts say that they build on HC, so K is a second source there only for
what its author saw on a headset. HC's Cloud II Wireless with Kingston's id says that it comes from H: one source. The
kernel's mailing list was not reachable, so its unmerged Arctis settings patches are not used.

Read on 2026-12-25, when one official source became enough: milescoviello/steelmc `7f97b20b` (`arctis/`: the firmware 1.1 of the transmitter of an Arctis 9, the handler of each command, tried on a real one; **official**), and
Linux-Arctis-Manager `1ccd4e4` for the Nova Pro Wireless (`base_arctis_nova_pro_wireless.yaml` is SteelSeries' own file of that name; **official**). HeadsetControl `580e62d` agrees with both on what we send.

- **Arctis 9:** interface 0, FFC0:0001. It is asked for its firmware first (`10`), and only 1.1 is changed. `16` and `06 00 db` sidetone (C0, EE, F8, FD), `14` and `04 00 hi lo` the timer in seconds. The command that saves is not sent.
- **Nova Pro Wireless:** interface 4, FFC0:0001, report 6. `B0` battery 0 to 8 and the number of the timer 0 to 6; `20`, byte 18, sidetone; `39`, `C1` and the save `09` change. One project reads GG as "no auto-off" there
  (steelseriesgg-rs 7805ec17 `nova7.rs` L105-L107); three others have `C1`, and the answer decides.
- **Nova 3P and 3X:** as the Nova 5; the change of the timer (`A3`) is in HeadsetControl alone, the rest in the maker's file, too.

### The further settings of 2026-12-28

Read for the settings below: Linux-Arctis-Manager `1ccd4e4` (whose `docs/v3-backlog.md` names the maker's files of the Nova Pro Wireless, L303, Nova 7 Gen 2, L389, and Nova 3 Wireless, L416; it names none for the
Nova 5), HeadsetControl `17fc34f` and `580e62d`, Arctis-Sound-Manager `cf5ece8` (real Nova Pro Wireless `12E0` and Nova 5 `2232`), steelmc `7f97b20b`, g-lite `c73c221` and logirgb `210216e` (which carries Logitech's
own papers for `8310` and `8070`). Each command has its file and lines beside it in `guard/nova.rs`, `guard/nine.rs`, `guard/logitech.rs` and `guard/pro_x_2.rs`; a test fails for an entry without a source.

| Model | Settings | Source | Read back | Heard or tried on a real one |
| :--- | :--- | :--- | :--- | :--- |
| Nova Pro Wireless | microphone level `37`, preset `2E`, ten bands `33`, line-out `43` and its mix `47`, screen `83` `85` `89`, Bluetooth when switched on `B2`, sound during a call `B3`, light of the muted microphone `BF` | official (LAM) | `20`, `B0`, `80` | read by ASM; no change by anybody named |
| Nova 7 Gen 2 and the newer Nova 7 | microphone level `37`, light `AE`, `B2`, `B3`, three equalizers `33` | official (LAM) | `20`, `A0`, `B0`, `32` | nobody named |
| Nova 5 | microphone level `37`, light `AE`, equalizer `33`: two sources (HC, LAM). Equalizer for Bluetooth: read with `22` and only shown. Its change `34` is not sent: LAM (`base_arctis_nova_5.yaml` L162-L169) and ASM (`nova_5.yaml` L162-L167) both name it, but ASM's file began as a copy of LAM's, neither names the maker's file, and nobody says that it was sent to a real one (ASM `86ab0ef` measured the question alone); they also differ on whether a name (`A5`) goes first. **"Try it"** (2026-12-29) sends it on the person's own headset: [try-it.md](try-it.md) | see left | `20`, `A0`, `32`, `22` | ASM: the equalizers |
| Nova 3 Wireless | microphone level `37`, equalizer | official (LAM) | `20`, `32` | nobody named |
| Arctis 9 | equalizer `0B`, own equalizer `03`, microphone level `05`, surround sound `07` | official (steelmc) | `1B`, `13`, `15`, `17` | steelmc: each, with the headset off |
| G933, G935 | equalizer `8310`, lights `8070` | official (Logitech's papers) | the same feature | equalizer: g-lite |
| G733 | lights `8070` | official (Logitech's paper) | the same feature | not said |
| PRO X 2 | equalizer `0636`, five bands | HC and Solaar, the same bytes | the same feature | g-lite: written and heard |
| G522, G325, PRO X 3 | see [their section](#logitech-g522-g325-and-pro-x-3) | HC and Solaar | the same features | HC: with real ones |

- **Equalizer of a Nova 7, 5 or 3:** `32` and the number of the curve answers ten bands of six bytes: frequency (low byte first), kind of filter, gain, width (low byte first). A real one has the low byte first, LAM's text says the other way round.
  The gain is signed tenths of a decibel on the Nova 7 and 3, and half decibels from -10 (20 is 0 dB) on the Nova 5. Only one gain is changed; the other 59 bytes go back as they were read. On a Nova 7 `A7` names the curve and
  `27` applies it. **On a Nova 5 `27` is the volume limiter**: it is on its never-sent list.
- **Own preset of a Nova Pro Wireless:** heard only while preset 4, "Custom", is chosen, so the bands are locked on every other one.
- **Mix of the line-out (`47`):** four bytes; the maker's app repeats the first as the second (ASM's recording), LAM has 0 there. We repeat it.
- **`B3`, what the game does during a call: 0 nothing, 1 12 dB lower, 2 muted**, in the app "Mixed", "Lower", "Muted". The first project's older files call the three values off, on and auto, which contradicts its own backlog. The backlog counts: LAM `1ccd4e4`
  `docs/v3-backlog.md` L319 ("do nothing / −12 dB attenuation / mute all other audio") is part of its reading of SteelSeries' description of the device, the file `base_arctis_nova_pro_wireless.device` that it names at L303; `docs/ARCHITECTURE.md` L157 says the same, and
  so does the file made from the maker's one for the Nova 7 Gen 2 (`base_arctis_nova_7_gen2.yaml` L67-L73: none, attenuate_12db, mute). Two other projects have the same three: ASM `cf5ece8` `nova_pro_wireless.yaml` L352-L360 (none, -12_db, mute) and HeadsetControl `17fc34f`
  `steelseries_arctis_nova_7.hpp` L413-L428. Nobody is known to have heard the three on a real one with their numbers beside it.
- **Logitech equalizer:** offered only on the G933 and G935, the models for which G HUB's own list has it (g-lite). A PRO X Wireless answers and stores it but nobody heard it; the G733 and G535 are not in the list.
- **How often it is asked.** Asking a real Nova 5 made it crackle (ASM: 9 times in 3.5 minutes when asked every 2 s, twice in 9 minutes at every 30 s). So the equalizers, lights and the screen are asked for once when the headset is switched on,
  and after a change. The old questions stay at once a minute, but on a Nova 5 only `B0`, with its battery and the balance: since 2026-12-29 `20` and `A0` are asked like the rest, when it is switched on and after a change.
- **After a change of one band** the whole equalizer is read again and compared, on every headset that has one here: Nova 7, 5, 3 and Pro Wireless, Arctis 9, G933 and G935, PRO X 2, G522, G325 and PRO X 3, BlackShark V3 X. When more moved than was asked for, the old one is sent
  once and read again, and the app says whether it is back. `dc-api`, `headsets/session/equalizer.rs`.
- **No `09` after a change that failed** or was read back differently, of any setting, also when an earlier band still waits to be stored: that band may then be lost when the headset is switched off, unless another change is confirmed after it, and the app and `dcx` say so. Sidetone and timer
  of a Nova 7 are stored only after they were read back; before, `09` came first.
- **One project that saw it on a real headset is enough for a question, not for a change** (`Basis::Seen`). A test refuses it, except for what 0.1.31 and older already had: the settings of the BlackShark V2 HyperSpeed (bbesli) and the Barracuda X Chroma (tochtlani),
  each written and read back on a real one, and the function key of the BlackShark V3 (openrazer pull request 2794). Those are for the owner; what the projects say of their origin is under "Razer".
- **What the headset stores.** The equalizer of a Nova 7 and Nova Pro Wireless is stored (`09`) once, 10 seconds after the last change or when the app closes. The Nova 5 and 3 get no `09`: only one source has it. The Arctis 9 forgets its settings when
  its transmitter loses power. A slider sends one value, when it is let go.
- **Never offered:** microphone level 0, which is silence; high gain (`27` of the Nova Pro Wireless); its radio mode (`C3`); noise control and ambient level of the Nova Pro Wireless are only read, because one project alone has a change.

### The later Arctis, and the Arctis Pro Wireless, of 2026-12-28

Sources: Linux-Arctis-Manager `1ccd4e4` (LAM), which names the maker's file for each: `base_arctis_nova_elite_tx` (`docs/v3-backlog.md` L404; `arctis_nova_pro_omni_tx` includes it), `base_arctis_gamebuds_dongle` (L470),
`base_arctis_nova_4_tx` (L421), `arctis-pro-wireless.device` (L10-L12 of its file): **official**. Real ones: HeadsetControl `17fc34f` (an Omni and `GameBuds`, battery), Arctis-Sound-Manager `cf5ece8` (ASM: an Omni with captures of the maker's app; an
Elite; `GameBuds`), an owner's answers of an Arctis Pro Wireless and of `GameBuds X` in LAM.

| Model | Read and changed | Read back | Sent without a check | Tried on a real one |
| :--- | :--- | :--- | :--- | :--- |
| Nova Elite (2244, 2270), Nova Pro Omni (2290) | noise control `BD`, its level `B8`, ambient level `B9`, timer `C1`, light of the muted microphone `BF`, `B2`, `B3`, screen `83` `85` `89` | `B0`, `80` | sidetone `38`, microphone level `37`, line-out `43`; Omni also noise filter `3C`; Elite also the sidetone of its ear cup microphone `39` | Omni: ASM says that writes were read back, without a list |
| GameBuds, GameBuds X (230A, 2317) | noise control `BD`, `B8`, ambient level `B9` (3, 6 or 10), timer `C1`, in-ear detection `C5`, single and double presses `C9`, a battery for each earbud | `B0` | sidetone `39` (0, 3, 6, 10), microphone level `37` | GameBuds X owner using ASM for buttons |
| Arctis Pro Wireless (1290) | sidetone `39`, timer `3C`, light of the muted microphone `3E`, screen `85` `60`, Bluetooth when switched on `62`, sound during a call `63` | `12` | nothing any more | HC: sidetone and timer; the answer `12` of a real one: `06 01 0c 00 02 01 0a ...` |
| Nova 7P, newer firmware (22A7, 2298) | as the Nova 7 Gen 2 without sidetone and balance | the same | – | ASM: the equalizer on a 2298 |
| Nova 4, 4X (12F2, 12F6) | battery and balance only | – | sidetone, timer, microphone level, light, the ten bands `33`, keep | nobody; no source shows its USB interface |

- **What a Nova Elite and an Omni say to `20`** is sidetone, microphone level, line-out and mix. The readings of real ones disagree: LAM's program waited for it for ever on an Elite and got only an echo on an Omni; ASM had an answer from both. So these are only sent.
- **An Omni** answers only while the switch of its base is on USB-1 (ASM `devices/nova_pro_omni.yaml` L10-L19). On USB-2 it is another USB device (2292), which is not listed here.
- **An Arctis Pro Wireless does not name its question** in its answers. The settings are taken only when every byte is one that the setting there can have; the answers about battery and connection never are. Between two reports there are 0.3 s.
- **Keeping:** `09` for the Nova Elite, Omni and `GameBuds` (except for button assignments), once after a confirmed change (half a second later on the first two, as the maker's file says). Not for an Arctis Pro Wireless: the maker's file has `09 AA`, HC and ASM have `90 AA`. The app says that a change
  lasts until the base loses power.
- **The Arctis 1 Wireless** is known by two more numbers (12D0 and 12D2, the Cyberpunk 2077 edition, official), and the first Arctis 7P and 7X (12D5, 12D7; HC and ASM) have their battery.
- **Closed.** The equalizers of the Elite, Omni and `GameBuds`: a whole preset with its name goes into the memory of the base, and nobody has shown one read back. Of the Arctis Pro Wireless: no source names its presets or the unit of its bands. `8A` and `88` (screen of the
  Elite): no row for them yet.
- **The second sidetone of a Nova Elite** (`39`, 2244 and 2270): the same bytes as `38`. Official, LAM `nova_elite.yaml` L11-L20; ASM `nova_elite.yaml` L518-L528 has the same. "Send", because the answer to `20` is in doubt (above). Not the Omni: LAM says the maker's file has no such microphone there (`nova_pro_omni.yaml` L15), ASM sends it.
- **GameBuds and GameBuds X buttons.** The owner approved `C9` on 2026-12-29 only for one reversible left or right single or double press at a time.
  [SteelSeries lists these four presses](https://support.steelseries.com/hc/en-us/articles/30934084828813-Can-I-reassign-the-buttons-on-the-Arctis-GameBuds).
  [A GameBuds X owner](https://github.com/loteran/Arctis-Sound-Manager/issues/337#issuecomment-6755291998) tried them with ASM. Replacing built-in triple or medium presses broke those actions until a reset.
  [ASM's reading of the GG 123 device file](https://github.com/loteran/Arctis-Sound-Manager/blob/4f868baf69db21cd6c1a5001a3113ca1800ae264/src/arctis_sound_manager/devices/gamebuds.yaml#L408-L513)
  gives the action values and order for both dongles. The [GG 123 Windows capture](https://github.com/loteran/Arctis-Sound-Manager/issues/337#issuecomment-6730712435)
  on `2317` (2026-11-09, firmware unknown) shows status in packet 84 and the left single press changing from noise control to voice assistant and back in 527 and 535.
  No Device Center hardware test on either model.
- **One transaction.** Require both earbuds and two matching fresh 64-byte `B0` replies under the device lock. The 26 bytes at offset 14 must match the table shown.
  Refuse an empty table, an unknown original action or different radio assignments for the chosen press. At offset 14, 17, 23 or 26, change only the dongle and Bluetooth bytes of that press.
  Copy every other byte, including calls, triple presses, holds and both flags. Never generate an empty response marker. Send one `C9`, then compare all 26 bytes in two fresh reads.
  An echo cannot confirm the result. No extra `09`, automatic retry, scene or blind restore. If confirmation fails, lock all four controls until a new status arrives.
  Surround of the Arctis Pro Wireless (`55`): the maker's file gives no range. Volume limiter (`27`), factory reset (`FD`), radio mode (`C3`): never.
  Microphone level of the Arctis 7+ and of the Arctis 1 and 7 (`33`): one source, and for the last two the scale is in doubt.

- **Ten bands by "Send"** (`33`): Arctis 7+, 7P+, 7X+ and Nova 4, 4X. Sources, scale and why the first Nova 7 and the Cloud III S are closed: [try-it.md](try-it.md#headsets).

## Logitech PRO X 2

It speaks HID++ 2.0 in shape, in frames of its own, and the headset sits behind a feature of the dongle, the bridge. Sources: **GL** csmarvz/g-lite 584433cc (MIT), `docs/research/prox2.md`
L14-L29 (frames), L68-L82 (what a real one answered and took), and the report `docs/reports/prox2-0af7-20261211-0039.txt` L36-L66 (046D:0AF7, firmware 0.02, Windows 11, 2026-12-11); HC 580e62d4
`logitech_centurion_protocol.hpp` and `logitech_gpro_x2_lightspeed.hpp`; S e7304c4c `centurion.py`, `settings_templates.py` L1705-L1766, L1833-L1892, with its own dump of a real one. GL took the frames from HC and S;
what counts from it is the real headset. K's driver (torvalds/linux 204d9a62 `hid-logitech-headset.c`) sends the battery question as fixed bytes: they are the same frame, with its own software id.

- The indexes are asked for. On both real ones the bridge is at 3 and the battery, timer and sidetone at 4, 6 and 7.
- The sidetone from version 2 on and the timer from version 3 on have another layout: then the setting is said to be missing.
- The equalizer (`0636`) has five bands and the coefficients of its filters, worked out for the headset. HC and S have the same bytes, GL wrote and heard it. First the one in use (slot 0), then the stored one (`80`).
- Not here: `010A`, firmware update, which is on `NEVER_SENT`.

## Logitech G522, G325 and PRO X 3

Added on 2026-12-28. They speak as the PRO X 2, but a frame starts with `50 23` instead of `51`, and the settings have later layouts. Sources: **HC** 17fc34ff `lib/devices/logitech_{g522,g325,gpro_x3}_lightspeed.hpp`,
`protocols/logitech_centurion_headset.hpp`, and `tests/test_protocols.cpp` L1794-L2660 with answers of real ones and what G HUB sent; **Solaar** e7304c4c `settings_templates.py` L1679-L2021, `advanced_para_eq.py`, from a real G522 and
G HUB's traffic with it. Two projects with headsets of their own. No code was copied.

| What | Feature | Models | Read | Change |
| :--- | :--- | :--- | :--- | :--- |
| battery, `% % state` | `0104` | all, and the Astro A20 X | function 0 | – |
| sidetone, 0 to 9 | `0604`, from version 2 | all three | 0: `01 microphone x level` | 1: `microphone FF level`. The number of the microphone is taken from the answer: 1, but 0 on a G325, which refuses 1 |
| power-off timer | `0108` | all three | 0: one byte on a G325; three where there are lights | 1: the same, with the two times of the lights as they were read. Two bytes (Solaar, version 3): not changed |
| equalizer, ten bands, -6 to 6 dB | `020D`, from version 2 | all three | 0 range, 3 which one is in use, 1 `direction`, then `frequency width gain` in five bytes | 2: `00 00 00` and all bands. Only one gain is changed, the other 49 bytes go back. Only where the first equalizer is in use and the range is the known one |
| microphone level in dB | `0611` | G522 (-12 to 12), PRO X 3 (-12 to 15) | 0 range, 1 | 2. The headset must have at least this range |
| noise reduction of the microphone | `0602` | G325 | 0 | 1: `00` or `01` |

- **Two sources for each change; the reads of the equalizer and of the microphone level are Solaar's alone**, from a real G522. On a PRO X 3 and a G325 nobody is known to have read them. A wrong answer closes the setting.
- The headset refuses a change to what it already has (Solaar L1641), so such a change is not sent.
- Whether the equalizer is still there after the headset was switched off, no source says.
- **Closed.** Feature `0601`: HC calls it the light of the muted microphone, Solaar the mute itself. Voice prompts (`060B`): cannot be read. Lights (`0621`): HC alone, not read. The noise gate of the PRO X 3 (`0900`, `0902`): HC alone, and switching it
  on switches on whatever else G HUB had left there. The volume limiter (`060D`) and firmware (`010A`): never. The equalizers beside the first, and that of the microphone.
- **Astro A20 X** (`046D:0B35`): the same frames on interface 5. HC shows the battery of a real one, so that is all that is here.
- **Linux:** no source lists what else passes their interfaces, so there is no rule file for them, and the app says so.

## Audeze Maxwell

The first generation, by its dongle: `3329:4B19` (PlayStation and PC) and `3329:4B18` (Xbox). It speaks Airoha's RACE in HID reports. Read on
2026-12-25, for facts only. On 2026-12-26 a second reading compared every command, value and answer below with AC at its commit: they agree. The other sources were read once.

- **AC** aravance/audezectl `f6dc2c5` (Apache-2.0), `docs/PROTOCOL.md`: a published reading of the maker's Android app (com.audeze.penrose 1.0.119) by class, checked by
  its author on a `4B19` with firmware 1.0.1.51. **Official**, and the source of every setting. HC `580e62d` `audeze_maxwell_device.hpp` has the frames and the waiting, `88630ad` the crash below.
- The question to the dongle itself has two separate sources: GregDuhamel/HeadsetBatteryIndicator `eab31d6` (`src/maxwell/frame.rs` L21-L29) and junaydirfan/audezeforlinux `e158a4e` (`docs/PROTOCOL.md` L102).
- The commands, each with its place in the app, and what is never sent: `crates/dc-protocol/src/headsets/guard/maxwell.rs` (`SENT`, `NEVER_SENT`).

| What | Request (body after `06 len 80 05 5A n 00`) | Answer |
| :--- | :--- | :--- |
| battery | `D6 0C 00` | `5D`: `D6 0C 00 00 percent`; 0 comes for a moment after switching on and is no level |
| is the dongle there (route `00`) | `D6 0C 00` | an error: the dongle works and the headset is what is silent |
| sidetone level, 1 to 31 | `01 09 2C 00`; `00 09 2C 00 level` | `01 09 2C 00 state level` |
| sidetone on | `83 2C 07 00`; `82 2C 07 00 0..1` | `83 2C state 07 00 0..1` |
| power-off timer | `83 2C 01 00`; `82 2C 01 00` and on, `00`, the seconds as two bytes, all of it twice | the same value |
| equalizer preset, 1 to 10 | `01 09 00 00`; `00 09 00 00 number` | `01 09 00 00 state number` |
| volume limiter, only read | `01 09 28 00` | `87`, `88` on; `8D`, `8E` off |

- **A reply does not come by itself.** It is input report 7, asked for every 50 ms, 25 times at most. Old replies are dropped before a question.
- **Before a change** the headset must have answered the battery question. **After it** the value is read again, and only that confirms it.
- **The sidetone switch is reported to turn over on any write**, and writing the level to switch sidetone on (AC L227-L232, from HC; AC tried neither). So the switch is written only when it has to change. To switch
  sidetone on, the level goes first, so that the louder one the headset may have kept is never heard; then it is asked whether that switched sidetone on, and whether it has the level. If it did not take the
  level, sidetone stays off and the change is not confirmed. The level and the switch without a pause between them crashed a real one's firmware (HC `88630ad`): we wait 0.2 s.
- **A reply has the route of its request** (AC L80-L82): one on the other route is not taken. The dongle also says by itself that the headset came or went (L125-L137); we do not use that.
- **Whether it charges is not said.** No source has it.
- **An error to the battery question** is shown as no answer, not as "off": no source says what it means.
- **Linux may open the PlayStation dongle.** AC read its report descriptor (L59-L62): interface 0, its only HID interface beside 5 for sound, has the page FF13, the media keys and the telephone buttons. No keyboard, so nothing that is
  typed; the media keys (volume wheel) **are on the same interface**.
- **There is no udev rule for the Xbox dongle.** Nobody shows its descriptor, nor that its interface is 0. Without a rule the app says so and shows nothing. What opens it: the `report_descriptor` of a `4B18`.
- **Other programs:** answers have no number, so another program that asks the same dongle at the same time can take ours (AC L102-L107). Then a change ends as not confirmed.
- **Voice prompts** (2026-12-28): key `20`, 0 to 15, 0 is off (AC L201, from Audeze's Android app; its author changed it on a real one and read it back, L28). Only on the first Maxwell: nobody was seen to change it on a Maxwell 2.
- **Also in AC, not built yet:** the balance of game and chat (`0B`, 0 to 20; which end is game is disputed), and whether the microphone is muted (`22`, only read).
- **Not here:** switching the limiter (it can raise the volume limit), the balance and gain of the earcups, loading equalizer coefficients, stored data, key injection, firmware: all on `NEVER_SENT`.
  The timer of 6 hours: it does not fit the byte we keep minutes in, and a headset set to it in the maker's app is shown as "invalid value", with no choice of times.
### Maxwell 2

The same protocol: `3329:4B28` (Xbox) and `3329:4B29` (PlayStation and PC). Sources, collected on 2026-12-26 in [sources.md](research/headsets/sources.md) by another session: **AL** junaydirfan/audezeforlinux `e158a4e` (own captures and
reading of Audeze HQ 1.2.48, on a real `4B28`), AC, and HC `580e62d` `audeze_maxwell2.hpp` (the `4B29`).

- **The interface changes its number:** 5 while the headset is on, 0 while it is off (AL `docs/PROTOCOL.md` L13). So a Maxwell is found by its page, FF13:0001, and its report, 06, whatever the number. Two such interfaces of one dongle are one headset.
- **Linux opens interface 5 only.** AL lists it (`docs/DEVICE.md` L26-L51): page FF13, telephone buttons and media keys on the same interface, no keyboard. Nobody lists interface 0, so it stays closed; then the app says that the headset
  seems to be off, not that access must be mended. Checked against udev itself with `scripts/check-input-udev-rules.sh headsets`.
- **Such an interface also carries the chip maker's service channel** (firmware, flash memory, factory reset, in the same reports 06 and 07). What the rule opens, any program of the person at the computer can use. Our guard sends nothing of it (`NEVER_SENT`).
- **Noise filter of the microphone:** `01 09 24 00`; `00 09 24 00 0..2`. Changed on a real `4B28` (AL L136) and a real `4B19` (AC L26). It is not in the Android app.
- **Sidetone:** the level alone leaves a Maxwell 2 silent, so here the switch is written after it.
- **Closed:** the timer (AL reads it, and its code refuses to write it); the limiter and the gains (a Maxwell 2 says `80` for all three); the balance; the models with noise cancelling (`4BA8`, `4BA9`): only their ids are known.

## Sony INZONE

The H9 II (`054C:0FA8`), the Buds (`054C:0EC2`) and the H5 (`054C:0EBF`, battery only), by their USB receiver with its switch on "PC"; on the other place it has other ids and no control channel. Facts collected on 2026-12-26 in
[sources.md](research/headsets/sources.md) by another session; the session that built this read that file, not the projects.

- **OI** penguinwokrs/openinzone `4dccfde` (`docs/PROTOCOL.md`): a published reading of Sony's INZONE Hub (`INZONEHub.dll`) by class. **Official.** Tried on real Buds and a first H9.
- **IS** slauzinho/inzone-settings `3806a2a` (`PROTOCOL.md`): every change of ours written, read back and put back on a real H9 II (L164-L175), with its device logs.
- **LH** patyhank/linzone-hub `d12fe23`: a second reading of the same program. TomoriLab/inzone-linux `0ab38fa` and marcinjakubowski/zoneout `49ebedb`: real ones, the same numbers. HeyOkay/HaloBattery `ee15d11`: a real H5.

| What | Number | Values |
| :--- | :--- | :--- |
| is the headset there (asked of the receiver) | `01` | 1 yes; 0 and 2 no |
| battery | `04` | state (0 on battery, 1 charging) and percent, `FF` is off; the Buds: state and percent of left, right and case |
| sidetone | `23` | 0 to 10, then `FF` |
| balance of game and chat | `22` | 0 all game, 50 even, 100 all chat; in steps of 10 |
| noise control | `41` | mode (0 off, 1 noise cancelling, 2 ambient), ambient level 1 to 20, `FF`, voices 0 or 1 |
| noise control when switched on (H9 II) | `43` | 0 off, 1 noise cancelling, 2 ambient, 3 as it was |
| Bluetooth when switched on (H9 II) | `63` | 0 off, 1 on, 2 as it was |
| power-off timer | `81` | H9 II: 0, 5, 10, 15, 30, 60 or 180 minutes, twice; Buds: 0 or 15, once |
| voice prompts | `84` | 0 or 1 |
| language of the voice prompts (2026-12-28) | `83` | 0 English, 1 Japanese, 2 Chinese (OI L374-L386, heard on real Buds; IS L173, changed on a real H9 II) |

- **Frame:** report 2, `02 n 01 00 FC L 96 C3 address number kind tid tid values sum`; the answer `04 FF L 00 96 C3 ...`. Every question has a number of its own (`tid`), because INZONE Hub shares the channel.
- **What confirms a change:** never the answer to it, which only repeats it. After 0.3 s the value is read again (IS L164-L175: a quarter of a second, or the old one comes back).
- **Noise control is one block.** It is read, one thing in it is changed, and all of it is written. If it does not look as expected, nothing is written.
- **The Buds** never say whether they charge, and the level of the case is from when an earbud was last put in (OI L488). So the one number and the warning of a low battery are of the lower earbud.
- **Both earbuds in the case:** the receiver does not answer. The app says "does not answer", not "off".
- **Linux** opens interface 5 of the H9 II and the Buds. On it are also media keys, telephone buttons (H9 II) and the chip maker's service channel (page FF13, which can erase the firmware); no keyboard (IS L38-L47, OI L26-L34). Our guard sends nothing
  to that channel, but the rule opens the whole interface. Nobody lists what is on the interface of an **H5**, so it has no rule.
- **Never sent:** `A0` firmware update, `02` serial numbers, `05` and `8B` (not understood), `21` the volume of the headset.
- **Left out:** microphone mute, the cycle of the noise button, the settings of an H5 (one source, guessed ranges). The equalizer and surround sound are made on the computer, not in the headset.
- **The first H9 and the H7** (`054C:0E53`) are controlled over a serial port, not HID, and are not recognised.

## Razer

Five receivers with Razer's newer frame, on usage page FF14: BlackShark V2 HyperSpeed (`1532:0565`), Barracuda X Chroma (`0574`), Kraken V4 Pro (`0568`), BlackShark V3 Pro (`0577`) and V3 (`057A`). Facts collected on 2026-12-26 in
[sources.md](research/headsets/sources.md) by another session; the session that built this read that file, not the projects.

- **SL** bbesli/Synapse-for-Linux `89fac49` (`docs/PROTOCOL.md`): every setting of the HyperSpeed written and read back on a real one. **SY** tochtlani/synapseless `47c5b5b`: a real Barracuda X Chroma.
- **KD** Sebax95/Razer-Kraken-V4-Pro-Battery-Detector-Linux `02a9c8c`: a capture of Razer Synapse with a real Kraken V4 Pro. **Official.**
- **OR** openrazer pull request 2794 `3d48ab3` (`driver/razerkraken_driver.c`): captures of Synapse 4 with a real V3 and V3 Pro. **Official**, but for the function key and the battery question of a V3, which were seen on a real one.

**Frame:** report 2, 64 bytes: `02 00 counter 00 00 00 n+4 00 00 target number 00 n values`, then at byte 62 the exclusive or of what is before it. Target `80` is the headset, `00` the receiver. The number that writes is the one that reads and `80`.
An answer has the number, the counter (five bits) and `01` at byte 11; `02` there is something nobody asked for.

| What | Number | On | Values |
| :--- | :--- | :--- | :--- |
| is the headset there (asked of the receiver) | `20` | 0565, 0574 | 0 no |
| battery | `21` | all; a V3 Pro is asked with one `00` | percent; `FF` no headset (0568) or not known yet |
| charging | `2A` | all | 0 no |
| equalizer preset | `13` | 0565, 0574, 0568 | 7 game, 8 music, 9 movie, `FF` custom; 0 flat on the 0565 |
| sidetone on, level | `18`, `19` | 0565, 0574; only `19` on a V3 and V3 Pro | 0 or 1; 0 to 15, on the 0565 offered to 10 |
| block Bluetooth calls | `27` | 0565, 0574 | 0 or 1 |
| power-off timer | `2C` | all but 0568 | 0, 15, 30, 45, 60 minutes |
| light of the receiver | `66`, asked of the receiver | 0565 | 0 nothing, 1 connection, 2 battery, 3 warnings |
| noise control | `12` | 0577 | mode 0, 1 or `50` (ambient), level 1 to 4; one block |
| balance of game and chat | `5C` | 0577 | 0 game, 10 even, 20 chat |
| game sound during a call | `5D` | 0577, 057A | 0 mixed, 1 lower, 2 muted |
| function key | `6A` | 057A; on a 0577 only read | 0 game and chat, 1 sidetone, 2 footsteps, 3 Bluetooth volume |

- **One number does different things on different models** (`66` is the voice prompts of a V3), so each has a list of its own (`guard/razer.rs`, `LISTS`).
- **A V3 and a V3 Pro are asked once,** and for the battery at most once a minute, also when the link comes and goes or the dongle is opened again. A setting that says `FF` was read before the link was up and is not known (OR `razer_blackshark_v3_prime_caches`, which reads each setting without a value). Asking for the battery every two seconds broke the radio link of a real one and restarted the headset (OR L1749-L1752, L1857-L1870). So the dongle stays open and is only listened to; it is asked at the start, when the headset
  says that it is back, and for a setting that is changed. A refresh asks nothing. OR and another reader (WardenPro/blackshark-battery-tray `7b44256`) differ on whether a V3 answers the battery question at all: `FF` is "not known yet".
- **A change** counts when it is read again. Sidetone gets its level before it is switched on.
- **Linux** opens interface 3 of the HyperSpeed and the Barracuda X Chroma (HaloBattery `ee15d11`, `docs/protocols.md`, "Razer Barracuda X Chroma", two owners; what is on it: SY L5-L12) and interface 5 of a V3 and V3 Pro. Media keys, telephone buttons and the chip maker's service channel (page FF13, which writes the firmware) are on the same interface; no keyboard. Our guard sends nothing to that channel.
  Of the Kraken V4 Pro no source says what else is on its interface: no rule.
- **Where the settings of the HyperSpeed, the Barracuda X Chroma and the function key come from** (read again on 2026-12-29, to see whether they rest on Razer's own app). No project says it in plain words, so they stay "seen on a real one":
  - HyperSpeed: SL L3-L7 takes its list of numbers from [justik13/razer-blackshark-v2-hyperspeed-webhid](https://github.com/justik13/razer-blackshark-v2-hyperspeed-webhid) and checked them on a real one, so the two are one source. That project (`aeb0d90`, `README.md` L119-L146, L179-L180) speaks of
    "live reverse-engineering of the firmware" and of trying the registers of a real one, and thanks others for "initial captures" without saying which command they show.
  - Barracuda X Chroma: SY `PROTOCOL.md` L3 says only that everything was checked on a real one. What it says it took from the code of Synapse 4 (`README.md` L49, `PROTOCOL.md` L104) are the mice, keyboards and laptops, not this headset.
  - Function key: OR `driver/razerkraken_driver.h` L65 puts it under "SET commands (verified from pcap captures)", but its own line (L90) says that the four values were found by trying them on a real V3, and `docs/v3_pro_protocol.md` lists no recording of it. For the V3 Pro nobody says that
    it was tried, and a command that works on a sister model says nothing about this one: since 2026-12-29 it is only shown there (coordinator).
  - The same README of justik13 (L144) says that Synapse offers sidetone up to 10 on the HyperSpeed and the headset takes 15. Since 2026-12-29 we offer 10 there, too, and the guard refuses more: we go no further than
    the maker for something that sounds in the ear (coordinator). A headset that has 11 to 15 is shown with that number and not changed by itself. **For the Barracuda X Chroma no source names Synapse's limit**: SY (`PROTOCOL.md` L45, `README.md` L27) has 0 to 15 and does not say
    whether that is Synapse's; the maker's limit is not known, and 15 stays as released.
- **Never sent:** `9E` (it asks and writes) and `DF` (low latency: it restarts the radio link).
- **Left out:** the bands of the equalizer; the coloured light of a Barracuda X Chroma and a Kraken V4 Pro; sidetone and balance of a Kraken V4 Pro and the balance of a V3 (nothing reads them, or the change is not proven); microphone presets (the names
  differ); the presets of a V3 (five frames for one change); voice prompts of a V3.
- **Kraken V3 Pro:** a serial port, not HID.

### BlackShark V3 X

Receivers `1532:057D` and, for Xbox, `0A5B`. A frame of its own (`headsets/guard/razer_x.rs`), in **feature** report 7 of interface 0, page FF82.

- **EV** evyrx/blackshark-linux `a5bb564` (`PROTOCOL.md`, `captures/`): captures of Razer Synapse with a real one for Xbox. **Official.** **OX** openrazer pull request 2899 `4afe386` (`driver/razerblackshark_driver.c`): asked, changed and read back on a real `057D`.

**Frame**, 64 bytes: `07 00 counter 00 00 00 n class number, n values`, byte 62 the exclusive or of bytes 3 to 60, byte 63 zero. The answer is fetched after 50 ms, up to four times: byte 1 is 2 for an answer, 1 for busy and 0 for a question that never ran, which is
asked again. It has the same counter, class and number. A headset that is off answers `FF` for everything.

| What | Read, write | Values | Source |
| :--- | :--- | :--- | :--- |
| battery | `07 80` | percent | EV L133-L139 |
| charging | `07 84` | 0 no | EV, `captures/synapse_restart.pcap`; OX L413-L427 |
| sidetone level | `18 83`, `18 03` | 0 to 15; 0 is off | write EV L95-L105, read OX L429-L469 |
| power-off timer | `07 83`, `07 03` | 1800, 2700 or 3600 seconds; "never" was not seen, so it is not offered | write EV L122-L131, read EV, the same capture |
| power saving | `07 88`, `07 08` | 0 or 1 | write EV L115-L120, read OX L527-L567 |
| noise filter of the microphone | `18 8F`, `18 0F` | 0 or 1 | write EV L107-L113, read OX L690-L730 |

- **The answer to a change proves nothing** (its values are zeros), and for a quarter of a second the old value is read (OX L73-L78). So it is read again after 0.3 seconds.
- **Linux** opens interface 0 only. On it are also media keys, telephone buttons and a second page of the maker's (FF90), where we send nothing; no keyboard (EV L6-L11).
- **Equalizer** (2026-12-28): `18 81` reads all ten bands, `18 01` with `00 01` and ten bytes sets them: dB from 0 to 6, with bit 7 for weaker. Write EV L68-L93, read OX L627-L654. All bands go together, so they are read just before a change.
  Whether a band is heard while one of the presets is chosen, no source says.
- **Left out:** the presets, because the sources name them differently.

## Astro

Bases of the A50: generation 4 (`9886:002C`, switch on "PC"), generation 3 (`9886:0015`), generation 5 (`046D:0B1C`) and A50 X (`046D:0B0B`). Facts collected on 2026-12-26 in [sources.md](research/headsets/sources.md) by another session; the session that built this
read that file, not the projects.

- **EF** tdryer/eh-fifty `57066cc` (`eh_fifty.py`) and **AC** demoriaan/astro-a50-control `97312e5` (`docs/PROTOCOL.md`): real ones of generation 4; AC has the codes of EF, so the two count as one. **HA** Sapd/HeadsetControl `580e62d` (`lib/devices/logitech_astro_a50_gen4.hpp`): another real one.
- **OA** BenStein1/OpenAstroCC `0d5857f` (`docs/A50-PROTOCOL.md`): a reading of Astro Command Center 1.0.226 with addresses, every change tried on a real generation 3. **Official.**
- **HG** Sapd/HeadsetControl `580e62d` (`lib/devices/logitech_astro_a50.hpp`): captures of Logitech G HUB with a generation 5. **Official.** **AB** nichtlegacy/AstroBar `2791fd6`: an A50 X.

**Generations 3 and 4**, interface 6, page FF32 usage 0074, report 2, 64 bytes: `02 command n values`; the upper two bits of `n` are a counter that comes back. Answer: `02 status n data`, status 2 good, 0 accepted without data, 1 an error with a text; `HID_ERROR_SLAVE_...` means that the
headset does not answer (HA L46-L47).

| What | Read, change | On | Data |
| :--- | :--- | :--- | :--- |
| is the headset on | `54` | 4 | bit 1; bit 0: it stands in the base |
| battery | `7C` | 4 | seven bits percent, bit 7 charging |
| balance | `72` | 4 | 0 all chat, 255 all game |
| preset, balance, battery | `72` with `01` | 3 | groups `02 field value 00`; field 3 the balance, 4 the battery |
| level 0 to 5: stream port microphone, chat, game, aux; microphone; sidetone | `68`, `62` | 3, 4 | `68 number live saved`, 0 to 100 |
| noise gate | `6A`, `64` | 4 | `6A live saved`: 0 streaming, 1 night, 2 home, 3 tournament |
| equalizer preset | `6C`, `67` | 4 | 1 to 3 |

- **A generation 4 is asked first whether its headset is on:** its base keeps the last level (HA L270-L291).
- **A generation 3, a generation 5 and an A50 X do not say that the headset is off.** So the app says "Base answers", never "On", and that the values may be the last ones; after the level stands "may be off". A low battery warns there only once the level went down since it was first read.
- **An answer does not name its question**, only the counter and, for some, the first bytes; and every open program sees every answer. EF always sends counter 0, so we use 1 to 3.
- **A change is live only:** it lasts until the base loses power. The page and `dcx` say so. Before a change the value is read; if that fails, nothing is sent. After it, it is read again, the preset up to eight times, because the base says the old one for a while (HA L410-L422).
- **Never sent:** `61` (it saves everything, also what other programs changed); `63` (bands; the short form is that of an A20); `64` on a generation 3, which wants 12 bytes; `74` and `75` on a generation 4 (the sources do not agree what they do); `DA`. Levels above 100 are refused, because the base takes them.
- **Linux** opens interface 6 of a generation 3 and 4. Its descriptor has one report and nothing else, no keyboard and no media keys (AC L9-L11; OA `evidence/hid-report-descriptor.hex`).

**Generation 5 and A50 X**, interface 8, the same page: `02 0C 03 00 command 0C`; the answer has the command at byte 4 and a length above 3. Our number does not come back in it (HG L53-L54). `06` battery: byte 6 percent, byte 8 not 0 while it stands in the base. `0A` balance: byte 6, 0 chat, 6 even, 12
game. No Linux rule: nobody quotes the descriptor.

**Left out:** the bands (the sources differ on their range); the volume of the alerts (it is how loud sounds are in the ear); the balance after switching on (`77`, `73`: what it does is not said); the equalizer of the microphone (`7B`, `71`: no names for a generation 4, and where the value is on a generation 3
is not noted); the power-off timer and the light of the base; every setting of a generation 5 (nobody has shown it read back) and of an A50 X (one project). Astro A20 and A30 have no good source; the A20 X has one.

## Razer with remote mode

The older frame, on usage page FF00. The receiver passes a question on to the headset only in **remote mode**. Switching that on is a change, small and for a moment; Razer Synapse does the same. Facts collected on 2026-12-26 in [sources.md](research/headsets/sources.md) by another session; the
session that built this read that file, not the projects.

- **RB** leag/razer-barracuda `ba3c537`: a reading of Razer Audio 30.0.0 for Android and of the receiver's firmware, tried on a real `0552`. **Official.** **BX** nightdevx/barracuda-x-battery `0511a01`: a real `0550`.
- **TT** TarikTopalovic/razer-barracuda-2.4-linux `cc57a8c`: captures of Synapse 4 with a real `053C`. **Official.** **NM** nanomad/openbarracuda `f98781e`: a reading of the logs and scripts of Synapse 4, and a real `0584`. **Official.**
- **HB** HeyOkay/HaloBattery `ee15d11`: a capture of Synapse with a real Barracuda Pro. **Official.** **OP** openrazer pull request 2862 `846cc49`: a capture of Synapse with a real BlackShark V2 Pro of 2023, every setting written and read. **Official.**

**Frame:** report 1 (`0552`, `053C`, `053A`) or 2, 64 bytes: `report 80 n`, with report 2 two more bytes (zeros, on the `0550` a CRC-16), then `50 41 group number body`; `n` counts from `50`. Answer: `50 49 group number`, four bytes, the length in two, then the data. On the `0550` the
receiver says after each report whether it took it (`O`) or is busy (`F`).

| What | Group, body | On | Data |
| :--- | :--- | :--- | :--- |
| remote mode on, off | `0E`, `02 E1 01`, `02 E1 00` | all | nothing reads it |
| is the headset there, without remote mode | `0E`, `01 E3` | 0552, 0550 | `02 00 E3` and 0 no, 1 yes |
| a value | `08`, `03 number 00 00` | all | `number 01 count values`; `02` in place of `01` is something nobody asked for |
| changing one | `08`, `04 number+80 00 01 value` | see below | |

Numbers: `21` battery in percent, `2A` charging, `13` equalizer preset (0 default, 7 game, 8 music, 9 movie, `FF` custom; on a V2 Pro no 0, and `FA` to `FE` for esports, which are shown and not offered), `18` sidetone on, `19` its level, `27` block Bluetooth calls, `2C` power-off timer in minutes.

- **Remote mode is off again in every way out:** after the answers, after an error, after no answer, and when the app closes; a test checks each.
- **Whether it is on cannot be read, but a headset answers only while it is.** So one question goes out before it is switched on. With an answer it is on already. When another program is heard as well, it is that program's and is left alone. When nobody is heard it may be left over from us (the app was killed): it is switched off once;
  if it is on again at the next reading, it is not ours and stays. That a program that is silent at that moment uses it cannot be seen.
- **It is asked seldom:** every five minutes, and when its page is opened, but not twice in a minute. All questions go in one remote mode. A Barracuda X is asked first whether its headset is there, which needs no remote mode; when it is not, the mode is not touched.
- **A BlackShark V2 Pro loses its first frame after 0.3 seconds of silence** (OP `driver/razerblackshark_driver.c` L97-L235). So remote mode is switched on before every question, up to three times, and off twice.
- **A preset of a V2 Pro** goes out in the order of Synapse, each frame after remote mode: ask `1E`, change `1D` to 1 (the ordinary family), change `13` (OP `blackshark_apply_preset_verified`; victor141516/razed `be0cf85`, `src/dev.rs` L212-L278). It can end on the last preset of the family; then all of it goes out again, four times at
  most. Nothing reads `1D` back; it is sent only here, and the preset that is read confirms it.
- **No answer is "no answer", not "off"**, but for a Barracuda X.
- **Linux** opens interface 3 of the `0552` only: beside this it carries volume and other media keys, and no keyboard (RB `docs/FIRMWARE_ANALYSIS.md` L100-L116). Of the others nobody lists what is on the interface.
- **Never sent:** every report that is not such a frame (`41` to `44`, `C2`, `D1`, `D2`: they restart the receiver or write its memory), the groups `06` and `07` (storage, reset, pairing), `F0` and `E5` of group `0E` (pairing), and of the headset `2D` (Bluetooth addresses), `14`, `15`, `16`, `56`, `66`.
- **Left out:** the bands of the equalizer; sidetone of a Barracuda X (RB heard nothing); every setting of the `053C`, which cannot be read back; the switch of the sidetone and the microphone modes of the `0584`, the same; every setting of the receiver `054E` and of a Barracuda Pro (no source).
- **BlackShark V2 Pro for PlayStation** (`1014`; Sapd/HeadsetControl `580e62d`, `lib/devices/razer_blackshark_v2_pro_ps.hpp`, which names Razer's updater and the headset's firmware 1.0.7: **official**) is never put in remote mode: that needs a command of group `06`, which the updater uses. It tells its battery by itself, when it is
  switched on and when the level changes. So its dongle stays open and is listened to, and only `0E`, `01 E6` goes out, once a minute: whether a headset is linked. Until it has told a level there is none.
- **Not built:** the receiver `054E` (one project, only its level); BlackShark V2 Pro of 2020 (`0528`: one source for what its states mean); Kraken V3 Pro (a serial port).

## Not built yet on 2026-12-26

See the end of each section. **None of those is recognised yet.** Astro A20 and A30 have no good source. What public projects say of each is in [sources.md](research/headsets/sources.md); they are built step by step from it.

## Models

| Model | Vendor:product | Battery | Sidetone | Power-off timer | Balance | Evidence from a real headset |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| SteelSeries Arctis Nova 7 Gen 2 | 1038:227E | read, % | **change**, 4 levels | **change** | read | HC: an owner read the sidetone back |
| SteelSeries Arctis Nova 7, 7X, newer firmware | 1038:22A1, 22A5, 22A9, 22AB, 22AD, 229E | read, % | **change**, not tried on these | **change**, not tried on these | read | L: capture of a `22A1`; the maker's description gives them the protocol of the `227E`, where a change was read back |
| SteelSeries Arctis Nova 5, 5X | 1038:2232, 2253, 2264 | read, % | **change**, 0 to 10 | **change** | read | HC and A: real ones read back. No save command is sent: one source has it |
| SteelSeries Arctis Nova 7, 7X, first firmware | 1038:2202, 2206, 223A, 227A | read, 5 steps | sent without a check | the same | read | HC and K |
| SteelSeries Arctis 7+ | 1038:220E, 2236 | read, 5 steps | sent without a check | the same | read | HC; L: capture of the sibling `2212` |
| SteelSeries Arctis Nova Elite | 1038:2244, 2270 | read, % | sent without a check | **change**, 7 choices, not tried | – | ASM: read |
| SteelSeries Arctis Nova Pro Omni | 1038:2290 | read, % | sent without a check | the same | – | HC: battery; ASM: captures of the maker's app |
| SteelSeries Arctis GameBuds, GameBuds X | 1038:230A, 2317 | read, %, left and right | sent without a check | **change**, not tried | – | HC and L: battery |
| SteelSeries Arctis Nova 7P, newer firmware | 1038:22A7, 2298 | read, % | it has none | **change**, not tried | not shown | ASM: equalizer |
| SteelSeries Arctis Nova 4, 4X | 1038:12F2, 12F6 | read, 5 steps | sent without a check | the same | read | none |
| SteelSeries Arctis 7P, 7X Wireless (first ones) | 1038:12D5, 12D7 | read, % | not offered: one source on these | the same | – | HC |
| SteelSeries Arctis 1 Wireless | 1038:12B3, 12B6, 12D0, 12D2 | read, % | sent without a check | the same | – | HC: made with an owner's headset; L |
| SteelSeries Arctis 7 (2018, 2019) | 1038:1260, 12AD | read, % | sent without a check | the same | not read yet | HC and K; L: an owner's log of a `12AD` |
| SteelSeries Arctis Pro Wireless | 1038:1290 | read, 5 steps | **change**, 0 to 9 | **change**, to 120 minutes | – | L: an owner's answer to `40`; K: its author found what tells the two answers apart |
| SteelSeries Arctis 9 | 1038:12C2 | connected or off; no level | **change**, 4 levels, nobody heard it | **change**, to 90 minutes, nobody tried it with the headset on | – | steelmc 7f97b20b: every setting changed, read back and put back on a real transmitter, with the headset off |
| SteelSeries Arctis Nova Pro Wireless | 1038:12E0, 12E5, 225D | read, 9 steps | **change**, 4 levels, not tried | **change**, 7 choices, not tried | – | none for the changes |
| SteelSeries Arctis Nova 3P, 3X Wireless | 1038:2269, 226D | read, % | **change**, 0 to 10, not tried | **change**, not tried | – | none |
| SteelSeries Arctis 7P+, 7X+ | 1038:2212, 2216 | read, 5 steps | sent without a check (7X+ alone) | the same | – | L: an owner's capture of a `2212` |
| SteelSeries Arctis Nova 7P | 1038:220A | read, 5 steps | it has none | sent without a check | not shown: a real one always says 64 (HC `steelseries_arctis_nova_7p.hpp` L11-L12) | HC issue 450 |
| Logitech G733 | 046D:0AB5, 0AFE | read, words | **change**, 0 to 100 | **change** | – | S: two dumps with sidetone and timer |
| Logitech G733 (third id) | 046D:0B1F | read, words | **change**, 0 to 100 | **change** | – | HC 17fc34f `logitech_g633_g933_935.hpp` L38 and OpenRGB 04aeccb4 name it a G733; g-lite c73c2212 (MIT) `app/FoundDevice.cs` L145-L153: its timer is set by another program. Its battery words are from G HUB's own model (battery-hub b4062f7d). Nobody is on record who tried the sidetone |
| Logitech G933 | 046D:0A5B | read, words | **change** | **change** | – | G: captures; S: dump |
| Logitech G935 | 046D:0A87 | read, words | **change** | **change** | – | S: dump with sidetone; K: battery; g935-linux: timer read and set |
| Logitech G533 | 046D:0A66 | read, words | not offered: sources disagree | not offered: one source | – | G cb79d38: its battery measured from full to empty; HC 17fc34f `logitech_g533.hpp` L44-L63; Solaar names it |
| Logitech G535 | 046D:0AC4 | read, words | **change** | **change** | – | S: dump with both; HC checks the echo |
| Logitech PRO X Wireless | 046D:0ABA | read, words | **change** | **change** | – | S: dump with sidetone; famulus: recording of the timer set and read back |
| Logitech PRO X 2 LIGHTSPEED | 046D:0AF7 | read, % | **change**, 0 to 100 | **change** | – | GL: a report of a real one, and both changes taken, heard and read again on it; S: dump |
| Logitech G522, G325, PRO X 3 LIGHTSPEED | 046D:0B18, 0B21, 0B45 | read, % | **change**, 0 to 9 | **change** | – | HC: answers and changes of real ones; Solaar: a real G522 |
| Astro A20 X | 046D:0B35 | read, % | not offered: no source | not offered, same | – | HC: battery |
| Corsair Void Elite Wireless | 1B1C:0A51, 0A55, 0A75 | read, % | not offered: sources disagree | not offered: no source | – | K, HC, O |
| Corsair Void Wireless, Void Pro Wireless | 1B1C:0A2B, 1B23, 1B27; 0A14, 0A16, 0A1A | read, % | not offered: sources disagree | not offered: no source | – | torvalds/linux c912c0c `hid-corsair-void.c` L791-L810; HC 8607b29 `corsair_void_rich.hpp` |
| Corsair HS80 MAX Wireless v2 receiver | 1B1C:2A1A | read, % | not offered: only in software mode | not offered, same | – | HaloBattery ee15d11b `docs/protocols.md` L76 (a real one, also charging); OpenLinkHub cad8201d |
| Corsair Virtuoso RGB Wireless XT | 1B1C:0A64 | read, % | **change**, stored gain 0 to 100% | **change**, never or 1 to 90 minutes | – | HeadsetControl 17fc34f, wireless XT; light brightness 0% or 100% as well |
| Corsair Virtuoso RGB Wireless SE | 1B1C:0A3E, 0A40 | read, % | not offered | `0A3E`: **change**, never or 1 to 60 minutes; `0A40`: not offered | – | HC 17fc34f: a real SE; battery-hub b4062f7d (MIT): a scan of a real 0A40; OpenLinkHub 4bf0a06 has the same questions |
| Corsair HS80 RGB Wireless | 1B1C:0A6B | read, % | not offered | **change**, never or 1 to 60 minutes | – | ST1CKEL/HS80_Control 7164ead8 (GPL-3.0): a real one; OpenLinkHub |
| Corsair Void Wireless v2 | 1B1C:2A08 | read, % | **change**, 0 to 100% | **change**, 1 to 60 minutes | – | HC; battery-hub: a real one on Windows |
| Corsair Virtuoso MAX, HS80 MAX Wireless | 1B1C:2A02, 0A97 | read, % | **change**, 0 to 100% | **change**, never or 1 to 60 minutes | – | HC: a real HS80 MAX, also its charging; for the MAX nobody is named; OpenLinkHub |
| HyperX Cloud II Wireless (HP) | 03F0:018B, 0696 | read, % | **change**, on or off | **change** | – | H and HC; lowerx for the sidetone, on a sister |
| HyperX Cloud III S Wireless | 03F0:02CC, 06BE | read, % | **change**, on or off | **change**, 10, 20 or 30 minutes; "never" has two forms and is left out | – | HC, H and Hyperx-LINUX, different owners |
| HyperX Cloud III Wireless | 03F0:05B7, 0C9D | read, % | **change**, on or off | **change** | – | headset-firmware-re: set, read back and restored on a `05B7`; `0C9D` not tried |
| HyperX Cloud Alpha Wireless | 03F0:098D | read, % | not offered: `05` is the sidetone for H, the muted microphone for Ungenuity | **change** | – | HC, HyperBatteryMonitor, hyperx-cloud-alpha-battery |
| Audeze Maxwell, PlayStation dongle | 3329:4B19 | read, % | **change**, 0 to 31 | **change**, never or 5 to 240 minutes | – | AC: its author made each change and read it back; sidetone and presets also by ear |
| Audeze Maxwell, Xbox dongle | 3329:4B18 | read, % | **change**, not tried | **change**, not tried | – | its battery was read; no change was tried |
| Audeze Maxwell 2, Xbox dongle | 3329:4B28 | read, % | **change**, 0 to 31 | not offered: nobody changed it on a real one | – | AL: preset, noise filter and sidetone changed |
| Sony INZONE H9 II | 054C:0FA8 | read, % | **change**, 0 to 10 | **change**, never or 5 to 180 minutes | **change** | IS: every change |
| Sony INZONE Buds | 054C:0EC2 | read, %, left, right and case | **change**, 0 to 10 | **change**, never or 15 minutes | **change** | OI: every change |
| Sony INZONE H5 | 054C:0EBF | read, % | not offered: one source | not offered: no source | – | HaloBattery: its battery |
| Razer BlackShark V2 HyperSpeed | 1532:0565 | read, % | **change**, 0 to 10 | **change**, never or 15 to 60 minutes | – | SL: every change |
| Razer Barracuda X Chroma | 1532:0574 | read, % | **change**, 0 to 15 | **change**, the same | – | SY: every change |
| Razer Kraken V4 Pro | 1532:0568 | read, % | not offered: cannot be read back | not offered: no source | – | KD: battery and presets |
| Razer BlackShark V3 Pro, V3 | 1532:0577, 057A | read once, then told, % | **change**, 0 to 15 | **change**, the same | **change** (V3 Pro) | OR: both; 30 minutes written and read on a V3 |
| Razer BlackShark V3 X | 1532:057D, 0A5B | read, % | **change**, 0 to 15 | **change**, 30, 45 or 60 minutes | – | OX: every change on a `057D`; EV: on a `0A5B` |
| Razer Barracuda X (2022) | 1532:0552, 0550 | read, % | not offered: no effect heard | **change**, never or 5 to 60 minutes | – | RB, BX: every change |
| Razer Barracuda | 1532:053C | read, % | not offered: cannot be read back | not offered, same | – | TT: battery |
| Razer Barracuda, newer receiver | 1532:0584 | read, % | **change**, 0 to 15 | **change**, never or 15 to 60 minutes | – | NM: both |
| Razer Barracuda Pro | 1532:053A | read, % | not offered: no source | not offered, same | – | HB: battery |
| Razer BlackShark V2 Pro (2023) | 1532:0555; 0583 and 0A49, not tried on these | read, % | **change**, 0 to 10 | **change**, never or 15 to 60 minutes | – | OP: every change |
| Razer BlackShark V2 Pro for PlayStation | 1532:1014 | told, % | not offered: no source | not offered, same | – | HeadsetControl: battery |
| Astro A50, generation 4 | 9886:002C | read, % | **change**, 0 to 100 | not offered: contradictory | read | EF, AC and HA: every change |
| Astro A50, generation 3 | 9886:0015 | read, % | **change**, 0 to 100 | not offered: no source | read | OA: every change, put back |
| Astro A50, generation 5 | 046D:0B1C | read, % | not offered: not shown to be read back | not offered, same | read | HG: battery |
| Astro A50 X | 046D:0B0B | read, % | not offered: one source | not offered, same | read | AB: battery |
| Audeze Maxwell 2, PlayStation dongle | 3329:4B29 | read, % | **change**, not tried | not offered, same | – | none |

"Sent without a check": the headset never says what it is set to. Since 2026-12-26 a value can be sent, and is never shown as the state (owner; `docs/try-it.md`).

Known disagreements, and what we do:

- **Corsair sidetone.** K and HC send `FF 0B 00 FF 04 0E FF 05 01 04 00 xx` with 200 to 255; O sends `01` in place of the
  second `FF`, another scale, and `CA 05` first. Nor can it be read back. Never sent.
- **PRO X Wireless timer, settled on 2026-12-24.** HC sends it to feature index 7; S's dump and famulus' recording of a real one have
  it at index 6. We ask the headset for the index, so a fixed one is never used.
- **Cloud II Wireless "is it connected" (`01`).** H found that it resets the headset's state and can unmute the microphone.
  Never sent, so this headset can only be "no answer", not "off".

## Which interface is opened

A node is opened only if **all** of these fit, read from `sysfs` before opening it: USB bus, vendor, product, interface
number, a top-level collection with the usage page and usage, and an output report with the id (of a BlackShark V3 X a feature report). After opening and before
the first byte, the node's device number must be the one `sysfs` has for it, and everything is checked again.

| Family | Interface | Usage page:usage | Output report | Source |
| :--- | :--- | :--- | :--- | :--- |
| SteelSeries | 3 | FFC0:0001 | none numbered (0) | HC, K, L |
| SteelSeries Nova Elite, Nova Pro Omni | 3 | FFC0:0001 | 01 | HC and ASM on real ones |
| SteelSeries Nova 4 | any: nobody has seen it | FFC0:0001 | none numbered (0) | L |
| SteelSeries Arctis 1 | 3 | FF43:0202 | 06 | HC, L |
| SteelSeries Arctis 7 | 5 | FF43:0202 | 06 | HC, L |
| SteelSeries Arctis Pro Wireless | 0 | FF00:0001 | none numbered (0) | L, K |
| Logitech PRO X 2 | 3 | FFA0:0001 | 51 | GL's report, HC |
| Logitech G522, G325, PRO X 3; Astro A20 X | 3; 5 | FFA0:0001 | 50 | HC, on real ones |
| Logitech (not G535) | 3 | FF43:0202 | 11 | HC, S |
| Logitech G535 | 3 | 000C:0001 | 11 | HC, S |
| Corsair | 3 | FFC5:0001 | C9 | HC, O |
| Corsair Virtuoso, HS80 RGB; Void Wireless v2, Virtuoso MAX, HS80 MAX | 3; 4 | FF42:0001 | 02 | HC; battery-hub `src/main/hid/drivers/table.js` L1077-L1093 for the second group. That the MAX ones have the usage of the Void v2 is its reading, not a scan of each |
| Audeze Maxwell, Maxwell 2 | any: its number changes | FF13:0001 | 06 | AC, AL on real ones |
| Sony INZONE | 5 | FF04:0001 (H5: any usage of the page, because two sources differ) | 02 | IS, OI; HaloBattery |
| Razer | 3 (0565, 0574), 4 (0568), 5 (0577, 057A) | FF14, any usage | 02 | SL, KD, SY; HaloBattery |
| Razer with remote mode | 3; any (053A: not written down) | FF00:0001 (0552, 053C, 053A: any usage) | 01 (0552, 053C, 053A), 02 (the others, and 1014) | RB, BX, TT, NM, HB, OP |
| Astro A50 | 6 (generations 3 and 4), 8 (5 and A50 X) | FF32:0074 | 02 | EF, AC, OA; HG |
| Razer BlackShark V3 X | 0 | FF82:0001 | 07, a feature report | EV, OX |
| HyperX Cloud II | 3 | FF90:0303 | 06 | HC; real ones: hex-dump/perihub issue 478, wushuai0802/myfinder-device-battery issue 4035 |
| HyperX Cloud III S | 3 | 01C0:0001 | 0C | HC |
| HyperX Cloud III Wireless | 3 | FF13:0001 | 66 | H, headset-firmware-re |
| HyperX Cloud Alpha Wireless | 3 | FF43:0202 | 21 | s0ng1v/Octans issues 51 and 52, real ones |

**Corrected on 2026-12-24:** the Cloud II was looked for on interface 0, so it could not be found. HC's 0 means "the first one found"
there (`lib/device.hpp` L96).

No source prints a whole report descriptor for these, so whether each one declares the report under the listed page is
what an owner's check must show first. If it does not, the headset is simply not listed; nothing is sent.

## Frames

Hex, without the zero padding to the declared length. `->` is what we send, `<-` the answer. Both sources of every id are
beside it in `SENT`.

| Family | Request | Bytes | Answer |
| :--- | :--- | :--- | :--- |
| SteelSeries | status | `-> 00 B0` | `<- B0 connection battery charging game chat`: connection 3 on, 1 and 2 off; charging 1 yes, 2 plugged in, 3 on battery |
| | audio settings | `-> 00 20` | `<- 20 microphone sidetone limiter` |
| | power settings | `-> 00 A0` | `<- A0 minutes light` |
| | set sidetone, timer | `-> 00 39 0..3`, `-> 00 A3 minutes` | none; then `-> 00 09` (save), 1.6 s of silence, status, and the read above |
| Arctis 1 | status | `-> 06 12` | `<- 06 12 connection battery`: 3 on, 1 off |
| Arctis 7 | connection | `-> 06 14` | `<- 06 14 connection`: 3 on, 1 off |
| | battery, only if it is on | `-> 06 18` | `<- 06 18 battery`; above 100 it is "full" and no percentage (K: "sometimes overreports") |
| Arctis Pro Wireless | connection | `-> 00 41 AA` | `<- 04 02` on, `02 02` off. No report id and no command: the second byte tells the two answers apart |
| | battery, only if it is on, 0.3 s later | `-> 00 40 AA` | `<- step 00`, 0 to 4 |
| Logitech | find a feature | `-> 11 FF 00 0D hi lo` | `<- 11 FF 00 0D index type version`; index 0: not there |
| | battery (`1F20`) | `-> 11 FF i 0D` | `<- 11 FF i 0D mV mV state`: 1 on battery, 3 charging, 7 full; all 0: off |
| | timer | `-> 11 FF i 1D`, `-> 11 FF i 2D minutes` | the same value back; only from feature version 2 |
| | sidetone (`8300`) | `-> 11 FF i 0D`, `-> 11 FF i 1D 0..100` | the same value back |
| | error | | `<- 11 FF FF i function code` |
| Logitech PRO X 2 | where the bridge is | `-> 51 05 00 00 0D 00 03` | `<- 51 06 00 00 0D 03 type version`; not 3: nothing else is sent |
| | is a headset connected | `-> 51 03 00 03 0D` | `<- 51 08 00 03 0D x x 00 n x`: 1 on, 0 off |
| | a question to the headset | `-> 51 n+5 00 03 1D 00 n` and `00 index function/D ...`, n bytes | first `<- 51 03 00 03 1D`, passed on; then `<- 51 m+5 00 03 10 00 m` and `00 index function/D ...`, m bytes |
| | find a feature | index 0, `0D`, `hi lo` | index, type, version |
| | battery (`0104`) | `0D` | `% % state`: 0 on battery, 1 and 2 charging, 3 full |
| | sidetone (`0604`, versions 0 and 1) | `0D`; `1D 01 0..100` | `01 01 level`; then the question again |
| | timer (`0108`, versions 0 to 2) | `0D`; `1D minutes` | `minutes`; then the question again |
| Corsair | status | `-> C9 64` | `<- 64 buttons level connection state`: connection 177 on; the level's top bit is the microphone arm |
| Corsair, newer | battery, charging, which headset | `-> 02 09 02 0F`, `10`, `12`; 9 is the headset, 8 its receiver | `<- 01 f 02 s value`, low byte first: `f` 1 from the headset, 0 from the receiver; `s` 5 is "no such number", so no headset. Battery in tenths of a percent, charging 1 yes, 2 no. The answer does not name the number, so a level below 1 % is not taken |
| | before that, on interface 4 | `-> 02 08 02 13`, `02 08 02 12` | what HC asks to wake the receiver without the software mode; the answers are not used |
| Cloud II | battery, charging, timer | `-> 06 FF BB 02`, `03`, `07` | `<- 06 FF BB 02 . . . level`; `<- 06 FF BB 03 state`; `<- 06 FF BB 07 minutes` |
| | set timer | `-> 06 FF BB 22 minutes` | an echo; then the read above |
| | sidetone | `-> 06 FF BB 06`, `-> 06 FF BB 21 0..1` | the same command back; then the question |
| Cloud III S | connection, battery, charging | `-> 0C 02 03 01 00 02`, `06`, `48` | `<- 0C 02 03 01 00 c value`: 2 is on; battery `FF` is off |
| | set sidetone | `-> 0C 02 03 00 00 0D 0..1` | then the question `16` |
| | sidetone, timer | `-> 0C 02 03 01 00 16`, `4B` | the value; the timer in seconds, two bytes |
| | set timer | `-> 0C 02 03 00 00 4A` and the seconds, two bytes | then the question `4B` |
| Cloud III | connection, battery, charging, sidetone, timer | `-> 66 82`, `89`, `8A`, `84`, `85` | the same command and the value |
| | set sidetone, timer | `-> 66 01 0..1`, `-> 66 02 minutes` | then the question |
| Cloud Alpha | voice prompts: omarafifi-1/Ungenuity 6004b73 (MIT; a real one, firmware 41.8, its answer in the tests), HC; the question also in H. `10`, sidetone, is closed: see "Not offered" | `-> 21 BB 09`; `21 BB 13 v`, 0 or 1 | `09` and the value |
| Cloud Alpha | connection, battery, charging, timer | `-> 21 BB 03`, `0B`, `0C`, `07` | the same command and the value |
| | set timer | `-> 21 BB 12 minutes` | then the question |

The low half of the function byte (`D`) is ours: the answer to another program's question has another one there and is
not taken for ours.

## What confirms a change

Rule A5. Only a value the headset gives after the change:

- SteelSeries and Cloud II: the value read back. The SteelSeries dongle repeats settings for a headset that is off (HC,
  `steelseries_arctis_nova_5.hpp`), so the headset must be on before and after, or nothing is sent and nothing confirmed.
- Logitech: the echo, and then the value read back.
- PRO X 2, G522, G325, PRO X 3: it is connected, the headset answers the change, and the value is read back.
- Cloud III S, Cloud III and Cloud Alpha: the value read back. Until 2026-12-24 the two questions of the Cloud III S (`16`, `4B`) had
  one source; Hyperx-LINUX is the second.

**Open point, Arctis Nova 7 Gen 2 timer.** The answer to `A0` was seen on two siblings (Nova 5 and Nova 3 Wireless, in A) and is in the maker's specification, but
no source shows it from a `227E`. No source says that a timer change (`A3`) was timed on a `227E` either. If it stays silent there, a timer change ends as
"not confirmed" with the last confirmed time still shown as that, and the next read shows no time at all; when nothing was ever read, the
timer cannot be changed. Decided 2026-12-22 by the coordinator: the timer stays, checklist item 6 settles it. Tests:
`a_timer_whose_read_back_stays_silent_is_not_confirmed` (dc-api) and `..._ends_as_not_confirmed` (dc-app).

## Battery words

A percentage is shown only where the headset sends one. The rest are words.

- **Five steps** (Nova 7 first firmware, Arctis 7+, Arctis Pro Wireless): 0 critical, 1 low, 2 normal, 3 high, 4 full. HC, K and L turn them
  into 0, 25, 50, 75 and 100 %; we do not.
- **Voltage** (Logitech): below 10 % critical, below 25 % low, below 60 % normal, else high, each by two curves, and
  the emptier word counts. "Full" only when the headset says so (state 7). The curves in mV at 10, 25 and 60 %:

| Model | Curve A | Curve B |
| :--- | :--- | :--- |
| G933, G935 | 3546, 3592, 3640 (K) | 3570, 3595, 3701 (G, `maps/0A5B/discharging.csv`) |
| G733 | 3500, 3675, 3850 (HC, `LOGITECH_G633`) | 3671, 3734, 3859 (S, one curve for all) |
| G533 | 3703, 3770, 3920 (HC) | 3590, 3680, 3768 (G, `maps/0A66/discharging.csv`, measured on a real one) |
| G535 | 3686, 3748, 3889 (HC) | S |
| PRO X Wireless | 3693, 3760, 3894 (HC) | S |

  HC and S give a few points; the values between them are ours, on a straight line.
- **While charging** the Logitech voltage is too high, and the Corsair level is about 54 too high (K). No level is shown
  then, only that it is charging.

## When Linux already has the level

Linux's own drivers report the battery of the Corsair Void family, the G935 and, in the newest versions, many Arctis
headsets. That level is used and the headset is not asked for it again. Six traps, all in K:

- the Arctis driver says **100** before its first reading and while the headset is off; only `status` then says "Unknown";
- it turns the five steps into percentages, and the Logitech driver works its percentage out from the voltage: both become
  words again;
- the Corsair driver passes on the level that is wrong while charging;
- the Arctis driver says "Discharging" for an Arctis 1, 7 or Pro Wireless that charges: none tells it, so nothing is said about charging;
- the driver for the PRO X 2 calls one of the two states that mean charging "Discharging", so that headset is asked itself. The software id keeps its answers and ours apart;
- the Nova status also carries the balance, so on those the status is still asked for, for the balance.

## Not offered

**Voice prompts of a BlackShark V3 and V3 Pro** (read 2026-12-29, openrazer pull request 2794, `3d48ab3`): `docs/v3_pro_protocol.md` L205-L211 has the change `E5` with two values, from a recording of Synapse with a V3 Pro (L284); the code sends three with another length (`driver/razerkraken_driver.c` L2169-L2185) and
says that nobody of them tried its V3 Pro code (L404-L406). And the question it uses, `66`, does not pair with `E5` as every other pair does (`65`, which is the balance there). So neither the bytes nor the read-back are settled. A look at that recording opens it.

| Headset | Why |
| :--- | :--- |
| HyperX Cloud II Wireless (0951:1718) | One source: HC took it from H |
| HyperX Cloud Flight, Cloud II Core | One source, or a voltage with two very different curves |
| Logitech G533: sidetone, timer | HC and G send different sidetone commands; the timer is in HC alone |
| SteelSeries Arctis Nova 7X `2258`, `22A4` | The sources disagree on which firmware these ids mean |
| SteelSeries Arctis 9: battery level | The transmitter gives a voltage, and the two that make a percentage of it do not say how |
| SteelSeries Arctis 1 Cyberpunk; Arctis Pro | One source for each of their ids |
| Logitech G633 `0A5C`, G635 `0A89` | G HUB has the ids (g-lite, `docs/research/app-device-descriptors.md` L122-L125), but only HC says how a voltage becomes a level there, and no dump shows their features |
| HyperX Cloud Flight `0951:16C4`, `1723` | HC and HyperHeadset ask the same and make nearly the same level of a voltage (3754 mV: 37 and 35 %), but HyperHeadset names kondinskis/hyperx-cloud-flight as its start and HC does not say where its question is from, so they may be one source. An answer of a real one opens it |
| HyperX Cloud Alpha 2 Wireless `03F0:08BE` | One source (HC, a real one). It writes all its settings back at once |
| Corsair lights beyond the XT; the sidetone of the Virtuoso SE and HS80 RGB; anything on `0A40` and `2A1A` | Only in software mode, and not written by two projects for that model |
| Corsair HS55, HS70, the first Virtuoso; the Xbox receivers 2A03, 2A05, 2A0C, 2A0F, 2A12; HS70 0A38 and 0A4F, and the Void ids 0A0C, 1B25, 0A17 and the like | One source each (OpenLinkHub), or a second that names it as its source |
| Corsair headsets on their own cable (0A62, 0A3D, 0A69, 2A09) | Wired access is outside the owner-approved XT receiver scope |

## Corsair receiver settings in a short visit in software mode

These Corsair headsets take a change only in software mode (property `03` = 2). The visit is allowed for exactly the receivers below: the Virtuoso XT
(`0A64`) first, the other five **allowed by the owner 2026-12-30**. **Nobody is known to have tried our exact way**, on any of them. A test keeps the list
of ids; every other id is refused.

On the interface with the settings (`FF42:0001`, interface 3 or 4 as in the table above), a read sends `02 09 02 PP`, and a write sends
`02 09 01 PP 00` followed by a little-endian 32-bit value; `02 08 ..` is the receiver itself. Replies are 64 bytes and begin with `01 01 OP STATUS`
(`01 00` from the receiver). The reply echoes the operation, so it cannot identify the property by itself.

| Property | Setting |
| --- | --- |
| `03` | Enter software mode (2), restore hardware mode (1) |
| `47` | Stored sidetone gain, 0–100% (`46`, sidetone on or off, is not written) |
| `0D`, `0E` | Power-off timer off or on, delay in milliseconds |
| `02` | Lighting brightness, 0% or 100% |

| Receiver | Model | Changed | Receiver switched too | Sources of the writes |
| --- | --- | --- | --- | --- |
| 0A64 | Virtuoso RGB Wireless XT | sidetone, timer (never, 1–90 minutes), brightness | no | [HeadsetControl](https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_virtuoso_xt.hpp#L150-L228) (real), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosorgbXTW/virtuosorgbXTW.go#L248-L265) |
| 0A3E | Virtuoso RGB Wireless SE | timer (never, 1–60) | no | [HeadsetControl](https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_virtuoso_xt.hpp#L196-L228), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosoSEW/virtuosoSEW.go#L1009-L1032) |
| 0A6B | HS80 RGB Wireless | timer (never, 1–60) | yes | [ST1CKEL/HS80_Control](https://github.com/ST1CKEL/HS80_Control/blob/7164ead8fee4175f911589d83920daec78eb1254/src/hs80_control/controller.py#L919) (a real one; its NOTICE says OpenLinkHub and HeadsetControl informed it), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/hs80rgbW/hs80rgbW.go#L1044-L1067) |
| 2A02 | Virtuoso MAX Wireless | sidetone, timer (never, 1–60) | yes | [HeadsetControl](https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_void_v2w.hpp#L176-L280), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/virtuosomaxW/virtuosomaxW.go#L233-L280) |
| 0A97 | HS80 MAX Wireless | sidetone, timer (never, 1–60) | yes | [HeadsetControl](https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_void_v2w.hpp#L176-L280), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/hs80maxW/hs80maxW.go#L240-L280) |
| 2A08 | Void Wireless v2 | sidetone, timer (1–60, not "never") | yes | [HeadsetControl](https://github.com/Sapd/HeadsetControl/blob/8607b295be4866fd8b7c1dc2993a82a1eef2d780/lib/devices/corsair_void_v2w.hpp#L176-L280), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub/blob/4bf0a064de6a4540d3480e85c2b7d1e39951d601/src/devices/voidV2W/voidV2W.go#L246-L290) |

The ranges are those both projects have: HeadsetControl takes up to 90 minutes, OpenLinkHub up to 60. "Receiver switched too" is how both projects of
that model do it (for the SE, only HeadsetControl's way, which switches the headset alone, is taken). **No recording shows these models answering the
reads** `03`, `47`, `0D` and `0E`: the values are read before anything is written, so where one does not answer, nothing is changed and the page shows no value.

Kept closed: `0A40` (the SE's newer receiver) and `2A1A` (HS80 MAX v2), for which only OpenLinkHub writes; the sidetone of the SE (HeadsetControl saw
it only on the XT, OpenLinkHub has none) and of the HS80 RGB (no project sends it as a property); "never" on the Void Wireless v2 (OpenLinkHub does not
list it).

Device Center has not tried this on hardware. Before a change, the app and `dcx` warn about a short pop and wait at least 30 seconds after the computer
wakes. A recovery note is written before switching mode, and both the headset and, where switched, its receiver are brought back on every exit, at the
next start of the app or `dcx`, and with **Try now** or `dcx headset restore <headset>`. A change counts only when it is read back after the return.
Nothing changes it from a scene, a game profile or "One colour". Microphone mute and the cabled headsets are outside this approval.
[HeadsetControl hardware tests of the XT](https://github.com/Sapd/HeadsetControl/pull/570).

## Never sent

`NEVER_SENT` has each with its reason: factory reset, pairing mode, the volume limiter (hearing protection), firmware update
and device reset features, the Corsair alert sound, light chip registers and microphone mute. Software mode stays closed in the generic headset guard. The owner approved a separate, scoped encoder for the receivers of the section above.

## Access on Linux

`packaging/linux/60-device-center-headsets.rules` gives the person at the computer (`uaccess`) access to the listed
dongles, but not to the Xbox dongle of the Audeze Maxwell ([why](#audeze-maxwell)), not to the Sony INZONE H5, the Razer Kraken V4 Pro and the Razer receivers with remote mode but the `0552`, the Astro A50 of generation 5 and the A50 X, not to the Logitech G522, G325 and PRO X 3, the Astro A20 X and the SteelSeries Arctis Nova 4, and of a SteelSeries Arctis Nova Elite, Nova Pro Omni and GameBuds, a Maxwell 2, an INZONE H9 II, the INZONE Buds the other Razer headsets and the other Astro A50 only to the one listed interface; a test compares it with `MODELS`. The .deb installs it, and the Linux archive carries it for a manual install. A
dongle that was plugged in before must be plugged in again. Without access the app says so and what to do
(`dc_api::headsets::NO_ACCESS`); a level Linux itself reports is still shown. A Flatpak cannot install the rule.

## Hardware checklist (Linux)

For each headset: model, `lsusb` ids, kernel version, headset firmware, date.

1. `dcx headset list` before the rule is installed says "no access" and what to do; after installing it and plugging the
   dongle in again, the headset is listed. If it is never listed, attach `report_descriptor` of the dongle's nodes.
2. The battery agrees with the headset's own voice or the maker's app, on battery and while charging.
3. Switch the headset off: within 15 s to a minute it is "off or out of reach" and its values are stale. On again: read again.
4. Pull the dongle out: "dongle unplugged".
5. Sidetone, where offered: change it, hear it change, switch the headset off and on, and look whether it was kept.
6. Power-off timer, where offered: set the shortest, leave the headset silent, and time it.
   On an Arctis Nova 7 Gen 2 also note whether the current time is shown at all, and whether a change ends as confirmed.
7. Balance: turn the dial, `dcx headset status` again.
8. Sound and microphone keep working while the headset is read and changed.
9. The app: the headset is in the sidebar and on Home, its page says the same as `dcx headset status`, and a change made on the page is
   heard on the headset.
