# Contributing to device-center

Thank you for helping. device-center talks to devices people wear, in their ears and on their wrists, so most of what this
page asks is about one promise: **never show stale, partial or guessed device state as current,
and never change a device in a way the user did not ask for or confirm.** Read this page and
[docs/engineering-rules.md](docs/engineering-rules.md) before you open a pull request.

device-center is independent and is not affiliated with BudsLink or with any headphone manufacturer.
Brand and product names are used only to say what works with what.

## The rules that matter most

- **A value with its freshness, `Unsupported { reason }`, or an error.** An unknown battery level
  is not 0%. No `_ =>` arms over the domain enums.
- **A setting is applied only when the device confirms it.** No optimistic UI.
- **Sensitive actions are confirmed** (ring/find, factory reset, unpair, firmware update),
  naming device, model, part and effect.
- **Expected values need provenance.** Each one in a test carries a `// provenance:` comment:
  `observed` (captured from a real device: model, firmware, OS, date), `derived-upstream`
  (upstream file and commit) or `derived-doc` (spec URL and date read). Never copy our own output
  into an expected value.
- **Tests first.** A fix or feature starts with a failing test.
- **Never delete, ignore or loosen a test** to get green.
- **Ported code says where it came from:** a header naming the upstream file(s) and commit.
- **Mock first, screen later.** UI work starts in `design/mock/index.html`; the screen is built
  only after the mock is approved and matches it point to point. Change the mock first, never
  the screen alone.
- Library crates: no `unwrap`, `expect`, `panic!` or `unsafe`; typed errors with `thiserror`;
  documented public items.

## Adding or verifying a device

- A model is **Verified** in [docs/devices.md](docs/devices.md) only after someone runs it on
  real hardware. Report the model, firmware version, OS and what you checked.
- Never attach real health or activity data. Use a synthetic series.
- Captured frames make the best fixtures. Before you share a capture, replace the Bluetooth
  address with one from `02:00:00:xx:xx:xx` and the device name with a made-up one.

## Before you open a pull request

Run the same gates CI runs, and paste the summary lines in the PR:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo nextest run --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny check
```

- One topic per PR.

## Never attach personal data

Do not attach real Bluetooth addresses, device names that contain people's names, serial
numbers or unredacted captures to issues or PRs.

## Licensing and sign-off

device-center is licensed AGPL-3.0-or-later (see `LICENSING.md`), because it ports BudsLink and
some of that code traces to AGPL-3.0 projects.
Contributions are accepted under the same licence. Sign off each commit (`git commit -s`) to
certify the [Developer Certificate of Origin](https://developercertificate.org/). CI's `dco` job
fails a pull request if any non-merge commit lacks a `Signed-off-by:` line.

```bash
git commit -s --amend                  # the last commit
git rebase --signoff origin/main       # every commit on your branch
```
