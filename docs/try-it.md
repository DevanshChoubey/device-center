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

**Not** on 1151 (known harm: each write makes its light darker) and 2299 (no light), and not through a receiver.

After a yes the colour can be chosen. Without a colour, the light gets the number that the keyboard itself used before the trial.
