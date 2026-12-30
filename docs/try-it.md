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
6. A yes counts for every device of this model with this firmware on this computer, not only for the one that was tried. "Close it again" takes that back. A device that does
   not say its firmware has no trial, because a yes would outlive an update.
7. The report has the model, the firmware, the setting, and what was sent and answered. It is shown, saved or copied, never sent.

One trial runs at a time. Meanwhile nothing else is written to that device, also not by a second Device Center (`trials.lock`).

## The guard

`TRIED` in `crates/dc-protocol/src/input/trial.rs` is a list of its own, each entry with its source and why it is uncertain. `Frame::trial` takes a report only with a
`Permit` for exactly these bytes, which only the conversation of a trial makes from what the device has just said. Every command must also be on the family's list of sent
commands, or on the list of what is only tried (`ONLY_HERE` in `razer/trial/values.rs`, `SET_SIDES` for RongYuan), and on none of `NEVER_SENT`.

## What can be tried

| Setting | Models | What is not certain | Sources | What the person sees |
|---|---|---|---|---|
| Colour of the light, `07` | Keyboards with a chip of RongYuan by their cable, where `colours` is not known (`rongyuan/boards.rs`): 4211, 4212 and 2268, on which the sources disagree, and every other model with a known command set for which only the maker's app says it | whether 7 or 8 in the low half of byte 4 is one fixed colour | PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux 1f28144e (7 on the 4211) against dniminenn/sharkfin 5402ec28 (8), as `docs/input-id-audit.md` quotes them | all keys in one colour, blue; red if they are blue already |
| Brightness of the light at the sides, `08`, read with `88` | 32 keyboards with a chip of RongYuan of the newer set, by their cable, for which the maker's own list says `hasSideLight` (`SIDES` in `rongyuan/boards.rs`) | nobody is known to have seen the light follow | echtzeit-solutions/monsgeek-akko-linux b9bce32b, GKihlstadius/hallboard e44694eb and sharkfin 5402ec28, all from the maker's app; reading it was done on real ones | the light at the sides goes dark, or bright if it was dark. Its effect, colour and speed go back byte for byte with it |
| Last key wins (Snap Tap) and tap and hold, tables 7, 9 and 5 of `65` and layer 1 of `0A` | Magnetic keyboards with a chip of RongYuan of the newer set, by their cable, with firmware 3.00 to 5.FF, except the four that a source names (`KNOWN` in `rongyuan/keymap/jobs.rs`) | whether this model has it | [hallboard](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L371-L401) and [sharkfin](https://github.com/dniminenn/sharkfin/blob/fc754f0994d22b3e0f5fc6e1288776df11272146/docs/PROTOCOL.md?plain=1#L650-L779), both from the maker's app, which has one class for all; sharkfin also from the firmware of three other models | A and D: the a comes again when D is let go and A is still held. F: a tap types b, holding it f |
| Number for letting go of a key, table 1 of `65` | Magnetic keyboards with a chip of RongYuan of the newer set, by their cable, with firmware 3.00 to 5.FF (`can_try_let_go` in `rongyuan/keymap.rs`) | whether it counts from the top or from the bottom | [hallboard](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/i18n_sv.py#L102-L107): from the bottom. [PlayerintheBUG](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L81-L107): from the top, like the depth. [OpenFun60](https://github.com/inarisound/OpenFun60/blob/3f2e28f18772a079f3850502bc8c3b9a1d90ae24/docs/PROTOCOL.md?plain=1#L75), with a real one: not known | F gets 1.0 mm. Held all the way down and let up slowly, it goes on typing until it is nearly all the way up |
| Dead zone at the top of a key, table FB of `65` | The same, with firmware 4.00 to 5.FF (`can_try_top`) | whether this model has it | [hallboard](https://github.com/GKihlstadius/hallboard/blob/e44694eb80560a0da6162909e0b3095efeb3176f/hallboard/magnet.py#L50-L75) and [PlayerintheBUG](https://github.com/PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux/blob/e805f8650bc18b54164716d7738276bbf7fc5b6f/ui/PROTOCOLLO.md?plain=1#L90-L108), both from the maker's app: one byte a key, 0 to 1.00 mm, from firmware 4.00. [sharkfin](https://github.com/dniminenn/sharkfin/blob/717b5fc3ddbe73aa04d1ce75c3608d7462f05b56/docs/PROTOCOL.md?plain=1#L686) found it in the firmware of 3708 and not in that of two others | F gets a depth of 0.3 mm and a dead zone of 1.0 mm: it types nothing at a light touch, and only further down |
| Brightness of the logo, `0F:04`, light 4 | Basilisk V3 Pro 35K Phantom Green Edition, 00D6 and 00D7 | whether this edition has a logo light that these commands reach | SorcRR/macrazer 31ff7454 `RazerDevices.swift` L1080-L1097, tested by owners by cable: two passed (0.12.1 and 0.14.0); in the second report the logo got dark, but the red was not seen, though the mouse had acknowledged it. The one test by receiver (00D7) sent the red to another light. OpenRazer and RazerTux do not list the light | the logo gets dark, or bright if it was dark |
| Colour of the logo, `0F:02`, light 4 | the same | the same | the same | the logo in blue; red if it is blue already |
| Profile in use, `05:04` | Naga V2 Pro, 00A7 and 00A8 | whether the mouse takes another profile this way | Bmwascher/razer-naga-companion 7e7f69d8 `RazerProtocol.cs` L319-L325, on a real one: its light followed | the light of the profile changes, and the buttons can do something else. Only when the mouse has a second profile |
| Profile in use, `05:04` | 38 ids of Razer keyboards (`MODELS` in `razer/trial/values.rs`): every one that rztray's list gives several places for a profile, but those where it is open | whether this model takes it | Couiz/rztray 6518c4db `docs/protocol.md` L397-L412 with a real BlackWidow V3 Pro, and its generated list `catalog/gen/keyboards.rs` | another light, or keys that do something else. Only when the keyboard has a second profile |
| How the wheel turns, with fine steps, `02:30` | Basilisk V4 Pro, 00E2 and 00E3 | rztray alone has it for this mouse, "from data" (L486-L498) | the command works on a real Naga V3 Pro (uncoil) | the wheel feels different |
| Lamp of the receiver, `07:10` | receivers of the Viper Mini Signature Edition (009F) and the Viper V3 Pro (00C1) | openrazer d2ef6275 `razerchromacommon.c` L1642-L1668 and freenapse 29577169 `FEATURES.md` L275 have one lamp, rztray's list has three; nobody wrote that it changed | the same | the lamp shows something else |
| When the light gets darker on the battery, `07:0B` | 18 ids of wireless Razer keyboards | rztray alone (L271-L301), with a real BlackWidow V3 Pro | the same | nothing within half a minute, and the page says so |
| How two presses are told apart, `02:02` | Huntsman V2 and its Tenkeyless, 026C and 026B | openrazer alone (`razerchromacommon.c` L917-L978); what the numbers mean is not said. The form that is stored (`02:15`) is left alone | the same | typing works as before |
| What the dial does, `17:00` | BlackWidow V4 Pro 75%, 02B3 | uncoil 46055f5e `docs/PROTOCOL.md` L341-L371, from the log of the maker's app: it does not know whether the dial does it without that app | the same | the dial changes the track |

The last five are one kind of trial (`Trial::Value`, `razer/trial/values.rs`): each command holds that one value and nothing else, and the old value goes back byte for byte. Their commands are on a list of their own there, not on the list of what is
sent to every Razer device: they go out for a trial, and after a yes for that model with that firmware, never else.

**The keys of a trial of last key wins or tap and hold go back also after a yes**, because nobody wants A and D or F to stay so. The yes opens the setting (`trial::always_goes_back`). It has several reports: what belongs to it is stored and read back first, then the mode. A keyboard whose
tables are not in the known form (modes, 255 or the place of a key, times up to 1000 ms) is not written to, and neither are keys that do something else already. **"Stays on" is in no trial:** that the next press lets the key go again is known of the firmware of one model (sharkfin, the 2268).

**The trial of the number for letting go** can leave F repeating or pressed. So it changes F and no other key, in one report; it needs no key to answer, and `dcx` asks for the word yes, which has no F in it; the old number goes back by itself after 30
seconds, and first of all after a yes, too. It starts only when F types what is printed on it, has no rapid trigger and no second job, is pressed at 1.5 mm or deeper and has 1.5 mm or more for letting go: with other numbers nobody could notice a
difference. After a yes the number can be changed for one key at a time, never for several, and not for a key with rapid trigger, which does not use it. The page goes on saying that its meaning is not known for certain. `Frame::new` refuses
such a report: it always takes a permit. A copy notes which keys got another number from here, and only those get the old one back.

**The dead zone at the top** is asked for only in its trial, after a yes, and where one was set from here: a keyboard that does not have the table may not answer. Both old values, the depth and the dead zone, are on the disk before anything is sent, and "is back" is said
only when the keyboard names both. It starts only when every key has a value that a dead zone can be (at most 1.00 mm), the table does not look like one with two bytes a key, and F has at most 0.50 mm. No model is known on which trying it did harm. After a yes it can be changed for one key at a time.

**Not** on 1151 (known harm: each write makes its light darker) and 2299 (no light), and not through a receiver.

After a yes the colour can be chosen. Without a colour, the light gets the number that the keyboard itself used before the trial.

After a yes the brightness of the sides can be chosen; their effect and colour cannot, because the number for one colour differs from board to board.

The Razer mice say their firmware with `00:81`, which is asked only where something can be tried.

## Earbuds and headphones

The same steps, with the device's own session (`crates/dc-api/src/buds_trials.rs`). `TRIED` in `crates/dc-protocol/src/buds_trial.rs` is their list; a test fails without a pinned source. Each brand's table has
a second row for such a model, which has this one setting more. A session uses that row only while a trial runs or once the person said yes to it on this model with this firmware; on every link it starts
with the plain row. What is on a list of commands that are never sent stays there. The file is `buds-trials.json`. `dcx try <device>` does the same; while the app runs, it says to close the app first.

| Setting | Model | Source | What the person notices |
|---|---|---|---|
| The two weaker strengths of noise cancelling, `F00F` 02 and 03 | CMF Buds (B168) | YTArmen/cmf-buds-linux 1e4dc03, made with a real pair. The maker's list has one strength | noise cancelling on, and weaker |
| Noise control mode, `06 81` | Soundcore P31i, P40i | OpenSCQ30 b9d2bab. The rest of the block goes back byte for byte | noise cancelling on |
| Equalizer presets, `2B 49` | HUAWEI FreeBuds SE 2, FreeLace Pro 2 | OpenFreebuds eeac9cd, ticked as working by its author | music sounds different |
| Equalizer presets, `C4` | Edifier W200BT Plus | mEDIFIER 10056b5, `basedevice.cpp` | the same |

**Never louder than before:** a trial of noise control starts only while noise cancelling is off, and turns it on; an equalizer trial takes one of the device's own presets, none that
boosts bass or treble, and asks to turn the volume down first, because the presets can sound louder at the same volume.

In the app it is a row on the page of the device, "Not certain on this model", with a page of its own (`crates/dc-app/src/buds_trials.rs`; the pages are drawn by the code of the mice and keyboards). Leaving that
page is a no, and a trial that was cut off stays on Home until the old value is back. After a yes the values are on the page of the device in "Opened by you", and `dcx try <device> set <value>` changes them.

**Left out, although one source has it:**

| Setting | Why |
|---|---|
| Equalizer of the HUAWEI FreeClip | OpenFreebuds uses the numbers of its FreeBuds Pro 3 for it, which a recording showed to be wrong there: what is read would be guessed |
| Sidetone of the HyperX Cloud Alpha Wireless | The change has two sources, but they do not agree on what reads it: `05` is the sidetone for HyperHeadset and the muted microphone for Ungenuity, which had a real one. Its level has a scale that its own author marks as uncertain |
| Sound modes and equalizers of the Edifier FitBuds Turbo and FitClip Ultra; everything on the Soundcore Liberty 2 Pro | They do not say their firmware, so a yes could not end with an update |
| Equalizer off on the JBL Live 770NC and Tune Flex 2 | Can be louder than the preset before it |
| HearThrough of the Jabra Evolve2 55 | Lets sound in, so louder than before |
| Noise cancelling level of the HONOR CHOICE Earbuds X5 Pro and X5s Pro | The sources disagree on the words of the four numbers. Only comparing strengths, with noise cancelling on already, would tell, and one of them would let more noise in. One change from off does not tell the two lists apart |
| Equalizer of the Edifier W830NB | Only one value is on record |
| Voice assistant as a gesture on realme earbuds (03 or 04) | On a computer the person cannot tell which one works |
| Galaxy settings on which the sources disagree; every Soundcore equalizer that carries hearing data | Closed by the coordinator for the owner, 2026-12-26 |
| The other settings and models of Soundcore that rest on OpenSCQ30 alone | Not built yet: the same way would fit those whose firmware can be read |

# Send

Some SteelSeries mice never say how they are set, so nobody can check what is sent. Approved by the owner on 2026-12-26 with the same words. The page has choices and
a Send button, and shows no state. What was sent last is a note with its time, in memory only: it goes when the mouse is unplugged or Device Center closes.
`dcx input send` says the same. `Purpose::Unread` marks these commands in the guard; only `Frame::unread` lets them through.

| Setting | Receiver | Cable | Models | Values |
|---|---|---|---|---|
| Polling rate | `6B` | `2B` | Aerox 3 Wireless (1838, 183A, 187A), Aerox 5 Wireless (1852, 1854, 185C, 185E, 1860, 1862), Prime Wireless (1840, 1842) | 125, 250, 500, 1000 |
| DPI | `6D` | `2D` | the same | one step, which takes the place of all stored ones |
| Polling rate | | `2B`; `04` | Aerox 3 (1836), Aerox 5 (1850); Rival 3 (1824, 184C) | 125, 250, 500, 1000 |
| DPI | | `2D`; `0B` | the same, and Rival 5 (183C, 183E), which tells its polling rate | one step, as above |
| Sleep | `69` | `29` | the wireless ones | minutes, or never |
| Lights get dark | `63` | `23` | the same | seconds, or never. The same report holds the brightness and the smart mode, so it also sets full brightness and turns that mode off; the page says so |

Each product has two places of its own in `steelseries/unread.rs` (`MODELS`), and a test fails without: a recording of the maker's app with a real Aerox 3 Wireless (gort818), OpenMouse with a real one by cable, rivalcfg 189ff05f, and
steelmc 7f97b20b, which says that it checked every command against the firmware of the model but not where. None of them is official. steelmc uses the names of rivalcfg for models and fields, so only its check counts as a second word.
For the Aerox 5 Wireless and Prime Wireless nobody is on record by name who saw each command work. **Not** the Dragon Lore by its
receiver (1878): its firmware was not read. Not the colours of the zones, which are lost whenever the mouse sleeps, and not the buttons, among which are left and right click.

**Not sent to the Apex Pro TKL (2023) and Gen 3:** depth and rapid trigger of their magnetic keys (`38 61`, `38 62`). The maker's app sends them for all 68 keys at once, Fn among them, and one source calls that number fixed (Kaan88/mdapex `2d194462` `PROTOCOL.md` L62). No source shows
that the keyboard takes a report without Fn, and Device Center never writes to Fn. A capture of a shorter report that works, or a word of the owner, opens it.

## Headsets

The Arctis headsets that never say what they are set to, or do not say all of it (`crates/dc-protocol/src/headsets/unread.rs`, with the sources of each command). `dcx headset send` says the same. Nothing is sent while the
dongle says that the headset is off.

| Models | Hear your own voice | Turn off when not used | Keep |
|---|---|---|---|
| Arctis Nova 7 and 7X, first firmware (2202, 2206, 223A, 227A) | `39`, 0 to 3 | `A3`, minutes | closed: the sources differ on the report (`06 09` and `00 09`) |
| Arctis Nova 7P (220A) | it has none | `A3` | closed, the same |
| Arctis 7+ and 7X+ (220E, 2236, 2216) | `39` | `A3` | `09` |
| Arctis 7P+ (2212) | it has none | `A3` | `09` |
| Arctis 1 Wireless (12B3, 12B6, 12D0, 12D2) | `35`: off, 6, 12, 18 | `53` | `09` |
| Arctis 7 (1260, 12AD) | the same | `51` | `09` |
| Arctis Nova 4 and 4X (12F2, 12F6) | `39` | `A3` | `09` |
| Arctis Nova Elite, Nova Pro Omni (2244, 2270, 2290) | `38`: off, 3, 6, 10 | can be read | `09` |
| Arctis GameBuds, GameBuds X (230A, 2317) | `39`: 0, 3, 6, 10 | can be read | `09` |

All rest on HeadsetControl 580e62d, whose settings were added by owners of the headsets, and on Linux-Arctis-Manager 1ccd4e4. For the Arctis 1 and 7 the two
have another scale for the level (18 and 100): only levels up to 18 are sent. The four later ones rest on SteelSeries' own descriptions, as Linux-Arctis-Manager retells them.

Since 2026-12-28 these are sent, too: the microphone level (`37`; not 0, which is silence) and the light of the muted microphone (`AE`) on the Nova 7, 7X, 7P and Nova 4; Bluetooth when switched on (`B2`) and what the game does
during a call (`B3`) on the Nova 7, 7X and 7P; the microphone level and the line-out (`43`) on the Nova Elite and Omni; the sidetone of the ear cup microphone (`39`) on the Nova Elite; the noise filter (`3C`) on the Omni; the microphone level on the GameBuds. What a headset does say stays on the page above.
An Arctis Pro Wireless is no longer here: its settings can be read (`12`). The volume limiter is not offered.

Since 2026-12-29 the ten bands of the equalizer (`33`, one byte for each band: 24 and two for each decibel) on the Arctis 7+, 7P+, 7X+ and on the Nova 4 and 4X, from -12 to 12 dB, as the sources have it. One button sends all ten; nothing goes out while a slider
moves, and nothing again by itself when the dongle comes back. For the 7+ family: HeadsetControl 580e62d, whose settings were added by owners, and Linux-Arctis-Manager 1ccd4e4. For the Nova 4: two projects that name SteelSeries' own description, `base_arctis_nova_4_tx`.
**Closed:** the first Nova 7, 7X and 7P, because HeadsetControl has one step for each decibel there and Linux-Arctis-Manager and Arctis-Sound-Manager cf5ece8 two; the HyperX Cloud III S, because only one of its two sources puts `01` into the last band to apply

### Tried by a person: the Bluetooth equalizer of the Arctis Nova 5 and 5X (1038:2232, 2253, 2264)

Approved 2026-12-29 by the coordinator, under the owner's delegation. The Nova 5 has a second equalizer for sound over Bluetooth. What it has is read with `22`; the
change `34` and ten bands has one source: Linux-Arctis-Manager 1ccd4e4, `base_arctis_nova_5.yaml` L162-L169. Arctis-Sound-Manager cf5ece8, `nova_5.yaml` L162-L167, names it
too, but its file began as a copy of that one. Linux-Arctis-Manager sends a name (`A5`) first, Arctis-Sound-Manager does not; we send none. Nobody is known to have
seen it work.

- **What is sent:** the lowest three bands go down by 6 dB, never below -10 dB, and nothing else changes. When none of the three can go down, nothing is sent.
- **Order:** the headset is asked for its firmware (`10`: Arctis-Sound-Manager 86ab0ef, measured on a real 2232) and for all ten bands. They are on the disk
  (`headset-trials.json`) before the change goes out. It is read back. Without a yes within 30 seconds, when the page is left and when Device Center closes, the old bands go back
  byte for byte, and count as back only when the headset says so. If the headset is off then, Home and its page offer it later.
- **A yes** counts for this model with this firmware of the headset and of the dongle. The bands can then be set on the page and with `dcx headset set`, from -10 to
  +10 dB: the number of a gain goes from 0 to 40 (Arctis-Sound-Manager `nova_5.yaml` L135-L140). "Close it again" ends that. No scene has these bands.
- **How often it is asked:** the firmware only for a trial, and once each time the headset is switched on where something was opened on this model.
- `dcx headset try <headset>`, and with `start`, `put-back`, `leave` or `close`.

**Left out:** the Astro A50 X, because no known question tells its firmware, and a yes counts for one firmware only; the own bands of the Razer Barracuda X
Chroma, because nobody names the range that Razer's app offers for them.
the curve, and whether they are separate is not settled (coordinator, 2026-12-29).

# Keep in the mouse

What a SteelSeries mouse is told can be lost when it is switched off. "Keep in the mouse" sends the maker's save command once: `51 00` by receiver, `11 00` by cable, `09` on the Rival 3
Wireless (1830). It is offered only after a change in this session that the mouse confirmed or that the person sent, and it asks first: the mouse keeps everything it has now, also what another program set.
Since 2026-12-28 also the older mice with a cable: `11 00` on the Aerox 3, Aerox 5 and Rival 5, `09 00` on the Rival 3.
The mouse does not say whether it kept it, and the app says so. Each product has two places of its own (`KEEPS`). Not for the Rival 3 Wireless Gen 2 (1872; known harm in the same part of its memory), and not
for the Aerox 3 Wireless Gen 2 behind its receiver (1890): steelmc has `11 00` there; OpenMouse, from SteelSeries' files, and the rivalcfg in dms-aerox3-battery-widget 49cfdc4b have `51 00`. By its cable (1892) all have `11 00`.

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

# Keys that a Logitech keyboard keeps

Feature `1C00` (`crates/dc-protocol/src/input/logitech/extras.rs`): the Craft, K600 TV, K780, K850 and every other keyboard that says it has it. One key at a time gets another key, a media key or nothing, and is read back; its own
function comes back with function 5 for that key alone. The value from before the first change is in `extras.json`. Official source: Logitech's paper, with Solaar beside it, which read a real Craft with three changed keys.

Not offered: the buttons of a mouse with the same feature (its left click is among them); left and right click, Fn and the three keys for the computers on a keyboard; a key that another program gave a wheel, a mouse button or a function
of the keyboard, because that could not be put back. Never sent: function 6, which resets all keys.

# Another computer

Mice and keyboards that say with `1815` that another computer was connected at a place can be sent there (`1814`, function 1), after a dialog, or with `--yes` in `dcx input leave`. A free place has no button. The device does not answer:
it is gone, and Device Center shows it as off. No scene and no action can do this (`InputDevices::send_to_computer`). Names of computers are not read. `1815` says "paired" also for a phone or a tablet.

# What stayed closed of the nine settings

| Setting | Why |
|---|---|
| RongYuan colour of each key (`0C`, read with `8C`) | The sources do not agree whether the old colours can be read: two say that it works, one got old data, one only an echo (`docs/research/input/rongyuan-settings.md`). Then nothing certain could be saved or put back, and a trial proves nothing where reading is disputed. Each change also writes the memory of the keyboard seven times |
| Newer lights of Logitech G devices (`8071`) | They show only while the device's own profiles are switched off (`8100` or `8101`), which is known to do harm, and the device then never dims or sleeps (mevdschee/logirgb 210216ec, `research/8071-rgb-effects.md` L526-L545, on a G515 TKL). A G915 and G915 TKL can keep their profiles, but nobody is on record who tried the lights there that way. The effect cannot be read back |
| Knobs and layout options of a keyboard with VIA alone | See above |
| Depth, rapid trigger and feel of the clicks of a Logitech PRO X 2 Superstrike (`1B0C`); rapid trigger and last key wins of the Logitech PRO X TKL RAPID and G515 RAPID (`1B08`) | A yes counts for one model and one firmware, and only feature `0003` tells both. It is on the list of what is never asked, because it also has the serial number |
| Game mode of Razer keyboards (`03:00`, light 8) | On the one keyboard it was seen on (BlackWidow V3 Pro) it is only a lamp: the maker's app locks the keys (rztray `cap/gamemode.rs`). A lamp that says "game mode" while nothing is locked would be wrong |
