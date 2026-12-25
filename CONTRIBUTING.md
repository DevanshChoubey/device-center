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
- The easiest way to report: on the device's page in the app, the row that says how many owners confirmed it (or
  `dcx report <device>`). It writes the text and opens the form on GitHub; you read it and send it yourself.
- Never attach real health or activity data. Use a synthetic series.
- Captured frames make the best fixtures. Before you share a capture, replace the Bluetooth
  address with one from `02:00:00:xx:xx:xx` and the device name with a made-up one.

### Adding a confirmation from an issue

The device page says "Confirmed by 3 owners" from one file, [docs/confirmed.json](docs/confirmed.json). A maintainer
changes it by hand, from a device report, in the same change as [docs/devices.md](docs/devices.md):

1. Read the report. It counts when a person used a real device and says what works. A recording, a test or a guess
   never counts, and neither does a report where nothing works: that one belongs in `docs/devices.md` alone.
2. Look whether the same person is counted for this model already (an older issue, or a line in `docs/devices.md`).
   Nobody counts twice; add only the system if it is a new one.
3. In the model's entry add 1 to `count` and the issue's address to `issues`, and its system to `systems`, in the order
   Linux, Windows, macOS. A new model gets a new entry:

   ```json
   {
     "model": "Sony WF-1000XM5",
     "count": 1,
     "systems": ["Windows"],
     "issues": ["https://github.com/DevanshChoubey/device-center/issues/1"],
     "without_issue": 0
   }
   ```

   `model` is brand and model exactly as the report has them. A mouse or keyboard also has its `id`
   (`"1532:00AB"`) and, when it was tried one way only, its `connection` (`"receiver"` or `"cable"`).
   `without_issue` counts people whose report is recorded in `docs/devices.md` and not in an issue.
4. When only a part was tried, say which in `only`, as words that fit before "only": `"its lights"`. The page then says
   "Partly confirmed". Take it out once somebody confirmed the rest.
5. In the table of `docs/devices.md`, a model without `only` has a ✅ under each of its systems, and no other model has
   one. Tests check this, the form of the file and that every person is accounted for:
   `cargo nextest run -p dc-api works`.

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
