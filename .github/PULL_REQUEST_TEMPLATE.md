## What this changes

<!-- One topic per PR. Link the related issue, for example "Fixes #123". -->

## Behaviour source

- [ ] Ported logic names its upstream source file(s) and commit in the file header, and `docs/upstream-sync.md` is updated.
- [ ] Or: the behaviour is checked against a captured device fixture (brand, model, firmware, OS, date).
- [ ] Or: it follows a published specification (URL and the date read).

## Safety

- [ ] Any new device-changing action has an `ActionRisk`, and sensitive ones go through the confirmation gate.
- [ ] Writes are shown as applied only after the device confirms them.
- [ ] Nothing new is done on the UI thread; new event channels are bounded and cancellable.
- [ ] No Bluetooth address, device name, raw frame or health data can reach a log by default.

## Design

- [ ] Not a UI change.
- [ ] Or: the screen matches its approved mock state point to point; screenshot of screen and mock side by side attached.

## Tests

- [ ] The change starts with a failing test, and I saw it fail on an assertion before the fix.
- [ ] Every new expected value has a `// provenance:` comment.
- [ ] No existing test was deleted, ignored or loosened.
- [ ] Hardware: tested on <!-- brand, model, firmware, OS --> / not tested on hardware.

## Gates

<!-- Paste the summary lines. -->

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo nextest run --workspace`
- [ ] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
- [ ] `cargo deny check`

## Licensing

- [ ] I agree to license this contribution under AGPL-3.0-or-later (see `LICENSING.md`), and I sign off my commits (Developer Certificate of Origin).
