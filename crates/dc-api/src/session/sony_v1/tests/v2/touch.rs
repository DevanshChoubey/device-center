//! Sony v2 touch sensor functions and the noise control cycle: read only when the model has them
//! and the device lists them, written and confirmed by read-back.
//!
//! The streams below are the two init fixtures with one change to the T1 support list and, where
//! the list names the setting, one more GET after the paired hosts (our read order; upstream
//! reads them inside `_getCurrentState`, :1442 and :1448). Frames are computed with a scratch
//! encoder that is not committed, from the upstream framing algorithm (sonySocketBase.js
//! `_encodeSonyMessage`, `_encodeAck`, c7d169b), using `refit.py`'s framer. Values and support
//! lists are synthetic inputs, not observed: the owner has no v2 hardware. Every list also names 25,
//! auto power off with wearing detection (see `streams.rs`).
//!
//! Our deviation (rule A1): upstream reads both settings on the model flags alone; we also need
//! the device's T1 list to name them (0xF3, 0x69), as mos9527 `Headphones.cpp` L484-488 does. Last of all the device is asked
//! which functions each side can have (`F0 03`, synthetic answers), as Sony's app does. A list that names only the limited form
//! (0xFE) is asked with 0E, and is read only when it answers that.

use super::*;
use crate::session::sony_v1::{Protocol, Session};
use crate::{NcCycle, TouchFunction, TouchFunctions};

// The reasons, exact copies.
const NO_TOUCH: &str = "the device lists no touch sensor function";
const LIMITED_TOUCH: &str =
    "the device lists only the limited touch sensor setting, which is not supported yet";
const NO_NC_CYCLE: &str = "the device lists no noise control cycle";
const V2_ONLY: &str = "touch controls are read and set on protocol v2 only";

// derived-upstream: wf_xm5_init_derived.txt with T1 `29 22 51 68 F3` (F3 =
// ASSIGNABLE_SETTING, sonyConfig.js :496), then our GET `F6 03` (`_getButtonModesLeftRight`
// :689-697) after the paired hosts, and the reply `F7 03 02 35 20` as
// `_parseButtonModesLeftRight` (:699-713) reads it: left 35 (noise control and Quick Access),
// right 20 (playback), `ButtonModes` :175-182.
const WF_TOUCH: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 f3 00 25 00 44 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
290 out 3e 0c 01 00 00 00 02 f6 03 08 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
320 in 3e 0c 01 00 00 00 05 f7 03 02 35 20 63 3c\n\
320 out 3e 01 00 00 00 00 00 01 3c\n\
320 out 3e 0c 00 00 00 00 02 f0 03 01 3c\n\
330 in 3e 01 01 00 00 00 00 02 3c\n\
340 in 3e 0c 00 00 00 00 29 f1 03 02 00 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 01 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 8e 3c\n\
340 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: WF_TOUCH, then `setButtonModesLeftRight` (:715-724, `F8 03 02 left right`)
// with left FF (nothing) and right 20, our read-back GET `F6 03` (rule A5) and its reply showing
// the change.
const WF_TOUCH_WRITE: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 f3 00 25 00 44 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
290 out 3e 0c 01 00 00 00 02 f6 03 08 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
320 in 3e 0c 01 00 00 00 05 f7 03 02 35 20 63 3c\n\
320 out 3e 01 00 00 00 00 00 01 3c\n\
320 out 3e 0c 00 00 00 00 02 f0 03 01 3c\n\
330 in 3e 01 01 00 00 00 00 02 3c\n\
340 in 3e 0c 00 00 00 00 29 f1 03 02 00 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 01 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 8e 3c\n\
340 out 3e 01 01 00 00 00 00 02 3c\n\
1000 out 3e 0c 01 00 00 00 05 f8 03 02 ff 20 2e 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 05 f7 03 02 ff 20 2d 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: as WF_TOUCH_WRITE, the reply still showing left 35: the device did not
// change.
const WF_TOUCH_WRITE_UNCHANGED: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 f3 00 25 00 44 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
290 out 3e 0c 01 00 00 00 02 f6 03 08 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
320 in 3e 0c 01 00 00 00 05 f7 03 02 35 20 63 3c\n\
320 out 3e 01 00 00 00 00 00 01 3c\n\
320 out 3e 0c 00 00 00 00 02 f0 03 01 3c\n\
330 in 3e 01 01 00 00 00 00 02 3c\n\
340 in 3e 0c 00 00 00 00 29 f1 03 02 00 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 01 00 35 03 35 01 00 00 02 20 01 00 00 20 ff 01 00 00 00 8e 3c\n\
340 out 3e 01 01 00 00 00 00 02 3c\n\
1000 out 3e 0c 01 00 00 00 05 f8 03 02 ff 20 2e 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 05 f7 03 02 35 20 63 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: wf_xm5_init_derived.txt with T1 `29 22 51 68 FE` (FE =
// ASSIGNABLE_SETTING_WITH_LIMITATION, sonyConfig.js :507), no touch GET, then a pushed
// `F9 03 02 20 20` (handleMessageType1 :1181-1187) at 1000, which must change nothing.
const WF_LIMITED: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 fe 00 25 00 4f 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
300 out 3e 0c 01 00 00 00 02 f0 0e 0d 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
1000 in 3e 0c 01 00 00 00 05 f9 03 02 20 20 50 3c\n\
1000 out 3e 01 00 00 00 00 00 01 3c\n";

// synthetic: WF_TOUCH with another answer to our question which functions each side can have (`F0 03`, `F1 03`, laid out as
// `AssignableSettingsKey` in mos9527 04fedec `ProtocolV2T1.hpp` L10943): the left side has the tracks (21) as well, the right one
// only playback and nothing. Then a change of the left side to the tracks and its read-back.
const WF_OWN_LIST: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 f3 00 25 00 44 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
290 out 3e 0c 01 00 00 00 02 f6 03 08 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
320 in 3e 0c 01 00 00 00 05 f7 03 02 35 20 63 3c\n\
320 out 3e 01 00 00 00 00 00 01 3c\n\
320 out 3e 0c 00 00 00 00 02 f0 03 01 3c\n\
330 in 3e 01 01 00 00 00 00 02 3c\n\
340 in 3e 0c 00 00 00 00 29 f1 03 02 00 00 35 04 35 01 00 00 02 20 01 00 00 20 21 01 00 00 21 ff 01 00 00 00 01 00 20 02 20 01 00 00 20 ff 01 00 00 00 84 3c\n\
340 out 3e 01 01 00 00 00 00 02 3c\n\
1000 out 3e 0c 01 00 00 00 05 f8 03 02 21 20 50 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n\
1030 in 3e 0c 01 00 00 00 05 f7 03 02 21 20 4f 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

// synthetic: WF_LIMITED without the push, and with an answer to `F0 0E`; then the functions are read with 0E.
const WF_LIMITED_ANSWERS: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 32 2e 30 2e 31 10 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0f 07 00 06 29 00 22 00 51 00 68 00 fe 00 25 00 4f 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 22 02 33 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
130 out 3e 0c 00 00 00 00 02 66 15 89 3c\n\
120 in 3e 0c 01 00 00 00 04 23 02 32 01 69 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
150 in 3e 01 01 00 00 00 00 02 3c\n\
160 in 3e 0c 00 00 00 00 08 67 15 01 01 00 03 00 00 95 3c\n\
160 out 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
200 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
220 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
240 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
260 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
270 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
280 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n\
290 in 3e 01 01 00 00 00 00 02 3c\n\
300 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
300 out 3e 01 01 00 00 00 00 02 3c\n\
300 out 3e 0c 01 00 00 00 02 f0 0e 0d 3c\n\
310 in 3e 01 00 00 00 00 00 01 3c\n\
320 in 3e 0c 01 00 00 00 1f f1 0e 02 00 00 00 02 00 01 00 00 02 20 01 00 00 20 01 00 00 02 00 01 00 00 02 20 01 00 00 20 ba 3c\n\
320 out 3e 01 00 00 00 00 00 01 3c\n\
320 out 3e 0c 00 00 00 00 02 f6 0e 12 3c\n\
330 in 3e 01 01 00 00 00 00 02 3c\n\
340 in 3e 0c 00 00 00 00 05 f7 0e 02 00 20 38 3c\n\
340 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: xm5_init_derived.txt with T1 `28 50 6B 69` (69 =
// AMBIENT_SOUND_CONTROL_MODE_SELECT, sonyConfig.js :445), then our GET `66 30`
// (`_getAmbientSoundButton` :726-733) after the paired hosts, and the reply `67 30 02` as
// `_parseAmbientSoundButton` (:735-760) reads it: 02 = NC_ASM (`AmbientButtonMode` :184-189).
const XM5_CYCLE: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0d 07 00 05 28 00 50 00 6b 00 69 00 25 00 96 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 07 67 17 01 01 01 01 0c a1 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
170 in 3e 01 00 00 00 00 00 01 3c\n\
170 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
180 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
180 out 3e 01 00 00 00 00 00 01 3c\n\
190 in 3e 01 01 00 00 00 00 02 3c\n\
190 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
200 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
200 out 3e 01 01 00 00 00 00 02 3c\n\
210 in 3e 01 00 00 00 00 00 01 3c\n\
210 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
220 in 3e 0c 01 00 00 00 04 27 05 10 00 4d 3c\n\
220 out 3e 01 00 00 00 00 00 01 3c\n\
230 in 3e 01 01 00 00 00 00 02 3c\n\
230 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
240 in 3e 0c 00 00 00 00 04 f7 0c 01 01 15 3c\n\
240 out 3e 01 01 00 00 00 00 02 3c\n\
250 in 3e 01 00 00 00 00 00 01 3c\n\
250 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
260 in 3e 0c 01 00 00 00 04 fb 0c 01 02 1b 3c\n\
260 out 3e 01 00 00 00 00 00 01 3c\n\
270 in 3e 01 01 00 00 00 00 02 3c\n\
270 out 3e 0c 01 00 00 00 02 66 30 a5 3c\n\
280 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
280 out 3e 01 01 00 00 00 00 02 3c\n\
290 in 3e 01 00 00 00 00 00 01 3c\n\
300 in 3e 0c 01 00 00 00 03 67 30 02 a9 3c\n\
300 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: XM5_CYCLE, then `setAmbientSoundButton` (:762-786, `68 30 mode`) with 03
// (NC_OFF), our read-back GET `66 30` and its reply `67 30 03`.
const XM5_CYCLE_WRITE: &str = "# provenance: derived-upstream\n\
0 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
10 in 3e 01 01 00 00 00 00 02 3c\n\
20 in 3e 0c 00 00 00 00 05 01 00 02 00 00 14 3c\n\
20 out 3e 01 01 00 00 00 00 02 3c\n\
20 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
30 in 3e 01 00 00 00 00 00 01 3c\n\
30 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
40 in 3e 0c 01 00 00 00 08 05 02 05 31 2e 32 2e 33 13 3c\n\
40 out 3e 01 00 00 00 00 00 01 3c\n\
50 in 3e 01 01 00 00 00 00 02 3c\n\
60 in 3e 0c 00 00 00 00 0d 07 00 05 28 00 50 00 6b 00 69 00 25 00 96 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 07 67 17 01 01 01 01 0c a1 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
170 in 3e 01 00 00 00 00 00 01 3c\n\
170 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
180 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
180 out 3e 01 00 00 00 00 00 01 3c\n\
190 in 3e 01 01 00 00 00 00 02 3c\n\
190 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
200 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
200 out 3e 01 01 00 00 00 00 02 3c\n\
210 in 3e 01 00 00 00 00 00 01 3c\n\
210 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
220 in 3e 0c 01 00 00 00 04 27 05 10 00 4d 3c\n\
220 out 3e 01 00 00 00 00 00 01 3c\n\
230 in 3e 01 01 00 00 00 00 02 3c\n\
230 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
240 in 3e 0c 00 00 00 00 04 f7 0c 01 01 15 3c\n\
240 out 3e 01 01 00 00 00 00 02 3c\n\
250 in 3e 01 00 00 00 00 00 01 3c\n\
250 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
260 in 3e 0c 01 00 00 00 04 fb 0c 01 02 1b 3c\n\
260 out 3e 01 00 00 00 00 00 01 3c\n\
270 in 3e 01 01 00 00 00 00 02 3c\n\
270 out 3e 0c 01 00 00 00 02 66 30 a5 3c\n\
280 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
280 out 3e 01 01 00 00 00 00 02 3c\n\
290 in 3e 01 00 00 00 00 00 01 3c\n\
300 in 3e 0c 01 00 00 00 03 67 30 02 a9 3c\n\
300 out 3e 01 00 00 00 00 00 01 3c\n\
1000 out 3e 0c 00 00 00 00 03 68 30 03 aa 3c\n\
1010 in 3e 01 01 00 00 00 00 02 3c\n\
1010 out 3e 0c 01 00 00 00 02 66 30 a5 3c\n\
1020 in 3e 01 00 00 00 00 00 01 3c\n\
1030 in 3e 0c 00 00 00 00 03 67 30 03 a9 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";

fn touch(left: TouchFunction, right: TouchFunction) -> TouchFunctions {
    TouchFunctions { left, right }
}

#[tokio::test(start_paused = true)]
async fn listed_touch_functions_are_read_after_the_paired_hosts() {
    let mut h = start_v2(WF_TOUCH, wf(), None).await;
    let s = h
        .until("touch functions", |s| {
            matches!(s.touch_functions, Reading::Value { .. })
        })
        .await;
    assert_eq!(
        s.touch_functions,
        value(
            touch(
                TouchFunction::NoiseControlQuickAccess,
                TouchFunction::Playback
            ),
            320
        )
    );
    // The WF-1000XM5 has no noise control cycle (cfg/WF-1000XM5.js has no
    // ambientSoundControlButtonMode).
    assert_eq!(
        s.nc_cycle,
        unsupported("The noise control cycle is not on WF-1000XM5")
    );
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_listed_cycle_is_read_after_the_paired_hosts() {
    let mut h = start_v2(XM5_CYCLE, xm5(), None).await;
    let s = h
        .until("cycle", |s| matches!(s.nc_cycle, Reading::Value { .. }))
        .await;
    assert_eq!(s.nc_cycle, value(NcCycle::NcAmbient, 300));
    // The WH-1000XM5 has no touch sensor functions (no buttonModesLeftRight).
    assert_eq!(
        s.touch_functions,
        unsupported("The touch sensor setting is not on WH-1000XM5")
    );
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn settings_the_list_leaves_out_are_never_asked() {
    // The init fixtures list neither 0xF3 nor 0x69: no extra frame, and each reading says so.
    let mut h = start_v2(WF_INIT, wf(), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.touch_functions, unsupported(NO_TOUCH));
    quiet_after(&h, 5_000).await;
    let mut h = start_v2(XM5_INIT, xm5(), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.nc_cycle, unsupported(NO_NC_CYCLE));
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_limited_form_that_does_not_say_its_functions_is_not_read_and_not_written() {
    let mut h = start_v2(WF_LIMITED, wf(), None).await;
    let s = hosts_done(&mut h).await;
    assert_eq!(s.touch_functions, unsupported(LIMITED_TOUCH));
    // The pushed `F9 03` at 1000 is not taken as a value.
    h.at(1_500).await;
    assert_eq!(h.state.borrow().touch_functions, unsupported(LIMITED_TOUCH));
    let outcome = h
        .set(Setting::TouchFunctions(touch(
            TouchFunction::Playback,
            TouchFunction::Playback,
        )))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: LIMITED_TOUCH
        })
    );
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_limited_form_that_says_its_functions_is_read() {
    let mut h = start_v2(WF_LIMITED_ANSWERS, wf(), None).await;
    let s = h
        .until("touch functions", |s| {
            matches!(s.touch_functions, Reading::Value { .. })
        })
        .await;
    assert_eq!(
        s.touch_functions,
        value(
            touch(TouchFunction::NoiseControl, TouchFunction::Playback),
            340
        )
    );
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn what_the_device_lists_for_a_side_can_be_chosen_there_alone() {
    let mut h = start_v2(WF_OWN_LIST, wf(), None).await;
    let s = h.until("choices", |s| s.touch_choices.is_some()).await;
    let own = s.touch_choices.unwrap();
    assert!(own.left.contains(&TouchFunction::Tracks));
    assert_eq!(own.right, [TouchFunction::Playback, TouchFunction::Nothing]);
    h.at(1000).await;
    let refused = touch(TouchFunction::Playback, TouchFunction::Tracks);
    let outcome = h.set(Setting::TouchFunctions(refused)).await;
    assert!(matches!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel { .. })
    ));
    let requested = touch(TouchFunction::Tracks, TouchFunction::Playback);
    let outcome = h.set(Setting::TouchFunctions(requested)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().touch_functions, value(requested, 1030));
    quiet_after(&h, 30_000).await;
}

#[test]
fn a_model_without_a_table_goes_by_the_devices_list() {
    // The WF-1000XM6 has no touch functions in BudsLink's table; a real one has them (mos9527 docs/device-support/WF-1000XM6.md).
    let (mut session, watch) = bare(model("WF-1000XM6"), Protocol::V2 { context: None });
    session.start();
    session.learn_support(&[0x21, 0xF3]);
    let set = Setting::TouchFunctions(touch(TouchFunction::Nothing, TouchFunction::Playback));
    assert!(session.prepare(set).is_err());
    let both = vec![TouchFunction::Nothing, TouchFunction::Playback];
    session.learn_touch_choices(crate::TouchChoices {
        left: both.clone(),
        right: both,
    });
    session.state.send_modify(|s| {
        s.touch_functions = value(touch(TouchFunction::Playback, TouchFunction::Playback), 1);
    });
    assert!(session.prepare(set).is_ok());
    // The next link starts without it.
    session.start();
    assert_eq!(watch.borrow().touch_choices, None);
}

#[tokio::test(start_paused = true)]
async fn a_touch_write_is_confirmed_by_its_read_back() {
    let mut h = start_v2(WF_TOUCH_WRITE, wf(), None).await;
    h.until("touch functions", |s| {
        matches!(s.touch_functions, Reading::Value { .. })
    })
    .await;
    h.at(1000).await;
    let requested = touch(TouchFunction::Nothing, TouchFunction::Playback);
    let outcome = h.set(Setting::TouchFunctions(requested)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().touch_functions, value(requested, 1030));
    quiet_after(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_touch_write_the_device_did_not_make_is_not_confirmed() {
    let mut h = start_v2(WF_TOUCH_WRITE_UNCHANGED, wf(), None).await;
    h.until("touch functions", |s| {
        matches!(s.touch_functions, Reading::Value { .. })
    })
    .await;
    h.at(1000).await;
    let outcome = h
        .set(Setting::TouchFunctions(touch(
            TouchFunction::Nothing,
            TouchFunction::Playback,
        )))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // The reading is the device's own reply, not the value asked for.
    assert_eq!(
        h.state.borrow().touch_functions,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: touch(TouchFunction::Nothing, TouchFunction::Playback),
                last_confirmed: touch(
                    TouchFunction::NoiseControlQuickAccess,
                    TouchFunction::Playback
                ),
            },
            freshness: snapshot_at(1030),
        }
    );
    quiet_after(&h, 30_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_function_the_model_does_not_list_is_refused() {
    let mut h = start_v2(WF_TOUCH, wf(), None).await;
    h.until("touch functions", |s| {
        matches!(s.touch_functions, Reading::Value { .. })
    })
    .await;
    // cfg/WF-1000XM5.js buttonModesLeftRight is ['ambqa', 'pb', 'na']: no volume.
    let outcome = h
        .set(Setting::TouchFunctions(touch(
            TouchFunction::Volume,
            TouchFunction::Playback,
        )))
        .await;
    assert!(matches!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel { .. })
    ));
    quiet_after(&h, 5_000).await;
}

#[tokio::test(start_paused = true)]
async fn a_cycle_write_is_confirmed_by_its_read_back() {
    let mut h = start_v2(XM5_CYCLE_WRITE, xm5(), None).await;
    h.until("cycle", |s| matches!(s.nc_cycle, Reading::Value { .. }))
        .await;
    h.at(1000).await;
    let outcome = h.set(Setting::NcCycle(NcCycle::NcOff)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.state.borrow().nc_cycle, value(NcCycle::NcOff, 1030));
    quiet_after(&h, 30_000).await;
}

/// A session over a closed link, for the seams under `run`.
fn bare(
    model: &'static ModelEntry,
    protocol: Protocol,
) -> (Session, watch::Receiver<DeviceSnapshot>) {
    let (_to_session, rx) = mpsc::channel(1);
    let (tx, _from_session) = mpsc::channel(1);
    let (state, watch) = watch::channel(DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(model.class),
    ));
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let clock = Clock::from_source(Arc::new(|| Timestamp::from_millis(0)));
    let mut session = Session::new(
        dc_transport::Link { rx, tx },
        model,
        clock,
        state,
        command_rx,
    );
    session.protocol = protocol;
    (session, watch)
}

#[test]
fn on_protocol_v1_neither_is_read() {
    // A model with both settings, driven over v1 (the dialect is chosen by the device's UUIDs):
    // upstream reads and writes them only in sonySocketV2.js.
    let (mut session, watch) = bare(model("LinkBuds S"), Protocol::V1);
    session.start();
    let s = watch.borrow();
    assert_eq!(s.touch_functions, unsupported(V2_ONLY));
    assert_eq!(s.nc_cycle, unsupported(V2_ONLY));
}

#[test]
fn before_the_list_both_wait_for_it() {
    let (mut session, watch) = bare(model("LinkBuds S"), Protocol::V2 { context: None });
    session.start();
    let s = watch.borrow();
    assert_eq!(s.touch_functions, Reading::Error(ReadError::NotReadYet));
    assert_eq!(s.nc_cycle, Reading::Error(ReadError::NotReadYet));
    drop(s);
    // A write before the list is known builds nothing.
    assert_eq!(
        session
            .prepare(Setting::NcCycle(NcCycle::NcOff))
            .unwrap_err(),
        ApiError::StateUnknown {
            feature: "noise control cycle"
        }
    );
}

#[test]
fn a_reconnect_forgets_what_the_last_list_ruled_out() {
    let (mut session, watch) = bare(model("LinkBuds S"), Protocol::V2 { context: None });
    session.start();
    session.learn_support(&[0x21, 0xFE]);
    assert_eq!(watch.borrow().touch_functions, unsupported(LIMITED_TOUCH));
    assert_eq!(watch.borrow().nc_cycle, unsupported(NO_NC_CYCLE));
    // The next link has not seen its list yet.
    session.protocol = Protocol::V2 { context: None };
    session.start();
    assert_eq!(
        watch.borrow().touch_functions,
        Reading::Error(ReadError::NotReadYet)
    );
    assert_eq!(
        watch.borrow().nc_cycle,
        Reading::Error(ReadError::NotReadYet)
    );
}

#[test]
fn a_touch_write_from_an_earlier_links_value_is_refused() {
    // The SET carries both earbuds; a stale value would write the other side back as it was.
    let (mut session, watch) = bare(model("LinkBuds S"), Protocol::V2 { context: None });
    session.learn_support(&[0x21, 0xF3]);
    session.state.send_modify(|s| {
        s.touch_functions = Reading::Value {
            value: WriteState::Confirmed(touch(TouchFunction::Volume, TouchFunction::Playback)),
            freshness: Freshness::Stale {
                since: Timestamp::from_millis(10),
            },
        };
    });
    assert_eq!(
        session
            .prepare(Setting::TouchFunctions(touch(
                TouchFunction::Nothing,
                TouchFunction::Playback
            )))
            .unwrap_err(),
        ApiError::StateUnknown {
            feature: "touch sensor functions"
        }
    );
    drop(watch);
}
