# Desktop widgets (Linux)

The batteries of your headphones and other wireless devices on your desktop, without opening the app:
a KDE Plasma 6 widget, a Waybar module, and one plain line for Polybar and other bars.

They read `dcx batteries --watch --passive --json` ([format](json.md#batteries)) and nothing else (`--passive`: a
widget never opens a Bluetooth link, so it cannot take your headphones from the app), so `dcx` has to
be on your `PATH` (the `.deb` installs it in `/usr/bin`).

With the app not running, your headphones show only what the system itself reports (often one figure for the
whole device, sometimes nothing) and no noise mode; the rest is read by the app alone. That is not a fault, and
the widgets go over by themselves when the app starts or closes.

**Not tried in Plasma, Waybar or Polybar yet**, and not with real devices: tested on made-up samples.

## What they show

| Shown | Meaning |
| --- | --- |
| `72%` | The lowest current level: of the earbuds or the device, of the case only when there is nothing else |
| `low`, `full` and so on | The device says only a word. No percentage is made up from it |
| `—` | Not known, or only old values. Never 0% |
| `· Noise cancelling` | The noise mode of your headphones, while the app runs |
| `(last known)` | The value from before the device went away |
| `⚡` | Charging |
| orange, red | 30% or less, 15% or less |
| `batteries —` | `dcx` is not there, or stopped, or it lists nothing because the system's list cannot be read. Nothing old stays on screen (in Plasma the panel shows `—`) |
| A last line in the tooltip (in Plasma also over the list) | The system's list is not complete, and why: without UPower some devices may be missing |

## KDE Plasma 6

```bash
kpackagetool6 --type Plasma/Applet --install widgets/plasma/package     # --upgrade later
kpackagetool6 --type Plasma/Applet --remove io.github.DevanshChoubey.device_center.widget
```

Then add "Device Center batteries" to a panel or the desktop. It needs the `plasma5support` QML module,
which Plasma 6 installs by default on the common distributions.

Plasma's QML can read a program's output only when the program ends, so the widget runs
`dcx widget --after <rev>`, which waits for the next change, prints it and ends; the widget then starts the
next one. There is no timer polling. If it fails, or keeps returning at once, the widget waits longer each
time (up to 15 minutes); "Try again" starts it now.

## Waybar

Merge [`widgets/waybar/config.jsonc`](../widgets/waybar/config.jsonc) into your Waybar config, add
`custom/batteries` to a module list, and add [`style.css`](../widgets/waybar/style.css) to yours. The
short form is:

```json
"custom/batteries": { "exec": "dcx batteries --watch --passive --json | dcx waybar", "return-type": "json", "restart-interval": 60 }
```

Each line has `text`, `tooltip`, `class` (`low`, `critical`, `charging`, `stale`, `unknown`, `empty`,
`incomplete`, `unavailable`) and, only when the level shown is a percentage, `percentage`. Do not use `{percentage}` or
`{icon}` in `format`: Waybar draws a missing percentage as 0. Do not set `"escape": true`: the text is
already escaped. With no devices the text is empty and Waybar hides the module.

## Polybar and other bars

`dcx batteries --watch --passive --json | dcx waybar --plain` prints one plain line now and after every change,
for any bar that shows the last line of a long-running program (in Polybar: a `custom/script` module with this
as `exec` and `tail = true`). `%{` in a device name is broken apart, so a name cannot add Polybar formatting.
Other bars may have markup of their own, which is not escaped.

## Flatpak

The Flatpak keeps `dcx` inside the sandbox. Use `flatpak run --command=dcx io.github.DevanshChoubey.device_center`
in place of `dcx` in the bar commands. The Plasma widget needs `dcx` on the `PATH`: a two-line script named
`dcx` that runs that command with `"$@"` does it.

## Checking a change

`cargo test -p dc-cli widget` and `node --test widgets/plasma/model.test.mjs`.
