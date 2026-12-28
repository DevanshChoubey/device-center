# Earbuds and headphones of the big brands: what is still missing against each maker's own app

Work list for building sessions, by a research session on 2026-12-28. Not checked line by line: read each source again before building on it.

Date 2026-12-28. Read only; nothing built, tried or sent. Code read: /home/user/wt/ocreview (release 0.1.31).

**Short names used below**
- `P/` = crates/dc-protocol/src/ and `A/` = crates/dc-api/src/ in /home/user/wt/ocreview.
- PF = Omega-Destroyer/PairFree, GPL-3.0, commit 0ebba7871fb916dfbd3cf61c94c54fe7cfde4951, clone at /tmp/claude-0/s/154017361103/scratchpad/src/PairFree. It is a published reading of the makers' own apps that names app version and classes, so it counts as **official** under H2 (our Sony, Samsung, JBL and Sennheiser code already uses it so). Facts only, no code. Almost nothing in it was tried on real devices.
- OB = shu-vro/openbuds, GPL-3.0, commit b5d3e317d4df6700152bb914735977aa104bbf42, folder re/vendors/, clone in /tmp/claude-0/s/154017361103/scratchpad/src3/hunt-bose/shu-vro_openbuds. Also a reading of the makers' apps.
- KS = Kindleshard/unofficial-jabra-elite-8-active, commit cb19218d1bf535a738b22f8545177d3b2dba8793, `jabra-protocol-notes.md`, clone in /tmp/claude-0/s/154017361103/scratchpad/src2. Recordings of the maker's app on a real Elite 8 Active.
- MOS = mos9527/SonyHeadphonesClient, MIT, commit 6d6296a, `libmdr/src/HeadphonesV2.cpp`, clone in /tmp/claude-0/s/154017361103/scratchpad/src/cov-sony-mos9527-SonyHeadphonesClient.
- BC = aaronsb/bosectl, MIT, commit 67386bf, `NOTES.md`. Real Bose devices.
- Verdict: **now** = the source rule is met; **Try it** = one ordinary source or a disagreement on the value; **no** = closed today, reason given.
- "People" is my rough guess (memory): many / some / few. Effort: S under a day, M a few days, L a week or more, for the building session's size, not a promise of time.

**Biggest finding.** Our tables were mostly closed under the old two-source rule. With "one official source is enough" the main work is now building, not looking for sources. The five largest gaps are Jabra (20 models known by name only), JBL (5 of about 110 models), older Sennheiser headphones, Galaxy settings of the Buds3 Pro and Buds4 family, and the Sony settings the device itself lists.

## A. Work list, best first

Every row reads the value back unless "back" says otherwise. "Missing" proofs are in part B.

| # | Brand: feature | Models | Source with place | Verdict | Effort | Code touched | Back? |
|---|---|---|---|---|---|---|---|
| 1 | Jabra: settings of the Elite 8 Active that the app has and we do not: sidetone on/off and level `13 7C`, sleep timer `90`, voice/tones/none `3A`, mute reminder `1E`, answer by wearing `91`, mute by taking off `8F`, call sound `15`, automatic HearThrough with one earbud `F0`, automatic call volume `F1`, which modes the button cycles `BF` | Elite 8 Active (some) | KS L266-277 and L339-355 (each switched in the maker's app and read back); PF docs/jabra/SETTINGS.md L49-87 | now | M | P/jabra/{guard,messages,models}.rs, A/jabra.rs, session/jabra | yes |
| 2 | Jabra: the same settings by each model's own form | Elite 10 (some). 85t, Active 75t, 7 Active, Evolve2 55 (many) | PF docs/jabra/SETTINGS.md L9 (10), L631 (Active 75t), L670 (85t), L894 (7 Active), L1017 (Evolve2 55) | now | M after 1 | as 1 | yes |
| 3 | Jabra: battery, noise mode, equalizer and settings for models that are only a name today | Elite 7 Pro, 75t, 65t, Active 65t, 85h, 45h, 7 Sport, 10 Gen 2, 8 Active Gen 2, Flex, 65e, 45e, Active 45e, Evolve2 Buds/65/65 Flex/75/85, Evolve 65t/65e (many) | PF docs/jabra/MODELS.md L13-61 (product ids), SETTINGS.md (one form per model), PROTOCOL.md "GNP noise controls" and "PairFree's GNP session". Older ones use `13/87` or `13/76`, not `BE` | now | L | models.rs table built from forms | yes |
| 4 | JBL: more models of the frames we already speak (families "direct" and "feature") | about 50: Tune 520BT, 720BT, 670/675NC Live, Tune Flex, Tune Beam (2), Wave Buds, Wave Flex (2), Vibe Buds/Flex 2, Tune 230NC, Tour Pro 2, Tour One M2, Live Pro 2, Live Beam 3 (many) | PF data/jbl/devices.json (class, noise form, settings per model), docs/jbl/PROTOCOL.md L110-200 | now; our audit says "each needs its own check and the coordinator's word" | L (S per model later) | P/jbl/{models,guard,messages}.rs | yes |
| 5 | Galaxy: own nine-band equalizer: `89 09 g0..g8` (-10 to +10) and `86 06` | Buds3 Pro, Buds4, Buds4 Pro (many) | OB samsung/PROTOCOL.md table row "Custom EQ bands"; PF docs/samsung/PROTOCOL.md section 12, "134 and 137, the custom curve". Order differs: Buds4 family selects 6 first, Buds3 Pro sends the bands first | now | M | P/galaxy/{guard,messages}, A/galaxy_snapshot.rs, app page | yes: state byte for the preset, message 105 for curves |
| 6 | Galaxy: switches of the newer models: pause when an earbud is taken out `6C`, siren detect `DE`, adaptive volume `D9`, adjust sound to fit `DA`, voice boost and volume evening `6A`, in-ear detection for calls `6E` (0 is on), neck stretch reminder `C9` | by the makers' own lists (PF data/samsung/devices.json, `samsung_app`): pause: Buds3, Buds3 Pro, Buds4 Pro; siren: Buds3 Pro, Buds4 Pro; fit, voice boost, neck: Buds4, Buds4 Pro; calls: Buds3 family, Buds4 family; adaptive volume: Buds3 Pro (OB), T1 (many) | OB samsung table L180-262; PF docs/samsung/PROTOCOL.md L280-305 (state bytes 44-59), L340-349, L445-457. Not on the Buds3 FE (PF L436) | now | M | as 5, `SENT_IDS` | yes: state bytes 38, 46, 49, 50, 52/53, 57, 58 |
| 7 | Sony: switches the device lists itself: head gestures on/off (function FF), touch panel and voice-in-calls through general settings D1-D4, adaptive volume, auto play, caring charge, power saving, vibration | those that list the function: WF-1000XM5/XM6, LinkBuds Fit (gestures), WH-1000XM3 to XM6 (touch panel) (many) | PF docs/sony/PROTOCOL.md L228-275; MOS L43-68, L256-257, L862-866, L945-980 | now | M | P/sony/{v1,v2,guard/lists}.rs, A/sony.rs | yes |
| 8 | Bose: what the shortcut or action button does `0109` | QC35 II, NC 700, QC Ultra Headphones/Earbuds and 2nd Gen (many) | PF docs/bose/PROTOCOL.md L112; BC NOTES.md L98-101 (real NC 700). Offer only what the device's own mask lists | now | M | P/bose/{messages,guard/lists}.rs, A/bose_offer.rs | yes, device answers with STATUS |
| 9 | Bose: one-byte switches: auto volume `0120`, head gestures `0127`, flip to off `0116`, off when still `0114`, touch surface off `0122`, conversation mode `010D`, keep noise level `010E`, alerts `0108`, on-head detection `0110` | those that answer the read (some to many) | PF docs/bose/PROTOCOL.md L117, L200-202 (class names) | now | M | as 8 | yes |
| 10 | Sennheiser: older headphones over the serial port: battery, noise control where they have it, three-band equalizer, sidetone, podcast mode | HD 450BT, 458BT, 350BT, 250BT, 450SE, CX 350BT, IE 80S BT (many) | PF docs/sennheiser/PROTOCOL.md section 4.9 (L159), data/sennheiser/gaia2.json | now | L (second protocol, GAIA v2) | new file in P/sennheiser | yes |
| 11 | Sony: more choices for the keys and touch areas, from the list the device gives for each key (tracks, playback, assistants, volume, noise control button of the headphones) | WH-1000XM4 to XM6, WF-1000XM5/XM6, LinkBuds (many) | PF docs/sony/PROTOCOL.md L203 (`F0 type` lists the allowed presets), MOS | now | M | P/model.rs L157-192, P/sony/models.rs, A/touch.rs | yes |
| 12 | Pixel Buds 2a: write what we already read: in-ear, touch, two devices, hold action, balance, mono, conversation detection if it answers, head gestures | Pixel Buds 2a (some) | PF docs/pixel/PROTOCOL.md section 5.1 (table for "Pro, Pro 2, 2a"); OB pixel/PROTOCOL.md L188 (same) | now, per setting the earbuds answer; say "nobody is known to have tried" | S | P/pixel/models.rs L116-123 (`more_writes: &[]`), extra.rs | yes |
| 13 | AirPods: pause the music when an earbud is taken out, done by our app | every model whose ear reading we have (many, Linux only) | no new message: A/airpods.rs already has the reading, A/pause.rs L70 works for Galaxy only | now | S | A/pause.rs | not needed |
| 14 | Beats over the plain serial port (also Windows and macOS): one-earbud noise cancelling `047C/047E`, case tones `050C/050A`, in-ear `014C/014A`, battery `0152` | Studio Buds, Studio Buds+, Fit Pro, Powerbeats Pro (2), Solo 4, Solo Buds, Studio Pro (many) | PF docs/apple/B2P.md L19-70 (Beats app 2.12, function names) | now | L (new protocol) | new module beside P/airpods | yes |
| 15 | Beats: listening mode over the same port, read `0158`, set `015A` | those with noise cancelling (many) | PF docs/apple/B2P.md L38, L49, L65: the reading of the answer is only guessed there | Try it | S after 14 | as 14 | unsure |
| 16 | JBL: touch controls `77`, one set of actions per side | Live 770NC, TUNE BUDS, Tune Buds 2, Tune Flex 2, Wave Buds 2 and most of row 4 (many) | PF docs/jbl/PROTOCOL.md L267-324, per model `gestures` / `ui4_gestures` in devices.json. PF lists no gestures under `settings` for the Wave Buds 2, only in the ui4 sets | now | M | P/jbl/* | yes, `77 02 01 FF` |
| 17 | JBL: own ten-band equalizer | the five we have, then row 4 (many) | PF docs/jbl/PROTOCOL.md L952-1019; models with `calibrate` need the calibration sum described there | now; a wrong calibration could distort, so do the sum with test vectors first | L | P/jbl/messages.rs | yes, `A2 .. 255` |
| 18 | JBL: adaptive noise cancelling, auto compensation, Ambient Aware level `91 20`, sound effect, sound limiter for calls, spatial sound and power-off time of the feature family (`06`), speak to chat `9F` | Tune Flex 2, Tune Buds 2, Live 770NC (level) and more (many) | PF docs/jbl/PROTOCOL.md L200-262, L340-352, L565 | now | M | as 16 | yes |
| 19 | JBL: newest models, "protocol 4" | 35: Tune 530/730BT, 680/780NC, Live 680/780NC, Live Beam/Buds/Flex 4, Tour One M3, Wave/Vibe/Tune 3 series, Endurance (many, growing) | PF docs/jbl/PROTOCOL.md L415-441 and L637-735; two real reports `2151_*` (Endurance Peak 4) | now | L | new frame in P/jbl | yes |
| 20 | Sennheiser: touch actions of each earbud `1600/1601` | Momentum TW 3, TW 4, Accentum TW, Momentum Sport (some) | PF docs/sennheiser/PROTOCOL.md L116-125, data/sennheiser/touch.json (numbers and allowed gestures) | now | M | P/sennheiser/{guard,messages,models}.rs | yes |
| 21 | Sennheiser: voice prompts and tones `0801`, low latency `0817`, touch lock `1606`, battery protection `060A`, aptX Lossless `0407`, tap sensitivity `2600` | each model by its file: data/sennheiser/devices.json (many for the Momentum 4 and Accentum) | PF docs/sennheiser/PROTOCOL.md L62-80, L99-115. Our audit leaves low latency and prompts closed without a reason. Not the touch lock of the Momentum Sport: a real one does it otherwise | now | S to M | as 20 | yes |
| 22 | Sennheiser: equalizer and bass boost of the Accentum and Accentum True Wireless, on the new firmware | firmware 2.12.0 and up (Accentum) (some) | PF docs/sennheiser/PROTOCOL.md L81-90: ask `1000` first, only that answer opens it. Older firmware stays closed (its write `1002` is on our never-sent list) | now, when `1000` answers | M | as 20 | yes, per band |
| 23 | Codec in use, shown only | Sony that list function 12 / 13; all Sennheiser models (many) | PF docs/sony/PROTOCOL.md L284-291, MOS L90-91; PF docs/sennheiser/PROTOCOL.md L74 (`0800`) | now, read only | S | A/sony.rs, A/sennheiser.rs | read only |
| 24 | Galaxy: customise ambient sound in full, with conversation boost and noise reduction, `82` six bytes | Buds3 Pro, Buds4 Pro (many) | OB row "Customize ambient"; PF section 12 "130". Both agree on six bytes; the older four-byte form of GalaxyBudsClient is why it is closed (send_gate.rs L70-245). The volume range is not confirmed | now for the Buds4 Pro; Buds3 Pro range from the app's layout file is missing, take 0-4 | S to M | messages/send_gate.rs | yes, bytes 29, 30, 36, 37, 40 |
| 25 | Galaxy: per-gesture touch lock `90` (single, double, triple, hold, in calls, swipe) and touch-and-hold actions of the newest models `92` | Buds3 Pro ten bytes, Buds4 family (many) | OB rows "Touch controls lock", "Touch & hold action"; PF section 12 "144", "146" | now | M | as 24 | yes, byte 10, 11, 60 |
| 26 | Bose: open the changes that are closed as "not confirmed" (sidetone, voice prompts, auto pause, auto answer, equalizer) | QC Earbuds II, QC Ultra Earbuds 1 and 2, QC Earbuds, Sport Earbuds, Ultra Open (many) | PF docs/bose/PROTOCOL.md section 6, L104-117: the maker's app writes them the same way on every model that answers. Leave closed: multipoint (two forms), prompts of the QC45/QC Headphones (never answered), auto-off of the QC Headphones (one pair went away) | now, if the owner agrees that "the device answers the question" is proof for this model, as for Sony | S | P/bose/guard/lists.rs L253+ | yes |
| 27 | Pixel Buds A-Series and Pixel Buds (2020): in-ear, adaptive sound, touch, bass, loudness, equalizer | A-Series (many), 2020 (few) | PF docs/pixel/PROTOCOL.md section 2.2, 5.2, 5.3; OB pixel/PROTOCOL.md L107-121, L314-346 | now, but nobody has seen this link on a real device | L (second frame) | new frame in P/pixel | yes |
| 28 | Sony: ways of listening: background music with room size, cinema, voice, less sound leakage | LinkBuds Clip, WF-1000XM6, WH-1000XM6 (some) | PF docs/sony/PROTOCOL.md L231-240; MOS L643-741 | now for the Clip. WH-1000XM6 **only** with the status question first: a mode that is not available restarts it (MOS issue 76) | M | P/sony/v2.rs, A/sony.rs | yes |
| 29 | Sony: automatic power-off after a time on the newer headphones, `28 04 t t` | WF-C700N, WH-CH720N, WH-XB910N (many) | PF docs/sony/PROTOCOL.md L202, L214; MOS L878-890 sends a fixed second time | Try it (the two differ in the last byte). MOS looks like a placeholder, so one recording makes it "now" | S | P/sony/v2.rs L493, L842; A/sony.rs L177 | yes |
| 30 | Sony: LinkBuds Open, LinkBuds UC as new models; LinkBuds Clip settings instead of read only; touch areas of the WF-1000XM6 | (some) | PF data/sony/devices.json, L322 (recording of a real XM6); MOS docs/device-support | now, by the device's own list | S to M | P/sony/models.rs (WF-1000XM6 at L213, Clip at L612) | yes |
| 31 | Sony: bass level (EBB), ULT button sound, left/right balance | WH-XB900N, WI-SP600N, Sony ULT, others that list it (some) | PF docs/sony/PROTOCOL.md L141-185, L273; MOS | now for bass and balance (offer when the device lists them); ULT: check the preset names first | S | guard/lists.rs L866-911 lists it as switched off | yes |
| 32 | Jabra GAIA models | Elite 2, 3, 3 Active, 4, 4 Active, 5, Connect 5t (many, cheap models) | PF docs/jabra/PROTOCOL.md "GAIA devices" and "GAIA session" | now | L (third Jabra protocol; the frame is close to our Sennheiser GAIA v3) | new file in P/jabra | yes |
| 33 | Jabra: own five-band equalizer | Elite 8 Active, 10, 85t, 7 Active, Active 75t (many) | PF docs/jabra/PROTOCOL.md "Music EQ"; KS "Custom EQ range" (limits -450 to +450) | now; keep gains inside the limit each band reports | S | A/jabra.rs L50 takes presets only | yes, `7D 00` |
| 34 | Galaxy: Samsung H1 (headset) and T1 | new models (few yet) | PF docs/samsung/PROTOCOL.md L262-298, L340-356; data/samsung/devices.json SM-U700, SM-R545 | now | M | P/galaxy/models.rs L313 | yes |
| 35 | Sennheiser: Momentum 3, PXC 550, PXC 550-II | (some) | PF docs/sennheiser/PROTOCOL.md section 4.10 (L178); Gadgetbridge has the Momentum 3 noise control | now | L (third protocol) | new file | yes |
| 36 | Sennheiser: Momentum True Wireless 5, HDR 275/255, transparency steps of the TW 3 and Accentum TW | (few to some) | PF docs/sennheiser/PROTOCOL.md L27, L110; MTW5 and HDR 275 have no product file, only the platform | now for the steps (1, 50, 100); Try it for the two models | S | P/sennheiser/models.rs L429 | yes |
| 37 | JBL: models on Airoha chips | 19: Tune 670NC, 770NC, Live Buds 3, Tour Pro 3, Wave Beam 2 (many) | PF docs/jbl/PROTOCOL.md section 10 (L769-951); two real reports (`20F1`, `20FE`) | now | L | new module; section 10's own never-send list must come along | yes |
| 38 | JBL control on Windows and macOS | all JBL (many: most people use Windows) | our own work, no brand source: the link is refused at crates/dc-transport/src/winrt.rs L186 and iobluetooth.rs L141 | now (no source needed) | L | crates/dc-transport | - |
| 39 | Pixel: equalizer in half steps | Pro, Pro 2, 2a (some) | PF docs/pixel/PROTOCOL.md section 6 (`user_eq_increment` 0.5) | now | S | P/pixel/eq.rs, dcx | yes |
| 40 | Pixel Buds Pro 2: tap to mute in calls (38), noise control during translation (37) | those that answer (few) | PF docs/pixel/PROTOCOL.md section 5.1; OB L230. A real Pro 2 answered "unknown" | Try it, only after a pair answers the read | S | P/pixel/extra.rs | yes |
| 41 | Galaxy: own equalizer number on the Buds3 and Buds3 FE | (many) | GalaxyBudsClient says 7, the makers' apps of the sister models say 6; no reading of the Buds3 app names it | Try it | S after 5 | as 5 | yes |
| 42 | Galaxy: gestures lock and touch actions of older advanced models | Buds2 Pro, FE, Core (many) | five to seven byte forms per model: PF docs/samsung/PROTOCOL.md section 7 (L167) and section 13 (L397) | now where section 13 names the model's plugin | M | P/galaxy `touch_lock_ported` | yes |
| 43 | Sony: volume of the spoken messages, and the simpler noise control forms | WF-C510, WF-1000XM6, WH-1000XM6 (volume); WH-XB910N (noise control) (some) | PF docs/sony/PROTOCOL.md L200, L209, L241, L271. PF's write plays a sample in the ear, MOS sets that byte differently | Try it for the volume (send the form without a sound); now for the noise control forms | S | P/sony/v2.rs | yes |

**Count (43 rows): now 37, Try it 4 (15, 29, 40, 41), part now and part Try it 2 (36, 43).** Verdict "no" stands in part C, not in this list.

**Suggested split for five builders**: (a) Jabra 1, 2, 3, 33, 32; (b) JBL 16, 18, 4, 17, 19, 37; (c) Galaxy 5, 6, 24, 25, 42, 34, 41; (d) Sony 7, 11, 23, 29, 30, 28, 31, 43 and Pixel 12, 39, 27; (e) Bose 8, 9, 26, Sennheiser 20-22, 10, 35, 36, and Apple/Beats 13, 14, 15. Row 38 is a job of its own and helps most JBL people.

## B. Per brand

Maker's feature lists: read from PF and OB (their readings of the apps), and from search extracts of the makers' pages named below. The pages themselves were not opened (D).

### Sony (Sound Connect). Pages: helpguide.sony.net/mdr/2984, 2987, 2999, 3006, 3013 ("What you can do with / Using the Sound Connect app")
Have is `SonySettings`, A/sony.rs L23-39; models P/sony/models.rs L19 (26).

| Feature | State |
|---|---|
| Battery, noise control, ambient level | have (WH-XB910N noise control form missing: row 43) |
| Equalizer presets and bands (six and ten) | have; bass level and balance missing: switched off, P/sony/guard/lists.rs L866-911 |
| DSEE, speak-to-chat and its settings, pause when taken off, voice messages on/off | have, by model |
| Automatic power-off | part: `POWER_OFF_TIMER_READ_ONLY`, P/sony/v2.rs L493 (row 29) |
| Touch and key functions | part: five choices, P/model.rs L157-192; none for the WF-1000XM6 |
| Head gestures on/off | missing: only the training is known, as never sent (guard/lists.rs L1054) |
| Touch panel on/off, voice in calls (general settings) | missing: no field in `SonySettings` |
| Listening modes, leakage reduction | missing: same |
| Codec shown | missing: no Sony codec reading anywhere in `P/sony` |
| Connection: sound quality or stable | missing, see C (drops the link) |
| Two devices: on/off, choose | list is read only; changing is never sent (guard/lists.rs L1014-1030) |
| Adaptive Sound Control, 360 Reality Audio, Safe Listening, sleep/voice assistant set-up | missing, cannot or should not (C) |

### Samsung (Galaxy Wearable). Pages: samsung.com Buds4 Pro page and "Buds4 Series Available Features by Device" (PDF)
Have is `GalaxySetting`, A/galaxy_snapshot.rs L143; ids `SENT_IDS`, P/galaxy/guard.rs L39; models P/galaxy/models.rs L313 (13, and the Buds On with battery only).

| Feature | State |
|---|---|
| Noise control, levels, adaptive, modes for hold, voice detect and time | have, per model; disputed models closed in P/galaxy/messages/send_gate.rs L70-245 |
| Equalizer presets, balance, sidetone, one-earbud noise control, double tap on the edge, low latency, find | have, per model |
| Own equalizer | missing: id 0x89 is not in guard.rs |
| Pause on taking out, siren detect, adaptive volume, adjust to fit, voice boost, neck reminder, in-ear for calls | missing: 6C, DE, D9, DA, 6A, C9, 6E are not in guard.rs `SENT_IDS` |
| Customised ambient sound | part: older form only |
| Touch lock and hold actions | part: simple lock only |
| Lights of the Buds3 Pro (steady, solid, breathing) | missing: part of row 25 (byte 8 of `90`; `8E 00` turns them off) |
| 360 audio, head tracking `7C` | missing: the sound itself is made by the phone, no use on a computer |
| Fit test, hearing test, rename, seamless connection, Bixby | C |

### Apple AirPods and Beats. Pages: support.apple.com/108764, /104979, guide/airpods dev6d977ff21; the Beats app page was not found
Have: battery, ear reading, noise control off / cancelling / transparency (A/airpods.rs L39), Linux only: other systems have no L2CAP link (crates/dc-transport/src/iobluetooth.rs L138).

| Feature | State |
|---|---|
| Battery, ear state, three noise modes | have (31 models; not on models without noise control) |
| Pause when taken out | missing: A/pause.rs L70 needs `galaxy` (row 13) |
| Adaptive, conversation awareness, adaptive level, one-earbud noise cancelling, press speed and hold time, hold action, cycle, ear detection switch, case sounds | missing: all in `NEVER_SENT`, P/airpods/guard.rs L113 (see C, question 1) |
| Personalised volume, volume swipe, microphone side, tone volume, sleep detection, call buttons, crown direction, own equalizer (newest firmware) | missing and not on any list (`SENT`, guard.rs L77); same open question |
| Beats: everything over their own port | missing: no such module (rows 14, 15) |
| Hearing aid, hearing test, loud sound reduction, rename, Find My, automatic switching | closed |

### Bose. Pages: support.bose.com "customizing the touch control shortcut", "setting the adjustable Active Noise Cancellation mode"; "using modes" for the QC Ultra Headphones 2
Have is `BoseSetting`, A/bose_snapshot.rs L81; models P/bose/models.rs L380 (21).

| Feature | State |
|---|---|
| Battery, choose a mode, equalizer, spatial audio, sidetone, voice prompts, auto-off, auto pause/answer/transparency, two devices | have, per model; the closed ones are in P/bose/guard/lists.rs L253+ (row 26) |
| Noise level | have on the NC 700 and QC Earbuds; on models with modes only by choosing a mode |
| Make, change, name, clear modes; wind block; favourites | missing: 0x1F05-0x1F0A never sent (lists.rs L182 block; docs/bose-id-audit.md L217) |
| Names of the modes a person made | missing: only the maker's names are shown, A/bose_offer.rs L282-285 |
| Shortcut button | missing: the id exists (P/bose/messages.rs L39) and no setting uses it (row 8) |
| Auto volume, head gestures, flip to off, off when still, touch off and others | missing: not in `SENT`, lists.rs L62 (row 9) |
| Choose or forget a device, find by sound, power off | never sent (blocks 04, 07) |
| Ultra Open 2, Sport Open (both) | models known, no settings: `caps: NONE` in models.rs; row 9's "ask, show what answers" would open them |
| SoundSport, Pulse, Free, QC 30 | nothing: the maker's app no longer supports them, no source |

### Sennheiser (Smart Control, Smart Control Plus). Pages: sennheiser-hearing.com/smart-control-plus-app; App Store listing
Have is `SennheiserSetting`, A/sennheiser.rs L103; models P/sennheiser/models.rs L429 (9).

| Feature | State |
|---|---|
| Battery, noise cancelling, adaptive, anti-wind, transparency and level, on-head, smart pause, auto answer, comfort call, bass boost, auto-off, sidetone, sound mode | have, per model (docs/sennheiser-id-audit.md L139-216) |
| Equalizer | have: Momentum 4/5, HDB 630, TW 4, Accentum Plus; missing: Accentum, Accentum TW (row 22); TW 3 and Momentum Sport use or were read with `1002`, never sent |
| Equalizer presets by name | missing: our setting takes one band at a time (sennheiser.rs L121); the curves are in PF data/sennheiser/eq.json, S, can go with row 22 |
| Touch actions | missing: no `16xx` in P/sennheiser/guard.rs L516-549 (row 20). Momentum 4 and Accentum have fixed gestures in the app too |
| Prompts, low latency, touch lock, codec | missing: same lines (rows 21, 23) |
| Paired devices | read as a count on the Momentum 4, 5, HDB 630; connect/disconnect never sent |
| Sound Zones | missing: the phone's place, not a device setting |
| Personal sound (listening test), fit test, find, Auracast | C |
| Older GAIA v2 and Momentum 3 family, CX and TW 1/2 | missing: not recognised (rows 10, 35). CX and TW 1/2 speak only Bluetooth LE: PF section 3.1, L, after row 38 |

### JBL (JBL Headphones). Pages: global.jbl.com/app.html, support.jbl.com Personi-Fi 2.0; app 5.37.10 as read by PF
Have is `JblSetting`, A/jbl.rs L112; 5 models P/jbl/models.rs L78; Linux only.

| Feature | State |
|---|---|
| Battery, noise modes and level, six presets, spatial, low-volume equalizer, prompts, balance, VoiceAware, power-off | have, per model (`allowed`, P/jbl/guard.rs L502-514) |
| VoiceAware on the Tune Flex 2, Wave Buds 2, TUNE BUDS, Tune Buds 2 | missing: the sources disagree on the last byte: closed, could be "Try it" |
| Own equalizer, gestures, adaptive cancelling, compensation, sound effect, speak to chat | missing: not in guard.rs `allowed` (rows 16-18) |
| Smart Audio & Video, assistant choice, find, power off | never sent: guard.rs L425 (C) |
| Personi-Fi, SafeSound, PSAP, relax sounds, smart-case screen | C, or phone-only; the case screen of Tour Pro 2/3 is PF section 4.16, not studied |
| About 105 other models | missing (rows 4, 19, 37) |

### Jabra (Sound+). Pages: jabra.com support, "Can I change the button functions" (Elite 10 FAQ); App Store listing
Have is `JabraSetting`, A/jabra.rs L44; switches P/jabra/messages.rs L205; models P/jabra/models.rs L199.

| Feature | State |
|---|---|
| Battery, noise mode | have: Elite 8 Active, 10, Active 75t, 85t, Evolve2 55 (off and cancelling); 7 Active reads only |
| HearThrough level, pause | have: 8 Active, 10. In-ear and wind: 8 Active |
| Equalizer presets | have: 8 Active, 10, 85t; own bands missing (row 33) |
| Sidetone, sleep timer, announcements, mute reminder, answer/mute by wearing, call sound and volume, mode cycle | missing: `13 7C/90/91/8F` are refused (guard.rs test L586), the rest are on no list (rows 1, 2) |
| Buttons (MyControls) | never sent, "one source only": guard.rs L399-404. That reason is gone, see C question 2 |
| Voice language | never sent (guard.rs L390), needs a special mode |
| Dolby spatial sound `E4` | missing: the third byte is unknown to both sources (KS, PF): closed |
| Moments, Soundscapes, Find, MySound | phone side, or a hearing test |
| 20 + 7 models | name only: models.rs `named(...)` and `gaia(...)` (rows 3, 32) |

### Google (Pixel Buds app). Pages: support.google.com/googlepixelbuds 7685360, 12312672, 14005705, 15435244
Have is `PixelSetting`, A/pixel_snapshot.rs L110; switches P/pixel/extra.rs L12; models P/pixel/models.rs L73.

| Feature | State |
|---|---|
| Battery, noise control, volume equalizer, bands, presets, in-ear, touch, hold, two devices, balance, mono, conversation detection, case sounds, head gestures | have on the Pro 2; on the Pro without case sounds and gestures (it refuses them) |
| Pixel Buds 2a | part: three writes only, models.rs L116-123 (row 12) |
| A-Series, 2020 | battery over Fast Pair only (row 27) |
| Volume notices, exposure history, loud noise protection | read or closed: hearing safety |
| Spatial audio, translation, Gemini, Find | made by the phone or an account |
| Fit test | never called (plays a sound); docs/pixel-id-audit.md L152 |
| Pixel Buds 2017 | no source at all |

## C. Closed on purpose, and questions for the owner

Not proposed, one line each:
- Sony never-sent list (P/sony/guard/lists.rs L968): power off; choosing, connecting, disconnecting devices; noise cancelling optimiser (a measurement); factory reset. An opening would bring "choose which device plays" and "turn off from the app", which many people like.
- Sony connection mode and LE Audio (PF sony L201, L275): the headphones drop the link. H2 closes it unless the app handles the reconnect.
- Sony Safe Listening and highest volume, Adaptive Sound Control (needs the phone's place), 360 Reality Audio (account and ear photos).
- Galaxy never-sent list (P/galaxy/guard.rs L208): find while worn, voice wake words (100), hearing test result (103), power off, pairing. Also fit test `9D` (sound in the ear), extra loud ambient `96` (raised volume), loud noise reduction `49` (hearing), seamless switching `AF` (Samsung account).
- Sennheiser never-sent list (P/sennheiser/guard.rs L453): ring an earbud, connect/disconnect/remove a device, `1002`. An opening of `2C02` would bring "find my earbud" for the TW 4, Accentum TW and Momentum Sport, of the devices list "switch device". Also closed: eco mode (the app restarts the earbuds after it), personal sound, fit test, heart rate.
- JBL never-sent list (P/jbl/guard.rs L425): Smart Audio & Video (drops the link; 95 of 112 models have it, so it is the most-missed switch), voice assistant (restarts), find, power off. Also Personi-Fi (hearing test), SafeSound (volume limit), PSAP (amplifies sound).
- Bose never-sent list (P/bose/guard/lists.rs L182): firmware, devices (04), power and find (07), hearing assistance (0C), modes (1F05-1F0A).
- Pixel "never called" (docs/pixel-id-audit.md L152): force the switch to another device, fit test, exposure data. Volume notices are shown only.
- Everywhere: rename, firmware, reset, account and shop features.

Questions, most useful first:
1. **AirPods.** May the never-sent list be opened for conversation awareness, adaptive noise control and its level, one-earbud cancelling, press speed and hold time? It is closed because the earbuds do not repeat a change. New evidence: zeffd/airpods 02845aa (README, "The one real gotcha") wrote 0D, 28, 26, 1B, 35, 2E and 1F on one real pair (A3055/A3056, firmware 81.2675) and saw the values **after a reconnect**; volume swipe 25 and 23 were silently refused. Proposal: say "sent, will be checked at the next connection", then read. It would be the biggest gain for the most people, but Linux only.
2. **Jabra buttons** (`13 9A`). The reason on the list ("one source only") no longer holds for the Elite 8 Active: KS L279-338 wrote and read back every action on a real one, and PF docs/jabra/SETTINGS.md L55-72 has the maker's own table. May it be opened? Effort M.
3. **Bose modes** (`1F06`, `1F08`, `1F09`). A mode a person makes themselves is what Bose sells most. PF docs/bose/PROTOCOL.md L145-167 has the app's layout, BC NOTES.md L200-215 changed modes 5 to 10 on real headphones without a sign-in. May "change the level, wind block and spatial audio of the person's **own** mode" be opened, and "new / clear" later? The maker's modes stay locked by the device.
4. **JBL Smart Audio & Video** and **Sony connection mode**: may the app send a change that makes the device drop and come back, if it says so first and waits for the reconnect?
5. **Is "the device answers the question" enough proof that the model has a Bose setting?** Row 26 and the open earbuds depend on it.
6. **JBL**: may row 4 add models from the maker's files in one go, marked "nobody is known to have tried this", or one by one?

## D. What I could not verify

- No device was used. PF says itself that hardly anything in it was tried: none of Sennheiser except two Momentum 5 reports, no Sony but a few reports, no Beats, no Jabra but two reports of reads.
- The makers' pages: I only saw search extracts, never a page itself. Feature lists therefore rest on PF and OB, which read app versions of 2026. The Beats app page, the Samsung support pages for the Buds3 Pro, and Sennheiser's Momentum 4 manual gave nothing useful.
- Which earbuds list which Sony function: known from real lists only for WF-1000XM5, WF-1000XM6, WF-C500, WF-C700N, LinkBuds Clip, WH-1000XM3 and XM4. For the others "offer when listed" decides.
- Galaxy adaptive volume on the Buds4 family: the state has the byte (PF docs/samsung/PROTOCOL.md L282) but the app's per-model list names it only for the T1, so do not offer it there.
- The number of people per model is my guess from memory.
- One count to recheck when building row 4: PF lists 112 JBL entries, and some names appear twice with another product id.
- The audits of Bose and JBL were written before or around the rule change of 2026-12-25; docs/vendor-parity.md (L225-420) is out of date for Jabra, JBL and Sennheiser. Do not plan from it.
- PF and OB both read the makers' apps; where a row names both they still count as one kind of source. OB read only the Buds3 Pro app, so its table proves nothing for the Buds3 or Buds3 FE.
