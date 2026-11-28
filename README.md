# device-center (working name)

One open-source desktop app for your personal Bluetooth devices, on Linux, Windows and macOS:
headphones and earbuds first (battery levels, noise control, equalizer, settings), then watches,
fitness bands, rings and other gadgets, without each vendor's phone app.

For audio devices, device-center ports [BudsLink](https://github.com/maniacx/BudsLink) by maniacx, a Linux
(GTK) app that already speaks the protocols of many brands. device-center ports those device protocols
to Rust and adds a cross-platform app on top. Other device classes will come from other sources.

**Status:** pre-alpha. Nothing works yet; see [docs/devices.md](docs/devices.md) for what has
been ported and verified.

## Principles

- Shows only what the device actually reported, with how fresh it is. Unknown is shown as
  unknown, and a disconnected device never looks connected.
- A setting counts as changed only when the device confirms it.
- Local only: no account, no cloud, no telemetry.

The full rules are in [docs/engineering-rules.md](docs/engineering-rules.md).

## Building

Requires Rust 1.100 (pinned in `rust-toolchain.toml`).

```bash
cargo build --workspace
```

## Licence

GPL-3.0-or-later, because device-center ports BudsLink. See [LICENSING.md](LICENSING.md) and
[NOTICE](NOTICE).

device-center is not affiliated with BudsLink or with any headphone manufacturer. Brand and product
names are trademarks of their owners and are used only to say what works with what.
