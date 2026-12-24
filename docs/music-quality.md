# Bad sound when an app uses the microphone of a Bluetooth headset

## What happens

You listen to music on Bluetooth headphones. A meeting, a game or a browser tab opens the microphone, and the music turns dull and thin, like a
phone call. When the app lets go of the microphone, the sound is good again.

Nothing is broken. A Bluetooth headset has one way to play music well, without a microphone (A2DP), and another for calls, with the microphone and much
less sound (the hands-free profile). It uses one at a time, so the microphone costs the music. The app that opened it often does not say so.

## What helps

Let apps use another microphone: the laptop's own, a webcam's, a USB one. Then the headset stays on music.

In Device Center this is **Keep music quality**, on the page of your headphones. While the sound is in call quality, the page, the card on Home and the
tray's menu say so and have the button. In a terminal: `dcx music show`, `dcx music on`, `dcx music off`.

People then hear you through the other microphone, so sit near it. **If the computer has no other microphone, apps hear nothing from you.** Device Center
asks before it does that, and tells you when the other microphone is unplugged later.

It changes this computer only, not a phone connected to the same headset.

## What Device Center does

| System | Turning it on | Lasts | Turning it off |
|---|---|---|---|
| Linux with WirePlumber 0.5 or later | turns off WirePlumber's `bluetooth.autoswitch-to-headset-profile`, and puts a headset that is in call quality back on its music profile | until you turn it off; WirePlumber keeps it, also with Device Center closed | turns the setting on again |
| Linux with PulseAudio or an older WirePlumber | nothing: the switch is not there | | |
| macOS | makes another microphone the default input, the built-in one first | until you turn it off; it works while Device Center is running, also after a restart of the Mac | makes the input it replaced the default again, unless you chose another one meanwhile |
| Windows | nothing: Windows does not let an app choose the microphone for other apps | | |

- **You choose the headset's microphone by hand.** On a Mac that turns Keep music quality off: it is your choice. On Linux the headset goes to call
  quality while the switch stays on; the page says so and has the button "Back to music quality".
- **An app chose the headset itself** and not the default microphone (a Mac): only that app can change it. Choose another microphone in the app.
- **Two headsets:** it counts for both. The other headset is never taken as "another microphone", nor is an empty microphone socket (Linux) or an input
  made by a program (a Mac), which may hear only silence.

## By hand, without Device Center

Linux with WirePlumber 0.5:

```sh
wpctl settings --save bluetooth.autoswitch-to-headset-profile false   # on
wpctl settings --save bluetooth.autoswitch-to-headset-profile true    # off again
```

Do it while no app uses the microphone. Otherwise the headset stays in call quality, and you have to choose its music profile in the sound settings too.

macOS: System Settings, Sound, Input: choose another microphone. macOS may choose the headset again when it connects.

### Windows

Settings > System > Sound > Input lists your microphones. (Microsoft, "How to set up and test microphones in Windows",
https://support.microsoft.com/en-us/windows/hardware/drivers/how-to-set-up-and-test-microphones-in-windows, read 2026-12-24 as a search engine shows it;
the page itself could not be opened from where this was written.) We found no Microsoft page we could read on keeping the music quality of a headset, so
we give no steps for that.

## How it was checked

2026-12-24, PipeWire 1.6.8 and WirePlumber 0.5.17 (Ubuntu 26.10's packages), run headless with a stand-in for BlueZ on a private bus: made-up headsets
with A2DP and the hands-free profile, no radio and no sound. **No real headset, Mac or Windows computer was used.**

- Recording with `pw-record` moved the headset to `headset-head-unit`, and it went back 2 s after the end.
- With the setting turned off *while* recording, WirePlumber left the headset in `headset-head-unit` for good: also after the recording ended, and after
  the setting was turned on again. Its script (`device/autoswitch-bluetooth-profile.lua`, `evaluateAutoswitch`) removes the hook that restores the
  profile together with the one that switches it. This is why Device Center puts the music profile back itself.
- After `wpctl set-profile` the device's `Profile` was sometimes one change behind, for as long as we waited, while the audio nodes'
  `api.bluez5.profile` was right each time. Device Center reads the nodes first.
- `dcx music on` during a recording: the headset was back on its music profile, and `pw-record`, still running, was linked to the other microphone
  within a second. `dcx music off` during the same recording linked it to the headset again, in call quality, and that ended with the recording.
- With two headsets, one set to its call profile by hand while music quality was kept: `dcx music show` said so, and `dcx music on` put it back.
- The setting stayed off over a reconnect of the headset and a restart of WirePlumber.
- While WirePlumber was down its settings were missing. That is now "The sound system did not answer", not "This computer uses PulseAudio".

On macOS call quality is read as "an app records from the headset's input", on Windows as "its capture endpoint has an active session". Both are the
sound system's own reading of the microphone; the quality itself is what a Bluetooth Classic headset does then. A headset on LE Audio may sound better.
