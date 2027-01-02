# Logitech: buttons and gestures while the app runs (feature 1B04)

Written 2026-12-24. **Built on 2027-01-01** as [input-id-audit.md](../../input-id-audit.md#buttons-that-report-to-the-app-1b04) says; the text below is the plan it came from. Then: **nothing of this is built or sent:** 1B04 is on `NEVER_SENT`. This is what it would need. Facts only; no code was taken.

Sources: **S** pwr-Solaar/Solaar e7304c4c `lib/logitech_receiver/hidpp20.py`; **logiops** PixlOne/logiops d3a6685e
`src/logid/backend/hidpp20/features/ReprogControls.{h,cpp}`; **OL** AprilNEA/OpenLogi 7e4aa67d `crates/openlogi-hidpp/src/feature/reprog_controls.rs`,
`crates/openlogi-device/src/session/gesture/arm.rs`; **CS** MikalaiBarysevich/CleverSwitch `docs/architecture/macos-ble.md` (main branch, read 2026-12-24).

## Why it is needed

Office mice keep no profiles. What Options+ does with their buttons, it does itself: the mouse tells the program that a button was pressed, and the program plays the action.

## The commands

| Function | What | Sources |
|---|---|---|
| f0 | how many controls | logiops `ReprogControls.h` L31-L36 |
| f1 `index` | one control: its number (CID), its task, what it allows, its group | S L91-L113, logiops `ControlInfoFlags` |
| f2 `cid` | how it is reported now: flags, and what it stands for | S L529-L558 |
| f3 `cid, flags, cid` | set that | S L560-L608, logiops `ReprogControls.cpp` L176-L186 |
| event 0 | the diverted controls that are held now, up to four numbers; none when all are let go | logiops `divertedButtonEvent` |
| event 1 | movement while a control is held | logiops `divertedRawXYEvent` |

Flags of f3, each with a bit beside it that says "this one is meant" (S, logiops agree):

| Bits | Meaning |
|---|---|
| 0x01, 0x02 | diverted, until the device is switched off |
| 0x04, 0x08 | diverted **for good**: kept in the device |
| 0x10, 0x20 | movement goes to the program while the control is held: gestures |

A control is offered only if f1 says that it can be diverted for a time (0x20), and a gesture only if it has raw movement (0x100). The left and right button do not have the first
on an MX Master 3S (S `docs/devices/MX Master 3S B034.txt`), and would not be offered anyway.

## How the button gets its own work back

| What happens | What the mouse does | What we would do |
|---|---|---|
| The person takes the action away, or closes the app | nothing by itself | f3 with "not diverted" for each control we took, read back with f2, before the link is closed |
| The app crashes or is killed | **the button stays diverted and does nothing**: nobody plays its action. OL found such leftovers (`arm.rs` L515-L523) | see below |
| The mouse is switched off, or changes the computer and comes back | the diversion for a time is gone (OL `rearm`, L206) | take it over again when it reconnects |
| Another program takes the same button | the last one gets it (CS: "only on the channel whose request landed last") | f2 before and now and then; tell the person, do not fight |

For a crash, all of these together:

1. **Only ever the first pair of bits.** Never 0x04: with it, not even switching the mouse off would help. The guard must refuse it byte for byte.
2. **A note on disk before the first f3:** which device (keyed id), which controls, and how each was before. It is deleted after the read-back at the end.
3. **At the next start** a note that is still there means a crash: ask f2 for these controls and give them back, before anything else is done with them.
4. **A small helper process** that holds the pipe of the app: when the app dies, the pipe closes, and the helper gives the buttons back at once. Without it a crash leaves a dead button until the next
   start. This is new for this project, and the part to decide on first.
5. **The page says it:** "If a button does nothing, switch the mouse off and on." That always works, because of 1.

Taking "how it was before" from f2 is not enough: after a crash that is "diverted". What is given back is always "not diverted" (OL `arm.rs` L517-L523 names this mistake).

## What else it needs

- **A connection that stays open** while the app runs. Today a device is open only while it is asked. By Bluetooth on Linux an open `AcquireNotify` keeps other programs from the
  characteristic, so it must be `StartNotify` or a rule of our own for that; not decided.
- **What is typed stays unread.** The events name controls, not letters. On a keyboard only the special keys are controls. Only the controls the person gave an action may be diverted. At a Unifying receiver
  under Linux it stays impossible (`docs/input-id-audit.md`, "Linux: the kernel's part").
- **Playing the action:** uinput or a portal on Linux, `SendInput` on Windows, the Accessibility permission on macOS (piece C of the vendor comparison).
- **Per program:** knowing the program in front (piece B there).
- **Movement during a gesture** is read, only while the button is held. `docs/devices.md` says today that what is moved is not read: the sentence must change first, and the owner decides.
- **Off `NEVER_SENT`:** f0 to f3 need a review of their own, with f3 limited to the bits 0x03 and 0x30, a remapping of 0, and no control of the left or right button (0x0050, 0x0051).

## Not verified

Nothing was tried on a device. Whether every model forgets the diversion when it is switched off is said by OL and S ("temporarily"), and not seen by us. How long a mouse waits before it sleeps when
a button is diverted is not known.
