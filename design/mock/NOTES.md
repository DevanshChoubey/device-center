# Mock notes

`index.html` is the design contract for `dc-app` (rules F6, F7). One self-contained file with no
network requests: open it from disk in any browser. All device names and readings are fictional;
model names appear only as compatibility labels. Device drawings and icons are our own line art.

**Status: approved 2026-11-29.** Changes to any screen start here (rule F7).

Look (second pass, after "doesn't look modern" feedback on the flat first draft): Liquid Glass
era desktop app. Content is colour, chrome is glass. Each device has its own tone (Studio Cans
indigo, Commute Buds violet, Run Watch amber, Gym Buds teal, Field Mic steel) used for its stage,
card, sidebar chip and the selected listening mode; a device that is not live drops to grey. The
sidebar, back button, title, tray and dialogs float as translucent panels over a coloured desktop.
Battery is large light numerals with a thin bar per part. Dark is the default; light is a full
theme. Fonts: Inter (variable, `fonts/`), embedded the same way in the app. Digits use Inter's default
proportional figures, matching the app.

Layout: follows Apple's AirPods settings pattern (device as a top-level entry, a header with
name and battery per part, the one most-used control on the first screen, everything else in a few
grouped menus, and quick access from the menu bar / tray). Where it goes beyond that pattern: a
disconnected or dropped device stays visible with when it was last seen, and its values are never
shown as current (rule A2).

The dark panel in the bottom left ("Mock states") is not part of the app. It switches the states
every screen must draw: light/dark, live / snapshot / link dropped / reconnecting, battery unknown,
charging or low, how the device answers writes (confirms, confirms slowly, never confirms), and
watch syncing or a feature the model lacks, and the window material.

**Window material.** "Linux, no desktop blur" (Window material control) draws the window on the
solid background GNOME gives it when it cannot blur the desktop: #fafafb in light, #242424 in dark.
The tray popover and dialogs go solid too. The backdrop blur is off on the window, sidebar, tray,
dialog and scrim only; the back button, the page title pill (scrolled and sub-page) and the hero
freshness line (`.back`, `.main-title`, `.hero .fresh`) keep theirs, as the mock's CSS has it (the CSS is what the
owner saw and approved, so it wins over the earlier "every blur is off" wording; the mock-only
menu bar behind the tray keeps its blur too). Layout, tone,
glass sidebar tint and colours are otherwise unchanged. Works in both themes. Every screen must draw
both materials.

**Wind (WH-1000XM4).** Wind added to the XM4 listening control, owner, 2026-11-30. Four segments share the width evenly; the tray popover drops the segment icons when a device has four modes.

Tray pending segment: dashed outline, no spinner, controller ruling 2026-11-30

**Auto power off (WH-1000XM4).** The XM4 has pause / power off when taken off, an on/off switch
with no duration (upstream BudsLink v1 never reads one). Shown on Battery as a switch and on the
Headphones page as "Auto power off: On". No mock device has a timed power off, so the mock has no
duration picker; add one only for a model that really has a timer.

Sidebar: Home carries an orange badge with the number of Needs attention items. Each device row has
its icon in a tone chip inside a battery ring (lowest known part; green, orange at 30% or less, red
at 15% or less; dashed when nothing is reported; grey when not live; a green bolt while charging),
the name, and one status line: "61% · Ambient Sound", "Link lost at 14:29" in orange, or "Last seen
…" for not-connected devices (never a percentage that looks current). Footer: an Add device capsule
and a round Settings button.

## Surfaces

| Surface | How to reach it | What it shows |
| --- | --- | --- |
| Tray / menu-bar popover | Right of the window (headphone icon in the fake menu bar toggles it) | Each connected device: battery per part, freshness, one-click listening mode; not-connected devices with Connect |
| Home | Sidebar > Home | Needs attention (low battery, link lost, unconfirmed change, unreported reading), connected and not-connected device cards |
| Headphones page | Sidebar > Studio Cans | Header with battery and freshness, listening mode (Noise Cancelling / Wind Noise Reduction / Ambient / Off, ambient level, focus on voice), More: Sound, Controls & Gestures, Battery, Connection, About; Forget |
| Earbuds page | Sidebar > Commute Buds | Left / right / case battery (case not reported), ear state, listening mode, Ear Detection, Find My Buds (confirmed, hearing warning) |
| Watch page | Sidebar > Run Watch | Steps, heart rate, sleep with sync time; health data stays on this computer; Notifications opt-in per category; Health & Activity export/delete; Find My Watch |
| Not-connected device | Sidebar > Gym Buds | Dimmed header, last-seen banner with Connect, last known values, controls off |
| Device without controls | Sidebar > Field Mic | Says plainly there are no controls for this model and where its battery comes from |
| Sub pages | Any row in More | Sound (EQ preset, 5 bands, Clear Bass, DSEE), Controls, Battery, Connection, About, Ear detection, Notifications, Health |
| Add device | Sidebar footer | Nearby devices while scanning, supported or audio-only |
| Settings | Sidebar footer or tray | Appearance (System / Light / Dark; System follows the desktop and is the default), tray, login, low-battery alerts, privacy (no network, update check off, log hides addresses) |
| Confirmations | Find My Buds, Find My Watch, Forget | Device, model, part and effect named before acting (rule A4) |

## Behaviour the mock demonstrates

- A listening-mode change shows as pending (dashed outline, spinner, "Waiting for … to confirm")
  until the device confirms it. With "Never confirms", it fails with "Still on …" and Try again,
  and Home lists it under Needs attention (rule A5).
- Unknown battery shows "—" with "not reported", never 0% (rule A1).
- Link dropped: orange freshness line, banner, grey battery, controls disabled (rule A2).
- Not responding (a connected device that stopped answering; "Not responding" in the Link control):
  after 60 s with no frame from a connected device the app asks it its status once; with no reply
  within 5 s the screen leaves "Connected · last read 14 min ago" and draws what Reconnecting
  draws, worded "Not responding…" (capsule "Not responding… · values from 14:29" on the device
  screen and the Home card, the banner "Not responding… Values below are from 14:29.", the sidebar
  line "Not responding…", values dated from the device's last frame, controls off). Any frame from
  the device clears it. The Home alert says it too, because nothing reconnects and the link is not
  lost: "Studio Cans stopped responding at 14:29", "Not responding. Waiting for the device."
  Approved under the owner's 2026-12-01 "Yes go ahead" for the reconnect check, by controller
  ruling (alert copy, in place of "Reconnecting automatically"). The capsule, banner and sidebar
  wording changed from "Reconnecting…" to "Not responding…" on 2026-12-01, approved by the owner
  ("Yes, change it"). A real reconnect (a lost link being re-established) and a connection attempt
  over values from an earlier link keep "Reconnecting…".

## Galaxy Buds Pro and in-app pairing (proposed, pending owner approval, 2026-11-30)

Spec: `docs/superpowers/specs/2026-11-30-galaxy-gui-and-pairing-design.md`. Screenshots of every
new state, both themes: `design/mock/review/<state>.<theme>.png`.

- New device "Galaxy Buds Pro" (panel section "Galaxy Buds Pro (proposed)"): page, sub pages
  Noise Control, Sound, Ambient Sound, Controls & Gestures, About; link, wear, readings, model
  and paired switches.
- Add device is now clickable (panel section "Add device (proposed)", 18 states): scan, nothing
  found, Bluetooth off, no adapter, service unavailable, confirm (Galaxy, audio only), pairing,
  three passkey prompts, success, timed out, rejected, not reached (Galaxy, Sony XM5, other),
  cancelled.
- Changes to existing screens are listed in section 3 of the spec.
- URL hash presets for review, e.g. `#view=add&add=fail-timeout&theme=light`.

## Skeleton loading (approved by the owner 2026-12-01: "looks good")

Owner request (2026-12-01): "for loading please do use skeleton shimmering one that looks really
cool in our whole app". A shimmer means **a read is in flight right now**, nothing else (rule A1).

**Look.** Shapes match the real layout they stand in for (battery number and bar, mode strip,
settings-row subtitles, about value, nav ring and status line, Home card, tray row, Add-device
row). Base is `--fill-2`, highlight is `--glass-hi`: no new colours, both themes. One soft
diagonal highlight (105 degrees) sweeps left to right in about 1.7 s (sweep 1.3 s, then a short
rest) across the whole screen on **one shared clock**: every skeleton shows the slice of the same
band that falls on it, so the sidebar, page and tray light up in step (nothing runs on its own
phase). Text alternative on every block: `aria-busy="true"` plus a visually hidden label ("Not
read yet", "Battery: not read yet", "Searching for nearby devices"). The visible words stay too:
the "Connecting…" capsule and banner.

**Where a skeleton appears** (each with how to reach it in the mock panel):

| Place | Skeleton | Mock state |
| --- | --- | --- |
| Galaxy / Sony page hero | battery number and bar per part (label "Left", "Right", "Case" stays) | Headphones link or Galaxy link: Connecting |
| Listening mode group | the mode strip and its status line | same |
| More rows | each row's subtitle (title and icon stay; row is not a link until read) | same |
| Galaxy Earbuds group | left and right wear state | Galaxy link: Connecting |
| About, Firmware row | value ("Model" is known from pairing and stays) | Galaxy link: Connecting |
| About, Firmware row, connected but not sent yet | value, with the existing note kept | Galaxy readings: Firmware not reported yet, then Galaxy sub page About |
| Sidebar | battery ring (grey ring placeholder), percentage; "Connecting…" text stays | Connecting |
| Home card | mode line, mini battery per part; "Connecting…" freshness text stays | Connecting |
| Tray popover | mini battery per part and the mode strip | Connecting |
| Add device, scan | one extra placeholder row under the found devices while scanning continues | Add device: Scanning, devices found / all nearby |
| Add device, first seconds | three placeholder rows before anything answered | Add device: Scanning, first seconds (shimmer) |
| Add device, Paired, checking the model | the model line under the name | Add device: Paired, checking the model |

**Where it deliberately does NOT appear.**

- **Stale values** (Link lost, Reconnecting, Not responding, Snapshot): the values keep showing
  with "values from 14:29" or "last read 2 min ago". A skeleton never covers a stale value.
- **Unsupported** ("Not supported yet", "not on this model", "Not reported by this firmware"),
  **errors** ("The earbuds did not answer", out of range, unrecognised value) and **"Another app
  has the control channel"**: plain text and "—", no shimmer.
- **Busy device** (control channel in use): red banner, no shimmer.
- **Pending write** (tap on a mode, switch or slider, "Waiting for … to confirm"): keeps the
  existing pending treatment (dashed outline, spinner). No skeleton over controls after a tap (rule A5).
- **Disconnected, nothing read** ("Not connected · not read yet", battery "—", "not read yet"):
  static text. No endless shimmer. It becomes a skeleton only when a connect attempt starts
  ("Connecting…").
- **Watch "Syncing…"**: the last values stay visible with their sync time. Not a skeleton.
- **Names and models** that the OS already gave us (hero name, model, device names): shown as
  text. The hero name line is never a skeleton for a paired device.
- Dialogs, Settings, Forget and other controls that need no read.

**Ends.** A skeleton ends on the first reply (value) or on a typed result: the connect timeout
turns "Connecting…" into the error state, and a reading the device never sends turns into
"Not reported". It never shimmers without a deadline.

**Reduced motion.** With `prefers-reduced-motion: reduce` (mock panel: Shimmer motion > Reduced
motion) the skeletons are the still base shapes: no sweep, no animation, no cost. Layout, labels
and screen-reader text are identical.

**Cost note for the Rust build.** egui repaints only on demand, so the screen will animate only
while a skeleton is on screen: while at least one skeleton is drawn, call
`ctx.request_repaint_after` at about 16-33 ms; the shared sweep position is one value from one
clock (time modulo 1.7 s), read by every skeleton in that frame. When no skeleton is on screen,
stop requesting repaints (idle cost returns to zero). With reduced motion, request none. The
repaint request never blocks the UI thread and no read waits on it.

Review aids (mock only): `#motion=reduced`, `#skt=0.45` freezes the sweep for screenshots.

## Home card of a device that is not connected (owner-approved 2026-12-01)

Owner, 2026-12-01: "when not connected just show not connected not the various LR battery empty
bars". A Home card of a not-connected device (link `off`) draws no battery bars: only the name and
the status line ("Not connected", or "Last seen ..." where the card has it). Connected, connecting,
stale and not-responding cards keep their bars. Never a skeleton here. The sidebar row is unchanged.
Mock: `card()` in `pageHome` skips `mini(d)` when `d.link === "off"` (index.html:718).

## Home column is wider than the other pages (decided by the controller on the owner's delegation, 2026-12-01)

Three battery pills at the mock's 12 px gap need about 247 pt even at 100/100/100, and the card's
text column in a 700 px page is about 222 pt, so every three-battery card wrapped to a second row.
Home alone now has `.content-inner.home { max-width: 760px }` (index.html:157; `render()` toggles
the class). Device pages, Settings, Add and the sub pages keep 700 px. Below that width the cards
shrink and the pills wrap as before.

## Galaxy Sound: equalizer read-only (galaxy-rf-hotfix, controller ruling 2026-12-01)

BudsLink's equalizer id for Galaxy Buds is Samsung's RF test command, so equalizer changes are
turned off. On the Galaxy Sound page the six presets are drawn disabled (they still show the
device's reading), a click does nothing, and the line under them always starts with "Equalizer
changes are turned off in this version while a safety fix is checked." followed by any read-status
text (the earbuds did not answer, unrecognised value). The equalizer has no pending or failed
state any more. Balance is the only writable control on the page. Restore the old behaviour only
after the equalizer id and payload are checked on real hardware.
