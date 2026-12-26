# device-center (working name)

Open-source, local-first desktop app in Rust for personal Bluetooth devices on Linux, Windows and
macOS: headphones and earbuds first (battery, noise control, EQ, settings), then watches, bands,
rings and other gadgets. Audio protocols are ported from BudsLink (`maniacx/BudsLink`,
GPL-3.0-or-later); the app is ours. device-center is AGPL-3.0-or-later (`LICENSING.md`).

Mock: `design/mock/index.html` (notes: `design/mock/NOTES.md`). **Mock first, screen later:** no
screen is built before its mock is approved, and every screen matches the mock point to point.

## Rules (full text: `docs/engineering-rules.md`; read it before writing code)

- **Never show stale, partial or guessed device state as current.** Value with freshness,
  `Unsupported { reason }`, or a typed error. Unknown battery is not 0%. A disconnected device
  never shows its last values as live. No `_ =>` arms over domain enums.
- **A write is applied only when the device confirms it.** No optimistic UI, no silent retries.
- **Sensitive actions are confirmed** (ring/find, factory reset, unpair, firmware, deleting
  on-device data, safety features), naming device, model, part and effect, in the app and CLI alike.
- **Expected values need provenance:** `observed` (captured from a real device: model, firmware,
  OS, date), `derived-upstream` (BudsLink file + commit) or `derived-doc` (spec URL + date). Never
  copy our own output.
- **Wire safety:** every protocol has a production allowlist and denylist enforced at encode; every
  id we send needs a source besides BudsLink (official, a second one, or a capture). A change is offered on a
  model when one official source says that this model has the setting, with the command and its values: the maker's own app, data
  files, documents, published source or firmware, or a published reading of them that names the app and the place in it. Only
  where nothing official exists, two separate sources must agree (owner, 2026-12-25, for every kind of device). Evidence from a
  real device beats the official source; readings that disagree: closed. Each entry names its source in the code, and a
  test fails without it. Never-sent lists stay closed without a new yes from the owner. Where nobody is known to have tried
  a change on the model, the app and `dcx` say so. Full text: H2.
- **Try it and Send** (owner, 2026-12-26). A setting with one ordinary source, or with sources that disagree on its value, may be tried by the
  person on their own device: old value on disk first, read back, 30 seconds for a yes, else the old value goes back. A yes opens it on that
  device and firmware only. A setting that no read confirms may be sent, without ever showing it as the device's state. Never what is on a
  never-sent list, never where harm is known. Full text: H2.
- **Never delete, ignore or loosen a test to get green.** Bug fixes start with a failing test.
- Library crates: no `unwrap`/`expect`/`panic!`/`todo!`, no `unsafe` (except the named platform
  FFI crates), `thiserror` errors, documented public items. Headless crates never depend on UI
  crates. Front ends import only `dc-api` and `dc-core`.
- `dc-protocol` is pure (bytes in, messages out, no I/O). `Transport` is the one seam to the
  OS Bluetooth stack; tests run on recorded byte streams.
- The UI thread never blocks; event channels are bounded and cancellable.
- No telemetry, no accounts, no cloud. The only use of the network is the update check
  (`dc-update`, `docs/updates.md`): it asks GitHub for the newest release, sends nothing about the
  user, the computer or devices, and can be turned off. Bluetooth addresses and device names never reach logs in full.
  Health and activity data stays on this machine, is never logged, and leaves only by export.
- Ported files carry a header naming the upstream file(s) and commit; syncs are recorded in
  `docs/upstream-sync.md`.
- Gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo nextest run --workspace`, `cargo deny check`.
