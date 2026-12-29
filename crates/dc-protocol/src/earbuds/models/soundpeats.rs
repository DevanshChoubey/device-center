//! The SOUNDPEATS and TRUEFREE models.
//!
//! derived-upstream: PairFree 67877f47, `data/soundpeats/devices.json`: the names and firmware codes that the makers' app
//! `PeatsAudio` 1.9.45 has built in, and the feature list that the makers' own server gives the app for each code. A name
//! that several codes share has only what all of them have.
//!
//! Left out on purpose: scenes on the C30 (its codes answer them differently), movie mode on the Air5 Lite and the Chasers
//! (works only together with two devices), touch controls on the models whose switch the app shows the other way round, the
//! Capsule3 Pro (another protocol, over Bluetooth LE) and Hi Listening (no name of a maker in it).
//!
//! Where a real device answered (nine reports in `data/soundpeats/reports/`), it decides: the H3 says nothing to the question
//! for movie mode, though the server lists it, and the Clip C10 has no list but answers these questions.
//!
//! Which of them are headphones with one battery is what the products are; the app's data does not say it.

use super::groups::{
    BASS, DYNAMIC_EQ, GAME, IN_EAR, KEYS, KEYS_NO_NOISE, LETS_IN, MOVIE, NOISE, NOISE_TWO, SCENES,
    SCENES_WIND, SPATIAL, TOUCH, TWO_DEVICES,
};
use super::{Body, Model, peats, tried, truefree};

/// "SOUNDOEATS" and "SOUNDPEAT" stand so in the maker's list.
/// All of them, by the name that Bluetooth gives, which must match whole.
#[rustfmt::skip]
pub(super) static SOUNDPEATS: &[Model] = &[
    peats(&["SOUNDPEATS GoFree 2s", "SOUNDPEAT GoFree 2s"], &["S29"], Body::Earbuds, &[GAME, SPATIAL, DYNAMIC_EQ, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air3 Deluxe HS", "Air3 Deluxe HS"], &["BS519W2D", "AIR3DELUXEHSW53D"], Body::Earbuds, &[GAME, IN_EAR, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air3", "SOUNDPEATS Air3-Deluxe"], &["BS390RB"], Body::Earbuds, &[GAME, IN_EAR]),
    peats(&["SOUNDPEATS Air3 Pro", "SOUNDPEATS Air3Pro"], &["Air3Pro"], Body::Earbuds, &[NOISE, GAME]),
    peats(&["SOUNDPEATS Air4"], &["AIR4-BS590R2E"], Body::Earbuds, &[NOISE_TWO, GAME, TOUCH]),
    peats(&["SOUNDPEATS Air4 Lite"], &["WUQIAIRLITE"], Body::Earbuds, &[GAME, TWO_DEVICES, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air4 Pro"], &["AIR4PRO-BS588R2E"], Body::Earbuds, &[NOISE, GAME, IN_EAR, TOUCH, KEYS]),
    peats(&["SOUNDPEATS Air5"], &["QCC3091AIR5"], Body::Earbuds, &[NOISE_TWO, GAME, TOUCH, KEYS]),
    peats(&["SOUNDPEATS Air5 Lite"], &["ZKLXAIR5LITE"], Body::Earbuds, &[GAME, BASS, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air5 Pro"], &["S1"], Body::Earbuds, &[NOISE, SCENES, LETS_IN, GAME, TWO_DEVICES, TOUCH, KEYS]),
    tried(&["SOUNDPEATS Air5 Pro+"], &["S2"], Body::Earbuds, &[NOISE, SCENES, LETS_IN, GAME, TOUCH, KEYS]),
    peats(&["SOUNDPEATS Air6 HS"], &["S14"], Body::Earbuds, &[GAME, SPATIAL, DYNAMIC_EQ, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air6 Lite"], &["S36"], Body::Earbuds, &[GAME, SPATIAL, DYNAMIC_EQ, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Air6 Pro"], &["S27", "S32"], Body::Earbuds, &[]),
    peats(&["SOUNDPEATS AirClip"], &["S11"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Arc"], &["S9"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Aura Nebula"], &["S30"], Body::Earbuds, &[NOISE, SCENES_WIND, LETS_IN, GAME, TWO_DEVICES, TOUCH, KEYS]),
    peats(&["SOUNDPEATS Breezy"], &["ZKLXBREEZY"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS C30"], &["S22", "S15"], Body::Earbuds, &[NOISE, GAME, MOVIE, TWO_DEVICES, TOUCH, KEYS]),
    peats(&["SOUNDPEATS CC3 Pro"], &["S25"], Body::Earbuds, &[GAME, SPATIAL, DYNAMIC_EQ, TWO_DEVICES, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Chasers"], &["ZKLXCHASERS"], Body::Earbuds, &[GAME, DYNAMIC_EQ, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS ChatFree"], &["JLChatFree"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Clear"], &["JL6973Clear"], Body::Earbuds, &[GAME, TOUCH]),
    peats(&["SOUNDPEATS Clear Dot"], &["JEILIClearDot"], Body::Earbuds, &[GAME, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Clear-Pods"], &["JL6973D8ClearPods"], Body::Earbuds, &[GAME, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Clip1"], &["S7"], Body::Earbuds, &[GAME, DYNAMIC_EQ, TWO_DEVICES, IN_EAR, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Cove Pro"], &["S21"], Body::Headphones, &[NOISE, SCENES_WIND, LETS_IN, GAME, SPATIAL, TWO_DEVICES]),
    peats(&["SOUNDPEATS CyberGear"], &["ATS3019DK12"], Body::Earbuds, &[GAME]),
    peats(&["SOUNDPEATS A8", "SOUNDPEATS ECHO", "SOUNDPEATS Echo"], &["ECHO7018"], Body::Headphones, &[NOISE, GAME]),
    peats(&["SOUNDPEATS Engine 4"], &["WuQiEngine4"], Body::Earbuds, &[GAME, TWO_DEVICES, TOUCH]),
    peats(&["SOUNDPEATS Force Pro"], &["QCC3046FORCEPRO"], Body::Headphones, &[]),
    peats(&["SOUNDPEATS GoFree"], &["3007AGOFREE", "7034MXGOFREE"], Body::Earbuds, &[GAME, TWO_DEVICES, TOUCH]),
    peats(&["SOUNDPEATS GoFree 2"], &["NEW-WQ7034MXGoFree2", "WQ7034MXGoFree2", "7034MXGoFree2S"], Body::Earbuds, &[TWO_DEVICES, TOUCH]),
    peats(&["SOUNDPEATS GoFree 2+"], &["WUQIGoFree2J"], Body::Earbuds, &[GAME, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS H1"], &["BT5107"], Body::Earbuds, &[GAME]),
    tried(&["SOUNDPEATS H3"], &["S5"], Body::Earbuds, &[NOISE, SCENES, LETS_IN, GAME, TWO_DEVICES, TOUCH, KEYS]),
    peats(&["SOUNDPEATS HearFit"], &["JULIATS3025HearFit"], Body::Earbuds, &[GAME, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Life"], &["T57"], Body::Earbuds, &[NOISE, GAME]),
    peats(&["SOUNDPEATS Life3"], &["JIELILIFE3"], Body::Earbuds, &[GAME, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS LinkFree"], &["JLLinkFree"], Body::Earbuds, &[GAME, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Mini HS", "LE-SOUNDPEATS Mini HS"], &["WUQIMINIHS"], Body::Earbuds, &[GAME, TWO_DEVICES, TOUCH]),
    peats(&["SOUNDPEATS Mini Pro", "LE-SOUNDPEATS Mini Pro"], &["QCC3040"], Body::Earbuds, &[NOISE, GAME, IN_EAR]),
    peats(&["SOUNDPEATS Mini Pro HS"], &["WQT7033"], Body::Earbuds, &[NOISE, GAME]),
    peats(&["SOUNDPEATS Opera03"], &["OPERA03"], Body::Earbuds, &[NOISE]),
    peats(&["SOUNDPEATS Opera05"], &["OPERA05"], Body::Earbuds, &[NOISE]),
    peats(&["SOUNDPEATS PearlClip"], &["BT893X"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS PearlClip Pro"], &["BT893XPro", "S13"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS POP Clip"], &["S6", "S24"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS POP Clip2"], &["S19", "S33"], Body::Earbuds, &[GAME, SPATIAL, DYNAMIC_EQ, KEYS_NO_NOISE]),
    peats(&["SOUNDPEATS Q3 Pro"], &["S12"], Body::Earbuds, &[NOISE, GAME, MOVIE, TWO_DEVICES, TOUCH, KEYS]),
    peats(&["SOUNDPEATS Q30 HD+"], &["QCC3040Q30HD", "QCC3046Q30HD"], Body::Headphones, &[]),
    peats(&["SOUNDPEATS Q35 HD+", "SOUNDOEATS Q35 HD+"], &["Q35HD", "QCC3046Q35HD"], Body::Headphones, &[]),
    peats(&["SOUNDPEATS Q40 HD"], &["S8", "S23"], Body::Headphones, &[GAME, MOVIE, DYNAMIC_EQ, TWO_DEVICES]),
    peats(&["SOUNDPEATS RunFree"], &["JULIRUNFREE"], Body::Headphones, &[GAME]),
    peats(&["SOUNDPEATS RunFree HS"], &["RUNFREEHS"], Body::Headphones, &[GAME]),
    peats(&["SOUNDPEATS RunFree Lite"], &["FREELITE"], Body::Headphones, &[GAME, TWO_DEVICES]),
    peats(&["SOUNDPEATS RunFree Lite2"], &["JULI3025Lite2", "WUQIRFLite2"], Body::Headphones, &[]),
    peats(&["SOUNDPEATS Sonic"], &["T28"], Body::Earbuds, &[GAME]),
    peats(&["SOUNDPEATS Sonic Pro"], &["T28Pro", "T28_Pro"], Body::Earbuds, &[]),
    peats(&["SOUNDPEATS Space"], &["R1292A7018F"], Body::Headphones, &[NOISE, GAME]),
    peats(&["SOUNDPEATS Space Lite"], &["JLSPACELITE"], Body::Headphones, &[NOISE, GAME, MOVIE]),
    peats(&["SOUNDPEATS Space Pro"], &["ZKLXSPACEPRO"], Body::Headphones, &[NOISE, GAME, MOVIE, TWO_DEVICES]),
    peats(&["SOUNDPEATS T3 Pro"], &["ZKLXT3PRO", "S28"], Body::Earbuds, &[NOISE, GAME, MOVIE, DYNAMIC_EQ, TOUCH, KEYS]),
    peats(&["SOUNDPEATS TrueAir2"], &["BS343RB"], Body::Earbuds, &[GAME]),
    peats(&["SOUNDPEATS Truengine 3 SE", "SOUNDPEATS Truengine 3SE"], &["BT5106-3040"], Body::Earbuds, &[GAME]),
    peats(&["SOUNDPEATS Wings2"], &["TS03WINGS2"], Body::Earbuds, &[GAME, TOUCH]),
    truefree(&["TRUEFREE Clip C10"], &["T2"], Body::Earbuds, &[GAME, MOVIE, DYNAMIC_EQ, TWO_DEVICES, TOUCH, KEYS_NO_NOISE]),
    truefree(&["TRUEFREE F2"], &["WuQi7034MXF2"], Body::Earbuds, &[]),
    truefree(&["TRUEFREE C1", "TRUEFREE soft"], &["JL6973D8C1"], Body::Earbuds, &[]),
];
