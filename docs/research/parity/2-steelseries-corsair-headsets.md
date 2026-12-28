# SteelSeries GG, Corsair iCUE, and all gaming headsets with a USB dongle

Work list for building sessions, by a research session on 2026-12-28. Not checked line by line: read each source again before building on it.

Read on 2026-12-28 against /home/user/wt/ocreview (0.1.31). Nothing was built, run or changed there. Game controllers, ASUS and Rapoo are left out.

**Words.** *now* = one official source, or two separate ones. *Try it* = one ordinary source, and the old value can be read. *no* = the rule or a list forbids it today.
*Send* = our existing page for changes that cannot be read back. Effort S = a day or less, M = a few days, L = a week or more (guesses).
"People" is my guess from how well the model is known; I found no counted numbers.

**Sources** (all opened as git clones; the commit is part of the proof):
- LAM = elegos/Linux-Arctis-Manager 1ccd4e47, GPL-3, `daemon/device-configs/base_arctis_*.yaml`. SteelSeries' own device files retold; `docs/v3-backlog.md` L335-L474 names the `.device` file for each family.
  Our `sources.rs` lists only its Nova Pro Wireless file as official. **The other files have the same standing. First step of items 2, 3, 10, 11, 12: add them to `OFFICIAL`.**
- SM = milescoviello/steelmc c3555bcf, MIT. Parts written from the handler of each command in the firmware: `apex-analog/`, `arctis/`, `aerox/`. Its `devices/families/*.json` is weaker.
- OMM = OpenMouse mouse-protocol ef29e64d; OMK = OpenMouse keyboard-protocol dc94eed9; both AGPL-3 (take facts, no code). They name files of GG 121.0.0 and 108.3.0.
- SSGG = Ven0m0/steelseriesgg-rs 15572915, MIT. `docs/development/gg-keyboard-apis.md` lists the commands in GG's own keyboard files, by file name.
- HC = HeadsetControl 17fc34ff, GPL-3, `lib/devices/`. OLH = OpenLinkHub 4bf0a064, GPL-3, `src/devices/`. HH = HyperHeadset 45757661, GPL-3. HALO = HaloBattery ee15d11b, GPL-3. RC = rivalcfg 189ff05f, WTFPL.
- LOGI = Logitech's own papers in `research/drive-download.zip` of mevdschee/logirgb 210216ec (already official in our code).
- OUR-S = our `docs/research/headsets/sources.md`, which holds the exact links for Razer, Astro, Audeze and INZONE.

Path short names: `ss/` = crates/dc-protocol/src/input/steelseries/, `co/` = .../input/corsair/, `hs/` = crates/dc-protocol/src/headsets/.
## A. Work list, best first
**1. SteelSeries: magnetic keys of the Apex Pro, first control family.** Models 1640 (Apex Pro Gen 3), 1610 (Apex Pro), 1614 (Apex Pro TKL). None is in `ss/models.rs` today. People: many.
- What: press and release point (31, read B1), Rapid Trigger on or off (32, B2) and distance 0.1-4.0 mm (34, B4), Rapid Tap (1A, 9A) and its pairs (1B, 9B), Protection Mode (35, B5), its depth (36, B6) and time (37, B7), second press (33, B3).
- Source: SM `apex-analog/src/commands.rs` L10-L60 and `apex-analog/README.md` L414-L488: firmware 4.16.8. Tried and read back on a real 1640; an owner of a 1610 confirms press point, Rapid Trigger and Rapid Tap. SSGG `gg-keyboard-apis.md` "base_apex_pro" has the same numbers from GG.
- Verdict: **now** (add `apex-analog/` to `OFFICIAL`). Reads back: yes, all. Effort L. Code: new file beside `ss/apex.rs`, `ss/models.rs`, `sources.rs`; the page can follow Razer's `hall.rs`.
- Care: accept only firmware 4.16.8, as the source does. Everything is lost on unplug unless `09` saves it; `09` takes a slot number and the keyboard does not check it. Never send D7, DA (live depth, calibration). The left Windows key takes no press point.

**2. SteelSeries: the rest of the Nova Pro Wireless.** 12E0, 12E5, 225D. People: many.
- What: equalizer choice (2E, 0-18) and ten own bands ±10 dB (33), microphone level (37, 1-10), use of the line-out (43) and its mix (47), Bluetooth at switch-on (B2) and what a call does to the game (B3), light of the muted microphone (BF), screen brightness (85), dim time (83) and home screen (89).
- Also only to read: charge of the **second battery** in the station, muted or not, noise mode and its level.
- Source: LAM `base_arctis_nova_pro_wireless.yaml` L85-L184 (changes), L189, L221, L235 (reads). Already official in our code.
- Verdict: **now**. Reads back: yes (`20`, `80`, `B0`). Effort M. Code: `hs/nova_pro.rs`, `hs/guard.rs` (allow list), `hs/models.rs` (`extras: &[]` in `steelseries()`).
- Noise mode: this file has only the read. Speed or range (C3) changes the radio: question in C.

**3. SteelSeries: the rest of the Nova 7 (new firmware), Nova 5 and Nova 3 Wireless.** 227E, 22A1, 22A5, 22A9, 22AB, 22AD, 229E; 2232, 2253; 2269, 226D. People: many.
- What: microphone level (37), light of the muted microphone (AE: Nova 7 and 5), Bluetooth at start and during calls (B2, B3: Nova 7), full equalizer of ten bands with frequency, kind, gain and width; a second one for Bluetooth; one for the microphone (Nova 7).
- Source: LAM `base_arctis_nova_7_gen2.yaml` L34-L109, L201-L391; `base_arctis_nova_5.yaml` L27-L47, L153-L270; `base_arctis_nova_3_wireless.yaml` L73-L78, L185-L260. HC `steelseries_arctis_nova_5.hpp`, `_nova_3p_wireless.hpp` agree on 37 and 33.
- Verdict: **now**. Reads back: yes (`20`, `22`, `A0`, `B0`; Nova 7 also `32`, `A6`). Effort S without the equalizer, M with it. Code: `hs/nova.rs`, `hs/guard.rs`, `hs/models.rs`.
- Care: the gain is written differently: Nova 7 and 3 use tenths of a dB with sign, the Nova 5 uses half dB with an offset. HC sends `35 01` as a part of "save" on a Nova 5; LAM says that `35` is the radio mode, and our list forbids it. Keep it forbidden.

**4. Logitech headsets with HID++: equalizer and lights.** G733, G933, G935, G535, PRO X Wireless, each only when the headset itself names the feature. People: many.
- Source: LOGI `x8310_audioeq_v2.pdf` (equalizer), `x8070_colorledeffect_v7.pdf` (lights). I saw both in the list of the archive but **did not open them**. Solaar e7304c4c `lib/logitech_receiver/settings_templates.py` L1590-L1611 reads the bands with 8310.
- Verdict: **now**. Reads back: equalizer yes; lights: 8070 can be asked (our mice code already does so). Effort M. Code: `hs/hidpp.rs`, `hs/guard.rs` (allows only 8300 and 1F20 today, L573-L584, L1586); lights: share `input/logitech/` code.

**5. SteelSeries: Apex Pro TKL 2023 (1628) and TKL Gen 3 (1642): magnetic keys.** People: many. The 1628 has only key changes today (`ss/apex.rs`); 1642 is not in our list.
- What: press point (38 61), Rapid Trigger (38 62) and sensitivity (38 65), Rapid Tap (38 66) and pairs (38 67), second press (38 61 layer 2, 1628 only).
- Source: OMK `docs/steelseries-support.md` (GG 108.3.0, `apex_pro_tkl_2022.lisp` L527-L661); SSGG `gg-keyboard-apis.md` "apex_pro_tkl_2022"; Kaan88/mdapex 2d194462 `PROTOCOL.md` L62-L64, L133 (tried on a real 1628). For 1642: SSGG `devices.md`, table of models (press point seen from GG and tried).
- Verdict: **now, as Send**. Reads back: not live. The stored profile can be read (`83 01`), so the page can show what is stored, not what is live. Effort M. All is lost on unplug; that is good for a first step.
- Do not write the stored profile: 12,500 bytes after an erase (question in C).

**6. SteelSeries: wireless Apex Pro.** 1624/1626 Pro Mini, 1630/1632 TKL, 1644/1646 TKL Gen 3. We have battery on 1624, 1644, 1646. People: some.
- What: brightness, time and brightness when idle, power saving (settings 20 and 29); magnetic keys 2F, 36, 37, 14 (protection), 17, 18. Through the receiver add 40.
- Source: SSGG `gg-keyboard-apis.md` "base_apex_2022_wireless" (GG's own file). SM `devices/families/keyboards.json` has the byte layouts; an owner of a 1630 tried each except colour (`DEVICES.md`, issue 52).
- Verdict: **now**. Reads back: brightness, idle and power saving yes (A0, A9); magnetic keys no, so Send. Effort M. First add 1630, 1632, 1626 to `ss/models.rs` (S).
- Check first: SSGG gives the numbers but not the layout of 20/A0.

**7. SteelSeries: Arctis 9, the rest.** 12C2. People: few to some.
- What: microphone gain -25 to 0 dB (05, read 15), surround (07, 17), equalizer choice (0B, 1B) and ten bands ±10 dB (03, 13).
- Source: SM `arctis/src/protocol.rs` L21-L38, `arctis/README.md` L18-L43: firmware 1.1, each changed, read back and put back. Our `OFFICIAL` has this folder at an older commit.
- Verdict: **now**. Reads back: yes. Effort S. Code: `hs/arctis_nine.rs`, `hs/guard.rs`.

**8. New Logitech headsets: G522 (0B18), PRO X 3 (0B45), G325 (0B21), and the equalizer of the PRO X 2 (0AF7).** People: many and growing.
- What: battery, sidetone, power-off time, equalizer (ten bands ±6 dB; five on a PRO X 2), voice or tones; G522 lights; PRO X 3 microphone gain and noise gate.
- Source: HC `protocols/logitech_centurion_headset.hpp` L21-L58, L138-L388; `logitech_g522_lightspeed.hpp` L16-L34; `logitech_gpro_x3_lightspeed.hpp` L14-L33 (says "captured from G HUB"); `logitech_g325_lightspeed.hpp` L14-L33 (real one, found by asking, no G HUB capture of the bytes). Solaar `settings_templates.py` L1705-L1710, L1890-L1990 has sidetone and equalizer with a read and a write.
- Verdict: G522 and PRO X 3 **now**; PRO X 2 equalizer **now** (HC and Solaar both use feature 0636, five bands); G325 battery, sidetone and noise reduction **Try it** until a second source.
- Reads back: sidetone and equalizer yes. Effort M. Code: `hs/centurion.rs` (these use the frame start `50 23`, not `51`), `hs/guard.rs`.

**9. SteelSeries mice with a cable, whole older range.** None of them is in `ss/models.rs`. People: many (Rival 3 most of all).
- 9a. Rival 5 (183C, 183E), Rival 600 (1724, 172E), Rival 300 family, Rival 100/105/106/110/300S, Sensei RAW: steps of DPI, report rate, buttons, and colour except on the Rival 600. Official: OMM `src/steelseries/rival-5.ts` L10-L52, `rival-600.ts` L5-L66, `rival-300.ts` L5-L40, `rival-100.ts`, `rival-110.ts`, `sensei-raw.ts` L5-L40 (GG 121.0.0). RC agrees on most. **now**.
- 9b. Rival 310 and Sensei 310: OMM `sensei-310.ts` L12-L17 (GG's file includes `rival-310`) with RC `rival310.py`. **now**, but the bytes themselves are from RC.
- 9c. Rival 3 (1824, 184C): RC `rival3.py` and libratbag `driver-steelseries.c` (named in OMM `rival3.ts` L6-L12; I did not open it): **now** for DPI and rate if they agree.
- 9d. Aerox 3 (1836), Aerox 5 (1850), Prime (182A, 182E, 1856), Prime+ (182C), Sensei Ten, Rival 500, 650, 700, 710: only RC, and SM and SSGG took it from there. **no** until a second source.
- Reads back: Rival 5 the rate (AB); Rival 300 and Sensei RAW which step is in use (16); else nothing, so Send. Effort M for all (tables). Code: `ss/unread.rs`, `ss/models.rs`.
- Rival 600 colours: GG and RC use different commands. Leave out.

**10. New SteelSeries headsets.** People: some, growing.
- Nova Elite 2244, 2270 (noise mode BD, its level B8, hear-through B9, microphone 37, two sidetones 38 and 39, Bluetooth, screen, equalizer): LAM `base_arctis_nova_elite.yaml` L80-L250. Reads back `B0`, `80`, `20`.
- Nova Pro Omni 2290 (the same and microphone noise reduction 3C): LAM `nova_pro_omni.yaml`; HC `steelseries_arctis_nova_pro_omni.hpp` L15-L37 (real one). `20` could not be read on a real one, so only what `B0` and `80` give back.
- GameBuds 230A and X 2317: noise mode BD, levels B8, B9, microphone 37, sidetone 39, power-off C1, wear sensor C5; reads `B0` and `B7` with both buds and the case: LAM `base_arctis_gamebuds_dongle.yaml` L97-L164.
- Nova 7P with new firmware 22A7, 2298 and Nova 5X White 2264: only new ids for a family we have. Nova 4 and 4X 12F2, 12F6: LAM `base_arctis_nova_4.yaml` (interface not certain; changes cannot be read back).
- Verdict: **now**. Effort: ids S, GameBuds M, Elite and Omni M. Code: `hs/models.rs`, new family files, `hs/guard.rs`.

**11. SteelSeries: Arctis Pro Wireless can be read after all.** 1290. We say "does not say what it is set to" (`hs/models.rs`, `NO_READ_BACK`) and offer Send.
- LAM `base_arctis_pro_wireless.yaml` L139: question `12` gives sidetone, power-off time, equalizer choice and five bands, both brightnesses, Bluetooth at start. **now**. Reads back: yes. Effort S-M. People: few. Code: `hs/arctis.rs`, `hs/unread.rs`.
- Move sidetone and the timer from Send to a normal change, then add the equalizer.

**12. SteelSeries: older Arctis, more by Send.** First Nova 7 (2202, 2206, 223A, 227A), 7P 220A, 7+ family (2258 and 22A4: the sources disagree, leave them out): ten bands (33), microphone level (37), muted light (AE), Bluetooth (B2, B3; Nova 7 only). Arctis 1, 7X, 7P (12D5, 12D7 are new ids), Arctis 7: microphone level (33). People: many.
- Source: LAM `base_arctis_nova_7.yaml` L29-L71, `base_arctis_7_plus.yaml` L23-L52, `base_arctis_1_wireless.yaml` L44, `base_arctis_7.yaml` L25; HC the same families.
- Verdict: **now, as Send**. Reads back: no. Effort S. Code: `hs/unread.rs`. Leave out the equalizer of the Arctis 1 and 7: it loads filter numbers into a chip.

**13. Corsair headsets: battery of all newer ones.** We have only the Void Elite. People: many.
- Models: Virtuoso XT 0A64, Virtuoso SE 0A3E, Virtuoso MAX 2A02, HS80 MAX 0A97, Void Wireless v2 2A08; by OLH alone: HS80 RGB, HS55, Xbox receivers 2A03, 2A05, 2A0C, 2A0F, 2A12, 2A1A.
- Source: HC `corsair_virtuoso_xt.hpp` L18-L60 (real XT), `corsair_void_v2w.hpp` L19-L144 (HS80 MAX charge state tried); OLH `hs80maxW.go` L131-L134, `virtuosomaxW.go` L123, `voidV2W.go` L117, `src/devices/devices.go` L906-L944. Same question: `02 0F`, `02 10`.
- Verdict: first five **now** (two separate projects); the others **no** until a second source. Reading only. Effort M. Code: `hs/corsair.rs`, `hs/models.rs`; the frame is close to `co/`.
- Sidetone, power-off, lights: refused unless switched to software mode. See C.

**14. Corsair mice: battery of more models.** People: some.
- Sabre v2 Pro 2B2A: two sources (our `docs/research/input/corsair.md` L100-L107), but its interface also carries media keys, so `docs/input-id-audit.md` L1497 leaves it closed. Can Windows open it without that? Decide first.
- M75 Wireless and Scimitar SE by receiver 2B00, Sabre v3 Pro 2B42: OLH plus HALO `docs/devices.md` L144, L150, L151 ("Verified"). **now**, reading only, effort S-M, `co/mod.rs`. Our note says "one source"; HALO makes two. The Scimitar receiver: HALO `docs/protocols.md` L612 (an owner saw 65 % and the charge state); several devices on one receiver: L634.

**15. Razer headsets: equalizer bands and the light.** People: many.
- V3 X (057D, 0A5B): ten bands -6 to +6 dB, class 18, 81 and 01 (OUR-S L303: official write, tried read). BlackShark V3: voice prompts 66, E5 (official write; compare OUR-S). **now**. Reads back: yes.
- Barracuda X Chroma 0574: bands 15, 95, light 40, C0, its brightness 41, C1 (OUR-S L321: one project, tried on a real one). **Try it**. Reads back: yes.
- Barracuda X (0552, 0550) and V2 Pro (0555, 0583): bands 15, 95 are official (OUR-S L106, L183), but 15 is on the never-sent list of `hs/guard/razer_pa.rs` L503. **no** until opened. On a V2 Pro the bands overwrite the choice in use, so read 13 first.
- V2 HyperSpeed 0565: the write needs 9E (OUR-S L233), which is on the never-sent list of `hs/guard/razer.rs` L535. **no** until opened.
- Effort M. Code: `hs/razer.rs`, `hs/razer_pa.rs`, `hs/guard/razer*.rs`.

**16. HyperX: new models and more settings.** People: many.
- Cloud Alpha 2 Wireless 08BE: battery, sidetone 0-20, balance (read), three equalizer choices: HC `hyperx_cloud_alpha_2_wireless.hpp` L16-L47, real one on Windows. One source: battery **no**, the changes **Try it**; reads back yes. It writes the whole block of settings back, so read just before.
- Cloud Flight 16C4, 1723: battery in HC and HH `cloud_flight_wireless.rs` L10-L45: **now** if they are separate (HH names another project as its start). HH also has 1749 and 0E90, Cloud II Core 069F, 0995.
- Cloud II Wireless (Kingston) 0951:1718: HC says it is taken from HH, so one source: **no**.
- Cloud III S 02CC: ten bands (5F), HC `hyperx_cloud_3s_wireless.hpp` L20-L42, HH `src/devices/cloud_iii_s_wireless.rs` L22-L26: the same bytes, hundredths of a dB. **now** only if the two are separate. That the bands can be read is not shown, so Send. Effort M. Not on Windows today.
- Cloud Alpha Wireless 098D: sidetone on or off (10, read 05) and voice prompts (13, read 09): HC `hyperx_cloud_alpha_wireless.hpp` L125-L200 and HH `cloud_alpha_wireless.rs` L33-L39, L124-L148 agree on the changes; the reads are in HH alone. Our code says "one source". **now** if the two are separate, else **Try it**. The scale of the level (11) is not agreed: leave it out. Code for all: `hs/hyperx.rs`.

**17. Astro A50.** A50 X: noise gate (14), base light (0F), tried and read back by one project (OUR-S L437): **Try it**. Generation 4: five bands (range not agreed): 63 is on the never-sent list, so **no**. People: some. Effort S. `hs/astro.rs`.

**18. Audeze Maxwell and Sony INZONE, the small rest.** People: some each. Effort S.
- Maxwell: loudness of the voice prompts (20, 0-15, official): **now**, reads back. Balance (0B): which end is game is disputed, **Try it**. "Muted" (22): show only.
- INZONE H9 II and Buds: language of the voice (83, official and tried): **now**, reads back. What the noise button steps through (42), Bluetooth switch for calls (8E): one source each, **Try it**. Exact links in OUR-S.

**19. SteelSeries and Corsair: small screens and key colours.** People: some.
- Apex screen: 1628 `1F 81` picture, `1F 82` give back; older Apex `61`, `69`; Nova screens. OMK and mdapex tried it; SSGG has all families. **now, as Send**, lost on unplug. Effort M, needs a new page.
- Colours: 1628 `40`, back with `41` (tried on real ones); older Apex 3A/3B; Apex 3 TKL `21`; mice: Rival 5, 3 Gen 2 `21`. **now, as Send**. Adds SteelSeries to "one colour on all devices" (`api/one_colour`), GG's PrismSync. Effort M. Few apps need it; many people ask for lights.
- Do not use brightness 24 of the Apex Pro and Apex 7: GG's file has it, but `docs/research/unblock.md` says it is known not to work. Idle time (6D) is open.

**20. Other popular headsets that we do not have at all** (battery first; HC alone, so **no** until a second source, unless a second is named):
- Logitech G533 0A66, G633 0A5C, G635 0A89, PRO X Wireless variants 0AFB and 0AFC, G733 0B1F, G930, Astro A20 X 0B35. G533, G63x and G733 0B1F speak the same HID++ as ours, and OpenRGB 04aeccb4 names 0B1F as a G733 (`LogitechControllerDetect.cpp` L105): new ids by Logitech's own feature numbers may be enough. Effort S.
- EPOS H3PRO Hybrid, Sennheiser GSP 370, Sony PULSE 3D, Lenovo Wireless VoIP, FIFINE HT6, Moondrop GM01 Pro, ATK N9, MCHOSE V9 Pro and X9, Roccat Elo 7.1 Air. Razer Barracuda X 054E, Kraken V4 056C and BlackShark V2 Pro 2020 0528 (open question). Office: Jabra Link 380/390, Poly BT600/BT700.
- Not found in any source that I opened: Turtle Beach Stealth, Alienware, JBL Quantum, Logitech G435, Corsair Void v2 for Xbox beyond battery.

**Count per verdict** (items 1-20, main verdict of the item): now 14 (1-14, with exceptions inside 8, 9, 13), of these 5, 9 and 12 only as Send; mixed now / Try it 5 (15-19); no for now 1 (20).
## B. Per brand: what the maker's app can do
Pages: GG = steelseries.com product and GG pages (`/gg/sonar`, `/quickset`, `/gaming-keyboards/apex-pro-gen-3`), iCUE = corsair.com/explorer manuals. All read through search results only, because the sites are blocked here. "memory" = I know it but found no page today.
### SteelSeries GG: mice
| Feature | We | Proof, or what is missing |
|---|---|---|
| Steps of DPI, report rate | part | `ss/settings.rs` L340-L369: 10 model ids; Aerox 3 W, 5 W, Prime W by Send (`ss/unread.rs`). Cabled range missing (9) |
| Sleep, dim, high efficiency (memory) | part | sleep: 1858, 1880, 1830, 1872. Aerox 3 Gen 2 closed (`unblock.md`) |
| Buttons | part | Aerox 9, Aerox 3 Gen 2, Rival Pro, Rival 3 Gen 2: `ss/buttons.rs` |
| Macros | part | our actions run on buttons we can change (`crates/dc-api/src/actions`); none stored in the device |
| Lights, reactive light | missing | only brightness on 1870, 1858, 185A, 1874, 1876 (19) |
| Lift-off, acceleration, angle snapping | missing | mostly done by GG's driver, not in the mouse (OMM `rival-5.ts` L46) |
| Another set for each program | part | scenes follow the program in front, but only for what the device is known not to store; SteelSeries mice are by hand (CHANGELOG L48-L63) |
### SteelSeries GG: keyboards
| Feature | We | Proof, or what is missing |
|---|---|---|
| Press point, second press | missing | 1, 5, 6 |
| Rapid Trigger, Rapid Tap, Protection Mode | missing | 1, 5, 6. Protection: not found for 1628 |
| Ready sets for games (QuickSet) | missing | needs 1 or 5 first; then a table of our own |
| Key changes | part | 1628 only, normal layer (`ss/apex.rs`). SM has 1640: 63, read E3, tried |
| Lights by key, effects, PrismSync | missing | 19 |
| Brightness | part | 1622 only |
| Screen: text, pictures, GIF | missing | 19 |
| Stored profiles | missing | choosing one: `89`, `B2`, `13` in GG's files; never tried by us |
| Battery | part | 1624, 1644, 1646; 1630 missing (6) |
| GameSense (games drive the lights) | missing | a local server for games; app work, L; low use |
### SteelSeries GG: headsets
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery | have | `hs/models.rs`; not Elite, Omni, Nova 4, GameBuds, 22A7, 2298 (10) |
| Sidetone, power-off time | have | changed or sent, `hs/models.rs`, `hs/unread.rs` |
| Equalizer in the headset | missing | 2, 3, 7, 10, 11, 12 |
| Microphone level, light when muted | missing | 2, 3, 12 |
| Bluetooth at start, during calls | missing | 2, 3, 10 |
| Noise mode and hear-through | missing | Elite, Omni, GameBuds (10); on the Nova Pro only the reading is documented |
| Station: screen, line-out, mix, second battery | missing | 2 |
| Balance of game and chat | part | read where the headset has it |
| Sonar: equalizer and mixer on the computer | part | sound correction from a file, Linux, Bluetooth headphones only (`docs/soundfix.md`). Virtual sound cards: L |
| Noise removal for the microphone (ClearCast AI) | missing | app work, L |
### Corsair iCUE: mice and keyboards
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery | part | `co/mod.rs`, `co/products.rs`; 14 |
| DPI, rate, brightness: see them | part | the receivers 1B7F, 1BA6, 1B62 and seven cabled ids |
| The same: change them | part | steps of DPI on Ironclaw 1B5D and Nightsword 1B5C only (`co/nxp/mod.rs`); else closed (`co/never.rs`) |
| Lift-off, angle snapping | missing | 06, 07 seen on a Scimitar RGB Elite 1BE3 (C) |
| Key assignments, macros | missing | written only in software mode |
| Press point, Rapid Trigger, FlashTap | missing | K70 PRO TKL, K70 MAX, Vanguard Pro 96: OLH `k70protkl.go` L138-L156, `k70max.go` L138-L155. Software mode, one source |
| Lights, Murals | missing | software mode |
| Up to five stored profiles | missing | OMM captures `corsair-scimitar-elite-wireless-se/` read them only in software mode |
### Corsair iCUE: headsets
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery | part | 0A51, 0A55, 0A75 (`hs/corsair.rs`); 13 |
| Sidetone, power-off, light, voice prompts, noise control | missing | software mode (C); on the old Void the sources disagree on sidetone |
| Equalizer | missing | iCUE does it on the computer or in the headset: not known |
### Logitech G HUB: headsets
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery, sidetone, power-off | have | G733, G933, G935, G535, PRO X W, PRO X 2; new models in 8 |
| Equalizer | missing | 4, 8 |
| Lights | missing | 4 (G733, G933, G935), 8 (G522) |
| Microphone: Blue VO!CE | missing | on the computer in older models; gate and gain in a PRO X 3 (8) |
| Voice or tones | missing | 8 |
| Spatial sound, game profiles | missing | on the computer (memory) |
### HyperX NGENUITY
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery, power-off | have | six receivers, `hs/models.rs` |
| Sidetone | part | Cloud II W, III W, III S; not Alpha (16) |
| Equalizer | missing | Cloud III S, Alpha 2 (16); else on the computer (memory) |
| Voice prompts, microphone level, spatial sound | missing | prompts of the Alpha: 16; the rest memory |
### Razer Synapse: headsets
| Feature | We | Proof, or what is missing |
|---|---|---|
| Battery, sidetone, power-off | part | fourteen receivers; gaps named in `docs/headset-id-audit.md` L173, L197, L265 |
| Equalizer choice | have | where the names agree (`hs/razer.rs`, `hs/razer_pa.rs`) |
| Equalizer bands | missing | 15 |
| Noise control, call blocking, function key, power saving | have | on the models that have them |
| Light | missing | Barracuda X Chroma (15); Kraken V4 Pro: not proven |
| Microphone sets and tuning | missing | the names differ, or no reading |
| THX Spatial, sound enhancement | missing | on the computer |
### Audeze HQ, Astro (G HUB, Command Center), Sony INZONE Hub
| Feature | We | Proof, or what is missing |
|---|---|---|
| Audeze: battery, sidetone, power-off, ready equalizers, noise filter | have | `hs/maxwell.rs` (timer not on all) |
| Audeze: own ten bands | missing | written into the memory of the headset, on the never-sent list |
| Audeze: balance, loudness of prompts | missing | 18 |
| Audeze: Maxwell 2 with noise control 4BA9 | missing | HC names it (`audeze_maxwell2.hpp`), one source |
| Astro gen 3 and 4: sidetone, balance, gate, levels of the stream, ready equalizers | have or part | `hs/astro.rs` L44-L94 |
| Astro: bands, base light, microphone equalizer, saving | missing | 17; never-sent list `hs/guard/astro.rs` L292 |
| Astro gen 5 and A50 X: battery | have | settings: 17 |
| INZONE H9 II and Buds: noise control, sidetone, power-off, balance, prompts, start mode | have | `hs/inzone.rs` L66-L93 |
| INZONE H5: battery | have | its settings: one source, guessed ranges. First H9 and H7: missing, a serial port 054C:0E53 |
| INZONE equalizer, spatial sound, dynamic range | missing | made on the computer; nothing to send to the headset |
## C. Closed on purpose, and questions for the owner
Never proposed, one line each:
- Firmware, bootloader and factory reset: SteelSeries FD, 1B; Audeze 04xx, 1Cxx; Razer group 07; INZONE A0; Corsair 02, 0C, 0D.
- Pairing: SteelSeries 01, 03, 41, 71, 73; Razer F0, E5. Calibration and live depth of the Apex Pro: DA, D7. Left and right click, Fn.
- Volume and limits: limiter 3A, 27, 29; high gain 27; Audeze limiter and gain of each side; INZONE 21; Astro 7A (loudness of alerts).
- Mute from the computer: HyperX 20, 01, 15; INZONE Buds 24.
- GG CloudSync, Moments, giveaways: account or cloud.

Questions:
1. **Corsair software mode** (`01 03`, list `co/never.rs`). iCUE works in it. It would open nearly all of iCUE: sidetone, lights, power-off, buttons, FlashTap, Rapid Trigger. While it is on, the device stops doing what it has stored. HC goes in, writes and goes straight back on a real Virtuoso XT, and the setting stays (L40-L49). May we do that short visit, for headsets first? **This is the biggest single gap of all brands here.**
2. **Corsair Scimitar RGB Elite 1BE3**: a real one took DPI, rate, brightness, angle snapping and lift-off without software mode and gave them back (OMM `captures/corsair-scimitar-rgb-elite/README.md` L26-L45). DPI is lost on unplug, the rest is stored. `co/never.rs` forbids `01 01`, `01 02`, `01 21`. Open for this one model? (one source: Try it)
3. **Writing the stored profile of an Apex** (erase, then 25 blocks, then check). Two projects did it on a real 1628; one left a slot broken once because it wrote too soon. Without it, magnetic keys of the 1628 last until unplug. I would wait.
4. **`09` on the Apex Pro 1640** writes over a saved configuration of the user. Offer it as "Keep", with the slot in use (read `E2`)?
5. **Radio mode, speed or range**: Nova 5 `35` is on the list; the same exists for Nova 3 (35), Nova Pro (C3). It is a normal switch in GG. Open it, or keep all closed?
6. **Razer bands (PA number 15)** and **Astro bands (63)**: on the lists only because they were not needed or not agreed. Razer's is official for the Barracuda X and the V2 Pro. Open Razer's? And 9E for the bands of the V2 HyperSpeed?
7. **Audeze own bands**: would open a loved feature, but writes the permanent memory of the headset. Keep closed?
## D. What I could not verify
- The makers' sites do not open here (corsair.com and helpguide.sony.net were tried). The feature lists in B come from search results; menus and newest release notes were not seen. HyperX, Logitech and Razer lists may miss new switches.
- Nothing was tried on a real device by me. "Tried" always means that the source says so.
- The files of GG are locked; OMM, OMK and SSGG say that they unlocked them, and I used only their notes. "Now" for LAM's files rests on its own words that they retell SteelSeries' files. I read its notes, not the files of SteelSeries. The same goes for OMM, OMK, SSGG and SM.
- LAM leaves out reading the equalizer back on the Elite and Omni, and does not use it on the Nova 5, though the bytes are described. Try that first.
- Not opened: Logitech's papers 8310 and 8070, libratbag, and the Astro, INZONE and Razer sources again (I used our own notes with their links).
- Are HH and HC separate for the Cloud Flight, the Cloud Alpha and the bands of the Cloud III S? Not settled (HC says that one other file came from HH).
- Corsair: is `02 0F` the headset's battery on each receiver while iCUE never ran? Shown only on some.
- Old lines in `docs/vendor-parity.md` that are wrong now: "we have no Razer headset" (L89 area); "no question that reads them back" for all Apex Pro keyboards (true for 1628, wrong for 1610, 1614, 1640); FlashTap "no source" (there is one).
