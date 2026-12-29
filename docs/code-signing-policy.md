# Code signing policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

## Status

Windows releases are signed through SignPath Foundation's free code signing for open-source
projects once SignPath Foundation accepts device-center. Until then they are **not signed**, and
Windows SmartScreen warns before the first run (see [Install](../README.md#install)). From then
on, every Windows release is signed: `device-center.exe`, `dcx.exe` and the setup `.exe`. To
check a file, open its Properties: a signed one has a Digital Signatures tab naming SignPath
Foundation.

The macOS app is signed ad hoc only and not notarized. The Linux packages are not signed; check
them with `SHA256SUMS`.

## What is signed, and how

- Only programs built from this repository's source are signed, by the release workflow
  (`.github/workflows/release.yml`) on GitHub's own runners, from a pushed `v*` tag.
- The workflow sends the unsigned files to SignPath, which checks that they come from that build
  and carry the product name `device-center` and the release's version
  (`packaging/windows/signpath/`).
- Nothing is signed until an approver approves the request in SignPath, for each release.

## Team roles

- Committers and reviewers: [DevanshChoubey](https://github.com/DevanshChoubey)
- Approvers: [DevanshChoubey](https://github.com/DevanshChoubey)

Every account with these roles uses multi-factor authentication on GitHub and on SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it.

What you type is never read. Some keyboards with magnetic keys (Wooting, MCHOSE) tell every program that has them open how
deep each key is, while the maker's program asks for that. device-center never asks for it, and opens such a keyboard only while
you look at its keys or change them. If such an answer comes, it stops at once, does not look at it, keeps and logs nothing
of it, and asks you to close the other program. The ROG Omni receiver of ASUS can carry a keyboard beside the mouse, on the
interface with the settings of the mouse. On Linux only the helper program opens it. On Windows and macOS the app does, and every
report but those with the numbers 1 and 3 is overwritten and dropped, by its number alone, before anything looks at it; nothing of
it is kept or logged.

For some game controllers on Windows the battery comes in the same report as the buttons. Only the battery is kept; the rest is
dropped at once and never stored, logged or shown.

device-center talks to the Bluetooth devices you paired and to the operating system on this
computer. It has no account, no cloud service and no telemetry. Its only use of the network is the
update check: after it starts and then once a day, the app asks GitHub
(`api.github.com`) for the newest release of device-center, and downloads that release's files when
it can install them. The requests carry the name `device-center` and nothing about you, your
computer or your devices; GitHub sees your IP address, as with any download
([GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)).
The check is on by default. Turn it off in Settings, "Check for updates automatically"; then nothing
is asked unless you choose "Check now", "Update" or run `dcx update check`. Flatpak, Snap and
distribution packages never ask. Details: [updates.md](updates.md).
