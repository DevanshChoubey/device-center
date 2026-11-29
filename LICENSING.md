# Licensing

- Every crate and binary in this repo: GPL-3.0-or-later (`LICENSE`).
- Why: device-center ports the device protocols of BudsLink (https://github.com/maniacx/BudsLink),
  which is GPL-3.0-or-later. The port is a derivative work, so it keeps that licence. BudsLink's
  copyright notice is in `NOTICE`, and each file with ported logic names its upstream source
  (rule G1).
- Third-party dependencies must use permissive, GPL-3.0-compatible licences, checked by
  `cargo-deny` (`deny.toml`).
- C/C++ code vendored inside `-sys` crates is not seen by `cargo-deny` (it reads only the crate's
  own licence field), so it is checked by hand when the dependency is added and recorded in
  `NOTICE`. libdbus, vendored by `libdbus-sys` for the Linux backend, is AFL-2.1 or
  GPL-2.0-or-later; AFL-2.1 is not GPL-compatible, so we elect GPL-2.0-or-later for it.
- Contributions are accepted under the Developer Certificate of Origin (sign-off), under the
  same licence.
- Brand and product names are trademarks of their owners and appear only as compatibility
  labels.
