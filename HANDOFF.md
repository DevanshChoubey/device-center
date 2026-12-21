# Handoff: Jabra (gap number G146)

Delete this file before the branch is merged. Work in progress; **nothing here was compiled, linted or
tested**. The only type-check started (`dc-protocol`) was stopped before it gave a result.

## Task and rules

Add Jabra (Elite earbuds and headphones; Evolve headsets only where evidence covers their Bluetooth link, not the
USB dongle protocol) end to end, following the newest brand modules (`edifier`, `sennheiser`, `airpods`).
The rules given with the task, besides `CLAUDE.md` and `docs/engineering-rules.md`:

- Owner approved the brand on 2026-12-21 for facts only (`docs/upstream-sync.md`, last section): no code ported.
- Readings first. A write needs two independent sources, at least one a capture or read-back on real hardware, for
  that model or a protocol generation the sources show it shares. Everything else is read-only with a true reason.
- Models without a proven layout are recognised by name only. Never probe a device that is only possibly this brand.
- Other brands (JBL, Huawei/Honor, vivo/iQOO) are added at the same time: in shared files add one line or arm,
  at the end of lists. Do not reformat or move others' code.
- Every expected value has a `// provenance:` comment. Existing tests are never loosened.
- Do not edit `CHANGELOG.md`, `docs/devices.md`, `README.md`: put those lines in the final report.
- App page only if `git rev-parse -q --verify refs/tags/ui-kit-ready` succeeds (it did not on 2026-12-21, start of
  work). If it does: merge the tag, build a kit page from an approved mock, G146 row in `docs/m2-mock-gaps.md`. If
  not: stop after the rest and say that the page is missing.
- Final report: under 500 words plus models with evidence level, each sent id with its two sources, guard/test
  lists changed, uncertainties, changelog and devices.md lines, commits, checks run.
- Commits: `git commit -s` with the usual trailers. No push, PR or merge was allowed to this worker.

## Sources read (all 2026-12-21)

| Repository | Commit | Licence | Hardware |
| :--- | :--- | :--- | :--- |
| https://github.com/Kindleshard/unofficial-jabra-elite-8-active | `cb19218d1bf535a738b22f8545177d3b2dba8793` | GPL-3.0-or-later | Real Elite 8 Active, fw 4.6.0: captures of the vendor app, own writes with read-back. Its app refuses every product id but 11847 |
| https://github.com/pLum0/JabraLibre | `0abedd6146280c8ca0376a1b955dc0616bee9066` | GPL-3.0-or-later | Real Elite 10, fw 4.6.0 (HCI capture, mode writes); capture of an Elite Active 75t, fw 2.0.0, by a user |
| https://github.com/undone37/EarCtl | `8ea6751eb57452c72e3e3ae31148bb0c29974012` | MIT | Real Elite 10 on Linux (bluer, serial port UUID 1101): battery, mode and equalizer writes |
| https://github.com/Omega-Destroyer/PairFree | `0ebba7871fb916dfbd3cf61c94c54fe7cfde4951` | GPL-3.0-or-later | None of its own (vendor app research). Two user reports of reads: Elite Active 75t fw 2.0.0, Elite 7 Active fw 2.2.0 |
| https://github.com/nvaert1986/plasma-jabra-headphone-support | `467309a93a55d317ec47de94ec2d1090dc22472b` | MIT | Evolve2 85 over **USB** only |
| https://github.com/RodiAda/kde-headphones | `b13e2a44be924f94c0a09c792bf3e5f9e56bba75` | MIT | Evolve2 55/65/85 and Evolve 65 over Bluetooth, marked untested there: no hardware evidence |
| https://github.com/mormegil6/jabra-elite10-re | `49fea67f80a6dbf0154cf028f441395ab2805975` | MIT | Elite 10 Gen 2, fw 2.6.0: GATT head tracking only, no control protocol seen |
| https://github.com/Watchdog0x/jabridge | `599d1c7ebc555ca8fda9da7debb9abd6e6bbd6f2` | Apache-2.0 | USB and dongle only |

Gadgetbridge (mirror a0948ee, 2024-12-22, two years old) has no Jabra support. The JabraLibre and PairFree issue
pages could not be read (GitHub API answered 403), so the 75t changelog claim "works with" has no write evidence.

Independence: Kindleshard, JabraLibre and EarCtl each saw their own real earbuds. PairFree read the vendor app's
code and settings files. Kindleshard also decompiled the app, but its cited rows are captures or read-backs.

## Protocol facts

`K` = Kindleshard `jabra-protocol-notes.md`, `KT` = its `android/.../gnp/GnpTest.kt`, `J` = JabraLibre `README.md`,
`JK` = its `JabraRfcomm.kt`, `E` = EarCtl `src/jabra.rs`, `P` = PairFree `docs/jabra/PROTOCOL.md`.

- Frame `dst src seq kind<<6|length cmd payload`, no checksum, whole length 5..63. To the earbuds `04 09`, back
  `09 04`. Kinds: 0 event, 1 read, 2 write, 3 reply. Replies repeat seq; events have seq 0 (J 72-88, P framing).
- Ack: reply `FF` + first 5 bytes of the request (K 113). Refusal: `FE` + code; `FA` illegal, `FD` denied (K 115).
- Product id read `02/11`, two bytes, low first: `47 2e` = 11847 (K 124, P 193). Firmware `02/03`: length + ASCII
  (K 123, P 193, J 127).
- Battery `12/02` (K 209-229, J 109-124, E 275-286, P 201): flags, level, 2 raw bytes, count, then id/flags/level.
  `15` = case. Level 0 = not reported.
- **The first battery level belongs to the earbud that holds the phone link, not to a side** (K 227). The sources
  disagree on which of ids `04`/`05` is left; do not use the id for a side.
- Link event `0D/4C 07 OO PP` (K 231-244): OO 1 = earbuds together, 0 = one is away and its level is an old one;
  PP 1 = right holds the link, 0 = left. Sent after every subscription write, within about 50 ms.
- Subscription write `0D/4C 00 00 02 96` (K 251, JK 263).
- Mode event `0D/4C 09 01 xx` can still carry the OLD mode; JabraLibre re-reads after 600 ms (J 105-107). Setting
  changed event `0D/4C 04 <setting>` (K 253).
- Noise mode `13/BE 01`: 1 off, 2 HearThrough, 4 ANC (K 132-133, JK 271 and 278, P 67). The reply does **not** repeat the
  selector, so match by seq (P 74-79).
- HearThrough level `13/BE 02`: 0 = most, 4 = least (K 149-155, P 68). Read-back tested on the Elite 8 Active only.
- Equalizer read `13/7D 00`, write `13/7D 05 00 00 00` + 5 x (centre, gain, width) (K 164-197, P 90-108, E 56).
  `13/7E 01` turns it on and must go first; it cannot be read on the Elite 8 Active (K 171). EarCtl wrote `7D` on an
  Elite 10 without `7E`. Preset gains agree between K 188-197 (captured) and P 99-108 (percent of band maximum).
- Channel: serial port UUID 1101. The Elite 8 Active lists two serial port records, 21 (another protocol) and 29
  (this one). If the system opens 21, the product id goes unanswered and nothing else is sent.

## Evidence by model

| Model | Product id | Level |
| :--- | :--- | :--- |
| Elite 8 Active | 11847, answered by a real one | Read; mode, HearThrough level and equalizer writes proven with read-back |
| Elite 10 | 11846, from the vendor app only | Read; mode and equalizer writes proven; level not proven; `7E` by shared generation; link event not seen on this model |
| Elite Active 75t | 9420, in a user report | Reads only; subscription not proven, so no side for the earbud level |
| Elite 7 Active | 9447, in a user report | Reads only; same limit |
| 22 others in `models.rs` | not asked | Name only: no Bluetooth frames of a real one |
| Elite 2, 3, 3 Active, 4, 4 Active, 5, Connect 5t | not asked | Name only: they speak GAIA (P 135-161) |

Evolve and Evolve2 are name only. Their only hardware evidence is over USB.

## What is in this commit

- `crates/dc-protocol/src/jabra/`: `frame`, `guard` (`SENT` with two sources each, `NEVER_SENT`), `messages` (and
  `messages/tests.rs`), `models`, `scrub`; `pub mod jabra` in `lib.rs`. Written, never compiled.
- `fuzz/fuzz_targets/jabra_stream.rs` and its `[[bin]]`. `Brand::Jabra` at the end of `dc-core` `Brand`; every
  match over `Brand` therefore still lacks its arm, and the workspace does not compile.

## Decisions for the rest

- Settings: noise mode, HearThrough level (Elite 8 Active only), equalizer presets. Other proven toggles of the Elite 8
  Active (K 262-277, 340-353: in-ear detection, wind, auto-pause and so on) were left for later.
- `Kind::Jabra(&'static JabraModel)`: `models::match_readable` (exact name and serial port) goes after Edifier and
  before `match_device` in `Kind::of`. Name-only models are claimed only after Fast Pair said no, so they keep Fast
  Pair battery. They have no session (like Soundcore's `nothing_sent`), `SettingsSupport::NotSupported`, and the link
  comes from the listing.
- `dc-api/src/jabra.rs`: `JabraReadings { noise_mode, hear_through_level, equalizer }`, `JabraSetting`, a
  `JabraFeature` without value, and one public `change_refused(model, feature) -> Option<&'static str>` that both the
  session and a front end use. Support: writes = `CliOnly`, reads = `ReadingsOnly`.
- Session, on the pattern of `session/sennheiser.rs`: ask the product id first; any other id, a refusal or a bad
  length ends all sending ("another product"). Then subscribe (models with settings only), battery, firmware, mode,
  level, equalizer. One request in flight, seq 1..255, drop replies whose seq is not the one in flight.
- Battery: hold the raw levels and the link event; no side until both came (`NotReported`); other earbud hidden while
  not together. When the link event changes, drop the held levels and ask again. A battery event that arrives just
  before its link event can show the sides swapped for a moment: note it in the audit, or close it.
- On the 75t and 7 Active the left and right readings are `Unsupported` with a reason; the case works.
- Charging is `None`: the flag was never seen set on real earbuds.
- On a mode or setting event, re-read after 600 ms; postpone while a write is waiting.
- A write is confirmed only by reading back, asked again each second within 5 s. The equalizer write is two steps
  (`EqualizerOn`, then `SetEqualizer`), and is refused while the curve was not read on this link. No silence check (H6).

## Traps

- `cargo fmt -p dc-protocol` also changed `galaxy/scrub.rs`; that was reverted. Check `git status` after formatting.
- `frame::tests` helpers are used by the tests of `messages` and `scrub`; visibility was never compiled.
- The fixture `# model:` header must equal the model name; `testing.rs` `uuids_alone` needs a Jabra entry (serial port).
- The recorder cannot tell Jabra by service (shared serial port): it needs a set of addresses, as Cambridge has.
- PairFree's reports file answers under their first byte, not the selector asked for: do not read them as selectors.

## Next steps

1. Type-check `dc-protocol`, fix, then format only the new files.
2. dc-api: write `jabra.rs`, `session/jabra.rs`, `session/jabra/write.rs`; add arms in `lib.rs`, `snapshot.rs` (field,
   `stale_all`, `None`, `Setting::Jabra`), `refused.rs`, `json.rs`, `frames.rs`, `testing.rs`, `manager.rs`
   (`protocol_header`, `session_of`), `manager/kind.rs`, `manager/supervisor.rs`, `pairing.rs`, `scan.rs`,
   `session/mod.rs`, and the foreign-setting matches of every other session.
3. Scan hint: `NameMatch::Jabra` in `dc-protocol/src/hint.rs`; label in `dc-protocol/src/oppo/models.rs`.
4. dc-cli: `args_jabra.rs`, `render_jabra.rs`, arms in `args.rs`, `main.rs`, `select.rs`, `render.rs`, `pair.rs`.
5. dc-app: arms in `view/add.rs`, `view/connection/devices.rs`, `view/device.rs`, `view/galaxy/page.rs`.
6. Tests: session (a device that only acknowledges, resends old messages, answers late, sends unasked updates; wrong
   product id), manager, JSON, frames, CLI, with a fixture built from the captured frames.
7. Docs: `docs/jabra-id-audit.md` (cited by the code already), `brands.md`, `interface-requests.md`, `json.md`, and
   `jabra/guard.rs` in the H1 list of `engineering-rules.md`.
8. Check the `ui-kit-ready` tag again, then the page or the note that it is missing.
