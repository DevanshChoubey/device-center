# `dcx`, the command line

`dcx` is the command-line front end (`dcx.exe` on Windows). The `.deb` installs it in `/usr/bin`; in the other downloads it is
[next to the app](install.md). From the source code, write `cargo run -p dc-cli --` in the place of `dcx`.

While the desktop app runs, `dcx` asks it instead of Bluetooth, except for `scan`, `pair`, `record`, `--trace-frames` and
`--replay`; both must be the same version. Stop any other program that holds the headphones' control channel first (for
example `systemctl --user stop sonyd`).

```bash
dcx list                          # short id, name, model, link
dcx status <id-or-name>           # every value with how fresh it is
dcx set <id-or-name> mode ambient --level 12 --voice on
dcx set <id-or-name> eq bass_boost
dcx set <id-or-name> eq-bands 0 2 3 0 -1 1
dcx set <id-or-name> speak-to-chat on             # or off
dcx set <id-or-name> speak-to-chat-config --sensitivity high --duration long
dcx set <id-or-name> dsee on                      # or off
dcx set <id-or-name> pause-when-taken-off off     # or on
dcx set <id-or-name> auto-power-off 30m           # off, on, 5m, 30m, 1h, 3h
dcx set <id-or-name> voice-notifications on       # or off
dcx set <id-or-name> airpods volume-swipe on       # some AirPods; also personalized-volume, volume-swipe-length longer
dcx set <id-or-name> airpods conversational-awareness off   # also one-earbud: one-bud-noise-cancelling on, press-speed slower
dcx airpods-link <id-or-name> on  # macOS only, AirPods: open our own link (new, not tried on a Mac); off closes it
dcx set <id-or-name> airpods press-and-hold noise-cancelling,transparency   # sent only, not confirmed; also ear-detection off
dcx watch <id-or-name>            # a line per change, until Ctrl-C
dcx batteries                     # every wireless device, with --watch too
dcx input                         # mice and keyboards on USB, and their settings
dcx input try <id-or-name>        # what is not certain on this model: try it, the old value goes back without a yes
dcx try <id-or-name>              # the same for earbuds and headphones; "start" tries it, "set" changes what a yes opened
dcx input screen <id-or-name> picture.png         # temporary picture, Ctrl+C to end it early
dcx input screen <id-or-name> --restore           # request the keyboard's normal screen
dcx input send <id-or-name>       # what can be sent to a mouse that never says how it is set
dcx input send <id-or-name> polling-rate 500      # or dpi, sleep, dim; it cannot be checked; --keep: also in the mouse
dcx input set <id-or-name> --keep polling-rate 500   # and keeps everything the mouse has now, for after it was off
dcx input keys <id-or-name>                        # positions and magnetic keys
dcx input depth <id-or-name> w,a,s,d 1.20          # selected keys, in millimetres
dcx input rapid-trigger <id-or-name> w on
dcx input rapid-distances <id-or-name> w 0.20 0.35 # down, then up
dcx input depth <id-or-name> w original            # also restores rapid trigger on W
dcx input more <id-or-name>       # knobs, layout options and tapping times of a Vial keyboard
dcx input more <id-or-name> <name> <value>        # change one; "original" puts back what it was before the first change
dcx input colours <id-or-name>    # the colour of each key, on Keychron and Lemokey keyboards that keep one
dcx input colours <id-or-name> set w=ff0000 a=ff0000   # or back, show, old-effect; the keyboard stores them once
dcx input ready <id-or-name>      # ready sets for games on magnetic keys: what each would change
dcx input ready <id-or-name> use quick-steps      # or on-the-beat, no-slips; "put-back" gives every key what it had before
dcx input leave <id-or-name> 2 --yes              # to computer 2, when the device knows one there; it is gone from this one then
dcx headset set <id-or-name> band 1 -3            # equalizer in the headset: band 1, 3 dB lower; dcx headset set --help lists the rest
dcx headset status <id-or-name>   # GameBuds and GameBuds X list the actions for each press
dcx headset set <id-or-name> button left single voice-assistant
dcx headset send <id-or-name>     # what can be sent to an Arctis headset that does not say what it is set to
dcx headset send <id-or-name> sidetone low --keep # it cannot be checked; --keep: also after it was switched off
dcx check <id-or-name>            # "Check my device": which step fails, as a report without names or addresses
dcx report <id-or-name>           # "Report that it works": writes the text and a link, sends nothing
dcx record <id-or-name> --out capture.txt
```

`dcx --help` lists every command. For scripts, `--json` prints JSON ([json.md](json.md)).

On the Q1 HE 8K with version 5, use a cable and leave the active profile selected until the command finishes.
Name one or more ordinary switches to change their own settings. `dcx input depth <id-or-name> all 1.20`
changes the profile default. Explicit key settings survive. Reload the profile on the keyboard or reconnect
it for a changed default to take effect. `all original` restores the original default. For rapid trigger
and its two distances, name the keys. Restoring a key also restores which fields follow the profile.

A device is named by at least 4 characters of the id `dcx list` prints, or by its exact name.
`set` waits for the device to confirm the change and exits with 3 if it does not.
`speak-to-chat-config` needs `--sensitivity` (auto, high, low), `--duration` (short, standard,
long, off) or both; a part not given is kept from the value the device reported on this link, and
refused if there is none. `auto-power-off on` means "when taken off" (the XM4); the times work only
on models with timed power off.

On Arctis GameBuds and GameBuds X, connect both earbuds through the USB dongle. Choose
`left` or `right`, then `single` or `double` and one action listed by `dcx headset status`.
The change applies to both 2.4 GHz and Bluetooth. To undo it, choose the previous action.
Call controls, holds and triple presses stay unchanged. If the table changes during the
operation, check status again before choosing a new action. The command never retries a write.

## Recording and replaying

`--replay <fixture>` runs any command on a recorded fixture instead of Bluetooth, and `--trace-frames`
prints every frame to stderr, tagged with the device's short id (an AirPods packet that may hold
microphone sound shows only its type, subtype and length). `record` replaces the address
and name in the file's header with `02:00:00:00:00:01` and `Studio Cans`. Both mask the serial numbers,
Bluetooth addresses and names of paired devices that Device Center knows the place of; anything `record` finds
but cannot mask is named in a `# warning:` line. Until 0.1.33 `--trace-frames` masked nothing. Other personal data
is not masked: check every line before sharing a trace or a recording, and fill in the firmware, OS and date lines.

## Temporary keyboard pictures

Connect a wired Apex Pro TKL (2023) or an Apex Pro Gen 3 with USB version 0416.
Choose a still PNG up to 8 MiB, 8,388,608 pixels and 4096 pixels per side. Device Center fits the whole
image on a black background at 128 × 40 pixels. In the app, drop the file or paste its path and choose
**Preview**. Only **Send for 30 seconds** sends it. The command line sends the converted image directly.

Keep the app or `dcx` open and the keyboard connected. A static picture can cause burn-in.
The keyboard cannot confirm what is on the screen. If the image stays after an interruption,
reconnect the keyboard and choose **Clear screen** or run `dcx input screen <id-or-name> --restore`.

## Desktop widgets (Linux)

Batteries on your desktop without opening the app: a KDE Plasma 6 widget, a Waybar module, and one plain
line for Polybar and other bars. All of them run `dcx`, show an unknown battery as a dash and never show an
old value as current. Install notes: [widgets.md](widgets.md). Not yet tried on a real desktop.

```bash
kpackagetool6 --type Plasma/Applet --install widgets/plasma/package     # KDE Plasma 6
dcx batteries --watch --passive --json | dcx waybar                                # Waybar
dcx batteries --watch --passive --json | dcx waybar --plain                        # Polybar and others
```

## By depth on a wired Wooting 60HE+

Close Wootility and keep the same profile active until the command finishes.
On firmware 2.13.0, 2.14.1 and 2.14.2, check that `dcx input keys <device>` lists
`by-depth`. This example holds W with a light press and adds left Shift at full travel.

```bash
dcx input job <device> w by-depth w=press,nothing,nothing,let-go shift=let-go,press,let-go,let-go
```

The four actions run at the start of the press, at full travel, on the way back from
full travel and on release. Leave out `--at`. A key must come back up even after a
shallow press. The command backs up the keys and verifies the complete list of jobs
after saving and reloading. `dcx input job <device> w off` removes the job.
`dcx input keys <device> restore` puts back **all** saved keys for the profile.
An interruption after saving may leave an unconfirmed change on the keyboard.
Read the keys again. If the jobs differ from an old backup and Device Center cannot
verify its last change, it blocks further job edits and restores that would change the list.
Put back the original jobs in Wootility, close it and read the keys again.
Device Center has not been tested on a physical 60HE+.
