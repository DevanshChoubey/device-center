# Codec capture (Linux, PipeWire)

The Linux codec reader (`crates/dc-desktop/src/codec/wireplumber.rs`) is built against PipeWire's
documented shape (source, `derived-doc` below) and one earlier `observed` capture
(`crates/dc-desktop/tests/fixtures/pw_dump_a2dp_observed.json`, trimmed for the microphone). The
per-codec profile names, the node's codec name and how long a switch takes are **pending
observation**. This note is what the owner runs to settle them. Agents do not run it.

## What the reader assumes (derived-doc)

PipeWire `spa/plugins/bluez5/bluez5-device.c` and WirePlumber `src/tools/wpctl.c` (GitHub mirrors
`PipeWire/pipewire` master `b3afa63ba086` and `PipeWire/wireplumber` master `e4e43edebfba`, read
2026-12-06):

- A headset is a `PipeWire:Interface:Device` with `device.api` `bluez5`. Its playback node
  (`Audio/Sink`, `device.id` = the device's id) carries `api.bluez5.codec` (the codec's short
  name: `sbc`, `sbc_xq`, `aac`, `ldac`, `aptx`, `aptx_hd`, `msbc`, `cvsd`, …) and
  `api.bluez5.profile` (`a2dp-sink`, `headset-head-unit`).
- The device's `EnumProfile` lists one music profile per codec, named `a2dp-sink-<codec>`, except
  the codec PipeWire ranks first, whose profile is the bare `a2dp-sink`. Calls work the same way
  (`headset-head-unit-<codec>`, bare `headset-head-unit`). Descriptions are translated, so the
  reader never parses them.
- The bare profile's codec can be named only while it is active (from the node). Otherwise the
  reader lists it as "Best available" (G121).
- A switch is `wpctl set-profile <device id> <profile index>`; WirePlumber saves the choice. The
  reader confirms it only when the node's `api.bluez5.codec` reads back as the codec asked for,
  reading every 200 ms for up to 6 s (pending: how long a switch takes).

## What to capture

On the Linux machine, with the WH-1000XM4 connected. Each capture is one `pw-dump`, masked at once;
the raw file is deleted and never sent anywhere.

1. **Top codec**: music playing, the headset on the profile the system picked (expected: bare
   `a2dp-sink`, LDAC). File `pw_dump_codec_top_observed.json`.
2. **Another codec**: switch to AAC in the system's own sound settings (GNOME Settings > Sound >
   Output > Configuration, or `pavucontrol` > Configuration), and note roughly how many seconds the
   music stopped. File `pw_dump_codec_aac_observed.json`.
3. **A call**: open an app that records from the headset microphone (a voice recorder, or a call
   test page), so the headset switches to call quality. File `pw_dump_codec_call_observed.json`.
4. **Off** (if the settings offer it): profile Off while the headset stays connected. File
   `pw_dump_codec_off_observed.json`.

Afterwards, put the headset back on the codec it was on.

## The command

From the repository root, for each state (change the file name and note):

```sh
umask 077
raw="$(mktemp)"
pw-dump > "$raw"
python3 -B -I scripts/mask_pw_dump.py "$raw" \
  --note "WH-1000XM4, firmware <version>, <distribution and version>, 2026-12-<day>, top codec" \
  > crates/dc-desktop/tests/fixtures/pw_dump_codec_top_observed.json
rm -f "$raw"
```

`mask_pw_dump.py` keeps only Bluetooth devices, their nodes and the PipeWire version, and within
them only the keys the reader needs. Every address becomes `02:00:00:00:00:NN`; names, aliases,
descriptions, serials, object paths, and user and host names are dropped. Before printing, it
searches its output for anything shaped like an address and for every name in the raw capture; if
it finds one it prints nothing and exits with code 2 (then send nothing, and say so). Tests:
`python3 -B -I scripts/test_mask_pw_dump.py` (made-up data only).

Before committing, read the masked file once: it should hold only `bluez_*` names with
`02:00:00:00:00:01`, profile names, codec names and numbers.

## When the captures come back

- The parser tests switch their fixtures to the observed files and say which expectation each
  capture settles; anything the captures contradict is fixed test first.
- `docs/m3-hardware-checklist.md` L-codec rows are checked on the same machine.
