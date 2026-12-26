# Try it

A setting that only one ordinary source describes, or on whose value the sources disagree, can be tried by a person on their own device. Approved by
the owner on 2026-12-26 ("Build all three"). The rule is in H2 of `docs/engineering-rules.md`; the pages are in `design/mock/try-it.js`. **Nothing here was
tried on a device by us.**

## What happens

1. The page says what is not certain and what will happen. Nothing is sent yet.
2. The device is asked which model and firmware it is, which profile it uses and what the setting is now. That is written to `trials.json` in Device
   Center's data folder, and is on the disk before anything is sent. Without a readable old value nothing is sent.
3. One report is sent, and the device is asked again. If it does not have the new value, the old one goes back at once.
4. The person has 30 seconds to say that it worked. A no, no answer, leaving the page or closing the app puts the old value back. No key alone keeps a
   value: the device can be the keyboard.
5. "Is back" is said only when the device names the old value again. Until then the file keeps it. After a crash the app shows it on Home and on the page of the
   device; `dcx input try <device> put-back` does the same. It goes back only to the same model, firmware and profile.
6. A yes opens the setting for this model with this firmware, on this computer. "Close it again" takes that back.
7. The report has the model, the firmware, the setting, and what was sent and answered. It is shown, saved or copied, never sent.

One trial runs at a time. Meanwhile nothing else is written to that device, also not by a second Device Center (`trials.lock`).

## The guard

`TRIED` in `crates/dc-protocol/src/input/trial.rs` is a list of its own, each entry with its source and why it is uncertain. `Frame::trial` takes a report only with a
`Permit` for exactly these bytes, which only the conversation of a trial makes from what the device has just said. Every command must also be on the family's list of sent
commands and on none of `NEVER_SENT`.

## What can be tried

| Setting | Models | What is not certain | Sources | What the person sees |
|---|---|---|---|---|
| Colour of the light, `07` | Keyboards with a chip of RongYuan by their cable, where `colours` is not known (`rongyuan/boards.rs`): 4211, 4212 and 2268, on which the sources disagree, and every other model with a known command set for which only the maker's app says it | whether 7 or 8 in the low half of byte 4 is one fixed colour | PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux 1f28144e (7 on the 4211) against dniminenn/sharkfin 5402ec28 (8), as `docs/input-id-audit.md` quotes them | all keys in one colour, blue; red if they are blue already |
| Brightness of the logo, `0F:04`, light 4 | Basilisk V3 Pro 35K Phantom Green Edition, 00D6 and 00D7 | whether this edition has a logo light that these commands reach | SorcRR/macrazer 31ff7454 `RazerDevices.swift` L1080-L1097, tested by owners; OpenRazer and RazerTux do not list the light | the logo gets dark, or bright if it was dark |
| Colour of the logo, `0F:02`, light 4 | the same | the same | the same | the logo in blue; red if it is blue already |
| Profile in use, `05:04` | Naga V2 Pro, 00A7 and 00A8 | whether the mouse takes another profile this way | Bmwascher/razer-naga-companion 7e7f69d8 `RazerProtocol.cs` L319-L325, on a real one: its light followed | the light of the profile changes, and the buttons can do something else. Only when the mouse has a second profile |

**Not** on 1151 (known harm: each write makes its light darker) and 2299 (no light), and not through a receiver.

After a yes the colour can be chosen. Without a colour, the light gets the number that the keyboard itself used before the trial.

The Razer mice say their firmware with `00:81`, which is asked only where something can be tried.

# Send

Some SteelSeries mice never say how they are set, so nobody can check what is sent. Approved by the owner on 2026-12-26 with the same words. The page has choices and
a Send button, and shows no state. What was sent last is a note with its time, in memory only: it goes when the mouse is unplugged or Device Center closes.
`dcx input send` says the same. `Purpose::Unread` marks these commands in the guard; only `Frame::unread` lets them through.

| Setting | Receiver | Cable | Models | Values |
|---|---|---|---|---|
| Polling rate | `6B` | `2B` | Aerox 3 Wireless (1838, 183A, 187A), Aerox 5 Wireless (1852, 1854, 185C, 185E, 1860, 1862), Prime Wireless (1840, 1842) | 125, 250, 500, 1000 |
| DPI | `6D` | `2D` | the same | one step, which takes the place of all stored ones |
| Sleep | `69` | `29` | the same | minutes, or never |
| Lights get dark | `63` | `23` | the same | seconds, or never. The same report holds the brightness and the smart mode, so it also sets full brightness and turns that mode off; the page says so |

The source is steelmc 7f97b20b, `devices/families/mice.json`: read from the firmware, with the version of the firmware that was read (`sources.rs`). **Not** the Dragon Lore by its
receiver (1878): its firmware was not read. Not the colours of the zones, which are lost whenever the mouse sleeps, and not the buttons, among which are left and right click.

# Keep in the mouse

What a SteelSeries mouse is told can be lost when it is switched off. "Keep in the mouse" sends the maker's save command once: `51 00` by receiver, `11 00` by cable, `09` on the Rival 3
Wireless (1830). It is offered only after a change in this session that the mouse confirmed or that the person sent, and it asks first: the mouse keeps everything it has now, also what another program set.
The mouse does not say whether it kept it, and the app says so. Not for the Rival 3 Wireless Gen 2 (1872; known harm in the same part of its memory).

# Knobs, layout options and tapping times of a Vial keyboard

`crates/dc-protocol/src/input/via/extras.rs` has the messages. Only for a keyboard that says it runs Vial and whose own definition was read whole. Before the first change of a setting the value it had is
written to `extras.json` and is on the disk before anything is sent. The keyboard is asked again after each change, and "Put back" (`dcx input more <device> <name> original`) returns to that first value.

| What | Read, change | Sources |
|---|---|---|
| Knobs | `FE 03`, `FE 04` | vial-gui aef8222a (the maker's own program); vitaly e851da22, with real keyboards |
| Layout options | `02 02`, `03 02` | the same |
| 14 times and rules for tapping and holding | `FE 09` and `FE 0A`, `FE 0B` | the same |

The offered times are narrower than what the keyboard takes: with 0 ms every tap would count as held, and nobody could type any more. **Stays closed:** setting 21 (it can switch keys off), setting 3, the
reset of all settings (`FE 0C`), unlocking (`FE 05` to `FE 08`), combos and tap dances (`FE 0D`). **Knobs of other VIA keyboards** (`14`, `15`): nobody was seen to use the commands on a real keyboard.
**Their layout options:** the keyboard does not say what the options are called, so the page could not say what is chosen.
