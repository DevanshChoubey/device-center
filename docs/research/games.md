# Settings while a game runs

What was found for "Add a game", 2026-12-27. Facts only. None of the devices named here was tried by us with these writes.

## Knowing that a game runs

| System | Way | Source |
|---|---|---|
| Linux, also GNOME on Wayland | every 5 seconds: the numbered folders of `/proc` that belong to the person, and the name in `comm` (15 bytes at most) | proc(5): `/proc/pid/comm`, `TASK_COMM_LEN` |
| Linux, a game of Steam | the process called `reaper`, which lives as long as the game. Its command line begins `reaper SteamLaunch AppId=<number> --`; only the number is taken | Valve's own ValveSoftware/gamescope 7b1e43e0, `src/Utils/Process.cpp` L735-L765; lutris/lutris 45899dc9, `lutris/runners/steam.py` L62-L76 |
| Windows | the system's list of programs (`CreateToolhelp32Snapshot`), by file name; a game of Steam by its folder in the library | Microsoft's documentation |
| macOS | the list of `NSWorkspace`; a game of Steam by its folder in the library | Apple's documentation |

- **GameMode** (FeralInteractive/gamemode a74b8106, `daemon/gamemode-dbus.c`) signals `GameRegistered` with a process number. It is left out: only games started with `gamemoderun` are seen, and the number must be looked up in
  `/proc` all the same.
- **Cost:** a trial program needed 1.6 ms of processor time for one look at 482 processes of the person; every 5 seconds that is 0.03 % of one core. The built code (`cargo run --release -p dc-desktop --example running -- 50 supertuxkart 620`) needed 20 ms in 50 seconds with 489
  processes: 2 ms for a look, 0.04 % of one core.
- **Never read:** a process's environment, the command line of any other process, the title of a window.
- **Not possible in the Flatpak:** a sandbox has a `/proc` of its own.
- **Two games:** the one that was started last counts; when it ends, the other one's settings go on again. **A game that is not in front** keeps its settings until it ends. Meanwhile scenes do not switch by the program in front.
- **A short gap** (a game that starts itself again) is no end: it must be missing in two looks.

## Which writes a device does not store

"Open" is what a game may change. Everything else stays by hand only.

| Device | Write | Why it is not stored | |
|---|---|---|---|
| Razer Basilisk V3 (0099) | DPI, light, brightness with profile 0 (`04:05`, `0F:02`, `0F:04`) | geezmolycos/razerqdhid 4363a883, `docs/cmd_basic-en.md` L94: at once, lost without power, not saved. tactical-snacks/razbaswin 5dd29a1c, `docs/PROTOCOL.md` L21-L52: a real one; profile 1 stayed as it was | open |
| Razer Basilisk V3 Pro (00AB; 00AA is its cable) | light, brightness; DPI | bhattyash32/razer-basilisk-v3-pro, `probe/PHASE3.md` L392-L399: a real one; profile 1 stayed as it was. OpenSnek 9fc182bc, `USB_PROTOCOL.md` L1088. DPI: OpenRazer d2ef6275 `razermouse_driver.c` L2597-L2600 (`NOSTORE`), uncoil 18c6b69f `docs/PROTOCOL.md` L100 | open |
| Razer Basilisk V3 35K (00CB) | DPI | OpenSnek, `USB_PROTOCOL.md` L354-L359: a real one, "only the live state". Of its lights only the reading was seen: closed | open for the DPI |
| Razer Basilisk V3 Pro 35K (00CC; 00CD) | DPI, light, brightness | cemozkeser/rz3 0d5ef35c, `docs/PROTOCOL.md` L354, L463: a real one, "no profile record is written"; OpenRazer | open |
| The DPI stages of those Razer mice | `04:06` | not built: the DPI now is enough for a game | closed |
| Every other Razer mouse | the same | the names in OpenRazer say so, but nobody looked whether the stored value stayed | closed |
| Every Razer device | polling rate (`00:05`, `00:40`) | the command has no byte for it; rz3 L383: it goes to the profile in use | closed: stored |
| Logitech, stored profiles | DPI, when it is one of the steps in the mouse (`8100` function 12); the profile in use (function 3) | chooses what is stored already, as the mouse's own button does; libratbag f77322f9 `hidpp20.c` L1803-L1804, L2143 and the sources of `LEVEL_SET` in the guard | open |
| Logitech, stored profiles | any other DPI, polling rate | written to the profile | closed: stored |
| Logitech, lights by `8070` from version 2 | effect, last byte 0 | Logitech's paper `x8070_colorledeffect_v7.pdf`, function 3: "0 = volatile (RAM)" | open |
| Logitech, brightness by `8040` | only when the device says itself that it does not keep it ("transient" in its answer) | Logitech's paper `x8040_brightnesscontrol_v1.pdf`, function 0 | open |
| Logitech without stored profiles | DPI, polling rate | the papers do not say | closed |
| Keyboards with VIA | light, without the command that keeps it (`09`) | the published firmware: qmk/qmk_firmware 6edd6171 `quantum/via.c` L551, L634-L651, L722-L739, L805-L818 (nothing is stored), L567, L657, L745, L824 (`09` stores). Up to version 10: 0.18.17 `quantum/via.c` L332-L340, L457-L615 | open |
| SteelSeries | polling rate of the Rival 3 Gen 2 and the Aerox 9 Wireless; brightness of the Apex 3 TKL | `docs/input-id-audit.md`: real ones had the old value back | open |
| SteelSeries, the others | | one source, or the sources disagree | closed |
| Corsair Nightsword RGB | stages | OpenMouse mouse-protocol da38edb5, `captures/corsair-nightsword/PROTOCOL.md` L46: a real one had the stored ones back after it was unplugged | open |
| Corsair Ironclaw RGB | stages | nobody says it | closed |
| ATK A9 Ultimate | | one ordinary source | closed |
| Astro A50 of 2016 and 2019 | sidetone, noise gate, levels | the base gives the live and the saved value apart; `61` alone saves. `docs/headset-id-audit.md`, HA and OA (official) | open for sidetone and preset, what a scene can hold |
| Noise control of headphones | | not known, but people change it all day; the rules of the scenes (once in 30 seconds) | open, as before |
| RongYuan, ATK, VXE, MCHOSE, Corsair Bragi, Vial, other headsets | | stored, or nobody says | closed |

**After each such write** the app asks for both: what the device does now, and what it has stored. When the stored value moved, the change is taken back, the setting is by hand only while the app runs, and the game is switched off. That is possible on the Razer
mice alone: Logitech, VIA, SteelSeries, Corsair and Astro devices do not say both, so there the form of the bytes is what counts.

**Where it is in the code:** `dc-protocol/src/input/unstored.rs` has the list with its sources. A change of a game goes through `unstored::change`, and a frame in a form that a device stores ends it before it goes out
(`Frame::keeps_nothing`). A cable (00AA, 00CC) and a receiver (00AB, 00CD) reach the same mouse, whose memory it is; what was seen by one way counts for the other, and every source has the same command for both.

**Not built, for the owner to decide: a mode for the whole device.** Logitech `8100` function 1, value 2, and Razer `00:04`, value 3, give the device to a program. Then any DPI, polling rate and light could follow a game. But a G403
refused its own profiles afterwards, a PRO X 2 lost what its buttons do, a device never dims or sleeps, and a Razer keyboard loses its media keys until the mode is given back (`docs/input-id-audit.md`, `docs/try-it.md`; uncoil
`docs/PROTOCOL.md`, "Quirks"). After a crash of the app it would stay so.

## A device that slept or was off during the game

It has the value from before again. When it was seen to be away, is back during the same game and answers with exactly that value, it gets the game's value once more: at most once for each return, and at most 6 times in an hour for a
device (`AGAIN_AN_HOUR` in `dc-api/src/scenes/play.rs`). Not when the person changed it here, and not when the last reading before it went away had another value than the game's; the devices are read every 2 minutes while a game is on. A
change with a button of the device in the last 2 minutes before it sleeps cannot be told from a device that forgot, and the page says so.

## Found on the way

`Offer::kept` is `false` for the light of VIA keyboards up to version 10, because nobody showed that a kept change is there after unplugging. The change itself ends with `09`, which writes the memory. A scene that switches by the program
in front took "not kept" for "not stored" and sent that `09` at each switch. Fixed apart, with a test first (`a_switch_by_program_never_has_an_older_keyboard_keep_its_light`). The same mix was at the scroll direction of Logitech mice.
