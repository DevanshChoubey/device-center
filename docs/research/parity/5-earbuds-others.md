# 5. Earbuds and headphones: OnePlus, OPPO, realme, Nothing, CMF, Soundcore, Xiaomi, Huawei, Honor, vivo, Edifier, Cambridge, and the rest

Work list for building sessions, by a research session on 2026-12-28. Not checked line by line: read each source again before building on it.

Read 2026-12-28 against /home/user/wt/ocreview (da753a8a, 0.1.31). Nothing there was changed. Nothing was tried on a real device by me.

**How to read this.** "PF" is Omega-Destroyer/PairFree, commit `67877f4` (2026-12-27), GPL-3.0-or-later: a published reading of the makers' apps
that names the app version and the class. By our rule that is official. Our audits used older commits (`0ebba78`, `46e760b`, `629c134`).
Since then PF gained full app readings for Edifier, HONOR and vivo that we have not used. PF says itself that most of this was never tried on
earbuds. PF paths: `docs/<brand>/PROTOCOL.md` and `data/<brand>/...`; "L" is a line. Our paths start at `crates/dc-protocol/src/`.
Two more clones count: OpenFreebuds `d362277` (GPL-3.0) and CurryPods `0eaa22f` (holds the vivo app's own feature table).
People: "many", "some", "few" are my guess from how widely the models are sold, not a count.
Verdict: **now** = official source or two sources; **Try it** = one unofficial source or sources disagree; **owner** = on a never-sent list.
"Back" = can the device read the value back.

## A. Work list, best first

| # | Brand | Feature | Models | People | Source and place | Verdict | Effort | Code touched | Back |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Edifier | Right link and framing for models we only name. We speak LE + XOR to all of them (`edifier/catalog.rs:167` FAMILY, `:607-634`); the maker's list says otherwise for 19 of 28, so they probably do not answer today | Serial, plain V2: WH950NB, WH700NB, WH500, NeoBuds Pro 2, X2s, X3 Lite, X3 Pro, X5 Lite, XS3, W240TN, W320TN. Serial, XOR: Stax Spirit S3, S5, S10, NeoBuds Planar, NeoDots, LolliClip. Serial, V1: NeoBuds Pro. LE, plain: W800BT Plus | many | PF `docs/edifier/PROTOCOL.md` L8-67; `data/edifier/commands.json` `models`; `EdifierDevices.kt` L10, L13 (Edifier Connect 8.5.8) | now | M | edifier/catalog.rs, tests | yes |
| 2 | Huawei | Gestures: double, triple, hold, swipe, pinch, and which modes the hold steps through | 29 / 23 / 24 / 14 / 6 / 13 products of the maker's list | many | PF `docs/huawei/PROTOCOL.md` L190-230, L310-362; `data/huawei/devices.json` (Audio Connect 2.0.7.390); OpenFreebuds agrees on several | now | L | huawei/models.rs:40, messages.rs, guard.rs:96, dc-api huawei.rs, page | yes |
| 3 | Honor | Earbuds 3 Pro in full: battery, noise + 4 strengths, awareness, double tap, hold, hold steps, wear | HONOR Earbuds 3 Pro (today name only) | some | OpenFreebuds `openfreebuds/driver/huawei/driver/per_model/honor_earbuds_3_pro.py` and `test/test_honor_3_pro.py` (real frames); PF report `data/honor/reports/IRO-T10_6.0.0.178_issue513.txt`; PF `docs/honor/PROTOCOL.md` L25-52 | now (two real pairs + app) | M | huawei/models.rs, guard.rs:219 | yes |
| 4 | OPPO, OnePlus, realme | Bass level `041B`/`0124`; three bands `041B` + type/`012C` | Level: 23 HeyMelody (Buds Pro 2, 3, 4, Buds 3, Ace 2, Ace 3, Nord Buds 2, 3, 4 lines, Enco X4 and others) + 7 realme. Three bands: 16 realme (Air 7, 7 Pro, 8, 8 Pro, T200, T310...) | many | PF `docs/oneplus/PROTOCOL.md` section 14 (bass row), `data/oneplus/devices.json`, `realme.json` (HeyMelody 117.6.6, realme Link 5.8.811) | now | S (level), M (bands) | oppo/models.rs (bass_level is true only at :652, :693), guard/lists.rs:158 already has the command | yes |
| 5 | Xiaomi, Redmi | Noise strength and transparency strength | 17 and 17 products; the values per model are in the maker's list | many | PF `docs/xiaomi/PROTOCOL.md` section 6 (config 11), `data/xiaomi/products.json` funcs 1002-1005 (Xiaomi Earbuds 1.39.0) | now (leave out Redmi Buds 6 Lite: one step only in the list) | M | xiaomi/messages.rs:45, evidence.rs, guard.rs:294 | yes |
| 6 | Cambridge | Settings for the whole new family: ambient mode with strengths, auto-off, game mode, wear, dynamic EQ, side tone, sleep mode, 7-band EQ, touch | A100, A100 SE, M100, P100, P100 SE, X100 (today only A100: noise and mono) | some | PF `docs/cambridge/PROTOCOL.md` L253-280 (Melomania Connect 2.6.0), `data/cambridge/devices.json` | now | L | cambridge/models.rs:57 (names only), guard.rs:55, messages.rs, gaia.rs, dc-api | yes |
| 7 | Soundcore | Open 10 silent models: battery, noise, EQ, buttons | Liberty Air 2 Pro, Life Note 3, Note 3S, Life Dot 2S, Dot 2 NC, A2 NC, Liberty 2 Pro+, Life Q35, Life Tune Pro, Life 2 Neo; also writes on Life Tune and Liberty 2 Pro | many (older, sold widely) | PF `data/soundcore/devices.json`, field `soundcore_app` (parser class named, app 2.9.9); `docs/soundcore/PROTOCOL.md` L139-182 | now, layout read per model first | L | soundcore/guard.rs:368, :401; guard/lists.rs:289, :1583 | yes |
| 8 | Nothing, CMF | Advanced EQ: 8 bands, gain -6..6, Q | Ear (2), Ear (Stick), Ear, Ear (3), Ear (open) from firmware 1.0.1.28, Ear (3a), Headphone (1), Headphone (a), Headphone (1) Pro | many | PF `docs/nothing/PROTOCOL.md` L247-267 (Nothing X 3.10.5), switch `F04F`/`C04C`, curve `F050`/`C04D`; one recording agrees | now; say that no real earbud was seen taking a curve | L | nothing/message.rs:69 and custom_eq.rs, guard lists, EQ page | yes |
| 9 | Xiaomi, Redmi | Switches in the maker's list: two devices, automatic noise cancelling, adaptive sound, scene sound, adaptive volume, auto answer, spatial audio and head tracking | 21, 12, 8, 8, 3, 13, 11 products | many | PF `docs/xiaomi/PROTOCOL.md` L50-92, `products.json` funcs 3004, 1001, 2008, 2009, 2017, 3008, 2002-2005 | now; two devices only if the link survives | M | xiaomi/messages.rs:45, evidence.rs:92, guard.rs:108 | yes |
| 10 | Edifier | Noise strengths, EQ presets, game mode, gestures, read from the group the device reports (`D8`) | All known models; opens a safe way to 190 more on the maker's list | many | PF `EdifierModeTables.kt` L21-77 (noise), L79 on (EQ), L322 on (touch); `docs/edifier/PROTOCOL.md` L90-140. Our groups 16, 23, 27, 31 agree with it | now, after item 1 | L | edifier/catalog.rs, messages.rs, guard.rs:125, :252 | yes |
| 11 | OPPO family | Swipe, call controls, both-ear hold, neckband keys, and which modes the hold steps through | swipe 22; calls about 49; hold steps 32 | many | PF `docs/oneplus/PROTOCOL.md` section 14 (keys, noise cycle) and `CATALOG_MAPPING.md` L17-31, L85 | now | M | oppo/gestures.rs:47, guard/lists.rs:253 | yes |
| 12 | OPPO family | Spatial audio by type: off, fixed, head tracking (`0422`/`012A`) | 47 | many | PF `CATALOG_MAPPING.md` L51 | Try it: one real Enco Free4 lost its link with 3D audio | M | oppo/guard/lists.rs:609 (closed for this reason), messages.rs | yes |
| 13 | OPPO family | Adaptive volume (switch 28), voice prompt volume (`0427`/`0130`), auto answer (switch 8) | 16, 26, 16 | some | PF `CATALOG_MAPPING.md` L38-43, L56; `PROTOCOL.md` section 14 | now | S | oppo/guard/lists.rs:84, :165 | yes |
| 14 | Huawei | Own EQ curve and the full preset list per model | curve 12 (FreeBuds 5, 6, 7, 7i, 6i, Pro 2 to 5, SE 4 ANC, FreeLace Pro 2, FreeArc) | many | PF `docs/huawei/PROTOCOL.md` L310-362 (`2B 49`), `devices.json` | now | M | huawei/models.rs, messages.rs:111 | yes |
| 15 | Huawei | Keyed switches `2B B4`: adaptive volume, head control, spatial audio, awareness, drop alert, single-ear noise cancelling, wind | 6, 10, 15, 6, 6, 5, 2 | some | PF `docs/huawei/PROTOCOL.md` L253-273 | now | M | huawei/messages.rs:136, guard.rs:96 | yes |
| 16 | Huawei | Pickup mode, HD calls, voice boost in transparency, louder speech in noise, prompt language | 10, 6, 11, 6, 16 | some | PF same file, L190-230 | now; language only if no download is needed | M | same | yes |
| 17 | JBL | More models of the protocol we already speak | about 58 of 112 models (43 "direct", 15 "feature"); start with Live 670NC, Tune 720BT, Tune 520BT, Vibe Flex 2, Wave Flex 2, Tune Beam 2, Live Pro 2, Tune Flex | many | PF `data/jbl/devices.json`, `docs/jbl/PROTOCOL.md` L45-108, L594-636 (JBL Headphones 5.37.10); our audit L154 already names the maker's files | now, each model checked | M | jbl/models.rs:78 (5 models) | yes |
| 18 | Honor | Noise strengths of X5 Pro, X5s Pro (0 intelligent, 1 cozy, 2 moderate, 3 ultra) | 2 now, up to 32 | some | PF `docs/honor/PROTOCOL.md` L25-52, `data/honor/devices.json` (AI Space 10.63.11.300) | now | S | huawei/models.rs (Honor rows) | yes |
| 19 | vivo, iQOO | Wind noise switch (606 set, 350 read) | TWS 3e + 18 rows | some | PF `docs/vivo/PROTOCOL.md` L59-67; CurryPods `Assets/Vivo/Data/DeviceModels.json` `noise_anti_wind` | Try it: PF did not confirm the frame version, and its noise values differ from proven ones | S | vivo/messages.rs, guard.rs:131 | yes |
| 20 | vivo, iQOO | Own 10-band effect (617/362/280) | TWS 4, 5, 5i, A5, 5e, iQOO; 37 rows | some | same two sources, `ear_custom_effect` | Try it, same reason | L | vivo/messages.rs, EQ page | yes |
| 21 | vivo, iQOO | Settings on near twins of the tried models | iQOO TWS Air3 Pro, 4 Hi-Fi, iQOO TWS 5 | few | CurryPods table: same feature rows | Try it | S | vivo/models.rs:163, guard.rs:487 | yes |
| 22 | Nothing, CMF | Own three-band EQ on more models | models beyond the ones in the custom EQ row of `WRITES_BY_MODEL` | some | PF `data/nothing/devices.json` `simple_eq` (frequencies per model) | now | S | nothing/custom_eq.rs, guard/lists.rs:485, READS_BY_MODEL | yes |
| 23 | Nothing, CMF | Clearer voice in calls (`F060`/`C05F`); also the ids B201 (Ear (3)) and B195 (CMF Buds Pro 2), which real pairs report and our code does not know | Ear (3) | some | PF `docs/nothing/PROTOCOL.md` L314; ids L76, L283 | now | S | nothing/message.rs, guard lists | yes |
| 24 | Nothing, CMF | Spatial audio choices: concert, movie; head tracking | CMF Headphone Pro, Headphone (a); head tracking on Headphone (1) Pro | some | PF same file L185-188 | Try it: one or two bytes is disputed on B164, B172, B189, B192, B193 | S | nothing/message.rs:97, guard ONE_BYTE | yes |
| 25 | Nothing, CMF | Less sound leaking (`F075`/`C071`) | CMF Clip Pro | few | PF same file L287; the write is inferred | Try it | S | same | yes |
| 26 | Soundcore | Hold steps `06 82`, touch tone, wear detection, touch lock on open models that lack them | P31i, R60i NC, Space One, Liberty 4, Liberty 4 NC, P30i | many | PF `docs/soundcore/PROTOCOL.md` L676-690, L1042-1082 (app 5.0.35) | now | M | soundcore/guard/lists.rs:289 | yes |
| 27 | Soundcore | Full settings of the P40i family; movie and game sound `12 81`; personal noise cancelling flag `03 90` | P40i, P41i, P31i | many | PF same file L733, L1051, L1054, L1077 | now | M | soundcore/guard.rs:368 | yes |
| 28 | Soundcore | About 40 model names we lack | Q20, Q20+, H30i, C40i, AeroFit line, V30i, P41i, Sport X10, K20i, Liberty Buds, Space 2 Pro... | many | PF `data/soundcore/devices.json` | names now; settings where a layout is given | M | soundcore/models | - |
| 29 | Soundcore | Newer tagged protocol | Liberty 5 Pro, Pro Max, AeroClip 2, Liberty Buds 2, Space 2 Pro | some | PF same file L652-708 | now, never tried | L | new module beside soundcore/messages | yes |
| 30 | Xiaomi, Redmi | EQ presets where we only read them; gestures; swipe slot | presets: Redmi Buds 8, 8 Active, 8 Lite, Buds 4 Pro, 5, 5 Pro, Clip. Swipe: Buds 5 Pro, 6, Redmi 6 Pro, 8 Pro | many | PF `data/xiaomi/products.json` funcs 2016, 4003, 4011 | now where listed. The list gives no presets for Buds 4 Pro: leave it closed | M | xiaomi/evidence.rs:92 | yes |
| 31 | Huawei | More models: FreeBuds Pro, Studio, FreeLace Pro noise; new names | FreeLace Lite, FreeBuds A1, FreeClip 2 S, Eyewear, W Buds | some | PF `data/huawei/devices.json` | now for the first three; glasses and watches: owner's choice | M | huawei/models.rs | yes |
| 32 | Edifier | NeoBuds Pro 3 noise (group 32) and wind mode of W820NB Plus (group 16, mode 3) | 2 | some | PF `EdifierModeTables.kt` L53 and L21-77 | now | S | edifier/catalog.rs (noise None today) | yes |
| 33 | Edifier | Small switches: wear, voice prompts, wind, bass, light, two devices, LDAC | per device group | some | PF `docs/edifier/PROTOCOL.md` L90-140 | now, not those that restart the link | M | edifier/messages.rs:42, guard.rs:252 | yes |
| 34 | Jabra | The seven models with Qualcomm's protocol | Elite 2, 3, 3 Active, 4, 4 Active, 5, Connect 5t: noise, HearThrough, EQ, wear, buttons (today name only) | many | PF `docs/jabra/PROTOCOL.md` L135-161, `data/jabra/gaia_commands.json` (Sound+ 5.22) | now; never tried on a real one | L | jabra/ + gaia.rs | yes |
| 35 | Cambridge | Older Melomania: EQ presets, 5 bands, sound-through | Melomania 1+, Touch | few | PF `docs/cambridge/PROTOCOL.md` L42-90, L191-218 (Melomania 2.8.12) | now | M | cambridge/ + gaia.rs (older version) | yes |
| 36 | OPPO family | Switches of single models: head motion (59, `0431`), speech (50), sleep (58), virtual bass (54), tap strength (`042D`), Swift Pair (55) | Buds Pro 4, Enco X4, Buds Clip, Enco Clip; Swift Pair 12 | few | PF `CATALOG_MAPPING.md` L38-43; `CAPABILITIES.md` | now | S | oppo/guard/lists.rs:165 | yes |
| 37 | OPPO family | Missing ids and names | OnePlus Buds `068414`, Buds Z `068814`, realme T200 Lite `067C52`, T100 `061412`, older names | few | PF `data/oneplus/devices.json`, `realme.json` | now | S | oppo/models.rs | yes |

38 (small, Xiaomi): personalised noise cancelling, audibility, Dolby mode, case sounds and bone headphone keys (one to three models each): PF
`docs/xiaomi/PROTOCOL.md` L50-92; now; effort S each; xiaomi/messages.rs; reads back.
39 (Edifier W830NB, own 4-band EQ, commands `43` read, `44` write): jeromeof/devicePEQ `f4630d2` (0BSD) `devicePEQ/edifierUsbSerialHandler.js` L8-60, set on a
real W830NB; PF `docs/edifier/PROTOCOL.md` L181-183 confirms the command numbers only. Its "lookup table" is plain values XOR `A5`: 20, 100 and 1000 Hz come out
exactly, and gain byte `A9` is 12 for 0 dB. Its gain formula adds instead of XOR, so it is probably wrong away from 0 dB. Try it; effort M; edifier/messages.rs; back: a read exists, its layout is unseen.

**Order I would build in:** 1, 3, 18, 32 (bugs and small sure wins), then 4, 13, 5, 9, then 2, 7, 6, 8.
**Count of the 39:** now 32; Try it 7 (12, 19, 20, 21, 24, 25, 39); no 0. Owner questions are apart, in part C (10).

## B. Per brand: what the maker's app does, and what we have

"Have" cites our code. The maker's list comes from the makers' pages (search extracts only, part D) and from PF's reading of the app.

### OPPO, OnePlus (HeyMelody) and realme (realme Link); 138 rows

| Feature | State | Proof or gap |
|---|---|---|
| Battery | have | oppo/guard/lists.rs:84 list, `0106`; DIZO: battery only |
| Noise mode and strengths | have on confirmed models | `0404` in the same list |
| EQ presets | have on confirmed models | `0406` |
| Own EQ | read only | read `0122`; write `0418` never sent (`:516`) |
| Bass level | part | 2 rows (oppo/models.rs:652, :693): item 4 |
| Three-band bass | missing | no such request in oppo/messages.rs:37: item 4 |
| Tap gestures, hold | have / part | oppo/gestures.rs:47 single, double, triple, hold only: item 11 |
| Swipe, call keys, hold steps | missing | same enum: item 11 |
| Wear, game mode, two devices, wind, vocal, dynamic bass, hearing profile switch | have per model | `:165` SWITCHES |
| Spatial audio switch / by type | have / missing | switch 27 in SWITCHES; `0422` absent: item 12 |
| Adaptive volume, prompt volume | missing | not in SENT or SWITCHES: item 13 |
| Find earbuds | have where an owner named it | `:323`; more models: part C |
| Hi-res sound | read only | part C |
| Golden Sound, fit test, personal noise test | closed | hearing test |
| Translation, AI keys, updates | out | phone, cloud, firmware |

### Nothing and CMF (Nothing X); 22 rows

| Feature | State | Proof or gap |
|---|---|---|
| Battery, noise modes and strengths | have | nothing/guard/lists.rs:48 |
| EQ presets, Dirac | have on most | message.rs:69; per model `:485` |
| Three-band own EQ | part | custom_eq.rs and READS_BY_MODEL: item 22 |
| 8-band EQ | missing | `F04F`, `F050` nowhere in nothing/: item 8 |
| Bass boost | have | message.rs:75; B193 write closed at `:563` |
| Spatial audio | part | message.rs:97: item 24 |
| Gestures | have per model | gesture.rs:266; not B190 (a real one ignored the change) |
| Wear, low latency, two devices | have | models.rs:309 and `not_tried` in guard/lists.rs |
| Call voice, leak control | missing | `F060`, `F075` absent: items 23, 25 |
| Personal noise cancelling | part | B155; the maker lists none for B171, B173 |
| Find, LDAC, power-off time, choosing a paired device | closed | NEVER_SENT `:266` |
| Hearing test, fit test, profile sharing, AI | out | hearing test, account, cloud |

### Soundcore; 41 models

| Feature | State | Proof or gap |
|---|---|---|
| Battery and state | have on 28 | 13 models get nothing (soundcore/guard.rs:401): item 7 |
| Noise modes and strengths | part, 15 models change it | guard/lists.rs:289 |
| EQ: 22 presets, own 8 bands | part | same list (ids `02 81`, `02 83`, `03 87`) |
| Controls | part | same list (`04 81`) |
| Hold steps, touch tone, wear, game mode, auto-off, surround | part | same list: items 26, 27 |
| Movie and game sound, press strength, case lights | missing | items 27 and 29 |
| Two devices | read only | NEVER_SENT `:846` (`0B 81`-`0B 85`) |
| LDAC, power off, volume limit, HearID, find | closed | NEVER_SENT `:846` |
| Sleep Earbuds: sounds, alarms | missing | not proposed: needs the case channel and stored sounds |
| AI, translation, updates | out | cloud, firmware |

### Xiaomi and Redmi; 38 models, 22 change something

| Feature | State | Proof or gap |
|---|---|---|
| Battery | have; Headphones Neo and Bone 2 not | xiaomi/evidence.rs |
| Noise mode | have per model | xiaomi/messages.rs:45, config `0B` |
| Strength of noise / transparency | missing or part | item 5 |
| EQ presets | part | item 30 |
| Own EQ | closed | config `37` at guard.rs:339: part C |
| Gestures | part: four slots, no swipe | evidence.rs:92: item 30 |
| Low latency | part | config `2F`; config `47` (Redmi 4 Active, 6 Play) missing |
| Two devices, spatial, adaptive, auto answer | missing | Config has only four entries (messages.rs:45): item 9 |
| Wear detection | missing | its state is in read `09`, never sent: part C |
| Find, serial number, restart, updates | closed | guard.rs:294 |

### Huawei (Audio Connect); 32 models, 26 change something

| Feature | State | Proof or gap |
|---|---|---|
| Battery, noise mode, strengths | have; FreeBuds Pro, Studio, FreeLace Pro battery only | huawei/models.rs:40: item 31 |
| EQ presets | have, only those the pair lists | messages.rs:111; more in the maker's list: item 14 |
| Own EQ | missing | `2B 49` not in guard.rs:96: item 14 |
| Wear, low latency | have | models.rs:40; Pro 4 low latency closed, but the maker lists it: try again |
| Gestures | missing | no gesture in the Feature list: item 2 |
| Head control, awareness, spatial, adaptive volume, drop alert | missing | item 15 |
| Pickup, HD calls, voice boost, language | missing | item 16 |
| Two devices, sound quality, find | closed | guard.rs:307 (two devices at `:338`) |
| Fit test, hearing, updates | out | |

### Honor; 13 models

| Feature | State | Proof or gap |
|---|---|---|
| Noise mode | part: X5 Pro, X5s Pro | guard.rs:219 |
| Strengths | missing | item 18 |
| Earbuds 3 Pro | name only | item 3 |
| Earbuds 4, FlyPods 3, Magic Earbuds | battery only | huawei/models.rs |
| EQ, gestures, game mode, spatial, bass on the newer products | closed | they go through `01 39` (guard.rs:316): part C |

### vivo and iQOO; 43 models, 5 with settings

| Feature | State | Proof or gap |
|---|---|---|
| Battery | have | vivo/models.rs:163 |
| Noise, strengths, EQ presets, game mode, wear | have on 5 | guard.rs:487 (Air3 Pro, 3e, 4, 5, 5 Hi-Fi) |
| Wind, own EQ | missing | no `606` or `617` in vivo/: items 19, 20 |
| Touch keys, spatial, two devices, codec, find, hearing | closed | guard.rs:891 (spatial `:913`) |

### Edifier; 41 names

| Feature | State | Proof or gap |
|---|---|---|
| Battery | 13 models; the other 28 probably not | catalog.rs:584-634: item 1 |
| Noise modes and strengths | 13 models by group | catalog.rs:211, :228; NeoBuds Pro 3: item 32 |
| EQ presets, game mode, LDAC | part, a few models | catalog.rs:265-285: item 10 |
| Gestures | missing | no such request in edifier/messages.rs:42: item 10 |
| Own EQ | missing | no `43`/`44` in edifier/: item 39 (W830NB) |
| Wear, prompts, wind, light, two devices | missing | item 33 |
| Power off, timers, reset, rename, pairing | closed | guard.rs:271 |

### Cambridge Audio; 8 names

| Feature | State | Proof or gap |
|---|---|---|
| A100: battery, noise, mono | have; the earbuds never say which mode is on (docs/cambridge-id-audit.md L56) | cambridge/guard.rs:55 |
| A100: game mode, wear, auto-off, dynamic EQ, EQ, touch | missing | no such id in cambridge/: item 6 |
| The seven others | name only | cambridge/models.rs:57: items 6 and 35 |

### The rest of docs/brands.md
- **JBL**: 5 models with settings (jbl/models.rs:78). Missing: item 17; also the newer "protocol 4" (35 models) and the Airoha ones (19), both L.
  Missing on our five: touch gestures, smart audio and video, speak-to-chat. Same PF file.
- **Jabra**: item 34. 20 more models by name with the older protocol: PF `data/jabra/settings.json` has their settings, official; effort L.
- **Sennheiser, Pixel**: PF changed nothing here since the commit our audits used, so I found nothing new. Not compared feature by feature.
- **Sony, Samsung, AirPods and Beats, Bose**: not in my list by name; I took them to be another report's. **Not checked here.** If no other
  report covers them, that work is still open. **DIZO** is under realme.

## C. Closed on purpose, and questions only the owner can answer

Each is on a never-sent list in the code. The owner decides; I propose none of them.

1. **OPPO family, own EQ write `0418`** (oppo/guard/lists.rs:516). Brings the user's own EQ to 66 models. Now official (PF `docs/oneplus/PROTOCOL.md` section 14).
2. **Honor, properties `01 39`** (huawei/guard.rs:316). Brings EQ, gestures, game mode, spatial and bass to about 70 newer products. Official.
3. **Two devices at once**: Huawei `2B 2E` (guard.rs:338, 24 products), Soundcore `0B 84`, vivo `014C` (guard.rs:891). Useful daily, but it can drop the link.
4. **Xiaomi, own EQ, config `37`** (guard.rs:339). Closed because sources disagreed on its meaning; the maker's app now settles it.
5. **Xiaomi, read `09`** (guard.rs:294). A read only. Would show and allow wear detection on 17 products.
6. **Sound quality or codec** (LDAC and similar): Nothing `F01C`, Soundcore `01 FF`, Huawei `2B A2`, vivo `0157`, OPPO `041A` (not built). Restarts the link.
7. **Power-off time**: Edifier `D1`-`D3` (guard.rs:271), Nothing `F00B` (CMF headphones). A timer, not a power-off now. Low harm.
8. **vivo touch keys** (`0150`, disputed). PF documents another command (592/336, L123), which is not on the list.
9. **vivo spatial audio `0139`** (guard.rs:913). Values disagreed; PF now reads plain on and off.
10. **Find by sound**: Huawei `2B 5D`, `2B 73`; Nothing `F002`; Soundcore `10 89`; vivo `0120`; more OPPO models. A loud sound near the ear.

Closed with no question: firmware; factory reset (Huawei `01 0D`, Edifier `07`); power off now (Edifier `CE`, Soundcore `01 89`); pairing and forgetting devices;
renaming (Edifier `CA`); clocks; logs; volume limits and "volume enhancer" (OPPO `0407`, realme, 34 models: louder; Nothing `F008`); Nothing calibration `F012`, `F013`;
fit tests (`2B 26`, `F014`, `0405`, Soundcore `09 01`); HearID, Golden Sound, Personal Sound and other hearing tests; translation, AI and account features.

## D. What I could not verify

- **Makers' pages: only search extracts**, not whole pages. Used: HeyMelody App Store page; support.nothing.tech and cmf.tech; service.soundcore.com; consumer.huawei.com
  Audio Connect help; edifier.com EQ page; cambridgeaudio.com and the Melomania App Store page; mi.com FAQ; vivo.com product pages. Honor: no page, only PF.
- **PF is a reading, mostly never tried on earbuds.** Model counts are the maker's lists as PF copied them. They may include products sold only in China.
- **Edifier item 1**: that the 19 fail today is my conclusion from two sources that disagree (our assumption, the maker's list). No one reported it. Keep Atom Max, W820NB and
  W200BT Plus as they are: ours come from real recordings, the list says otherwise. Nine named models are not in the list at all: WH700NB Pro, W800BT Pro, W800BT SE,
  ES850NB, NeoBuds Plus, Comfo C, Comfo Flex, X1 Lite, W260NC.
- **Soundcore items 7, 26, 27**: PF's flag proves that a layout was read from the app. PF also warns that each model still needs its own check. I did not check every byte.
- **vivo items 19 to 21**: PF's noise values contradict values proven on real earbuds, so its other vivo values need care.
- **Huawei**: earlier failures on real ones stand (FreeBuds 5i strength; Pro 4 low latency changed something else). The maker's list does not overrule them.
- **Nothing item 8**: PF says no real earbud was seen taking its curve write.
- **JBL and Jabra**: looked at more briefly than the ten brands named in the task.
- **People** numbers are guesses.
- **Cambridge item 6**: PF lists a read for the ambient mode, but our audit says a real A100 did not answer such a read. Treat noise read-back on this family as open.
