# Sound correction: rights to the data, and how it is applied

Read 2026-12-22. Not tested on hardware.

## Where it is in the app

Every device page of headphones and earbuds has a "Sound correction" row under "More", whatever the
maker, also on pages of models the app only recognises. A watch, or a device whose kind is not
known, has no row, and neither have the Galaxy states that show only "About" and "Forget".

## Profiles are imported only

No measurement data or generated profile ships with device-center, and nothing is downloaded.

- AutoEq's code is MIT (`LICENSE` of `jaakkopasanen/AutoEq`). Its results are computed from
  measurements by several authors (oratory1990, crinacle, Innerfidelity, Rtings and others; the
  repository's `README.md`).
- Whether those results may be redistributed is an open question in AutoEq's own tracker, with no
  answer from the maintainer:
  https://github.com/jaakkopasanen/AutoEq/issues/1107 and
  https://github.com/jaakkopasanen/AutoEq/issues/1112
- The OPRA data set (https://github.com/opra-project/OPRA) declares CC BY-SA 4.0 for its data, but
  it began as an import of AutoEq's results, so the same question applies to what it holds. Ask the
  owner and the measurement authors before shipping any of it.

## How it is applied (Linux)

| Way | Why not, or why |
|---|---|
| A fragment in `~/.config/pipewire/*.conf.d` | changes the user's configuration and needs a restart |
| `pw-cli load-module` | the module lives only as long as that `pw-cli` process |
| A virtual sink made the default output | changes the default output and moves the volume keys |
| **`pipewire -c` our own file in `$XDG_RUNTIME_DIR`, a WirePlumber 0.5 smart filter** | chosen |

The filter names the headphones by address (`filter.smart.target`), so only what plays to them goes
through it. Its playback side has `node.dont-fallback` and `node.linger`, so when they disconnect it
waits and never moves to the speakers
(WirePlumber 0.5.2, `src/scripts/linking/find-filter-target.lua`; `docs/rst/policies/smart_filters.rst`).
A `GraphicEQ.txt` file is refused with a line saying to choose the ParametricEQ.txt.
`dcx soundfix off`, logout or ending the process removes everything. While EasyEffects runs
(`easyeffects_sink` is listed), it is not turned on.

Loudness: the preamp is at least 0.1 dB below the filters' computed peak and never above the file's,
so no frequency is louder than without correction. Turning it on only lowers the level. `off` raises
it back in ten steps over one second. If the process is killed some other way, the level returns at
once.

## Checked here

Ubuntu 26.10's PipeWire 1.6.8 and WirePlumber 0.5.17, run headless from the archive's packages,
with null sinks carrying made-up Bluetooth addresses as the headphones and speakers, and the level
read at each sink's monitor. **Null sinks are not Bluetooth.**

- Only what plays to the chosen sink was lowered (by the 10.0 dB of the test profile's preamp),
  also with the other sink as the default.
- With the chosen sink removed, the filter linked to nothing (the speakers got only the plain
  stream the desktop itself moved there); when it came back the correction applied again.
- `on` and `off` changed the level downwards and upwards only, never above plain sound; `off` in
  about ten steps over a second. About 0.1 s of silence was recorded where the stream is relinked.
- A killed filter process, a stopped WirePlumber and a restarted PipeWire were each reported as not
  on. After a PipeWire restart the old `pipewire -c` process stays behind with no filter; it is
  now ended when seen, so it can be turned on again.

Not checked: real headphones, Bluetooth, a real desktop session, the desktop's file chooser.
**Not tested on hardware.**

## Owner test list (Ubuntu 26.10)

Start with the music quiet.

1. `wireplumber --version` prints 0.5.x (26.10 ships 0.5.17).
2. Get the `ParametricEQ.txt` for your headphones from AutoEq's `results` folder on GitHub.
3. Connect the headphones and play music to them.
4. Open Device Center, the headphones' page, **Sound correction**. It says "Import a profile first."
5. **Choose file…**, pick the file. The page says "Imported" and the number of filters.
6. Turn on **Correct the sound**. The music gets quieter and its tone changes; the page shows the
   level. The default output in Settings > Sound is unchanged.
7. Settings > Sound: switch the output to the speakers. The speakers must sound as usual. Switch
   back.
8. Put the headphones in their case. The speakers must not get any corrected sound; the page says
   "Waiting for the headphones".
9. Take them out. Within a few seconds the correction applies again.
10. Close Device Center: the correction stays. Open it again: the switch is still on.
11. `systemctl --user restart pipewire wireplumber pipewire-pulse`, wait ten seconds, reopen the
    page: it must not say it is on. Turn it on again.
12. Turn it off. The sound comes back up over about a second, never louder than before step 6.
13. The same from a terminal: `dcx soundfix import <file>`, `dcx soundfix on`,
    `dcx soundfix show`, `dcx soundfix off`.

Report anything that differs, with the output of `dcx soundfix show`.
