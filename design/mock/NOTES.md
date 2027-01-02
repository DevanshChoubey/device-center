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

**Wind (WH-1000XM4).** Wind added to the XM4 listening control, owner, 2026-11-30. Four segments share the width evenly; the tray popover drops the segment icons when a device has four modes. UX review P0-7 (proposed, controller ruling 2026-12-01): with four modes the main strip uses the short labels "Noise Cancelling", "Wind", "Ambient", "Off"; the full name ("Wind Noise Reduction", "Ambient Sound") stays in the tooltip, the accessible name and the status line under the strip. See "UX review P0" below.

Tray pending segment: dashed outline, no spinner, controller ruling 2026-11-30

**Auto power off (WH-1000XM4).** The XM4 has pause / power off when taken off, an on/off switch
with no duration (upstream BudsLink v1 never reads one). Shown on Battery as a switch and on the
Headphones page as "Auto power off: On". No mock device has a timed power off, so the mock has no
duration picker; add one only for a model that really has a timer.

**Auto power off by a timer (WH-1000XM3, WH-XB900N; G150, approved 2026-12-22 by the coordinator, under the owner's delegation).** Scenes `power-timer`,
`power-timer-wait`, `power-timer-failed`. Battery keeps its title and footnote; the switch becomes the page kit's chips "Off",
"5 minutes", "30 minutes", "1 hour", "3 hours", with the kit's waiting and "did not confirm" lines. There is no "when taken off":
these headphones have no wear sensor. No new words.

Sidebar: the bell beside Search carries an orange badge with the number of things that need attention ("Notifications button"). Each device row has
its icon in a tone chip inside a battery ring (lowest known part; green, orange at 30% or less, red
at 15% or less; dashed when nothing is reported; grey when not live; a green bolt while charging),
the name, and one status line: "61% · Ambient Sound", "Link lost at 14:29" in orange, or "Last seen
…" for not-connected devices (never a percentage that looks current). Footer: an Add device capsule
and a round Settings button.

**Sidebar groups (UX review P0-2, proposed, controller ruling 2026-12-01; replaces "only `off` leaves
Connected").** Devices are grouped by whether the link is up now. **Connected:** Live, Snapshot,
Syncing, Earlier, NoValues, Busy, Not responding, audio only. **Not connected:** Not connected,
Connecting, Reconnecting, Link lost; sorted Link lost first, then Reconnecting and Connecting, then
Not connected. Lost and Reconnecting rows (and cards) keep their dated values and bars; only a plain
Not connected card drops its bars (the owner's 2026-12-01 ruling above is unchanged). Not responding
stays in Connected because the link is up. A group heading with no devices is not drawn, and its count
follows the group. The Home head line lists only non-zero parts and counts a device once, for example
"4 connected · 1 link lost · 1 not connected", "2 connected", or "3 connected (1 not responding)";
never "0 not connected". Mock: `linkUp()`, `groups()` and `headLine()` in `index.html`; the sidebar,
Home and tray all use them.

## Surfaces

| Surface | How to reach it | What it shows |
| --- | --- | --- |
| Tray / menu-bar popover | Right of the window (headphone icon in the fake menu bar toggles it) | Each connected device: battery per part, freshness, one-click listening mode; not-connected devices (and link-lost ones, with their dated values) with Open Bluetooth settings, no Connect yet (gap G6) |
| Home | Sidebar > Home | Connected and Not connected device cards grouped by link (see Sidebar groups); with no devices, the first-run state |
| Headphones page | Sidebar > Studio Cans | Header with battery and freshness, listening mode (Noise Cancelling / Wind / Ambient / Off, full names in the tooltip, ambient level, focus on voice), More: Sound, Controls & Gestures, Battery, Connection, About; Forget |
| Earbuds page | Sidebar > Commute Buds | Left / right / case battery (case not reported), ear state, listening mode, Ear Detection, Find My Buds (confirmed, hearing warning) |
| Watch page | Sidebar > Run Watch | Steps, heart rate, sleep with sync time; health data stays on this computer; Notifications opt-in per category; Health & Activity export/delete; Find My Watch |
| Not-connected device | Sidebar > Gym Buds | Dimmed header, last-seen banner with Open Bluetooth settings (no Connect yet, gap G6), last known values, controls off |
| Device without controls | Sidebar > Field Mic | Says plainly there are no controls for this model and where its battery comes from |
| Sub pages | Any row in More | Sound (EQ preset, 5 bands, Clear Bass, DSEE), Controls, Battery, Connection, About, Ear detection, Notifications, Health |
| Add device | Sidebar footer | Nearby devices while scanning, supported or audio-only |
| Settings | Sidebar footer or tray | Appearance (System / Light / Dark; System follows the desktop and is the default), tray, login, low-battery alerts, privacy (network only for the update check, log hides addresses) |
| Confirmations | Find My Buds, Find My Watch, Forget | Device, model, part and effect named before acting (rule A4) |

## Behaviour the mock demonstrates

- A listening-mode change shows as pending (dashed outline, spinner, "Waiting for … to confirm")
  until the device confirms it. With "Never confirms", it fails with "Still on …" and Try again,
  and the notifications list it (rule A5).
- Unknown battery shows "—" with "not reported", never 0% (rule A1).
- Link dropped: orange freshness line, banner with Open Bluetooth settings, grey battery, controls disabled (rule A2).
- Not responding (a connected device that stopped answering; "Not responding" in the Link control;
  never for the Galaxy Buds Pro, which are quiet while nothing changes):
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

## Galaxy Buds Pro and in-app pairing (approved by the owner 2026-11-30, gap G49)

Spec, whose status line records the approval: `docs/superpowers/specs/2026-11-30-galaxy-gui-and-pairing-design.md`. Screenshots of every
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
Mock: `card()` in `pageHome` skips `mini(d)` when `d.link === "off"`.

## Home column is wider than the other pages (decided by the controller on the owner's delegation, 2026-12-01)

Three battery pills at the mock's 12 px gap need about 247 pt even at 100/100/100, and the card's
text column in a 700 px page is about 222 pt, so every three-battery card wrapped to a second row.
Home alone now has `.content-inner.home { max-width: 760px }` (the `.content-inner.home` rule; `render()` toggles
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

Changed 2026-12-21: on the Buds2, Buds2 Pro, Buds3 Pro, Buds4 and Buds4 Pro the right equalizer message is
known to work, so there the presets can be set as G130 draws them (approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval for the session; see "Galaxy settings not in the app
yet"). The interim line "This page only shows the preset. Change it with the dcx command-line tool." is gone.
Every other model keeps the read-only presets and the line above.

## UX review P0 (proposed, controller rulings 2026-12-01; not owner-approved)

Source: `docs/reviews/2026-12-01-ux-review.md`, section 2, P0-1 to P0-7. Where the controller ruled
differently, the ruling wins and is named below. Mock panel group "UX review P0": Window size,
Window chrome, Devices. URL presets: `#win=760`, `#chrome=mac`, `#devices=none`,
`#focus=<css selector>` (review aid: puts keyboard focus on an element after the first draw).
Screenshots of every new state, both themes, at 1140 and 760 wide:
`.superpowers/sdd/m3/ux-p0-mock-shots/` (local, not committed).

**P0-1 Window.** The window is resizable. Minimum 720 x 560; default 1140 x 780, clamped to 90% of
the monitor's work area. Below 900 pt wide the sidebar collapses to an 82 pt rail: Home with its
Needs-attention badge, one battery ring with the device icon per device (name and status in the
tooltip and the accessible name; a thin rule separates Connected from Not connected), Add (+) and
Settings at the bottom. The mock draws it as a state (Window size 860 / 760 / 720; the rail is on for
every size under 900). Under 640 pt of content width the listening strip drops its icons and keeps
one-line labels. The review's single pane under 760 pt (Home as the device list, "Devices" back
button) is **not** adopted: the controller's ruling collapses at 900 and the rail holds to the 720
minimum. Open question for the owner. Window chrome follows the OS: Linux and Windows draw minimize,
maximize and close with standard glyphs on the right (close goes red on hover); macOS keeps traffic
lights on the left. Both variants exist in the mock (Window chrome). Resize hit zones (6 pt edges, 12
pt corners) and remembered size per monitor are in the review and are not drawn.

**P0-2 Grouping.** See "Sidebar groups" above. Mock states: Headphones link Link lost, Reconnecting,
Not responding, Connecting each move the device (or not) exactly as the table says.

**P0-3 Not connected and link lost.** Cards, banners and tray rows for Link lost and Not connected
carry a secondary button, **Open Bluetooth settings** (the app launches `gnome-control-center
bluetooth`, `systemsettings kcm_bluetooth`, `ms-settings:bluetooth` or
`x-apple.systempreferences:com.apple.BluetoothSettings`, and hides the button when none is found).
Reconnecting and Connecting have no button (an attempt is running). **There is no Connect button
yet** (controller ruling): dc-api has no connect call, so that stays **gap G6** and the mock's old
Reconnect, Stop and Connect buttons are gone. Banner copy and the mode status lines follow the
review's table: "Connection lost at 14:29. Values below are from then. Turn Studio Cans on or bring
them closer, then connect them in your Bluetooth settings."; "Reconnecting... Values below are from
14:29. Controls come back when Studio Cans answers."; "Mode from 14:29 · controls are off while
disconnected"; "Mode from 14:29 · controls come back when it reconnects".

**P0-4 Keyboard focus.** Every focusable control draws one ring: 2 pt `--focus` (the accent), 2 pt
offset, following the control's radius, for keyboard focus only (`:focus-visible`; a mouse click draws
none). Rows and Home cards are focusable (`role="button"`, Enter or Space activates). Tab order: the
title bar is not focusable; focus starts on the first sidebar item (Home); the window buttons are
last in the order and are never the first stop. In the app, arrow keys move inside a segmented
control or the mode strip as a radio group (moving never sends; Space or Enter sends), Up and Down
move through the sidebar, and dialogs start focus on Cancel for destructive confirmations. The mock
shows the ring only; the arrow-key model is for the build. A group lets the ring out of its rounded
clip while a child has focus.

**P0-5 Contrast.** The orange, red and green fills stay for dots, bars, icons and tints. Text and
filled-button labels use new tokens (hex, light / dark):

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--orange-text` | `#8F4B00` | `#FFAA33` | stale, lost, warning text and icons, `.tag.warn` |
| `--red-text` | `#C62D24` | `#FF5A50` | failure lines, Forget, red button fill |
| `--green-text` | `#0F6B34` | `#3DDC6F` | `.tag.ok`, done step, charging bolt fill |
| `--on-tone` | `#14163A` | `#14163A` | label on the selected mode, any device tone |
| `--on-accent` | `#FFFFFF` | `#14163A` | label on a primary button (`--accent` fill: `#4F5DFF` / `#8090FF`) |
| `--on-status` | `#FFFFFF` | `#14163A` | label or glyph on a `--red-text` or `--green-text` fill |
| `--on-orange` | `#1F1100` | `#1F1100` | number of the bell's and the Batteries badge on the orange fill |
| `--focus` | `#4F5DFF` | `#8090FF` | focus ring (the accent) |
| `--text-2a` | 66% of `#12141B` | 80% of `#ECEEF6` | secondary text; replaces `--text-2` (60% / 62%, kept in `:root` only because the app's token test pins it) |
| `--text-3a` | 54% of `#12141B` | 54% of `#ECEEF6` | large or UI-part grey only; replaces `--text-3` (36% / 36%); never small text (Search, counts and the code field now use `--text-2`) |

`--on-tone` is one ink for both themes because the selected mode uses the same tone in both. Ratios
are WCAG relative luminance, computed on the composited backgrounds of the solid ("Linux, no desktop
blur") window, #FAFAFB light and #242424 dark, with the sidebar glass and the 30% end of the selected
row's tone gradient (its darkest/lightest point) worst case. Required: 4.5:1 for text, 3:1 for large
text and UI parts. Pixel spot checks of rendered screenshots, translucent and solid, agree: stale
hero capsule 5.9:1 light and 4.8:1 dark, selected sidebar row 4.7:1 light and 4.9:1 dark (Studio Cans,
Link lost), warning banner text 9.0 to 16.5:1.

| Theme | Pair | On | Ratio | Needs |
| --- | --- | --- | --- | --- |
| light | text-2 secondary text | window | 5.83:1 | 4.5:1 |
| light | text-3 unknown "—" 40 pt, chevrons (large/UI) | window | 3.89:1 | 3:1 |
| light | orange-text (stale/lost) | window | 6.34:1 | 4.5:1 |
| light | red-text (failure, Forget) | window | 5.3:1 | 4.5:1 |
| light | green-text (tag "ok") | window | 6.34:1 | 4.5:1 |
| light | focus ring --accent (UI part) | window | 4.64:1 | 3:1 |
| light | text on window | window | 17.63:1 | 4.5:1 |
| light | text-2 secondary text | card | 5.9:1 | 4.5:1 |
| light | text-3 unknown "—" 40 pt, chevrons (large/UI) | card | 3.94:1 | 3:1 |
| light | orange-text (stale/lost) | card | 6.62:1 | 4.5:1 |
| light | red-text (failure, Forget) | card | 5.52:1 | 4.5:1 |
| light | green-text (tag "ok") | card | 6.62:1 | 4.5:1 |
| light | focus ring --accent (UI part) | card | 4.84:1 | 3:1 |
| light | text on window | card | 18.4:1 | 4.5:1 |
| light | text-2 on selected sidebar row | worst tone: Grey (not live) #7d8293 | 5.07:1 | 4.5:1 |
| light | orange-text on selected sidebar row ("Link lost at 14:29") | worst tone: Grey (not live), the only tone a lost device has | 4.65:1 | 4.5:1 |
| light | focus ring --accent on the sidebar glass (UI part) | sidebar | 4.75:1 | 3:1 |
| light | text on selected sidebar row | worst tone: Grey (not live) #7d8293 | 12.93:1 | 4.5:1 |
| light | primary button: --on-accent on --accent | button fill | 4.84:1 | 4.5:1 |
| light | red button: --on-status on --red-text | button fill | 5.52:1 | 4.5:1 |
| light | charging bolt: --on-status on --green-text | glyph on badge | 6.62:1 | 3:1 |
| light | Bell and Batteries badge: --on-orange on --orange | badge fill | 7.33:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Sony #6c7bff | 4.91:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Galaxy #ec6aa5 | 5.95:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Buds #b67cff | 6.07:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Gym #2fc9b4 | 8.41:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Watch #ff9a3d | 8.25:1 | 4.5:1 |
| light | selected mode: --on-tone on tone | Mic #93a0b8 | 6.6:1 | 4.5:1 |
| light | tag ok text on its 20% tint (on card) | card | 5.45:1 | 4.5:1 |
| light | tag warn text on its 20% tint (on card) | card | 5.53:1 | 4.5:1 |
| light | tag likely text (--text) on 16% accent tint | card | 14.82:1 | 4.5:1 |
| light | orange-text on warn banner tint | banner | 5.93:1 | 4.5:1 |
| light | text on warn banner | banner | 16.5:1 | 4.5:1 |
| light | warn banner icon --orange-text (UI) | banner | 5.93:1 | 3:1 |
| dark | text-2 secondary text | window | 9.09:1 | 4.5:1 |
| dark | text-3 unknown "—" 40 pt, chevrons (large/UI) | window | 4.93:1 | 3:1 |
| dark | orange-text (stale/lost) | window | 8.17:1 | 4.5:1 |
| dark | red-text (failure, Forget) | window | 5.05:1 | 4.5:1 |
| dark | green-text (tag "ok") | window | 8.62:1 | 4.5:1 |
| dark | focus ring --accent (UI part) | window | 5.43:1 | 3:1 |
| dark | text on window | window | 13.4:1 | 4.5:1 |
| dark | text-2 secondary text | card | 8.83:1 | 4.5:1 |
| dark | text-3 unknown "—" 40 pt, chevrons (large/UI) | card | 4.85:1 | 3:1 |
| dark | orange-text (stale/lost) | card | 7.91:1 | 4.5:1 |
| dark | red-text (failure, Forget) | card | 4.89:1 | 4.5:1 |
| dark | green-text (tag "ok") | card | 8.35:1 | 4.5:1 |
| dark | focus ring --accent (UI part) | card | 5.26:1 | 3:1 |
| dark | text on window | card | 12.98:1 | 4.5:1 |
| dark | text-2 on selected sidebar row | worst tone: Gym #2fc9b4 | 4.61:1 | 4.5:1 |
| dark | orange-text on selected sidebar row ("Link lost at 14:29") | worst tone: Grey (not live), the only tone a lost device has | 4.59:1 | 4.5:1 |
| dark | focus ring --accent on the sidebar glass (UI part) | sidebar | 4.42:1 | 3:1 |
| dark | text on selected sidebar row | worst tone: Gym #2fc9b4 | 6.13:1 | 4.5:1 |
| dark | primary button: --on-accent on --accent | button fill | 6.1:1 | 4.5:1 |
| dark | red button: --on-status on --red-text | button fill | 5.67:1 | 4.5:1 |
| dark | charging bolt: --on-status on --green-text | glyph on badge | 9.68:1 | 3:1 |
| dark | Bell and Batteries badge: --on-orange on --orange | badge fill | 9.71:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Sony #6c7bff | 4.91:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Galaxy #ec6aa5 | 5.95:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Buds #b67cff | 6.07:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Gym #2fc9b4 | 8.41:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Watch #ff9a3d | 8.25:1 | 4.5:1 |
| dark | selected mode: --on-tone on tone | Mic #93a0b8 | 6.6:1 | 4.5:1 |
| dark | tag ok text on its 20% tint (on card) | card | 5.45:1 | 4.5:1 |
| dark | tag warn text on its 20% tint (on card) | card | 5.23:1 | 4.5:1 |
| dark | tag likely text (--text) on 16% accent tint | card | 10.01:1 | 4.5:1 |
| dark | orange-text on warn banner tint | banner | 5.42:1 | 4.5:1 |
| dark | text on warn banner | banner | 8.9:1 | 4.5:1 |
| dark | warn banner icon --orange-text (UI) | banner | 5.42:1 | 3:1 |

Not covered by the table, by design: disabled controls (exempt); icon tints beside a text label
(`.row-icon`, battery bars, freshness dots: redundant with their text); the green switch knob. Under
the translucent material the background is the desktop, so only the solid-material numbers are
guaranteed; the wall in the mock is dark-biased and the spot checks pass on it.

**P0-6 First run.** Panel Devices: None. Home shows the title, then centred: the headphones and
earbuds line art at 120 pt in `--text-3`, the heading "Add your headphones or earbuds", one line
("Device Center shows battery and changes settings on supported models, fully offline."), a primary
**Add device** button, and the small honest line "Works with Galaxy Buds and Sony WH-1000XM4 today".
The count line, Needs attention and the group headings are not drawn. The sidebar shows Home and one
"No devices yet" line (no empty headings); the tray shows "No devices yet" with Add device. The
review's Supported models sheet and its "paired but unsupported" list are not drawn (controller
ruling). This resolves G9.

**P0-7 Wind segment.** The strip's segments are equal cells that centre their own content and clip at
the cell; icons stay 20 pt and the strip padding 5 pt (the review's 18 pt and 4 pt would move app size constants that widget tests pin; not needed to fix the overlap), labels are one line with an ellipsis, the selected pill fills its cell. With four modes the strip reads "Noise Cancelling", "Wind", "Ambient", "Off";
the full names are in the tooltip, the accessible name and the status line. The Wind icon no longer
sits under the selected pill and no label wraps at 760.

## Unknown parts on cards and the tray (owner feedback on PR #121, controller rulings 2026-12-01; proposed)

- **Unknown case:** the mini battery row (Home card, tray) leaves the case out; "Needs attention"
  already says "Commute Buds case: battery not reported". Nothing is shown as a value.
- **Unknown bud (L or R), or a single unknown part:** a muted "R —" (or "Battery —") on the same
  baseline and height as the other pills, no empty battery outline, the dash never wrapped below the
  letter.
- **Names:** each pill has a tooltip and an accessible name, "Case 82%", "Right battery not reported".
  The letters L, R and C stay only as the visible short form on cards and the tray.
- **Device page hero:** every unknown part is spelled out on one line with its reason, "Case · not
  reported" (labels Left, Right, Case); never a lone letter.
- Audit: the sidebar row and the narrow rail show one ring (lowest known part) with no letters; the
  Add page has no battery pills. Both are unchanged. Mock: `mini()` in `index.html`.

## New features (approved by the owner 2026-12-05)

Approved by the owner on 2026-12-05, with the defaults drawn here: closing the window keeps the app
running in the tray (one-time notice and a switch), and the app changes the computer's sound settings
(microphone switching, codec) only when the user turns that on. Screens may now be built from it
(rule F7), each matching it point to point. It is drawn only
when "Proposed features" in the Mock states panel is **Shown**. While it is **Hidden** (the default) every
other screen renders exactly as before.

**How to see it.** Open `index.html`, then pick from "Show a state" in the Mock states panel: every new
state is listed there by feature. The same names work in the address, for example
`index.html#scene=connect-failed`, with `&theme=light` and `&win=720` after it. Controls also respond to
clicks and follow "Device answer to writes".

| New UI | Where | States drawn (`#scene=`) |
| --- | --- | --- |
| Connect, Disconnect | Home cards, device page banner, a Disconnect row above Forget, tray. Replaces "Open Bluetooth settings", which stays when connecting is refused or not possible | `connect`, `connect-lost`, `connect-unread`, `connect-wait`, `connect-failed`, `connect-btoff`, `connect-os`, `connect-os-audio`, `connect-denied`, `connect-home`, `connect-home-wait`, `connect-home-failed`, `disconnect`, `disconnect-wait`, `disconnect-failed`, `disconnect-os-audio`, `disconnect-denied`, `disconnected`, `connect-noadapter`, `disconnected-unseen` |
| Tray buttons (mute, disconnect), text menu, notifications | The approved popover. The text menu is for desktops whose tray shows only menus | `tray`, `tray-call`, `tray-menu`, `tray-menu-muted`, `tray-menu-mic-wait`, `tray-menu-nomic`, `alert-low`, `alert-bud`, `alert-case`, `alert-read`, `background` |
| Tray, login and alert states | The approved Settings rows | `settings`, `tray-none`, `login-wait`, `login-failed`, `login-blocked`, `alerts-blocked`, `alerts-none`, `tray-os`, `login-os`, `alerts-os` |
| Microphone page | New row in More | `mic`, `mic-call`, `mic-muted`, `mic-wait`, `mic-failed`, `mic-unmute-wait`, `mic-unmute-failed`, `mic-keep`, `mic-keep-nomic`, `mic-keep-wait`, `mic-keep-failed`, `mic-os`, `mic-keep-os`, `mic-off`, `mic-reading`, `mic-noanswer`, `mic-notlisted`, `mic-nobackend` |
| Connected devices | Connection page | `devices`, `devices-switch`, `devices-single`, `devices-wait`, `devices-failed`, `devices-off`, `devices-read`, `devices-model`, `devices-nc`; G123: `devices-reading`, `devices-noanswer`, `devices-busy`, `devices-bad`, `devices-notlisted`, `devices-sony-model`, `devices-empty`, `devices-unnamed`, `devices-earlier`, `address-shown` |
| Sound codec | Connection page | `codec`, `codec-wait`, `codec-done`, `codec-refused`, `codec-call`, `codec-read`, `codec-os`, `codec-reading`, `codec-noanswer`, `codec-notlisted`, `codec-best`, `codec-off`, `codec-off-refused` |
| Touch controls | New page, shown on Desk Buds | `taps`, `taps-open`, `taps-wait`, `taps-failed`, `taps-unrec`, `taps-off`, `taps-nc`, `taps-model`, `desk` |
| Sony touch controls (proposed, G124) | New page on a Sony protocol v2 device, shown on Walk Buds (Sony LinkBuds S) | `stouch`, `stouch-wait`, `stouch-failed`, `stouch-cycle-wait`, `stouch-unrec`, `stouch-reading`, `stouch-noanswer`, `stouch-busy`, `stouch-bad`, `stouch-notlisted`, `stouch-earlier`, `stouch-nc`, `stouch-page` |
| Pause when an earbud comes out | Ear Detection page | `ear`, `ear-out`, `ear-out-left`, `ear-out-both`, `ear-idle`, `ear-unknown`, `ear-failed`, `ear-os`, `ear-model`, `ear-nc`, `ear-toast`, `ear-toast-left`, `ear-toast-both`; on the Sony, its own setting under Controls & Gestures: `ear-sony`, `ear-sony-wait`, `ear-sony-failed` |
| Shortcuts | Settings, new group | `keys`, `keys-wait`, `keys-set`, `keys-refused`, `keys-own`, `keys-record`, `keys-used`, `keys-os`, `keys-done`, `keys-failed`, `keys-nodev`; proposed (G122): `keys-muted`, `keys-mutefail`, `keys-connected`, `keys-connectfail`, `keys-unclear`, `keys-nolast`, `keys-nomode`, `keys-nomic`, `keys-taken`, `keys-forget`, `keys-ownset`, `keys-twice`, `keys-setfail`, `keys-words` |
| Command line | Settings, new group | `dcx-other`, `dcx-failed` (the normal state is in `settings`) |

**The Bluetooth service does not run (approved by the coordinator 2026-12-27, for the owner).** `connect-noservice`: "**The Bluetooth service of this computer is not running.** Devices show up again when it is.", with no button: nothing here starts the service, and no command is shown. The line goes by itself when the service runs again. It stands only where "Bluetooth is off" and "no adapter" do; Home has no place for it. "Add a device" (`bt-unavailable`) has the same words, and so has `dcx`.

**Connect copy added after approval (approved by the coordinator 2026-12-05; the owner may revise; gap G111).** `connect-noadapter`: "**No Bluetooth adapter found.** Nothing was connected. Device Center needs a Bluetooth adapter to connect devices." with "Open Bluetooth settings". `disconnected-unseen`: "**You disconnected it.** Device Center does not reconnect it by itself." when no time is known. The "Try again" button after a failed connect has the accessible name "Try again to connect {name} to this computer" (its title stays "Connect {name} to this computer"); Connect's accessible name is its title.

**Tray, alert and login copy added after approval (approved by the coordinator 2026-12-05; the owner may revise; gap G111).** Settings rows on a system or in a run with no backend (Linux, Windows and macOS have one; a replay has none), each with a dash and no switch: `tray-os` "Device Center cannot show a tray icon on this system yet.", `login-os` "Device Center cannot open at login on this system yet.", `alerts-os` "Device Center cannot show notifications on this system yet." The tray popover's foot gains "Quit" after "Settings…". `alert-case`: "{name}: case battery is low" / "{n}% left, reported at hh:mm." `alert-read`: a reading the app asked for, rather than one the device sent by itself, says "read at hh:mm." in place of "reported at hh:mm.".

**Ear detection copy added after approval (approved by the coordinator 2026-12-05; the owner may revise).** `ear-out-left`: "Left earbud is out. Music was paused at 14:32."; `ear-out-both`: "Both earbuds are out. Music was paused at 14:32."; `ear-idle` (an earbud out with nothing playing): the out line alone ("Right earbud is out."), with no error line and no notification. Notifications: `ear-toast-left` "Music paused" / "The left earbud of {name} came out.", `ear-toast-both` "Music paused" / "Both earbuds of {name} came out." A player backend that failed or was refused shows the `ear-failed` line. On a system with no way to pause other players (macOS), `ear-os`.

**Microphone copy added after approval (approved by the coordinator 2026-12-05; the owner may revise).** `mic-keep-os`: on Windows, which has no documented way for an app to choose the microphone other apps use, "Keep music quality" has a dash and "Windows does not let apps choose the microphone for other apps."; mute still works there. The `mic-os` lines are unchanged.

**Tray text menu microphone line (approved by the coordinator 2026-12-06; the owner may revise; gap G118).** The line says what a click does: "Mute microphone", or "Unmute microphone" while the sound system reads the headset muted (the popover's button says it in its title, "Muted. Click to unmute"; a text menu has no pressed state). It is left out where the popover leaves out its button (the sound system cannot change it, or music quality is kept) and where the sound system does not list the headset's microphone, and greyed out while a change waits, before the first reading, or when the sound system did not answer (`tray-menu-muted`, `tray-menu-mic-wait`, `tray-menu-nomic`).

**Microphone copy waiting for approval (proposed 2026-12-06, gap G117).** States the approved scenes leave open, each with a dash on both rows and the same words as the More row's line: `mic-reading` "Reading the sound system…" (connected, the sound system not read yet); `mic-noanswer` "The sound system did not answer." (a read that failed or timed out); `mic-notlisted` "The sound system does not list a microphone for this headset." (no source for this headset while Keep music quality is off); `mic-nobackend` "This computer's sound system does not let Device Center change it." on both rows, with no WirePlumber line (a run with no sound system backend, such as a replay), and "Not available on this computer" on the row.

**Windows and macOS connect copy (approved by the coordinator 2026-12-06; the owner may revise; gap G119).** Connect and Disconnect now reach Windows and macOS. Windows lets an app connect and disconnect only Bluetooth audio devices (through the audio driver), so a watch or other device that is not one is refused, and says so instead of "cannot connect devices on this system": `connect-os-audio` "**Not connected.** Windows lets apps connect only Bluetooth audio devices. Connect {name} in your Bluetooth settings." with "Open Bluetooth settings"; `disconnect-os-audio` "**{name} is still connected.** Windows lets apps disconnect only Bluetooth audio devices. Disconnect it in your Bluetooth settings." with "Open Bluetooth settings" (no "Try again", which could never work). A connect or disconnect the system's privacy settings refuse (macOS, Windows): `connect-denied` "**Device Center is not allowed to use Bluetooth.** Allow it in the system's privacy settings, then try again." with "Try again"; `disconnect-denied` the same, followed by "{name} is still connected.", with "Try again". The watch page shows the banner under its header; a Home card refused as not an audio device carries "Open Bluetooth settings", as for `connect-os`.

**Codec copy (proposed 2026-12-06, gap G121; approved by the coordinator 2026-12-06, the owner may revise).** States the approved codec scenes leave open, each with a dash and no chips, and the same words as the Connection row's line: `codec-reading` "Reading the sound system…" (connected, the sound system not read yet); `codec-noanswer` "The sound system did not answer." (a read that failed or timed out); `codec-notlisted` "The sound system does not list this headset." (connected for its controls, with no audio link the sound system lists). `codec-best` "Best available" is the chip of the codec the sound system ranks first while another codec is in use: PipeWire names that codec only while it plays (its profile is the bare `a2dp-sink`), so the chip says what choosing it does instead of guessing a name. `codec-off` (G121 (d), approved by the coordinator 2026-12-06): a headset connected on the sound system's profile "Off" shows the chips with none ticked, and its Connection row says "Off"; `codec-off-refused`: a switch from there that is not confirmed says "The sound system did not switch." (there is no codec it is still on), with "Try again". The Connection row's line follows the codec: the codec in use, "mSBC" during a call, "Not available on this computer" where `codec-os` applies, and the three lines above; the approved scenes drew the codec there in every state, including `codec-os`, where it cannot be read.

**Shortcuts copy waiting for approval (proposed 2026-12-06; the toasts approved in principle by the coordinator 2026-12-06; gap G122).** Results of the other two actions, each "Confirmed" line only after the sound system reads the change back or the system reports the connection: `keys-muted` "{name}: microphone muted" / "Confirmed by the sound system." (and "microphone on" when unmuted); `keys-mutefail` "The sound system did not confirm the change" / "The microphone of {name} is still on."; `keys-connected` "{name} connected" / "Confirmed by the system." (and "disconnected"); `keys-connectfail` "{name} did not connect" / "The system did not confirm it. Nothing changed." When the target is unclear, nothing changes and a notification says so: `keys-unclear` (sound plays to something that is not headphones Device Center knows, or the system does not say) "Not sure which headphones" / "Sound does not play to headphones Device Center knows. The shortcut changed nothing."; `keys-nolast` (Connect, and no headphones were connected through Device Center before, or they are no longer paired) "No headphones to connect" / "Connect your headphones once, and the shortcut connects them next time. Nothing changed." Settings: `keys-taken` (macOS, which cannot tell whether another app holds the keys) "The system did not accept Ctrl Alt M. Nothing was set."; `keys-used` stays for Windows, which says when another app holds them. `keys-forget` (Linux, when the desktop cannot tell this app apart between starts) adds to the Keys line "It may forget them when Device Center quits; then choose them again." `keys-os` names the `dcx shortcut` commands, which do what the three shortcuts do (approved by the coordinator 2026-12-06): "In its keyboard settings, you can bind these commands instead: dcx shortcut next-mode, dcx shortcut mute and dcx shortcut connect." Also: `keys-nomode` "{name}: listening mode not changed" / "Its listening mode is not known or cannot be changed here."; `keys-nomic` "{name}: microphone not changed" / "The sound system does not list its microphone, or did not answer."; `keys-mutefail` says "still muted" after an unmute, and `keys-connectfail` "{name} did not disconnect" after a disconnect. `keys-ownset` (Windows and macOS) keeps a "Change…" button beside the keys; `keys-twice` (keys another of these shortcuts has, here Next listening mode's) "Ctrl Alt N is already set for another shortcut. Nothing was set."; `keys-setfail` (the system gave no reason) "Ctrl Alt M could not be set. Nothing was set."; `keys-words` (Linux, a desktop that set a shortcut without naming its keys) shows "Set by your desktop". On Windows and macOS the rows with keys beside a refused one (`keys-used`, `keys-taken`, `keys-twice`, `keys-setfail`) keep their "Change…" button, as in `keys-ownset` (a change to the approved `keys-used`, which drew the keys alone). `keys-failed` says "Its listening mode is not known now." in place of "Still on {mode}." when the headphones no longer report a mode (for example after the link dropped).

**Approved screens that gain or change something when this is approved.** Home cards, the link banner and the
tray (Connect in place of Open Bluetooth settings); the tray's "Connected" text becomes a dot with the word in its tooltip and
accessible name, to make room for the two buttons; More (Microphone, and for some models Connection, Ear
Detection and Touch Controls); the Connection and Ear Detection pages, which replace their placeholder rows;
Settings > General (the three rows gain sub lines and states); the last group of a device page (Disconnect).

**Rules the drawings follow.**
- The old value stays on screen until the new one is confirmed (rule A5). Who confirms: the device for
  connected devices and touch controls; the operating system for connecting, microphone, codec, login and
  shortcuts. Settings only this app keeps (alerts, tray, pause) apply at once.
- A control that cannot work says why: this model, this system, or "turned off until it is checked".
- Multipoint follows today's guards: Sony's list is read and its write is never sent; Soundcore is read only;
  Bose can be switched. Disconnecting another phone from here is not drawn, because no brand may do it.
- Disconnect asks nothing first: it keeps the pairing and can be undone with Connect. Forget still asks.
- Desk Buds (Soundcore Liberty 4 NC) and Travel Buds (Bose QuietComfort Ultra Earbuds) are fictional devices added to
  hold these pages. Their other settings still have no screen (gaps G101, G102).

**Connected devices and address copy (proposed 2026-12-06, gap G123; approved by the coordinator 2026-12-06, the owner may revise).** The states the approved list (`devices`) leaves open, on the Sony, the one brand whose host list Device Center reads and has a screen for. Each replaces the list with one "Connected devices" row and a dash, except the first: `devices-reading` (connected, list not read yet) a skeleton value; `devices-noanswer` "<name> did not answer." (no reply, or the link dropped mid-read, or a list still not read once the session's 5 s reply wait has passed, when no skeleton may shimmer: approved by the coordinator 2026-12-06); `devices-busy` "Another app is using the device's control channel." (the words the Sony pages already use); `devices-bad` "<name> sent a list Device Center could not read." (a value out of range or a message that does not parse); `devices-notlisted` "<name> did not report this list." (the device's function list leaves it out); `devices-sony-model` reuses the approved "Device Center does not read the list on this model."; `devices-empty` "<name> reported an empty list."; `devices-unnamed`: a host whose name is empty is listed as "Unnamed device"; `devices-earlier`: a list from an earlier link on a live link carries G40 (h)'s warning banner "Connected · values from 14:29" above it. Not connected stays `devices-nc`. **Change to the approved `devices` scene:** the hosts are drawn with the names the headphones report ("Laptop", "Work phone", "Old tablet") instead of "This computer": the list carries no address that the app keeps, and no system's transport reads this computer's own Bluetooth address, so Device Center cannot tell which host is this computer. No host is ever tagged "This computer": that would be a guess (rule A1). Reading this computer's own address is out of scope (G123 (b)). **Address** (G121 (b)): the row starts "Hidden", "Shown only on request", with a "Show" button; `address-shown` draws the address (here 00:00:5E:00:53:01, a documentation address, RFC 7042) with "Hide" and the line "Hidden again when you leave this page. Device Center never writes it to its log." Nothing confirms it (the address is the one the system lists the device under), so it flips at once, works connected or not, and is the same on Linux, Windows and macOS. It is never in the device snapshot, its Debug output or the log; the page asks for it when "Show" is pressed and drops it when the page is left, which includes hiding the window or closing it to the tray (coordinator's ruling 2026-12-06; the mock keeps it until another scene is picked). Tests prove that the page state's Debug output and the log (a tracing capture) never contain a shown address.

**Add device copy added after approval (approved by the coordinator 2026-12-06; the owner may revise; gap G120; follows G119).** A pairing the system's privacy settings refuse (macOS, Windows) says so in the list, in the words of G119's `connect-denied`: `refused-denied` "**Device Center is not allowed to use Bluetooth.** Allow it in the system's privacy settings, then try again." (an error banner over the list, no button: picking the device again is the retry). Every other refused pairing keeps G75's "This device can't be paired from here."

**Sony touch controls copy (approved 2026-12-06 as drawn in 4376cc1, gap G124).** What Sony and Samsung models can change about their touch controls, as the protocols Device Center ports support it:
- **Sony protocol v2.** The earbuds with a function per earbud (LinkBuds S, LinkBuds Fit, WF-1000XM3, WF-1000XM4, WF-1000XM5, WF-C700N) and the models whose noise control steps through a chosen set of modes (LinkBuds S, LinkBuds Fit, WF-1000XM6, WF-C700N, WH-1000XM5, WH-1000XM6, WH-CH720N). Both are read and written by BudsLink `sonySocketV2.js` (`c7d169b`) and named by mos9527 `ProtocolV2T1.hpp` (`ASSIGNABLE_SETTINGS`, `NC_AMB_TOGGLE`).
- **Sony protocol v1** (WH-1000XM4, WH-1000XM3, WH-XB900N): neither setting is read or written upstream (`touchSensorSingle` is a flag that nothing uses), so the approved `taps-model` row stays.
- **Galaxy Buds Pro**, the one Samsung model with controls: its touch controls are already on Controls & Gestures (`g-controls`). The per-gesture touch lock is only on models whose layouts are not ported, so nothing new is drawn.
- **Only the limited touch setting listed** (`stouch-limited`, approved 2026-12-06 by ruling). A v2 device whose T1 function list names `ASSIGNABLE_SETTING_WITH_LIMITATION` (0xFE) but not `ASSIGNABLE_SETTING` (0xF3) has touch controls, in a limited form that mos9527 asks with inquiry type 0x0E (`HeadphonesV2.cpp`) and BudsLink never asks (it always uses 0x03). So it did report the setting, and "did not report this setting" (`stouch-notlisted`) would be wrong. It shows the model wording instead, as `devices-sony-model` and `taps-model` do: the Touch sensor rows read "Device Center does not read touch controls on this model.", with no value and no chips, and so does the More row's line. The Noise control cycle group is decided by its own list entry (0x69). Reading the 0x0E form is a possible later port.

Walk Buds (Sony LinkBuds S) is a fictional device that holds the page. Today a v2 device's page has no settings (G66); this deliberate partial override of G66 gives it one More row, "Touch Controls", whose line is "Left noise control · right playback", and keeps "The other settings of this model have no screen yet. They are in the dcx command."

The page (`stouch`) has two groups, and a model shows only the groups it has.
- **"Touch sensor".** Rows "Left earbud" and "Right earbud", each with one chip per function the model lists, in its order:
  - "Noise control", "Volume", "Playback" and "Nothing";
  - "Noise control and Quick Access" in place of "Noise control" on the WF-1000XM5;
  - footnote: "What each earbud's taps and touch and hold do. Sony decides the gestures within each function."
- **"Noise control cycle".** Row "Modes in the cycle" (Galaxy's words), with chips:
  - "Noise cancelling, Ambient sound, Off", "Noise cancelling, Ambient sound", "Noise cancelling, Off" and "Ambient sound, Off";
  - footnote on earbuds: "What a touch sensor set to Noise control steps through.";
  - footnote on headphones: "What the noise control button steps through."

Since 2026-12-29 the chips are the functions the device itself lists for each side, as in Sony's app (`stouch-own`, approved 2026-12-29 by the coordinator, under the owner's delegation); the model's list is
only for a device that does not answer. New names: "Next and previous track", "Quick Access", "Listening mode and Quick Access" and
"Noise control and listening mode". Voice assistants are not offered. A device with the limited form shows chips too once it has listed
its functions; `stouch-limited` stays for one that has not.

The earbuds confirm each change (rule A5): `stouch-wait` reads "Waiting for {name} to confirm…" and the other chips are off while it waits. `stouch-failed` reads "{name} did not confirm the change. The left earbud is still on Noise control." with "Try again", and the same with "Still {modes}." for the cycle.

One message sets both earbuds, so `stouch-unrec` covers a function byte the table does not list:
- under the unrecognised side, "Right earbud: unrecognised value (0x45). No option is selected." (Galaxy's words);
- the other side's chips are off, with "Device Center sets both earbuds in one change, so the left earbud cannot change until the right earbud has a function Device Center knows.";
- picking a function for the unrecognised side still works.

Every row of a group that cannot be drawn shows a dash with one of these lines, as for the host list (G123). The More row's line says the same.
- `stouch-reading`: a skeleton.
- `stouch-noanswer`: "{name} did not answer."
- `stouch-busy`: "Another app is using the device's control channel."
- `stouch-bad`: "{name} sent a value Device Center could not read."
- `stouch-notlisted`: "{name} did not report this setting."
- `stouch-earlier`: G40 (h)'s banner "Connected · values from 14:29", in regular weight.
- `stouch-nc`: "Not connected" on each row, footnote "Changes are off while not connected."

Linux, Windows and macOS are the same: the device confirms, and the operating system only carries the bytes.

**Sony touch controls: what the mock leaves open (ruled 2026-12-06 while building the screens, G124).** The mock has one state for both groups; the app has two readings, so each group is built from its own and the cases below follow the approved copy:
- The More row's line follows the Touch sensor reading; on a model without it (the WH-1000XM5) it names the cycle as its chip reads ("Noise cancelling, Ambient sound"), or that group's line.
- A left earbud with an unrecognised function mirrors `stouch-unrec`: "Left earbud: unrecognised value (0x45). No option is selected." under it, and the right earbud's chips are off with the lock line naming the right earbud. With both unrecognised, both are off and each has both lines.
- A function the earbud reports that its model's list does not have is still what it reported: its chip is added after the model's, on, so nothing is guessed away.
- A cycle byte the table does not name: no chip on, and "Modes in the cycle: unrecognised value (0x07). No option is selected."
- On a link that is up over values from an earlier one (`stouch-earlier`) the chips show those values under the banner and are off: one message sets both earbuds, so a change needs both current.
- The About row opens the About page, which draws the model and the firmware; every other v2 sub page keeps the notice. A v2 model with neither setting keeps G66's page.
- One write at a time: while a function change waits, the cycle's chips are off too, and the other way round. The session takes one write of a device at a time, so a click there could only be refused. `stouch-wait` and `stouch-cycle-wait` were redrawn to match (the other group's chips off), approved by the coordinator 2026-12-06 (G124).
- A read-back that answers with the old value ends the write with the device's value, as on every Sony page: the chip stays where the device says and no line is drawn. "did not confirm" (`stouch-failed`) is the read-back that never comes.

## OnePlus and Realme settings (approved by the owner 2026-12-16, "Approved as drawn", gap G105)

A settings page for an OPPO-family device, drawn on **Trail Buds** (OnePlus Nord Buds 4), a new device in the list while
"Proposed features" is **Shown**. Today such a device shows only "Settings for this model aren't in the app yet; use the `dcx` CLI"
(G105); `dc-api` already reads, writes and confirms these settings, so this page is the missing design. Approved as drawn by the
owner on 2026-12-16: the screen may now be built from it (rule F7), matching it point to point. The copy below is approved with it;
the items under "Left open for the owner" are not part of the approval.

**What it draws, and why only that.** Exactly what `OppoReadings` (`crates/dc-api/src/oppo.rs`) holds for the Nord Buds 4 row
(`NORD4_MODELS`, `crates/dc-protocol/src/oppo/models.rs`). A setting the model does not have gets no row.
- **Noise control:** the approved three-segment strip (Off, Transparency, Noise Cancelling) with its status line
  ("… · confirmed by the device"), and under it, only while noise cancelling is on or asked for, a **Noise cancelling level**
  row with chips Auto, Low, Mid, High (`NOISE_NORD4`). Choosing Noise Cancelling from another mode asks for Auto.
- **Sound:** EQ preset chips Balanced, Vocal, Bass (`PRESETS_BUDS4`); Spatial audio switch; **Dynamic bass read only** with
  the backend's reason (`guard/lists.rs`: only the maker's data lists BassWave on the Nord Buds 4).
- **Controls:** In-ear detection switch; Dual connection switch (read only until 2026-12-22, G148).
- **More:** About. Then Disconnect and Forget, as on every page.
- Not drawn for this model: game mode, bass level, high-res audio, wind noise reduction, vocal enhancement, auto answer.

**Behaviour.** Every change is pending (dashed outline, "Waiting for {name} to confirm …") until the earbuds confirm it, or
fails with "did not confirm … Still …" and Try again (rule A5), following "Device answer to writes". One write at a time, as on
the Sony touch page: while one change waits, every other control is off.

**States (`#scene=`).** `oppo`, `oppo-nc-wait`, `oppo-nc-failed`, `oppo-level-wait`, `oppo-eq-wait`, `oppo-eq-failed`,
`oppo-switch-wait`, `oppo-switch-failed`, `oppo-transparency`, `oppo-unrec`, `oppo-eq-unknown`, `oppo-reading`,
`oppo-noanswer`, `oppo-busy`, `oppo-bad`, `oppo-earlier`, `oppo-nc`. Not-read, no-answer, busy and unreadable reuse the
G123/G124 lines; values from an earlier link reuse G40 (h)'s banner.

**New copy (approved with the page, 2026-12-16).**
- `oppo-unrec`: "Noise control: unrecognised value (0x02). No option is selected." The docs' hardware checklist asks whether
  the Nord Buds 4 report noise control in the expected width; this is what a value outside the table shows.
- `oppo-eq-unknown`: "The earbuds use preset 5, which is not in this model's list (a custom EQ set in the OnePlus app). No option
  is selected." (`OppoEqPreset::Unknown`.)
- Read-only rows: "Not confirmed on this model yet, so Device Center only shows it. Change it in the OnePlus
  app." and "Read only: changing it can disconnect your other device. Change it in the OnePlus app."

**Built (2026-12-16).** `view::oppo` and `screens::oppo`, matching the page point to point, with one difference: in
`oppo-unrec` the segments are off, because dc-api refuses a change from a value the earbuds did not report (`StateUnknown`).

## OnePlus and Realme settings: the other models (drawn at the owner's request 2026-12-16, approved by the owner 2026-12-16, "Approved as drawn", G105)

The owner asked for the Nord Buds 4 Pro, the Buds 4 and the Realme models too ("please fix Nord Buds 4 Pro, Buds 4 and the
Realme models as well"). The same page, with only the rows each model's row of `crates/dc-protocol/src/oppo/models.rs` adds.
Drawn and built together in one pull request; the new rows and copy below were approved as drawn by the owner on 2026-12-16.
- **Adaptive** (Buds 4, `NOISE_BUDS4`): a fourth segment after Noise Cancelling, with a new icon `I.adaptive` (a ring, half
  filled). Its status words are "Adaptive". No level row while it is on.
- **Noise cancelling without levels** (Buds Wireless 3): "Noise cancelling", and no level row.
- **Presets** Deep bass and Clear bass (Realme, `PRESETS_REALME`).
- **Bass level** (Buds 4 and Buds Wireless 3; since 2026-12-29 every model with one level): a row "Bass level" with the confirmed value ("+2", "0", "-3") and a slider from
  -5 to +5 under the EQ preset. dc-api refuses a level while dynamic bass is not confirmed on, so the slider is off then, with
  "Turn on Dynamic bass to change the level." The change is sent when the slider is let go, and waits like any other. Since 2026-12-29 the slider goes from the lowest to the highest level the earbuds
  report, and it moves only while an EQ preset the app knows is in use: the earbuds keep the bass with the equalizer. A person's own equalizer:
  "Your own equalizer is in use and keeps its own bass. Choose an EQ preset to change it." Another number: "Device Center does not know which EQ preset is in use, so it only
  shows the bass." (`oppo-buds4-bass-own`, `oppo-buds4-bass-noeq`).
- **Three bass levels** (the realme models with them, `oppo-t310`; approved 2026-12-29 by the coordinator, under the owner's delegation): at the end of the sound switches a row "Dynamic bass
  levels" with "Changing the EQ preset sets these three, too." or why they are off, then "Low tones", "Middle tones" and "High tones", each with its value and slider. Where the app only shows
  Dynamic bass (`oppo-t500`): "Turn on Dynamic bass in the Realme app to change the levels."
- **Switches:** Vocal enhancement (Sound); Game mode, "Less audio delay, for games" (in Sound where it is the only control, since 2026-12-24), Wind noise reduction and Auto answer
  (Controls), each as the Nord Buds 4's switches. **High-res audio read only** on every model, with the guard's reason:
  "Read only: changing it drops the connection or is refused by the earbuds. Change it in the {brand} app." Dual connection
  is a switch on the Buds Air 7 and a value on the Buds 4 (G148); "{brand}" is OnePlus or Realme.
- **Buds Wireless 3:** this app only reads them (`guard/lists.rs`), so their page has each value as a row and no control, and
  the footnote "Device Center only shows the settings of this model. Change them in the Realme app."

States (`#scene=`): `oppo-buds4`, `oppo-buds4-adaptive-wait`, `oppo-buds4-adaptive`, `oppo-buds4-bass-wait`, `oppo-buds4-nodyn`,
`oppo-air7`, `oppo-w3`; the other states are the Nord Buds 4's.

## OnePlus, OPPO, Realme and DIZO: models not confirmed yet (proposed 2026-12-17, G125, approved by the owner 2026-12-17, "Approve as drawn")

Most OPPO-family models are recognised from the maker's model data, but no owner has confirmed on real earbuds that a
change works (`docs/oppo-id-audit.md`, the unconfirmed tier). dc-api reads their values and refuses every change with
"not confirmed on this model yet", before any byte is sent. Today the app reuses the Buds Wireless 3 page, whose footnote
gives the wrong reason ("nothing shows how they confirm a change").
- **Proposed:** the same values-only page (each value as a row, no control), with its own footnote: "These settings are
  not confirmed on the {model} yet, so Device Center only shows them. Change them in the {brand} app." `{model}` is the
  name without the brand ("Enco Air3"); `{brand}` is OnePlus, OPPO, Realme or DIZO.
- Only the rows the model reports are shown. A model with no data beyond its battery shows the battery and the footnote,
  and no setting row.
- **New copy in this proposal:** the footnote, and the brand words "OPPO" and "DIZO" (the mock has only "OnePlus" and
  "Realme").

State (`#scene=`): `oppo-unconf` (OPPO Enco Air3).

**Left open for the owner.**
- The tray popover and Home card show no listening-mode buttons for this device yet (as for Walk Buds). Whether the tray should
  offer Off / Transparency / Noise Cancelling for it is a separate decision.
- Whether the OPPO session really takes one write at a time (assumed from the Sony touch page) must be checked when the screen is
  built.
- Not checked on real earbuds: the Nord Buds 4 rows come from private protocol notes, owner-held (`docs/devices.md`).

## OnePlus, OPPO, Realme and DIZO: settings the page left out (approved 2026-12-21 by the coordinator, under the owner's delegation, G142)

What `dc-api` reads or changes and the page did not show. The approved scenes are unchanged; each new scene is the approved
page with the additions. Which model has what, and what may be changed, is `dc-api`'s.

- **In "Sound"** (until 2026-12-24 under headings of their own, "Hearing" and "Custom EQ"; see "OPPO-family pages: fewer groups"):
  the hearing profile switch (a value with the reason where no owner line names it) and the custom presets (each with its bands in the
  earbuds' own steps; read only). **Under the approved groups:** "Connected devices" (the earbuds' dual connection list; read only).
  Dual connection is a switch since 2026-12-22 (G148).
- **Touch Controls**, a row of More and a page: a chip picker per gesture of each earbud, as on the Sony touch page, or
  values only.
- **Find My Buds…**, above Disconnect, on a model an owner line names: the Galaxy proposal's row, states and copy (G129). The
  dialog says that Device Center cannot tell whether the earbuds are worn, because it does not read that. While they may ring
  a banner with Stop is on each page of the device (the mock draws it on the device page and Touch Controls). Nothing is
  sent twice by itself.

**States (`#scene=`).** `oppo-extra`, `-wait`, `-failed`, `-readonly`, `-empty`, `-reading`, `-noanswer`, `-nc`; `oppo-touch`,
`-wait`, `-failed`, `-unrec`, `-readonly`, `-reading`, `-noanswer`, `-earlier`, `-nc`; `oppo-find`, `-confirm`, `-wait`,
`-ringing`, `-stop-wait`, `-stop-failed`, `-failed`, `-refused`, `-lost`, `-back`.

**New copy.** Lines not listed reuse approved wording or G129's.

| Where | Copy |
| --- | --- |
| Hearing profile | "Uses the hearing record saved on the earbuds"; "Not confirmed on this model yet, so Device Center only shows it. Change it in the {brand} app." |
| Custom presets | "Custom presets"; "In use"; "Not in use"; "The earbuds keep none."; "Device Center only shows custom presets. The numbers are the earbuds' own steps, not decibels. Change them in the {brand} app." |
| Connected devices | "This computer"; "The earbuds list no device."; "The list comes from the earbuds. Device Center only reads it. Change it in the {brand} app." |
| Touch Controls | "Single tap", "Double tap", "Triple tap", "Touch and hold"; "Device Center cannot set {action} on these earbuds. After a change, set it again in the {brand} app."; "Device Center only shows the gestures of this model. Change them in the {brand} app."; "Read only: Device Center does not change this gesture on these earbuds. Change it in the {brand} app." |
| Find My Buds… | "Device Center cannot tell whether they are in your ears."; "{name} accepted the sound at 14:32. Press Stop when you have found them."; "No sound was played: {reason}." |

**Built (2026-12-21).** `view::oppo::{extras, touch, find}`, `screens::oppo::{touch, find}` and `finds`.

## OPPO-family pages: fewer groups (approved 2026-12-24 by the coordinator, under the owner's delegation)

The owner, on the page of a OnePlus Nord Buds 4, asked why everything is separate: "Hearing" and "Custom EQ" were two headings over one row
each. On every page of the family, under noise control (`opSections` in `index.html`):

- **Sound:** EQ preset, custom presets directly after it, bass level, spatial audio, dynamic bass, high-res audio, vocal enhancement, and
  the hearing profile at the end. There are no headings "Hearing" and "Custom EQ" any more.
- **Custom presets:** one row with "None", a dash or a skeleton, as before. When the earbuds keep presets, the row "Custom presets" has the
  sentence that was the group's footnote ("Device Center only shows custom presets. …") under it, and a row per preset follows, as before.
- **Controls** and **Connected devices** stay. When game mode is the only control ("Less audio delay, for games"), it joins Sound, before
  the hearing profile (`oppo-w3`, `oppo-unconf`, `oppo-t01`). With no Sound group it stays under Controls (`oppo-t110`). In-ear detection
  or dual connection alone stays under Controls: neither is about sound, and dual connection would lose the footnote that says why it is
  read only.
- **A page without values** keeps its one "Settings" group; custom presets and the hearing profile are in it, in the same order
  (`oppo-byname-none`, `oppo-extra-noanswer` when nothing else answers either).
- **Footnotes:** the page's footnote is under the last of these groups. While only the hearing profile or the custom presets are from an
  earlier link, "Changes are off until the earbuds send current values." is at that row, not under all of Sound. An empty list of devices
  has no footnote, as in the app.

No new words; controls, states and names for screen readers are as before. Noise control, Touch Controls and Find My Buds… did not move.
Pictures: `review/oppo-extra.*.png`, `review/oppo-byname*.png`.

**Built (2026-12-24).** `view::oppo::sections` places the rows, `screens::oppo` draws them.

## OnePlus, OPPO and Realme: every other confirmed model (approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval)

The page was drawn only for a model each of whose settings had an approved row; the other 45 confirmed models (the Nord Buds 3
Pro among them) had the notice "Settings for this model aren't in the app yet". These scenes add the missing forms. What a
model has, what this app changes and each reason are `dc-api`'s; the approved scenes are unchanged. A setting the maker's data
lists and this app has not ported still has no row, as on the Nord Buds 4.

- **A preset without an agreed name** is a chip with its number, "Preset 4" (Nord Buds 3 Pro), like any other chip.
- **A setting this app only reads** is its value with `dc-api`'s reason and "You can change it in the {brand} app.": noise control
  (one row in place of the strip), the EQ preset (by its number where it has no name) and any switch. Dynamic bass and High-res
  audio keep their approved lines.
- **Game mode and 3D audio of the models that leave them to the connection** (29 models; Nord Buds 3 Pro drawn): the usual
  switch once the earbuds have said on this connection how they switch it and Device Center can send that; before that, or where
  they cannot be changed, the value with the reason (`dc_api::oppo::switch_refusal`). Added 2026-12-21, approved 2026-12-21 by the
  coordinator, under the owner's delegation.
- **Dual connection** (G148, asked and approved 2026-12-22 by the coordinator, under the owner's delegation): the same rule, on the models
  whose owner line names it. While on, its line is that of the other brands' multipoint rows, "Turning it off disconnects the
  other device."; while off, "The earbuds keep one connection at a time." No prompt (owner ruling 3 of 2026-11-30). Every other
  model shows the value with the reason. The old line "Read only: changing it can disconnect your other device." is gone. The Nord
  Buds 4 and the Buds Air 7 are drawn once the earbuds have said how they switch it. Scene `oppo-dual-wait`.
- **What only the maker's own list opens** (approved 2026-12-26 by the coordinator, under the owner's delegation): the usual control, and in the
  footnote "As far as we know, nobody has tried these changes on this model yet: {settings}. They come from the maker's own list for this model. A
  change counts only when the earbuds confirm it." Where dual connection is one of them, also "When dual connection is changed, the earbuds may disconnect for a
  moment." The Nord Buds 4 shows it for dynamic bass, which is a switch there now. On a model nobody confirmed the footnote starts with what an owner confirmed, if
  anything ("Only {settings} are confirmed on the {model}."), and ends "Device Center shows the other settings and does not change them. Change them in the {brand} app."
- **An equalizer whose presets this app does not know** is not read: a dash, and why.
- **No noise control, or no equalizer:** no row, and no group without a row.
- **Noise cancelling without its level:** the Nord Buds 3 Pro report Auto and "on" alike when read. The status line says "Noise
  cancelling", the level row says why, and no level is marked until the earbuds report one.
- **A model with gestures only** has More and what is under it; **a model with nothing to set** has a footnote that says so.

States (`#scene=`): `oppo-nord3pro`, `-nord3pro-preset`, `-nord3pro-preset-wait`, `-nord3pro-level`, `-nord3pro-link`
(both switches), `-nord3pro-link-wait`, `-nord3pro-link-phone` (3D audio left to the phone), `-t500` (what only the
maker's list opens: the footnote says that nobody is known to have tried it, and that a change of dual connection may cut the link for a moment;
approved 2026-12-26 by the coordinator, under the owner's delegation), `-t500-link` (the same, before the link is read), `-air5pro` (equalizer not known), `-t01` (no noise control, equalizer read only), `-t110` (one setting), `-encobuds`
(gestures only), `-battery` (nothing to set), `-t01-nc`.

**New copy.** "Preset {n}"; "The earbuds have not said which level is on, so none is marked."; "{Reason}. You can change it in the
{brand} app."; "Device Center does not know this model's presets yet, so it does not read them. You can change them in the
{brand} app."; "The earbuds have not said yet how they switch it, so Device Center only shows it."; "These earbuds leave 3D audio to
the phone, so Device Center only shows it."; "Device Center reads only the battery and the firmware version of these earbuds."

**Built (2026-12-21).** `view::oppo` and `screens::oppo`; the reasons are the guard's (`oppo/guard.rs`, `oppo/guard/lists.rs`).

## Galaxy settings not in the app yet (proposed 2026-12-21, G127 to G130)

G127 (Adaptive), G128 (low latency) and G130 (equalizer presets enabled): approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval for the session, as drawn, then built the same day.
The scenes `galaxy-levels*`, `galaxy-latency-readonly` and `galaxy-ambient*`: approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval,
subject to the coordinator's look at the pictures.
G129 (find my earbuds): approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval, and built the same day.

Four Galaxy Buds settings the app could not show. They appear only through their four "Galaxy …" groups of "Show a state" (or
`#scene=`); every other scene renders as before. Pictures of each scene, both themes: `design/mock/review/<scene>.<theme>.png`.
Which models get which control stays with the command audit (`docs/galaxy-id-audit.md`, `send_gate.rs`): the models drawn are
examples, their names, firmware and values are fictional, and approving a picture does not enable a command.

**1. Adaptive (G127).** A fourth segment, after Noise Cancelling as on the OnePlus Buds 4, with the same icon; with four modes
"Ambient Sound" is "Ambient" (P0-7). No level row is drawn in these scenes: when they were drawn the levels were disputed.
A recording has since settled the Buds4 Pro's, 0 to 4. Its approved level row, with five segments, is in `galaxy-levels`,
`-wait` and `-failed`; the app shows it on the Buds4 Pro whenever Noise Cancelling is confirmed.
Scenes: `galaxy-adaptive`, `-wait`, `-on`, `-failed`, `-stale` (Buds4 Pro); `-model` (Buds2 Pro, which has no Adaptive: three
modes and no line about it); `-unconf` (Buds3 FE: sources disagree, so three modes and the reason) and `-unconf-on` (Buds3 FE
set to Adaptive elsewhere: the reading is shown, no segment is selected).

**2. Low latency (G128).** A switch in a new "Games" group on the Sound page, after Balance.
Scenes: `galaxy-latency`, `-wait`, `-on`, `-failed`, `-stale`, `-noanswer`. A model without it has no group.
`galaxy-latency-readonly` (Buds4 Pro; the Buds Pro until 2026-12-26): a model that dc-api refuses the change for. The row shows the value and no switch, and the
card says why. The other low latency scenes are drawn on the Buds Pro too, as examples of the switch only.

**Ambient level of the Buds2.** The approved ambient slider with that model's own top, 0 to 2 (a real one acknowledges those three:
`docs/galaxy-id-audit.md`, "Ambient level of the Buds2"). Level 3, which the extra-loud setting of another app can set, is told as
"Level 3" with no slider. Scenes: `galaxy-ambient`, `-wait`, `-loud`. No other model's slider changes.

**3. Find my earbuds (G129; approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval, with the
start's wording changed; built).** No source shows Galaxy earbuds answering a start, so a start that was sent is a plain information banner that asks the
user to listen, never "accepted" and never a warning. The only failed start is one that could not be sent. The approved "Find My Buds…" row and dialog of Commute Buds, on the Galaxy page above Disconnect.
The dialog's "Stops" fact becomes "Effect" (rule A4). Refused before the dialog while an earbud is worn or that is not reported,
and again after it if one was put in meanwhile. While it may ring, a banner with Stop is on every page of the device, and the
row has Stop too. Nothing is sent twice by itself.
Changed 2026-12-21 at the coordinator's request, here and on the OPPO-family page: the banner keeps its Stop while an earlier stop
waits (it can be pressed again at any time), and the sound counts as over when the earbuds say they stopped or, on Galaxy, when
both go back in the case. Changed 2026-12-22 by the coordinator, for hearing safety: the case now sends a stop, so `-stop-wait` shows
until they answer or it is given up, and an earbud put in after that brings `-stop-wait` and `-stop-failed` back. No drawing or
copy is new.
Scenes: `galaxy-find`, `-confirm`, `-wait`, `-ringing`, `-stop-wait`, `-stop-failed`, `-stop-unsent`, `-failed`,
`-worn`, `-refused`, `-unknown`, `-away` (an earbud is not connected), `-lost`, `-back` (connected again after a loss), `-model` (a
model Device Center does not ring: the row says why), `-nc`.

**4. Equalizer presets enabled (G130).** The six presets as a working strip with the listening mode's status lines, for a model
where writes are allowed. Scenes: `galaxy-eq`, `-wait`, `-failed`, `-stale` (Buds2 Pro), and `galaxy-eq-readonly`, the approved
read-only state, unchanged, to compare.

**New copy in this proposal (the Adaptive, Low latency and Equalizer rows are approved with G127, G128 and G130, the Find rows
with G129).** Lines not listed reuse approved wording.

| Where | Copy |
| --- | --- |
| Mode name, status words | "Adaptive"; "Adaptive · confirmed by the device"; "Waiting for {name} to confirm Adaptive…"; "{name} did not confirm Adaptive. Still on Noise Cancelling." |
| `galaxy-adaptive-unconf` | "Device Center cannot set Adaptive on the {model} yet, because it has not been checked on this model. Use the Galaxy Wearable app." |
| Low latency | Group "Games"; row "Low latency", "Less audio delay, for games"; footnote "Samsung makes this for its own phones and tablets. On this computer the delay may stay the same." |
| Low latency, change | "Waiting for {name} to confirm low latency…"; "{name} did not confirm low latency. Still off." |
| Low latency, read only | Value "Off" or "On"; "Device Center cannot change this setting on {model} yet." |
| Ambient level above the slider | "Level 3" |
| Find, dialog | "The buds will play a loud sound until you stop it. **Take them out of your ears first.**"; fact "Effect": "Loud sound until you press Stop" |
| Find, starting and sent | "Starting…"; "**The earbuds should be ringing.** {name} does not confirm this, so listen for them. Press Stop when you have found them."; row "Sound sent at {time}"; button "Stop"; sidebar "Find sound sent" |
| Find, stopping | "**Stopping the sound…** Waiting for {name} to confirm."; row "Stopping…"; sidebar "Stopping the sound" |
| Find, stop not confirmed | "**{name} did not confirm the stop.** They may still be ringing. Keep them out of your ears."; row "They may still be ringing"; sidebar "May still be ringing" |
| Find, start not sent | "**The sound could not be sent.** Device Center could not reach {name}. It does not try again by itself." |
| Find, stop not sent | "**The stop could not be sent.** They may still be ringing. Keep them out of your ears." |
| Find, worn | "The right earbud is in your ear. Take both earbuds out first."; "The left earbud is in your ear. Take both earbuds out first."; "Both earbuds are in your ears. Take them out first." |
| Find, refused after the dialog | "No sound was played. An earbud was put in your ear before it started." |
| Find, wear not known | "The earbuds have not said whether they are worn, so no sound can be played."; wear value "Not reported yet" |
| Find, an earbud not connected | "The left earbud is not connected, so it is not known whether it is worn. No sound can be played."; "The right earbud is …"; "The earbuds are not connected, so it is not known whether they are worn. No sound can be played." |
| Find, lines the app adds to the drawn ones (approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval) | Under the row: "No sound was played. It was not known whether both earbuds were out of your ears."; "No sound was played: {error}." The row's line: "Another app has the control channel"; "The earbuds are not connected, so it is not known whether they are worn. No sound can be played." |
| Find, model not rung | The reason `dc-api` gives (`galaxy_can_set_feature`), as on the other Galaxy rows |
| Find, link gone after a start | "**The earbuds may still be ringing.** The connection ended before {name} said the sound had stopped. Device Center can stop it once they connect again."; connected again: "**The earbuds may still be ringing.** The connection ended after the sound was sent, and is back. Keep them out of your ears and press Stop." |
| Equalizer | "{preset} · confirmed by the device"; "Waiting for {name} to confirm {preset}…"; "{name} did not confirm {preset}. Still on {preset}."; "Preset from 14:29 · controls are off while disconnected" (also "… controls come back when it reconnects", "… controls are off while it is not responding") |

**Left open for the owner.**
- "Low latency", or "Game mode" as the approved OnePlus page says? And is the footnote wanted: upstream says the setting works with
  Samsung devices only; nobody has checked it on a computer. (Built as drawn: "Low latency", with the footnote.)
- Find while one earbud is in the case, or both: allowed as drawn; not checked what the earbuds do.
- "Disconnect" stays available while the sound plays: Device Center sends the stop first, then disconnects.
- Adaptive in the tray's quick buttons is not decided here. The touch and hold cycle of the Buds4 and Buds4 Pro has it (5, below); a
  model whose cycle cannot be changed (the Buds3 Pro) keeps the line "… Device Center shows it but does not offer it yet."
  (approved with G127).

**5. The noise control cycle of the Buds4 and Buds4 Pro (G147, approved 2026-12-22 by the coordinator, under the owner's delegation).** The approved group and
its chips, with a fourth chip, "Adaptive". These models take no fewer than two modes for each earbud, so where two are left their
chips are off and the row says why, instead of the refusal under the group that the other models have. Scenes: `galaxy-cycle`,
`-two`, `-wait`, `-failed`, `-stale`. New copy: "At least two modes must stay on."; "Touch and hold steps through the modes you
tick. Each earbud needs at least two."
These scenes review the cycle group only: the rows above it are drawn as on the Buds Pro. In the app they follow the model, so the
Buds4 and Buds4 Pro have no working double tap switch, and the Buds4 Pro no touch lock.

## The page kit for the other brands (2026-12-21, for the coordinator's review)

`pageKit` in `index.html` draws a brand's settings from data in `brands/<brand>.js`: the OnePlus page's rows, states and copy.
The app's side is `crates/dc-app/src/view/kit`. A brand's device is listed only while its page is open, so every scene above is as
before. The format is described over `pageKit`.

New against the OnePlus page: while the link is down, values that were read stay on the page, off and dated, as on the Sony and
Galaxy pages (the OnePlus page drops them for "Not connected"). Copy put together from approved lines: "Values from 14:29. Changes
are off while not connected.", "Values from 14:29. Changes are off until the earbuds send current values.", "Mode from 14:29" (a
strip whose link is up) and "Value from 14:29" (one old row among current ones, in the app only). On headphones the footnotes say
"the headphones".

A row whose value the device leaves out of its answer says "Your device does not report this." (`"key.read": "notreported"`). "{name}
sent a value Device Center could not read." is for a value that came and could not be read. Sentence given by the coordinator,
2026-12-21.

A refusal is said in every state of its row, also over a change that was not confirmed: the newest event wins, and the next change
that is asked for drops the refusal. On the Fast Pair page (`fastpair-refused`) the device's reason so stands in the strip's line, in
place of "did not confirm", and no longer in a row of its own (asked by the coordinator, 2026-12-21).
The OnePlus, OPPO and Realme page, which the kit does not draw, does the same.

## AirPods and Beats settings (G135; approved 2026-12-21 by the coordinator, under the owner's delegation)

`brands/airpods.js`, drawn by the page kit. Scenes: `airpods` and `-wait`, `-failed`, `-adaptive`, `-off`, `-ear`, `-noanswer`,
`-reading`, `-stale` (AirPods Pro 2nd Gen), `-max` (AirPods Max), `-values` (AirPods 3rd Gen; press speed and ear detection), `-battery` (Beats Solo 4),
`-unread` (Beats Studio Buds).

- **Noise control.** Only modes that can be chosen have a segment, as on the Galaxy page: Transparency and Noise Cancelling,
  and Off on the models where it is free. The others have a line under the strip. A device that is in such a mode says so and
  has no segment selected ("Noise control: Adaptive. No option is selected.").
- **Ear detection** never says left or right: the earbuds report two places without saying whose they are.
- **Nothing to change**: with no reading but the battery, the footnote alone.

New copy (everything else is the approved OPPO and Galaxy wording):

| Where | Copy |
| --- | --- |
| Off cannot be chosen | "Off works only while Off Listening Mode is on in the earbuds' settings, which Device Center cannot read. Turn noise control off on an iPhone, iPad or Mac." |
| Adaptive cannot be chosen | "Device Center shows Adaptive but cannot turn it on yet. Turn it on with an iPhone, iPad or Mac." |
| Ear detection | "Both in the ear", "One in the ear, one out of the ear"; places: "in the ear", "out of the ear", "in the case", "not connected" |
| Ear detection, nothing reported yet | "The earbuds report this when one is put in or taken out" |
| Noise control not read (Studio Buds, Solo Pro, Studio 3, Beats 360) | "How {model} reports and changes its noise control is not confirmed" (dc-api's reason) |
| Battery only | "Device Center only shows the battery of this model. Change its settings on an iPhone, iPad or Mac." |

**Settings (2026-12-30, approved 2026-12-30 by the coordinator, under the owner's delegation).** The group "Settings" on the models
that have them: Conversational awareness, Noise cancelling with one earbud, Personalized volume, Volume swipe, Time between swipes and
Press speed (which model has which: `docs/airpods-id-audit.md`). Existing switch and choice rows. The earbuds report these only when
the link opens, so a change may be read back over a new accessory link; the audio stays connected, and the note under the card says so
before anything is chosen. A setting the earbuds did not report has no row. Scenes: `airpods` and `airpods-volume-wait`,
`-volume-failed`. New copy: "Settings", the row titles and lines in `brands/airpods.js`, "Default", "Slower", "Slowest", "Longer",
"Longest", and the note "Device Center reads these when it opens its link to the earbuds, so a change made elsewhere shows after the
next connection. To check a change it may close and reopen that link once. Your audio stays connected."

**Sent only (2026-12-30, approved 2026-12-30 by the coordinator, under the owner's delegation).** Press and hold steps through, and
Automatic ear detection, as the "Send" rows of try-it: an info banner, chips and a Send button. No value is ever marked as the
earbuds'. The line under "Automatic ear detection" says before the choice that music won't pause when an earbud is taken out. Scenes:
`airpods-send`, `-send-sent`. New copy: "Sent only", "The earbuds can't confirm these", "Device Center sends your choice once. The
earbuds never say how these are set, so nothing is shown as their setting.", "Press and hold steps through", "At least two modes. It
applies when press and hold is set to noise control.", "Automatic ear detection", "Off: music won't pause when you take an earbud
out.", "Sent at {time}: {what}. The earbuds can't confirm it.".

**On a Mac (2026-12-30, approved 2026-12-30 by the coordinator, under the owner's delegation).** macOS talks to AirPods itself and
nobody knows what a second link does, so on a Mac Device Center opens its own only after the person chooses it for that device, and
keeps the choice. An info banner of the kit, under the hero: not chosen, the text and "Connect", no settings and no batteries read;
chosen, the text and "Turn off" over the page; given up, the text, the reason, "Connect" and "Turn off". No other system has the
banner. Scenes: `airpods-mac-off`, `-mac-on`, `-mac-stopped`. New copy: "AirPods on a Mac: new, and not tried by us.", "Device
Center opens its own link to the earbuds beside the one of macOS. If your AirPods act strangely, turn this off.", "Connect",
"Turn off", "The link closed twice in a row, so Device Center stopped opening it. Connect tries again.", "The link could not be
opened: {what the system said}. Connect tries again.".

**Pause when an earbud comes out (2026-12-28, approved 2026-12-28 by the coordinator, under the owner's delegation).** AirPods and Beats that say where their earbuds are get the row "Ear Detection" under More and the page that Galaxy
Buds have, with the same two switches. Scenes: `airpods-pause`, `-pause-out`, `-pause-both`, `-pause-unknown`. New copy, because these earbuds do not say which one is
left: "One earbud is out.", and the notification "One earbud of {name} came out.". Everything else is the approved page.

The reason for noise control that is not read was corrected 2026-12-22 and approved that day by the coordinator, under the owner's
delegation.

**Strips and reasons (2026-12-21).** Items 1 and 2: approved 2026-12-21 by the coordinator, under the owner's delegation of mock
approval. Items 3 to 6: done as the coordinator asked on the same day.
1. The segment that is on is drawn at full strength while the strip can be used, on the kit's pages and on the OnePlus, OPPO and Realme
   page (it was at 45%, as if unavailable). It has no hover and no pointer, and a click on it sends nothing. The whole strip is still
   dimmed while it is locked, not connected, or a change waits. The Sony WH-1000XM4 and Galaxy strips already drew it so; the
   pointer over the segment that is on is gone there too.
2. A segment may have a short label, drawn from four segments on ("Wind", "Ambient"), as on the WH-1000XM4 strip. The full name stays
   in the tooltip, the accessible name and the status line. Used by Sony (protocol v2).
3. The kit shows a reason as a sentence: first letter upper-case, unless the first word is a name with its own spelling (dcx, aptX), and a
   full stop. dc-api says "not supported yet" where it said "not ported yet"; what the model itself lacks keeps its own words.
4. A slider's accessible value is the text its row shows ("+5 dB"), not the number of its step.
5. A mode this app does not know does not lock the strip: the user can choose one. The line stays "Noise control: unrecognised value
   (0x04). No option is selected." until the device confirms a choice. `*.unrec: "… locked"` is the other case, a value that dc-api
   could not take as one (`edifier-unrec`, `nothing-eq-unknown`): it refuses a change from it, so the control is off, as in `oppo-unrec`.
6. "These earbuds do not report the equalizer.", without the status number, which is in the log.
7. "Controls for this model are not supported yet." on the Add screen and in `dcx pair` ("controls not supported yet" in its list), where
   they said "not ported yet": approved 2026-12-21 by the coordinator, under the owner's delegation.
8. The OnePlus, OPPO and Realme pages and the Galaxy pages show a refused change as a sentence too.
9. The Sony WH-1000XM4 pages, its Touch Controls page included, show a refused change as a sentence too: approved 2026-12-21 by the
   coordinator, under the owner's delegation. The mock draws no refusal there, so `index.html` is unchanged.
10. The Galaxy pages show dc-api's reason for a setting it does not handle as a sentence ("Not available on Galaxy Buds."), without the
   full stop inside a "More" line and in the device list: approved 2026-12-21 by the coordinator, under the owner's delegation. The
   mock's own short words ("Not reported by this firmware") stay; it draws no other reason, so `index.html` is unchanged.

## Sony (protocol v2) settings (2026-12-21, approved 2026-12-21 by the coordinator, under the owner's delegation; gap G141)

`brands/sonyv2.js`, scenes `sonyv2`…`sonyv2-timer`: the WH-1000XM5, WF-1000XM4 and the other protocol v2 models, on one kit
page. Where a setting is the WH-1000XM4's, the words are its approved pages'. The order is Listening mode, Equalizer, Enhancements,
Speak-to-Chat, Wearing, Battery, Voice notifications; a model has the groups its table entry names.

**New against the WH-1000XM4 pages.**
- "Sensitivity" (Auto, High, Low) and "Duration" (Short, Standard, Long, Off), "How long it waits after you stop talking". One change
  sets both: while one has an unknown value the other is off, with the approved Touch Controls line reworded ("Device Center sets both
  in one change, so duration cannot change until sensitivity has a value Device Center knows.").
- The equalizer bands are the kit's horizontal sliders, titled "400 Hz" to "16 kHz" and "Clear Bass". "DSEE", as the models differ in
  which DSEE they have.
- "The earbuds pause the music themselves."; "Powers off when you take the headphones off. No timer." and "Powers off when you take the
  earbuds out. No timer.". A model with a timer (WF-C700N, WH-CH720N) shows the time as a value
  with "Not confirmed on this model yet, so Device Center only shows it." (changed 2026-12-22, G150; it had chips).
- "Voice notifications", a dash with the plain line of every brand: "Not confirmed on this model yet, so Device Center does not
  show it." The settings that are read say "only shows it".

**WH-1000XM6 and WF-1000XM6** (2026-12-21, approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval).
Scenes `sonyv2-xm6`…`sonyv2-xm6-buds`; they replace `sonyv2-adaptive`, which had both settings read only. Existing kit rows only.
- WH-1000XM6: the listening mode is the same strip, level and voice switch as on the other models. The equalizer is a "Preset" value
  with the reason it cannot be chosen, then ten sliders "31 Hz" to "16 kHz" from -6 to +6, and under the card "A change to a band
  selects the Custom preset."
- WF-1000XM6: the listening mode, the level and the voice are values, the reason once on the mode. The ten gains are one value,
  "Bands", with the reason.

**WH-1000XM4C and LinkBuds Clip** (2026-12-21, approved 2026-12-21 by the coordinator, under the owner's delegation).
Scenes `sonyv2-readonly`, `sonyv2-readonly-noanswer`, `sonyv2-readonly-buds`. These models are only read, so every row is a value and
one footnote says why: "Device Center only shows the settings of this model. Change them in the Sony Sound Connect app." (the app is
"Sony | Sound Connect" in its stores since October 2024, Headphones Connect before). They had the notice that the settings of the model
are not supported yet, and no values. The LinkBuds Clip has no Touch Controls row: that page is drawn for models that take a change.
Changed 2026-12-28: the LinkBuds Clip takes changes (`sonyv2-clip`), so no model is left with the scenes above; the app still has the state.

**Also new.** Connected devices on earbuds: "The list comes from the earbuds. …" (the approved note names the headphones).

**Not drawn by the kit.** Its More group shows About only. In the app it is Touch Controls (as `stouch-page`, on models that have it),
Connection (the WH-1000XM4's row) and About. `stouch-page` keeps its old footnote about `dcx`; the app has the settings there instead.

**What the device lists itself** (2026-12-28, approved 2026-12-28 by the coordinator, under the owner's delegation; so is `sonyv2-clip`). Scenes `sonyv2-own`, `sonyv2-own-wait`, `sonyv2-own-refused`, with the kit's rows only. New groups: "Music" (the codec as a value, "Adaptive volume"),
"Ways of listening" (background music and its room, cinema, voice boost, less leakage; at most one is on, and the note under the card says so), "Touch and gestures" and "Calls"; "Battery" also has
"Battery care" and "Power saving". A group is there only when the device lists something of it. A setting that nobody is known to have tried on the model is named in the line under the page.

**Bose, what the device answers for** (2026-12-28, approved 2026-12-29 by the coordinator, under the owner's delegation). Scenes `bose-own`, `bose-own-wait`, and new rows in `bose-nc700`, `bose` and `bose-qc2`; kit rows only. A new group "Controls" has "Touch controls" and one choice for each button
("Shortcut", "Left shortcut", "Right shortcut", "Action button") with the way it is pressed under it and only what the device lists as options. The other switches join the groups that were there. No model is left with the scene
`bose-reads`; the app still has the state.

## Edifier and Cambridge Audio settings (G138, G139)

Approved 2026-12-21 by the coordinator, under the owner's delegation. Data: `brands/edifier.js`, `brands/cambridge.js`.

- **Edifier** (`edifier`…): one group, noise control. The model is not known, so a line under the strip says so. dc-api's reasons
  ("No Edifier control channel found; reconnect the device to try again.", "These earbuds use noise control modes Device Center does
  not know.") stand in the row, with a dash and no strip.
- **Edifier NeoBuds Pro 3** (`edifier-adaptive`; 2026-12-29): the six chips of `edifier-six` with "Adaptive" in place of "Light" ("Adaptive noise cancelling" in a sentence), and the usual line that nobody is known to have
  tried it. Nothing else is new. Approved 2026-12-29 by the coordinator, under the owner's delegation.
- **Edifier, named models** (`edifier-hp`…, `edifier-six`; added 2026-12-21, approved 2026-12-21 by the coordinator, under the owner's delegation): existing kit rows only. The strip has
  the modes the model takes; six modes are chips. "Sound" has the sound mode, the equalizer and LDAC where the model has them, as a
  value without a control where it is only read. A model with nothing but batteries has the approved notice "Settings for this model
  aren't supported yet; what it reports is shown".
- **Other Melomania models** have no page: the approved notice "This model is recognised, but not supported yet" stands.
- **Melomania A100** (`a100`…): the earbuds never say which noise control mode is on, and a touch on an earbud changes it. No segment
  is ever selected. The status line has the kit's words for a value that is none of the options: "Noise control: the earbuds do not
  say which mode is on. No option is selected.", and after a confirmed change "Noise control: the earbuds confirmed Transparency, and
  a touch on an earbud can change it. No option is selected." A change that was not confirmed says "… did not confirm Transparency.
  No option is selected.", as there is no mode to be "still on". The line belongs to the link it was made on. The footnote claims
  only mono: "Mono shows what the earbuds last confirmed."

## Nothing and CMF settings (approved 2026-12-21 by the coordinator, under the owner's delegation, gap G133)

A page of the kit, in `brands/nothing.js`; scenes `nothing`…`nothing-clip`. What each model has, what can be changed and the reasons
are dc-api's (`crates/dc-api/src/nothing.rs`); a feature a model lacks, or that is not supported on it yet, has no row.
- **Noise control:** Off, Transparency, Noise Cancelling, Adaptive, as on the OnePlus Buds 4, and under it the level (Low, Mid, High)
  while noise cancelling is on. Noise Cancelling from another mode asks for the highest level the model has. Then Personalised noise
  cancelling. The CMF Buds 2a has no levels, so no level row.
- **Sound:** EQ preset, Enhanced bass (a switch and its level) and Spatial audio. On the CMF Buds Neo the bass is
  only read: on or off with the reason, and a dash for the level, "Not known on this model yet." (`nothing-neo`; it was the Buds 2a until 2026-12-24). **Custom EQ:** three sliders from -6 to +6 dB, or one
  value where it is only read.
- **Controls:** In-ear detection, Low latency, Multipoint. On a model that restarts when multipoint changes, dc-api refuses the change
  and `dcx` says why; the page shows the value and the same reason, and no switch. Elsewhere the line under the switch is the approved
  one of "Connect to two devices".
- **Gestures:** each press with the actions the model takes, as chips; values only where changing them is not checked. Action words are
  those of the taps page. **Paired devices:** the list, read only.
- A model that is only recognised (CMF Clip Pro) has no row and the reason as a footnote.

New copy: "Voice and More bass are turned off for this model until they are checked on a real device.", "Turn on Enhanced bass to change
the level.", "The headphones keep one connection at a time.", "You hear it only while the EQ preset is Custom.", "One setting for both
earbuds", "Device Center only shows this one.", the press names ("Left: double press", "Case dial in a call: triple press"), the action
words the taps page does not have ("Noise cancelling or off", "Transparency or off", "Noise cancelling or transparency", "Low latency",
"Volume", "Mute microphone", "Hang up", "Spatial audio", "Next EQ preset", "News", "Channel hop", "Essential Space"), "This computer"
and "Paired". Every other reason is dc-api's own, as a sentence.

## Generic Google Fast Pair device (approved 2026-12-21 by the coordinator, under the owner's delegation; gap G140)

Data and scenes: `brands/fastpair.js`. States (`#scene=`): `fastpair`, `-wait`, `-failed`, `-refused`, `-notworn`, `-some`,
`-unrec`, `-one`, `-nomodes`, `-silent`, `-bare`, `-stale`, `-earlier`, `-reading`, `-busy`.

The device lists its own modes, so the strip has two to four segments: those it accepts at this moment, and the one that is on.
Only Pixel Buds were ever seen answering about noise control, so the page never promises it: three other devices never answer, and
their page is `fastpair-silent`. While reading, noise control is one placeholder and not a strip.

New copy: "Device Center reads only what the device shares through Google Fast Pair. The maker's app may have more settings."; "Device
Center found no setting it can change on this device."; "The device lists no noise control modes" with "Not offered"; "The device lists
no other mode"; "Not accepted right now: Adaptive, Noise cancelling"; "Not reported" for a model ID or a battery that was never sent.
The device's own reasons ("The device does not allow this change right now; it may have to be worn", "The device refused the change; it
may accept it only from its own buttons or a phone") are the ones `dcx` prints.

## Google Pixel Buds settings (G134, approved 2026-12-21 by the coordinator, under the owner's delegation)

Data: `brands/pixel.js`; app: `view::brands::pixel`. What a page has follows what the buds report; what can be changed follows
`dc_api::pixel::refusal`, which knows the models (`docs/pixel-id-audit.md`).
The bands of the presets Bass Reducer and Balanced were corrected to Google's own 2026-12-22, approved that day by the coordinator,
under the owner's delegation.
- **Noise control:** Off, Transparency, Noise Cancelling, and Adaptive only where the buds have shown it. Otherwise the reason is
  under the card.
- **Sound:** Volume EQ. **Equalizer:** seven preset chips, one slider per band (-6 to +6 dB, whole decibels; tenths set on a phone
  are shown and kept), and the last saved bands as a value.
- A write speaks on one row: its band's when one band moves, else the preset's. Last saved bands that equal a preset have no chip of
  their own, and the value names that preset ("Vocal boost (-1 0 +4 +2 0 dB)").
- A setting the buds refuse to report is a dash with their answer. The equalizer is then one row, not six.
- A change the buds refuse shows their reason, not "did not confirm".

Scenes: `pixel`, `pixel-nc-wait`, `-nc-failed`, `-quiet` (no Adaptive), `-nomodes`, `-unworn`, `-refused`, `-unrec`, `-vol-wait`,
`-eq-wait`, `-eq-failed`, `-band-wait`, `-custom`, `-less`, `-reading`, `-noanswer`, `-busy`, `-earlier`, `-lost`, `-nc-off`.

New copy: "Volume EQ"; "Last saved equalizer"; the preset names "Default", "Bass boost", "Bass reducer", "Vocal boost", "Clarity",
"Last saved"; the bands "Low bass", "Bass", "Mid", "Treble", "Upper treble"; "+3 dB"; "Noise control: not available right now. No
option is selected."; "EQ preset: Custom. No option is selected."; "EQ preset: custom or last saved bands. No option is
selected."; "These buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes."; "Adaptive is offered
once the buds report their noise control modes."; "These earbuds do not report noise control."; "noise control is not
available right now; the buds may have to be worn".

**More settings (approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval).** The settings dc-api
reads on a Pixel Buds Pro, Pro 2 and 2a:
- **Equalizer:** the bands move in steps of 0.5 dB, as in Google's app (2026-12-29, approved 2026-12-29 by the coordinator, under the owner's delegation, as is `pixel-2a`).
- **Sound:** Balance (steps of 5), Mono audio, Conversation detection, Case alerts, Case return sound, and Volume notifications,
  which is only shown on every model.
- **Controls:** In-ear detection, Touch controls, Press and hold for each bud, Head gestures.
- **Press-and-hold modes** (G147, approved 2026-12-22 by the coordinator, under the owner's delegation): on a Pro 2 and a 2a a group of its own with a switch for each
  mode, as the buds take the change there. The buds need two modes: the last two that are on cannot be turned off, and say why. On the
  other models, and without a value, it stays one row under Controls that only shows them. Scenes: `pixel`, `pixel-modes-two`,
  `-wait`, `-failed`. New copy: "Noise control off" (a switch named "Off" that is on would say two things); "At least two modes must
  stay on."; "Press and hold, when set to Noise control, steps through the modes that are on."; "When this is off, Noise control
  offers Adaptive only while it is in use." (the buds do not report their modes, so the app knows Adaptive from this list or from the
  mode in use).
- **Connection:** Multipoint, with the Nothing page's lines.
- A setting that is never changed on a model is a value with dc-api's reason. A 2a has every control of a Pro 2
  since 2026-12-29, with the usual footnote about changes that nobody is known to have tried. On a model the app cannot tell, one line under "Other
  settings" says why the rest is not read.

Scenes: `pixel` (a Pro 2), `-quiet` (a Pro), `-2a`, `-unknown`, `-multi-off`, `-multi-failed`, `-hold-wait`,
`-balance-wait`. New copy: the row titles above; "Press and hold, left"; "Press and hold, right"; "Middle"; "30 to the left";
"Voice assistant"; "The same sound in both earbuds"; "Pauses and lets sound in when you speak"; "When an earbud goes back in the
case"; "Nod or shake your head to answer"; "This
notice protects your hearing, so Device Center only shows it."; "Not confirmed on this model yet, so Device Center only shows it.";
"Device Center only shows the settings without a control on this model. Change them in the Pixel Buds app."; "This app could not tell which Pixel Buds model this is, and models differ here."; "Not read: this app could not
tell which Pixel Buds model this is, and models differ here."

## Soundcore settings (2026-12-21, G131, approved 2026-12-21 by the coordinator, under the owner's delegation)

Drawn by the page kit from `brands/soundcore.js`. Which rows and options a model has, and every reason, is dc-api's answer
(`SoundcoreOffer`); the words of the values are those `dcx` prints. Scenes: `soundcore` (Liberty 4 NC), `-custom`, `-tenths`,
`-hearid`, `-wait`, `-failed`, `-band-wait`, `-eq-failed`, `-reading`, `-noanswer`, `-earlier`, `-stale`, `-a40`, `-hearing`,
`-alone`, `-p30i`, `-p30i-manual`, `-p30i-transparency`, `-p30i-normal`, `-checking`, `-q20i`, `-modeonly`, `-readonly`.

- A reason one row has is under its title; one that several rows of a group share is said once under the group; one about the
  whole model is the footnote.
- "Custom" starts from the curve of the preset that plays, so the sound stays as it is, and shows the eight bands. A band is a
  slider in whole decibels; each release sends the whole curve. A curve with gains between whole decibels is shown as values.

| Where | New copy |
| --- | --- |
| Subtitles | "Used by the Manual type"; "Used by the Transportation type"; "Used by the Multi scene type"; "Set by the earbuds in the Adaptive type"; "What a touch control set to Noise control steps through"; "Choosing one turns HearID off"; "Change it in the Soundcore app"; "Hearing protection: change it in the Soundcore app" |
| Options left out | "Not offered: {names}. {reason}" |
| Custom curve | "A band is sent when you let go of it, with the other seven."; "This curve has gains between whole decibels, which this app cannot send. Choose a preset, then Custom, to make a new one." |
| Values | "HearID (set in the Soundcore app)"; "None ({n} remembered)" |

**Options that need a mode** (P30i / R50i NC; approved 2026-12-21 by the coordinator, under the owner's delegation). An option that the
device does not take in the noise control mode it reports keeps its value, is off, and says under its title what to turn on. Copy, dc-api's:
"Turn on Noise Cancelling to change this."; "Turn on Noise Cancelling and choose the Manual type to change this."; "Choose the Manual type to
change this."; the same two with "Multi scene"; "Turn on Noise Cancelling or Transparency to change this."

**Model not known** (scene `soundcore-checking`; approved 2026-12-21 by the coordinator, under the owner's delegation). While a
device that was tried by its name has not named its model, its page has no setting and no battery. New copy: "Model not known yet" in the place
of the model, and "Device Center shows no controls until it knows the model." It is the page of every device that is not identified yet.

### Bose settings (G132, approved 2026-12-21 by the coordinator, under the owner's delegation)

`brands/bose.js`, scenes `bose`…`bose-reads-headphones`. Pictures: `review/bose.*`, `review/bose-qc35ii.dark.png`,
`review/bose-reads.light.png`. Approved lines are reused for "Connect to two devices", "Sidetone", "On calls", "EQ preset",
"Spatial audio" and the pause line. New copy: the row titles "Mode", "Bass", "Mid", "Treble", "Auto pause", "Auto transparency",
"Prompt language", "Announce battery level" and "Left earbud" / "Right earbud" with "In ear" / "Not in ear"; the group titles "Voice
prompts", "Power" and "Readings"; "Answers calls while you wear the earbuds"; "The earbuds switch to transparency when one comes
out"; and the noise cancelling level's reason, which is dc-api's.

More models: scenes `bose-ultra-headphones`, `bose-nc700`, `bose-nc700-off`, `bose-left-out`, and new content for `bose-reads` and
`bose-reads-headphones`; "Connect to two devices" on the QuietComfort Ultra Earbuds is now a value with its reason. Approved
2026-12-21 by the coordinator, under the owner's delegation of mock approval, subject to the coordinator's look. Pictures:
`review/bose-ultra-headphones.*`, `review/bose-nc700.*`. Kit rows only. New copy: "Answers calls while you wear the headphones";
"The headphones pause music when you take them off"; "The level changes only while noise cancelling is on."; "The earbuds do not
reliably report when this one is out."; and dc-api's reasons, said once per reading. Two lines have no scene: "This app does not know
the names of this model's modes." (modes offered as "Mode 0", "Mode 1") and, under Sound on a model that does not report an
equalizer changed elsewhere, "Equalizer read at {time}. A change made in another app shows here only after the next read."

Plain words (2026-12-21, asked for by the coordinator): a setting that is only shown says "Not confirmed on this model yet, so Device
Center only shows it." Where most rows have that reason, the footnote says it once, "Device Center only shows the settings without a
control on this model. Change them in the Bose app.", and the rows are bare values (scene `bose-reads`). Values from earlier and a lost
link keep their own footnote, and the rows then keep the reason. Voice prompts that the headphones never confirm say "The
headphones do not confirm a change to this setting, so Device Center only shows it." (no scene). Sidetone and voice prompts were
values on the QuietComfort Ultra Earbuds until 2026-12-28 (scene `bose`), so `bose-unrec` is now drawn on the QuietComfort Ultra Headphones.

## Sennheiser settings (2026-12-21, gap G137)

Approved 2026-12-21 by the coordinator, under the owner's delegation. Data: `brands/sennheiser.js`, scenes `senn`…`senn-model-off`,
drawn by the page kit. What each model has is in `docs/sennheiser-id-audit.md`, "Models". Review pictures: `review/senn*.png`.

| Where | Copy that is new |
| :--- | :--- |
| Noise control | "Noise mode" (Noise cancelling, Transparency, Off; only where the two are separate switches); "Not heard: Transparency is on"; "Turn off Transparency to change this"; "Outside sound comes through"; "Outside sound comes through. While on, it wins over noise cancelling"; "0% is full noise cancelling, 100% is full transparency" (with "50% is neutral" in the middle on the Momentum 5 and the Accentum Plus, approved 2026-12-22 by the coordinator, under the owner's delegation); "Turn off Adaptive noise cancelling to change this"; "Playback pauses while transparency is on"; "Anti-wind" (Off, Max, Auto) |
| Sound | "Bass boost"; "Equalizer band 1 (lowest)" to "Equalizer band 5 (highest)" (no source names their frequencies in dc-api); "The equalizer and bass boost are heard only while the headphones' sound mode is the equalizer." |
| Controls | "Without it, smart pause, auto answer and auto power off may stop working"; "Playback pauses when you take the headphones off"; "Calls are answered when you put the headphones on"; "Some outside sound comes through during calls"; "Turns off after this long without use" (Never, 15 minutes, 30 minutes, 1 hour) |
| A setting that is only read | "Not confirmed on this model yet, so Device Center only shows it" |
| A model without settings | "Settings are not confirmed on the {model} yet, so Device Center only shows its battery."; "Change them in the Sennheiser app." |
| Model not read yet | the row "Model"; "The settings depend on the model, which the device names after it connects."; "Nothing is read or changed on a model Device Center does not know." |

The list of phones and computers uses the words of the approved Connection page.

Added 2026-12-29, on the same kinds of rows (scenes `senn-sport` and `senn-5`, approved 2026-12-29 by the coordinator, under the owner's delegation): "Sound mode" (as on the Momentum 5 since 2026-12-26), "Immersive audio" ("Sound comes
from around you"), "Head tracking" ("Immersive audio stays in its place when you turn your head"), "Low latency" ("Less delay between picture and sound"),
"Codec" (shown), "Voice prompts" (Off, Tones, Voice and tones; "What you hear when something changes"), "Touch controls" ("Off, taps do nothing"), "Tap sensitivity"
(High, Medium, Low; "High takes a light tap"), "Battery protection" ("The battery charges more slowly and not to the full, so that it lasts longer"), and
"Transparency level" as Low, Medium, High on the models with three steps. A sound mode this app does not set is "A mode of the Sennheiser app".

**The older headphones** (2026-12-29). Scene `senn-hd450`: the page has only the rows that the maker's app has for the model.

**Packets of their own** (2026-12-29). Scenes `senn-m3`, `senn-m3-failed`, `senn-pxc`, `senn-pxc-director`, with the kit's choices and switches: only the rows that the maker's app has for the Momentum 3 and the PXC 550-II. The four
settings of the sound preset "Director" are always there and locked with a reason until that sound is on.

**What each tap does** (2026-12-29, approved 2026-12-29 by the coordinator, under the owner's delegation, as is `senn-hd450`). Scenes `senn-buds`, `senn-tw3`, `senn-sport`, `senn-tap-wait`, `senn-tap-kept`, with the kit's choice rows in a group
of their own after "Controls", the left earbud first: "Left, one tap" to "Right, touch and hold". A tap has only the functions that the
maker's app has for it on that model, so the volume is on "touch and hold" alone. A tap whose function this app could not put back is locked and says so.

## vivo settings (2026-12-21, approved by the coordinator, under the owner's delegation; gap G145)

`brands/vivo.js`, drawn with the page kit, no new component. Three demo devices: a TWS 4 with every setting, a TWS Air3 Pro with noise
control and three presets, a TWS 5 Hi-Fi with a sixth preset. The noise cancelling level is off unless noise cancelling is on, and
"Transparency lets in" unless transparency is on, each with its reason under the title. A level the app does not know locks the
mode, because a change of the mode has to send the level back. Review pictures: `review/vivo.*.png`.

**The models of the maker's list (approved 2026-12-30 by the coordinator, under the owner's delegation).** Scene `vivo-listed`, an iQOO TWS 2: the same rows without
"Noise cancelling level" and "Transparency lets in", and a group only where the model has something in it. No new row kind.

## SOUNDPEATS, EarFun, 1MORE, Technics, Moondrop, Motorola and Baseus settings (approved 2026-12-28 by the coordinator, under the owner's delegation)

`brands/earbuds.js`, drawn with the page kit, no new component and no new state. Three demo devices: a SOUNDPEATS H3 with every group, a POP Clip without noise
control that nobody has tried, an EarFun Air Pro 4. The page is drawn from the list of the model: Noise control, Sound, Controls, Left earbud, Right earbud, Device; a group without rows is
left out. The words are those of the Xiaomi and vivo pages; new are "Movie mode", "Dynamic equalizer", "Bass boost", "Microphone", the kinds "Indoor",
"Outdoor", "Traffic", "Balanced", "Adapts to your ear", "Against wind", the actions "Noise cancelling on or off" and "Call again", and the reasons that begin with "Only shown:".
For 1MORE, Technics, Moondrop, Motorola and Baseus the same page has the rows "Equalizer preset", "Connection", "Audio delay", "Adaptive noise cancelling" and "When an earbud is taken out", all chips or
switches. Noise control with more than five modes (1MORE, the Bowie MH1) is a row of chips instead of the strip.
Haylou, QCY and TOZO have the same page; new is the short word "Transp." on a strip with five modes, where "Transparency" was cut (approved 2026-12-29 by the coordinator, under the owner's delegation), and the switch "Wind noise reduction" (Haylou S40, two QCY models), under noise control. No scene of its own. Approved 2026-12-28 by the
coordinator, under the owner's delegation.
Pictures: `review/earbuds.h3.light.png`, `earbuds.air-pro-4.dark.png`, `earbuds.pop-clip.light.png`, `earbuds.failed.dark.png`, `earbuds.q30.light.png`, `earbuds.az100.dark.png`.

**Older Pixel Buds and Beats** (2026-12-29). Scenes `pixel-a`, `pixel-a-wait`, `pixel-2020`, `beats-serial`: the same page and rows. New are the group "Sounds around you" with a switch for each kind of alert, and the bass level
as a row of choices from -1 to 4, because Google's app has only these six steps.

**JBL with Airoha's chips** (2026-12-29). Scenes `jbl-airoha`, `jbl-airoha-wait`, `jbl-tune`: the same page, with the words of the other JBL page ("Ambient Aware", "TalkThru", "VoiceAware"). VoiceAware is a switch here, because its level is a command of its own.

## Xiaomi and Redmi settings (G136, approved 2026-12-21 by the coordinator, under the owner's delegation)

Data: `brands/xiaomi.js`, drawn by the page kit. Six demo devices: **Metro Buds** (Redmi Buds 6 Play, takes every change it reads),
**Loft Buds** (6 Pro, all but low latency), **Pond Buds** (6 Lite) and **Brook Buds** (Redmi Buds 5), both changed, **Quay Buds** (3 Pro, every
gesture only shown) and **Mill Buds** (Xiaomi Buds 5 Pro, values only). Which model takes what is `docs/xiaomi-id-audit.md`, "Changes per model".
- **Groups:** Noise control, Sound (EQ preset, Low latency), Left earbud, Right earbud. A setting the model does not list has no row.
- **New copy:** the gesture rows "Left single tap", "Left double tap", "Left triple tap", "Left touch and hold" and the same for the
  right (they name the earbud because the one-group page and the chips' spoken names have no group title); the actions "Play or
  pause", "Previous track", "Next track", "Volume up", "Volume down", "Nothing"; the presets "Standard", "Treble", "Voice", "Boost
  volume", "Custom"; "Low latency" with the approved line "Less audio delay, for games"; and dc-api's two reasons: "Not confirmed on
  this model yet, so Device Center only shows it." and "Device Center only shows the settings of this model. Change them in the Xiaomi
  Earbuds app."
- Touch and hold of the 6 Play has "Nothing" and "Voice assistant" after the five others (approved 2026-12-26 by the coordinator, under the owner's
  delegation).
- Where every gesture is only shown and other settings change, the footnote says it once: "Device Center only shows the settings
  without a control on this model. Change them in the Xiaomi Earbuds app." While values are old or the link is lost, the footnote
  says that, and the reason is under each earbud's card.
- Since 2026-12-29 (approved by the coordinator, under the owner's delegation): under the strip a switch "Automatic noise cancelling" ("The earbuds set the level by the noise around you") and the row
  "Noise cancelling level" ("Light", "Balanced", "Deep", or a slider "12 of 20") with "The earbuds confirm this, but on one model the sound did not change. As far as we know nobody has tried it on yours." or, while the earbuds set it, "The level can be
  changed only while automatic noise cancelling is off."; in transparency the value "Transparency type" ("Regular", "Voices", "Surroundings") with "Device Center can't change it yet."; after Sound a group "On calls"
  with "Auto answer" and the line of the OPPO page. No level row while noise control is off (`xiaomi-5`, `xiaomi-5-transparency`, `xiaomi-5-off`, `xiaomi-auto`, `xiaomi-answer-wait`).
- Pictures: `review/xiaomi.dark.png`, `xiaomi-pro.light.png`, `xiaomi-noise-failed.dark.png`, `xiaomi-read.light.png`.

## Why a connected device cannot be read (2026-12-21, approved 2026-12-21 by the coordinator, under the owner's delegation)

- **Held by the computer (in the app, asked for by the coordinator 2026-12-21).** Where the page says "Another app is using the
  device's control channel.", it says "The computer's own Bluetooth service is using the device's control channel." when BlueZ
  itself holds it. Same banner, same places.
- **No answer (in the app, existing copy).** A device whose channel times out through the first five attempts shows as connected
  with the existing "did not answer" copy instead of "Connecting…". The attempts go on every 30 seconds.
- **Refused (in the app and `dcx`, approved 2026-12-21 by the coordinator, under the owner's delegation).** After the same five
  attempts, if the device itself refused the last one, the banner is "**{name} refused the connection.** Device Center tries again
  every 30 seconds. Another phone or computer may be using its controls. If so, close the headphone app there, or disconnect
  {name} from it." Rows without a value say "{name} refused the connection." `dcx` says the same without the promise to try again,
  as the command ends. Scene: Headphones link, "Refused by the device".
  - Counts as a refusal: `ECONNREFUSED` on Linux (BlueZ's "br-connection-refused") and `WSAECONNREFUSED` (0x8007274D) on Windows.
    macOS documents no code for it, so nothing counts there. Everything else keeps its text.
  - The hint: Posandu/earbuds-control (`2cf358e`, README, "Connection refused" means another device holds the control connection,
    most often a phone running the maker's app; Soundcore earbuds). It says "may", as other causes exist.
- **Not opened (approved 2026-12-22 by the coordinator, under the owner's delegation).** After the same five attempts, if the last one failed in the system or the
  system knows no such channel, the device shows as connected and each row gives the reason "the device's control channel could not
  be opened", drawn as a system refusal is. It said "Connecting…" for good. No new scene or component. The attempts go on.

## JBL settings (approved 2026-12-21 by the coordinator, under the owner's delegation of mock approval; gap G143)

Data and scenes: `brands/jbl.js`; scenes `jbl`…`jbl-stale`. A page of the kit with no new component. What a model takes and every reason are
dc-api's (`crates/dc-api/src/jbl.rs`).
- **Noise control:** Noise Cancelling, Ambient Aware ("Ambient" in a strip of four), TalkThru, Off, by JBL's names. On the Tune Flex 2 the level under it, 1 to 7.
  The Wave Buds 2 have Off like the others since 2026-12-22, when a second source showed it (scenes `jbl-modes`, `jbl-modes-off`; before, three
  segments and a line that said why). This change was approved 2026-12-22 by the coordinator, under the owner's delegation.
- **Sound:** the six equalizer presets, spatial sound and the low-volume equalizer, on the models that have them verified. Off and a curve made in
  JBL's app are only named ("Equalizer: Custom. No option is selected.").
- **A change nobody is known to have tried** (since 2026-12-26: the TUNE BUDS, and single settings of the other earbuds): the ordinary rows, and the footnote says so. Until then the TUNE BUDS were
  only read.
- **Read over Fast Pair:** the Fast Pair page, with one more group, "JBL controls", that says why the device's own control link is not used.
- **No control link and no Fast Pair:** one row with the reason.
- **2026-12-29**, 60 more models on the same rows (scenes `jbl-three`, `jbl-new`, `jbl-plain`, approved 2026-12-29 by the coordinator, under the owner's delegation): "Adaptive noise cancelling", "Automatic compensation" ("Makes up for how they sit"), "Pause when taken off" ("Playback
  goes on when you put them on again"). A strip has only the modes of the model. A mode that can only be read is a line above settings that can be changed, without the footnote of a model that only shows.
- **2026-12-29**, touch controls (scenes `jbl-buds`, `jbl-modes`, `jbl-touch-wait`, `jbl-touch-other`): a group "Touch controls" before "More settings" with a row of choices for each earbud, "Playback", "Noise control", "Volume", "Nothing". Under the title stands what each gesture does with the set in
  use. An earbud that does something no set has is locked and says why.
- Pictures: `review/jbl.dark.png`, `jbl-buds.light.png`, `jbl-readonly.dark.png`, `jbl-fastpair.light.png`.

New copy: "Ambient Aware", "TalkThru", "Noise cancelling level" with "6 of 7", "Jazz", "Vocal", "Club", "Studio", "Extreme bass", "Spatial sound" with
"Music", "Movie", "Game", "Low-volume equalizer" with "Changes the sound at low volume", "JBL controls", and dc-api's reasons as sentences: "Device
Center only shows the settings of this model. Change them in the JBL Headphones app.", "No JBL control link was found; close
the JBL app on your phone, then reconnect the device to try again.", "The JBL control link could not be opened; reconnect the device to try
again.", "The JBL control link that was found does not report this device's address.", "The device reports a JBL product number Device Center does not
know.", "The JBL control link did not say which device it belongs to."

## Huawei and Honor (approved 2026-12-21 by the coordinator, under the owner's delegation, G144)

`brands/huawei.js`: a FreeBuds 6i with every setting a Huawei model can have, and an HONOR CHOICE Earbuds X5s Pro, whose noise
control mode is all that can be changed. A model without a setting has no row for it. The scenes are `huawei` (and `-off`, `-wait`,
`-failed`, `-unrec`, `-reading`, `-noanswer`, `-busy`, `-stale`) and `huawei-honor`. Four are in `review/`.

New copy: "Awareness"; the levels "Dynamic", "Cozy", "General", "Ultra"; "Available while noise cancelling is on."; "Wearing
detection" with "The earbuds pause the music when you take one out"; "Left earbud in your ear" and "Right earbud in your ear",
which have a row only once the earbuds have said it; "The earbuds answer this change and do not make it." (Honor's wearing
detection, read only). The names of modes, levels and presets are Huawei's own.

**HONOR Earbuds 3 Pro** (approved 2026-12-29 by the coordinator, under the owner's delegation, with the pictures `huawei_honor_3`). Scenes `huawei-honor-3` (and `-off`, `-wait`,
`-failed`, `-unrec`). New on the page, all of kinds that other pages have: "AI awareness" with "The earbuds go to awareness while you speak"; "Goes back after" with "5 seconds", "10 seconds" and "30 seconds", greyed with
"Available while AI awareness is on." while it is off; the group "Gestures" with "Double tap, left", "Double tap, right" ("Play or pause", "Next track", "Previous track", "Voice assistant", "Nothing"; only what the earbuds
list), "Press and hold" ("Noise control", "Nothing") and "Noise modes to step through" ("Noise cancelling, awareness and off", "Noise cancelling and awareness", "Noise cancelling and off", "Awareness and off": always at
least two). The levels are Honor's words, "Intelligent", "Cozy", "Moderate", "Ultra", on this model alone. While noise cancelling is off and the earbuds have not said their level since connecting, the level says "Available
while noise cancelling is on. These earbuds have not said their level since they connected, so a change of the mode sets it to Intelligent." A value this app does not know is shown as that and is not replaced; the other
earbud can still be changed. The strengths of the CHOICE X5 Pro and X5s Pro stay closed: the sources disagree.

**Huawei gestures** (approved 2026-12-29 by the coordinator, under the owner's delegation). Scenes `huawei-gestures` (and `-unrec`, `-pinch`, `-clip`). The group "Gestures" of the Honor page
with more of its rows, only those the model has: "Double tap", "Triple tap", "Press and hold" and "Noise modes to step through", each with ", left" and ", right"; "Swipe", one for both or one for each earbud ("Volume",
"Next or previous track", "Nothing"). "Double tap" is one row on the FreeBuds 7 and Pro 5. The modes are greyed with "Available while press and hold is set to noise control." The pinches are switches: "Pinch once" ("Plays
or pauses"), "Pinch twice" ("Next track"), "Pinch three times" ("Previous track"); "Pinch and hold, left" and ", right" are choices. Two values for one setting are both said ("Left: Play or pause. Right: Nothing") and
no choice is marked. A gesture the earbuds give no answer about has its row with "did not answer" and no control.

**FreeBuds 3i gestures** (approved 2027-01-02 by the coordinator, under the owner's delegation). Scene `huawei-gestures-3i`. The group "Gestures" with "Double tap, left" and ", right" (also "Noise control") and one "Press and hold", whose choices are noise modes:
"Noise cancelling and off", "Noise cancelling, awareness and off", "Noise cancelling and awareness", "Awareness and off", "Nothing". Only what the earbuds list is offered.

**FreeBuds Studio touch controls** (proposed, not yet approved). Scene `huawei-studio`. The group "Gestures" with one switch, "Touch controls", under it "Off locks them: a touch on the headphones does nothing".

## Add device: no line about dcx (2026-12-21)

Approved 2026-12-21 by the coordinator, under the owner's delegation. The app had two lines the mock never drew (G52 (b)): "In the dcx command-line
tool for now, once it is confirmed as that model. Untested on hardware." and "Its settings are in the dcx command-line tool for now." Every brand has its
page now, so both are gone and the mock's own lines for a model with controls stand for every model that can be changed.

## Jabra (approved 2026-12-21 by the coordinator, under the owner's delegation, G146)

`brands/jabra.js`, scenes `jabra`…`jabra-other`, with the kit's rows only: a model that can be changed (noise control with HearThrough and its
level, equalizer presets), one that is only read, and one known by its name alone. A side the earbuds did not name is "not reported". Four are in
`review/`.

**The other models** (2026-12-29, approved 2026-12-29 by the coordinator, under the owner's delegation). Scenes `jabra-7`, `jabra-old`, `jabra-old-wait`, `jabra-curve`, `jabra-headset`, `jabra-headset-failed`, with the kit's choices and switches: each model has the rows that the maker's
app has for it. Older models have "HearThrough" or "Noise control" as a choice under "Noise control", as they do not have the newer modes. Headphones have their own words ("Wear detection", "Pause when taken off", "Mute by
taking the headphones off"). An equalizer that this app does not know is one row with the reason. No model is only read any more, so `jabra-read` is gone.

**Models that list what they have** (2026-12-29). Scenes `jabra-gaia` (Elite 5), `jabra-gaia-wait`, `jabra-gaia-few` (Elite 3), with the rows of the other models only: "Noise control" as a choice of three, or a switch "HearThrough" on a pair without
noise cancelling, then the level. A row is there only for what the earbuds list. The equalizer has the presets and five sliders, as on the other models, with the names and the ends that the earbuds
report (also `jabra-gaia-band-wait`); nothing says there that a preset turns it on, and the note says that Device Center cannot tell whether it is on. No model is known by name only any more, so `jabra-name` is gone; the app still has the state.

**Own equalizer of the Elite 8 Active** (2026-12-29, approved 2026-12-29 by the coordinator, under the owner's delegation). Scenes `jabra` and `jabra-band-wait`: under the presets a slider for each of the five bands, as on other brands. A band is sent when the slider is let go, with
the gains the other four have. The line about a change is under the band that was moved, or under the presets when a preset was chosen, never under both. The last band is called "Highest": the earbuds give it a
centre above what people hear.

**More settings of the Elite 8 Active** (2026-12-28, approved 2026-12-28 by the coordinator, under the owner's delegation). Scenes `jabra` and `jabra-extras-wait`, with choices and switches of the kit: under "Noise control" what the music does, one earbud and the button; the groups
"Calls" (own voice, sound, adaptive volume, answer, mute, reminder) and, in "Controls", when the earbuds turn off and what they say.

## Newer Galaxy settings (2026-12-29, approved 2026-12-29 by the coordinator, under the owner's delegation)

`brands/galaxy-more.js`, scenes `galaxy-more-sound`, `-band-wait`, `-siren`, `-ear`, `-ambient`, `-gestures`, `-gesture-failed`, with switches and sliders of the kit. One demo device stands for one Galaxy page; the
groups come under the approved groups of that page, and a model has only the rows its own app has. "Your own curve" comes right under the presets, and only while "Custom", the seventh button of the preset strip, is
chosen; the other groups of the Sound page are under it and above "Balance". On models that are pinched the gestures say "pinch", on the others "tap" and "touch". On the Buds3 Pro and Buds4 Pro the custom ambient
sound has no "Tone" and its note names the conversation boost. Turning "Listen for sirens" off opens the dialog of "Connect to two devices" (Bose) with the title "Stop listening for sirens on <name>?", the facts
Device, Model, Part "Both earbuds", Effect "Sirens do not bring ambient sound", and "Turn Off".

## Gaming headsets with a USB dongle (approved 2026-12-22 by the coordinator, under the owner's delegation, G152)

`brands/headsets.js`, scenes `headset`…`headset-hyperx-unsaid`, group "Gaming headsets with a USB dongle". Seven headsets show every
combination a model can have: all four things (Arctis Nova 7 Gen 2), only read (Nova 7 with its first firmware), sidetone and timer with a
battery in words (G733, PRO X Wireless), battery only (Void Elite), on or off only and a timer without "Never" (Cloud III S), timer only (Cloud Alpha Wireless). Names are the models' own, because a
dongle has no name of its own; values are fictional. Pictures: `review/headset*.png`.

Different from a Bluetooth device's page:

- No "Open Bluetooth Settings", Disconnect, Forget or About: the headset is there when its dongle is plugged in.
- The line under the name says "On · read 14:32", never "live": the headset is asked once a minute.
- A battery the headset reports as a word is a word, without a bar and without a percentage: "Critical", "Low" (both in the red of the Batteries page), "Normal",
  "High", "Full". While a Logitech or Corsair headset charges, it says no level: a dash with "charging, level not reported while charging".
- The balance is only read: it is a dial on the headset.
- Four ways to be absent, each with its banner: "The headset is off or out of reach.", "The headset does not answer.", "The dongle is unplugged.",
  "Linux does not let Device Center open this headset's dongle." with what to do. The last can still have a battery, "Linux's own reading".
- Cloud III S: asked for its sidetone since 2026-12-24. One that does not answer says it only after a change, so before that no option is selected and the line says why.

Changed with the approval and while building (approved 2026-12-22 by the coordinator, under the owner's delegation): a "Low" or "Critical" word has the Batteries page's red, and "Critical" is that page's
word ("Nearly empty" before). In the sidebar and on Home a headset is listed like any device, with the charge and nothing else, or, while it cannot
be read, with the short line ("Off", "No answer", "Dongle unplugged", "No access to the dongle"); its card has no Connect button, because there is
nothing to connect. New scene `headset-failed`: the system reports an error ("Not readable", "Device Center could not read this headset."); it came
after the first approval. The banner of a dongle without access says "The battery above is Linux's own reading." ("below" before). Home's "Needs
attention" has a row for a low headset ("Logitech G733 battery is low", "… is critical" for that word, "… is low (15%)" for a percentage; "Read at
14:32") and for each change it did not confirm ("Hear your own voice: still Low"), after the Bluetooth devices' rows; scenes `headset-home-low` and
`headset-home-failed`. One that is off or unplugged is no row. A headset that goes away keeps "Values below are from 14:29." also under "does not answer" and "does not let".

New copy: "Hear your own voice" with "Also called sidetone or microphone monitoring"; "Off", "Low", "Medium", "High"; "Balance" with "Turn the dial on
the headset to change it"; "Turn off when not used" with "Minutes until an unused headset switches itself off" and "Never"; the banners above; "Changes
are off while the headset is off." and its three siblings; and dc-api's reasons as sentences.

### More makers (approved 2026-12-26 by the coordinator, under the owner's delegation)

Scenes `headset-maxwell2`, `headset-inzone-h9`, `headset-inzone-h9-ambient`, `headset-inzone-h9-wait`, `headset-inzone-h9-failed`, `headset-inzone-buds`, `headset-inzone-h5` and
`headset-razer`; pictures `review/<scene>.png`. No new kind of row: noise control is the strip of the earbud pages, the rest are the choice, slider, switch and value rows. New on a headset's page:

- **Balance** can be a slider where the headset takes a change: "Left is more game, right is more chat", with "Even", "Game +2", "Chat +2" (steps from the middle).
- **Noise control** with the level of ambient sound and "Focus on voices", both locked with "Only while ambient sound is on" in the other modes.
- **When it is switched on:** noise control and Bluetooth, each with "As it was". **Voice prompts**, **Noise filter** of the microphone, **Block Bluetooth calls**, **Light on the dongle**.
- **INZONE Buds** are "Earbuds with a USB dongle" and have three batteries. In the sidebar, on Home and for the warning of a low battery the lower earbud counts, never the case. Whether they charge is not said by the headset, so nothing is said. The footnote: "The level of the case is from when an earbud was last put in."
- **Razer BlackShark V3 Pro** (`headset-razer-v3`, same layout): "Noise control level", locked with "Only while noise control is on"; "Game sound during a call"; "Function key" as a value row with the reason why it is only shown (**approved 2026-12-29 by the coordinator, under the owner's delegation**); and a footnote that says why it is asked only once.
- **More than is offered:** a sidetone that another program set above the maker's limit (11 to 15 on a BlackShark V2 HyperSpeed, whose slider ends at 10; `headset-razer`, **approved 2026-12-29 by the coordinator, under the owner's delegation**) is shown as its number alone, "13", with the slider at its end. Nothing is changed by itself.
- **Razer BlackShark V3 X** (`headset-razer-v3x`, same layout, **approved 2026-12-26 by the coordinator, under the owner's delegation**): "Noise filter" as a switch, and the switch "Power saving" in the group "Power". Since 2026-12-28 also the ten bands of its equalizer, as on the other headsets that have one; on an INZONE H9 II and the Buds the choice "Language" under "Voice prompts", and on an Audeze Maxwell a slider in place of that switch (**approved 2026-12-29 by the coordinator, under the owner's delegation**).
- **Razer Barracuda X (2022)** (`headset-razer-remote`, same layout, **approved 2026-12-26 by the coordinator, under the owner's delegation**): the footnote says "It is read every five minutes and when you open this page.", because its receiver has to be put in another mode for each reading.
- **Razer BlackShark V2 Pro for PlayStation** (`headset-razer-ps`, same layout, **approved 2026-12-26 by the coordinator, under the owner's delegation**): battery only, "Not reported yet" until it tells one, and the footnote "It tells its battery by itself, when it is switched on and when the level changes. Until then it is not known."
- **Astro A50** (`headset-astro-a50`, `headset-astro-a50-gen5`, same layout, **approved 2026-12-26 by the coordinator, under the owner's delegation**): "Microphone level" and "Noise gate" with the microphone; a group "What the stream port carries" with four sliders.
  Two footnotes: "A change lasts until the base loses power. To keep it, save it in the maker's app." and, on a generation 3, 5 and A50 X, that the base does not say whether the headset is on. There the short line is "Base answers", never "On", and after the level in the sidebar, on the Batteries page, in the tray and in `dcx` "may be off", as the coordinator asked. A low battery warns there only once the level went down.
- **A Maxwell 2 on Linux whose headset is off** (`headset-maxwell2-seems-off`): only its other interface is there, which stays closed on purpose. "The headset seems to be off." with "Switch it on. Device Center
  can only open its dongle while the headset is on.", never how to mend the access; "Seems off" in the short line.
- The footnote says "Others have changed these settings on this model, but nobody has yet with Device Center." where a source shows a real one, and the known "As far as we know, nobody has tried these changes on this
  model yet." where none does (the PlayStation dongle of the Maxwell 2).

### Further settings of 2026-12-28 (no new kind of row; described to the coordinator with the report of the part)

Scenes `headset-nova-pro`, `headset-nova-pro-preset` (another preset than "Custom") and `headset-g933`, **approved 2026-12-28 by the coordinator, under the owner's delegation**; the scenes of the Nova 7 Gen 2 and the G733 have the new rows, too. Choice, slider, switch and value rows only. New on the page:

- **Groups:** "Line-out", "Screen of the base", "Lights", and "Set on the headset" for what is only read (noise control, ambient level, muted microphone). "Battery in the base" is a value row under "Power".
- **Equalizer in the headset**, "Equalizer for Bluetooth", "Equalizer of the microphone": last on the page, a slider for each band with its frequency as the title and its gain in dB. An equalizer that was not read is one dash row, not ten.
  On a Nova Pro Wireless the bands are locked with "Only while the equalizer is on Custom."
- **"Read when the headset is switched on, and after a change."** under each group that is not asked for once a minute.
  Where a group says so, the last line of the page is "Every setting shows what the headset last confirmed. Everything else is read once a minute."
- **Bluetooth equalizer of a Nova 5** (`headset-nova5`, **approved 2026-12-29 by the coordinator, under the owner's delegation**): value rows in place of the sliders, and under them "Read when the headset is switched on. It is
  only shown on this headset, because one source alone says how it is changed."
- **A Nova 5 is asked less often** (`headset-nova5`, the last line, **approved 2026-12-29 by the coordinator, under the owner's delegation**): "It is asked for them when it is switched on and after a change, and once a minute only for its battery and the balance, because asking often can make it crackle."
- **Voice prompts of a HyperX Cloud Alpha** (`headset-alpha`, **approved 2026-12-29 by the coordinator, under the owner's delegation**): the switch of the INZONE pages, between "Microphone" and "Power".
- **A change that moved more than one band:** the red line under the slider says "The headset changed more than was asked. The old equalizer was put back." or "… could not be put back." When nothing can be read after that, the sentence is under the one row that then stands for the
  equalizer. No new kind of row; the line is the one of a refused change.
- **An earlier change that was not stored yet:** when a change fails while a confirmed one still waits to be stored, the line about the failed one ends with "An earlier change may be lost when the headset is switched off." (words of the coordinator, 2026-12-29). Never when nothing waited.
- **Arctis GameBuds buttons** (approved 2026-12-29 by the coordinator under the owner's delegation). `headset-gamebuds` shows left and right single and double presses. Each row changes one action on both connections. The `-wait`, `-failed`, `-unknown` and `-missing` scenes cover a pending change, failed confirmation, an action that cannot be restored and missing readings.
- **The ear cup microphone of a Nova Elite** (`headset-nova-elite`): no new kind of row, one more "Send" row under "Microphone".
- **Noise control of the later Arctis** (`headset-nova-omni`, `headset-gamebuds`, **approved 2026-12-28 by the coordinator, under the owner's delegation**): the strip, with a level for noise cancelling and one for ambient sound, each locked while the other is on.
- **A headset that says most, but not all, of how it is set** (the same scenes): its page as always, and below it the "Send" rows of what it does not say, under "This headset does not say everything it is set to." The first Nova 7 (`headset-steps`, **approved 2026-12-28 by the coordinator, under the owner's delegation**) has more of these
  rows; rows of one group share its title.
- Where nobody is known to have tried them: "As far as we know, nobody has tried … on this model yet." under the last group.

## Desktop widgets (approved 2026-12-22 by the coordinator, under the owner's delegation)

The KDE Plasma 6 widget (`widgets/plasma`) and the Waybar module (`dcx waybar`). Not in `index.html`: the two pictures
`review/widgets-plasma.png` and `review/widgets-waybar.png` are the mock, one picture per state, drawn over stand-ins (neither
widget has run in Plasma or Waybar). The Plasma panel icon is a plain battery unless the device it shows is headphones or
earbuds, which get the headphones icon. The "Polybar / plain" lines in the Waybar picture are the output of `dcx waybar --plain`, for any other bar.
No devices hides the Waybar module; the bar names the lowest device and counts the others ("+2").

## Batteries: every wireless device (approved 2026-12-22 by the owner in the battery session, gap G151)

`batteries.js`, scenes `bat`…`bat-os` ("Batteries" in the state list). Drawn only while one of them is open; no approved scene
changes. What each state means is dc-api's (`dc_api::peripherals`, `docs/json.md` "Batteries").

- **Where:** "Batteries" in the sidebar under Home, with a badge that counts the low ones. In the rail (under 900 wide) it is the icon.
- **Page:** "Headphones and earbuds" (the app's own devices; a click opens the device's page), "Other devices" (mouse, keyboard, game
  controller, headset on a dongle, pen; no page, so no chevron, but for the headset, below) and "Not connected". A device the app runs itself is in the first group
  only. The line under each name says the kind, then "live", "read 1 min ago" or why there is no value.
- **A percentage** has a bar and a number; red at 15% and under, orange at 30% and under, as on Home. **A word** ("Critical", "Low",
  "Normal", "High", "Full") is for a device that gives no percentage: no bar and no number; "Low" and "Critical" are red. The tooltip and
  the accessible name say "the device gives no percentage".
- **Charging:** the green bolt and "charging". A battery that charges is not counted as low.
- **Unknown:** a dash and "battery level not reported", never 0%.
- **Old values:** grey, without colour in the bar, with "values from 14:29". A device that left stays under "Not connected" until the app
  closes. When the system stopped answering, whether the device is there is not known, so the group is "Last known".
- **First read:** one row, "Looking for other devices…".
- **None:** "No wireless devices" with the button to add headphones.
- **The system's battery service:** missing with the kernel's list in its place (a note), missing (a warning), not answering (a warning), and
  Windows and macOS, where this is not available yet (a note). The app's own devices are listed in every case.
  Since 2026-12-28 the app reads game controllers there itself; they are rows like any other. One that does not tell its level has the dash and
  "battery level not reported" of every unknown battery, and the tooltip says why. This and the two sentences "Only headphones, earbuds
  and game controllers are listed." and "Only headphones, earbuds, game controllers and some mice and keyboards on USB are listed.": approved 2026-12-28 by the
  coordinator, under the owner's delegation.
- **Tray popover:** the approved cards of the app's own devices, then "Other devices": one line each, connected ones only, the low ones
  first, five at most and then "2 more". "All batteries" and "2 more" open the page. With no other device the section is not there; when they cannot
  be read it says so in one line. On Windows and macOS there is no section.
- **Not drawn:** alerts. They use the approved notification with the approved thresholds; a device that gives a word warns at "Low" and at
  "Critical". Its text is "Desk Keyboard battery is low", with no number, and the existing alert settings cover these devices too (both decided by the owner
  2026-12-22).

Pictures: `review/batteries*.png`, both themes.

New copy: "Batteries"; "6 connected · 2 low"; "Headphones and earbuds"; "Other devices"; "Last known"; "Not connected"; the kinds "Mouse", "Keyboard",
"Game controller", "Headset", "Stylus", "USB dongle"; the five words; "live", "read 1 min ago", "charging", "battery level not reported", "case not
reported", "values from 14:29"; "Looking for other devices…"; "No wireless devices" with "Headphones, mice, keyboards and game controllers
appear here when they are connected." or "Headphones and earbuds appear here once they are paired."; "Add headphones or earbuds"; "Some Bluetooth devices may
be missing here. The system's battery service (UPower) is not running."; "The batteries of other wireless devices cannot be read. The system's battery
service (UPower) is not installed or not running."; "The batteries of other wireless devices are not current. The system's battery service (UPower) did
not answer."; "Only headphones, earbuds and game controllers are listed. The batteries of other wireless devices are not available on this system yet, only on Linux."; in
the tray "All batteries", "2 more", "Other batteries cannot be read", "Other batteries are not current".

**A headset on a dongle has a page (approved 2026-12-22 by the coordinator, under the owner's delegation, G152).** Its row on the Batteries page has
the chevron of the app's own devices and opens that page, and so do its line in the text menu and its line in the popover, where no line has a chevron.
The system's other devices stay without a link.

**Text menu (approved 2026-12-22 by the coordinator, under the owner's delegation).** What Linux trays show: scenes `menu-bat`, `menu-bat-low`,
`menu-bat-many`, `menu-bat-unknown`, `menu-bat-silent`, `menu-bat-none`. After the app's own devices: "Other devices" (greyed out), one line each ("Desk Mouse:
62%", "Desk Keyboard: Low", "Sofa Controller: 35%, charging"), the low ones first, five at most, then "All batteries". A line opens the page, as
"All batteries" does; a headset's opens the headset's own page. A value that is not current or not known is "—", as in the lines of the app's own devices. With no device to list there is
no section. Pictures: `review/batteries-menu*.png`.

Built 2026-12-22 (`view/batteries.rs`, `screens/batteries.rs`, `widgets/charge.rs`, the tray's section in `screens/tray.rs`; snapshots
`batteries*` and `tray_popover_others*`). Words the build needed that no scene draws (approved as written 2026-12-22 by the coordinator, under the owner's delegation): for the app's own
devices "not responding", "reconnecting…", "connecting…", "left not read yet" and "could not be read" (the device's page says why); the kinds
"Tablet", "Speaker", "Phone", "Watch", "Band", "Ring", "Microphone" and "Device", with the battery icon where no kind is drawn; and the
body of a word-only alert, "Read at 14:32." The other devices are listed by name. The popover is drawn and tested but no Linux
tray can show it (G114); the text menu lists the same devices.
## Sound correction (approved 2026-12-22)

Approved 2026-12-22 by the coordinator, under the owner's delegation, minus the GraphicEQ scene
(`sound-graphic`, removed: a GraphicEQ file is refused with the "File refused" banner). The level
line warns that turning it off makes the sound louder. The app also offers, not drawn in the mock:
"Choose…"/"Change…" lists the other imported profiles under the row; a desktop without a file
chooser says to use `dcx soundfix import`.

One row on a headphone's page, "Sound correction", and its page (mock: on Studio Cans; scenes
"Sound correction", `#scene=sound-on` and the others). This computer filters what it
plays to those headphones from an imported ParametricEQ.txt file. The page always says that it is
done by the computer and is not a setting of the headphones; the device confirms nothing here, so
"on" is shown only once PipeWire shows the filter linked into the headphones. One pair at a time.
The level note gives the preamp the computer really uses, which can be lower than the file's.

## Back to Home on a device page (2026-12-22, gap G154)

The owner missed a back button on a device's main page and asked for one ("Add the Home button", 2026-12-22). `devBar`: the bar of
every device page, a headset's on a dongle too, has the `.back` capsule "Home", at the place and in the style it has on a sub
page. Scrolled past 150 px, the device's name stands beside it as before. The page starts at 64 px, as a sub page does, and no
longer moves when the name appears. Home, Batteries, Settings and Add a device have no back capsule. The device-page pictures
in `review/` and the mock side of `design/compare/` are older than this and do not show it.

## OPPO-family earbuds that do not name their model (approved 2026-12-22 by the coordinator, under the owner's delegation, gap G155)

The page of OnePlus, OPPO, realme or DIZO earbuds that have not said which model they are no longer sends anyone to `dcx`: the app has a
page for every model of the family. In the place of the settings, the banner of `soundcore-checking`: "Device Center shows no controls
until it knows the model." while they are being asked or are not connected. New copy: "The earbuds did not say which model they are, so Device Center shows no controls"
once the first read is over, and "Device Center does not know this model yet, so it shows no controls" for a product id that is not in
the table. The battery they send is shown, with the parts it names. No scene of its own.

## OPPO-family earbuds recognised by their name (approved 2026-12-23, changed 2026-12-24, both by the coordinator, under the owner's delegation, gap G156)

Some earbuds never say which model they are (issue 207). When they are on the family's service and their Bluetooth name is, letter for
letter, the full name of one model, they have that model's page under an info banner, right below the hero. There are two cases:

- **A model an owner has confirmed** (approved 2026-12-24 by the coordinator, under the owner's delegation): the model's usual page, with
  its controls. Banner: "These earbuds are recognised by their name. Only settings they have reported can be changed." What the earbuds
  did not report has a dash with "{name} did not report this setting."; a value that cannot be read has the usual line and its control is
  off; what is only read on the model is read only here too, with the usual reason. No "Find My Buds…": it has no value the
  earbuds could report first. Touch Controls is the usual page; a gesture with an action the model does not offer has its chips off and
  the line "{gesture}: unrecognised value (0x0D). It can be changed once the earbuds say which model they are."
- **Any other model** (approved 2026-12-23): read only, the values-only page of `oppo-unconf`, for each setting a value or a dash, no
  control. Banner, and footnote of Touch Controls: "These earbuds are recognised by their name, so changes are off until they say which
  model they are."

In both:

- A value is what the earbuds reported, never a guess from the name.
- The line under the name stays "OPPO, OnePlus, Realme or DIZO earbuds": the earbuds have named no model.
- Once they do, the page is the model's usual one, without a restart. If it is another model than the name says, a change that still
  waited is not sent.
- Renamed earbuds, and a name two models share, are not guessed: G155's line stays.
- Earbuds that are connected and send nothing at all have the approved "Not responding…" banner until a byte comes; the link is
  opened again meanwhile.

Scenes: `oppo-byname`, `oppo-byname-unread` (noise control sent a value this app cannot name), `oppo-byname-none`, `oppo-byname-touch`, and
for the second case `oppo-byname-ro`, `oppo-byname-ro-touch`. Pictures: `review/oppo-byname*.png`. The mock's sidebar and back button keep
its device's name, Trail Buds; in the app the name is the same everywhere.

## Mice and keyboards (approved 2026-12-23 by the owner)

`inputs.js`, 70 scenes in seven groups "Mice and keyboards: …" of the state list, all named `in-…`. Drawn only while one of them is open; no approved scene
changes. Names are the models' own, values are made up. Pictures: `review/input-*.png`, both themes, one per main page; every other state is a scene.

**What the controls carry.** On the two device pages every control is an `InputField` of `crates/dc-core/src/input.rs`, drawn only for an `Offer`. An offer with
`read_only` is its value and the reason, without a control. On the page about what a key does, names, reasons and actions are those of
`crates/dc-core/src/input_keys.rs`. How deep a key must go is set for one key or several at once, and only where `InputKeys::limits` is there; elsewhere it is only
shown. Several keys at once: "Several magnetic keys at once" below.

| Page | Scenes |
|---|---|
| Mouse (Basilisk V3 Pro) | `in-mouse`, `-reactive` (colour and speed), `-colour` (any colour), `-stages` (add, change, remove), `-axes` (two DPI values) |
| Its profiles | `in-mouse-profile`, `-wait`, `-failed`, `-reading`, `-one`, `-unsaid`, `-stages` |
| Its states | `in-mouse-wait`, `-failed`, `-poll-wait`, `-poll-failed`, `-reading`, `-asleep`, `-unplugged`, `-noaccess`, `-noanswer`, `-error`, `-readonly`, `-untried`, `-forgets` |
| Keyboard (MonsGeek M1 V5 HE) | `in-keyboard`, `-battery` (a Razer one with a receiver and fewer settings), `-wait`, `-failed`, `-effect` (one without a name), `-unplugged`, `-noaccess` |
| What a key or button does (FUN60 Ultra, Basilisk V3 Pro) | `in-keys`, `-letters`, `-none`, `-fn`, `-fixed`, `-wait`, `-failed`, `-reset`, `-unplugged`, `-reading`, `-error`; `in-buttons`, `-left`, `-macro`, `-untried`, `-forgets` |
| The original is not known; several layers | `in-keys-older`, `-older-two`, `-layers` |
| Key depth | `in-depth`, `-wait`, `-failed`, `-shallow`, `-unplugged`, `-reset`, `-read` |
| Depth of several keys | `in-depth-several*`, see "Several magnetic keys at once" |
| Cannot be controlled yet | `in-other`, `in-other-battery` |
| Home and Batteries | `in-home`, `-attention`, `-asleep`; `in-batteries`, `-asleep` |

**Behaviour.**

- A change waits with a dashed outline and "Waiting for {name} to confirm …"; the old value stays marked. If it is not confirmed: "{name} did not confirm …. Still …."
  and "Try again". While one change waits, the others are off, as in the page kit.
- **DPI now:** a slider, finer at the low end, and a number with − and +. When the mouse reports two values, for left-right and forward-back, both are shown and set
  apart; the app does not offer to split one value.
- **DPI stages:** a click uses a stage now. "Add or change…" opens the list: a value per stage, remove, add. Nothing is sent until "Save", then the whole list goes in
  one write, because that is what the type and the mouse take. The last stage cannot be removed; at the most stages of the offer, "Add a stage" is off.
- **Lighting:** one button per part with its light now; the settings under them are of the chosen part. Colour and speed are there only for an effect that uses them.
  A colour the device does not report: a dash and no mark. "Other colour…" sends nothing until "Use it".
- **Asleep or unplugged:** old values stay, off, with "Values from 14:29". **Not read yet, no access, no answer, error:** no settings are drawn, because which ones the
  device has is not known.
- **Battery by cable:** a keyboard that does not give it says "The battery can't be read by cable." in place of a number.
- **What a key does:** choose a key in the drawing, then an action from a list. The app does not ask to press a key, because it never reads what is typed. A key that
  cannot be changed says why and has no list: of the 13 buttons of a Basilisk V3 Pro seven can be changed, and the left click never. An action that cannot be chosen
  here (a macro, a DPI step) is named in words, and no action is marked in its place. "The original" is what a key did before the first change made here. "Put the
  original back" is for the chosen key, at once; "Put every original back…" asks first, with device, part and effect, also when it is tried again.
- **Key depth:** choose a key, then move the slider; it asks once, where it is let go. "Put every original back…" is one for what the keys do and how deep they go.
  Whether a key reacts to a change of direction (rapid trigger) is a switch below it since 2026-12-25 ("Settings that were opened"). Where depths are only read, the page says so and has no slider.
- **Which ones are the original?** When a copy of the keys is there under another name (another USB port, or another keyboard of the model) and differs, nothing can be
  changed before one is chosen. No button is the first choice, and no copy is deleted.
- **Layers:** a keyboard with several shows one at a time.
- **Profiles of a mouse:** the first group. Each profile has the colour of the light under the mouse, in words and as a dot, where the sources tell it for the model;
  otherwise only its number. Choosing asks nothing first and waits for the mouse. Then the page shows the values of that profile, and "Reading…" while they are not
  read, never those of the profile before. With one profile, or when the mouse did not say, there is the reason and no choice. Profiles 2 to 5 always have five DPI
  stages: in their list a value can be changed, and none added or removed.
- **An effect the device has and the app does not know** is "Another effect": it can be read, never chosen, and no option is marked.
- **Sleep per connection:** a keyboard with a timer for each step and way of connecting has a group "Sleep" with one row each; one with a single timer has one row.
- **W A S D and the arrow keys** change places with one switch.
- **Way back:** "‹ Home" is at the top left of every page but Home, now on Batteries, Settings and Add a device too (G154 left them out). On the pages about keys,
  "‹ {device}" stands beside it.
- **Sidebar, Home, Batteries:** listed with the other devices, with the battery ring, or "Keyboard · by cable" and "Can't be controlled yet". Asleep and unplugged ones
  are under "Not connected". A device without a battery is not on the Batteries page (the coordinator, 2026-12-23; the picture the owner approved had one there). Every row there opens the device's page. "Needs attention" has a low battery and a change that was not confirmed.

**Changed after the approval (2026-12-23), as the coordinator asked:** the buttons and reasons are those a Basilisk V3 Pro really has (13, not 9), with the names of the
service; the keyboard on the pages about keys is the FUN60 Ultra, whose keys can be changed; "DPI and wheel" is no list to choose from, and a keyboard
has no list of mouse buttons, because the service takes neither; "Super" is "Left Win" and Fn cannot be chosen; a depth is set for one key at a time.

**Approved 2026-12-23 by the coordinator, under the owner's delegation, as the coordinator says:** the slider for the depth of one key, the choice between older copies,
the layers, and the profiles of a mouse.

**Decided by the owner, 2026-12-23:** Home on Settings and Add a device too; both capsules on the pages about keys; a new action is chosen from a list; a sleeping mouse
is under "Not connected".

**Built (2026-12-23):** the mouse and keyboard pages, their states, "can't be controlled yet", Home, the sidebar and Batteries (`view/input`, `screens/input`,
`widgets/entry.rs`; snapshots `input_*`), and Home on Batteries, Settings and Add a device. Then what each key or button does and
how deep each key must go (`view/input/keys.rs` and `names.rs`, `screens/input/keys.rs` and `depth.rs`; snapshots `input_keys*`, `input_buttons*`,
`input_depth*`). In the app only: a device's colour is that of its place in the list, as for every device; the reasons are the service's own; a device that is only
listed says "Connected", because the system does not say whether it is on; the number of a keyboard's layers is shown, and its layout options are not, because what they
mean differs from model to model. The settings are read when the page opens and then once a minute.
The profiles of a mouse too (snapshots `input_profile*`): when its settings could not be read with the profile that was chosen, they are asked for again at once.
What the keys do is read once when the page of the device opens, for the rows that lead there, after the settings, and once a minute on the pages about keys. Until then the row says "Reading…"; a change goes before the rest of that reading. A row leads there only when the
device has said that it has keys the app knows. A keyboard is drawn as it is built when its places are the grid of the RongYuan
keyboards, also with a tall Enter; its two extra keys show what they do, because what is printed on them differs by country. Any other keyboard has its keys in the order
of the service, and says so. Only the Basilisk V3 Pro has a drawing of its buttons; every other mouse has a list. A key that does something else than what is printed on it shows that, also when it was not changed here; only a
change made here has the colour.

**Changes nobody has tried (approved 2026-12-24 by the coordinator, under the owner's delegation).** Two separate sources are enough to offer a change, also when nobody
was seen to make it on that model. The footnote then ends with: "As far as we know, nobody has tried these changes on this model yet: DPI stages, sleep. A change
counts only when the mouse confirms it." The names are left out when it is every change of the page, and all lights together are "lights". The pages about keys say it
with "to change a button of this model" (or "a key", or "how deep a key of this model must go"). `dcx` prints the same sentence. No control looks different.
Scenes `in-mouse-untried`, `in-buttons-untried`.

**A device that can forget a change (approved 2026-12-24 by the coordinator, under the owner's delegation).** Some mice and keyboards keep a change only in their working
memory, and the command that saves is never sent. The group says so under its card: "A change of the DPI can be lost when this mouse is switched off." for the DPI and "A
change here can be lost when it is switched off." for the others; one without a battery says "is lost when … unplugged". The page of the buttons starts its footnote with
"The mouse can forget a change when it is switched off." in place of "The mouse keeps this itself, …". `dcx` says it beside the values a setting takes. Before, two older
Corsair mice said it for the DPI, by their names. The debounce of a mouse speaks of a button that can "click twice". Scenes `in-mouse-forgets`, `in-buttons-forgets`.

**Logitech mice with stored profiles (approved 2026-12-24 by the coordinator, under the owner's delegation).** Such a mouse keeps DPI, polling rate and buttons in
one profile in its memory. The page looks as for any mouse: "Profile in use" when two or more are switched on (numbers only, note "A button of the mouse can change it
too."), "DPI now", "DPI stages" (up to five; the mouse always has at least one), "What each button does", "Polling rate" with the rates the mouse names. All of it is
stored in the profile in use, survives switching off, and needs a copy of the profile first, as the buttons do. "Put every original back" on the page of the buttons
brings back the DPI stages and the polling rate as well, and says so in its row and in its question. The list has the names of the G502 X's eleven buttons; another model
has "Button 3" and up. There is no drawing. The left and right button say "the main buttons stay as they are", and one with a macro says it could not be put back.
- **A mouse that never had a profile of its own** uses its factory's, which cannot be changed: DPI and rate say so. It alone has the switch "Onboard profiles". Off lets the
  computer decide: DPI and rate can then be changed, until the mouse is switched off. The line under the switch says what stops working and how to go back. Nothing is
  switched by itself. A mouse with profiles of its own has no such switch: some lose what is in them.
- **No new look** for the brightness of a Logitech keyboard, or the DPI and rate of its newer mice: they are the usual rows.
Scenes `in-logi`, `in-logi-blank`, `in-logi-off`, `in-logi-buttons`, `in-logi-main`, `in-logi-reset`.

## Popular mice (approved 2026-12-24 by the coordinator, under the owner's delegation)

`popular-mice.js`, 13 scenes "Mice and keyboards: popular mice", all named `pop-…`: what the popular Logitech and Razer mice can do that no scene had. Every row is one of
the approved kind, for both makers alike; only what stands in it is new. The approved scenes are as before. Pictures: `review/popular-*.png`.

- **What a button does to the mouse itself.** The list of kinds has "DPI and more" after "Mouse": DPI up, DPI down, Next DPI stage, Shift DPI while held (Logitech) or 400 and
  800 DPI while held (Razer), Next profile (Logitech), Scroll left, Scroll right, Layer 2 while held. Only what the device takes is there; a device that takes none has no such kind.
- **Second layer.** The strip "Layer 1 | Layer 2" of the keyboards, with a line under it: what layer 2 is, and whether a button leads there. The main buttons cannot be changed
  there either. The number of changed buttons counts both layers. The other layer is not a page of its own.
  On a Razer keyboard with a second layer (approved 2026-12-28 by the coordinator, under the owner's delegation) the same strip is above its keys, with the line "Layer 2 is what the keys do while the Fn key is held.". The Fn key stays Fn.
- **Shift DPI, DPI at the start.** Two rows under the DPI stages of a Logitech mouse, each with the stages by their DPI.
- **Rotation, dynamic sensitivity, lamps of the receiver (2026-12-28).** For the few mice that have them: a slider from -44 to 44 degrees, "Not turned" at 0; a switch and a choice of three; one choice for each lamp, under the
  polling rate. A wheel with three modes has "In fine steps" as a third choice. A Craft has a switch "Crown turns smoothly", a keyboard with a small screen a slider for it. All are the rows that are there. Scene `pop-viper-page`.
- **More effects of the keys (2026-12-28).** "Breathing, two colours" has a second row of colours, "Second colour"; the first change to it takes the colour that is on and blue. "Breathing, all colours", "Wave, other way", "Stars" and "Ring when
  pressed" are chips like the others. A keyboard can have a speed for some of its effects only: the slider is there for those. Scenes `in-lights-two`, `in-lights-stars`.
- **Lift-off distance.** Low, Medium, High; only on a mouse that stores it. One choice for all stages. When its stages differ, the row is left out.
- **Lights in a stored profile.** The lighting group as it is, with a part "DPI lights". No speed and no brightness: the mouse keeps the ones it has.
- **Put every original back** names what else goes back with the buttons.

**Built (2026-12-24):** all of it (`view/input`, `screens/input/keys.rs`; snapshots `popular_*`). In the app only: a button that did one of these things before says which ("Next DPI stage"), where the older
scenes say "Changes the DPI"; on a mouse whose second layer nobody has tried, the footnote of the buttons ends with "As far as we know, nobody has tried to change layer 2 of this model yet. …".

Scenes: `pop-hero`, `-dpilight`, `-shift-wait`, `-shift-failed`, `-buttons`, `-layer2`, `-layer2-main`, `-reset`; `pop-x2`, `-layer2-none`; `pop-viper`, `-layer2`, `-wait`.

**Logitech mice and keyboards of offices (approved 2026-12-24 by the coordinator, under the owner's delegation).** The page is the one of any mouse or keyboard, one column, "‹ Home"
at the top left. The line under the name says "Bluetooth" in place of "USB receiver". New rows, each only for a device that has the setting (`logitech-office.js`):
- **Wheel:** "A fast turn frees the wheel", a slider from 2 to 49 quarter turns a second with "Never" at its right end; "Scroll the other way" and "Thumb wheel the other way", two switches. The group says that
  a change can be lost when the mouse is switched off. While another program has a wheel, its direction is only shown, with the reason.
- **Pointer:** "Pointer speed" in percent, for a mouse whose DPI cannot be chosen.
- **Keys:** "F1 to F12 without Fn", a switch that says what it does in both places.
- **By Bluetooth** there is no receiver to plug in: "The mouse is not connected. … It is asleep, off, out of reach or with another computer."
Scenes `in-office`, `in-office-never`, `in-office-wait`, `in-office-failed`, `in-office-taken`, `in-office-gone`, `in-office-ergo`, `in-office-keys`.

**Three more rows of Logitech (approved 2026-12-25 by the coordinator, under the owner's delegation).** Rows of the kit in groups that are there already, each only for a device that says it has the setting:
- **Wheel:** "Wheel force", a slider from 1% to 100%, below "A fast turn frees the wheel".
- **Lighting:** "Light of the keys", a switch, on a keyboard whose light has no level that can be chosen. One with levels keeps its row of levels.
- **Connection and power:** "Performance mode", a switch that says what it costs: "Reacts as fast as it can and uses more battery. Off saves the battery."
Scenes `in-office-force`, `-lit`, `-perf`, each with `-wait` and `-failed`. Pictures: `review/in-office-{force,lit,perf}*.png`.

**More rows of Logitech (approved 2026-12-28 by the coordinator, under the owner's delegation).** Rows of the kit in groups that are there already, each only for a device that says it has the setting. Nothing here looks new:
- **Keys:** "The keys are for", a choice of the systems the keyboard itself names; "Switch off Caps Lock", "… Insert", "… the Windows key" and so on, one switch for each key the keyboard
  names, with "On: the key does nothing." The group says that a change can be lost when the keyboard is switched off.
- **Lighting:** "Light stays on, hands away", "… hands near" and "… on the cable", each a choice of times. The usual time of the keyboard and the one it has are among them.
- **Buttons:** "Vibration" of an MX Master 4: Off, Subtle, Low, Medium, High, as in the maker's app.
Scenes `in-office-off`, `-off-wait`, `-off-failed`, `in-office-shakes`.

## Updates (approved 2026-12-23 by the coordinator, under the owner's delegation)

- **Settings, group "Updates"**, between Shortcuts and Privacy: the switch "Check for updates automatically" (on by default), and one row
  with where the update stands, when GitHub was last asked and the buttons ("Check now", "Update", "Install and restart"). A Flatpak or a
  distribution's package has one row, "Updates come from your software centre".
- **Privacy:** the "Check for updates" row is gone; "Network" says "Only to check for updates", "Only when you check for updates" (switch off) or
  "None · works fully offline" (software centre).
- **Home:** one quiet row above the groups when there is a newer version, with "Update" or "Install and restart". Nothing otherwise.
- **First run:** "fully offline" became "No account, no cloud."
- **Notification:** once per new version, when low-battery alerts are on: "Device Center 0.1.21 is available" / "Open Device Center to update."
- **macOS (approved 2026-12-24 by the coordinator, under the owner's delegation):** "Install and restart" as on the other systems
  (`upd-macready`). Where the app cannot replace itself, because its folder is not the user's to change or it runs from the disk image, the
  button is "Open download" (`upd-macdrag`). That opens the disk image, and the row says "Drag Device Center from the download to
  Applications" (`upd-opened`). The same row follows "Install and restart" when macOS did not let the app replace itself.
- Scenes: group "Updates" (upd-*).

## Check my device (approved 2026-12-23 by the coordinator, under the owner's delegation)

When something does not work for a person far away, one press has to say which step failed. The person needs no terminal; what they get is
plain text they can send to somebody.

**Where** (`check.js`; `CHK` in `index.html`): the row "Check my device" above Disconnect on every device page, also on one without settings
or that never connected, and on the page of a mouse or keyboard; and in Settings, Privacy, in the place of "Diagnostics log", a row that
opened nothing.

| What | Scenes |
|---|---|
| The row | `check-page`, `check-page-lost`, `check-settings` |
| From Settings: which device | `check-choose`, `check-choose-none`, `check-computer` |
| Running, all well, a step failed | `check-running`, `check-well`, `check-failed` |
| Saved, copied, not saved | `check-saved`, `check-copied`, `check-notsaved` |

**Behaviour.**

- On a device page the check starts at once: it changes nothing, so nothing is asked first. It takes at most about 30 seconds and runs on the
  app's own connection. Leaving the page ends it and drops the report.
- The banner is the report's first line: what failed, in words, or that all is well. Then "Save report", "Copy report", "Check again".
- **Save** writes a new file into the Downloads folder, `device-center-check-<day>.txt`, and never over another one. If that fails the page
  says so and points to Copy. The app sends the report to nobody.
- The report is shown whole, so the person can read what they are about to send. It has no names, addresses or serial numbers.
- From Settings the person chooses the device first, from every device the system lists, or checks this computer's Bluetooth alone when the
  device is not listed.
- **What counts as before** (after the review of 2026-12-25): the first thing kept of a light stays, whatever the app or `dcx` sends later. What could not be
  kept is noted too and named at Put back, so our own colour is never called what the device had. A brightness between two steps comes back as "the nearest".
  The same model showing our colour at another port, or by its cable instead of its receiver, starts turned off, like a wave. Put back then asks whether it is the
  same device and never guesses (`one-back-same`, drawn after the second review; approved 2026-12-26 by the coordinator, under the owner's delegation).
  Another model at the same port gets nothing.
- **Between the reading and each change:** when a device says by then that a light or its stored profile is another one, that light is left as it is. One that
  does not say which stored profile it uses gets nothing.
- **A yes** for a wave is for that wave, until another colour is chosen, the page is left or the colour was sent.
- **Put back** that was only asked for ends when another colour is chosen or the page is left. A device that slept at the question and shows something else at its
  turn is left out, and Put back asks about it. A scene put on by hand ends a run; a light set by hand on a device's own page is left so.
- **Forget what was kept…** asks first, with each device and what it had. Nothing is sent.
- **One at a time:** while the app or `dcx` sends colours, the other says "Device Center or dcx is changing lights at this moment. Nothing was sent. Try again when that is done".
- `one-forget`, `one-back-left` and the button "Forget what was kept…" in `one-kept` were drawn with that review; approved 2026-12-25 by the coordinator, under
  the owner's delegation.
- **Known limit:** two mice of the same model without a serial number that swap ports cannot be told apart, so each would get what the other had.
- **Pauses:** only a device that counts its changes rests between two of them, about a second. All others get the next change once they answered.
- "‹ Home" is at the top left, and "‹ {device}" or "‹ Settings" beside it.
- A headset with a USB dongle has no row yet: there is no check for one.

**Built (2026-12-23):** all of it (`checks.rs`, `screens/check.rs`; snapshots `check_*`; the reports: `dc-api/src/check`). `dcx check <device>`
prints the same report.

## Report that it works (approved 2026-12-24 by the coordinator, under the owner's delegation)

Nearly every model reads "untested", and only its owners can change that. So telling us has to take very little, and what was told has to be seen.

**Where** (`report.js`, which wraps the hooks of `check.js`): a row above "Check my device" on every device page that has that row, and a button
once a check is over.

| What | Scenes |
|---|---|
| The row: nobody, one owner, three, only a part | `report-page-none`, `report-page-one`, `report-page-many`, `report-page-part` |
| The button after a check | `report-button`, `report-button-failed` |
| The page: nothing chosen, chosen, the model not known | `report-form`, `report-chosen`, `report-nameless` |
| Opening the browser, opened, no browser, copied | `report-opening`, `report-opened`, `report-nobrowser`, `report-copied` |
| The app plays a recording | `report-recording` |

**Behaviour.**

- The row says what `docs/confirmed.json` has for the model, and nothing else: a recording or a test never counts. It opens the check, and the
  page of the report as soon as the check is over.
- There is no row while the model is not known, nor for a name that stands for many models ("Fast Pair device", "Pixel Buds", a receiver):
  what one owner says would stand on every other's page. The button after the check is there all the same.
- One line for each group of settings this device has. "Not tried" is chosen at the start, never "Works". Until one line says something else, the
  two buttons that lead out are dimmed and a line says what to do.
- "What goes into the form" is the exact text, and changes with every choice. "Open the form in the browser" opens GitHub's form for a device
  with this text in its fields. The person reads it there and sends it; the app sends nothing and asks nobody.
- The app cannot see whether a browser really came up, so the line after it says "should", and what to do if not. When the system says that
  there is none, the line is red and points to Copy.
- After a check with all well this button is the first one, since there is nothing to send to a helper then. After a failed one it is the last.
- A model the device did not name is not guessed: the person writes it in the form.
- "Back to the check" goes back to the report of the check, with the choices kept.
- A headset with a USB dongle has neither the row nor the page yet: there is no check for one.

**Built (2026-12-24):** all of it (`checks.rs`, `browser.rs`, `screens/report.rs`; snapshots `report_*`; the text, the link and the counts:
`dc-api/src/works`). `dcx report <device>` prints the same text and link, and opens nothing.

## Wide windows (second version, 2026-12-24, as the owner asked)

The owner, on an ultrawide screen: "why doesn't it automatically scale the middle view on my ultrawide?" The first version (2026-12-23) put the groups
side by side. The owner, after using it: "I just wanted the middle screen to be wider not to put it side by side". So a page is **one column in every
width**, in the same order, and the column grows with the window by itself; there is no setting. "Window size" in the panel and `#win=1600`, `2560`
(× 1080) and `3440` (× 1440) show it. Pictures: `review/wide-*.jpg`.

| Page | Width |
|---|---|
| A device and its pages, Batteries, Settings | 80% of the content's room, at least 700 and at most 1800. A window of 1140 has 700, as before |
| Home | under 1144 of room two cards in a row, at most 760, as before; from there cards of 380 to 440, up to six in a row |
| Add a device, Check my device, first run, dialogs | as before: lines of text would be too long |

- **The hero:** from a width of 1100 the batteries stand at its right, beside the name.
- **The drawing of a keyboard** grows with the page, its keys and their letters too, up to 1180; it stands in the middle of its group.
- **Home:** the line for a newer version is as wide as two cards.

**Built:** the width in `screens/shell.rs` (`column_width`), Home's in `screens/home.rs`, the hero in `screens/hero.rs`; tests in `tests/wide.rs`, pictures `wide_*`.

## The ring of the selected row (approved 2026-12-24 by the coordinator, under the owner's delegation, at the owner's request)

The owner: "when selected battery the highlight is broken above". The lit top edge (`--glass-hi`) lay on the ring's own top line, and in the light
theme it is nearly solid white. It is now a line below the ring (`.nav-item.active::before`), as on the sidebar's panel: the ring is the same on all
four sides, for Home, Batteries and every device, also in the rail.

**Built:** `widgets/nav_item.rs`; the pixels are checked by `tests/highlight.rs`.

## Notifications button (approved 2026-12-24 by the coordinator, under the owner's delegation, at the owner's request)

The owner: "move notification into a notification button and clearing them". Older parts of these notes that speak of "Needs attention" on Home,
or of Home's badge, now mean this popover and the bell's badge. The badge of Batteries stays.

- **Where:** a bell right of Search, on every page. In the rail (under 900 wide) there is no Search, so the bell is alone in its place, above Home.
- **Badge:** orange, with the number of notices on it. No badge at 0. The button's name says the number too: "Notifications: 2 need attention".
- **Popover:** under the bell, 360 wide, at least 12 from the window's edges; more rows than fit scroll. "Needs attention" and "Clear all" on top,
  then the rows Home had: icon, title, second line. A click on a row goes where it went before and closes the popover. Each row has an x. With nothing in
  it: "Nothing needs attention". A click beside it, Escape or the bell closes it, and that click does nothing else.
- **Clearing** hides the notice and nothing else: pages, battery colours, the Batteries badge and the notifications of the system stay as they are, and
  a change that was not confirmed is still told of on its device's page. It is kept while the app runs and is never written to disk.
- **A cleared notice comes back** when the condition ended and began again (the battery was above 20% and is low again), when it is a new event (another
  change that was not confirmed, the link lost again), or when a battery gets worse: at the levels of the low-battery alerts (20, 10 and 5%), or
  from "low" to "critical" for one that says only that. A value that is not known for a while, or a device that is away, has not recovered.
- **Keyboard:** the bell is the first stop, then Home. Enter opens it, on "Clear all"; Tab stays inside; Escape closes it and goes back to the bell.
  After an x, the next row's x has the focus. An x is named "Clear: <title>".

In the mock: `#notices=1` opens it, `#notices=cleared` shows it empty. The mock brings a cleared notice back only when it was gone in between.

**Built:** the rules in `view/notices.rs` and `view/notices/cleared.rs`, the state in `core/notices.rs`, the drawing in `screens/notices.rs`, the sizes in
`theme/notices.rs`; tests in `tests/notices.rs`, pictures `notices_*`.

## Settings that were opened (approved 2026-12-24 by the coordinator, under the owner's delegation)

The owner: "we need to make this work, search github and find sources". Where two separate sources were found, the setting gets its row on the page the
device already has. Nothing else on that page moves.

**Where** (`unblock.js`; `UNB` in `inputs.js`):

| What | Scenes |
|---|---|
| Movement: lift-off distance, straight lines | `unb-move`, `unb-move-wait`, `unb-move-failed` |
| Movement with two more switches: Motion sync, Ripple control (2026-12-26, below) | `unb-sync`, `unb-sync-wait`, `unb-sync-failed` |
| Linux: the helper program asks a mouse of which it is not known whether keys come along, or is not there (2026-12-26, below) | `unb-helper`, `unb-helper-missing` |
| A sensor with three heights: Low, Medium, High | `unb-move-three` |
| The stage of a wheel that has numbered ones | `unb-wheel`, `unb-wheel-wait`, `unb-wheel-failed` |
| The light of the keys of an office keyboard (Logitech MX Keys S and others) | `unb-light`, `unb-light-wait`, `unb-light-failed` |
| The light below the keys of a VIA keyboard, beside the one of the keys | `unb-below`, `unb-below-failed` |

- **Movement** is a group of its own between "Buttons" and "Wheel". The heights are chips; straight lines is a switch. Under each title one line says
  what it is good for, and what it costs.
- **Motion sync and ripple control** (approved 2026-12-26 by the coordinator, under the owner's delegation; MCHOSE mice): two switches in the style of "Straight lines", below it, each with one
  sentence on what it does. A mouse without them has the group as before. Pictures: `review/unb-sync*.png`. Built (2026-12-26): `view/input/page.rs`, tests in `tests/mchose_mice.rs`.
- **The helper program, in case** (approved 2026-12-26 by the coordinator, under the owner's delegation; MCHOSE mice): the places of `atk-helper` and `atk-helper-missing`, with words that say that nobody has shown
  whether keys come along. Pictures: `review/unb-helper*.png`. Built (2026-12-26): `input_devices/access.rs`.
- **Wheel stage** (Razer Naga V2 Pro): six chips, 1 to 6, in the group "Wheel". The names in the maker's app follow the order chosen there, and Device Center does
  not read that order, so the line under the title says that the number's feel, and how many there are, is set there, and that a higher number may do nothing. A stage that is switched off there is not taken, and the row says so
  like every change that is not confirmed.
- **Light of the keys:** one row of chips, "Automatic", "Off" and the levels 1 to 7, in the group "Lighting". Automatic is how the keyboard comes, and always there to go back to. A level
  that was set with the keyboard's own keys is said in words, "level 5, set with the keyboard's own keys", and no chip is chosen: it ends by itself. When another program switched the
  whole light off, the row has the reason in place of the chips, because Device Center could not put that back.
- **Rapid trigger** (`in-depth`, `in-depth-rapid-wait`, `in-depth-rapid-failed`, `in-depth-rapid-on`): a switch under the depth of the chosen key, with what it was
  before the first change here. "Put the original back" puts both back. While it is on, two rows show how far the key moves for it, "Presses again after" and "Lets go after", each with a slider
  from 0.1 to 2 mm and the original.
- **No distance yet** (`in-depth-rapid-zero`, `in-depth-rapid-zero-wait`, `in-depth-rapid-set`): a key that never had rapid trigger can say 0 for both. Then there is no switch: the row names both as they were read, and
  has "Set both to 0.2 mm". Once the keyboard confirms them, the switch is there. "Put the original back" turns it off, reads that it is off, puts the zeros back, and then the depth. With another number nobody knows (`in-depth-rapid-odd`) the row
  says the numbers and that nothing was changed, and has "Check my device". (approved 2026-12-25 by the coordinator, under the owner's delegation)
- **A keyboard of which only the keys are known** (`in-keys-only`, the SteelSeries Apex Pro TKL of 2023): its page has the group "Keys" with the row that leads to them, and the
  footnote "Device Center knows no other settings of this keyboard yet." in place of "can't be controlled yet". The page of the keys (`in-keys-untried-media`) says that
  nobody has tried to turn a key off or to make it a media key.
- **Another profile** (`in-keys-other-profile`): that keyboard has five profiles and does not say which it uses. When a key does neither what it did at first nor what it was changed to
  here, nothing is changed or put back. The footnote says why and what helps, no key has choices, and the row on the keyboard's page says "The keyboard can be using another profile".
- **Depth and rapid trigger** nobody has tried on a model: one sentence names both, "to change how deep a key of this model must go, or its rapid trigger, yet".
- **"Below the keys"** is one more part of the light, with the same rows as the others. A keyboard with one light shows no choice of parts, as before.
- A change nobody was seen to make on that model is named in the sentence at the end of the page, as for every other setting.
- **An OPPO or OnePlus model nobody confirmed, whose noise control was read back on a real pair** (`oppo-unconf-noise`): the page of an unconfirmed model with the
  noise control strip in place of its value, and the footnote "Only noise control is confirmed on the {model}, so Device Center shows the other settings and does
  not change them. Change them in the {brand} app." Where the presets were read back too and the maker names them (`oppo-unconf-eq`, the Enco X3 and the OnePlus Buds
  Pro), the preset row has its chips, and the footnote begins "Only noise control and the EQ preset are confirmed on the {model}".
- **Jabra Elite 8 Active** (`jabra`, `jabra-pause-wait`): "Reduce wind" ends "Noise control"; a new group "Controls" has "In-ear detection" and "Pause when taken out".
  Each has a switch (until 2026-12-26 only the pause had one). The Elite 10 has the level and the pause since then.
- **JBL Live 770NC** (`jbl`, `jbl-balance-wait`, `jbl-poweroff-failed`): "Balance" is a slider at the end of "Sound", from 15 steps to the left to 15 to the right. A new
  group "More settings" has VoiceAware ("How much of your own voice you hear in a call"), voice prompts ("Off leaves tones") and the automatic power off (never, 30
  minutes, 1 hour, 2 hours).
- **Soundcore Liberty 4 Pro** (`soundcore-l4pro`): the mode and its strength are one scale, so the group says in one sentence that a new mode also moves the
  strength.

## Scenes (approved 2026-12-24 by the coordinator, under the owner's delegation)

The makers' apps switch settings by game or program, each for its own devices. A scene is one named set of settings for one or more devices of any
maker: "Office" turns noise cancelling on, makes the light white and sets the DPI to 1000. The states are in `profiles.js`, group "Scenes" (`sc-*`).

**The name.** "Profile" already means what a mouse or keyboard has stored in itself (its row is "Profile in use"), and what Sound correction reads from a
file. A third one would mix them up, so ours are scenes: lamps and homes use the word for the same thing.

| What | Scenes |
|---|---|
| The row in Settings; the line on Home, only when there is a scene | `sc-settings`, `sc-home`, `sc-home-run`, `sc-home-part` |
| The page: none yet, the list, putting one on, how it ended | `sc-empty`, `sc-list`, `sc-run`, `sc-done`, `sc-part`, `sc-away` |
| One scene, deleting it, its shortcut; keys and equalizers | `sc-one`, `sc-one-part`, `sc-delete`, `sc-shortcut`, `sc-keys`, `sc-eq` |
| A new scene, from what the devices say now | `sc-new`, `sc-new-reading`, `sc-new-taken`, `sc-new-none` |
| Export and import | `sc-exported`, `sc-notexported`, `sc-import-choose`, `sc-import-none`, `sc-import`, `sc-import-bad`, `sc-imported` |
| By the program in front | `sc-program`, `sc-program-on`, `sc-program-pick`, `sc-program-none`, `sc-program-gnome`, `sc-one-gnome` |
| Tray menu and notification | `sc-tray`, `sc-toast`, `sc-toast-part` |

**Behaviour.**

- **Made from the devices.** The person sets the devices as they like them, then chooses what the scene holds. Only a value that was read on this link and
  is confirmed can be chosen; one that is old, waits or is not known shows a dash and why. A device that is away is named under the list.
- **Putting one on** sends the usual changes, one at a time for each device. A setting that already has its value counts as set, and nothing is sent. The line
  says "2 of 3 set" and names what failed and on which device. Nothing is tried again by itself. It never says that a scene "is on": a button of the device
  can change it a moment later.
- **A device that is away** is named, and its settings count as not set. They are not sent later.
- **What a scene can hold** is a fixed list: noise control, equalizer, sound and game modes, DPI, polling rate, lights and the like. Never a ring tone, a
  volume limit, a hearing warning, a connection to another device, or anything that asks first.
- **Which file:** Import lists the files of this kind in the Downloads folder, the same on every system; another one can be dropped on the page.
- **Keys and equalizers** are kept beside the scenes, so that they can travel in the file. They are only put on by hand.
- **The file** is text that can be read, with a version. It names models, never a device: no address, serial number, name of a device, person or computer. Import
  shows what is in it and what it would replace. It is taken whole or not at all, and nothing is sent to a device.
- **By program:** a switch in each scene, off until the person turns it on, and off again for a scene that is taken from a file. The page says what is looked
  at: the name of the program in front, which stays on this computer. A program is added by bringing it to the front once, and stands for one scene. Its scene
  is put on after 3 seconds in front. A change made by hand stays until another scene's program comes to the front.
- **Memory:** a switch by program leaves out what a device stores, because its memory wears out. Those settings say "By hand only: the device may
  store this". Where nobody knows whether it is stored, it counts as stored. **Noise control** (off, noise cancelling, transparency) is let through (the
  coordinator, 2026-12-24): a person changes it with the headphones' own button many times a day. It is sent only when the confirmed value differs, at most
  once in 30 seconds for a device, and not when the person changed it meanwhile; one that waits is dropped when its program
  is not in front any more. A device that refuses or does not confirm is left alone until the person puts a scene on.
- **GNOME on Wayland** has no way to know the program in front, and the page says so. We make no GNOME extension.
- "‹ Home" is at the top left, and "‹ Scenes" beside it on every page under Scenes.

## Sound presets in the headphones (approved 2026-12-24 by the coordinator, under the owner's delegation)

`sound-presets.js`; states `#scene=presets-*`; pictures `review/presets-*.png`. Why Manual only: `docs/sound-presets.md`.

- **Where:** a row at the end of the WH-1000XM4's Sound page. Other models have no row. The page is one column, "‹ {device}" at the top left.
- **Where it is stored:** Manual, with what is in it. While another preset is in use: which one, and "Switch to Manual". Custom 1 and Custom 2 are
  named with a dash and the reason.
- **Presets:** Voices, Less boom, Night, each with its values and "Store…". That opens a question under the row with what is replaced: "Cancel",
  "Replace". The one in the slot says "In Manual". "Closer to neutral" has a dash and the reason.
- **Lines under Manual:** switching, waiting, checking, kept; in red: not kept, and the old values could not be saved (nothing was sent then).
- **Undo:** "Put the original back" with the old values and the preset that is used again. It is there after a restart too.
- **Headphones away:** the link banner; no value is shown and every button is off.
- The approved Sound page (`#scene=presets-row`) is drawn again: a second function of the same name had hidden it in the mock.

**Built:** `screens/sound_presets.rs`, `view/sound_presets.rs`, `core/sound_presets.rs`; tests in `tests/sound_presets.rs`, pictures `sound_presets_*`.

## Music quality (approved 2026-12-24 by the coordinator, under the owner's delegation)

When an app opens the microphone of a Bluetooth headset, its sound drops to call quality. "Keep music quality" was only on the Microphone page.
The states are in `music-quality.js`: scenes `mq-*`, `mq-*-home`, `mq-*-tray`, both themes.

- **While the sound is in call quality**, by the sound system's own reading: a banner under the hero with the one button that ends it, an orange line
  and the same button on the Home card, and one line in the tray's menu under the microphone's. In music quality, or while nothing is known, none of
  the three is there.
- **The switch** is on the headset's page, above "More", with the words of the Microphone page, which keeps it too. It is left out where the sound
  system cannot do it or lists no microphone for these headphones; before the first reading it is a dash.
- **No other microphone (Linux):** the button and the switch ask first, with what it means: apps and calls hear nothing from you. After that the page
  keeps saying so. If the other microphone goes away later, a notification says it once.
- **No other microphone (Mac):** a dash, there is nothing to change to. **On a Mac** a footnote says it works while Device Center is running.
- **Kept, but in call quality all the same:** on Linux the headset was set to its microphone, and the button puts music quality back. On a Mac an app
  chose the headset itself, and only that app can change it.
- **Windows:** the banner says what happens and that Device Center cannot change it, with where Windows lists the microphones. No button.
- A change waits for the sound system as before: the old value stays, "Waiting for the sound system to confirm…", then the new value or "Try again".

## Batteries in the tray (approved 2026-12-24 by the coordinator, under the owner's delegation)

`tray-batteries.js`, scenes `tb-*` ("Batteries in the tray" in the state list). One look at the tray answers "what is empty?" for headphones, mouse
and keyboard. What each system shows, and why, is in `docs/tray.md`.

- **The list** is the same everywhere: every connected device with a battery, once. First the app's own headphones and earbuds by name, then the others by
  name. A level never moves a row, so the eye finds a device where it was. Eight at most, then "2 more, 1 low", which opens the Batteries page.
- **Popover** (`tb-none` … `tb-unknown`; Windows and macOS, a left click): 330 wide. A ring with the device's drawing, the name, one line, and the level at
  the right; Left, Right and Case each have their own. The ring is the lowest earbud, never the case. A click on a row opens the device's page, or
  the Batteries page for a device without one. A click elsewhere, Escape or the icon closes it. The older popover with listening modes (`tray`) stays undrawn by the app.
- **Low** (15% and under, or the words "Low" and "Critical"): red, and the word "low". **Charging:** a bolt and "charging", never low.
- **Not current:** grey, with "from 14:05". **Not known:** a dash, a dashed ring and why; never 0%. A word has no arc. A case that says nothing is left out
  while an earbud says something. A device that is not connected is not in the list. Beside several values the state takes the place of the kind.
- **The popover is behind a setting** (`tb-click`; Windows and macOS only, off by default; the coordinator, 2026-12-24): "Show the batteries when I click the tray
  icon", "New, and not tried on many computers yet. While off, a click opens this window." While it is off its window is never made. The row is under the tray's
  switch, over the one for the mark, and not there on Linux.
- **Native menu** (`tb-menu-*`): the same lines as text on top: "Desk Mouse: 12%, low", "Sofa Controller: 35%, charging", "Desk Keyboard: Normal (14:05)",
  "Drawing Pen: —"; one time for every part stands after the name, "Commute Buds (14:05): L 64% · R 61%". Then "All batteries", and under it, as before, each headphone's modes, microphone and Disconnect under its greyed-out name, the Connect
  lines and the app's own. This replaces the "Other devices" section (`menu-bat*`) and the level beside the headphones' name.
- **Hover text** (`tb-tip-*`): the three lowest that are known now, the low ones first, each with its part, then "1 more". With none, "Device Center".
- **Icon** (`tb-icon`): a red dot while a connected device is low. Off by default: "Mark the tray icon when a battery is low", under the tray's switch in
  Settings. "A red dot on the icon, until no connected device is low."

New copy: "Batteries", "3 connected · 1 low", "No batteries to show", "Connected devices appear here.", "2 more, 1 low", the menu and hover lines above, the setting.
Pictures: `review/tray-batteries-*.png`.

**Built:** the list in `view/tray_batteries.rs`, the drawing in `screens/tray_batteries.rs`, its window in `tray_window.rs`, the menu in `desktop/menu.rs`, the mark in
`desktop/icon.rs`; tests in `tests/tray_batteries.rs`, `tests/tray.rs`, pictures `tray_batteries*`. The popover is solid: nothing blurs what is behind its window.

## Macros stored in the mouse (approved 2026-12-25 by the coordinator, under the owner's delegation; built)

`macros.js`; states `#scene=mc-*`, groups "Macros in the mouse: …"; pictures `review/macros-*.png`. A macro here is a few keys that the **mouse** presses by itself. The
owner allowed it on 2026-12-25 for Logitech and Razer mice. No approved scene changes: the row, the kind "Macros" and the pages are drawn only in the scenes `mc-*`.

| What | Scenes |
|---|---|
| The row on the page of the mouse | `mc-row`, `mc-row-no` |
| Its macros | `mc-list`, `-seen`, `-logi`, `-half`, `mc-empty`, `mc-full`, `mc-full-logi`, `mc-untold`, `mc-reading`, `mc-none`, `mc-unread`, `mc-uncertain`, `mc-room-unknown`, `mc-hidden` |
| One macro | `mc-one`, `-logi`, `-held`, `mc-half`, `-here`, `-logi`, `mc-changed`, `mc-gone`, `mc-damaged`, `mc-unsure`, `mc-delete`, `-wait`, `-no`, `mc-deleted` |
| Making one | `mc-new`, `-none`, `-held`, `-logi`, `-long`, `-choose`, `mc-record` |
| Storing it | `mc-store`, `-check`, `-button`, `-kept`, `-kept-3`, `-pulled`, `-button-failed` |
| On a button | `mc-button`, `-has`, `-wait`, `-failed`, `-logi`, `-action`, `-both` |

**Beside "Actions".** The recorder, its rows and its words are the same. The difference is said on both: an action works only while Device Center is running; a macro is stored in
the mouse and works without it, also on another computer. On the page of a button both are kinds in the same strip, "Actions" and then "Macros". `mc-button*` shows both.

**Behaviour.**

- **A macro begins with a button.** The person chooses it on the page of the buttons, then "Macros", then one that is in the mouse, or "New macro…".
- **Storing has three steps, and each is shown:** store, read back, then the button. The button is not touched before the mouse gave the whole macro back unchanged. Nothing is
  shown as done before the mouse confirmed the button. When the mouse did not keep the macro, "Try again" says first that the failed one may still take a place; after three
  tries in a row it is not offered any more.
- **If it stops half way** the page says at which step, and what the button does. The macro that is only half there is in the list, marked.
- **"Put the original back"** is the one of the page, unchanged. The macro then stays in the mouse, and no button has it.
- **Delete** asks first, and names device, model, part and effect. It is there for Razer and Logitech, only for a macro that Device Center made and that no button has. Before it
  deletes, it reads the macro and every button of every profile once more. The owner allowed it for Logitech on 2026-12-25: the place is then empty again.
- **Cut off:** the part that is in a Razer mouse can be deleted while the mouse stays plugged in, when what was confirmed reads as ours. After it was unplugged nothing tells the
  mouse from another one of its model, so the page says why the part stays. On a Logitech mouse a part always stays: only a whole macro of ours is emptied.
- **An entry whose macro is not in the mouse** says so: another program deleted it or wrote there, or this is another mouse of the model. "Hide this entry" takes it from the list and
  sends nothing. Nothing is lost by it, so it does not ask: when the macro turns up in this mouse again, it is shown again. One that is in the mouse, also in part, has no such
  button. (`mc-gone`, `mc-hidden` and `mc-uncertain`: approved 2026-12-25 by the coordinator, under the owner's delegation.)
- **A place that is damaged** (`mc-damaged`, Logitech): read twice alike, and its checksum is wrong. It does not go by itself, so it has "Hide", and no "Try again". (Approved 2026-12-25 by the
  coordinator, under the owner's delegation, with this text.)
- **What could not be read now** (`mc-unsure`, `mc-room-unknown`) is not called "of another program" and not "full": it has "Try again", and no "Hide". (Approved 2026-12-25 by
  the coordinator, under the owner's delegation.)
- **"This mouse has no memory for macros."** is said only when the mouse says so. When something is not certain now, the page says what, with "Try again"; what was read before stays
  with its time, and the kind "Macros" stays on the page of the buttons.
- **The original of a button** is never a macro of ours. Where an older copy has one, the page says "What it did before can't be put back. Choose what it should do; the macro stays in the
  mouse.", and everything but "Put the original back" can be used. "New macro" names the original when the button does something else now.
- **When the page is left while a macro is stored or deleted** and that fails, a notice behind the bell says so and leads to Macros.
- **Back** from "New macro" leads to where it was begun: the page of the buttons, or that of the macros. Begun from a macro, it lets the person choose the button.
- **The recorder** drops the keys with the page. Nothing of them is logged or kept before "Store in the mouse"; then the macro is in a file only this user can read.
- **Macros from other programs** are counted. They are not shown, changed or deleted.
- **A key can't stay down:** a step is always "press, let go, then wait".
- **Room:** Logitech, about 20 keys in one macro and as many macros as there are empty places; Razer, what the mouse says. A place that can't be read counts as used. A mouse
  that has nothing and says that nothing is free (G305) "does not tell which places are free". How many are left is also on "New macro".
- **What the pages say at their end:** all of it on "New macro" (it works without the app; some games forbid macros; the maker's program may write over it; no passwords; and on
  a model nobody tried, that); elsewhere one line.
- **In the strip,** "Macros" has the line "Stored in the mouse, works without Device Center" under it, and "Actions" has "Done by Device Center, while it runs".
- **A button does one thing.** When it has an action, "Macros" says which one goes (`mc-button-action`); when it plays a macro, "Actions" says that (`ac-button-macro`). Both stay
  where they are kept. Only a macro that presses the key of an action does two things, and the page says so (`mc-button-both`). A new action never gets a key that a macro of
  ours presses. (These three scenes, and the line over the chips in place of under them: approved 2026-12-26 by the coordinator, under the owner's delegation.)
- **Left and right button** can't be changed, as before.
- Every page is one column, with "‹ Home" at the top left.

## Actions (approved 2026-12-25 by the coordinator, under the owner's delegation, with the list of programs)

`actions.js`; states `#scene=ac-*`, groups "Actions: …"; pictures `review/actions-*.png`. An action opens something, types a text, presses keys or puts a scene
on. A person gives it to a mouse button or a key. No approved scene changes: the kind "Actions" on the page of the buttons is drawn only in the scenes `ac-button*`.

| What | Scenes |
|---|---|
| The row in Settings; none yet; the list | `ac-settings`, `ac-empty`, `ac-list` |
| Leave to type | `ac-type-ask`, `-wait`, `-no`, `-mac`, `-os` |
| Not possible, or not readable | `ac-os`, `ac-install`, `ac-failed` |
| One action | `ac-one`, `-text`, `-shown`, `-keys`, `-keys-enter`, `-scene`, `ac-delete`, `-delete-back`, `-delete-no`, `ac-nokey`, `-nokey-wait`, `ac-key-used`, `ac-file-program`, `-text`, `-runs`, `ac-away`, `ac-another`, `ac-no-keys`, `ac-not-said` |
| Try it | `ac-try`, `-1`, `-held`, `-play`, `-done`, `-opened`, `-stopped`, `-layout`, `-gone`, `-no` |
| Making one | `ac-new` (list of programs), `-none`, `-nolist`, `-other`, `-file`, `-web`, `-bad`, `-taken`, `-text`, `-long`, `-nokeys`, `-keys`, `-enter`, `-toolong`, `-scene`, `-noscene`, `ac-record`, `ac-edit` |
| Export and import | `ac-exported`, `ac-notexported`, `ac-import-choose`, `-none`, `ac-import`, `ac-import-bad`, `ac-imported` |
| On a button | `ac-button`, `-made`, `-looks`, `-desktop`, `-saves`, `-not-saved`, `-next`, `-moved`, `-refused`, `-wait`, `-failed`, `-has`, `-off`, `-gone`, `-old`, `-full`, `-os`, `-install` |
| Tray and notifications | `ac-tray`, `ac-toast`, `ac-toast-key` |

**Behaviour.**

- **How a button gets one:** the system gives Device Center a key that usual keyboards do not have (F13 to F24, some with Shift or Ctrl). Only then is that key written to
  the device, with the usual confirmed change. If the desktop's window is closed, nothing is written. The key belongs to the action, so two buttons can share one.
- **Which key:** one that no button is known to send. Devices that were not read yet are read first; what a device that is away did last, and the copies of what
  buttons did at first, count too. On Windows and a Mac another program can hold a key: then the next one is taken, each is tried once, and the page says which. The key is
  written to the disk before the device gets it. The system and a device take one change at a time, so each step waits for its turn and says so, with "Cancel" beside it. Whatever else is
  chosen for that button meanwhile, or deleting the action, ends it: the last choice counts.
- **One from a file** is turned on for the first time only on its own page, where all of it is shown: every program and argument whole and on as many lines as it needs, a
  text without a click. The switch of the list and the page of a button lead there.
- **What is read before it is typed** has marks: ↵ for a new line, [Tab], [special space] for a blank that is not the usual one, and [joins] and
  [keeps apart] for the signs of Persian and Indian writing that nobody sees. Signs that nobody can see are refused.
- **A file that is a program** (.exe, .vbs, .lnk, .jar, .desktop and so on, or with the right to run) has "This file is a program: opening it runs it." wherever it is shown.
- **Two of one model:** the one that is away is called "another one of this model". A mouse at another USB port is still the same one: only its last reading counts.
- **A device that is away** is shown with "(as last read)" and the time. "Its button works" is said only when the system has given the key.
- **"Save" that cannot be clicked** always has its reason above it or beside the field it is about.
- **What a button has** is read from what the device says it does. When its action was deleted, the page says "Does now: F17, an action that was deleted".
- **"Put the original back"** is the one of the page, unchanged.
- **It works only while the app runs**, and every page about actions says so.
- **Try it** waits 3 seconds for an action that types, so that the person can click where it should go. While Shift, Ctrl, Alt or Win is held, it waits. One action at a time;
  another press meanwhile does nothing. "Stop" is on the page and in the tray menu.
- **A text with a new line** says that a terminal runs what stands before it as a command: where it is written, on its page once the text is shown, and
  on the import page. Keys with Enter among them say the same on all three, and so do Ctrl + M and Ctrl + J, which a terminal takes for Enter. Without a new line or Enter nothing is said. It has the colour of a
  warning (`.status-line.warn`), not red: red is for what failed. Approved 2026-12-25 by the coordinator, under the owner's delegation.
- **A text is not shown in the list** and only on a click on its page. The pages say that it is kept as plain text.
- **Typing is whole or not at all** where the keyboard layout lacks a letter: nothing is typed then.
- **Recording** hears keys only in this window, while the red dot and "Recording" are shown. It ends with its button or when the window is left.
- **Open a program** offers the installed programs by name, with a search. The list scrolls inside a fixed height, and two of one name have their entry beside it. The
  action is called "Open Files" by itself until the person writes a name. One from the list is started the way its own entry says, without a shell. "Another program…" takes a
  name or path and what it is started with. Where the system gives no list, the fields are shown with the reason.
- **After making one from a button's page** the person is back at that button, with the new action offered. The button gets it only on a click.
- **Deleting** names the buttons that have the action, as last read, and offers to put their originals back first. If a device does not confirm that, the action stays.
- **A key taken away later** in the settings of the desktop: the action's page says that its button does nothing now, and can ask for the key again.
- **"Actions" beside "Macros":** macros are stored in the mouse ("Macros stored in the mouse", above). Under "Actions" stands "Done by Device Center, while it runs".
- **Import** starts with none chosen; the scene shows two chosen. It shows programs, what they are started with, texts and keys in full. What is imported is off, and no button gets one by itself. One with a name that is there gets another name; nothing is replaced.
- **One that is off** does nothing at all: also "Try it" waits until it is turned on.
- **Limits:** 50 actions, 2,000 letters, 100 keys, 5 s for one wait, 20 times, 30 s in all.
- **GNOME** names its window for typing "Remote Desktop" and does not say which app asks, so the page says what to click. Seen on GNOME 51 (Ubuntu 26.10).
- "‹ Home" is at the top left, with "‹ Settings" beside it on the list and "‹ Actions" on the pages under it. Every page is one column.

## Pages brought in line with 0.1.29 (approved 2026-12-26 by the coordinator, under the owner's delegation)

Many settings that the drawn pages only showed can be changed since the maker's own app or data is enough as a source. The pages have the app's rows now,
with rows and controls that were there before. Where nobody is known to have tried a change, the footnote says so, in the app's words.

- **Xiaomi:** Redmi Buds 6 Pro, 6 Lite and 5 (`xiaomi-pro`, `xiaomi-6lite`, `xiaomi-5`). **Sennheiser:** `senn`, `senn-buds`, `senn-tw3`. **Nothing and CMF:** `nothing`,
  `nothing-ear2`, `nothing-pro2`, `nothing-cmf2a`, `nothing-ear-open`, `nothing-clip-pro`. **Sony:** `sonyv2-xm6`, `sonyv2-xm6-earbuds`, `sonyv2-xm4c`. **Bose:** `bose-ultra-headphones`, `bose-nc700`,
  `bose-qc2`. **vivo:** `vivo-air`. **OPPO family:** `oppo-buds4`, `oppo-nord3pro`, `oppo-air5pro-open`, `oppo-unconf-open`, `oppo-unconf-noise`, `oppo-unconf-eq`, `oppo-t500`. **Galaxy:** the
  Buds Pro's equalizer and both footnotes (`galaxy-eq-pro`).
- **States that no model has any more** stay drawn, because the app still has them: `senn-none`, `nothing-open`, `nothing-clip`, `sonyv2-xm6-buds`, `oppo-unconf`, `oppo-battery`.
- **Examples that are another model now:** `sonyv2-readonly` (LinkBuds Clip), `bose-reads-headphones` (Sport Open Earbuds), `xiaomi-lite` (Redmi Buds 3 Pro), `xiaomi-read` (Xiaomi Buds 5 Pro),
  `oppo-air5pro` (realme Buds Air 3 Neo), `galaxy-eq-readonly` (Buds3 FE), `galaxy-latency-readonly` (Buds4 Pro).

## One colour on all devices (approved 2026-12-25 by the coordinator, under the owner's delegation)

One page that sends one colour, or Off, to every connected mouse and keyboard whose lights can be set already. The states are in `one-colour.js`, group
"One colour on all devices" (`one-*`). Pictures: `review/one-*.jpg`.

| What | Scenes |
|---|---|
| The row on Home, below the connected devices, only while two or more mice and keyboards with a light that can be set are connected | `one-home` |
| Before: reading, no colour yet, opened later with something to put back, the question before that is forgotten, a colour, another colour, Off, all have it already, nothing to set | `one-reading`, `one-choose`, `one-kept`, `one-forget`, `one-ready`, `one-own`, `one-off`, `one-same`, `one-none` |
| One that shows an effect that cannot be put back, turned on by the person | `one-wave` |
| Sending, and how it ended | `one-run`, `one-run-read`, `one-done`, `one-part` |
| Putting back; one that something else changed in between | `one-back-ask`, `one-back-same`, `one-back-run`, `one-back`, `one-back-part`, `one-back-left` |
| A keyboard that never says which colours it has (Apex Pro with firmware 4.16.8, **approved 2026-12-29 by the coordinator, under the owner's delegation**), `one-mute*`: it gets the colour like the others, is marked "Sent" and never counts as confirmed. Put back tells it to show its own lights again, which needs no reset and writes nothing to its memory; unplugging it does the same. On a model whose way back nobody is known to have tried, one more sentence says so (`one-mute-new`); one that is unplugged at Put back is left out, because it has its own lights again without power (`one-mute-gone`). Both sentences approved 2026-12-29 by the coordinator, under the owner's delegation. | `one-mute*` |

- **Before it is sent**, each device says what it will do: this colour, the nearest it can show, only brightness, or why it is left out. The dot is the colour the
  device will report. A device that gets nothing has no switch.
- **What cannot be put back** (a wave, an effect without a name) starts turned off, with the reason.
- **Dark ones:** a light at 0% would take the colour and stay dark, so its brightness goes to 100% too, and the row says so.
- **Off** is the effect Off where the device has it, or else brightness 0%.
- **After it:** Confirmed, Refused, No answer, Not confirmed or Unplugged for each device. Not confirmed has the colour of a warning, not of an error: the device may
  have it. A device that did only a part of it says which part. Only "Try again" sends again, to those of them that are here; one that is unplugged is named
  below the buttons.
- **Put back** sends what was read before the first colour, and says from when that is. A second colour does not change it. What a device had is kept on disk until
  the device confirmed that it has it again. When something else changed a light in between, the page says so and asks first.
- "‹ Home" is at the top left; one column in every width.

## Try it, Send and nine settings (approved 2026-12-26 by the coordinator, under the owner's delegation)

Asked for by the owner on 2026-12-26 ("Build all three"). `try-it.js`, groups "Try it", "Send: a device that never answers" and "Nine settings". Values are made up.

| What | Scenes |
|---|---|
| Try it: the row on the page of the device, below its settings | `try-row` |
| Before it starts: what is not certain, the four steps; no old value, so nothing is sent | `try-start`, `try-none` |
| Sending and asking; "Did it work?" with the seconds left; putting back | `try-sending`, `try-ask`, `try-back` |
| How it ended: no, no answer in time, not taken, the other number, yes, the report is saved | `try-no`, `try-late`, `try-nottaken`, `try-other`, `try-yes`, `try-saved` |
| The old value could not be put back | `try-stuck` |
| Open on this device, and closed again | `try-open`, `try-closed` |
| After a crash or a pulled cable, on Home and on the page of the device | `try-crash`, `try-crash-page`, `try-crash-back`, `try-crash-stuck` |
| Try it on earbuds and headphones: the same pages with their words; a trial of noise control (Soundcore P40i; until 2026-12-29 the Jabra Elite 7 Active, which needs no trial any more) that does not start because noise cancelling is on. There it says "on the earbuds", because the app cannot change it on that model; where it can (CMF Buds) it says only "Turn it off first"; the open setting with its values | `try-buds*` |
| Try it on a gaming headset (**approved 2026-12-29 by the coordinator, under the owner's delegation**): the equalizer that an Arctis Nova 5 uses over Bluetooth. The same pages with its words. The trial takes the lowest three bands down by 6 dB, never below -10, and nothing up; when none of them can go down, it says so and sends nothing. The person listens to a phone, because this equalizer is not used for the computer. After a yes the value rows are sliders, and "Close it again" is below them | `try-headset*` |
| Send, ten bands (**approved 2026-12-29 by the coordinator, under the owner's delegation**): a headset that never tells its equalizer (drawn: Arctis Nova 4). One button sends the ten together; nothing is sent while a slider moves. They start at 0 dB, and the row says that this is not what the headset has. The other rows are those of the approved page | `send-bands*` |
| Send: nothing chosen, chosen, sending, sent, could not be sent | `send-none`, `send-chosen`, `send-wait`, `send-sent`, `send-failed` |
| Nine settings: knobs, layout, tapping; side light; colour of each key; keep in the mouse; keys kept in the keyboard and other computers; lights of newer G devices | `nine-*` |

- **"Did it work?"** has no main button, and nothing has the focus: the device that is tried can be the keyboard, so Enter or Space alone never keep a value.
- **Try it:** only a click on "Yes, keep it", or moving the focus to it and pressing it, keeps the value. No, no answer, leaving the page and closing the app put the old one back.
- **"The old value is back"** is said only after the device was asked again and named it.
- **A setting that was opened on earbuds** is on the page once: the row that only shows it goes, and so does the line that settings for this model are not supported yet (coordinator, 2026-12-26).
- **A trial that was cut off** stays on Home until the device has its old value again, or the person chooses "Leave it as it is".
- **Send:** a value is marked only while it is chosen and being sent. Afterwards the page says when it was sent, and marks none.
- **Keep in the mouse** and **another computer** ask first, and name the way back.

## ATK, VXE and VGN mice (approved 2026-12-26 by the coordinator, under the owner's delegation)

`atk-mice.js` (`ATK` in `inputs.js`), eleven scenes "Mice and keyboards: ATK, VXE and VGN". Two new rows, both in the style of the DPI rows that exist, a
list of stages without two of its buttons, and two sentences about the helper program on Linux. Nothing else on the page moves, and no approved scene changes. Pictures: `review/atk-*.png`.

| What | Scenes |
|---|---|
| Lift-off distance of a sensor with eleven heights | `atk-height`, `atk-height-wait`, `atk-height-failed` |
| Colours of the stages | `atk-colours`, `atk-colours-own`, `atk-colours-wait`, `atk-colours-failed` |
| Stages whose number stays | `atk-stages-fixed`, `atk-stages-fixed-edit` |
| Linux: the helper program asks the mouse, or is not there | `atk-helper`, `atk-helper-missing` |

- **Lift-off distance** in the group "Movement", where the mouse of `unb-move` has two chips: a slider from 0.7 to 1.7 mm in steps of 0.1, with the value in words ("1.2 mm"). These are the
  heights the maker's app has for that sensor. A sensor with two or three heights keeps its chips.
- **Colours of the stages** in the group "DPI", below the stages. One tile for each stage, the size of the tiles above, with a dot of its colour. The tile of the stage in use is open at first; a click on
  another only opens it and sends nothing. Below are the swatches of the lights, "Other colour…" and its card, for the open stage. The right end of the row says which stage is open and
  its colour. Only for a mouse whose stages have a light that the app can change.
- **Stages whose number stays:** where nobody was seen to add or remove one, there is no "Add a stage" and no bin, the button says "Change…", and the line says that the number stays. This is not the
  profile that always has five (`in-mouse-profile-stages`), which keeps its greyed buttons with the reason.

- **The helper program (Linux):** no new kind of row. Where it asks the mouse, the page ends with a sentence about the keys of the mouse's buttons, after the one that is
  there on every page (`atk-helper`). Where it is not installed or was not allowed to start, the banner of "No access" says that, where it comes from and what happens to the
  keys (`atk-helper-missing`), and nothing else is on the page. Both say exactly what happens to the keys and nothing softer.

**Built (2026-12-26):** all of it (`view/input/rows.rs`, `screens/input/dpi.rs`; tests in `tests/atk_mice.rs`, pictures `atk_*`).

## Several magnetic keys at once (approved 2026-12-27 by the coordinator, under the owner's delegation)

`magnetic.js`, group "Mice and keyboards: depth of several keys". It takes the place of the page "for later" that was approved on 2026-12-23: the same slider, now on the page of one key and
with rapid trigger. Values are made up. Pictures: `review/in-depth*.png`.

| What | Scenes |
|---|---|
| The row of choices above the keyboard, "One key" chosen: the page is as before | `in-depth` |
| W A S D; keys of one's own choice; all keys; none | `in-depth-several`, `-own`, `-all`, `-none` |
| A second press further down, and a guard against slips, on the page of one key of an Apex Pro with firmware 4.16.8 (**approved 2026-12-29 by the coordinator, under the owner's delegation**): two groups below the key. What the second press does is chosen on the page about keys, where a choice of the press is above the keyboard. The maker calls the guard "Protection Mode". The time is one for the whole keyboard. Fn and the left Windows key have neither | `in-deeper*` |
| Waiting; the originals on their way back | `-wait`, `-back` |
| Some keys did not take it; none did; no answer; cut off in the middle | `-some`, `-failed`, `-silent`, `-cut` |
| Rapid trigger: waiting; one key did not take it; no distances yet; a distance nobody knows; different distances | `-rapid-wait`, `-rapid-some`, `-zero`, `-odd`, `-mixed` |
| Unplugged | `-unplugged` |

- **Which keys:** "One key", "W A S D", "Several", "All keys". Choosing sends nothing. A click on a key adds it or takes it out, also after "W A S D" or "All keys", and the choice is then
  "Several". A key that cannot be changed (Fn) is never chosen, and the footnote of "All keys" says so.
  The title then has the number: "All 60 keys".
- **Different values:** the range in words and no thumb. The slider gives all chosen keys the same. It asks once, where it is let go.
- **Rapid trigger:** a switch while the chosen keys agree. Otherwise two buttons, "Turn on for all" and "Turn off for all", and a line that says for which it is on.
- **Distances of 0:** "Set both to 0.2 mm" only for the keys that have none. The others keep theirs. Rapid trigger can be turned on afterwards.
- **A distance nobody knows:** that key keeps its rapid trigger, is named, and is left out. Its depth changes with the others.
- **After it:** the page names the keys that took it and those that did not, with what those still have. "Try again" sends only what is still missing.
- **Cut off in the middle:** the keyboard stores only with the last report of a change. Closing the app waits for that one (a second or two). After a pulled cable or a crash the page says that what the
  keyboard says may not be in effect. The originals are on disk since before the first change, so they can be put back at the next start.
- **"Put the originals back"** is for the chosen keys: depth, rapid trigger and distances, each key its own.
- **No ready sets:** the only numbers found are those of the maker's older keyboards.

**Built (2026-12-27):** all of it (`view/input/keys/several.rs`, `screens/input/depth.rs`; tests in `tests/input_keys.rs`, pictures `input_depth_several*`).

**Found by walking through the built app (2026-12-27),** with made-up keyboards; words only, no new places:

- After a cut-off the two buttons that put originals back can be used also when no key differs any more: the app may have been closed after the last write. The row at the end then says "The last change was cut off".
- Where one key must keep rapid trigger (Razer), keys that do not agree say which have it, as always, and then why it cannot end for all. Only "Turn on for all" is there.
- "The numbers are what it says now." in place of "said before", once the keyboard was read again.
- "Held, it does what it did before." where a key does something that has no name, such as changing the layer.

### The dead zone at the bottom, and letting go (approved 2026-12-29 by the coordinator, under the owner's delegation; `in-depth-ends-top` proposed the same day)

Scenes `in-depth-ends*` and `in-depth-several-ends`, a group below that of the chosen keys, and `try-let*`. For the magnetic keyboards of MonsGeek, Akko and their relatives.

- **"Dead zone at the bottom"** is there with rapid trigger and without, from none to 1.0 mm at most. With the number for letting go it is never more than 3.3 mm, which is what the maker's program keeps to: with 2.8 mm,
  as they come, the slider ends at 0.5 mm, and the line under the title says why. It holds the other way round, too: the number for letting go ends where the dead zone begins, and a change that does not fit one of
  several keys is refused for all of them. No value is lowered by itself. Several keys: the least of what each takes. Several keys with different values: the range in words, no thumb, as for the depth.
- **"Number for letting go"** is on no page until the person has said yes in "Try it" (`in-depth-ends-open`), and then only for one key at a time and only while that key has no rapid trigger, because the keyboard uses it only then.
  It is shown as the keyboard has it, and the row goes on saying that it is not known for certain from where it counts.
- **The trial** (`try-let`, `-ask`, `-yes`, `-stuck`) changes the key F and no other. It says that the sources disagree, and that the key may repeat or stay pressed until the old value is back. Its buttons are for the mouse, and the
  old value goes back by itself after 30 seconds. It goes back after a yes, too.
- **A yes while F is still held** leaves nothing behind: the old value goes back first in every case.
- **The dead zone at the top** is one more row in "Try it" (`try-ends-row`, `try-top`, `-ask`, `-yes`), with the same care, for firmware from 4.00. It can only be felt on a key that would react sooner, so F gets a depth of 0.3 mm together with it. Both old values
  are saved first, and both go back.
- **"Dead zone at the top"** has a group of its own above the other one, "At the top", once the person has said yes (`in-depth-ends-top`): one key at a time, 0 to 1.0 mm, with rapid trigger and without.
- **"Put the original back"** and "Put every original back" include all of them.

## Ready sets for games (proposed 2026-12-29, not approved yet)

`ready.js`, group "Mice and keyboards: ready sets for games", scenes `rdy-*`. A page of its own, reached from the page about depth, only where Device Center can change depth.

| Set | What it changes | Why (our own reasoning; nobody measured it) |
|---|---|---|
| Quick steps | W A S D: 0.8 mm; rapid trigger, 0.3 mm down and up | early, but not at a resting finger; you stop when you begin to let go |
| On the beat | D F J K: 1.0 mm; rapid trigger, 0.5 mm down and up | all four alike, and ready again without letting go all the way |
| No slips | every key but Fn: 2.6 mm; rapid trigger off | a key that is only touched does nothing |

- **Named as ours, not the maker's,** on the list and under each set. No set uses "Last key wins", which some games forbid.
- **Shown first:** the drawing has the depth that each key will have, and the rows what it has now. Nothing is sent before "Use it".
- **"Put back what was there before"** gives every key what it had before the set, not the original of the keyboard, also after single keys were changed since. It is saved on this computer before the first change. A second set on top of the first keeps the first saved values.
- **A keyboard that stops answering in the middle:** the page says how many keys have the set, and offers to go on or to put back.
- **After building (2026-12-29):** the button after a cut says "Try again", as everywhere, and goes on where it stopped. While the keyboard does not answer, no number is said, because nobody knows it. "Every key confirmed it." stands in place of a number after everything went back. A set on top of another says so.
- **Left out by name:** rapid trigger where Device Center cannot change it. A number that a keyboard does not have goes to the next deeper one it has, and the page shows that one. "Not for every key" as on the page of several keys.

## The rule for one keyboard (approved 2026-12-27 by the coordinator, under the owner's delegation)

`access.js`, group "Mice and keyboards: access on Linux", scenes `in-access*`. For keyboards for which no rule comes with Device Center (VIA, and later Keychron and Lemokey) while Linux does not let the app open them. Pictures: `review/in-access*.png`.

- **On the keyboard's page** the banner says why it is not opened, and a row leads to the rule. Where there is none, the row says why: what is typed comes over the same interface, Linux does not say for certain, or it is the Flatpak version.
- **The page of the rule** starts with the price, then the rule for exactly this keyboard (its ids and the number of its interface, from what Linux says), one button to copy it, and how to install and undo it.
- **Device Center never installs it**, and never opens a keyboard to find out.
- **For a Wooting keyboard** (`in-access-depths`) the first sentence is another one, because the keyboard tells every program that may open it how deep each key is.

## What else a key can do (approved 2026-12-27 by the coordinator, under the owner's delegation)

`magnetic.js`, group "Mice and keyboards: what else a key can do", scenes `in-more*`. A page of its own, reached from a row in the group "Keys" of the keyboard's page, "Second jobs", and only for models on
which a source says what these jobs do. Values are made up. Pictures: `review/in-more*.png`.

| Job | Also called | Scenes |
|---|---|---|
| Nothing more | | `in-more` |
| Last key wins | Snap Tap, SOCD | `in-more-snap`, `-pick`, `-ready`, `-taken`, `-wait`, `-failed`, `-half`, `-set` |
| Tap and hold | mod-tap | `in-more-hold` |
| Stays on | toggle | `in-more-stay` |
| Several in use; unplugged | | `in-more-several`, `in-more-unplugged` |

- **Choosing a job sends nothing.** "Use it" sends it, and is there only when everything is chosen. "Take it off" makes the key what it was before.
- **The second key** is chosen in the drawing: "Choose a key…", then a click. The app never asks to press a key, because it does not read what is typed.
- **Last key wins** always shows the sentence that some games forbid it. Both keys get the job, or neither: when one did not take it the page says so and offers to take it off.
- **A key that has a job** shows it below its name. Its other changes, on the pages about keys and depth, are closed until the job is taken off.
- **Not here:** several actions by how deep the key is (DKS). The readings differ on where its second point is, so there is no chip for it.
- **The footnote** says that nobody is known to have tried it on the model, as long as that is so.

### One of two keys: which one counts (approved 2026-12-29 by the coordinator, under the owner's delegation)

Scenes `in-more-two*`, on the same page. Keyboards that know more ways than "last pressed" (Keychron and Lemokey with magnetic keys, Wooting) have the chip "One of two" in the place of "Last key wins"; the others keep theirs.

- **Which one counts** is a row with one sentence about the chosen way, and the ways below it as chips: "Last pressed", "Always A", "Always D", "The deeper one", "Neither". "Always" has the names of the two keys, so nobody must know which one is the first.
- **"Last pressed" is chosen at first**, as on the other keyboards. A click on a chip sends nothing; "Use it" does.
- **A way that is in use** can be changed at once to another one of the same two keys with "Use it", without taking it off first.
- **Below the key** in the drawing stands "last", "one", "deep" or "none".
- **The warning about games** stays for all of them: they are one kind of thing (SOCD).
- **"The deeper one"** is there only where the maker's firmware or app has it. Keychron has a second kind of it, with which both count when both are all the way down: that one is shown as "other" and not offered.
- **What a key does when the other one is let go** is said only where the source shows it: for Keychron and Lemokey, not for Wooting. There "The deeper one" has the line "What happens when both are all the way down is not known." instead.
- **A key that stays on** lets go after a longer press on Wooting, as on the first keyboards with this page, and keeps on Keychron.
- **Tap and hold on Wooting** (2027-01-01) has no row "Counts as held after": the keyboard has its own time and no source says its unit. The words below the key say "How long a tap can be is the keyboard's own, and is set in the maker's app."

## Games (approved 2026-12-27 by the coordinator, under the owner's delegation)

`games.js`; states `#scene=gm-*`, group "Games" of the state list; pictures `review/games-*.png`. What was found about systems and devices: `docs/research/games.md`. No approved scene changes.

A game is a scene with one difference: the values from before go back. So it has a list of its own, "Games", and uses the words of the scenes for the rest. Not "game profile": "Profile" is what a device has stored.

| What | Scenes |
|---|---|
| The row in Settings; the line on Home, only while a game is on or something was not put back | `gm-settings`, `gm-home`, `gm-home-away` |
| The page | `gm-empty`, `gm-list`, `gm-flatpak` |
| Add a game: which one | `gm-pick`, `-reading`, `-none`, `gm-once`, `-found` |
| What the devices do | `gm-new`, `-none` |
| One game | `gm-one`, `-on`, `-delete`, `-flatpak` |
| It runs | `gm-run`, `-part`, `-two`, `-again`, `-hand`, `-gone` (these two approved 2026-12-27 by the coordinator, under the owner's delegation), `gm-unsaved` |
| It ended | `gm-going`, `gm-back`, `gm-kept`, `gm-away`, `gm-failed`, `gm-crash` |

- **Off until the person turns it on**, in each game, and off for a game that is taken from a file. The page says in one sentence what is looked at.
- **Only what a device does not store** can be chosen. The rest is listed with "By hand only: the device may store this", so nobody looks for it in vain.
- **The values from before are on the disk first.** Without that nothing is changed. They go back when the game has ended, when Device Center is closed, and at the next start after a crash, each confirmed. After a restart while the game
  still runs, they stay on.
- **What the person changed meanwhile stays.** It is named.
- **While it runs, only what the devices have now is counted as set.** A device that went away since, and what the person changed, are named (`gm-run-hand`, `gm-run-gone`), on Home too.
- **A game that is being added waits** while the person sets a device on its page: "Add a game" leads back to it, until Cancel or the end of the app.
- **A device that is away** is named, on the page and on Home, with "Put back". It is not put back by itself when it comes. When it has the old value already (a mouse that forgot), the line goes.
- **A device that slept or was off during the game** has the value from before again. When it is back and says so, it gets the game's value once more, at most 6 times in an hour for a device. Not when the person changed it: here, or on
  the device as far as that was seen (the device is read every 2 minutes while the game is on). When the device was not seen to be away, nothing is set. Only for what is known not to be stored.
- **"Nobody is known to have tried this kind of change on this model."** stands under a device where that is so: no real one was seen to take it without storing it. The page of a scene that follows the program in front says it too.
- **Two games:** the one that was started last counts. **Another window in front** changes nothing. Meanwhile scenes do not switch by the program in front.
- **"It is not in the list":** the game is started once, and the page shows what was started since. The names are forgotten with the page.

## Magnetic keys of Keychron and Lemokey (no page of its own)

The pages "Depth" and "Second jobs" above, unchanged, for keyboards whose keys come from VIA. Where the content differs:

- The keys are in the order of a list, as on their page of keys, and each is there once: the depth belongs to the key and not to a layer. A key has the name of what it types in the first layer, or its row and column.
- "Second jobs" has "Nothing more", "One of two" (above) and "Stays on". The line under the last one is "However long you hold it, it stays pressed until you press it again.", because these keyboards do not let go after a long press.
- The slider goes from 0.2 to 3.8 mm, or as far as the maker says for the model.

## Analog keys of the Razer Huntsman V3 Pro (no page of its own)

The same two pages, for a keyboard that only takes a change until it is unplugged:

- The footnotes say "until it is unplugged. Then it does again what its profile has." in place of "in the profile in use, also on another computer".
- Rapid trigger has no switch while no key has it, or while it is the only key that has it. The line under "Rapid trigger" says why, and what to do.
- "Second jobs" has "Nothing more" and "Last key wins", for one pair.
- On the page about keys nothing can be chosen, and the line says that only how the keys react is changed from here.

**Keep it in the keyboard (approved 2026-12-28 by the coordinator, under the owner's delegation).** (Built 2026-12-29.) A group "When it is unplugged" before "Put every original back…", on the page "Key depth". One row with a
button "Keep it": it writes how the keys react now into the profile in use, all at once, because every such message wears the memory. The line counts the keys that differ from
what is stored. Then the row says "The keyboard has kept it", and the footnote says "in the profile in use, also on another computer". The button is off when nothing differs.
"Put every original back…" also puts back what the profile had. Scenes `in-keep`, `-none`, `-wait`, `-done`, `-failed` (`magnetic.js`).

## Keyboard screen on wired Apex Pro keyboards (approved 2026-12-29 by the coordinator, under the owner's delegation)

`inputs.js`, scenes `in-screen-*`. Only on the supported wired Apex Pro TKL (2023) and Apex Pro Gen 3, below Keys.
The preview shows the local PNG in black and white, at twice the screen's 128 × 40 pixels. Dropping a file or pasting
a path and choosing Preview never sends it. Cancel discards the preview. Send for 30 seconds starts a temporary display.
Clear screen requests release early, including after the app starts again. A reply from the transport confirms only
that the request went out. Unsupported files say “Save it as a PNG first.” Unavailable devices cannot send anything.

## Magnetic keys of the SteelSeries Apex Pro (no page of its own)

"Keys" and "Depth" as for the others, for the Apex Pro Gen 3, Apex Pro and Apex Pro TKL. It forgets a change when it is unplugged, so the notes are those of the Huntsman V3 Pro. **One row instead of two:** the keyboard has one distance for rapid trigger, so
"Presses again after" and "Lets go after" are one slider, "Reacts again after" (**approved 2026-12-28 by the coordinator, under the owner's delegation**), with "How far it must move, down or up: the same for both". The left Windows key and Fn have no depth, nor have the keys without a magnet. With another firmware
than 4.16.8 the page says so and nothing is sent. The rule for Linux is that of `in-access-depths`.

## MCHOSE magnetic keyboards: the page "Keys" (2027-01-01, no new screen)

The keyboards that had only "Depth" get the page "Keys" as for the other magnetic keyboards: a key, mouse buttons and wheel, media, nothing, and "Original". Fn, keys with a second job and places without a key say why they cannot be changed. The app says that nobody is known to have tried it on the model, except Ace 68 Air III and Ace 68 II. The page "Second jobs" is the one the other magnetic keyboards have: one of two (with "Last key wins"), tap and hold with a time, and a key that stays on.

## Magnetic keys of Wooting (no page of its own)

The same two pages, with the footnotes of a keyboard that stores a change. Where the content differs:

- "Second jobs" has "Nothing more", "One of two" and "Stays on". On the page about keys nothing can be chosen.
- The wired 60HE+ with firmware 2.13.0, 2.14.1 or 2.14.2 also offers "By depth" (`in-more-deep-own`). The keyboard sets the points. The footnote says "As far as we know, nobody has tried how second jobs of a key work on this model with Device Center yet." If a job has an unknown second depth, the whole list stays as it is and no second jobs can be changed.
- While another program reads the keyboard, nothing is asked or changed, and the line under the slider, or the page when nothing was read yet, says: "Another program, such as Wootility, is reading this keyboard now. Close it, then try again."

## Magnetic keys of MCHOSE (no page of its own)

The page "Depth" as for Wooting, without "Second jobs". The line while another program reads the keyboard names "M HUB". The rule for Linux is that of `in-access-depths`.

## One-shot keys (VIA and Vial from version 11, 2027-01-01, two more rows on "Layers")

"Another layer for the next key" (a chip for each layer above that of the key) and "A modifier for the next key" (chips of Ctrl, Shift, Alt and Win, as "Held, it is"). A cap shows "L2 next" or "Shift next". Picture: `design/mock/review/034-one-shot-keys.png`. Approved 2027-01-01 by the coordinator, under the owner's delegation.

## Layer keys, tap and hold (VIA and Vial keyboards; `layer-keys.js`)

Two more kinds on the page about keys, "Layers" and "Tap and hold", for keyboards that speak version 11 or newer, and for Vial.

- **Layers** has "Another layer while it is held" and "A layer on and off", with the layers above the one on the page, and on layers above the first "Same as the layer below".
- **There is always a way back.** A key can lead to a layer while it is held only when it is "Same as the layer below" on that layer, and switch one on and off only when it is so on every layer
  above. As long as it leads there, it stays so on those layers, and the page says why. (Held, the other layers do not count: many Keychron keyboards have a first layer for Mac and one for Windows, and
  the firmware remembers in which layer a key was pressed, so a held layer always goes off.) "On and off" is only on layer 1. What is chosen is stored key by key, and the whole map is read again before each change.
- **A key that led to another layer before the first change** can be changed, as before. A note above the choices says what that can cost, and "Put the original back" always works for it (the coordinator,
  2026-12-29, under the owner's delegation). The Fn key of the makers' own keyboards stays closed.
- Going to a layer for good, another first layer, and "for the next key only" are not offered. A key that has one already is named as "does something else".
- Which layer is on cannot be read. So before a key for "on and off" is changed, the page says to turn the layer off.
- **Tap and hold** keeps what the key types now, for a tap. Held, it is a left Ctrl, Shift, Alt or Win, or a layer (with the same rule). A key that types no plain key has to get one first.
- "Put every original back" writes layer 1 first, so that no key leads to a layer whose way back is gone.

## "One of two" by letter (Keychron)

- "All keys at once" was drawn and taken out again on 2026-12-29: the firmware refuses the change (`docs/vendor-parity.md`).
- **"One of two"** on the page "Second jobs", as for magnetic keys, without "The deeper one" and "Stays on". It counts by letter, so the page says that every key that types it belongs to the pair. The keyboard has
  room for a number of pairs that it says itself. When none is free, "Use it" is off. That a pair is kept when the keyboard is unplugged cannot be read, and the footnote says so.

## Turning the sensor, and three performance modes (MCHOSE mice; `unblock.js`, scenes `unb-turn`)

Two rows at the end of the group "Movement".

- **Rotation of the sensor:** the row that some Razer mice have, here from -30 to 30 degrees. No source says to which side a positive angle turns, and the line says so.
- **Performance mode:** three choices with the maker's names, "Performance", "eSports" and "Ultra". It is another row than the switch "Performance mode" of Logitech's office mice, which has only on and off.
- The mouse takes about two seconds to say the new value, so "Waiting…" stays longer than for the other rows.

## Several keys at once, and mouse buttons, on a key (MonsGeek, Akko and the like; `layer-keys.js`, scenes `in-several`)

Two more kinds on the page about keys: "Mouse", with the same choices as for a mouse, and "Several keys".

- **Several keys** has one or two of Ctrl, Shift, Alt and Win, the left ones, and one more key. Nothing is sent before "Use it", and the line beside the button says what the key will type.
- In the drawing such a key has a plus and its last key, as "+Esc". The whole is in "Does now".
- Fn is not among them.

## By depth: one key, up to four things (`by-depth.js`, scenes `in-more-deep`)

A choice "By depth" on the page "Second jobs", for magnetic keys whose maker calls it DKS (Keychron and Lemokey, MonsGeek and Akko, Wooting).

- **Two depths** with a slider each, and below them up to four keys. "Add a key…" lets the person click the key in the drawing, as for the other second jobs.
- **Four points for each key:** on the way down at the first and at the second depth, and on the way up at the same two. At each it does nothing, taps, presses or lets go. A click on a point opens these four below it.
- **No key stays pressed,** on whatever way the key goes: pressed only past the first point, or past both, or past the second one several times. "Use it" is off while one can, and the line says which, how, and what to choose. Letting go at "Up, first" is always enough. The
  protocol refuses such a job, too. (Condition of the yes, 2026-12-29.)
- A tap at "Up, first" comes on some keyboards (Keychron) only when the key was past the second point. The line under "What is typed" says so while there is one.
- Where the sources disagree on the second point (MonsGeek M1 V5 TMR, Attack Shark X65HE), its line says that it may be at 3.2 mm whatever is chosen, it begins there, and beside "Use it" stands what may come out differently (`in-more-deep-unsure`).
- A keyboard that cannot keep something as it was chosen says at which point, and "Use it" is off. One that keeps the same in fewer things shows the fewer things.
- A keyboard whose points are not chosen (the wired Wooting 60HE+ above) has one line in the place of the sliders, "Where the points are: The first is how deep the key must go. The second is all the way down."
- On a narrow window each key has two lines of two points, with what each point is over it.
- A job by depth that is in use can be changed at once: "Use it" is then in the place of "Take it off".
- Nothing is sent before "Use it". The whole job is read back. Fn is not among the keys.
- A keyboard that cannot do some of these at some point does not offer them there. A job with something we do not know is shown as "another job" and left alone.

## Notes for keys, lights with the screen, and actions with the mouse (proposed 2026-12-28, approved 2026-12-29 by the coordinator, under the owner's delegation)

`key-notes.js`, states `kn-*`, group "Keys and lights"; `actions.js`, states `ac-mouse-*`. Pictures `review/kn-*.png`, `review/ac-mouse-*.png`.

- **Settings, "Keyboards and lights"**, two switches, both off at first (`kn-off`, `kn-on`). "Say when Caps Lock goes on or off": a small note at the bottom of the screen for a moment (`kn-caps`, `kn-nocaps`). Only the state of
  Caps Lock is looked at, never a key. "Lights go off with the screen": only on devices that are known not to store it, and the line says how many of them there are. The old value is on the disk first, as for a game.
- Where the desktop does not allow it, the row says so and has no switch (`kn-nonote`, `kn-noscreen`).
- **A fifth kind of action, "Use the mouse"** (built 2026-12-29): a click, turning the wheel, or a move of the pointer. It is safe in the same way as "Press keys": the same limits, "Stop", off when it comes from a file.
  Where a Linux desktop has a leave of its own for it, the group "Typing" has a second row, "Allow using the mouse" (`ac-type-mouse`), only while an action uses the mouse.
- **Built 2026-12-29.** Two lines came with it (`kn-linux`, `kn-windows`). On Linux the app has no window while it is in the tray, so the note is shown only while the window is open, and on Wayland not at all: a window there cannot be put in a place and takes the focus. Windows
  tells a program whether Caps Lock is on only from the keys it hears itself, so the row says "Not here". A light whose keyboard slept when the screen came on comes back when the keyboard does.
- **Conditions of the yes.** Caps Lock: only the state of the lamp is read, on Linux that of the LED and never an input device; no udev rule and no new permission in the packages. Where only listening to keys would tell it, the row says "Not here".
  The note takes no focus and cannot be clicked. Lights: the old value also goes back after a crash, or when the app starts again. The mouse: a highest number of clicks and wheel steps, nothing that repeats without end, and it never starts by itself. The click
  goes to the computer only: what the left and right button of a device do is never written.
- **Settings as a file** has no drawing: a scene holds the settings of devices, and scenes are exported and imported already.

### Profile defaults and individual magnetic keys

`in-depth-profile`, `in-depth-profile-default` and `in-depth-profile-several` show the existing depth page for the Q1 HE 8K with a reduced example board and made-up settings.
The separate profile control keeps its Apply button and offers its own restore button when changed.
Selecting even all editable keys below it changes individual settings only. A position without magnetic depth is omitted.
The depth and both rapid trigger sliders move in hundredths of a millimetre. Each setting can follow the profile independently.
One key shows which settings follow the profile and which are set for the key. Restoring a key restores those choices too.
Pending and failed writes appear beside the control they belong to. Readback describes the profile and makes no claim about live thresholds.
When the default can't be expressed exactly, the default control stays hidden and the footnote says "The profile default can't be changed here." Individual settings remain available only for keys with exact readings.
Each changed rapid trigger field uses the same restore wording as depth if it stopped or started following the profile.

## Colour of each key, for several keys at once (approved 2026-12-29 by the coordinator, under the owner's delegation; built the same day)

`key-colours.js`, group "Mice and keyboards: the colour of each key". The approved page `nine-colours`, with the row of choices of "Key depth" above the keyboard (one key, W A S D, several, all) and one group more.
For Keychron keyboards. Values are made up. Pictures: `review/in-colours*.png`.

| What | Scenes |
|---|---|
| One key, nothing changed | `in-colours` |
| Chosen and not sent yet; waiting; not confirmed | `-draft`, `-wait`, `-failed` |
| Confirmed, while the keyboard has another effect | `-set` |
| Shown from here: the old effect can be put back | `-shown` |
| All keys, with different colours | `-mixed` |
| Unplugged | `-unplugged` |

- **A colour is only chosen by a click.** "Save" sends all of them at once, and the keyboard stores them once: its memory takes only so many saves. "Cancel" sends nothing.
- **"Has now"** is what the keyboard last said, "Chosen" what is not sent yet.
- **"On the keyboard"** says whether the colours are seen. "Show them" changes only the effect, and then "Put the old effect back" stands in its place. Saving colours never changes the effect by itself.
- The way in is a row "Colour of each key" with how many are changed, below the lights on the page of the keyboard, as in `nine-side`.

## Corsair mice: angle snapping and the colour of each stage (proposed 2026-12-30)

No new row kind. Ironclaw RGB and Nightsword RGB use the rows of `atk-colours` ("Colours of the stages") and the "Straight lines" switch of `unb-move-failed`; the Scimitar RGB Elite has that switch
and read-only rows like any mouse whose settings are only read, with the line "Device Center only reads this on this mouse."

## Corsair headsets that change settings in a short visit (approved 2026-12-30 by the coordinator, under the owner's delegation)

No new row kind. The Virtuoso SE, HS80 RGB, Virtuoso MAX, HS80 MAX and Void Wireless v2 use the page of the Virtuoso XT: the same warning about a pop with the model's name, the same confirmation
and the same "Try now", with only the rows that model offers (the timer; for the last three also the sidetone level) and the timer up to 60 minutes (the Void v2 has no "Never").

## The Settings button shows a gear (approved 2026-12-31 by the coordinator, under the owner's delegation)

A closed cog with 8 blunt teeth and a hole, in place of a ring with loose rays, which looked like a light and dark switch. Same size, place and label.

## Add a device: all devices (approved 2027-01-01 by the coordinator, under the owner's delegation)

The owner saw one device where his system's Bluetooth list showed many. Scenes `scan`, `scan-all`, `scan-le` (new), `scan-empty`.

- **Nearby** lists what this scan heard, over classic Bluetooth and Bluetooth Low Energy. An audio device heard over Low Energy only has no button
  ("Heard over Bluetooth Low Energy only, so its sound cannot be paired yet. Keep it in pairing mode: Pair appears when it also answers classic
  Bluetooth."): its sound needs the classic connection. Anything else heard over Low Energy pairs, with "Pair".
- **Nameless devices** are one line, "4 more without a name", never addresses. A nameless classic audio device keeps its "Unnamed device" row, as it
  can be paired.
- Under the list: "Not in the list? It has to be in pairing mode and close to this computer. For most earbuds: open the case and hold its button until
  the light blinks." The empty list says the same in its row.
- **Already paired with this computer**: a group of its own with every device the system has paired, named model or not, each with its state
  ("Connected", "Not connected", ...), "Open" for one in the sidebar, "Connect" for one Device Center has no controls for that is not connected. A
  connect that failed is said in the row's line, in the words of the banner on a device's page. A paired device is no longer a row of Nearby once it is in this group.
- A Low Energy device that is not for audio: the confirmation says "None. Device Center has no controls for it." and its button is "Pair"; after
  pairing, no line claims that it works as an audio device.
- The footnote says "Nearby lists only devices seen in this scan."

## Shokz on the earbuds page (approved 2027-01-02 by the coordinator, under the owner's delegation)

No new layout: a Shokz device has the page of the other earbuds, with its battery cells and one switch or choice row per setting.
The labels new to that page: "Microphone noise reduction in calls", "Ignore touches while fitting", "Hold to change the volume",
"Wear either earbud in either ear", "Alert when an earbud drops", "Both channels in one earbud", "Button sounds", "Busy light",
"Refuse calls", "Reminder while muted", "Lift the microphone to mute"; for the audio delay the choices "Standard", "Low delay" and
"Steadier link". Nobody is known to have tried a change, which the page says as for the others.
Scenes `shokz-pro`, `shokz-dots`, `shokz-air`, `shokz-meet` in `brands/earbuds.js`. Pictures: `review/shokz-*.png`.

## Zones of Keychron and Lemokey keyboards (2027-01-01, the page of the colour of each key)

**Not built into the app for now: changing the zones waits for the owner's yes.** A group "Zones" below "On the keyboard", on keyboards that say they have them: put the chosen keys in zone 1 or 2; for each zone its effect (seven, by what they do) and colour; "Show them" and "Put the zones back". A change is stored at once. Scene `in-colours-zones`; picture `design/mock/review/034-zones.png`.

## Wooting: colours and brightness (2027-01-01, the page of the colour of each key)

No row "On the keyboard" (the keyboard's effect does not say whether the colours are seen); a group "Brightness" with 25, 50, 75 and 100 percent and "Put it back"; the words before saving say that saving also keeps what was chosen elsewhere. Scene `in-colours-brightness`; picture: `crates/dc-app/tests/snapshots/input_colours_brightness_dark.png`.

## Lights of an Aerox 3 Wireless (2027-01-01, the "Send" page, three more rows under "Lighting")

"Upper light", "Middle light" and "Lower light", each with ten colours by name and "Send". As everything on that page, no colour is shown as the one the mouse has.

## 034: which profile of a keyboard is in use

Scene `in-keys-profile` (`inputs.js`, `profilePick`), picture `review/034-keyboard-profile.png`. On the keys page of a keyboard that goes through several profiles of its own and where another one can be put in use (MCHOSE magnetic), a group "Profile" above the keys: a line of what it means, and the profiles as one strip. A click on another one asks the keyboard; the page then shows that profile's keys once it confirms. Keyboards without this show no such group.

Approved 2027-01-01 by the coordinator, under the owner's delegation: the profile group above (`034-keyboard-profile`), the zones (`034-zones`, scene `in-colours-zones`), the brightness of the key colours (`in-colours-brightness`) and the three light rows of the Aerox 3 Wireless in `try-it.js`.

## 034: half of a second job

Scene `in-more-half` (`magnetic.js`). A change that was cut off can leave a key with half of a second job (MCHOSE). The page of the jobs then shows, in place of the kinds, what happened and "Take it off", which gives the key back what it had. "Put every original back" undoes it as well.

## 034: a Wooting that did not take a colour

The line about saving of the key colours (`in-colours`) says on a keyboard that stores before it can be asked (Wooting): "{keyboard} did not take the colour of {keys}. It had already stored the change, so what it did take is kept. Putting the originals back undoes it." Without keys to name: "did not confirm the change, and can have stored it or a part of it. The page shows what it says now." Keychron keeps "and none was stored", which is true there.

## 034: a brightness of a Wooting saves the profile at a click

In `in-colours-brightness` the Brightness group has a line above its chips: "One click saves all the lights of this profile. Colours or brightness that another program set without saving are saved too, or replaced." `dcx` says the same before a colour or brightness change. While Tachyon mode is on, the line also says "Tachyon mode is on: this keyboard goes to 70% at most, so 75% and 100% are refused." (state `kc.tachyon`).

Approved 2027-01-02 by the coordinator, under the owner's delegation: `in-more-half`, the lines of a Wooting that did not take a colour, "Which light belongs to which key was seen on a 60HE+ only", and the brightness line in its words above.

Scene `in-more-half-new`: where the saved copy has the same half (made elsewhere, or before the copy), the second sentence reads "The saved copy is damaged in the same way, so what this key did before is not known. Taking it off gives the key the job it had when new."

Approved 2027-01-02 by the coordinator, under the owner's delegation: the line of `in-more-half-new`, in the words above.

## Your own equalizer on SOUNDPEATS, TRUEFREE and EarFun (proposed 2027-01-01)

Scenes `peats-eq`, `-eq-wait`, `-eq-sent` (`brands/earbuds.js`); pictures `review/peats-eq-sent.*.png`. Under the settings: a group "Your own equalizer" with one slider per band of the model (-6 to +6 dB, -10 to +10 dB on the
six-band EarFun models), a card with "Send this curve" and a "Send" button, and a footnote. A slider only moves the draft; nothing is sent until "Send". No curve is ever shown as the earbuds', and there is no old one to put back.
New copy: "Your own equalizer", "Send this curve", "Nothing is sent until then", "Sending your curve…", "Sent at {time}: {curve}. The earbuds can't confirm it.", "These earbuds do not say what their equalizer is, so Device Center
shows no curve as theirs and cannot put an older one back. The sliders start at the maker's standard curve.", and on models nobody is known to have tried "As far as we know, nobody has tried this on this model yet."

On TOZO models the earbuds say their curve (2027-01-01): the same group, but the sliders show what the earbuds last said (bands of 0.5 dB, -5 to +5 dB, tenths as told), a slider is sent when let go, and under them
a row "The curve from before" with "What it was before the first change" and "Put back" once the curve differs. Footnote "The sliders show what the earbuds last said." New copy also: "Waiting for the
earbuds to confirm your curve…", "The earbuds did not confirm the change. The sliders show what they last said."
1MORE models with a custom curve have the same group (whole dB, -3 to +3), refused with "Choose the Custom equalizer preset first; the curve is heard only with it." while another preset is on.

**Approved 2027-01-01 by the coordinator, under the owner's delegation** ("Your own equalizer on SOUNDPEATS, TRUEFREE and EarFun"), with three changes, made: the sliders keep the curve that was sent (`peats-eq-sent`);
a "Flat" button beside "Send" only moves the draft to the maker's standard curve; and after a link dropped with part of the bands out, "The link dropped while the curve was going out, so only part of it may have been
taken. Send it again." (`peats-eq-cut`).

## Changing a saved curve on OnePlus, OPPO and realme (proposed 2027-01-01)

**Approved 2027-01-01 by the coordinator, under the owner's delegation**, with two changes, made: a gap between the slider card and "Save this curve", and the cards right below the group that lists the presets
("Sound"), not at the end of the page. Where the earbuds keep no curve, the row says "The earbuds keep none. Save one in the {brand} app first." Scene `tozo-eq` draws the read-back equalizer of TOZO and 1MORE with
its "Put back", as approved with the SOUNDPEATS changes.

Scenes `oppo-extra`, `-curve-draft`, `-curve-wait`, `-curve-failed`, `-curve-saved`; pictures `review/oppo-extra-curve-saved.*.png`. The owner allowed changing saved curves, never adding or deleting one. Right below the preset list, per saved
curve: a card "Change “Name”" with a slider per band in the earbuds' own steps, then "Save this curve" with "Flat" and "Save", a row "The curve from before" with "Put back" once the curve differs from what it was before the
first change, and a footnote. A slider only moves the draft; "Save" is off until something moved. The note under "Custom presets" now says where to change one.
New copy: "Save this curve", "Nothing is sent until then", "Save", "Saving your curve…", "Not saved yet. The earbuds still have their own curve.", "The earbuds did not confirm the change. The sliders start at what they
last listed.", "What it was before the first change", "You can change a saved curve below; add or delete one in the {brand} app.", and the footnote "Saving also selects this curve. The numbers are the
earbuds' own steps, not decibels. Before the first change Device Center keeps the curve on this computer. As far as we know, nobody has tried this change on these earbuds."

Both pictures, `tozo-eq` and `oppo-extra-curve-saved` in its new place, **approved 2027-01-01 by the coordinator, under the owner's delegation**.

## Mouse buttons (approved 2027-01-01 by the coordinator, under the owner's delegation)

Approved with these changes, which are made here and in the app:

1. The way in is the mouse's own page: a "Buttons" row there ("Buttons in this app" where the page has a row for the mouse's stored buttons too). No Settings row and no list of mice; "back" goes to the mouse.
2. "As always" for Press (a button keeps its own job), "No action" for a movement. Where giving "hold and move" a job takes a plain press from the mouse, the app does that job itself
   for Back, Forward and the middle button; for any other button a line beside Press says that a press does nothing.
3. Ready choices without making an action first, as far as this system can do them: Back, Forward, Middle click, Copy, Paste, Undo, and on Windows and macOS also Show all windows,
   Previous desktop, Next desktop. Then the person's own actions, then "New action…". Play or pause, next and previous track and the volume keys are left out: the present action code
   presses keys of a keyboard only.
4. The chips are centred in their card, as the other chip rows, and wrap in a narrow window (checked at 900 wide). The page says when the buttons are not active: the app does not hear
   them, the desktop has not allowed typing, or the mouse is asleep or off.

`mouse-buttons.js`; states `#scene=mb-*`, groups "Mouse buttons: …". No other approved scene changes. Every page is one column, Home at the top left, with "‹ the mouse" beside it.

- A button of a Logitech mouse can do an action: per press, and for a button that can be held and moved also up, down, left and right.
- **For a program:** "For" with a chip per program; what is not chosen for the program is as "Always". "Add a program…" takes the next one that comes to the front, as on the
  page of a scene. Where the desktop says no program is in front, there is no "For" and a line says so. The program shown is kept per mouse and reset on leaving.
- **What is read:** while a button with a movement is held, how far the mouse moved. Said on the page of the button.
- The page says that nobody is known to have tried this on the model.

## Lights that follow (approved 2027-01-01 by the coordinator, under the owner's delegation)

Approved with a small colour dot on each colour chip; the chips are centred in their card, here and in the app.

`live-lights.js`; states `#scene=lv-*`, groups "Lights that follow: …". In the Lighting group of a mouse or keyboard whose light changes are not stored in it, a row "Lights that
follow"; it opens one page for all such devices. No other approved scene changes. Off until the person chooses a source, and off again at each start. The screen and the sound are read only
while it is on, stay on this computer and are never stored; the page says so. States added after the review: sound in the Flatpak (not available), "It does not follow right now." with
the reason (tried again by itself), "Paused." while a game, a scene or the dark screen has the lights, and a device whose light was changed by hand or by a scene. The old light is put back when
following stops, on quit, and at the next start after a crash, only while the device still shows the colour that was sent last. Added after the second review: "The old light could not be written down." and "The colour could not be written down.", and on the mouse buttons page the sentence about two people logged in at once.


## 034: last points on MCHOSE keys (approved 2027-01-02 by the coordinator, under the owner's delegation)

- `in-more-half-mac`: on the keys for a Mac the second sentence ends "Give it a key on the keys page." and there is no "Take it off".
- Keys page, in the line about the last change: "A change of {key} was not confirmed, so it may be wrong now. "Original" on the keys page puts it back."
- Keys page, above the keys, where the saved copy does not say which keys it is of: a row "Make a new copy" with "The saved copy of these keys does not say which keys it is of, so no key is changed against it. A new copy takes what the keys do now as their original. The old file is kept." `dcx input keys <device> use-copy new` does the same.

Approved 2027-01-02 by the coordinator, under the owner's delegation: for several keys "A change of {keys} was not confirmed, so they may be wrong now. "Put all back" on the keys page puts them back."; for one key the line above, with the button that works ("Take it off" for a whole second job, else "Original").

## Touch controls on Edifier earbuds (proposed 2027-01-02)

**Approved 2027-01-02 by the coordinator, under the owner's delegation.** "Monitor mode" keeps the maker's word, as no source says
what it does.

No new layout: on the earbuds page a group "Touch controls" with one chip row per tap or hold that the earbuds say they have, scene
`edifier-touch` (`brands/edifier.js`), picture `review/edifier-touch.png`. New copy: "Touch controls"; the rows are named for the tap
("Left earbud, double tap", "Right earbud, press and hold", "Single tap", …) and the chips for what it does ("Play or pause",
"Next track", "Cycle noise control", …). A tap set to a list of modes (noise control, scene or game mode) shows that word; it is not
changed, and the change is refused with "this tap or hold is set to something device-center does not set, so it could not be put back;
change it in Edifier's app". Nobody is known to have tried a change, which the page says as for the others.

## Putting a tap or hold back (Edifier, 2027-01-02, asked for by the coordinator's review)

**Approved 2027-01-02 by the coordinator, under the owner's delegation,** with the tap named in the label.

Before a tap or hold is changed for the first time, what it did is read and kept on this computer. While it does something else, a
chip row below it, "{the tap}, before the first change", has one chip "Put back: {what it did}". Scene `edifier-touch-before`
(`brands/edifier.js`), picture `review/edifier-touch-before.png`. The row goes once the earbuds show the old action again.

## Power-off timer on Edifier earbuds (2027-01-02)

**Approved 2027-01-02 by the coordinator, under the owner's delegation,** with the "Not confirmed: the earbuds report N minutes."
line and the line for a time that is not one of the chips. Added after that, asked for by the coordinator and approved by them the
same day: below "Turn off after", "We do not know if it also turns off while music plays."

Opened by the owner on 2027-01-02, relayed by the coordinator. On the earbuds page a group "Power" with one chip row, "Turn off
after": "Never" and the minutes of the menu that the earbuds name. After a change, "Turn off after, before the first change" with
the chip "Put back: {what it was}", as for a tap. Scenes `edifier-timer` and `edifier-timer-before` (`brands/edifier.js`),
picture `review/edifier-timer-before.png`.

A change of it that is not read back says "Not confirmed: the earbuds report {N minutes}." below the chips, as what is read may
be the time left. A time that is not one of the chips is said as for any value: "Turn off after: 45 minutes. No option is
selected."

A change over a time that is not ours to write over is refused with "the power-off timer reads {N} minutes, which device-center
could not put back; change it in Edifier's app" (approved 2027-01-02 by the coordinator, under the owner's delegation; after the review of 05a9ee06).

## Immersive experience on the Soundcore P40i (2027-01-02)

The P40i was display only; it now has one change. In "Settings" a chip row "Immersive experience": "Off", "Game mode", "Movie
mode". Everything else stays a value, with the line under its group that says why, and the footnote says that nobody has tried the
change. Scene `soundcore-immersive` (`brands/soundcore.js`), picture `review/soundcore-immersive.png`. The scene of a display-only
model (`soundcore-readonly`) is now the AeroClip.

Approved 2027-01-02 by the coordinator, under the owner's delegation, with two changes of words. A group where one row is changed and others only shown says "Only the immersive experience can be
changed here. The rest is not confirmed on this model yet, so Device Center only shows it.", and so does any such group of another model, naming its rows (the A40's noise control: "the noise control
mode"). The footnote names the change: "nobody has tried these changes on this model yet: immersive experience."

## Power-off timer on the CMF Headphone Pro (2027-01-02)

**Approved 2027-01-02 by the coordinator, under the owner's delegation.** Added after that and approved the same day: below "Turn off
after", "We do not know if it also turns off while music plays."

Opened by the owner on 2027-01-02, relayed by the coordinator. In "Controls" a chip row "Turn off after" with the five times of
the maker's app (30, 60, 120, 180 and 240 minutes; it has no "never"), and after a change "Turn off after, before the first
change" with "Put back: {what it was}". Scenes `nothing-cmf-timer` and `nothing-cmf-timer-before` (`brands/nothing.js`), picture
`review/nothing-cmf-timer-before.png`.

## Where the noise cancelling strength comes from (Honor, 2027-01-02, asked for by the coordinator)

**Approved 2027-01-02 by the coordinator, under the owner's delegation.**

The footnote of the page of the Earbuds 2 SE, 2 Lite, 4, X9 and X10 Pro ends: "Turning noise cancelling on uses the strength last
heard on this computer, which may be older than one set on the phone." No layout changes.

Approved 2027-01-02 by the coordinator, under the owner's delegation: in that line, from five keys on, the first three are named and "and N more" follows. For one key the line also names only what works (the coordinator's review points): "Give it a key on the keys page." for a half on the keys for a Mac that the saved copy has too, and "Put all back" for a whole second job that the saved copy has already.

Approved 2027-01-02 by the coordinator, under the owner's delegation, without another program's name: on the X10 Pro one sentence stands before that
line, "Where this computer has heard no strength, 3 (dynamic) is sent."

## A button that works and was not stored (approved 2027-01-02 by the coordinator, under the owner's delegation)

Scene `in-buttons-unstored`, on the page of a mouse's buttons. An ASUS mouse keeps a change of a button only after it is told to store it. Where
the change was read back and the mouse did not say that it stored it (through the Omni receiver on Linux it never does), the line under the button
says, as a notice and not as a failure: "It works now. The mouse did not say that it stored it, so it may be gone after you unplug the mouse or
switch it off." No "Try again".

## Settings of the first profile only (approved 2027-01-02 by the coordinator, under the owner's delegation)

Scene `in-mouse-first-profile`. Rapoo mice with Realtek's chip keep profiles and do not tell which is in use. Their settings are read and changed in
the first one, and the page and `dcx` say: "These are the settings of the first profile. This mouse does not tell which profile is in use, so if
another one is, nothing changes until you switch back." No stage is marked as the one in use and none can be chosen: that is not known.
Under "DPI stages" the page says "This mouse does not tell which one is in use.", and nothing of a DPI button: no source says that every one of
these has one. A scene that holds another stage sets the values and says that the stage was left as it is.

## An action that was not deleted because the put back is not stored

Scene `ac-delete-unstored`, on the page of one action: the banner of `ac-delete` that says an original was not confirmed, with the sentence of
`in-buttons-unstored` instead, after the name of the mouse. The action stays; deleting it again is the person's choice.

## A mouse whose settings from before can be put back

Scene `in-settings-first` is the page before anything is kept: a quiet banner without a button, which says that nobody is known to have tried it and
that each change writes the whole block (asked by the coordinator with the approval, 2027-01-02).

Scenes `in-settings-kept`, `in-settings-cut`, `in-settings-cut-unknown`, `in-settings-others` and `in-settings-damaged` (pictures
`review/034-settings-*.png`), on the page of an AULA V9, under the top: one banner with the buttons that can be done. "Put settings back" where the
mouse holds a block that was written here. "Keep as it is" after a write that was cut off: nothing is changed until one of the two is chosen.
Where other settings are different from before too, "Dismiss" takes the note away: the old block stays on disk and the one setting can be set back by
hand. The words of the cut-off, other-settings and damaged states are those the coordinator asked for with the approval of 2027-01-02. A copy that
cannot be read is named, and "Set the file aside" moves it without deleting it. The six pictures were approved 2027-01-02 with those words changed; since the second review the cut-off states also say that it may be another mouse.

The picture of `in-settings-first` (`review/034-settings-first.png`) was approved 2027-01-02 by the coordinator, under the owner's delegation.
