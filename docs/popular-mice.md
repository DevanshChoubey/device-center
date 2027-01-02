# Popular mice: can G HUB and Synapse go?

What a person with one of these mice can do here, what they cannot, and why. Read and changed 2026-12-24, after 0.1.25. The rules are in
[input-id-audit.md](input-id-audit.md), "When something can be changed"; the commands, their bytes and older sources there and in `research/input/`.

**Nothing in this file was tried on a mouse by us**, but for what `docs/devices.md` says of the Basilisk V3 Pro.

- **yes**: read, and can be changed. **yes\***: the same, and nobody was seen to change it on that model; the app says so.
- **read**: shown, cannot be changed. **no**: not shown. **–**: the mouse has none.
- **In bold**: missing or only read in 0.1.25, and can be changed since. The number is the reason or the source below the table.

## Logitech

All settings are those of the profile in the mouse's memory that is in use. A mouse whose memory was never written is different: see [1](#logitech-notes).

| Mouse, connection | Battery | DPI, stages | DPI shift step, first step | Polling rate | Buttons: keys, media, mouse | Buttons: DPI, profile, scroll sideways | Second layer (G-Shift) | Lights | Sleep | Lift-off distance | Profile in use |
|---|---|---|---|---|---|---|---|---|---|---|---|
| G502 X Lightspeed, receiver | yes | yes | **yes** | yes | yes | **yes** | **yes** | – | no [5] | no [7] | yes |
| G502 X Lightspeed, cable (C098) | no [2] | no [2] | no | no | no | no | no | – | no | no | no |
| G502 X Plus, receiver | yes | yes | **yes** | yes\* | **yes** | **yes** | **yes** | **yes** [4] | no [5] | – | yes |
| G502 X Plus, cable (C095) | no [2] | no [2] | no | no | no | no | no | no | no | – | no |
| G502 X, cable only (C099) | – | **yes** [3] | **yes** | **yes** | **yes** | **yes** | **yes** | – | – | – | **yes** |
| G502 Hero, cable only (C08B) | – | **yes** [3] | **yes** | **yes** | **yes** | **yes** | **yes** | **yes** [4] | – | – | **yes** |
| G502 Proteus Spectrum, cable only (C332) | – | **yes\*** [3] | **yes\*** | **yes\*** | **yes\*** | **yes\*** | **yes\*** | no [4] | – | – | **yes\*** |
| G102, G203 Lightsync, cable only (C092) | – | **yes\*** [3] | **yes\*** | **yes\*** | **yes\*** | **yes\*** | **yes\*** | no [4] | – | – | – |
| G502 Lightspeed, receiver and cable (C08D) | Linux [7] | yes | **yes** | yes | yes | **yes** | **yes** | **yes** [4] | no [5] | – | yes |
| G Pro Wireless, receiver and cable (C088) | Linux [7] | yes\* | **yes\*** | yes\* | yes\* | **yes\*** | **yes\*** | no [4] | no [5] | – | yes |
| G Pro X Superlight, receiver and cable (C094) | yes | yes\* | **yes\*** | yes\* | yes\* | **yes\*** | **yes\*** | – | no [5] | – | yes |
| G Pro X Superlight 2, receiver, profile format 7 | yes | **yes** [8] | **yes\*** | **yes** | **yes\*** | **yes\*** | **yes\*** | – | no [5] | **yes\*** [8] | **yes\*** |
| G Pro X Superlight 2, receiver, profile format 6 | yes | read [9] | no | read | no | no | no | – | no | no | no |
| G Pro X Superlight 2, cable (C09B) | no [2] | no [2] | no | no | no | no | no | – | no | no | no |
| G305, receiver | yes | yes | **yes\*** | yes\* | yes\* | **yes\*** | **yes\*** | – | no [5] | – | – |

### Logitech notes

1. **A mouse that never had a profile of its own** (never set up by G HUB for "On-board memory") uses its factory's, which cannot be written. Everything but the
   switch "Onboard profiles" is then read only. This is the largest gap that is left, because many people have such a mouse. How to give it profiles is known: copy the factory's
   into sectors 1 to 5 with a checksum and write the list last. [OA](#sources) did it on a real G502 X Lightspeed
   ([hardware-tests.md L436-L464](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L436-L464)); R and S have it as code. **It cannot be undone**: an
   empty sector has no right checksum, so the mouse refuses to store it again (OA, the same; [MO STATUS.md L120-L130](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L120-L130)).
   Our rule asks for a way back. So it is closed until the owner decides.
2. **Cables of C095, C098 and C09B:** K lists the ids; no source says which USB interface answers. By the receiver they work.
3. **C08B and C099:** interface 1, collection FF00:0001. C08B: S [descriptors.py L419](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/descriptors.py#L419),
   MO (real) [STATUS.md L184-L187](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L184-L187). C099: OA (real)
   [hardware-tests.md L151-L156](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L151-L156). The audit left interface 1 out because "what is typed can arrive there too". That is so for
   keyboards. On a mouse it carries only the keys that its own buttons send. C092 and C332, since 2026-12-28: S L424, L429 and OpenRGB; [input-id-audit.md](input-id-audit.md), "Cabled devices".
4. **Lights are stored in the profile** as blocks of 11 bytes from byte 208. Which block is which light was open. It is settled for two mice: the first is the logo, the second the lights
   that show the DPI. MO saw it on a G502 Hero ([STATUS.md L341-L346](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L341-L346)), P on another
   ([logitech-onboard-profiles.md L363-L370](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L363-L370)) and on a G502 Lightspeed; KI has the same for its
   G502 Lightspeed ([profiles.py L15](https://github.com/Kipry/Logitech-G502-driver/blob/cfd9df7970e3b5bdf39dce1d2c95a6f86f9a6e30/profiles.py#L15)). Only R's code says otherwise. The G502 X Plus has one light, in the second block, and byte 252 must be 0 or its own animation
   covers it: OE (real) [README.md L116-L150](https://github.com/compact161/g502-onboard-editor/blob/a040e788ae17780a479f7c5fc54ce791ee672541/README.md?plain=1#L116-L150), R's device file. For the G Pro Wireless no source says which block is which.
5. **Sleep time:** S and R have two times at bytes 28 to 31 (44 to 47 in format 7). S says milliseconds
   ([capabilities.md L262-L263](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/docs/capabilities.md?plain=1#L262-L263)); P reads the usual 60 and 300 as seconds; FE says "likely seconds",
   not measured. They disagree on the unit and nobody measured it: not shown.
6. **Format 10** (a G502 X Lightspeed with the newest firmware) has the feature for it (2202). Nobody says whether it can set the distance.
7. **G502 Lightspeed, G Pro Wireless:** older firmware gives volts, no percentage. On Linux the kernel makes an estimate of it. We do not show a guess, so on Windows and macOS there is
   no level.
8. **Format 7.** Layout from two projects that do not share code: R's [pull request 1676](https://github.com/libratbag/libratbag/pull/1676) (30ffb475, `src/hidpp20.c` L2365-L2400) and S's
   [pull request 3345](https://github.com/pwr-Solaar/Solaar/pull/3345) (e924b993, `hidpp20.py` L1561-L1620). FE wrote DPI and polling rate to a real Superlight 2, read the
   sector back and saw the mouse use it ([ONBOARD_PROFILES.md L155-L177](https://github.com/Ad1FPS/Featherweight/blob/7c006c14e585a4c002f9f7aad1e40be4a11d0704/docs/ONBOARD_PROFILES.md?plain=1#L155-L177)); it says the same of
   the lift-off distance, without a log. FE calls bytes 1 to 3 by other names; its own
   mouse fits the names of the other two (its "default" points at an empty stage).
9. **Format 6** (older firmware of the Superlight 2): only R says that it is format 7 without one byte. Read only. The maker's update makes it format 7.

### First profiles for a Logitech mouse that never had any: not built

The coordinator passed on, 2026-12-24, that the owner allows this under conditions. One of them: if it cannot be shown that a cut write **of the list itself** leaves a working mouse, it stays closed. It cannot
be shown, so nothing of it is built, and the guard is as it was.

| Step | Sources | When it is broken off right after |
|---|---|---|
| 1. Check: a known format, the list (sector 0) all `FF` or all `00`, or refused by a G305 | OA [L444-L447](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L444-L447), S [L1651](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1651), P [L95-L99](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L95-L99) | nothing was written |
| 2. Read the factory's list (0100) and profiles (0101 and on). **They have no checksum** (`FF FF`), so a "correct checksum" cannot be asked of them; reading twice and comparing could stand in | GH [hardware-notes.md L9-L10](https://github.com/Ahmedxsaad/g502-hub/blob/d839f9deb3f7a893cfd2a06dcdbfb4d19812b9d7/docs/hardware-notes.md?plain=1#L9-L10), P [L89-L91](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L89-L91) | nothing was written |
| 3. Write a factory copy with a checksum into each of the sectors 1 to 5, and read each back. With fewer factory profiles than places, the rest are copies of the first | OA [L453-L455](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L453-L455) (real), GH [L14-L17](https://github.com/Ahmedxsaad/g502-hub/blob/d839f9deb3f7a893cfd2a06dcdbfb4d19812b9d7/docs/hardware-notes.md?plain=1#L14-L17), P [L116-L119](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L116-L119) | the mouse uses its factory profiles: it needs a list that points to the copies (P [L102-L103](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L102-L103)). The sectors cannot be made empty again (MO [L120-L130](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L120-L130)) |
| 4. Write the list last: `00 n on FF` for each, on or off as in the factory's list, `FF` to the end, a checksum | OA [L453-L455](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L453-L455) (real), GH, P. R and S write `00` in the fourth byte, and `FF FF 00 00` at the end | **not known**, below |
| 5. Read the list back; choose the copy of the profile that was in use | OA (real), GH, P | the mouse has its own profiles |

**Why step 4 is not safe enough to offer:**

- **No source cut it off.** OA, the only one that did all of this on a real mouse, lists "Unplugging the mouse during a write" as not tested ([L599-L602](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L599-L602)). P "has never met a mouse without a profile
  list" ([L61](https://github.com/hex-dump/perihub/blob/809041bf0780a997fee3afd35d97f734661effb7/docs/protocols/logitech-onboard-profiles.md?plain=1#L61)). GH describes it from OA and from a user's backup.
- **A damaged list can be kept.** OA wrote a list with a wrong checksum to a wired G502 X: the mouse answered with an error and stored it all the same ([L292-L301](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L292-L301)). A G502 Hero refused such a write and kept
  what it had, but for another sector (MO [L120-L130](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L120-L130)). So mice differ.
- **Which profiles a mouse uses with a damaged list, nobody says.** That it takes the factory's is seen for an *empty* list only. "Wrong checksum, so the factory's" is what R's program does when it reads, not something seen on a mouse.
- **The sources do not agree step by step.** S writes the list *first* (`write`, [L1730-L1741](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1730-L1741)), and R copies only the profiles that are on.

What speaks for it: OA repaired its damaged list by writing it again ([L303-L314](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L303-L314)), its entries being whole. So a mouse that still answers can probably be helped.

**What would settle it:** on a mouse with profiles of its own, with a copy: a list with a wrong checksum *and* half of its entries `FF`; then which profile it reports, whether the buttons click, the same after unplugging, and
whether writing the list again brings all back. On two of these mice, one by cable and one by receiver.

Until then: G HUB or Onboard Memory Manager sets such a mouse up once; after that everything here works.

## Razer

| Mouse, connection | Battery | DPI, stages | Polling rate | Buttons: keys, media, mouse | Buttons: DPI, scroll sideways | Second layer (Hypershift) | Lights | Sleep | Lift-off distance | Profile in use |
|---|---|---|---|---|---|---|---|---|---|---|
| DeathAdder V2 (0084) | – | yes | yes | yes\* | **yes\*** | **yes\*** | yes [10] | – | no [11] | no [12] |
| DeathAdder V2 Pro, cable (007C) | yes | yes, stages\* | yes | yes | **yes** | **yes\*** | yes | yes\* | no [11] | no [12] |
| DeathAdder V2 Pro, receiver (007D) | yes | yes | yes | yes | **yes** | **yes\*** | yes | yes | no [11] | no [12] |
| DeathAdder V3 (00B2) | – | yes, stages\* | yes, to 8000 | yes | **yes** | **yes\*** | – | – | no [11] | no [12] |
| DeathAdder V3 Pro (00B6, 00B7) | yes | yes, stages\* | yes | **yes** | **yes** | **yes** | – | yes | no [11] | – |
| DeathAdder V3 Pro, newer cable (00C2) | yes | yes\* | no [13] | yes\* | **yes\*** | **yes\*** | – | yes\* | no [11] | – |
| DeathAdder V3 Pro, newer receiver (00C3) | yes | yes, stages\* | no [13] | yes\* | **yes\*** | **yes\*** | – | yes\* | no [11] | – |
| DeathAdder V3 HyperSpeed (00C4, 00C5) | yes | yes, stages\* | yes | yes\* | **yes\*** | **yes\*** | – | yes\* | no [11] | – |
| Viper Ultimate (007A, 007B) | yes | yes, stages\* | yes | yes | **yes** | no [14] | yes | yes | no [11] | no [12] |
| Viper V2 Pro (00A5, 00A6) | yes | yes, DPI\* | yes | yes | **yes** | no [14] | – | yes | no [11] | – |
| Viper V3 Pro (00C0, 00C1) | yes | yes | yes, to 8000 by receiver | yes | **yes** | no [14] | – | yes | no [11] | – |
| Basilisk V3 Pro (00AA, 00AB) | yes | yes | yes | yes | **yes** | **yes\*** | yes | yes | no [11] | yes |

**1532:00C2 to 00C5 are not empty.** The table of the audit has "nobody" under "Seen on it by" for 00C2, which means that nobody was seen to change it. Battery, DPI, stages, sleep and
buttons are there for all four in 0.1.25.

10. The light of the logo and the wheel, by their own numbers. Number 05 makes a DeathAdder V2 drop off the bus: never sent.
11. **Lift-off distance and surface:** class 0B. Three projects wrote it to a real mouse (RT, FN, MV), and they do not agree on the bytes: MV has another meaning for the third one. `NEVER_SENT` has 0B02, 0B04, 0B05, 0B08, 0B09, 0B0C and 0B0D
    ("a wrong value spoils the tracking"), which stays as it is, and since 2026-12-29 0B0B, which waits for the owner; 0B03, 0B10, 0B11, 0B13 and 0B14 are not on it.
12. **Profiles:** RT gives these mice four places. Nobody was seen to choose one on them, and only RT says it for these models.
13. **Polling rate of 00C2 and 00C3: the sources still disagree.** 00C2: O has `00:05`, RT `00:0E`. 00C3: O and RT have `00:40`; M changed and read back `00:05`; on the older receiver (00B7) OM measured that
    `00:40` is stored and changes nothing. MV uses `00:05` for both ids without having seen one. Most signs are for `00:05`; none was measured on a 00C3.
14. **Second layer:** a real Viper Mini, and by one of two reports a Viper V3 Pro, answers for the first layer when it is asked about the second. Closed on 2026-12-26: [input-id-audit.md](input-id-audit.md), "Second layer of buttons".

### Sources for the two columns that are new

| What | Real mice | Also |
|---|---|---|
| Logitech, functions `90 01` to `90 0B` | OA wrote each of them, in both layers, to a G502 X, a G502 Hero and a G502 X Lightspeed, and read them back ([L355-L421](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L355-L421), [L22-L39](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L22-L39)) | S [hidpp20.py L1419-L1437](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1419-L1437), R [hidpp20.h L595-L613](https://github.com/libratbag/libratbag/blob/f77322f9c8fa3d6ef27685628a5bed8080954ac9/src/hidpp20.h#L595-L613) |
| Logitech, second layer at byte 96 | MO: each button typed its own letter while G-Shift was held, on a G502 Hero ([STATUS.md L355-L359](https://github.com/Blue-Sky-Bandit/mousey/blob/19c6dbe43f4b2ded2928c805bc3578fabbe33f36/STATUS.md?plain=1#L355-L359)); OA | S [hidpp20.py L1567](https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/lib/logitech_receiver/hidpp20.py#L1567) |
| Logitech, first step (byte 1) and shift step (byte 2) | OA ([L113-L130](https://github.com/elberacasa/omalogi/blob/d722f076253bf2541d0d191c24ead3df78acd233/docs/hardware-tests.md?plain=1#L113-L130)); OE | S, R |
| Razer, second layer (third byte of `02/0C` is 1) | RT on a Viper V4 Pro ([protocol.md L353](https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md?plain=1#L353)); OM on a Naga V2 HyperSpeed ([razer-testing.md L391-L415](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/razer-testing.md?plain=1#L391-L415)); FN on a Viper V3 Pro SE and others ([FEATURES.md L119-L121](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L119-L121)); FN also on its author's Viper V3 Pro ([L281](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L281)); MV on a DeathAdder V3 Pro ([PROTOCOL.md L85-L101](https://github.com/ParkerFoundry/MotusVane/blob/88be81cc2b48ed1c0cd683fe04a009f0d47eae4f/docs/PROTOCOL.md?plain=1#L85-L101)) | the maker's list in RT has the layer for each mouse of the table |
| Razer, DPI functions `06 01 01`, `02`, `06` and `06 05 05 X X Y Y` | FD's capture of the maker's app; RT; OM; MV (the first three) | [remapping.md](research/input/remapping.md) |
| Razer, the button that holds the layer, `0C 01 01` | OM, tried by hand ([L407](https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/docs/razer-testing.md?plain=1#L407)); BH read it on a V3 Pro; MV, who writes it in both layers | FN |

### What to know of the new parts

- **The first copy is older than some of what is new.** A copy that 0.1.25 made of a mouse has the whole profile of a Logitech mouse and both layers of a Razer one, so all of it goes back. No copy is made again.
- **Copies count per connection**, as before: by cable and by receiver are two.
- **A macro in a second layer** stays as it is: another part of the memory has it. G HUB can leave a second layer full of them (MO saw a G502 Hero with one).
- **Another DPI while held** is a stage on a Logitech mouse (one for the whole profile) and a DPI per button on a Razer one.
- **Lights** have no brightness, period or power-saving light here. On a G502 X Plus the makers' own animation ends with the first change and comes back with "Put every original back".
- **The lift-off distance** is one for all DPI stages. When they differ, or another program set another number, it is not shown.

## ATK, VXE and VGN

Added 2026-12-26. Which rows a mouse has comes from its sensor and from what ATK HUB, the maker's web app, lists for it; the sources, the numbers of
each mouse and what is closed are in [input-id-audit.md](input-id-audit.md), "ATK, VXE and VGN". By cable and by receiver it is the same, but the
system matters. **Windows:** all of it. **Linux:** all of it with the helper program that the `.deb` installs, because the settings come together with the keys that the buttons press; the VXE R1 NK
by its cable needs none. **macOS:** only the VXE R1 NK by its cable. Nothing of this was tried on a real mouse by us.

On the A9 Ultimate, MAD R+ and VXE R1 Pro with the documented USB links, **Keep in the mouse** stores the
current profile’s settings after a confirmed edit. The mouse briefly switches to another profile and back, so its
pointer speed and button actions can change for a moment. Device Center checks that the original profile is active.
Switch the mouse off and on to check that its settings stayed. [Supported links and evidence](input-id-audit.md#atk-vxe-and-vgn)

| Mouse | Battery | DPI, stages | Polling rate | Buttons: mouse, DPI, off | Buttons: keys, media | Light of the stage, colours | Sleep, debounce, straight lines | Motion sync, ripple control | Lift-off |
|---|---|---|---|---|---|---|---|---|---|
| VXE R1 Pro | yes | yes | yes | yes | yes\* | yes | yes | yes | yes |
| VXE R1 Pro Max | yes | yes | yes | yes\* | yes\* | yes [1] | yes | yes | yes |
| VXE R1 SE+ (2,31) | yes | yes | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* |
| VXE R1 NK, second protocol | yes | yes | yes | yes | keys yes, media read | no | yes | yes | yes |
| ATK X1 Pro Max | yes | yes | yes | yes\* | yes\* | yes\* | yes | yes | yes |
| ATK A9 Ultimate+ (1,53) | yes | yes | yes | yes | yes | – | yes [6] | yes\* | yes, 0.7 to 1.7 mm |
| ATK A9 Ultimate | yes | yes [3] | yes [3] | yes [3] | yes\* [3] | yes [3] | straight lines yes [3], others yes\* [3] | yes\* [3], yes [3] | yes, 0.7 to 1.7 mm [3] |
| Dragonfly F1 Pro and the rest of the list, first protocol | yes | yes\* [4] | yes\* | yes\* | yes\* | yes\*, where ATK HUB lists one | yes\* | yes\* | yes\*, or no [2] |
| the rest of the list, second protocol | yes | yes\* [5] | yes\* | yes\* | keys yes\*, media read | no | yes\* | yes\* | yes\*, or no [2] |

1. Not shown while the mouse says "breathing" and "off" at once.
2. A PAW3395 Ultra, or a PAW3950 in the second protocol: the sources disagree on its heights.
3. The mouse forgets it when it is switched off; the app says so.
4. Not with a PAW3311 or PAW3315.
5. The number of stages stays as it is, and there is no button to change it.
6. The time after which its radio sleeps, 10 seconds to 4 minutes. The A9 Ultimate+ with the numbers 1,39 shows no sleep time.

## ASUS ROG and TUF

Added 2026-12-28, for Linux, Windows and macOS, by cable, by their own receiver and by the ROG Omni receiver. Behind the Omni receiver Linux needs the helper program that the `.deb` installs. Lift-off is closed
on all of them: the command that sets it also calibrates. Sources, ids and what else is closed: [input-id-audit.md](input-id-audit.md#asus-rog-and-tuf). Not tried by us.

| Mouse | Can Armoury Crate go? |
| --- | --- |
| ROG Keris II Origin | Mostly: battery, DPI, rate, sleep, lights, profiles. Not lift-off and the buttons |
| ROG Harpe Ace Aim Lab Edition | The same, and debounce |
| ROG Harpe Ace Mini | DPI, rate, sleep, profiles. Not the light, the buttons and lift-off |
| ROG Harpe II Ace | With the cable: DPI, rate to 8000 Hz, sleep, light. By its receiver only the battery: the receiver does not say which of two mice it has |
| ROG Gladius III Wireless AimPoint, Chakram X, Keris Wireless AimPoint | DPI, rate, debounce, lights, profiles. Not sleep, buttons and lift-off |
| ROG Keris II Ace | Battery, rate, sleep, light. Not the DPI |
| Older ROG and TUF mice | Rate, debounce and lights on most, DPI on about half |
| TUF M4 Wireless, Harpe Ace Extreme, ProArt MD301 and others | Battery only |

## Rapoo

Added 2026-12-28, for Windows and Linux, by cable and by receiver. Sources, ids and what is closed: [input-id-audit.md](input-id-audit.md#rapoo). Not tried by us.

| Mouse | Can Rapoo's program go? |
| --- | --- |
| VT7 MAX | For battery, DPI, rate to 8000 Hz, motion sync, sleep and lift-off. Others changed all of these on one. Not for debounce, straight lines, buttons and macros |
| VT2, VT3 | The same without lift-off |
| Every other VT mouse with an nRF54 chip (VT0 to VT9, MAX, Air, V2, Pro V2, MASTER, Gen 3) | The same by Rapoo's own list; nobody is known to have tried it |
| VT9 Pro 4K, VT3 Pro HSDM and the others of that line | Battery, DPI, rate to 4000 Hz by receiver, motion sync, sleep. These mice lose some questions: a change can fail, and the app then says so |
| VT9 Pro (nRF52), MT760 | Battery only |

## Lamzu, WLmouse and Pulsar

Added 2026-12-28, by cable and by receiver. Sources, ids and what is closed: [input-id-audit.md](input-id-audit.md#lamzu-and-wlmouse) and [the section after it](input-id-audit.md#first-lamzu-mice-and-pulsar). Not tried by us.

| Mouse | Can the maker's program go? |
| --- | --- |
| Lamzu Thorn V2, WLmouse HUAN | On Linux, Windows and macOS for battery, profile, DPI, rate, lift-off, straight lines, motion sync, ripple control, sleep and debounce. Others changed all of these on one. Not for buttons, macros and the angle of the sensor |
| Lamzu Maya X, WLmouse Beast Max | The same; others tried a part of it |
| The other newer Lamzu and WLmouse mice | The same by the makers' own lists; nobody is known to have tried it |
| Lamzu Atlantis, Thorn, Maya, Paro of the first generation | On Windows and Linux for the same without the profile. Others changed all of it on an Atlantis Mini |
| Pulsar Xlite, Xlite V3, X2, X2V2, X2A, X2H | On Windows and Linux for the same without the profile; the DPI stage in use only with the button on the mouse. Others changed all but sleep on an X2H Mini |
| Newer Pulsar mice (X2 CrazyLight, X3, Xlite V4, Feinmann) | Not listed yet |

## Ninjutso and Glorious

Added 2026-12-28, by cable and by receiver. Sources, ids and what is closed: [Ninjutso](input-id-audit.md#ninjutso), [Glorious](input-id-audit.md#glorious). Not tried by us.

| Mouse | Can the maker's program go? |
| --- | --- |
| Ninjutso TEN | On Windows and Linux for battery, DPI, rate to 8000 Hz, lift-off and motion sync, which another owner changed. Not for sleep, which is only shown, buttons and the light of the receiver |
| Ninjutso Sora V3 | On Windows and Linux for battery, DPI, rate and sleep; nobody is known to have tried it |
| Ninjutso TEN AIR | No: battery and settings are shown, and cannot be changed, because only one source has it |
| Ninjutso Sora V2, Sora V1 | Not listed yet: a fact or a source is missing |
| Glorious Model O 3, Model D 3 Wireless | On Linux, Windows and macOS for battery, DPI, rate to 8000 Hz, lift-off, motion sync and sleep. Others changed all of these. Not for debounce, light and buttons |
| Glorious Model O, O-, D, D- Wireless, O Pro, O 2 Pro, D 2 Pro, their 4K/8K editions, Series One Pro, Series Two Pro | Battery only: these mice do not say what their settings are |
| Glorious Model O 2 Wireless, Model I 2 Wireless | No: they can not be asked for anything |

## Redragon and AULA

Added 2026-12-28. Sources, ids and what is missing: [Redragon](input-id-audit.md#redragon), [AULA](input-id-audit.md#aula). Not tried by us.

| Mouse | Can the maker's program go? |
| --- | --- |
| Redragon M933-ULT | On Windows and Linux for battery, DPI, rate to 8000 Hz, lift-off, debounce, sleep, straight lines, motion sync and ripple control. Two others changed these. Not for the number of stages, buttons and macros |
| AULA V9 and X9 series | Battery, and by the cable what the buttons do (nobody is known to have tried it) |
| AULA SC380 Pro; Redragon M612, M724, M808, M901, M908; and the others of both makers | Not listed yet |

## MCHOSE

Added 2026-12-26, for Linux, Windows and macOS. Sources, ids and what is closed: [input-id-audit.md](input-id-audit.md), "MCHOSE". By cable and by receiver it is the
same unless a note says otherwise.
Turning the sensor and the performance mode are there wherever motion sync is; others changed them on the A7 V2 Ultra+ only.

| Mouse | Battery | DPI, stages | Polling rate | Sleep | Debounce | Straight lines | Motion sync, ripple control | Lift-off | Buttons |
|---|---|---|---|---|---|---|---|---|---|
| L7 Pro | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| L7 Pro+ | yes | yes | yes | yes\* | yes | yes\* | yes, yes\* | yes | yes\* |
| L7 Ultra | yes | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* |
| L7 Ultra+ | yes | yes | yes | yes\* | yes\* | yes\* | yes\* | yes | yes\* |
| A7 V2 Ultra | yes | yes | yes | yes | yes | yes | yes | yes | yes\* |
| A7 V2 Ultra+ | yes | yes | yes | yes | yes | yes | yes | yes | yes |
| A7 V2 Pro | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | yes | yes\* |
| A7 V2 Pro+ | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | no [1] | yes\* |
| A7 Ultra | yes [2] | yes\* | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* |
| A7 Pro | yes | yes | yes\* | yes\* | yes\* | yes\* | yes\* | no [1] | yes\* |
| K7 Ultra | yes | yes | yes | yes | yes | yes\* | yes\* | yes | yes\* |
| A5 V3 | yes | yes | yes | yes | yes | yes\* | yes\* | no [1] | yes |
| L7, M7, A7 | yes | read [3] | yes\* | yes\* | yes\* | yes\* | yes\* | no [1] | yes\* |
| M7 Pro, M7 Ultra, AX5 V2, A5 V2 Ultra, A7X Ultra, A7 Ultra (RE) | yes | no | no | no | no | no | no | no | no |
| G3 V2, cable | yes | yes | yes | yes | yes | yes | no [7] | no [1] | no [4] |
| G3 V2, receiver | yes | no [5] | no [5] | no [5] | no [5] | no [5] | no [5] | no | no |
| A7e, A7e Pro, cable | yes | no | no | no | no | no | no | no | no |
| A7 V3 Pro, A7 V3 Pro+, K7 V2 Pro+, cable | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | no [4] |
| A7 V3, A7 V3 Ultra+, K7 V2 Ultra+, A5 V3 Pro, A5 V3 Ultra+, K5 Pro, K5 Ultra, R7 Ultra, V7, G3 V3, cable | yes | yes\* | yes\* | yes\* | yes\* | yes\* | yes\* | no [1] | no [4] |
| the same two rows, receiver | yes | read [6] | yes\* | yes\* | yes\* | yes\* | yes\* | no | no |
| A7 V3-X, A7 V3 Ultra, A7 V3 Magnetic, K7 V2 Pro, K7 V2 Ultra, K5 V2, V7 Pro | yes | no | no | no | no | no | no | no | no |
| A5 Pro (first) | yes | read [3] | yes | yes\* | yes\* | yes\* | no [7] | yes\* | no |
| A5 Pro Max (first) | yes | yes | yes | yes\* | yes\* | yes\* | no [7] | yes\* | no |
| AX5 Pro, AX5 Pro Max (first) | yes | read [3] | yes\* | yes\* | yes\* | yes\* | no [7] | yes\* | no |

1. The sources disagree on how the mouse counts its heights, or do not say it; some V3 mice have five, for which the app has no row.
2. One A7 Ultra gave no battery level through its receiver. It then shows none.
3. No source with a place in the maker's app says how high the mouse goes.
4. One command writes all buttons, the left and right one too.
5. The receiver keeps settings of its own, which did not reach the mouse.
6. The mouse does not say which model it is through its receiver. With the cable the DPI can be changed.
7. The two sources for the first A5 ask for them with different commands; of the G3 V2 the source says that only the Pro has them.

**On Linux** nearly all of them work:

- with the helper program that the `.deb` installs: every one by cable but the G3 V2 and the A7e, and those behind the receivers `3837:1009`, `100A`, `100B`, `100C`, `1014`, `1016`, `1018`, `2023:F013` and `F024`;
- without it: an L7, M7, A7, A7 V2, K7 Ultra or A5 V3 through the receivers `5253:1020`, `5253:1021` and `3837:1001`, a G3 V2, and a first A5 through its 4K receiver.

The A7e and A7e Pro and the V3 receivers `101C` and `101D` are not opened there. The app says so, and one report from "Check my device" is enough to change it. Windows has no such
limit, and macOS looks at each mouse before it opens it.

## What the makers' programs do beyond this

G HUB's list is from GH's inventory, which cites Logitech's own manual and support pages for each line
([ghub-features.md](https://github.com/Ahmedxsaad/g502-hub/blob/d839f9deb3f7a893cfd2a06dcdbfb4d19812b9d7/docs/ghub-features.md), its section in brackets). Those pages themselves were not opened. Synapse's is from FN's map of its pages
([FEATURES.md L230-L330](https://github.com/MatthewSaintBull/freenapse/blob/295771690dba4a7ab078297b9306d871a56f403c/FEATURES.md?plain=1#L230-L330)), made with a Viper V3 Pro. "Us" is after this branch.

| What | G HUB | Synapse | Us | Lives in | What stops us |
|---|---|---|---|---|---|
| DPI steps, polling rate, buttons, sleep, simple lights | yes (1, 2, 5) | yes | have it, by the tables above | the mouse | the notes above |
| DPI shift while a button is held | yes (1) | yes ("sensitivity clutch") | have it | the mouse | |
| Second layer of buttons | G-Shift, also across devices (3) | Hypershift | have it, in one mouse | the mouse; across devices the app | an app that runs and sees the held button |
| Several profiles in the mouse | up to 5 (6.2) | up to 5, by model | partly: choose one that is there | the mouse | switching one on or off writes the list of profiles, making or deleting one is on `NEVER_SENT` (Razer) |
| Copy, share and import of settings | yes; local backup since 2026.2 (6.1, 8.1) | cloud | partly: a copy is made before the first change and can be put back; no file to give away | the app | not built. A copy fits the same model only |
| Different DPI for left-right and forward-back | HERO 2 mice only (1) | yes | Razer: shown and set. Logitech format 7: shown only when they are equal | the mouse | Logitech: a page for two values per step |
| Lift-off distance, surface tuning | HERO 2 mice (8.4) | yes ("Smart tracking") | Logitech format 7: have it. Razer: waits for the owner | the mouse | note 11; surface tuning (2240): no source for these mice |
| Sensor rotation, dynamic sensitivity (acceleration) | – | yes | Viper V3 Pro and V4 Pro: have it (2026-12-28) | the mouse | not tried by us |
| Low power mode below a battery level | – | yes | missing | the mouse | `07/01` is on `NEVER_SENT`: the sources disagree on its values |
| Performance or endurance mode (8090) | some mice | – | missing | the mouse | FE read it; no two sources for these mice |
| Bunny hop filter of the wheel | Superlight 2, PRO 2 (8.4) | – | missing | the mouse | byte 37 of format 7: only R says what the values mean |
| Macros without repeat | yes, also in the mouse (4) | yes, also in the mouse on some | built 2026-12-25, not tried by us | the mouse | [stored-macros.md](research/stored-macros.md). Only new macros in free places; `06/0A` stays on `NEVER_SENT` |
| Macros that repeat, toggle, or have steps for press, hold and release; text; start a program | yes (4) | yes | missing | the app | below, "A program that runs" |
| Double click, turbo button | by a macro | yes | missing | the mouse (Razer `0B`, `0E`) | two sources (FN, RT). Left out: some games treat it as cheating |
| Profiles that switch by the program in front | yes (6.1) | yes | scenes, and since 2026-12-27 settings while a game runs, for what a mouse does not store; not tried by us | the app | [research/games.md](research/games.md) |
| Actions of other programs (OBS, Discord) | yes (2.1) | by modules | missing | the app | another program's interface for each |
| Lua scripts | yes (7) | – | missing | the app | out of scope |
| Lights by screen, sound or game; the same on every device; Windows Dynamic Lighting | yes (5) | Chroma | missing | the app | takes the lights over (8071 is on `NEVER_SENT`). One light for all devices that stays in them: later, in the app |
| Battery warning | yes | yes | have it (Batteries page) | the app | |
| Lights of the receiver or dongle | – | yes | missing | the receiver | nothing is sent to a receiver itself |
| Pairing a mouse with a receiver | yes | yes | missing | the receiver | `NEVER_SENT` |
| Firmware update | yes (8.3) | a program of its own | stays with the maker | the mouse | `NEVER_SENT` |

### A program that runs: what the parts in the app would need

Not built here; it concerns every brand.

| | Linux, X11 | Linux, Wayland | Windows | macOS |
|---|---|---|---|---|
| **Which program is in front** | `_NET_ACTIVE_WINDOW` | No common way. KDE: a KWin script; GNOME: a shell extension that the person installs; sway, Hyprland: the wlroots protocol or their own socket ([OL README](https://github.com/AprilNEA/OpenLogi/blob/de4fc41326a13a1a03ae641763286ae140bd7602/README.md?plain=1#L167), [its GNOME extension](https://github.com/AprilNEA/OpenLogi/blob/de4fc41326a13a1a03ae641763286ae140bd7602/crates/openlogi-hook/gnome-shell-extension/README.md), P's README L215) | `SetWinEventHook` with `EVENT_SYSTEM_FOREGROUND`, no polling (MV) | to be found out |
| **Sending keys for a macro** | `uinput`, with a rule for access | the same | `SendInput` (FN). Since 2022 G HUB's own macros fail in a program that runs with higher rights (GH 4.6) | to be found out; a permission is likely |
| **Seeing a mouse button that has no key** | HID++ 8110 (Logitech), or a key nobody has, F13 to F24, in the mouse (FN) | the same | the same; a keyboard hook takes the key away | the same |
| **Flatpak, Snap** | no `uinput` | no `uinput`, no window of others | – | – |

- **Switching by program without macros** needs only the first line. For a mouse with several profiles it is one command that is not a write to flash (Logitech `8100` f3, Razer `05/04`). Writing buttons at each switch
  is not an option: the memory wears out, and we allow 100 changes a day.
- **A person must see it**: which profile is on and why, and what happens when the app is not running.

## Sources

Read 2026-12-24. Facts only, no code. S, R, K, P, OL, G, C, O, M, OM, RT, FN, FR, BH, FD as in [input-id-audit.md](input-id-audit.md) and [remapping.md](research/input/remapping.md). New:

| Key | Project, commit | Licence | On a real mouse |
|---|---|---|---|
| OA | elberacasa/omalogi d722f076 | MIT or Apache-2.0 | G502 X, G502 Hero, G502 X Lightspeed: up to 1980 checks each, with every sector equal at the end |
| MO | Blue-Sky-Bandit/mousey 19c6dbe4 | MIT | G502 Hero |
| GH | Ahmedxsaad/g502-hub d839f9de | GPL-3.0 | G502 Hero; reports of others |
| OE | compact161/g502-onboard-editor a040e788 | MIT | G502 X Plus |
| HI | Husseinadq/hidra 1c19cab8 | MIT | G502 X Plus: buttons, DPI functions among them ([README L35](https://github.com/Husseinadq/hidra/blob/1c19cab8e15fbfc7f432ec7484ba3a2d6cbb1d22/README.md?plain=1#L35)) |
| KI | Kipry/Logitech-G502-driver cfd9df79 | none: facts only | G502 Lightspeed |
| FE | Ad1FPS/Featherweight 7c006c14 | MIT | G Pro X Superlight 2 |
| MV | ParkerFoundry/MotusVane 88be81cc | MIT | DeathAdder V3 Pro (00B7) |

OA, MO, GH and OE name R or S as where they had the layout from. What they saw on a mouse is their own; as the second source for a byte we count them only for that.
GitHub's issues of these projects could not be opened from here; what they say is quoted from the projects' own files.
