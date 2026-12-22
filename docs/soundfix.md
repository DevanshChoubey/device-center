# Sound correction: rights to the data, and how it is applied

Read 2026-12-22. Not tested on hardware.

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
`dcx soundfix off`, logout or ending the process removes everything. While EasyEffects runs
(`easyeffects_sink` is listed), it is not turned on.

Loudness: the preamp is at least 0.1 dB below the filters' computed peak and never above the file's,
so no frequency is louder than without correction. Turning it on only lowers the level. `off` raises
it back in ten steps over one second. If the process is killed some other way, the level returns at
once.

## Checked here

PipeWire 1.0.5 ran the generated file with a null sink as the headphones: the level at ten
frequencies was within 0.01 dB of the Audio EQ Cookbook figures.
`dcx soundfix on`, `show` and `off` were run against it as separate processes, with a script making
the links WirePlumber would make and a stand-in for WirePlumber 0.5's `sm-settings` metadata.
That run showed one link per channel, which the first version did not allow for.

Not checked: the smart filter itself. This machine has WirePlumber 0.4.17, which has none, so
routing, waiting on disconnect and the return on reconnect come from the 0.5.2 source and
documentation alone.
