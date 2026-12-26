# Building, and how it is built

Requires Rust 1.100 (pinned in `rust-toolchain.toml`; `rustup` installs it on first build). On
Linux the Bluetooth backend uses BlueZ over D-Bus, so BlueZ must be running.

```bash
git clone https://github.com/DevanshChoubey/device-center
cd device-center
cargo build --workspace
cargo test --workspace        # or: cargo nextest run --workspace
```

On Windows the C runtime is linked into the programs, so they need no Visual C++ Redistributable (`.cargo/config.toml`).
A `RUSTFLAGS` variable turns that off. `python scripts/check-windows-imports.py target/release/dcx.exe` tells.

Before a pull request, read [CONTRIBUTING.md](../CONTRIBUTING.md). A build without the update check:
[updates.md](updates.md#building-without-the-update-check).

## The parts

| Crate | Role |
| :--- | :--- |
| `dc-core` | Domain types: devices, values with freshness, typed errors |
| `dc-protocol` | Pure protocol code: bytes in, messages out, no I/O |
| `dc-transport` | The one seam to the OS Bluetooth stack, plus recorded-fixture replay |
| `dc-api` | The interface front ends use: sessions, supervision, events |
| `dc-mouse-helper` | Linux: the small program with all rights that asks the mice (ATK, VXE, VGN, MCHOSE) whose settings come, or may come, with their keys ([why](input-id-audit.md)) |
| `dc-cli` | The `dcx` command line |
| `dc-app` | The desktop app (egui) |

Front ends import only `dc-api` and `dc-core`. Tests run on recorded byte streams, so most of
the code is tested without a device. The full rules are in [engineering-rules.md](engineering-rules.md).

For audio devices, Device Center ports [BudsLink](https://github.com/maniacx/BudsLink) by maniacx, a Linux (GTK) app that already speaks
the protocols of many brands. Device Center ports those device protocols to Rust and adds a cross-platform app on top. Other device classes
come from other sources ([NOTICE](../NOTICE), [LICENSING.md](../LICENSING.md)).

## Running the desktop app from the source

`dc-app` is the egui desktop app.

```bash
cargo run -p dc-app
```

On Linux it talks to the headphones over BlueZ, so BlueZ must be running. If another app holds
the headphones' control channel, stop it first (for example `systemctl --user stop sonyd`) and
start it again afterwards (`systemctl --user start sonyd`). Closing the window is meant to release the
channel, so a phone can connect again (not yet checked on hardware).

To try it without a device, replay recorded sessions (dev builds only; a release is built with
`--no-default-features` and has no `--replay`):

```bash
cargo run -p dc-app -- --replay <FIXTURE>...
```

## Logs

`--log <error|warn|info|debug>` writes diagnostics to stderr (off by default), as `dcx --log`
does: Device Center's own messages and the renderer's, so a window that stops drawing says why
(for example `device-center --log debug 2> ~/dc-render.log`). Bluetooth addresses and device
names are never logged.

Every launch also writes the render-health lines to `render.log`, with or without `--log`: in
`$XDG_STATE_HOME/device-center` (or `~/.local/state/device-center`) on Linux,
`~/Library/Logs/device-center` on macOS and `%LOCALAPPDATA%\device-center` on Windows. The file
keeps only those lines and the renderer's warnings, and is capped at 1 MiB (the older half is
kept as `render.log.1`); it is for finding out why a window froze after the fact.
