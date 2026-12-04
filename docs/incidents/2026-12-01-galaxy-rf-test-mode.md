# 2026-12-01: Galaxy Buds put into RF test mode by the "equalizer" write

Status: fixed in v0.1.4 (#119). Guards for every brand: the "Wire safety" rules (H in
`docs/engineering-rules.md`).

## What happened

In v0.1.3, choosing an equalizer preset on a real Galaxy Buds Pro sent message id `0x56`. The
buds renamed themselves "Buds_Pro_RF_Test", dropped the link and stopped accepting normal
connections. A phone factory reset alone did not fix them.

## Cause

`0x56` is Samsung's RF test-mode command (GalaxyBudsClient `MsgIds.RFTESTMODE = 86`;
`HiddenCmds` `TWU_AT_CMD_ID_RF_TEST`). The real equalizer id is `0x86` (`EQUALIZER = 134`).
BudsLink's `GalaxyBudsMsgIds.EQUALIZER: 0x56` (`galaxyBudsConfig.js:107`) is wrong, and we ported
it as it was. The upstream bug is recorded in `docs/upstream-sync.md`.

## Why the tests missed it

Our tests only checked that our bytes agreed with BudsLink. They proved we had copied the
upstream id faithfully, not that the id was right. Both the code and the expected value came
from one source, so a wrong upstream value passed (a breach of the spirit of rule G: expected
values need provenance independent of the code).

## Fix

- v0.1.4 (#119): `Request::SetEq` returns `MessageError::Disabled` and encodes no frame; the
  `EQUALIZER` constant is gone. Reading the preset from the extended status stays.
- Wire safety (this change): a production allowlist and denylist at the encode path for Galaxy
  and Sony; a second source besides BudsLink stored as data beside every id we send, with a test
  that fails if one is missing or disagrees; the rules in H.

## Recovery runbook

Verified on 2026-12-01 on real Galaxy Buds Pro that were in RF test mode. A bud in RF test mode
refuses every L2CAP channel until it is in pairing mode.

1. Remove the "RF_Test" pairing from the computer.
2. Pair the computer with the bud advertising "Buds_Pro_RF_Test". Its SPP channel opens again
   once the buds are in pairing mode.
3. Send RESET (`0x50`) once: frame `fd 03 00 50 f5 5a dd`. The connected (left) bud beeps and
   resets.
4. Put both buds in the case and close it for 10 seconds, then open it. The reset bud pairs
   with the other bud again by itself.
5. Remove the stale bond (it fails with "key missing") and pair fresh. The status now shows both
   buds and `coupled=1`.

RESET is a sensitive action (factory-reset class). Send it only on the user's own buds, by hand,
after confirming the device and effect; the app never sends it.
