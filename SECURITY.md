# Security policy

## Supported versions

There are no releases yet. Security fixes go to the `main` branch; once releases start, they also
go to the latest release.

## What counts as a security issue

device-center opens Bluetooth connections to devices and reads data that the device, and anyone in
radio range pretending to be it, controls. We treat these as security issues:

- Bytes from a device, an OS Bluetooth event or a device name that make device-center run code, write
  files, hang, crash or use unbounded memory.
- A device change made without the confirmation the rules require, or a confirmation applied to
  a different device or bud than the one shown.
- Sound played into the user's ears (ring/find) without confirmation.
- Health or activity data reaching logs, crash reports or any network host, or being stored
  outside the user's data directory.
- Bluetooth addresses, device names or other personal data reaching logs, crash reports or any
  network host.
- A vulnerability in a release artifact or in the release process.

Protocol issues that also affect BudsLink should be reported to BudsLink too.

## Reporting a vulnerability

Please **do not open a public issue.** Use GitHub's private vulnerability reporting (repository
**Security** tab, then **Report a vulnerability**). Include the smallest input that triggers the
problem (with personal data removed), the steps, the version, the device model and the platform.

We aim to acknowledge reports within 7 days and to agree on a disclosure date with the reporter.
