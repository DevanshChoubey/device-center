# Licensing

- Every crate and binary in this repo: AGPL-3.0-or-later (`LICENSE`).
- Why: device-center ports the device protocols of BudsLink (https://github.com/maniacx/BudsLink),
  which is GPL-3.0-or-later; the port is a derivative work of BudsLink. Some of the Sony, Xiaomi and
  Nothing protocol code we ported from BudsLink has expressions that trace through BudsLink to
  projects under AGPL-3.0: Gadgetbridge (https://codeberg.org/Freeyourgadget/Gadgetbridge) for Sony
  and for Xiaomi and Redmi, and
  ear-web (https://github.com/radiance-project/ear-web) and earctl
  (https://github.com/DaanHessen/earctl) for Nothing. Every front end links that code, so the owner
  chose one licence for the whole work: AGPL-3.0-or-later. Section 13 of GPL-3.0 allows a GPL-3.0
  work to be combined with AGPL-3.0 code. BudsLink's copyright notice and these credits are in
  `NOTICE`, and each file with ported logic names its upstream source (rule G1).
- AirPods and Beats: BudsLink credits MagicPodsCore and librepods (both GPL-3.0) for its AirPods
  packets. Only numbers and layouts are read from them, as second sources (`docs/airpods-id-audit.md`).
- Edifier: BudsLink says its Edifier numbers come from Edifier's app. Only the numbers and layouts
  are taken, as facts, and the code is written fresh; HyperEars, marcwgls/earbuds-tray-windows
  (GPL-3.0) and mEDIFIER (MIT) are read as second sources for facts only
  (`docs/edifier-id-audit.md`).
- Sennheiser: BudsLink's Sennheiser ids trace to a file from Sennheiser's app in a repository with
  no licence. Only the numbers and values are taken, as facts, and the code is written fresh
  (owner's ruling 2026-12-05, `docs/sennheiser-id-audit.md`).
- Soundcore: the models that BudsLink does not have come from OpenSCQ30 and PairFree (both GPL-3.0). Only names,
  numbers, layouts and values are taken, as facts, and the code is written fresh. Recordings of real devices that they
  publish are kept as masked test data (`docs/soundcore-id-audit.md`).
- vivo and iQOO: the brand is not in BudsLink. Names, numbers, layouts and values are taken from public projects, one of
  them without a licence and one under CC-BY-SA-4.0, as facts, and the code is written fresh (`docs/vivo-id-audit.md`).
- Huawei and Honor: the brands are not in BudsLink. Names, numbers, layouts, values and single published frames are taken
  from public projects, one of them without a licence, as facts, and the code is written fresh (`docs/huawei-id-audit.md`).
- VIA keyboards: USB ids, the number of rows and columns and which places have a key come from the-via/keyboards
  (GPL-3.0), as facts (`crates/dc-protocol/src/input/via/boards.txt`, made by `scripts/via-boards.py`). Section 13 of GPL-3.0
  allows the combination in any case (coordinator's decision, 2026-12-23). The other
  projects in `docs/research/input/via.md` are read for facts only, and the code is written fresh.
- Releases up to and including 0.1.6 were labelled GPL-3.0-or-later.
- device-center serves nothing to remote users: it talks to local Bluetooth devices, and its only
  use of the network is a client's download from GitHub (the update check, `docs/updates.md`). So section 13 of the AGPL (the source offer to users who interact with
  the program over a network) has no practical effect. The section 6 source offer applies as
  before when binaries are conveyed (`SOURCE` in every archive and installer).
- Third-party dependencies must use permissive licences compatible with GPL-3.0 and AGPL-3.0,
  checked by `cargo-deny` (`deny.toml`).
- C/C++ code vendored inside `-sys` crates is not seen by `cargo-deny` (it reads only the crate's
  own licence field), so it is checked by hand when the dependency is added and recorded in
  `NOTICE`. libdbus, vendored by `libdbus-sys` for the Linux backend, is AFL-2.1 or
  GPL-2.0-or-later; AFL-2.1 is not GPL-compatible, so we elect GPL-2.0-or-later for it and use it
  under version 3 of the GPL, which section 13 of AGPL-3.0 lets us combine with this work.
- The Windows programs have Microsoft's C runtime linked in (`.cargo/config.toml`), which is not free
  software. We use it as a System Library of the compiler in the sense of section 1 of AGPL-3.0, so its
  source is not part of the corresponding source. `THIRD-PARTY-LICENSES.md` of the Windows packages names it.
- `ksni` (the Linux tray icon, in `dc-desktop`) is under the Unlicense, which is not on the
  `deny.toml` allow list; it is allowed for that one crate only. The Unlicense places the code in
  the public domain, or grants every right where that is not possible, so it is compatible with
  GPL-3.0 and AGPL-3.0.
- Contributions are accepted under the Developer Certificate of Origin (sign-off), under the
  same licence.
- Brand and product names are trademarks of their owners and appear only as compatibility
  labels.
