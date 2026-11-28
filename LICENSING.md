# Licensing

- Every crate and binary in this repo: GPL-3.0-or-later (`LICENSE`).
- Why: device-center ports the device protocols of BudsLink (https://github.com/maniacx/BudsLink),
  which is GPL-3.0-or-later. The port is a derivative work, so it keeps that licence. BudsLink's
  copyright notice is in `NOTICE`, and each file with ported logic names its upstream source
  (rule G1).
- Third-party dependencies must use permissive, GPL-3.0-compatible licences, checked by
  `cargo-deny` (`deny.toml`).
- Contributions are accepted under the Developer Certificate of Origin (sign-off), under the
  same licence.
- Brand and product names are trademarks of their owners and appear only as compatibility
  labels.
