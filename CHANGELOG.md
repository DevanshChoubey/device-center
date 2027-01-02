# Changelog

All notable changes are listed here, newest first. What has been checked on real hardware is
listed in `docs/devices.md`; entries marked "not checked on a real device" are untested.

## Unreleased

### Fixed

- A paired device that is known by its name until it is read, such as a soundcore R50i VI, was missing from the sidebar, Home and the Batteries page when it was not connected as Device Center started. It is listed under "Not connected" with its own name, and nothing of a model is shown until it connects. Not checked on a real device.
- Linux: Add a device and `dcx scan` missed devices that the system's own Bluetooth list showed. Devices heard over Bluetooth Low Energy are now listed, devices without a name are counted in one line, and everything already paired with the computer has its own group with its state, also devices Device Center has no controls for. The page says how to put a device in pairing mode. An audio device heard over Low Energy only cannot be paired yet, and the page says so. Not checked on a real computer.
- Soundcore: a change could be called "did not confirm" although the earbuds took it, because they were asked only once, right after it. A state that still has the old value is now asked for again for up to 5 seconds; the change itself is never sent twice.
- "Check my device" shows Soundcore equalizer changes and states whole, with the serial number hidden.
- Quitting from the tray with no window open now puts back what a game or a dark screen changed.
- A mouse can no longer lose its last right click: Razer, Logitech, MCHOSE, SteelSeries and ATK mice now refuse a button change that would take it, as they did for the left click. Putting buttons back keeps both clicks after each step wherever that is possible, also when it is cut off.
- The page of the buttons no longer offers an action that the mouse then refuses.
- The older Lamzu Thorn V2 was named as tried on a real one; the tried one is the 54H20 revision 2.
- Rapoo mice with a Realtek chip do not tell which of their profiles or DPI stages is in use. The page now says that their settings are those of the first profile, no longer names a stage as the one in use, and saving no longer moves the mouse to another stage.
- ASUS mice: a button change that works but that the mouse did not say it stored is told as that, also by `dcx`, scenes, game profiles and actions. Asking again stores it.

### Added

- HUAWEI FreeBuds Studio: the touch controls can be locked and unlocked, in the app and `dcx`. Not checked on a real device.
- HUAWEI FreeBuds 3i: double tap and press and hold, in the app and `dcx`; only what the earbuds list is offered. Not checked on a real device.
- Soundcore P40i: the immersive experience (off, game mode, movie mode), in the app and `dcx`. Not checked on a real device.
- The power-off timer of the CMF Headphone Pro: read, changed and put back, in the app and `dcx`. Not checked on a real device.
- The automatic power-off timer of the Edifier earbuds and headphones that name one: read, changed and put back, in the app and `dcx`. Not checked on a real device.
- AULA V9 and X9 mice, by cable or receiver: DPI stages, report rate, lift-off, sleep, debounce, motion sync and angle snapping. The old settings are saved first, every change is read back, and they can be put back. These mice keep all settings in one block, which each change writes whole. Nobody is known to have tried it on a real one.
- Soundcore A30i, Life Note C and Life Q20+: batteries and settings as they report them; noise control can be changed on the A30i and the Life Q20+. Not checked on a real device.
- Edifier earbuds from the maker's list that say what their taps and holds are: touch controls are shown and can be changed, in the app and `dcx`. Not checked on a real device.
- Soundcore: the R50i VI is a model of its own now, and the R50i and P25i are recognised by the services they list. The A20i, P20i, P25i, R50i and R50i VI can change the touch tone, the equalizer presets and what a single, double and long press does; all but the A20i gaming mode, and the A20i a curve of your own. No source says which service the R50i VI opens, so it is tried by its name and changed only once its state names it. On a real R50i VI (firmware 18.46, Linux) the equalizer was changed and read back; touch tone and touch actions are not tried yet.
- Soundcore: an R50i or R50i VI that lists Fast Pair is asked for its state first, and read over Fast Pair as before when that does not name it. A service that says nothing is left for the serial port, and the state's serial number picks the model where two share a service (an R50i VI may have the A20i's). With one earbud in use the page says that the touch controls shown are those for one earbud alone. A state of an unknown length is said to be so and nothing is changed; `dcx --trace-frames` shows its first 88 bytes with the serial number hidden, so that it can be reported. Only the R50i VI was read on a real pair.
- Logitech mice that can hand their buttons over: give a button, or holding it and moving the mouse, an action or several actions in order, also different ones per program. It works while Device Center runs; when it closes, the buttons do their normal job again. Linux and Windows. Not checked on a real device.
- Lights can follow the sound (Linux), the screen (Linux with X11, and Windows) or colours of your own. Only on devices known not to store the change: the Razer Basilisk V3, V3 Pro and V3 Pro 35K, keyboards with VIA, and Logitech devices that say so. The light from before comes back when it stops. Only how loud it is and the screen's average colour are used; nothing is kept. Not checked on a real device.
- Your own equalizer on many more earbuds, with "Put back" where the earbuds can be asked for their curve; the old curve is written to the computer first:
  - OnePlus, OPPO and realme (66 models): change a curve that is already saved on the earbuds. Device Center never adds or deletes one, and the other curves must come back unchanged.
  - TOZO (37 models), 1MORE (17) and Motorola (8): the curve is read right before and after each change.
  - SOUNDPEATS, TRUEFREE and EarFun: a curve can be sent. The earbuds cannot be asked for it, so the page does not claim that it arrived.
  Hardly any of this was tried by anyone; the page of each says so. Not checked on a real device.
- What the buttons of more gaming mice do: ASUS ROG and TUF (17 mice), Lamzu and WLmouse (40), the first Lamzu Atlantis and Pulsar (21), Rapoo (61), Glorious Model O 3 and D 3, and by cable AULA V9 and X9. The buttons as they were are kept first and can be put back; the main left and right button are never changed. On most models nobody is known to have tried it, and the page says so. Not checked on a real device.
- The profile in use can be chosen on the first Lamzu Atlantis, on Pulsar mice and on three ATK and VXE mice (A9 Ultimate, MAD R+, VXE R1 Pro). Not checked on a real device.
- MCHOSE magnetic keyboards: what each key does, a second job for a key (tap and hold, a pair of which one counts, a key that stays on), and the profile in use. The keys as they were are kept first. Not checked on a real device.
- Wooting: tap and hold on one key, the colour of each key and the brightness. Not checked on a real device.
- Keyboards with VIA or Vial: a layer or a modifier for the next key only. Not checked on a real device.
- SteelSeries Aerox 3 Wireless: the colours of its three lights can be sent; the mouse does not say what it took. Not checked on a real device.
- Shokz: 24 models show batteries and firmware, and 15 of them have settings such as spatial audio and in-ear detection. Not checked on a real device.
- Baseus: 55 more models show batteries and firmware; 30 of them have noise control, game mode or bass boost. Which earbud is the left one is not known, so they are called earbud 1 and earbud 2. Not checked on a real device.
- Noise control on Huawei FreeBuds 3 and FreeLace Pro, on Honor Earbuds 2 SE, 2 Lite, S2, 4, X9 and X10 Pro, on the soundcore P31i, and on 19 Edifier models if the earbuds say that they have it. Not checked on a real device.
- Skullcandy Rail and Rail ANC, and nine TOZO models with Airoha's chips: the battery of the leading earbud, on Skullcandy also of the case. Not checked on a real device.

### Changed

- The settings button shows a gear; it looked like a light and dark switch.

### Security

- Linux: `zbus` is updated to versions without RUSTSEC-2026-0752, a lock that could stop a program from answering other programs of the desktop until it is started again.
- `dcx --trace-frames` masks serial numbers, Bluetooth addresses and the names of paired devices where it knows their place, as `dcx record` does. Until 0.1.33 it printed them as they are: look for them in a trace you shared.

## 0.1.33

Far more settings for vivo, iQOO, AirPods and Corsair, and a first version of AirPods on macOS. We tried none of it on real devices; if you have one of them, "Tell us" on its page helps most. Update the app and `dcx` together.

### Added

- Corsair: the Ironclaw RGB and Nightsword RGB mice can change angle snapping and the colour of each DPI stage, and the Scimitar RGB Elite (by cable) angle snapping; three more receivers and seven more headset receivers (older Void and Void Pro Wireless, HS80 MAX) show their battery. The Virtuoso SE, HS80 RGB, Virtuoso MAX, HS80 MAX and Void Wireless v2 can change their power-off timer, and the last three their sidetone level, like the Virtuoso XT with a short pop. Not checked on a real device.
- AirPods and Beats on macOS: batteries, noise control and the settings below, as on Linux, once you choose "Connect" on their page (or `dcx airpods-link <device> on`). macOS talks to them itself and nobody knows what a second link does, so nothing is opened before that, and "Turn off" closes it again. Beats that already worked over their serial port are unchanged. Not checked on a real device.
- AirPods on Linux and macOS can change Personalized Volume (AirPods 4 with ANC, Pro 2 and Pro 3) and volume swipe with the time between swipes (AirPods 5 with Wireless Charging Case, Pro 2 and Pro 3), and on the models that have them conversational awareness, noise cancelling with one earbud and press speed. The modes press and hold steps through and automatic ear detection can be sent, and the earbuds cannot confirm them. To check a change Device Center may close and reopen its own control link, and your audio stays connected. Not checked on a real device.
- vivo and iQOO: the other 38 models are now read and can change what the maker's list gives each of noise control, equalizer preset, game mode and in-ear detection, and earbuds show their battery; the two headphones do not. Hardly any of these changes is known to have been tried by anyone. Not checked on a real device.

### Fixed

- The values and the "Send" button of settings that a device cannot confirm no longer touch the line below them.

## 0.1.32

Many new brands of earbuds and mice, far more settings for the brands we already had, and ready sets for games on magnetic keyboards. We tried none of the new device work on real devices. Update the app and `dcx` together. 0.1.31 was never published on its own: what is listed below it is new in this version too.

### Added

- Ready sets for games, on keyboards with magnetic keys whose depth can be changed (SteelSeries, Razer, Wooting, MCHOSE, Keychron, Lemokey, MonsGeek, Akko and others of the same kind): "Quick steps", "On the beat" and "No slips" set the depth and rapid trigger of a few
  keys, or of all, in one step. They are starting points of ours, not of the makers, and nobody measured them. What each key has now is saved first, and one button gives each key its own old value back, also when the keyboard stopped answering in the middle. Also
  `dcx input ready`. Not checked on a real device.
- SteelSeries Arctis GameBuds and GameBuds X can change one single or double press on either earbud. The app and `dcx headset set` check every assignment before and after the change. Calls, holds and triple presses stay the same. Not checked on a real device by us.
- Cambridge Audio Melomania A100 SE, M100 (T100), P100, P100 SE and X100 gain noise control including ANC strength, gaming mode, wear detection and automatic power-off. Optional controls depend on the model and firmware. Changes require two matching reads. The original A100 keeps its existing controls. Not checked on a real device.
- Eleven Xiaomi and Redmi models can change the type of transparency while transparency is active. The app checks which types the model offers and reads back the result. Not checked on a real device.
- Soundcore adds ten model readers and noise controls for Life Q35, Life Tune, Life Tune Pro, Liberty Air 2 Pro, Life Dot 2 NC and Life A2 NC. Some devices may not identify themselves. Not checked on a real device.

- Five wired Keychron Q1 HE 8K variants can set actuation and rapid trigger for individual keys or a selection. Restoring a key also restores which settings follow the profile. The profile default has its own control. Not checked on a real keyboard by us.
- Keychron and Lemokey keyboards, by cable: debounce (most wired Q and V, the Max and 8K models, the K8 Pro), the time until they sleep on their battery (the Max and magnetic models, the K8 Pro), and the polling rate up to 8000 Hz (the 8K models). Also in `dcx input`. The app says that nobody is known to have tried it. Not checked on a real device.
- Keychron and Lemokey keyboards with a light for each key, by cable: "Colour of each key". Choose colours for one key, several or all; "Save" sends them all at once. What the keyboard had before the first change is kept and can be put back. "Show them" chooses the effect that shows them, and the
  old effect can be put back. Also as `dcx input colours`. The app says that nobody is known to have tried it. Not checked on a real device.
- Magnetic keys of Keychron, Lemokey and Wooting keyboards: which of two keys counts while both are held can now be chosen: the last one pressed, always the one or the other, the one that is further down, or neither. It can be changed without taking it off first.
  Some games forbid all of these: check the rules of your game. On Wooting keyboards a key can also stay on until it is pressed again. Also as `dcx input job <device> <key> one-of`. The app says that nobody is known to have tried it. Not checked on a real device.
- Magnetic keys of Keychron and Lemokey keyboards: "By depth", which the maker calls DKS: one key does up to four things by how deep it is, such as walk when it is pressed a little and run when it is pressed all the way. Two points and up to four keys, each tapped, pressed
  or let go on the way down and up. The app refuses whatever could leave a key pressed. Also on the MonsGeek M1 V5 TMR and the Attack Shark X65HE. Also as `dcx input job <device> <key> by-depth`. The app says that nobody is known to have tried it. Not checked on a real device.
- On a wired Wooting 60HE+ with firmware 2.13.0, 2.14.1 or 2.14.2, By depth can make a light press walk and a full press run. The app checks that every press has a release, backs up the keys and verifies the full list after saving and reloading. The second point stays fixed. Not checked on a real device.
- Magnetic keys of MonsGeek, Akko and related keyboards: the dead zone at the bottom, the last bit of the way in which small movements do not count. For one key, several or all. Also as `dcx input dead-zone`. The app says that nobody is known to have tried it.
  Not checked on a real device.
- Keys of MonsGeek, Akko and related keyboards (the newer ones), and of Keychron and other keyboards with VIA from version 11 on and with Vial, can do more: screen brighter and darker, browser, mail, calculator, and that the computer sleeps or wakes up. Also in `dcx input`. Not checked
  on a real device.
- MonsGeek, Akko and related magnetic keyboards: "Try it" for the number that says when a key counts as let go. The sources disagree on whether it counts from the top or from the bottom. You find out on the F key: it may repeat or stay
  pressed until its old number is back, which goes by itself after 30 seconds, and first of all after a yes, too. After a yes the number can be changed for one key at a time. Also as `dcx input try` and `dcx input let-go`. Not checked on a real device.
- The same keyboards, with firmware 4.00 and up: "Try it" for a dead zone at the top, the first bit of the way in which nothing counts. Nobody is known to have tried it. The F key gets it together with a light touch, and both old values go back. Also as
  `dcx input dead-zone --top`. Not checked on a real device.
- MCHOSE magnetic keyboards (Ace 68 II, Air II, Air III, V2 III and Mix 87 III): the dead zones at the top and at the bottom of a key, up to 0.5 mm. Also as `dcx input dead-zone`. The app says that nobody is known to have tried it. Not checked on a real device.
- Keys of MonsGeek, Akko and related keyboards (the newer ones) can click and scroll as a mouse, and type several keys at once: one or two of Ctrl, Shift, Alt and Win with another key. Also as `dcx input key <device> <key> ctrl+shift+esc` or `mouse-middle`. The app says that nobody is known
  to have tried it. Not checked on a real device.
- Keychron and other keyboards with VIA from version 11 on and with Vial: a key can turn on another layer while it is held, or switch a layer on and off, and it can be something else while it is held (such as A on a tap and Ctrl held). A key that would leave
  no way back to the first layer is refused. Also as `dcx input key <device> <key> hold-layer-2`, `toggle-layer-2` or `a/hold-ctrl`. The app says that nobody is known to have tried it. Not checked on a real device.
- Keychron and Lemokey keyboards with ordinary switches, by cable: "One of two" for two keys such as A and D, of which only one counts while both are held: the last one pressed, always the same one, or neither. It counts by letter, on every layer. Some games forbid
  this: check the rules of your game. Also as `dcx input job`. The app says that nobody is known to have tried it. Not checked on a real device.
- MCHOSE mice (all but the G3 V2, the first A5 models and the ones that only show their battery): turn the sensor by up to 30 degrees either way, and choose between the three performance modes "Performance", "eSports" and "Ultra". Also as
  `dcx input set <device> rotation` and `sensor-mode`. The app says where nobody is known to have tried it. Not checked on a real device.
- ATK, VXE and VGN mice (the ones of the first protocol): the performance mode ("Basic", "Competitive" and on some "Competitive Max"), turning the sensor by up to 30 degrees either way, and the long range of the radio behind a receiver, each on the mice that the maker's app has it for.
  Also as `dcx input set <device> sensor-mode`, `rotation` and `more long-range`. The app says where nobody is known to have tried it on your model. Not checked on a real device.
- ATK, VXE and VGN mice: motion sync and ripple control, for the mice that say they have them. Also in `dcx input`. The app says where nobody is known to have tried a change on your model. Not checked on a real device.
- Huawei: what the taps, press and hold, the swipe and the pinch do, on 26 models, among them the FreeBuds 4i to 7i, Pro 2 to Pro 5, SE to SE 5 MAX, FreeClip, FreeClip 2 and FreeArc; also which noise modes press and
  hold steps through. Each model has what Huawei's own app has for it, for each earbud where the app does. What only Huawei's app can use, such as quick play, is shown and not replaced. In `dcx`: `gesture`. The app says
  where nobody is known to have tried a change on your model. Not checked on a real device by us.
- Xiaomi and Redmi: automatic noise cancelling on 11 models and auto answer on 10, among them the Redmi Buds 5, 6 and 6 Pro and the Xiaomi Buds 5 and 6. With auto answer the earbuds take a call without a press, and the caller can hear you at once: the row says so. On 12 models
  you can also set how strong noise cancelling is, while it is on and the earbuds do not set it themselves. The earbuds confirm it, but on one model, the Redmi Buds 6 Lite, the sound did not change, so it is not offered there and the page says so. The type of transparency is shown; Device Center
  can't change it yet. In `dcx`: `auto-noise`, `auto-answer` and `noise-level`. The app says where nobody is known to have tried a change on your model. Not checked on a real device by us.
- OnePlus, OPPO and realme: the bass level on 30 more models, among them the Nord Buds 4, Buds Pro 4, Buds 3, Enco X4 and realme Buds Air6, and three levels for low, middle and high tones on 16 realme models, among them the Buds Air 7, Air 7 Pro,
  Air 8 and T310. They change while dynamic bass is on and one of the EQ presets is in use: the earbuds keep the bass together with the equalizer, so your own equalizer keeps its own. A change of the preset changes the bass, too, and the page reads it
  again. In `dcx`: `bass-level` and `bass-tone low|middle|high`. realme Buds Air 5, Air 5 Pro, Air6, Air6 Pro, Wireless 3, Wireless 3 Neo and N1 Pro: dynamic bass can be switched. The app says where nobody is known to have tried a change on your model.
  Not checked on a real device by us.
- SteelSeries Arctis Nova Elite: how loud you hear your own voice through the microphone in the ear cup can be sent. The headset does not say what it has. Not checked on a real device.
- SteelSeries Arctis Nova 5 and 5X: "Try it" for the equalizer that the headset uses over Bluetooth, in the app and with `dcx headset try`. How to change it is not certain: the old value is saved first and goes back unless you say that it worked. A yes opens its bands on your computer, for this firmware. Not checked on a real device.
- The wired SteelSeries Apex Pro TKL (2023) and Apex Pro Gen 3 with USB version 0416 can display a still PNG. The app and `dcx input screen` request the normal screen after 30 seconds. The keyboard cannot confirm the image. Not checked on a real device by us.
- "One colour on all devices" and `dcx input lights-all` include the SteelSeries Apex Pro, Apex Pro TKL and Apex Pro Gen 3 with the firmware 4.16.8. These keyboards never say which colours they have, so they are marked "Sent" and never count as confirmed; "Put back", or unplugging, gives them their own lights again. Not checked on a real device by us.
- SteelSeries Arctis 7+, 7P+, 7X+, Nova 4 and 4X: the ten bands of the equalizer can be sent, all at once, with a button. The headset cannot tell what it has, and the app says so. Also in `dcx headset send`. Not checked on a real device by us.
- AirPods, and Beats that say where their earbuds are: pause the music on this computer when an earbud comes out, and play it again when it is back, as with Galaxy Buds. The page is "Ear Detection" on the
  page of the device. These earbuds do not say which one is left, and they say where they are only after one was moved: until then nothing is paused. Linux only, like everything of AirPods. Not checked on a real device.
- Newer Sony headphones and earbuds (protocol v2): the codec in use, touch controls on and off, your own voice in calls, how light a tap counts, head gestures, adaptive volume, vibration, battery care, power
  saving, and the ways of listening: background music, cinema, voice boost, less leakage. Each is there only when the device itself lists it, and the app names those that nobody is known to have tried on the model.
  Also as `dcx set <device> listed`. Not checked on a real device.
- Sony LinkBuds Clip: the ten bands and the presets of its equalizer, DSEE and voice messages can be changed; until now they were only shown. Not checked on a real device.
- Newer Sony earbuds (protocol v2): the touch controls offer what the earbuds themselves list for each side, among them the next and previous track, and also on models where they could not be changed until now, such as
  the WF-1000XM6. Not checked on a real device.
- Sony LinkBuds Open as a new model, and noise control of the WH-XB910N can be changed. Others did both on real ones; not checked by us.
- Bose: what the shortcut or action button does, and the small switches the headphones or earbuds answer for, such as adaptive volume, touch controls, noticing when they are worn, ringing or vibrating for calls, turning off when upside
  down or lying still, and keeping the noise cancelling level. Only what the device itself lists is offered. Also as `dcx set <device> bose shortcut` and `bose other`. Not checked on a real device.
- Bose QuietComfort Earbuds II, QuietComfort Ultra Earbuds (both generations), QuietComfort Earbuds (2020), Sport Earbuds, Ultra Open Earbuds and QuietComfort Headphones (2nd Gen): more can be changed, such as the equalizer, sidetone, auto pause, auto
  answer and voice prompts, once the device has answered for it. The app says what nobody is known to have tried. Not checked on a real device.
- Sennheiser Momentum 4 and 5: sound mode, voice prompts, touch controls on and off, and the codec in use; on the Momentum 5 also immersive audio, head tracking and battery protection. Others
  changed these on real ones; not checked by us.
- Sennheiser Accentum, Accentum Plus, Accentum True Wireless, Momentum True Wireless 3 and 4 and Momentum Sport: sound mode, voice prompts, touch controls (not the Sport), low latency, battery protection, tap sensitivity
  and the steps of the transparency level, each where the maker's app has it. The equalizer and bass boost of the Accentum, the Accentum True Wireless and the Momentum Sport, when their firmware answers for it. The
  app says that nobody is known to have tried these. Not checked on a real device.
- Newer Samsung Galaxy Buds: what until now only Samsung's own app could change. The earbuds' own pause, calls that move to the earbuds, clearer calls, siren detection, adaptive volume, sound fitted to the ear, voice
  boost, even volume and conversation boost, each on the models whose app has it; every touch gesture on or off on all models from the Buds2 on but the Buds3 and Buds3 FE; what touch and hold does on the Buds3, Buds3
  FE, Buds4 and Buds4 Pro; the custom ambient sound on the Buds Core, Buds3 Pro and Buds4 Pro; and an own equalizer curve of nine bands on the Buds3 Pro, Buds4 and Buds4 Pro. Turning siren detection off asks first.
  Also as `dcx set <device> galaxy-setting` and `galaxy-curve`. The app says what nobody is known to have tried. Not checked on a real device.
- Samsung T1 as a new model. Its noise control and noise cancelling level are only shown, because Samsung's app does not offer them. Charging is shown sooner on the Buds Core, Buds3, Buds3 Pro, Buds3 FE and Buds4. Not checked on a real device.
- Google Pixel Buds 2a: everything that a Pixel Buds Pro 2 can change, such as multipoint, balance, mono, touch controls, press and hold, head gestures and the case sounds. The app says that nobody is known to have tried
  it. The equalizer of all Pixel Buds moves in steps of half a decibel, as in Google's app, also in `dcx`. Not checked on a real device.
- Sennheiser HD 350BT, HD 450BT, HD 450SE, HD 458BT, HD 250BT, CX 350BT and IE 80S BT as new models: battery (not the IE 80S BT), sound mode, sidetone and what else the maker's app has for each, but not their equalizer. They
  are recognised by their Bluetooth name. Nobody is known to have tried a change on one. Not checked on a real device.
- Sennheiser Momentum 3 Wireless, PXC 550 and PXC 550-II as new models: battery, noise cancelling, smart pause, voice prompts and their language; on the PXC 550s also the five sounds, the settings of the director's sound and
  clearer calls. They are recognised by their Bluetooth name. Transparency and the equalizer of the Momentum 3 stay in the Sennheiser app. Also as `dcx set <device> sennheiser other`. Nobody is known to have tried a change
  on one. Not checked on a real device.
- Pixel Buds A-Series and Pixel Buds (2020) with a page of their own: battery, Adaptive Sound, bass boost, in-ear detection and touch controls; on the A-Series also the bass level and loudness compensation, on the ones of 2020 sharing
  detection and the alerts for a crying baby, a barking dog and sirens. Nobody is known to have tried a change on one. Not checked on a real device.
- Beats on Windows and macOS: the battery of 11 models, noise cancelling with one earbud (Fit Pro, Powerbeats Fit, Powerbeats Pro 2) and the sounds of the case (Solo Buds, Powerbeats Pro 2). Noise control there stays closed: no public source shows how
  the headphones answer. Nobody is known to have tried it. Not checked on a real device.
- Sennheiser Accentum True Wireless, Momentum True Wireless 3 and 4 and Momentum Sport: what each tap does on each earbud, with the choices that the maker's app has for it. Also as `dcx set <device> sennheiser tap`.
  Nobody is known to have tried it. Not checked on a real device.
- 21 more Jabra models can be changed, among them the Elite 7 Pro, 7 Active and 7 Sport, 75t, 65t, 85h, 45h, 10 Gen 2 and 8 Active Gen 2, and the Evolve and Evolve2 headsets: noise control, the equalizer with its five bands, and
  the settings that Jabra's own app has for each. The Elite 10, 85t, Active 75t and Evolve2 55 have theirs too, such as your own voice in calls, the noise control button and the sleep timer. The app says what nobody is
  known to have tried. "Try it" of the Elite 7 Active is gone, as the model needs no trial any more. Not checked on a real device.
- 60 more JBL models, on Linux: noise control, equalizer presets, spatial sound, balance, VoiceAware, voice prompts, automatic power off, adaptive noise cancelling and pause when taken off, each where the maker's app
  has it for the model. Among them Tune 520BT, 720BT, 680NC and 780NC, Tune Flex, Tune Beam and Tune Beam 2, Live 670NC, 680NC and 780NC, Live Pro 2, Live Beam 3, Tour Pro 2, Tour One M2 and M3, and the Wave, Vibe and Endurance
  earbuds. Only the Tune 780NC was changed from a computer by an owner; for the others the app says that nobody is known to have tried it. Not checked by us.
- 27 JBL earbuds, on Linux: what the touch controls of each earbud are for: playback, noise control, volume or nothing. Also as `dcx set <device> jbl touch left volume`. Nobody is known to have tried a change, and the app says so. Not checked on a real device.
- 11 JBL models with another kind of chip, on Linux, Windows and macOS: Tune 670NC, 770NC, 775NC and 777NC, Live Buds 3, Tour Pro 3, Endurance Race 2, Wave Beam 2, Vibe Beam 2, Live Free 2 and Reflect Aero. Battery, noise control, VoiceAware and voice prompts; on
  the Live Buds 3 and Tour Pro 3 also automatic power off, on the Live Buds 3 spatial audio. The app asks for the chip first and changes nothing on one it does not know. An owner changed the noise control of a Wave Beam 2 with another app; otherwise
  nobody is known to have tried a change, and the app says so. Not checked on a real device.
- Jabra Elite 2, 3, 3 Active, 4, 4 Active and 5 and Connect 5t: batteries, and what the earbuds say they have of noise control, HearThrough and its level, the button's modes, your own voice in calls, in-ear detection and
  what taking an earbud out does. Until now they were known by name only. The equalizer has the bands and the limits that the earbuds report, and the six presets. From Jabra's own app; nobody is known to have tried it, and the app says so. Not checked on a real device.
- Jabra Elite 8 Active: your own voice in calls, the sound and volume of calls, answering and muting by wearing, a reminder while muted, which modes the noise control button goes through, what the music does during
  HearThrough, HearThrough with one earbud, when the earbuds turn off and what they say. Also as `dcx set <device> jabra other`. Not checked on a real device.
- Jabra Elite 8 Active: the five bands of the equalizer, beside its presets. Also as `dcx set <device> jabra eq-band`. Others changed the curve on real ones; not checked by us.
- Logitech G102 and G203 Lightsync and G502 Proteus Spectrum, by their cable: DPI stages, polling rate and buttons in the profile that the mouse stores. Not checked on a real device.
- Logitech office keyboards (such as MX Keys, MX Mechanical, POP Keys, K780, K850, Craft): switch off Caps Lock, Num Lock, Scroll Lock, Insert or the Windows key, and choose the system the keys are for. MX Keys S and others whose light
  has levels: how long the light stays on. Only what the keyboard says it has is shown. Not checked on a real device.
- Logitech MX Master 4: how strongly it shakes, or not at all. Not checked on a real device by us.
- Razer Huntsman V3 Pro family: rapid trigger all the way, until the keyboard is unplugged. Not checked on a real device.
- Keys and buttons of Razer devices and of Logitech mice can do more: screen brighter and darker, browser, mail and calculator. On Razer mice and keyboards with several profiles also the next and the previous profile, on Razer keyboards also
  that the computer sleeps or wakes up. More steps for "DPI while held". Not checked on a real device.
- Razer BlackWidow V4 Pro 75% and Huntsman V2: what a key does while the Fn key is held, as "Layer 2". The Fn key itself stays. Not checked on a real device by us.
- Razer Viper V3 Pro and V4 Pro: the rotation of the sensor, and dynamic sensitivity with its three curves. Viper V4 Pro by its receiver: what the three lamps of the receiver show. Naga V3 Pro: how the wheel turns, with fine steps. Not checked on a real device by us.
- Razer Huntsman V2, Huntsman V2 Analog and BlackWidow V3 Pro: choose the stored profile. BlackWidow V3 Pro: after how long it sleeps. BlackWidow V4 Pro 75%: how bright its small screen is. Not checked on a real device by us.
- Razer Huntsman V2 Analog and Huntsman Mini Analog: how deep a key must go, 1.6 to 3.5 mm, for one key or several. The keyboard forgets it when it is unplugged, and the app says so. Not checked on a real device by us.
- Razer Huntsman V3 Pro family: "Keep it in the keyboard" stores how the keys react now in the profile in use, so that it is still there after the keyboard was unplugged. Only on a click. "Put every original back" also puts back what the profile had. Also as `dcx input keys <device> keep`. Nobody is known to have tried it.
- Lights of Razer keyboards: breathing in two colours, and a wave the other way. On the Huntsman V2, Huntsman V2 Analog, BlackWidow V3 Pro and Huntsman V3 Pro family also breathing in all colours, stars, and how fast a wave and the stars are; on the last three also a ring around a key that is pressed. Not checked on a real device by us.
- To try on your own device, with the old value put back unless you say that it works: the stored profile of 38 more Razer keyboards; the lamp of the receiver of the Viper V3 Pro and Viper Mini Signature Edition; fine steps of the wheel of the Basilisk V4 Pro; when the light of a wireless keyboard gets darker on its battery; key presses made for typing on the Huntsman V2; what the dial of the BlackWidow V4 Pro 75% does. Not tried by us.
- Logitech Craft: the crown turns smoothly or in steps. Not checked on a real device.
- The same in `dcx input`.
- Settings, "Keyboards and lights", both off at first. Lights go off with the screen and come back with it, only on devices that are known not to store the light (Windows, macOS, X11, GNOME). A short note when Caps Lock goes on or off (macOS, and X11 while the window is open).
  Not tried on a real device.
- Actions can use the mouse: click, turn the wheel, or move the pointer. A Linux desktop on Wayland asks you for that by itself (`dcx action allow --mouse`). Tried on X11 only.
- ASUS ROG and TUF mice, by cable, by their own receiver and by the ROG Omni receiver: 42 models with their name, and with their battery where they have one. On 33 of them settings can be changed, by model: DPI stages and their colours, polling rate, debounce,
  straight lines, sleep, lights and the profile in use. The colour of a stage and the low battery warning stay as they are. The lift-off distance is left out: the command that sets it also calibrates the sensor. Where the sources disagree a setting is left out; which mouse has what is in
  [the list](docs/input-id-audit.md#asus-rog-and-tuf). Also in `dcx input`. The app says where nobody is known to have tried a change on your model. What the buttons do cannot be changed yet. On Linux the rule file must be installed again. The Omni receiver has no rule there, because it can carry a
  keyboard, too: the helper program of the `.deb` asks it, and what the keyboard sends is overwritten, unread. Not checked on a real device.
- Rapoo mice, by cable and by their own receiver, on Windows and Linux: 89 models with their battery and whether it charges. On 87 of them DPI stages, polling rate up to 8000 Hz, motion sync and sleep can be changed, and on 64 the lift-off distance.
  Everything is read twice before it counts, because the answers of these mice do not say what they answer. Debounce and straight lines are left out: the sources disagree on them. On Linux the helper program of the `.deb` asks them. On macOS they are not opened,
  because their settings come together with the keys of their buttons. Also in `dcx input`. The app says where nobody is known to have tried a change on your model. Not checked on a real device.
- Lamzu and WLmouse mice, by cable and by receiver, on Linux, Windows and macOS: 27 Lamzu mice from the Maya X on and 13 of WLmouse, with battery, profile in use, DPI stages, polling rate up to 8000 Hz, lift-off, straight lines, motion sync, ripple control, sleep and
  debounce. Also in `dcx input`. The app says where nobody is known to have tried a change on your model. On Linux the rule file must be installed again. Not checked on a real device.
- The first Lamzu mice (Atlantis, Thorn, Maya, Paro) and the first wireless Pulsar mice (Xlite, X2, X2A, X2H and their variants), by cable and by receiver, on Windows and Linux: battery, DPI stages, polling rate up to 4000 Hz, lift-off, debounce, straight lines, motion sync,
  ripple control and sleep. On a Pulsar the DPI stage in use changes only with the button on the mouse. On Linux the helper program of the `.deb` asks them; on macOS they are not opened. Not checked on a real device.
- Ninjutso TEN, TEN AIR and Sora V3, by cable and by receiver, on Windows and Linux: battery on all three. On the TEN DPI stages, polling rate up to 8000 Hz, lift-off and motion sync can be changed, on the Sora V3 DPI stages, polling rate and sleep. The settings of the TEN AIR are only shown: just one source has it. On Linux the helper program of the `.deb` asks them; on macOS they are not opened.
  The app says where nobody is known to have tried a change on your model. Not checked on a real device.
- Glorious mice, by cable and by receiver, on Linux, Windows and macOS: Model O 3 and Model D 3 Wireless with battery, DPI stages, polling rate up to 8000 Hz, lift-off, motion sync and sleep, and 11 older wireless models with their battery. On Linux the rule file must be installed again. Not
  checked on a real device.
- The Redragon M933-ULT, by cable and by receiver, on Windows and Linux: battery, DPI, polling rate up to 8000 Hz, lift-off, debounce, sleep, straight lines, motion sync and ripple control. AULA mice of the V9 and X9 series, on Windows and Linux: their battery.
  On Linux the helper program of the `.deb` asks them; on macOS they are not opened. Not checked on a real device.
- SOUNDPEATS, TRUEFREE and EarFun earbuds and headphones: 69 SOUNDPEATS and TRUEFREE models and 17 EarFun models tell their batteries and firmware, and what each has of noise control and its kind,
  transparency, game mode, movie mode, spatial audio, dynamic equalizer, bass boost, in-ear detection, touch controls, gestures, microphone and automatic power off can be changed, in the app and with
  `dcx set <device> earbuds <setting> <value>`. A change counts only when the earbuds tell the new value. The equalizer is not offered, because these earbuds cannot be asked for it. It comes from a public
  reading of the makers' own apps; on all but two models nobody that we know of has tried a change, and the page says so. Which model has what: `docs/earbuds-id-audit.md`. Not checked on a real device.
- 1MORE (46 models), Technics (9), Moondrop (7), Motorola (8) and the Baseus Bowie MH1: batteries, and what each has of noise control, equalizer presets, game mode, spatial audio, bass boost, in-ear detection,
  gestures and more, in the app and `dcx set <device> earbuds …`. On the 1MORE PistonBuds PRO Q30, Technics EAH-AZ100 and Moondrop Space Travel, Space Travel 2 and EDGE other people changed settings with other
  programs; on the rest nobody that we know of has. Moondrop's own names of the presets of its newer earbuds are only on its server, so they are "Preset 1" to "Preset 5". Not checked on a real device.
- Haylou S40, 133 QCY models and 63 TOZO models: batteries, and what each has of noise control, wind noise reduction, game mode, dynamic equalizer, spatial audio, in-ear detection, two devices and gestures, in
  the app and `dcx set <device> earbuds …`. QCY and TOZO are reached over Bluetooth LE, on Linux only; on Windows and macOS, and wherever no such link is found, one with Google Fast Pair is read over that, as before. The app
  connects only to an LE address whose advert holds the address of the paired device. Not checked on a real device.
- realme: auto answer on 14 more models: Buds Air 3, Air 5, Air 5 Pro, Air6, Air6 Pro, Air8 Pro, T500 Pro, T500 Pro Harry Potter Edition, TechLife Buds T500 Pro, N1 Pro, Wireless 3 Neo, Wireless 6, Wireless 6 Neo and Wireless 6 ANC. On every model that has it
  the page now says what it does: the earbuds answer calls without a press, and the caller can hear you at once. It is never part of a scene. Not checked on a real device by us.
- HONOR Earbuds 3 Pro: batteries, noise control with its four levels, AI awareness and how long it lasts, double tap on each earbud, what press and hold does and which modes it steps through, and
  wearing detection, in the app and `dcx set <device> huawei …`. They tell their level only while noise cancelling is on; if they have not told it since connecting, a change of the mode sets it to Intelligent, and the app says so
  before. Two other people used these settings on real pairs with other programs. Not checked on a real device by us.
- Edifier NeoBuds Pro 3: noise control (adaptive, deep, comfort, wind, ambient and off), in the app and `dcx`. The modes are from Edifier's own app; nobody that we know of has changed them another way, and the page
  says so. Not checked on a real device.
- Windows and macOS: the battery of game controllers, on the Batteries page, in the tray, in the low-battery alerts and in `dcx batteries`. On Windows: Xbox controllers (a percentage on Bluetooth with newer
  firmware, else a word such as "Low"), DualShock 4 and DualSense, 8BitDo Ultimate 2 and Ultimate 3, and Flydigi Vader 5 Pro, Apex 5 and Apex 6 by their receivers. On macOS: what macOS
  itself says. Only the battery is kept; for some controllers it comes in the same report as the buttons, and the rest is dropped at once. No controller is switched to another mode. On Bluetooth a PlayStation controller tells its battery only while a game or Steam uses its full
  reports; the row says so. Which controller and why not another: `docs/controller-id-audit.md`. Not checked on a real device.
- More settings of gaming headsets we already had. Not checked on a real device by us.
  - SteelSeries Arctis Nova Pro Wireless: microphone level, the presets, your own equalizer (ten bands), the line-out and its mix, the screen of the base, Bluetooth when switched on, what the game does during a call, and the
    light of the muted microphone. It also shows the battery in the base, noise control and whether the microphone is muted.
  - Arctis Nova 7 (newer firmware), Nova 5 and Nova 3 Wireless: microphone level and the equalizer in the headset; on the Nova 7 and 5 also the light of the muted microphone; on the Nova 7 and 3 also the equalizer for Bluetooth, which the Nova 5 only shows; on the Nova 7 also the equalizer of the
    microphone, Bluetooth when switched on and what the game does during a call.
  - Arctis 9: the presets and your own equalizer, microphone level and surround sound. It forgets them when its transmitter loses power, and the app says so.
  - Logitech G933 and G935: the equalizer and the lights; G733: the lights; PRO X 2 LIGHTSPEED: the equalizer.
  - The same in `dcx headset set`: `band`, `bluetooth-band`, `microphone-band`, `microphone-level`, `surround`, `mute-light`, `line-out`, `stream-main`, `screen-brightness`, `screen-off`, `home-screen`, `strips`, `logo`.
- New gaming headsets: SteelSeries Arctis Nova Elite, Nova Pro Omni, GameBuds and GameBuds X (battery, noise control and its levels, power-off timer and more; what they do not say, such as the sidetone, can be sent), Arctis Nova 7P with newer firmware (as the
  Nova 7), Nova 4 and 4X (battery and balance; the rest can be sent), and the battery of the first Arctis 7P and 7X. An Arctis Pro Wireless now says its sidetone, its timer, its lights and its Bluetooth, so they are changed and checked, no longer only sent.
  Not checked on a real device by us; on most we know of nobody who tried the changes.
- SteelSeries Arctis Nova 7, 7X and 7P with the first firmware: the microphone level, the light of the muted microphone, Bluetooth when switched on and what the game does during a call can be sent. Also as `dcx headset send`.
- New gaming headsets: Logitech G522, G325 and PRO X 3 LIGHTSPEED, with battery, sidetone, power-off timer and the equalizer in the headset; the microphone level on the G522 and PRO X 3, and the noise filter of the microphone on the G325. Also the
  battery of the Astro A20 X. On Linux they need access that you give yourself: we have no rule file for them yet. Not checked on a real device by us.
- SteelSeries Apex Pro Gen 3, Apex Pro and Apex Pro TKL by cable, with the firmware 4.16.8: what each key does, how deep it must go, rapid trigger and its distance, for one key or several. The keyboard forgets it when it is unplugged, and the app
  says so. On Linux the app shows a rule to copy, and what it costs. Also in `dcx input`. Not checked on a real device by us; on the TKL nobody is known to have tried it.
- The same three keyboards: a second press further down, with a job of its own, and a guard against slips ("Protection Mode"): for a moment after a key next to it was pressed, a guarded key must go deeper to count. Offered only when the keyboard answers about them. The first press
  never goes below the second. Also `dcx input second-press` and `dcx input guard`. Not checked on a real device by us; nobody is known to have tried how much deeper and for how long, and none of it on the Apex Pro and Apex Pro TKL.
- SteelSeries Apex Pro TKL Gen 3, new in Device Center: what its keys do is read and changed. On Linux the app shows a rule to copy, and what it costs. Not checked on a real device.
- Razer BlackShark V3 X: the ten bands of the equalizer. Audeze Maxwell: how loud the voice prompts are, or off. Sony INZONE H9 II and Buds: the language of the voice prompts. A third version of the Logitech
  G733 is recognised. Not checked on a real device by us.
- Battery of the Corsair Scimitar Elite Wireless SE by its receiver. Not checked on a real device by us.
- Battery of more Corsair headsets: Virtuoso RGB Wireless XT and SE, Virtuoso MAX, HS80 RGB, HS80 MAX and Void Wireless v2. Their settings stay in iCUE: they take changes only in a mode in which their own buttons stop working. On Linux the
  two MAX ones need access that you give yourself. Not checked on a real device by us.
- New mice: SteelSeries Rival 3, Aerox 3 and Aerox 5 with a cable: the polling rate and the DPI can be sent and kept in the mouse; the mouse never says how it is set. Rival 5: the polling rate is read and changed, the DPI can be sent; on
  Windows only. Not checked on a real device, and we know of nobody who tried it with these commands on each of them.
- HyperX Cloud Alpha Wireless: voice prompts on or off. Logitech G533: its battery, in words. Not checked on a real device by us.

### Changed

- SteelSeries Arctis Nova 5: its settings are asked for when it is switched on and after a change, and only its battery and the balance every minute. Asking a real one often made it crackle.
- Sidetone and power-off timer of an Arctis Nova 7 with newer firmware: the headset is told to keep a change only after it said that it has it. Before, it was told so at once. The new order was not tried on a real headset.
- Gaming headsets: when a change fails while an earlier one still waits to be stored in the headset, the app and `dcx` say that the earlier one may be lost when the headset is switched off.
- Razer BlackShark V2 HyperSpeed: how loud you hear your own voice goes up to 10, as in Razer Synapse, and no longer to 15. A headset that has more now is not changed by itself, and the app shows its number.
- Razer BlackShark V3 Pro: what the function key does is only shown. We offered to change it because it works on a BlackShark V3, but nobody is known to have tried it on the V3 Pro. On the V3 it can still be changed.
- Wooting keyboards: for "Last pressed" (before: "Last key wins") the app no longer says what happens when one of the two keys is let go. No source tells that for these keyboards.

### Fixed

- A click that leads to a button or key of layer 2, such as from a macro, opened its page with layer 1.
- Linux: the rule for a magnetic Keychron or Lemokey keyboard now says that every program you run can then see how deep each key is pressed, and so what you type; if you built Device Center yourself, you may have seen milder words. Also in `dcx input access`.
- OnePlus Buds 4: the bass level is changed only while an EQ preset is in use. The earbuds keep the bass together with the equalizer, so your own equalizer now keeps its own bass, and the page says so. After you change the preset
  its bass is read again. Nothing is known to have gone wrong before. Not checked on a real device by us.
- Linux: ATK, EDGE, RS, Velota and MADLIONS keyboards, and the receivers of some AJAZZ, AULA, ATTACK SHARK, EWEADN, GANSS and WEIKAV keyboards, were taken for keyboards with VIA. They look the same and speak something else, so the app could offer
  their light and keys and send a change that means something else to them. Now such a keyboard is sent nothing at all and is shown as one that can't be controlled yet. A keyboard that is in the list of the VIA project works as before. Not checked on a real device.
- Edifier: 19 models that the app knew by name were spoken to in a way that, by the maker's own list, they do not understand, so they probably showed nothing: WH950NB, WH700NB, WH500, W800BT Plus, Stax Spirit
  S3, S5 and S10, NeoBuds Pro, Pro 2 and Planar, NeoDots, LolliClip, X2s, X3 Lite, X3 Pro, X5 Lite, XS3, W240TN and W320TN. They are now asked for batteries and firmware as the list says; all but the
  W800BT Plus on Windows and macOS too. Worked out from the maker's list, not seen on a real device.
- Linux: an Xbox controller with the older Bluetooth firmware, without the xpadneo driver, showed about 52% whether its batteries were full or empty. The controller sends flags that the kernel takes for a
  number. It now shows "not reported", or the real level where the Bluetooth service has it. Copies with the same ids are covered, too. Found in the code, not checked on a real device.

## 0.1.31

Magnetic keys of five more makers, several keys at once, second jobs for keys such as last key wins (Snap Tap), and settings that change while a game runs. We tried
none of it on a real device. Update the app and `dcx` together.

### Added

- Magnetic keys of MonsGeek, Akko and related keyboards: how deep they must go, rapid trigger and its distances can be changed for several keys at once, for W A S D,
  a choice of keys, or all of them. The app says which keys took the change and which did not, and puts the originals of all of them back. If a cable is pulled in the
  middle of such a change, the app says so afterwards. Also in `dcx input depth`, `rapid-trigger` and `rapid-distances`, with `w,a,s,d` or `all`.
  Not checked on a real device.
- Second jobs for magnetic keys of the MonsGeek M1 V5 TMR (also ISO) and FUN60 Ultra and the Attack Shark X65HE: last key wins (also called Snap Tap or SOCD), another key on a tap, and a key that stays on. The page says that some games forbid the first: check the
  rules of your game. On other keyboards of this kind the first two can be tried. Also as `dcx input job`. Not checked on a real device.
- Magnetic keys of Keychron and Lemokey keyboards (the HE and TMR models that answer with version 4 of their protocol), by cable: how deep a key must go, rapid trigger and its distances, for one key or
  several, last key wins (Snap Tap) and a key that stays on. Keys of these models can be changed, too. The whole profile is read back before it is stored, and calibration is never touched. Also in `dcx input`.
  On Linux the app shows the rule that allows it. Not checked on a real device.
- Razer Huntsman V3 Pro, its Tenkeyless, Mini, 8KHz and Low-profile models, the Huntsman V3 Tenkeyless 8KHz and the Huntsman Signature Edition: how deep a key must go, rapid trigger and its distances, for one key or several, and one
  pair of which the last key wins (Snap Tap). The keyboard forgets it when it is unplugged, and the app says so. Rapid trigger can be changed only while some key has it already. What the keys do is only shown. Also in `dcx input`. Six of these models are new in
  Device Center, also with their light. For these six Linux needs a rule, which the app shows to copy with what it costs: every program you run can then ask how deep each key is. Not checked on a real device.
- Wooting keyboards with the newer firmware (Two HE ARM, 60HE ARM, 60HE+, 60HE v2, 80HE, 80HE+, UwU, UwU RGB), by cable: how deep a key must go, rapid trigger and its distances, for one key or several, and last key wins (Snap Tap),
  stored in the profile in use. What the keys do is only shown. Such a keyboard tells every program that has it open how deep each key is while Wootility asks for that. So the app opens it only to read or change its keys, stops
  at once when such an answer comes, and asks you to close the other program. On Linux it shows a rule to copy, and what that costs. Also in `dcx input`. Not checked on a real device.
- MCHOSE magnetic keyboards Ace 68 II (Pro), Air II, Air III and V2 III and Mix 87 III, by cable: how deep a key must go, rapid trigger and its distances, for one key or several, stored in the profile in use. What the keys do is only shown, and so are pairs and other second
  jobs. While M HUB has such a keyboard tell how deep its keys are, the app stops at once and asks you to close it. On Linux it shows a rule to copy, and what that costs. Also in `dcx input`. Not checked on a real device.
- Linux: for a keyboard with VIA that the app may not open, its page shows the rule that allows it for this one keyboard, to copy and install yourself, and says what that costs. Also as `dcx input access`.
  Not checked on a real device.
- Games: another DPI, light or noise control while a game runs, and the values from before when it ends. Under Settings, Games: "Add a game" shows the games of Steam and those in the
  menu of the computer, or takes one that you start once. It works on GNOME with Wayland too, where scenes cannot follow the program in front. Off until you turn it on in a game; then Device
  Center looks every 5 seconds at the names of the programs you have running, and of a game from Steam at its number, and keeps none of it. Only what a device is known not to store can change with a
  game; the page says "By hand only" for the rest. The old values are on the disk first, and go back when the game ends, when Device Center is closed, or at the next start after a crash. What you
  change yourself meanwhile stays. Not possible in the Flatpak. Tried on Linux without devices; on Windows and macOS not at all. No change was tried on a real device.
- What a game can change, each with a source that the device does not store it: on the Razer Basilisk V3, V3 Pro and V3 Pro 35K the DPI and the lights, on the V3 35K the DPI; on Logitech mice with profiles of
  their own one of the DPI steps in the mouse, or another of its profiles; the lights of Logitech devices that say where a light is kept; the light of keyboards with VIA; the polling rate of the SteelSeries
  Rival 3 Gen 2 and of the Aerox 9 Wireless by its receiver; the brightness of the Apex 3 TKL; the DPI stages of the Corsair Nightsword RGB; sidetone and preset of the Astro A50 of 2016 and 2019; the noise
  control of headphones. Such a change is sent in the form that the device does not store. The Razer mice are asked afterwards whether they stored it: if so, the old value goes back and the game is
  switched off.
- `dcx scene list` shows the games and what each does, and the file of `dcx scene export` and `import` has them.

### Fixed

- The app and `dcx` no longer talk with a keyboard at the same time. Each could take the answer to a question of the other for its own, so a change of keys could be based on wrong values. Now one waits
  for up to 10 seconds, then says that the other one is busy. Update the app and `dcx` together: `dcx` 0.1.30 and older do not wait for the app.
- A scene that switches by the program in front no longer writes the memory of a keyboard with VIA up to version 10 each time it changes the light, and no longer changes the scroll direction
  of a Logitech mouse, because nobody says where the mouse keeps it. The light now changes without that command; the scroll direction is set by hand only, as the page of the scene says. Not checked on a real device.
- One wrong message on the message bus of a Linux desktop (D-Bus) could cut off our tray icon, notifications, shortcuts, player control and battery list, because of a flaw in a library we use (RUSTSEC-2026-0724).
  Our own parts use the corrected version now. The part for screen readers still has the old one until its makers release a newer one.
- When the connection to the desktop ends, the page of shortcuts no longer shows them as set, and a scene that follows the program in front on Plasma says that it cannot see it any more. Before,
  both went on as if nothing had happened. Notifications, player control and the shortcuts connect again by themselves; the shortcuts
  also after the part of the desktop that keeps them was restarted alone. Not tried on a real desktop.
- Linux: when the Bluetooth service crashes, or the connection to the message bus ends, devices are shown as not connected at once, and found again when it is back. Before, they stayed as they were last, and
  after the end of the bus until Device Center was started again. Tried with a made-up Bluetooth service, not with a real one.
- Linux: while the Bluetooth service does not run, the app and `dcx` say so, and no longer that the computer has no Bluetooth adapter. The line goes by itself when the service runs again. Once Device Center
  has seen the service stop, connecting or removing a device does not start it again.

### Changed

- A scene that switches by the program in front changes only what a device is known not to store, the same list as for games. So it can now change the DPI and the lights of the Basilisk mice named there, and it no
  longer changes these, for which nobody has shown it or the sources disagree; the page of the scene says "By hand only": the settings of the SteelSeries Aerox 3 Wireless Gen 2, Rival Pro, Rival 3 Wireless and Rival 3
  Wireless Gen 2, those of the Aerox 9 but for the polling rate by its receiver, the brightness of the
  Rival 3 Gen 2, the polling rate of the Prime Mini, the settings of the ATK A9 Ultimate, the DPI stages of the Corsair Ironclaw RGB, and whether the profiles of a Logitech mouse count. By hand all of them work as before.

## 0.1.30

Settings that are not certain can now be tried on your own device, some devices that never say how they are set can be sent settings, and there are
many new mice and headsets. We tried none of it on a real device. The app and `dcx` say so where nobody is known to have tried a change on a model.

### Added

- Try it: a setting that is not certain on your model can be tried on your own device. The old value is kept first, one change is sent and read back,
  and without a yes within 30 seconds the old value goes back. A yes opens the setting for this model and firmware on this computer, and can be taken back.
  If a trial is cut off, the app offers to put the old value back. For some MonsGeek, Akko and related keyboards, the Razer Basilisk V3 Pro 35K Phantom Green and
  Naga V2 Pro, CMF Buds, Jabra Elite 7 Active, Soundcore P31i and P40i, Huawei FreeBuds SE 2 and FreeLace Pro 2, and Edifier W200BT Plus
  ([the list](docs/try-it.md)). Also as `dcx try` for earbuds and headphones, while the app is closed, and `dcx input try` for mice and keyboards. Not checked on a real device.
- Send: the SteelSeries Aerox 3 Wireless, Aerox 5 Wireless and Prime Wireless mice and some Arctis headsets never say how they are set. Their settings can now
  be sent. The app says that it cannot check them, and never shows them as what the device has. "Keep" also saves them in the device, where that is known to work.
  Also as `dcx input send` and `dcx headset send`. Not checked on a real device.
- Keyboards with Vial: what the knobs do, the layout options, and the times for tapping and holding. What was there first is kept. Not checked on a real device.
- Logitech keyboards that can keep it themselves: give a key another job, and it works without the app. Mice and keyboards that know several computers: send them to another one, after a
  question. Not checked on a real device.
- Edifier NeoBuds Evo: equalizer preset and game mode. Not checked on a real device.
- ATK, VXE and VGN mice, by cable and by receiver: battery, DPI stages and their colours, polling rate, lift-off, debounce, sleep, straight lines, the light
  that shows the stage, and what the buttons do. Which of them a mouse has depends on its model. They come from the maker's own app, or from separate sources that
  agree; where nobody is known to have tried a change on a model, the app and `dcx` say so. On Windows and Linux; on macOS only the VXE R1 NK by its cable, because the
  others send the keys of their buttons together with their settings. Not checked on a real device.
- MCHOSE mice, by cable and by receiver: battery of the L7, M7, A7, A5, AX5, K5, K7, R7, V7 and G3 families, and on the models whose sources describe them DPI stages, polling rate, sleep,
  debounce, straight lines, motion sync, ripple control, lift-off and what the buttons do. Motion sync and ripple control are new switches. On Linux not all of them yet, and the app says why.
  Not checked on a real device.
- Linux: a small helper program for the ATK, VXE, VGN and most MCHOSE mice. The `.deb` installs it, `pkexec` starts it without a password for the person at the computer, and it gives the app the answers of the mouse and
  never a key. Without it, as in the Flatpak, the page of the mouse says so ([what it does](docs/input-id-audit.md)).
- `dcx input set <device> motion-sync on` and `dcx input set <device> ripple-control off`.
- `dcx input set <device> lift-off 1.2` and `dcx input set <device> stage-colours ff0000 00ff00`.
- Audeze Maxwell (the first one), over its USB dongle: battery, hearing your own voice, the time until it switches itself off, and the equalizer preset. Its volume limiter is shown and
  not changed. On Linux and Windows. With the Xbox dongle nobody is known to have tried a change, and the app and `dcx` say that; on Linux you must also give yourself access to that dongle, because it is not known yet
  whether anything typed passes the same interface. Not checked on a real device.
- Audeze Maxwell 2: battery, hearing your own voice, and the equalizer preset. On Linux its dongle can only be opened while the headset is on; otherwise the page says that the headset seems to be off. Not checked on a real device.
- The noise filter of the microphone of both Maxwells, also as `dcx headset set <headset> noise-filter high`.
- `dcx headset set <headset> equalizer 3`.
- Sony INZONE H9 II and INZONE Buds, over their USB receiver: battery (of the Buds both earbuds and the case), noise control with the level of ambient sound, hearing your own voice, the balance of game and chat, voice prompts and
  the time until they switch themselves off; on the H9 II also what noise control and Bluetooth do when it is switched on. Of the INZONE H5 the battery; on Linux you must give yourself access to its receiver. Others have changed these
  settings on real ones, but nobody has yet with Device Center; the app and `dcx` say so. Not checked on a real device.
- Razer headsets, over their USB receiver: BlackShark V2 HyperSpeed, Barracuda X Chroma, BlackShark V3 Pro, V3 and V3 X (battery, hearing your own voice, power-off time and more, depending on the model) and Kraken V4 Pro (battery and equalizer
  preset). A V3 and V3 Pro are asked only once, because asking often breaks their radio link; then they tell their battery themselves. On Linux you must give yourself access to the receiver of the Kraken V4 Pro.
  Not checked on a real device.
- Razer Barracuda X (2022), Barracuda, Barracuda Pro and BlackShark V2 Pro (2023), over their USB receiver: battery; on the Barracuda X, the Barracuda with the newer receiver and the V2 Pro also the power-off time, and depending on the model hearing your own voice, equalizer preset
  and blocking Bluetooth calls. Their receiver has to be put in another mode for each reading, so they are read every five minutes and when you open their page, and the mode is switched off again each time. On Linux you must give yourself access to the receiver, but for the Barracuda X with the
  receiver 0552. The BlackShark V2 Pro for PlayStation tells its battery by itself, when it is switched on and when the level changes. Not checked on a real device.
- Astro A50, over its base: generation 4 (battery, hearing your own voice, microphone level, noise gate, equalizer preset, what the stream port carries), generation 3 (the same without the noise gate and the presets), generation 5 and A50 X (battery and balance;
  on Linux you must give yourself access to the base). A change lasts until the base loses power. Only a generation 4 says whether the headset is on; for the others the app says "Base answers", and "may be off" after the level; a low battery warns there only once the level went down. Not checked on a real device.
- `dcx headset set` knows `microphone-level`, `noise-gate`, `stream-microphone`, `stream-chat`, `stream-game` and `stream-aux`.
- `dcx headset set <headset> equalizer game`, where the presets have words, and `block-calls`, `dongle-light`, `noise-level`, `call-sound`, `function-key` and `power-saving`.
- `dcx headset set` knows `noise-control`, `ambient-level`, `voice-focus`, `balance`, `start-noise`, `start-bluetooth` and `voice-prompts`.
- "Needs attention" also lists an equalizer preset that a headset did not confirm.
- Where the number of DPI stages cannot change, the buttons to add and remove one are not there.

## 0.1.29

This release also has what was listed for 0.1.27 and 0.1.28, which were never published.

Many more settings of earbuds, headphones, mice and keyboards can be changed, not only read. They come from the maker's own app or data, or from two
separate sources that agree. We checked none of these on a real device. Where nobody is known to have tried a change on a model, the app and `dcx` say
so, and a change counts only when the device confirms it.

### Added

- Actions: a mouse button or a key can open a program, a file or a web address, type a text, press keys with pauses, or put a scene on. Make them
  under Settings, Actions, and give one to a button on the page of the mouse or keyboard. An action works only while Device Center runs. On Linux
  your desktop asks you once for the keys, and once before anything is typed; on a Mac, typing needs the Accessibility permission. Not checked on a
  real device.
- Actions can be exported and imported in one readable file. It holds your texts, and the programs with what they are started with. Imported actions
  are shown in full and are off until you turn each one on.
- `dcx action` lists, shows, runs, exports and imports actions.
- Logitech and Razer mice that have a memory for it: store a macro in the mouse and give it to a button. It works without Device Center, also on
  another computer. Record the keys in the app, or use `dcx input macros`. A macro only goes into a free place, is read back, and only then gets its
  button; macros of other programs are never changed or deleted. Your own can be deleted when no button uses them. Some games forbid macros, and a
  macro is no place for a password. Not checked on a real device.
- An entry for a macro that is not in the mouse any more can be hidden, also with `dcx input macros <device> hide <macro>`. If the macro turns up in
  the mouse again, it is shown again.
- One colour on all devices: pick a colour, or Off, and it goes to every connected mouse and keyboard whose lights Device Center can set. First the page
  says what each device will do: get this colour, get the nearest one it can show, only go dark, or be left out, with the reason. Afterwards it says for each
  device whether it confirmed the colour, and "Try again" is only for those that did not. The page is on Home when two or more such devices are connected.
  Not checked on a real device.
- "Put back" returns the lights to what they were before the first colour, also after a restart. If something else changed a light in between, the page says so
  first, and so does `dcx`. What the app and `dcx` keep is one list, and what was kept first stays. "Forget what was kept…" gives it up, after a question.
  When the same mouse is back at another port or on its cable, Device Center asks whether it is the same one and never guesses.
  A light whose present effect Device Center cannot set again, such as a wave, is left alone unless you turn it on in the list.
- What was set can be kept as a scene.
- `dcx input lights-all <colour|off|put-back|forget>` does the same. It only says what would happen until you add `--yes`.
- "Check my device" now lists the seven bytes that a RongYuan keyboard (MonsGeek, Akko and others) says of its light and whose meaning
  is known. On about 200 of these boards it is not known which value means one colour. If yours is one of them, the report says how you can help to find out, without Device Center changing anything.
- "Check my device" now lists what a magnetic RongYuan keyboard says about rapid trigger: its firmware, modes and distances, not what the keys do.
- `dcx input rapid-distances` sets how far a key must move down and up for rapid trigger.
- Arch Linux: the files for two AUR packages are ready. They are not published yet.
- Galaxy Buds: equalizer presets on the Buds Pro, Buds+ and Buds Live, low latency on the Buds Pro and Buds FE, and more choices for touch and hold on
  the Buds Pro, Buds2, Buds2 Pro and Buds Core.
- Sony: the WH-CH520 is new. Equalizer presets on the WH-1000XM6. Noise control and equalizer on the WF-1000XM6. Noise control, equalizer bands, DSEE
  and automatic power off on the WH-1000XM4C. Noise control on the LinkBuds Fit. Voice notifications on the WH-1000XM5, WF-1000XM5, WF-1000XM6, LinkBuds,
  LinkBuds S, ULT, WF-C500, WF-C510, WF-C700N, WH-CH720N and WI-C100, when the device lists them.
- `dcx set <device> eq-ten-preset` chooses a preset of Sony's ten-band equalizer.
- Bose: equalizer and two devices at once on the QuietComfort 45, equalizer on the QuietComfort Ultra Earbuds (2nd Gen), Immersive Audio and all
  power-off times on the QuietComfort Ultra Headphones, automatic power off on the Headphones 700, and the mode on the QuietComfort Headphones (2nd Gen).
- Sennheiser: equalizer on the HDB 630, Momentum 5, Momentum True Wireless 4 and Accentum Plus. Noise control and more on the Momentum Sport, Momentum
  True Wireless 3 and Accentum True Wireless. Sidetone, smart pause, auto answer and automatic power off on more models. Sidetone and sound mode on the
  Momentum 5.
- Nothing and CMF: low latency on every model. More equalizer presets, gestures, own curves, in-ear detection, spatial audio and two devices at once,
  by model. Noise control on the CMF Buds. Settings for the CMF Clip Pro and Headphone (1) Pro.
- OnePlus, OPPO and realme earbuds: many more models can now be changed, not only read: noise control, equalizer presets, switches such as in-ear
  detection, game mode and dual connection, and what taps do, where the maker's own app lists the setting for the model.
- Soundcore: noise control on the Liberty 5, Liberty 3 Pro, Space 2, Space Q45, Space One, Life P3 and R60i NC. The equalizer on the Life P3, Life Q30 /
  Q30 and Space One Pro. Touch controls on the Liberty 4, Liberty 3 Pro, Sport X20, V20i and R60i NC. Depending on the model also gaming mode, surround
  sound, wind noise, wearing detection, tones and automatic power off.
- Soundcore: the Life P2 Mini, A20i, P20i / P25i / R50i, C50i, Q11i, P31i and Sleep A30, until now known by name only, show their status.
- Jabra: noise control on the Elite Active 75t, Elite 85t and Evolve2 55, equalizer presets on the Elite 85t, in-ear detection and wind noise on the
  Elite 8 Active, and the HearThrough level and the pause when taken out on the Elite 10.
- JBL (Linux): the Tune Buds 2 is new, the TUNE BUDS can be changed, and the Tune Flex 2 and Wave Buds 2 get balance and voice prompts.
- Xiaomi and Redmi: 22 models now take changes, up from 8. New: Redmi Buds 4, 4 Pro, 4 Active, 5, 6, 6 Active, 8 and 8 Active, Xiaomi Buds 3, 3T Pro,
  4 Pro, 5 and 6, and OpenWear. Each model takes some of noise control, equalizer presets, gestures and low latency. Touch and hold can be set on most
  of them.
- vivo TWS 5: noise cancelling level, what transparency lets in, equalizer, game mode and in-ear detection. TWS Air3 Pro: game mode, in-ear detection
  and two more presets.
- Huawei: 26 models now take changes, up from 14. New: FreeBuds 4, SE, SE 2, SE 3, SE 5 MAX, Neo, Lipstick, Lipstick 2 and Pro 2+, FreeClip, FreeArc and
  FreeLace Pro 2. The FreeBuds 5i and Pro 3 get their equalizer. The FreeBuds 3 and 3i, HONOR FlyPods 3 and Magic Earbuds show batteries and firmware.
- Logitech: how strongly the wheel holds (MX Anywhere 3, MX Master 4), the light of the keys on and off (MX Keys, MX Mechanical), and performance mode
  (G304, G305), which uses more battery.
- SteelSeries mice: DPI stages, brightness and buttons of the Rival 3 Gen 2, the polling rate of the Prime Mini, and the sleep time of the Aerox 9
  Wireless by its receiver.
- SteelSeries headsets: sidetone and power-off timer of the Arctis 9; battery, sidetone and power-off timer of the Arctis Nova Pro Wireless, Nova 3P and
  Nova 3X; battery of the Arctis 7P+, 7X+ and Nova 7P.
- Razer: the second layer of the buttons on most mice, and the effects "Wave" and "When pressed" on most keyboards.
- MonsGeek, Akko, AJAZZ and related keyboards: the keys of 24 more models can be changed, and six more are found by cable.

### Changed

- Bose: Device Center asks before it turns two devices at once off, as this can disconnect this computer.
- Sony: the ten-band equalizer is offered only when the headphones list it.
- Sony WH-XB910N: pause and power off when taken off are gone. The headphones do not have them.
- Galaxy Buds3 Pro: noise control with one earbud is only shown, and touch and hold offers the voice assistant and noise control. The sources disagree
  on the rest.
- Soundcore: on a device with HearID data the equalizer is shown and not changed.
- Huawei earbuds are offered only the equalizer presets they list themselves.
- Razer Viper V3 Pro, V2 Pro and Ultimate: the second layer of the buttons is no longer shown or changed. Reports disagree on whether these mice answer
  for the right layer. The first layer works as before.
- SteelSeries Aerox 9 Wireless WoW Edition: the polling rate and the buttons are no longer shown or changed. Its firmware handles them in another way
  than the plain Aerox 9, so a wrong value could not be noticed. DPI stages, brightness and battery work as before.


### Fixed

- Windows: the app and `dcx` start on a Windows without the Visual C++ Redistributable. Before, they could stop with a message that VCRUNTIME140.dll is
  missing.
- Windows: notifications come from "Device Center" instead of PowerShell.
- Windows: "Bluetooth settings" no longer needs the command prompt.
- Magnetic RongYuan keyboards (MonsGeek, Akko and others): when a key has no distances for rapid trigger yet, Device Center says so and can set
  them, from 0.1 to 2 mm. Before, rapid trigger was only refused. Not checked on a real device.
- Linux: global shortcuts work again after a restart of the app. On GNOME, "Change…" now opens the page where you change the keys, and a shortcut
  that is held down counts once. If you chose keys with an earlier version, please choose them once more.
- A row that wrapped its text gets lower again when the window gets wider.
- Logitech mice with stored profiles: when the profile button was pressed after the settings were read, a change could go to the other profile. Now
  nothing is written, and Device Center says why. Not checked on a real device.
- CMF Buds 2: spatial audio is sent in the form real ones were seen to take.
- Windows: scenes and actions wait a moment when Windows refuses their file, instead of failing.

## 0.1.26

### Added

- Every device page says how many owners confirmed the model, or that nobody has yet.
- "Report that it works": say which settings work on your device, read the text, and open a filled-in form on GitHub in your browser. Device Center
  sends nothing itself. Also after "Check my device", and as `dcx report`. Not there yet for headsets with a USB dongle.
- When an app uses the microphone of your headset and the sound drops to call quality, its page, its Home card and the tray now say so, with one
  button to keep music quality (Linux and macOS). "Keep music quality" is now also on the headset's page. If the computer has no other microphone,
  Device Center asks first, and tells you when the other microphone goes away. On Windows it says what happens and where to change it.
- The tray lists the battery of every connected device on top: headphones, earbuds (left, right, case), mouse, keyboard and others, in an order that
  stays the same. The hover text of the icon names the lowest ones (not on GNOME, which shows none).
- New setting: mark the tray icon when a battery is low (off by default).
- Windows and macOS: a new setting shows the batteries in a small window when you click the tray icon. It is off, as nobody has tried it on those
  systems yet.
- Sony WH-1000XM4: sound presets stored in the headphones themselves (Voices, Less boom, Night), in Manual, with "Put the original back". Not checked
  on a real device.
- Scenes: save how your devices are set under a name and put it all back at once, from the app, the tray, a shortcut or `dcx scene use`. The app says
  how many settings each device confirmed and names those it did not.
- Scenes can be put on by the program in front, with a switch in each scene that is off at first: on Windows, macOS, X11, KDE Plasma and Sway-like
  desktops. Noise control changes this way at most once in 30 seconds; equalizers and other settings a device may store are never changed this way.
  The program's name stays on your computer. GNOME on Wayland does not allow it, and the app says so.
- Export and import scenes, key choices and equalizers in one readable file, without addresses, serial numbers or names. Import shows what is in it
  first and never changes a device.
- Mice: a button can change the DPI, scroll sideways or, on Logitech, switch the profile. On popular Logitech and Razer mice there is also a second
  layer of buttons while one is held (G-Shift, Hypershift).
- Logitech G502 Hero and G502 X work on their cable: DPI, polling rate, buttons, profiles; lights on the G502 Hero. On Linux this needs the new udev
  rule file, which the packages bring.
- Logitech G Pro X Superlight 2 (stored profiles of format 7): DPI stages, polling rate, buttons and lift-off distance can be changed.
- Logitech: choose the DPI while a button is held and the DPI at the start; lights of the G502 Hero, G502 Lightspeed and G502 X Plus.
- Logitech office mice and keyboards (MX Master, MX Anywhere, MX Keys, Lift, Ergo, Signature and others) are read over Bluetooth on Linux and Windows,
  without a receiver: battery and settings. Not on macOS.
- Logitech devices that have it: how fast a turn frees the wheel, scroll direction, thumb wheel direction, pointer speed, and whether F1 to F12 need
  Fn.
- More settings can be changed on earbuds. CMF Buds Neo: noise control, equalizer, low latency, two devices, gestures. CMF Buds 2a: bass, low latency.
  CMF Buds: low latency. Nothing Ear (open): low latency, gestures. Galaxy: equalizer on Buds Core, Buds3 and Buds FE, low latency on Buds Core,
  ambient level on Buds2 Pro, ambient and noise cancelling levels on Buds3 Pro. OnePlus: Dynamic Bass on Nord Buds 3 Pro and Buds Pro 3, equalizer on
  Buds Pro 2 and Nord Buds 3, gestures and find on Buds 4. Edifier: equalizer on W820NB Plus and Fit900NB, sound mode on W820NB Plus and W830NB.
- Headsets with a dongle: HyperX Cloud III Wireless, Cloud Alpha Wireless and SteelSeries Arctis Nova 5 and 5X. Power-off timer on Logitech PRO X, G535
  and G935 and HyperX Cloud III S; sidetone on Cloud II Wireless; sidetone and timer on Arctis Nova 7 and 7X with newer firmware.
- 31 more Razer mice, keyboards and keypads; more lights, polling rates and sleep times.
- Lift-off distance and straight lines on Attack Shark, AJAZZ and related mice. Settings on 15 more keyboards of the MonsGeek and Akko family. On VIA
  keyboards the light below the keys, the LED matrix and the light of older firmware.
- Magnetic keyboards (MonsGeek, Akko and others): rapid trigger on or off for each key.
- SteelSeries Apex Pro TKL (2023): choose what each key does. It has several profiles and does not say which one it uses, so Device Center changes
  nothing when the keys are not the ones it knows. Nobody has tried turning a key off or media keys on it yet.
- Razer Naga V2 Pro: choose the stage of the wheel. BlackWidow V4 Low-profile HyperSpeed: sleep time.
- Logitech MX Keys S and similar: light of the keys, automatic or a fixed level.
- Headsets: battery of the SteelSeries Arctis 1 Wireless, Arctis 7 and Arctis Pro Wireless; battery, sidetone and power-off time of the Logitech
  PRO X 2 LIGHTSPEED.
- Soundcore Space One Pro and Liberty 4 Pro: noise control. The Liberty 4 Pro also shows its batteries and settings.
- OPPO Enco X3, Enco Free4 Dynaudio and OnePlus Buds Pro: noise control. Enco X3 and OnePlus Buds Pro: equalizer presets.
- JBL Live 770NC: balance, VoiceAware, voice prompts and automatic power off. Jabra Elite 8 Active: pause when taken out.
- We checked none of these new settings on a real device. The app says so for models on which nobody was seen to do it.
- `dcx input set` takes `dpi-shift`, `dpi-start` and `lift-off`. `dcx music show`, `on` and `off`; `dcx sound-preset show`, `open`, `store` and `undo`.

### Changed

- A Logitech device that moves from its receiver to Bluetooth is listed once.
- Custom ambient sound is only shown on Galaxy Buds2, Buds2 Pro, Buds3 Pro, Buds FE and Buds Core, because a change could alter another setting.
- Noise control of the OnePlus Nord Buds 2 is only shown: the sources disagree on its values.
- `dcx input keys --json` names what a button does to the mouse, such as "dpi-next", where it said {"other":"dpi"}.


### Fixed

- `dcx` has the same room for its work on every system: Windows gives a program little, and some commands came close to it.
- HyperX Cloud II Wireless (with HP's USB id) was never found.
- Keep music quality, turned on during a call, could leave the headset in call quality for good (Linux).
- Keep music quality was forgotten after a restart, and could pick a microphone that hears nothing (macOS).
- An old battery level could be shown with the time of a newer one on the Batteries page.

## 0.1.25

### Changed

- What needs attention (a low battery, a lost connection, a change that was not confirmed) is no longer a list on Home. It is behind a new bell button
  beside Search, on every page, with the number of notices on it. Each notice can be cleared, or all at once. Clearing only hides the notice: device
  pages and the Batteries page stay as they are, and it comes back when the same thing happens again.
- A version can now come without files for Intel Macs, when they could not be built. The app on an Intel Mac then stays on the version it has.


### Fixed

- In the light theme, the selected row in the sidebar had no line along its top. Its border is now the same on all four sides.

## 0.1.24

0.1.23 was never published; its changes are in this version.

### Added

- Logitech mice that keep profiles in their memory, such as the G502 X Lightspeed: DPI, DPI stages, polling rate, the profile in use and what
  each button does can now be changed, also with `dcx input`. Before, DPI and polling rate were read only on them. Not checked on a real device by us.
  - It is stored in the profile in use, and stays after switching off. A copy of the profile is made first; "Put every original back" returns
    buttons, DPI stages and polling rate.
  - The left and right button, macros and lights are not changed. A profile of a kind we do not know stays read only.
  - A mouse that never had a profile of its own has a switch "Onboard profiles" instead. The page says what stops working while it is off.
- Newer Logitech mice: DPI and polling rate. Logitech G keyboards: brightness. As far as we know nobody has tried these; the page says so.
- Two more Logitech Lightspeed receivers (046D:C53D and 046D:C543). On Linux the new udev rules are needed.

### Changed

- The pages of OnePlus, OPPO, realme and DIZO earbuds have fewer groups. Custom presets (directly after the EQ preset) and the hearing
  profile (at the end) are now in "Sound", without headings of their own. Game mode is there too when it is the only control.
  Not checked on real earbuds by us.
- On macOS, "Install and restart" now puts the new version in the place of the old one and starts it. If that is not possible, the disk
  image is opened and you drag the app, as before. Not checked on a real Mac by us.
  - From 0.1.22 you drag the app one last time.
  - The `dcx` you copied from a disk image is not updated: copy it again from the new one.
  - macOS may ask for permissions again after an update, because the app has no Apple Developer ID.
- MonsGeek, Akko, Attack Shark, EPOMAKER, AJAZZ and related keyboards, on their cable: keys can be changed on 158 models (19 before) and the
  press depth on 120. Light, brightness, debounce, profiles and sleep can be changed on nearly all of the 219 models whose commands are known. Each
  key is changed only where the keyboard's own map agrees with ours.
- Mice on the same hardware, such as Attack Shark R2 and R3 and AJAZZ AJ159 and AJ179, through their receiver: DPI stages, polling rate, sleep and
  debounce can be seen and changed on 53 models. Their buttons cannot be changed yet.
- VIA keyboards that say version 10 or 11: keys can be changed.
- Mice and keyboards: a setting, button or key can now be changed when two separate sources say how, also when nobody was seen to do it
  on that model. The page and `dcx input` then say that nobody has tried it there, as far as we know. A change still counts only when the
  device confirms it. Not checked on a real device by us.
  - Razer mice: what the buttons do, on nearly every model of our list whose buttons are known, among them the Viper V3 HyperSpeed, DeathAdder V2 Pro,
    Viper V4 Pro and the wired Basilisk V3. Not on the DeathAdder V4 Pro and the Naga Trinity: they accept a change and do not use it.
  - Razer keyboards: what the keys do, on 13 more by cable or receiver, such as the BlackWidow V3 Pro and the Huntsman Mini.
  - Razer mice: DPI steps and the sleep time on most models, and the scroll wheel on the Basilisk V3 35K and the Phantom Green Edition. The Viper V2 Pro and
    the cables of the Viper V3 Pro and DeathAdder V3 Pro now have settings.
  - Razer keyboards: lights on eight more, by cable or receiver, and the polling rate up to 1000 Hz on the BlackWidow V4 Tenkeyless HyperSpeed models.
- SteelSeries mice, not checked on a real device by us:
  - Aerox 9 Wireless and its WoW Edition: DPI stages, polling rate, brightness and what each button does, by receiver and by cable.
  - Rival Pro: DPI stages, polling rate, sleep, debounce and what each button does.
  - Aerox 3 Wireless Gen 2: what each button does; by cable also the DPI stages and polling rate.
  - Rival 3 Wireless: DPI stages, polling rate and sleep. Its Gen 2: polling rate and sleep.
- Corsair Nightsword RGB: it can have 1 to 5 DPI stages. Before, their number stayed as it was. Not checked on a real device by us.
- A mouse or keyboard that can forget a change when it is switched off or unplugged says so beside every setting it is true for, and on the
  page of its buttons. `dcx input` says it too, and has it in its JSON as `kept`.


### Fixed

- Linux: a Logitech mouse or keyboard on its Lightspeed receiver is listed once, with its battery, also when the system has another name for
  it. A G502 X LIGHTSPEED was there twice: once with its settings, and once as "G502 X LS", a keyboard, with its battery. Of two devices on
  one receiver, also two of one model, each has its own battery. Not checked on a real device yet.
- Linux: a mouse with macro keys on such a receiver is shown as a mouse, also where the system takes it for a keyboard.
- `dcx input` shows the battery of these devices too.
- OnePlus Nord Buds 4 and other confirmed earbuds of this family that never say which model they are, but carry a model's full name: the
  settings they report can now be changed, with the same checks and confirmation as on any other earbuds. Before, every change was off. The page and `dcx status`
  say that the earbuds are recognised by their name. If they say later that they are another model, a waiting change is not sent.
- A noise control report that Device Center cannot read is now in "Check my device" and `dcx status` as the earbuds sent it, so that the
  missing mode can be added.
- Razer Viper Ultimate: its buttons are asked in the way this mouse answers. Not checked on a real device.

## 0.1.22

0.1.21 was never published; its changes are here.

Checked on real devices by the owner, on Ubuntu 26.10, with test builds of this work: the settings, profiles and lights of a Razer Basilisk
V3 Pro by its receiver, and the lights of a MonsGeek M1 V5 TMR. Everything else in this section was not checked on a real device by us.

### Added

- Mice and keyboards on USB have a page of their own, as far as the model has the setting: DPI and DPI stages, polling rate, wheel, sleep,
  lights with effect, colour and brightness. It shows what the device says, and a change counts only when the device confirms it. A setting
  that nobody has shown to work on that model can be seen but not changed, and the page says why.
- Which ones: many Razer mice and keyboards; MonsGeek, Akko and related keyboards; Logitech mice and keyboards; keyboards that work with
  VIA or Vial; a few by SteelSeries and Corsair, of which most are read only. The full list is in `docs/input-id-audit.md`.
- What each button or key does can be changed on models where this is known to work, and on some magnetic keyboards how deep a key must
  go. Before the first change a copy of all keys is kept on this computer, and they can be put back.
- Every other mouse and keyboard on USB is listed too, by the name it gives itself.
- `dcx input`: the same on the command line (`list`, `status`, `set`, `keys`, `key`, `depth`).
- USB mice, keyboards and the dongles of gaming headsets are reached on Windows as well, and mice and keyboards on macOS, where most need
  a permission. Not checked on a real device on either.
- Device Center looks for a new version by itself: after it starts and then once a day it asks GitHub for the latest
  release. Nothing about you or your devices is sent. It is on by default and can be turned off in Settings. A new
  version is shown on Home and in Settings, with one notification.
- A newer version is downloaded, checked against the project's signing key (`docs/updates.md`), and installed after one
  click: the setup `.exe` on Windows, the `.deb` on Linux; on macOS the disk image is opened. A version that is not
  signed is not installed. Flatpak and distribution packages never ask.
- `dcx update check`, with `--json`. `dcx` never checks by itself.
- "Check my device", on every device's page and in Settings: when something does not work, it finds out in about 30 seconds at
  most which step failed: the Bluetooth permission, the radio, the connection, the service, the channel, the first answer, each
  question, or the model. The report is plain text to save or copy. It changes nothing on the device, has no names, addresses or
  serial numbers in it, and the app sends it to nobody. For a mouse or keyboard on USB it also says whether the last change was
  sent at all.
- `dcx check <device>` prints the same report.
- Razer mice with several stored profiles: the page shows which one is in use, with the colour of its light, and lets you choose another.
  When the profile or the DPI is changed on the mouse itself, the open page follows within a few seconds.

### Changed

- When a change to a mouse or keyboard never left the computer, the app says that it was not sent, not that it was not confirmed.
- Every page has the Home button at the top left.
- In a wide window the page in the middle is wider, and Home has more cards in a row.
- The app is no longer "no network at all": the update check is its one use of the network.
- Settings: the row "Diagnostics log", which opened nothing, is gone.


### Fixed

- OnePlus Nord Buds 4 that never say which model they are (issue 207) showed their battery and nothing else. Earbuds of this family
  whose Bluetooth name is a model's full name now have that model's page with the values they report. Changes are off, and the
  page and `dcx status` say why, until they say their model; then the page is the usual one, without a restart.
- They are asked for their model a few times more, and a late answer counts.
- OnePlus Nord Buds 4 and Nord Buds 4 Pro: all settings are asked for in one request only when the earbuds say that they take it, and
  one by one when they do not answer it.
- OnePlus, OPPO, realme and DIZO earbuds: a connection on which nothing at all arrives is opened again also when the earbuds were renamed,
  and shows "Not responding" until something does.

## 0.1.20

Checked on a real device: the battery of a Razer Basilisk V3 Pro by its receiver, in the app on Linux. Nothing else in this
section was.

### Added

- Linux: the battery of wireless Razer mice and keyboards, by their own receiver or cable, and of MonsGeek, Akko and related
  keyboards and mice by their wireless receiver. They are on the Batteries page, in the tray menu, in the low-battery
  alerts and in `dcx batteries`. Only the battery is read; nothing on the device is changed, and what you type or move is
  never read. `docs/input-id-audit.md` lists every USB id with its sources.
- A MonsGeek or Akko keyboard says itself which model it is, through its receiver.
- The Linux packages install a second udev rule that opens exactly these devices to the logged-in user, and of each only the
  one USB interface that is asked.


### Fixed

- Linux with an NVIDIA graphics card on Wayland: after the window had been hidden for a while it could stand still for
  minutes at a time and take no clicks. NVIDIA's driver asked the desktop to hold each frame that long; the window now
  draws without the driver's vsync, which stops those requests.
- Sony WH-1000XM5, WH-1000XM6, WF-1000XM5, LinkBuds and the other newer Sony models: the sound codec stayed on "Reading
  the sound system".
- Windows and macOS: starting the app while it was hidden in the tray did not show it, and opened a second copy.
- Closing the window to the tray on "Add a device" left the scan running.
- Windows and macOS: after leaving Settings while a shortcut was being recorded, the next shortcut pressed did nothing.
- `dcx batteries --watch --passive`, which the desktop widgets use: it used the processor without rest while the app ran
  with Bluetooth off, and on Linux it never asked an app again that had not answered once.
- A device without a control channel stayed "Connected" after Bluetooth was switched off.

## 0.1.19

Nothing in this section was checked on a real device by us.

### Added

- Gaming headsets with a USB dongle on Linux, in the app and with `dcx headset`: the battery of twelve SteelSeries,
  Logitech, Corsair and HyperX models, and, where the model allows it, how loud you hear your own voice (sidetone), the
  power-off timer and the game and chat balance. `docs/devices.md` lists what each model has.
- The Linux packages install a udev rule that opens exactly these dongles to the logged-in user.
- Batteries: a page in the app with the battery of every wireless device, not only headphones and earbuds: mice, keyboards,
  headsets and game controllers, as the system reports them (through UPower, or the kernel's own list without it). Linux
  only; on Windows and macOS the page lists headphones and earbuds and says so. A device that gives only a word ("Low")
  shows that word, never a made-up percentage. The sidebar has an entry for it, with the number of low devices.
- The tray menu lists these devices under "Other devices", with "All batteries" to open the page.
- The low-battery alerts cover these devices too, with the same switch.
- `dcx batteries`: the same list in a terminal, with `--json` and `--watch` ([format](docs/json.md#batteries)).
- `dcx batteries --passive`: never opens a Bluetooth link, for a program that runs all the time beside the app.
- Desktop widgets for Linux: a KDE Plasma 6 widget, a Waybar module, and a plain line for other bars
  ([docs/widgets.md](docs/widgets.md)). Not tried in Plasma, Waybar or Polybar yet.
- Linux: sound correction for Bluetooth headphones and earbuds from a ParametricEQ.txt file you import, in the app and
  in `dcx soundfix`. This computer does it; it is not a setting of the headphones. Needs PipeWire with WirePlumber 0.5
  or newer. Not tested on hardware.

### Changed

- The Flatpak may talk to UPower on the system bus, to read these batteries.
- A device's main page has a back button to Home at its top left.


### Fixed

- Home, with more than one device: every card's small battery has its own name for screen readers.
- Linux: the tray menu left out the underscores of a device's name.
- OnePlus, OPPO, realme and DIZO earbuds that connect but do not say which model they are: the battery they send is shown,
  and the page says why it has no controls. It said "Settings for this model aren't in the app yet; use the `dcx` CLI", which was
  wrong (seen with a OnePlus Nord Buds 4 on macOS).
- `dcx --trace-frames` and `dcx record` never print an AirPods packet that may hold microphone sound, only its type and
  length. Device Center never asks AirPods for that sound.

## 0.1.18

Nothing in this section was checked on a real device by us. `docs/devices.md` says what each model has.

### Added

- Settings pages in the app for Sony protocol v2 models (such as the WH-1000XM5), Nothing and CMF, Soundcore, Pixel
  Buds, AirPods and Beats, Bose, Sennheiser, Xiaomi and Redmi, Edifier, the Melomania A100 and Fast Pair devices.
  They were in `dcx` only.
- New brands, in the app and `dcx`:
  - JBL Live 770NC, Tune Flex 2 and Wave Buds 2: noise control, and equalizer presets on the first two; the TUNE BUDS are
    shown only. Linux only; elsewhere they are read over Fast Pair. The settings of the Wave Buds 2 may not appear on
    Linux either, because the earbuds may refuse the system's connection.
  - Huawei and Honor: settings of 16 models, battery and firmware of 8 more; 21 are named only.
  - Jabra Elite 8 Active and Elite 10: noise control and equalizer presets; the Elite Active 75t and Elite 7 Active are
    shown only, and 29 models are named only.
  - vivo TWS Air3 Pro, TWS 3e, TWS 4, TWS 5 and TWS 5 Hi-Fi: battery and settings; 38 other vivo and iQOO models are
    named only.
- Every OnePlus, OPPO and realme model has its page in the app, with hearing profile, touch controls and find my earbuds
  where it has them. Custom presets and connected devices are shown. Presets without a name are chosen by number.
- OnePlus, OPPO and realme: game mode and 3D audio can be changed in the app, on some models only once the earbuds have
  said how they switch them.
- OnePlus, OPPO and realme: dual connection can be changed in the app too, on the models where `dcx` changes it.
- Bose: settings on the QuietComfort Ultra Headphones (both generations), QuietComfort Ultra Earbuds (2nd Gen), Noise
  Cancelling Headphones 700, QuietComfort 45, QuietComfort Headphones, QuietComfort Earbuds (2020) and Ultra Open
  Earbuds. `docs/devices.md` says which on each. Nine more models are recognised.
- Sony WH-1000XM6: noise control and the ten-band equalizer can be changed. The WF-1000XM6 shows both.
- Sony WH-1000XM4C and LinkBuds Clip: recognised, with a page that shows their settings and changes none.
- Edifier: 13 models are read by their own rules, and ten of them can be changed (noise control, and game mode, sound
  mode or equalizer on some). 28 more are named.
- Galaxy Buds: adaptive noise control (Buds3 Pro, Buds4, Buds4 Pro), equalizer presets (Buds2, Buds2 Pro, Buds3 Pro,
  Buds4, Buds4 Pro), low latency (seven models), the ambient level of the Buds2 and the noise cancelling level
  of the Buds4 Pro.
- Galaxy Buds, Buds Live, Buds Pro, Buds2 and Buds2 Pro: find my earbuds, in the app and `dcx`. It does not start while
  an earbud is worn or when that is not known, and a stop is sent when one goes into an ear.
- Galaxy Buds4 and Buds4 Pro: the modes touch and hold goes through, at least two for each earbud.
- Soundcore: equalizer of the Space A40; gaming mode, low battery prompt and power off "off" on the P30i / R50i NC;
  the noise control mode of the Liberty 4 and Life Q30 / Q30; the Life Tune is shown. The Life Q30 and
  Life Tune can now be recognised by their name too.
- Nothing and CMF: gestures (Headphone (1), CMF Buds Pro 2), custom equalizer (Ear (2), CMF Buds Pro 2), names of the
  paired devices, equalizer presets of the Headphone (1) and CMF Headphone Pro, noise control of the CMF Buds 2a, and
  low latency of the Headphone (1), Ear (3), CMF Headphone Pro, CMF Buds 2 and CMF Buds 2 Plus.
- Pixel Buds Pro, Pro 2 and 2a are named. More settings, such as in-ear detection, touch controls, press and hold and
  balance, can be changed on the Pro and Pro 2 and are shown on the 2a.
- Sennheiser: more settings on the Momentum 4, and settings on the Momentum 5, HDB 630, Accentum,
  Accentum Plus and Momentum True Wireless 4.
- Xiaomi and Redmi: seven more models take changes (noise control, equalizer preset or tap gestures).
- AirPods and Beats: where the earbuds are, and noise control on the Powerbeats Pro 2.
- OnePlus Nord Buds 3 Pro: the equalizer presets.
- Recognised now, with little or nothing to change: Beats 360, CMF Clip Pro, Nothing Headphone (1) Pro, Momentum Sport,
  six Xiaomi and Redmi models, seven more Melomania models, Galaxy Buds On, and the realme Cobble, Brick
  and Pocket speakers.

### Changed

- Find my earbuds on Galaxy, OnePlus, OPPO and realme: a sound that may still play is stopped when you disconnect, forget
  or quit. `dcx … oppo find start` now waits for Enter and then stops the earbuds.
- Settings that cannot be changed say why in plain words, and so does a change that is refused.
- Bose QuietComfort Ultra Earbuds: sidetone, voice prompts and multipoint are only shown, because no source shows the
  earbuds accepting a change.
- CMF Buds 2a: the bass level is no longer guessed. Only on or off is shown.
- Galaxy Buds4: double tap for volume is no longer sent, because the sources no longer agree that they have it.
- OnePlus, OPPO and realme: the bass level is changed only on earbuds that report the range -5 to 5.
- When something else keeps closing a device's control channel, Device Center reconnects more and more slowly.
- Flatpak: the tray, low battery alerts and pausing players work; opening at login says it is not available. AirPods
  and Beats do not work there, because that needs the network permission.


### Fixed

- Pixel Buds: the equalizer presets Bass Reducer and Balanced now have the same curve as in Google's app.
- Beats Studio Buds, Solo Pro, Studio 3 and Beats 360: the reason why noise control is not shown is now correct.
- A change that the device answers with the old value now says it was not confirmed. It used to jump back without a word.
- A device page no longer says "did not answer" while the app still waits for the first answer.
- A connected device that never answers says so, and one that refuses the connection says that (Linux and Windows).
  Device Center keeps trying.
- A connected device whose control channel cannot be opened says so. It used to say "Connecting" for good.
- JBL and Edifier models with a Bluetooth LE control link: a dropped link is opened again without reconnecting the device (Linux).
- Linux: a stuck Bluetooth connection can no longer block the app when its link ends, and a cancelled connection no longer
  makes the device say "another app is using" it until the app is restarted.
- One unreadable device no longer hides the others (Linux and Windows).
- Linux: when the computer's own Bluetooth service holds the Fast Pair channel, it is named instead of "another app".
- A stuck Bluetooth connection can no longer freeze the app while closing (Windows).
- CMF Buds Pro 2 and CMF Headphone Pro: changes that worked no longer end as "not confirmed".
- Sony protocol v1: equalizer bands never reached the headphones, and other messages could be shown as the DSEE or
  voice notification switch.
- Sony protocol v1 (such as the WH-1000XM4): changing the Speak-to-Chat sensitivity or timeout also turned its voice
  focus off. It now keeps what the headphones reported, and is refused when they have not reported it.
- Sony WH-1000XM4 and other protocol v1 models: Speak-to-Chat could show off right after a change, because another
  message was read as its on or off state.
- Sony: switching from noise cancelling back to Ambient Sound keeps the ambient level instead of setting it to 1.
- Sony WH-1000XM3 and WH-XB900N: Auto power off can go from off to a timer and back. "When taken off" is no longer
  offered, because these headphones cannot tell.
- Sony WF-C700N and WH-CH720N: the power-off timer is read and only shown. It was asked for in a way these models do
  not list, and no second source confirms how to change it.
- Sony WF-C700N and WH-CH720N: their paired devices are listed.
- AirPods and Beats: connecting failed or left them without sound, and some models never sent their first readings.
- Galaxy Buds Pro: a touch and hold noise cycle whose bytes the sources write in two orders is refused. It could have
  set other modes than the ones chosen.
- Galaxy find my earbuds: putting both earbuds back in the case sends a stop, and one put in an ear after that is still
  stopped. An earbud whose wear cannot be read sends one too.
- Galaxy Buds (2019): find my earbuds no longer starts when an earbud is not connected or its wear cannot be read.
- Galaxy Buds4 Pro: the case battery no longer disappears seconds after it was read, and charging is shown.
- 18 older OnePlus and OPPO models, such as the OnePlus Buds Z2 and Nord Buds 2 and the OPPO Enco Buds2 Pro, were not
  recognised. They are now, as long as their Bluetooth name was not changed.
- OnePlus Nord Buds 3 Pro and realme Buds Air 5: game mode could never be changed.
- realme Buds T200: find my earbuds is no longer offered, because these earbuds make no sound.
- OnePlus and OPPO: the firmware read "1"; Off and Transparency of the Nord Buds 3 Pro and Buds Pro were not read; the
  Buds Pro's list of features was dropped; the realme Buds T01 no longer show disputed preset names.
- OnePlus, OPPO, realme and DIZO: the About page shows the model and firmware, not a note to use `dcx`.
- Nothing ear (1): nothing could be read. Headphone (a): a mode changed on the headset was missed.
- Soundcore: the Space A40 on firmware 04.19 showed a tenth of its case battery; the Life Q30 on 03.50 showed nothing.
- Soundcore Life Q30 / Q30: some were not recognised, because they list another service than expected. They are now.
- JBL: headphones and earbuds that add "-LE" to their own name are recognised.
- Jabra Elite 10: an equalizer preset is still sent when the earbuds refuse the request to turn the equalizer on.
- Sennheiser: the noise slider of the Momentum 5 and the Accentum Plus says that 50% is neutral, and `dcx` explains the scale
  on the headphones.
- Bose: "mode 255" is now "no saved mode active".
- Xiaomi and Redmi: the first question is repeated when the earbuds do not answer it, and their own reports are
  acknowledged, so an old value cannot come back. OpenWear and OpenWear Pro had each other's names, one Xiaomi Buds
  3 was named wrongly, and one Redmi Buds 4 was not recognised.
- Xiaomi and Redmi: earbuds that leave the opening handshake unanswered are asked for their battery and settings anyway.
- Xiaomi and Redmi: one setting the earbuds do not answer no longer hides all the others.
- Edifier: connecting no longer waits for an old address that is out of range.
- Fast Pair headphones that report three empty batteries (JLab JBuds Lux ANC) are not shown as empty.
- Linux: devices on a second Bluetooth adapter are found, two devices with the same service work at once, and "another
  app is using it" is no longer said while the audio is still connecting.
- Add device no longer sends people to `dcx`.
- `dcx` no longer lets a name or version sent by a device control the terminal.
- The AUR and RPM packages keep the licence files on systems that install no documentation.

### Known limits

- Sony WF-C700N on firmware 2.0.5 confirm noise control changes they do not make, so noise control is only shown
  there. A public project says 2.0.7 fixes it.
- AirPods 4th Gen with ANC often do not report a mode change, which then shows as "not confirmed".
- Soundcore Space A40 on firmware 04.20 to 05.32: a low case battery level is not shown.
- macOS: a Bose may not be recognised.
- Find my earbuds on OnePlus, OPPO and realme: the app does not know whether they are being worn. Check before you start
  the sound.

## 0.1.17

### Added

- `dcx` reads and changes the 12 other Galaxy Buds models, not only the Galaxy Buds Pro: batteries
  (with the case and the charging flag where the model reports it), noise control (the original
  Buds and the Buds+ have ambient sound on or off, the Buds Live noise cancelling on or off, and
  `dcx` takes the one mode the model has), and the settings each model's status carries. A reading
  the model does not have says so, and a change counts only when the earbuds confirm it. The
  equalizer is read only; find, low latency and the touch lock of the pinch models are not
  supported. Where the sources disagree about a setting on a model, the change is refused and nothing
  is sent. The app shows these models' pages from the same readings and offers
  only the modes and settings the model takes; the adaptive mode is shown and not offered. Not
  checked on a real device.
- Three more Soundcore devices are recognised: the P31i, the R60i NC and the Sleep A30. Nothing is sent
  to them, and no battery is shown. Each is known from one source, a device simulator. Not checked
  on a real device.
- OPPO Enco Buds: `dcx` changes its gestures (its owner's newer report names them), on a link whose
  capabilities list gesture changes. Its low latency and find my earbuds stay unsupported. Not
  checked on a real device.


### Fixed

- OPPO Enco Air5: an Off or Transparency report of the noise control was read as an invalid value,
  because the row expected the Buds 4's report bytes. The buds report each mode with the byte it
  was set with (its owner's test); the row now says so. Not checked on a real device.

## 0.1.16

### Added

- Many more OPPO, OnePlus and Realme earbuds are recognised, and DIZO earbuds too: every model is
  listed in `docs/devices.md`. A model is either confirmed (an owner reported its settings
  working) or not. On a confirmed model `dcx` changes the settings that report names, and reads
  the rest; a model that is not confirmed is read and never changed, and the app shows its values
  with a note saying so. Not checked on a real device.
- `dcx` reads and changes more settings on the confirmed models, each only where the model's owner
  names it and the earbuds list the command in the capabilities they report when they connect:
  game mode and 3D audio on more models, the gestures of each earbud (voice assistant is read
  only), the hearing profile switch, and dual connection. It also reads the custom equalizer
  presets the earbuds keep (never changed) and the devices the earbuds hold for dual connection.
  Changing dual connection can disconnect your other device; the app's page still shows it read
  only. Not checked on a real device.
- `dcx set <device> oppo find start` asks both earbuds to play a tone, after it names the device,
  model and effect and you confirm; `find stop` stops it. The earbuds only acknowledge it, so
  `dcx` says so, not that they ring. While Device Center runs, the start is refused. One earbud cannot ring alone: the
  earbuds have no such command. Not checked on a real device.
- After 3D audio is changed, high-res audio is read back and shown as the earbuds report it.
  High-res audio itself stays read only: an accepted change restarts the connection, so nothing
  could confirm it. Not checked on a real device.
- The Realme Buds T100, T110 and T01 are read about 5.5 s after they connect: their first replies
  do not carry the request's number, so they wait until the model is known. Not checked on a real
  device.
- 36 more Soundcore earbuds and headphones are known; every model is listed in `docs/devices.md`.
  `dcx` changes some settings of three: noise control (the mode), touch controls, the touch tone and
  gaming mode on the Space A40; noise control, touch controls, the touch tone, surround sound, auto
  power off and the equalizer on the P30i / R50i NC; and noise control (the mode) and the equalizer
  on the Q20i. Another 10 are display only: `dcx status` shows what they report, and nothing can be
  changed (P40i, Liberty 3 Pro, Liberty 4, Liberty 5, Sport X20, AeroClip, Liberty 2 Pro, Life Q30 /
  Q30, Space One Pro and Space 2). The other 23 are only recognised: nothing is sent to them, and no
  battery is shown. Not checked on a real device.
- Nine of them may never be recognised, because no source shows that they announce the service this
  app looks for: Liberty 2 Pro, Liberty 2 Pro+, Liberty Air 2 Pro, Life Dot 2 NC, Life A2 NC, Life
  Q30 / Q30, Life Tune, Life Q35 and Life Tune Pro. Such a device is listed as one this app does not
  know.
- The app shows these Soundcore devices with their connection and, where it is read, their battery.
  It has no settings page for them.

### Changed

- An OPPO-family device whose model is not known yet is called "OPPO, OnePlus, Realme or DIZO
  earbuds".
- OnePlus Nord Buds 4 and Nord Buds 4 Pro: their session now also reads the gestures, the custom
  equalizer presets, the dual connection devices and the hearing profile when it connects, one at a
  time, 200 ms apart, after the reads 0.1.15 sends (which are unchanged). The custom equalizer and
  the devices are read only where the earbuds list them. Not checked on a real device.
- When `dcx` refuses to change a Soundcore setting, it says the real reason more often: that this
  app cannot change it yet, or that it is not known which firmware has it, and not that the model
  lacks it.
- When another app holds the control channel of headphones, `dcx` now says "the headphones'" and not
  "the earbuds'", also for Galaxy, Pixel, OPPO, Cambridge, Xiaomi, Sennheiser, AirPods and Edifier.


### Fixed

- Soundcore Liberty 4 NC: an earbud that is not connected now shows "not reported". Before, it could
  show its last level, even 100 %. Not checked on a real device.

## 0.1.15


### Fixed

- OnePlus, OPPO and Realme earbuds: the earbuds' own requests are answered at once, with their
  sequence number: the time they ask for on connect (`0500`), and five more (`050C`, `051C`,
  `051D`, the `F2` and `F4` reports, and `01` for a request of an unknown group). Some firmwares
  stop answering every read when the time request goes unanswered; a OnePlus Nord Buds 4 on macOS
  with 0.1.14 answered the product id and the version, then no read. Nothing is answered that the
  earbuds did not ask for. One source each (`docs/oppo-id-audit.md`). Not checked on a real device.
- OnePlus Nord Buds 4 and Nord Buds 4 Pro: a session of their own. The app waits 300 ms after the link
  opens, then sends one frame every 200 ms without waiting for replies, reads only what the earbuds
  list in their handshake reply, and sends the reads in one batch when they list it. The battery is
  read again every 5 minutes. A link where the earbuds send no byte for 8 s is ended as silent, and
  the app connects again. It applies when the earbuds' name is the model's name, or once a link has
  named the model; other OPPO, OnePlus and Realme models are unchanged. Not checked on a real
  device.

## 0.1.14

### Added

- OnePlus and Realme earbuds have their settings on their device page (G105): noise control
  (with the noise cancelling levels, and Adaptive on the Buds 4), the EQ preset, the bass level
  where the model has one, and the model's switches (spatial audio, dynamic bass, in-ear
  detection, game mode, wind noise reduction, vocal enhancement, auto answer). Dual connection,
  high-res audio and the Nord Buds 4's dynamic bass are shown read only, with why; the Buds
  Wireless 3's settings are all shown read only. Each change waits for the earbuds to confirm
  it, one at a time. Not checked on a real device.

## 0.1.13


### Fixed

- Windows: a connected WH-1000XM4 still showed as "not recognised" with 0.1.12. The device-node
  fallback read the Device ID only when all four properties were there, but Windows had stored
  no `DeviceProductVersion` on any node of that XM4 (it had the source, 2, and VID 054C / PID
  0D58). Source, vendor and product are now the identity, and a missing version reads as 0: no
  model matcher reads the version. A missing source, vendor or product, or any value over 16
  bits, still gives no Device ID. The property values are from the reporter's XM4; the fix is not
  yet checked on that device.

## 0.1.12

### Added

- `device-center --log <error|warn|info|debug>` writes diagnostics to stderr, as `dcx --log`
  does; it is off by default. Besides device-center's own messages it shows the renderer's: the
  GPU adapter in use, every frame the renderer could not draw (a surface Timeout, Outdated, Lost,
  Occluded or Validation, counted in a row, with what was done about it), when a frame is drawn
  again, and one warning when the window has wanted a frame for 5 s and none was drawn. At
  `debug` it also shows the window's focus and visibility changes and a summary of passes every
  30 s. Repeats are rate-limited, so a stuck window cannot flood the log. Messages from
  egui-wgpu, wgpu, eframe and winit come through; Bluetooth and accessibility libraries stay out,
  so no address or device name is logged. This is to find why the window can freeze on Linux
  (GNOME on Wayland, NVIDIA); it changes nothing about how frames are drawn.
- Every launch writes the render diagnostics to a small file, so a freeze is on disk even when
  the app was started from the launcher with no flag. The file is `render.log` in
  `$XDG_STATE_HOME/device-center` (or `~/.local/state/device-center`) on Linux,
  `~/Library/Logs/device-center` on macOS and `%LOCALAPPDATA%\device-center` on Windows. It holds
  only the render-health lines and the renderer's warnings: no device names, Bluetooth addresses
  or health data. Each run starts with a line naming the version. The file is capped at 1 MiB;
  when full it moves to `render.log.1`, so both files together stay at about 2 MiB.


### Fixed

- Windows: a connected Sony headphone (reported with a WH-1000XM4) showed as "not recognised"
  and got no controls, because Windows returned no SDP records for it and the listing took the
  vendor and product id only from those. When no SDP record gives one, the listing now reads the
  Device ID Windows keeps on the device's node (`DEVPKEY_Bluetooth_DeviceVID`, `DevicePID`,
  `DeviceVIDSource`, `DeviceProductVersion`); an SDP record still wins when there is one. Not
  checked on a real device yet.

## 0.1.11

### Added

- OnePlus Nord Buds 4 and Nord Buds 4 Pro are recognised by their product ids and named as such
  instead of "OPPO, OnePlus or Realme earbuds". `dcx` reads and changes noise control (off,
  transparency, noise cancelling auto, low, medium, high), the equalizer preset, in-ear detection
  and spatial audio, and on the Pro dynamic bass; it reads dual connection, high-res audio (Pro)
  and dynamic bass (Nord Buds 4) without changing them. Game mode and the bass level are not
  offered on these two. The model data comes from private protocol notes (owner-held). Not
  checked on a real device.

- Galaxy Buds+ to Buds Core: the firmware version is read at connect. The app asks once with the
  same request the Galaxy Buds Client and Budsy send, and shows only the version from the reply
  (the reply also carries the buds' Bluetooth addresses, which are dropped). Checked with `dcx`
  on Galaxy Buds Pro (macOS 26, 2026-12-09); the other models are not yet checked.



### Fixed

- macOS: a device that connected while the app was running was not seen until the app restarted,
  and a disconnect or reconnect stopped the device's updates. macOS delivers Bluetooth callbacks
  on the main thread, and the app expected them on its own Bluetooth thread. The callbacks now
  hand their news to that thread (found on the maintainer's Mac with 0.1.10; the fix is not yet
  checked on that Mac).
- macOS: `dcx` run without the app open never finished opening a device, because nothing ran the
  main thread's run loop that macOS answers on. It runs now (not yet checked on a Mac).
- macOS: disconnecting headphones from the Bluetooth menu or System Settings left them half
  connected while the app was open. macOS dropped their audio, but the app's control channel kept
  the Bluetooth link up, so the headphones never really disconnected, the app kept showing them
  connected, and a later connect from the menu started from that half state. When a device's
  audio leaves macOS's sound devices for 4 s while the app holds its control channel, the app now
  closes the channel, shows the device's link as lost with no reading shown as current, as for
  any other disconnect, and opens it again only once macOS connects it again. A device whose audio never showed on the Mac is left alone (not checked on a
  real device).

- Windows: when another app (such as Samsung's Galaxy Buds app) holds the device's connection,
  the app now says the connection is in use instead of retrying silently. Socket time-outs and
  missing services are named too.
- Windows: opening a device reads Windows' saved service records first and asks the device only
  when they have nothing or turn out stale, so a stale record no longer fails every attempt.
- macOS: an open that failed at once could free a callback object macOS still held; it is now
  kept. A service query that does not start no longer fails the whole open.

- macOS: Galaxy Buds that connected by themselves (out of the case, say) could stay at
  "Connecting" until they were disconnected: macOS refused every control-channel open without an
  error. After one timed-out open (10 s) the app now drops the Bluetooth link once and connects
  the buds again from the Mac, which clears it; the audio pauses for a few seconds, at most once
  every five minutes. On the maintainer's Mac (macOS 26, Galaxy Buds Pro, 2026-12-09) the hold
  came from macOS's own Braille service, which had taken the buds' control channel; with `dcx`
  and the first version, which waited for two timed-out opens, the session started after about
  25 s and the audio came back without Braille. Waiting for one is not yet checked on that Mac.

### Known issues

- macOS 26: connecting Galaxy Buds Pro from the Bluetooth menu in the menu bar can time out
  while the buds' audio is in fact connected: the menu shows them connected and System Settings
  shows "Not Connected". This happens with Device Center closed too (macOS waits for every
  service the buds list, including the serial port it never opens; seen 2026-12-09).


## 0.1.10


### Fixed

- macOS: connected Galaxy Buds Pro were not listed. macOS can store a device's service class list
  as a single entry rather than a list, and only lists were read, so the buds were not recognised.
  Both forms are read now (found on the maintainer's Mac with 0.1.9; the fix is not yet checked
  on that Mac).

### Added

- Windows code signing, ready for SignPath Foundation's free signing for open-source projects: once
  the project is accepted, `device-center.exe`, `dcx.exe` and the installer of every Windows
  release are signed, after the maintainer approves each release
  ([code signing policy](docs/code-signing-policy.md)). Until then Windows releases stay unsigned.
  Both programs and the installer now carry their product name and version in their Properties.

## 0.1.9


### Fixed

- The window could stop drawing and stop taking clicks after it sat behind other windows for a while
  (seen with the NVIDIA driver on GNOME, Wayland), until it was resized. A frame the graphics driver
  does not hand out in time now rebuilds the window's drawing surface and is drawn again, instead of
  being skipped for good. This is likely also the freeze on quitting listed under 0.1.8.

## 0.1.8

### Added

- Touch controls for Sony v2 earbuds and headphones (not checked on a real device): what each earbud's touch sensor
  does, and which modes the noise control button cycles through, on the models that report them. A change shows
  only once the device reads it back, and one change is sent at a time. `dcx set <device> touch-sensor` and
  `dcx set <device> noise-control-cycle` do the same. Models that report only the limited form say Device Center
  does not read touch controls on them.

- Connected devices and the Bluetooth address on the Connection page. Sony headphones list the devices they are
  paired with, by the names they report, each marked Playing, Connected or Not connected; the list is read only.
  The address stays hidden until you press Show, is hidden again when you leave the page, and is never written to
  the log.

- Global shortcuts for three actions, on Linux, Windows and macOS (not checked on a real device): next listening mode,
  mute or unmute the headset microphone, and connect or disconnect headphones. They act on the Bluetooth headphones
  the system plays sound to; Connect, when sound plays to none, uses the headphones last connected through the app.
  On Linux the desktop chooses the keys in its own window (the `GlobalShortcuts` portal); on Windows and macOS
  Settings records them and the system accepts or refuses them. A notification says how each press ended, and says
  "Confirmed" only after the headphones, the sound system or the system confirmed it. A press whose target is not
  clear changes nothing and says so. Ringing, forgetting and other sensitive actions cannot be bound.

- `dcx shortcut next-mode`, `dcx shortcut mute` and `dcx shortcut connect`, on Linux, Windows and macOS (not
  checked on a real device): each does what the app's global shortcut does, for a desktop that offers apps none,
  where you bind the commands in its own keyboard settings; Settings › Shortcuts now names them there. Connect, when
  sound plays to no headphones, uses the headphones Device Center used last while it is running. Each prints
  "Confirmed" only after the headphones, the sound system or the system confirmed the change, and exits 1 when
  nothing changed and 3 when the change was not confirmed.

- Connection page with the sound codec, on Linux: the codec the headset uses for music (LDAC, AAC, SBC…), the ones
  both the headset and this computer offer, and a switch between them through PipeWire's WirePlumber. A switch shows
  only once the sound system reads the new codec back, and is refused during a call, when the link uses call quality.
  The headphones page's new Connection row names the codec. Windows and macOS choose the codec themselves and do not
  let apps read or change it, and the page says so.

- Connect and Disconnect on Windows and macOS, in the app and `dcx` (not checked on a real device). On macOS they
  open and close the device's Bluetooth link. Windows lets apps connect and disconnect only Bluetooth audio devices
  (through its audio driver), so headphones and earbuds work there and any other device says so and points to the
  Bluetooth settings. As on Linux, a device shows as connected or disconnected only when the system reports it. A
  connect or disconnect the system's privacy settings refuse now says "Device Center is not allowed to use
  Bluetooth" and how to try again.

- The tray menu mutes and unmutes each connected headset's microphone ("Mute microphone", "Unmute microphone"), changing
  only when the sound system confirms.

- Microphone page, on Linux, Windows and macOS. It shows whether the headset microphone is in use (call quality) and
  mutes it for apps on this computer. "Keep music quality" makes apps use another microphone, so the headset never
  drops to call quality: on Linux through WirePlumber (saved, for every headset), on macOS by switching the default
  input and putting the old one back. Windows has no way for an app to choose the microphone for other apps, and the
  page says so. Each switch moves only when the sound system reads the change back. Linux without WirePlumber
  (PulseAudio) says what is needed.

- Pause when an earbud comes out, on Linux and Windows. A Galaxy earbud taken out pauses the music that is playing
  on this computer, says so in a notification, and resumes it when the earbud goes back in, but only the players
  Device Center paused, and not one you used meanwhile. Both are switches on the new Ear Detection page. macOS has
  no public way for an app to pause other players, and the page says so. Sony headphones get their own "Pause when
  you take them off" switch under Controls, applied only when the headphones confirm it.

- Windows and macOS Bluetooth backends (not checked on a real device): device-center now lists paired devices,
  reads them and changes their settings on Windows (WinRT) and macOS (IOBluetooth), for every device on an RFCOMM
  link. **Windows and macOS are unverified until tested on hardware**; the owner's checks are in
  `docs/m3-hardware-checklist.md`. AirPods and Beats (L2CAP) and Edifier (Bluetooth LE) say why they cannot be
  read there. Adding a device stays Linux only; on macOS, Forget says to remove the device
  in System Settings. A device the system has not identified yet reads "not identified yet", never "not
  recognised" (`dcx --json` gives it `"identified": false`). If the system refuses Bluetooth (macOS privacy
  settings), the device's readings say so and how to retry. `dcx --log <level>` writes diagnostics (never
  addresses or names) to stderr, and on Windows `device-center --help` and `--version` print to the console.

- Tray icon, low-battery alerts and open at login, on Linux, Windows and macOS. The tray menu lists each connected headphones or earbuds
  with its battery and listening modes, Disconnect, Connect for devices that are not connected, and Open, Settings and
  Quit. With the tray on, closing the window keeps Device Center running there (said once, the first time). Alerts
  come at 20%, 10% and 5% per part, only from a current reading, and once per level until the part charges. Open at
  login writes an autostart entry that starts the app in the tray, and the switch shows what the system reports.
  All three can be turned off in Settings. A Linux desktop with no tray or no notification service is named as such.
  On Windows and macOS, closing to the tray hides the window. Low-battery alerts there come from the battery readings
  of devices on an RFCOMM link, which device-center now reads on both systems (not checked on a real device yet).

- Connect and Disconnect in the app. A lost or not-connected device has a Connect button on its card and its page;
  a connected one has a Disconnect row above Forget. The app waits for the operating system to report the change and
  says what happened: "Reconnecting…", "Could not connect", "Bluetooth is off", "Device Center cannot connect devices
  on this system", "did not disconnect" or "You disconnected it at 14:32". It never shows a device as connected
  before the system does. `dcx connect` and `dcx disconnect` now say when Bluetooth is off or there is no adapter.

- Xiaomi and Redmi earbuds, 32 models (not checked on a real device): `dcx status` shows battery and firmware, and on
  six models noise control, the equalizer preset, low latency or the touch gestures, as far as BudsLink's model files
  name them. On the Redmi Buds 6 Play, `dcx set <device> xiaomi …` changes the equalizer preset, low latency and the
  gestures, waiting for the earbuds to read the new value back. The app shows the battery and points at `dcx`.

- Apple AirPods and Beats, 30 models (not checked on a real device): `dcx status` shows the batteries and charging,
  and noise control on the models that have it. `dcx set <device> airpods
  noise-control …` sets off, noise cancelling or transparency, waiting for the device to report the new mode. The
  app shows the batteries and points at `dcx`. The link is a new kind for this app: an L2CAP channel (Linux).

- Edifier earbuds (the X5 Pro, listed as "Edifier headphones or earbuds"; not checked on a real device): `dcx status`
  shows the batteries, the firmware and noise control. `dcx set <device> edifier noise-control …` sets noise
  cancelling, ambient or off, waiting for the earbuds to report the new mode. The app shows the batteries and points
  at `dcx`. The link is a new kind for this app: GATT on the earbuds' second, LE address (Linux), looked for by LE
  discovery at most once per connection.

- Sennheiser, 6 models (not checked on a real device): `dcx status` shows the batteries, and on the Momentum 4
  Wireless noise cancelling, adaptive noise cancelling and anti-wind. `dcx set <device> sennheiser …` turns noise
  cancelling and adaptive noise cancelling on or off, waiting for the headset to read the new value back. The app
  shows the battery and points at `dcx`.


### Fixed

- A codec switch or a microphone change the sound system never answered left the page waiting for good. After 15
  seconds it now says the change was not confirmed and offers Try again. A change dropped because the app was
  behind now says so on the page, not only in the log.

### Known limitations

- Quitting has been seen to leave the app frozen on Linux. If that happens, end it from the system monitor or a
  terminal. A fix is planned.

### Safety

- Edifier earbuds are sent only four commands from a checked list, each in an observed X5 Pro log. Factory reset,
  rename, disconnect, power off, pairing and the power-off timers are refused (`docs/edifier-id-audit.md`).
- AirPods and Beats are sent only three packets from a checked list, each in both MagicPodsCore and librepods.
  Adaptive noise control, the specific features packet, conversational awareness changes and renaming are refused
  (`docs/airpods-id-audit.md`).
- Sennheiser devices are sent only eight commands from a checked list, each seen on a real device by a source other
  than BudsLink, and the link opens on the control service only. Ringing, paired-device changes, factory reset and the
  transparency level are refused (`docs/sennheiser-id-audit.md`).
- Xiaomi and Redmi earbuds are sent only commands from a checked list, each confirmed by a source other than
  BudsLink. Noise control is never changed (the command BudsLink sends was seen stored and not applied), and
  ringing, rebooting, firmware update and the serial number are refused (`docs/xiaomi-id-audit.md`).

## 0.1.7

### Added

- While the app runs, `dcx` list, status, watch, set, connect and disconnect go through it, so both can be used
  at once (Linux only, not checked on a real device). Both must be the same version. `dcx` from outside a
  Flatpak probably does not find the app inside it.
- Starting the app a second time brings its window to the front (Linux with X11, and macOS). When the window does
  not come to the front within a few seconds, a second one opens, as before. That is usual on Wayland, where a
  window cannot raise itself.
- `dcx list`, `dcx status` and `dcx watch` print JSON with `--json` (`docs/json.md`).
- `dcx connect <device>` and `dcx disconnect <device>` (Linux only, not checked on a real device). A change
  counts once the system reports it, and a disconnected device stays paired.
- OnePlus Buds 4 and Realme Buds Air 7, Air 7 Pro, Air 8, Wireless 3 and Wireless 5 ANC (not checked on a real
  device): `dcx status` shows battery, firmware and settings. Except on the Wireless 3, `dcx set <device> oppo …`
  changes noise control, the equalizer and switches such as game mode, as far as the model has them, waiting for
  the earbuds to confirm. The app shows the battery and points at `dcx`.
- Cambridge Audio Melomania A100 (not checked on a real device): `dcx status` shows battery and mono, and
  `dcx set <device> cambridge …` changes noise control and mono, waiting for the earbuds to confirm. They do not
  say which noise control mode is on. The app shows the battery and points at `dcx`.
- Google Pixel Buds, except the A-Series (not checked on a real device): `dcx status` shows battery, firmware,
  noise control, Volume EQ and the equalizer, and `dcx set <device> pixel …` changes the last three, waiting
  for the buds to confirm. The app shows the battery and points at `dcx`.
- Headphones and earbuds of any other maker that support Google Fast Pair (not checked on a real device):
  `dcx status` shows battery, firmware, model ID and noise control, as far as the device reports them.
  `dcx set <device> fast-pair noise-control off|transparency|adaptive|anc` changes noise control where the
  device offers it, waiting for the device to confirm. The app shows the battery and points at `dcx`.

### Safety

- Only programs of the same user can connect to the app, through a Unix socket; no network port is opened.
  Sensitive actions, such as forgetting a device, cannot be asked for that way.
- Over Google Fast Pair only two messages are ever sent: read noise control and set it. Ringing, audio
  switching and everything else are refused. When a device refuses a change, `dcx` says why
  (`docs/gfps-id-audit.md`).
- Pixel Buds are sent only requests from a checked list, each confirmed by a source other than BudsLink. Serial
  numbers, the wearer's sound exposure, audio switching and firmware update are never asked for
  (`docs/pixel-id-audit.md`).
- OnePlus and Realme earbuds are sent only commands from a checked list, each confirmed by a source other than
  BudsLink. Ringing, firmware update, unpairing and ear scans are refused (`docs/oppo-id-audit.md`).
- The Melomania A100 is sent only three commands, each confirmed by a source other than BudsLink
  (`docs/cambridge-id-audit.md`).

### Changed

- Licence: now AGPL-3.0-or-later, because some of the Sony and Nothing code ported from BudsLink traces through
  it to AGPL-3.0 projects (Gadgetbridge, ear-web and earctl). Releases up to 0.1.6 were labelled GPL-3.0-or-later.


### Fixed

- Linux: the window now has the ID its desktop file names, so the desktop can show the app's name and icon for it.
- The `.deb` now installs the libraries the app needs to start on X11.

## 0.1.6

### Added

- Seven Bose QuietComfort models (not checked on a real device): `dcx status` shows battery and firmware
  on all of them. On the QC Ultra Earbuds, QC35 and QC35 II, `dcx set <device> bose …` changes settings such
  as the mode or noise control, the equalizer, sidetone and voice prompts, waiting for the device to confirm.
  The app shows the battery and points at `dcx` for settings where there are any.
- Soundcore Liberty 4 NC in `dcx` (not checked on a real device): `dcx status` shows battery, firmware
  and settings, and `dcx set <device> soundcore …` changes noise control, the equalizer, touch controls
  and other settings, waiting for the earbuds to confirm. The app shows the earbuds with their battery
  and points at `dcx` for settings. The Liberty 5 Pro is recognised but not supported yet.
- Nothing and CMF earbuds, headphones and neckband in `dcx` (19 models, not checked on a real
  device): `dcx status` shows battery, firmware and settings, and `dcx set <device> nothing …`
  changes noise control, the equalizer preset, enhanced bass, low latency, in-ear detection,
  spatial audio, personalised noise cancelling and multipoint, waiting for the device to confirm.
  The app shows such a device with its battery and connection and points at `dcx` for settings.

### Safety

- Bose functions are sent only from a checked list, each confirmed by a source other than BudsLink. Factory
  reset, power off, firmware update, ringing and unpairing are refused. What a model refuses or ignores is off
  or read-only there, and `dcx` says why (`docs/bose-id-audit.md`).
- Soundcore commands are sent only from a checked list, each confirmed by a source other than BudsLink.
  Power off, deleting user data, ringing, unpairing and the volume limit are refused
  (`docs/soundcore-id-audit.md`).
- Nothing and CMF commands are sent only from a checked list, each confirmed by a source other than
  BudsLink. Factory reset, firmware update, test modes, ringing and unpairing are refused. Where
  sources disagree about a model, that feature is off or read-only there and `dcx` says why
  (`docs/nothing-id-audit.md`).


### Fixed

- Galaxy Buds Pro: a change the earbuds took was reported as "did not confirm". The app now accepts
  the earbuds' own acknowledgement, which names the setting and its value (from a recording of real
  earbuds), and an old status they resend after connecting no longer undoes a newer one.
- Galaxy Buds Pro: earbuds that had nothing to report for a minute were shown as "Not responding" with
  their controls off. They now count as connected until the Bluetooth link drops.
- A message about a change no longer touches the bottom edge of its card.

## 0.1.5

### Safety

- The app only sends Galaxy and Sony commands that are on a list of checked ones, each confirmed by
  a source other than BudsLink. Anything else, including factory reset, power off and test modes,
  is refused before a byte reaches the device (`docs/sony-id-audit.md`, `docs/galaxy-id-audit.md`).
- Turned off on newer Sony models (the WH-1000XM5 generation) until checked on real headphones:
  voice notifications, the equalizer on models that list a less common equalizer type, and noise
  control on models with only an ambient on/off setting. The app and `dcx` say why instead of
  showing a value.

### Changed

- Home and the sidebar group devices by whether the link is up now. Connected holds devices with
  a live link (also one that is not responding or has nothing read yet); Not connected holds
  Link lost first, then Reconnecting and Connecting, then Not connected. The head line lists
  only the non-zero parts ("1 connected · 1 link lost"), a group heading with no devices is
  not drawn, and Link lost and Reconnecting cards keep their dated values.
- A device whose link was lost, and one that is not connected, now have an "Open Bluetooth
  settings" button on its card, banner and page. It opens the system's Bluetooth panel
  (GNOME, KDE, Windows, macOS) without waiting for it, and says so if the panel cannot be
  opened. There is still no Connect button.
- First run: with no devices Home shows a heading, one line, an "Add device" button and the
  brands the app works with.
- A battery pill with no value is no longer drawn as an empty outline: an unknown earbud shows a
  muted "R —", an unknown case is left out of cards and the tray row, and every pill has a
  tooltip and an accessible name ("Case 82%", "Right battery not reported").
- The window can be resized. It opens at 1140 x 780 (or 90% of the monitor if that is smaller),
  shrinks to 720 x 560, and below 900 pt wide the sidebar becomes a narrow rail: Home, one
  battery ring per device (name and status on hover), Add and Settings. It has resize edges and
  corners of its own, and a double click on the top strip maximises it.
- The window buttons follow the OS: minimize, maximize and close on the right on Linux and
  Windows, traffic lights on the left on macOS.
- Keyboard focus is visible: every control shows a 2 pt ring in the focus colour when focus
  moves with Tab or the arrow keys (a mouse click shows none). Tab starts on Home; the window
  buttons are the last stops, so a stray Tab and Enter no longer closes the app.


### Fixed

- Stale, lost and warning text, the selected listening mode, primary and red buttons, the Home
  badge and secondary grey text now meet WCAG contrast (4.5:1 for text, 3:1 for large text and
  UI parts) in the light and dark themes. The orange, red and green fills stay for dots, bars,
  icons and tints; text uses new `orange-text`, `red-text` and `green-text` colours, and labels on
  a coloured fill use `on-tone`, `on-accent`, `on-status` and `on-orange`. A test computes the
  ratio of each pair from the theme.
- WH-1000XM4 listening mode: the "Wind Noise Reduction" segment no longer overlaps the selected
  pill. The four segments are equal cells that clip their own content, labels are one line (Noise
  Cancelling, Wind, Ambient, Off; the full name stays in the tooltip, the accessible name and
  the status line), and the icons are dropped when the window is narrow.

## 0.1.4

### Fixed (security)

- Changing the equalizer on Galaxy Buds sent an RF test-mode command instead of an equalizer
  change. On real Galaxy Buds Pro this renamed the earbuds "Buds_Pro_RF_Test" and dropped the
  connection. The equalizer id we took from BudsLink is Samsung's RF test-mode command (the real
  one is a different number). Equalizer changes on Galaxy Buds are turned off until the right
  one is checked on real earbuds: the app shows the presets as read-only with the reason, and
  `dcx set <device> eq-preset ...` refuses and says why. Reading the current equalizer still
  works. A new test fails if any request could send a test, power, reset, factory, debug, log or
  firmware-update command. An audit of every other Galaxy message id we send or read found no
  other id that disagrees with GalaxyBudsClient (`docs/galaxy-id-audit.md`).

### Changed

- Home is a little wider (760 pt, other screens stay 700 pt), so a card's three batteries fit on
  one row, even at 100%; in a narrower window they still start a second row inside the card.

## 0.1.3

### Added

- Skeleton loading: while a device's first reading is on its way (the link is connecting, or up
  for less than the 5 s reply deadline), its battery, listening mode, More rows, Galaxy earbud
  rows, sidebar row, Home card and the Add device scan and model check show a soft placeholder
  with one highlight sweeping across, instead of an empty or guessed value. Stale, unsupported,
  failed and never-read values never show it. After the deadline the old text ("not read from the
  device yet") returns. The app asks for frames only while a placeholder is on screen.

- Reconnect check: after 60 s with no frame from a connected device, the session asks its status
  once. With no frame within 5 s more, the device shows "Not responding…" (app) or "not responding (no
  reply since HH:MM:SS)" (`dcx list`, `status`, `watch`) and its readings are stale as of its last
  frame, instead of "synced N min ago" as if current. Any frame clears it. Sony (v1 and v2) and
  Galaxy Buds Pro. The Home alert says "stopped responding" and "Waiting for the device", not that
  the link was lost or reconnects.

- Settings > General > Appearance: System (follows the desktop, the default), Light or Dark. It
  applies at once and is kept in a small `settings` file in the app's data directory, read before
  the window first draws. A missing, unreadable or unrecognised value means System. When the
  desktop does not report a light or dark style, System draws the dark theme.

### Changed

- Home: a device that is not connected shows its status line only, no empty battery bars.


### Fixed

- Layout: battery pills that do not fit a Home card or the device page start a second row instead
  of running past the card's edge; the freshness capsule wraps inside its box and always keeps the
  time; long device names in the title and back capsules end in "…" with the full name on hover;
  dialogs scroll in a short window and keep their buttons in view; the settings button no longer
  draws a wedge at 125% and 150% scale.

## 0.1.2

The command-line tool is now `dcx`, not `dc`.

### Changed

- The CLI binary is renamed from `dc` to `dcx`. `dc` clashed with the system calculator on Linux
  (Debian and Ubuntu package `dc`, `/usr/bin/dc`) and on macOS (`/usr/bin/dc`), and it blocked the
  0.1.1 `.deb` from installing. The `.deb`, `.dmg`, `.exe` installer and archives now ship `dcx`
  (`dcx.exe` on Windows). Commands and options are unchanged: `dcx list`, `dcx status`, `dcx set`,
  `dcx watch`, `dcx record`, `dcx scan`, `dcx pair`. The crate is still `dc-cli`.
- The app's "use the CLI" notices and the pairing copy name `dcx`.

## 0.1.1

Installers: .deb for Debian/Ubuntu, .dmg for macOS, .exe for Windows; Windows and macOS builds
cannot reach Bluetooth devices yet.

### Added

- Release installers, built by the release workflow for each target:
  - Linux (x86_64, aarch64): `device-center_<version>_<arch>.deb`, which installs `device-center`
    and `dc` to `/usr/bin`, a desktop entry and the app icon. The `.tar.gz` archives stay.
  - macOS (Apple silicon and Intel): a `.dmg` with `Device Center.app` (signed ad hoc, not
    notarized) and the `dc` command-line tool next to it, plus a `.tar.gz`.
  - Windows (x86_64): an Inno Setup `-setup.exe` that installs for the current user, plus a `.zip`.
- An app icon (a headphone glyph), used by the installers.
- Every archive and installer carries the licences, `SOURCE` and the third-party licence texts.
  For crates that ship no licence text in their package (some macOS and Windows dependencies),
  the upstream licence files are recorded in `packaging/third-party/` with where they came from.

### Known limits

- Windows and macOS builds open, but cannot reach Bluetooth devices yet: the app shows "device-center
  could not start: device-center reaches Bluetooth devices only on Linux so far", and `dc` prints
  the same error. Windows and macOS support is in progress. Linux is unchanged from 0.1.0.
- Nothing is code-signed with a certificate or notarized, so macOS Gatekeeper and Windows
  SmartScreen warn on first launch.

## 0.1.0

First release. Linux only, over BlueZ. The app has full settings for Sony headphones and earbuds
that speak Sony protocol v1 and for the Samsung Galaxy Buds Pro. Galaxy support has not been tried
on real Galaxy hardware.

### Added

- `device-center`, the desktop app (egui):
  - Home: a card per paired device, and a "Needs attention" list.
  - A headphones page: battery levels, the link state and "Listening mode" (the modes the model
    reports, such as noise cancelling, ambient sound, wind noise reduction and off), with a
    "More" list that opens four pages:
    - Sound: equalizer preset (five presets are offered), six sliders (Clear Bass and five
      bands), and DSEE.
    - Controls: Speak-to-Chat on or off.
    - Battery: auto power off, switched between "when taken off" and off.
    - About: model and firmware.
    A page shows only the settings the model has.
  - Forget This Device, after a confirmation that names the device.
  - Settings, which for now only states the privacy facts of this build.
  - Follows the system light or dark theme.
- `dc`, the command line: `list`, `status`, `set` (mode, eq, eq-bands, speak-to-chat,
  speak-to-chat-config, dsee, pause-when-taken-off, auto-power-off, voice-notifications, and
  `galaxy` for the Galaxy Buds Pro settings), `watch` and `record`.
- Samsung Galaxy Buds Pro in the app. This is the only Galaxy model with controls:
  - Device page: the battery of each earbud and the case, whether each earbud is in the ear, in the
    case or out of the case, and the noise control mode (noise cancelling, ambient sound or off)
    with its level. A "More" list opens five pages:
    - Noise Control: voice detection on or off and how long it waits (5, 10 or 15 seconds), and
      noise control with one earbud.
    - Ambient Sound: custom ambient sound (the switch, left and right volume, tone) and sidetone.
    - Sound: six equalizer presets (Off (flat), Bass boost, Soft, Dynamic, Clear, Treble boost)
      and the left to right balance.
    - Controls & Gestures: the touch panel switches, what touch and hold does on each earbud, and
      which noise control modes the touch and hold cycle steps through. A cycle with no mode left
      on one earbud is refused before anything is sent.
    - About: model and firmware.
  - Forget This Device, after a confirmation that names the device and the part ("Whole device").
  - Every setting follows the same rule as the Sony pages: a change counts only when the earbuds
    confirm it, a change that is not confirmed says so and shows the value the earbuds still
    report, and every control is off while the earbuds are not connected. A value that is not
    reported is shown as "—" with the reason.
  - While another change waits for the earbuds, "Try again" on a failed mode change is off. After
    a reconnect, until the earbuds report their mode again, the mode line says "Last known mode.
    Waiting for the earbuds to report it." (#64)
- The other 12 Galaxy models are recognised and no more: Galaxy Buds, Buds+, Buds Live, Buds Core,
  Buds FE, Buds2, Buds2 Pro, Buds3, Buds3 Pro, Buds3 FE, Buds4 and Buds4 Pro. Their device page
  says "<model> support is not ported yet", shows no setting and offers only Forget This Device.
  They pair and play as normal audio devices.
- Galaxy Buds Pro on Home and in the sidebar: a card and a row with the battery and the noise
  control mode, or a short note in place of the mode when it is not available ("Control channel
  in use", "Connecting…", "Not read yet", "Unrecognised mode"), and entries in "Needs attention" for a lost connection, a control channel used by another app,
  an earbud at 15% or less, and a change the earbuds did not confirm. A case that does not report
  its battery is not an alert. A recognised model that has no controls reads "Not supported yet".
  (#48)
- Adding a device from the app, on Linux only. "Add device" scans for nearby Bluetooth devices and
  lists them with a guess at the model from the name ("Likely Galaxy Buds Pro", "Not recognised").
  By default only devices that look like audio devices are listed; "Show all nearby" lists the
  rest. Before anything is paired the app shows a confirmation that names the device, the model
  (a guess from the name), what controls it would get, the part ("Whole device") and the effect
  (pairs it with this computer, marks it trusted and connects it; you can unpair it later). Then:
  - It asks for the code the device needs: compare the code, type the code, or type the code
    shown on the device.
  - It stops by itself after 60 seconds. Cancelling, or leaving the page, stops the attempt and
    removes anything half-paired.
  - After pairing it checks the model the device reports, and says "Recognised as <model>", that
    the model is not one it supports, or, after 15 seconds, that the device did not report its
    model. A guess from the name is never shown as the confirmed model.
  - A Sony WH-1000XM5 or other protocol v2 model is recognised, and its settings are in `dc` for
    now. A Galaxy model without controls is paired as a normal audio device.
  - If Bluetooth is off, there is no adapter, or the Bluetooth service does not answer, the page
    says so instead of an empty list. On Windows and macOS it says "Adding devices is not
    available on this system yet. Pair it in the system Bluetooth settings; it then appears in
    the sidebar." (#59)
  - A device that paired but did not connect is shown as paired with "Not connected yet. Connect
    it from your system's Bluetooth settings.", and no model check is awaited. A pairing the
    system does not confirm in time is never reported as paired. (#62, #65)
  - "Try again" pairs again only a device the scan still sees; otherwise the page says the device
    is not seen nearby any more and to put it in pairing mode. A passkey typed with its space
    ("482 915") is accepted. If Bluetooth discovery is stuck, the page says to restart Device
    Center instead of saying the Bluetooth service is not running. (#65)
- `dc scan` and `dc pair`, on Linux only. `dc scan` lists nearby devices for `--seconds` (10 by
  default, 1 to 600) or until Ctrl-C, one line each with a short id (for example `a1b2c3d4`), the name and
  the model guess; `--all` includes devices that do not look like audio devices. `dc pair <id or
  name>` prints the same confirmation as the app (Device, Model, Controls, Part, Effect) and asks
  "[y/N]" before it pairs anything. It needs a terminal: without one it refuses and pairs
  nothing. It handles the same code prompts and the same 60 second limit as the app, and ends with
  the model check. Exit status is 0 when paired, 1 when pairing failed and 2 when it was refused
  or you answered no. (#53) A device that paired but did not connect ends right away with "Not
  connected yet" and no model check; a passkey typed with its space is accepted; a stuck
  discovery says to restart Device Center. (#63)
- Device values are shown with how fresh they are. Unknown is shown as unknown, and a
  disconnected device never shows its last values as live.
- A setting counts as changed only when the device confirms it; the app and `dc set` wait for the
  confirmation and report it when it does not come.
- Local only: no network access, no account, no telemetry.

### Known limitations

- Linux only. The Bluetooth backend is BlueZ over D-Bus, so BlueZ must be running. Windows and
  macOS have no Bluetooth backend yet and are not part of this release.
- The app shows settings for Sony protocol v1 and the Galaxy Buds Pro only. `dc` also runs Sony
  protocol v2 models (for example WH-1000XM5), untested on hardware. The app lists a v2 device with
  its battery and connection but says its settings are not in the app yet (use `dc`), because the
  approved mock has no v2 screens. Every other brand is not supported yet, even though some of
  them show up in `dc list` as "not recognised".
- Galaxy Buds Pro controls have not been tried on a real Galaxy device. They run on frames derived
  from BudsLink and on recordings made for tests, so expect wrong or missing values. The Buds Pro
  may not confirm a change the way the code expects; if it does not, the change shows as "not
  confirmed". Nothing about Galaxy is marked Verified.
- Only the Galaxy Buds Pro has controls. The other 12 Galaxy models are recognised by name and
  service, and nothing else: no reading and no setting, in the app or in `dc`.
- Galaxy details that are not shown or not done yet:
  - The device page has no charging mark, because the Buds Pro's battery and wear frames carry no
    charging state. Firmware may stay "not reported yet" until the earbuds send it.
  - The Buds Pro has no Adaptive mode. If the earbuds report it, or a value Device Center does not
    know, the page says so and selects no mode.
  - The link banners have no Reconnect, Stop or Connect buttons. The app connects from the device
    list.
  - The tray has no Galaxy rows, because the app has no tray yet.
  - Nothing is remembered between runs. A Galaxy device that is not connected when the app starts
    shows no values.
- Pairing in the app is Linux and BlueZ only. On other platforms the Add device page says adding
  devices is not available on this system yet. The pairing screens are interim wording in places
  (for example the errors for another pairing in progress, a device that is already paired and a
  Bluetooth error), and the failure tips for a Sony WH-1000XM4 are the general ones. Pairing has
  been tested against a scripted radio only, not against real Galaxy or Sony devices on every
  prompt BlueZ can show. A device that is paired but not yet listed in the sidebar, or paired but
  not connected, is said so in the success page instead of claiming a connection; the failure page
  for "already paired" or another pairing in progress still draws a "Not paired" capsule and a
  pairing-mode tip under its message.
- `dc scan` and `dc pair` are Linux only, and `dc pair` needs a terminal.
- Nothing is marked Verified on hardware. The target model is the Sony WH-1000XM4; its hardware
  check is still open, so expect rough edges.
- Only one program can hold the headphones' control channel. Another app or daemon that holds it
  (for example `sonyd`) makes the headphones show as busy until you stop it.
- The app has no tray icon, no start at login and no alerts. It cannot yet change the other
  Speak-to-Chat options, pause when taken off or voice notifications, and it cannot change a
  timed auto power off (5 minutes to 3 hours); use `dc set` for those.
  Equalizer presets beyond the five the Sound page offers are shown by name but not selectable
  there.
- The sidebar Search box is drawn but does nothing yet.
- The Sony headphones page has no Connection row and shows no touch and hold, Quick Attention,
  codec, multipoint or paired-host settings.
- The frosted glass blur behind the page title and the freshness label is not drawn (they are
  tinted, not blurred), and digits are not tabular.
- Prebuilt binaries are not signed, and there is no automatic update.
- The window is drawn with wgpu, so it needs a working Vulkan or OpenGL driver.
- The prebuilt binaries leave out the `--replay` option (running on recorded sessions), which is
  for tests and development.
