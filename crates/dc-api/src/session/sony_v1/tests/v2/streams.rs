//! The v2 streams the two fixture files cannot give: each differs from them in a support list
//! or in what is read, so our seq and the device's run differently and every line is its own.
//!
//! Every line is computed by hand from the upstream framing algorithm (sonySocketBase.js
//! `_encodeSonyMessage`, `_encodeAck`, c7d169b) with a scratch encoder that is not committed, and
//! interleaved as `xm5_init_derived.txt` is (ACK before handling, the next command released by the
//! device ACK). Values and support lists are synthetic inputs, not observed.

// derived-upstream: sonySocketV2.js:_getCurrentState (:1383-1395 batteries, :1401-1412 EQ
// inquiry, :1421-1434 ASM type), c7d169b, computed by hand from the algorithm. The WF-1000XM5
// stream with T1 `07 00 02 29 00 51 00`: dual THD and EBB only, so no case GET and no `66` GET.
pub(super) const WF_UNLISTED: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 07 07 00 02 29 00 51 00 96 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 30 00 4c 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 09 39 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 01 66 3c\n\
100 in 3e 0c 00 00 00 00 06 23 09 46 00 00 00 84 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 01 00 06 0a 0a 0a 0a 0a 0a b1 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
120 out 3e 0e 00 00 00 00 02 46 03 59 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
130 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
140 in 3e 0e 00 00 00 00 04 47 03 01 00 5d 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 in 3e 01 00 00 00 00 00 01 3c\n\
150 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
160 in 3e 0c 01 00 00 00 03 e7 01 00 f8 3c\n\
160 out 3e 01 00 00 00 00 00 01 3c\n\
170 in 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
180 in 3e 0c 00 00 00 00 03 f7 01 01 08 3c\n\
180 out 3e 01 01 00 00 00 00 02 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
200 in 3e 0c 01 00 00 00 04 27 05 11 00 4e 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
220 in 3e 0c 00 00 00 00 04 f7 0c 00 01 14 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
240 in 3e 0c 01 00 00 00 04 fb 0c 00 01 19 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
260 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: as WF_UNLISTED. The WH-1000XM5 stream with T1 `07 00 01 28 00`: single THD
// only. No `66` GET; with no EQ function listed the inquiry falls back to EBB (01, :1411-1412),
// so the EQ GET is `56 01` and the reply `57 01 10 06 ...`.
pub(super) const XM5_NO_ASM: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 05 07 00 01 28 00 41 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 56 01 66 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 01 10 06 0a 0c 0d 0a 09 0b c6 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
120 out 3e 0e 00 00 00 00 02 46 03 59 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
130 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
140 in 3e 0e 00 00 00 00 04 47 03 00 00 5c 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 in 3e 01 00 00 00 00 00 01 3c\n\
150 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
160 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
160 out 3e 01 00 00 00 00 00 01 3c\n\
170 in 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
180 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
180 out 3e 01 01 00 00 00 00 02 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
200 in 3e 0c 01 00 00 00 04 27 05 10 00 4d 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
220 in 3e 0c 00 00 00 00 04 f7 0c 01 01 15 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
240 in 3e 0c 01 00 00 00 04 fb 0c 01 02 1b 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
260 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: sonySocketV2.js:_requestDeviceInfoSupportFunctionsV2 (:1487-1491, T2 is
// asked whatever T1 held) and _getCurrentState (:1370-1371, an empty T1 list reads nothing),
// c7d169b, computed by hand from the algorithm. T1 is `07 00 00`.
pub(super) const EMPTY_LIST: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 03 07 00 00 16 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: sonySocketBase.js:waitForResponse(supportInfoV2, 5 s, 3 attempts) as
// sonySocketV2.js:_requestDeviceInfoSupportFunctionsV2 (:1487-1491) calls it, our seq toggling
// on every ask (1, 0, 1); c7d169b, computed by hand. The device ACKs each T2 GET, never answers.
pub(super) const T2_SILENT: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 09 07 00 03 28 00 50 00 6b 00 02 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
5060 out 3e 0e 00 00 00 00 02 06 00 16 3c\n\
5070 in 3e 01 01 00 00 00 00 02 3c\n\
10060 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
10070 in 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: the WH-1000XM5 stream without the EQ exchange (our deviation: the ten-band
// equalizer is not read; upstream _getCurrentState :1414-1415 reads it), c7d169b, computed by
// hand from the algorithm.
pub(super) const XM5_NO_EQ: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 09 07 00 03 28 00 50 00 6b 00 02 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 05 07 00 01 32 00 4e 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n\
80 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
90 in 3e 01 01 00 00 00 00 02 3c\n\
90 out 3e 0c 01 00 00 00 02 66 17 8c 3c\n\
100 in 3e 0c 00 00 00 00 04 23 08 50 00 8b 3c\n\
100 out 3e 01 01 00 00 00 00 02 3c\n\
110 in 3e 01 00 00 00 00 00 01 3c\n\
120 in 3e 0c 01 00 00 00 07 67 17 01 01 01 01 0c a2 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
120 out 3e 0e 00 00 00 00 02 46 03 59 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
130 out 3e 0c 01 00 00 00 02 e6 01 f6 3c\n\
140 in 3e 0e 00 00 00 00 04 47 03 00 00 5c 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
150 in 3e 01 00 00 00 00 00 01 3c\n\
150 out 3e 0c 00 00 00 00 02 f6 01 05 3c\n\
160 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
160 out 3e 01 00 00 00 00 00 01 3c\n\
170 in 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 26 05 3a 3c\n\
180 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
180 out 3e 01 01 00 00 00 00 02 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 f6 0c 10 3c\n\
200 in 3e 0c 01 00 00 00 04 27 05 10 00 4d 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 fa 0c 15 3c\n\
220 in 3e 0c 00 00 00 00 04 f7 0c 01 01 15 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0e 00 00 00 00 02 36 02 48 3c\n\
240 in 3e 0c 01 00 00 00 04 fb 0c 01 02 1b 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
260 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: sonySocketV2.js:_getCurrentState (:1421-1434) and _parseAmbientSoundControl
// (:343: the `19` type reply is nine bytes, `67 19 01 on amb voice level auto x`), c7d169b,
// computed by hand from the algorithm. The WH-1000XM5 stream with the ASM id `6b` of the T1 list
// replaced by `6d` (type `19`, adaptive ambient): the `66` GET and its reply carry `19`.
pub(super) const XM5_ASM_NA: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 09 07 00 03 28 00 50 00 6d 00 04 3c\n\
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
110 out 3e 0c 00 00 00 00 02 66 19 8d 3c\n\
120 in 3e 0c 01 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c5 3c\n\
120 out 3e 01 00 00 00 00 00 01 3c\n\
130 in 3e 01 01 00 00 00 00 02 3c\n\
140 in 3e 0c 00 00 00 00 09 67 19 01 01 01 01 0c 00 00 a5 3c\n\
140 out 3e 01 01 00 00 00 00 02 3c\n\
140 out 3e 0e 01 00 00 00 02 46 03 5a 3c\n\
150 in 3e 01 00 00 00 00 00 01 3c\n\
150 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
160 in 3e 0e 01 00 00 00 04 47 03 00 00 5d 3c\n\
160 out 3e 01 00 00 00 00 00 01 3c\n\
170 in 3e 01 01 00 00 00 00 02 3c\n\
170 out 3e 0c 01 00 00 00 02 f6 01 06 3c\n\
180 in 3e 0c 00 00 00 00 03 e7 01 01 f8 3c\n\
180 out 3e 01 01 00 00 00 00 02 3c\n\
190 in 3e 01 00 00 00 00 00 01 3c\n\
190 out 3e 0c 00 00 00 00 02 26 05 39 3c\n\
200 in 3e 0c 01 00 00 00 03 f7 01 00 08 3c\n\
200 out 3e 01 00 00 00 00 00 01 3c\n\
210 in 3e 01 01 00 00 00 00 02 3c\n\
210 out 3e 0c 01 00 00 00 02 f6 0c 11 3c\n\
220 in 3e 0c 00 00 00 00 04 27 05 10 00 4c 3c\n\
220 out 3e 01 01 00 00 00 00 02 3c\n\
230 in 3e 01 00 00 00 00 00 01 3c\n\
230 out 3e 0c 00 00 00 00 02 fa 0c 14 3c\n\
240 in 3e 0c 01 00 00 00 04 f7 0c 01 01 16 3c\n\
240 out 3e 01 00 00 00 00 00 01 3c\n\
250 in 3e 01 01 00 00 00 00 02 3c\n\
250 out 3e 0e 01 00 00 00 02 36 02 49 3c\n\
260 in 3e 0c 00 00 00 00 04 fb 0c 01 02 1a 3c\n\
260 out 3e 01 01 00 00 00 00 02 3c\n\
270 in 3e 01 00 00 00 00 00 01 3c\n\
280 in 3e 0e 01 00 00 00 04 37 02 00 00 4c 3c\n\
280 out 3e 01 00 00 00 00 00 01 3c\n";

// derived-upstream: `xm5_init_derived.txt` (c7d169b) transformed by an independent script, not
// committed: time +20000, seq bit flipped on device data frames and our ACKs, checksums
// recomputed (sonySocketBase.js `_encodeSonyMessage`, `_encodeAck`). It is the second init a
// `Refresh` runs after `T2_SILENT`'s failed one. Our seq is 0 again (six commands went out
// before: 0, 1, 0, 1, 0, 1); the device's seq continuing across inits (three frames before:
// 0, 1, 0) is a synthetic assumption, not observed. Append it to `T2_SILENT`.
pub(super) const XM5_REINIT: &str = "\
20000 out 3e 0c 00 00 00 00 02 00 00 0e 3c\n\
20010 in 3e 01 01 00 00 00 00 02 3c\n\
20020 in 3e 0c 01 00 00 00 05 01 00 02 00 00 15 3c\n\
20020 out 3e 01 00 00 00 00 00 01 3c\n\
20020 out 3e 0c 01 00 00 00 02 04 02 15 3c\n\
20030 in 3e 01 00 00 00 00 00 01 3c\n\
20030 out 3e 0c 00 00 00 00 02 06 00 14 3c\n\
20040 in 3e 0c 00 00 00 00 08 05 02 05 31 2e 32 2e 33 12 3c\n\
20040 out 3e 01 01 00 00 00 00 02 3c\n\
20050 in 3e 01 01 00 00 00 00 02 3c\n\
20060 in 3e 0c 01 00 00 00 09 07 00 03 28 00 50 00 6b 00 03 3c\n\
20060 out 3e 01 00 00 00 00 00 01 3c\n\
20060 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
20070 in 3e 01 00 00 00 00 00 01 3c\n\
20080 in 3e 0e 00 00 00 00 05 07 00 01 32 00 4d 3c\n\
20080 out 3e 01 01 00 00 00 00 02 3c\n\
20080 out 3e 0c 00 00 00 00 02 22 08 38 3c\n\
20090 in 3e 01 01 00 00 00 00 02 3c\n\
20090 out 3e 0c 01 00 00 00 02 56 00 65 3c\n\
20100 in 3e 0c 01 00 00 00 04 23 08 50 00 8c 3c\n\
20100 out 3e 01 00 00 00 00 00 01 3c\n\
20110 in 3e 01 00 00 00 00 00 01 3c\n\
20110 out 3e 0c 00 00 00 00 02 66 17 8b 3c\n\
20120 in 3e 0c 00 00 00 00 0a 57 00 10 06 0a 0c 0d 0a 09 0b c4 3c\n\
20120 out 3e 01 01 00 00 00 00 02 3c\n\
20130 in 3e 01 01 00 00 00 00 02 3c\n\
20140 in 3e 0c 01 00 00 00 07 67 17 01 01 01 01 0c a2 3c\n\
20140 out 3e 01 00 00 00 00 00 01 3c\n\
20140 out 3e 0e 01 00 00 00 02 46 03 5a 3c\n\
20150 in 3e 01 00 00 00 00 00 01 3c\n\
20150 out 3e 0c 00 00 00 00 02 e6 01 f5 3c\n\
20160 in 3e 0e 00 00 00 00 04 47 03 00 00 5c 3c\n\
20160 out 3e 01 01 00 00 00 00 02 3c\n\
20170 in 3e 01 01 00 00 00 00 02 3c\n\
20170 out 3e 0c 01 00 00 00 02 f6 01 06 3c\n\
20180 in 3e 0c 01 00 00 00 03 e7 01 01 f9 3c\n\
20180 out 3e 01 00 00 00 00 00 01 3c\n\
20190 in 3e 01 00 00 00 00 00 01 3c\n\
20190 out 3e 0c 00 00 00 00 02 26 05 39 3c\n\
20200 in 3e 0c 00 00 00 00 03 f7 01 00 07 3c\n\
20200 out 3e 01 01 00 00 00 00 02 3c\n\
20210 in 3e 01 01 00 00 00 00 02 3c\n\
20210 out 3e 0c 01 00 00 00 02 f6 0c 11 3c\n\
20220 in 3e 0c 01 00 00 00 04 27 05 10 00 4d 3c\n\
20220 out 3e 01 00 00 00 00 00 01 3c\n\
20230 in 3e 01 00 00 00 00 00 01 3c\n\
20230 out 3e 0c 00 00 00 00 02 fa 0c 14 3c\n\
20240 in 3e 0c 00 00 00 00 04 f7 0c 01 01 15 3c\n\
20240 out 3e 01 01 00 00 00 00 02 3c\n\
20250 in 3e 01 01 00 00 00 00 02 3c\n\
20250 out 3e 0e 01 00 00 00 02 36 02 49 3c\n\
20260 in 3e 0c 01 00 00 00 04 fb 0c 01 02 1b 3c\n\
20260 out 3e 01 00 00 00 00 00 01 3c\n\
20270 in 3e 01 00 00 00 00 00 01 3c\n\
20280 in 3e 0e 00 00 00 00 04 37 02 00 00 4b 3c\n\
20280 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: sonySocketV2.js:_parseSupportFunctionInfo (:151-164) reads `07 xx n (id
// priority)*n`; this T1 list `07 00 01 28 00 00` carries one byte more than 3 + 2n (checksum
// 0c+06+07+01+28 = 42). Upstream accepts it; we refuse the exact length (rule A8), and init must
// end at once with a typed error: no re-ask, no T2 GET. c7d169b, computed by hand.
pub(super) const T1_TRAILING_BYTE: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 06 07 00 01 28 00 00 42 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n";

// derived-upstream: as T1_TRAILING_BYTE for the command-2 list `07 00 01 32 00 00` (checksum
// 0e+01+06+07+01+32 = 4f), after the T1 list of `T2_SILENT`. c7d169b, computed by hand.
pub(super) const T2_TRAILING_BYTE: &str = "# provenance: derived-upstream\n\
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
60 in 3e 0c 00 00 00 00 09 07 00 03 28 00 50 00 6b 00 02 3c\n\
60 out 3e 01 01 00 00 00 00 02 3c\n\
60 out 3e 0e 01 00 00 00 02 06 00 17 3c\n\
70 in 3e 01 00 00 00 00 00 01 3c\n\
80 in 3e 0e 01 00 00 00 06 07 00 01 32 00 00 4f 3c\n\
80 out 3e 01 00 00 00 00 00 01 3c\n";
