//! The models whose settings are known, and what each has.
//!
//! The sources of every line: `docs/input-id-audit.md`, "Razer settings".

use dc_core::input::InputField::{
    self, Brightness, Dpi, DpiStages, DynamicSensitivity, Light, PollingRate, RapidAllTheWay,
    ReceiverLamps, Rotation, ScreenBrightness, SensitivityCurve, SleepAfter, SmartReel, Wheel,
    WheelAcceleration, WheelStage,
};
use dc_core::input::LightEffect::{
    self, Breathing, BreathingRandom, BreathingTwo, Off, Reactive, Ripple, Spectrum, Starlight,
    Static, Wave, WaveBack,
};
use dc_core::input::LightZone::{self, Keys, Logo, Strip, Wheel as WheelLight};

use super::lighting::Glow;
use super::offers::{Banks, Has, Live, Polling, Profiles};

const DPI: &[InputField] = &[Dpi];
const RATE: &[InputField] = &[PollingRate];
const DPI_RATE: &[InputField] = &[Dpi, PollingRate];
const DPI_RATE_SLEEP: &[InputField] = &[Dpi, PollingRate, SleepAfter];
const DPI_STAGES_RATE: &[InputField] = &[Dpi, DpiStages, PollingRate];
const ALL_BUT_WHEEL: &[InputField] = &[Dpi, DpiStages, PollingRate, SleepAfter];
/// For the Viper V3 Pro and V4 Pro: `plain.rs`.
const TURNED: &[InputField] = &[
    Dpi,
    DpiStages,
    PollingRate,
    SleepAfter,
    Rotation,
    DynamicSensitivity,
    SensitivityCurve,
];
const TURNED_LAMPS: &[InputField] = &[
    Dpi,
    DpiStages,
    PollingRate,
    SleepAfter,
    Rotation,
    DynamicSensitivity,
    SensitivityCurve,
    ReceiverLamps,
];
const STAGES: &[InputField] = &[DpiStages];
const SLEEP: &[InputField] = &[SleepAfter];
const STAGES_SLEEP: &[InputField] = &[DpiStages, SleepAfter];
const THE_WHEEL: &[InputField] = &[Wheel, WheelAcceleration, SmartReel];
/// With the lights of the logo and the wheel.
const NEW_WITH_LIGHTS: &[InputField] = &[
    Dpi,
    DpiStages,
    PollingRate,
    SleepAfter,
    Light(Logo),
    Light(WheelLight),
    Brightness(Logo),
    Brightness(WheelLight),
];
const NEW_KEYS: &[InputField] = &[Light(Keys), Brightness(Keys)];
/// For the keyboards of `hall.rs`.
const NEW_KEYS_ANALOG: &[InputField] = &[RapidAllTheWay, Light(Keys), Brightness(Keys)];
const NEW_KEYS_RATE: &[InputField] = &[PollingRate, Light(Keys), Brightness(Keys)];
/// What two sources agree on for the mice with the newer polling rate that were added on 2026-12-24.
const TO_8000: &[u16] = &[125, 500, 1000, 2000, 4000, 8000];
/// What two sources agree on for the keyboards with the newer polling rate.
const TO_1000: &[u16] = &[125, 250, 500, 1000];
const WHEEL: &[InputField] = &[
    Dpi,
    DpiStages,
    PollingRate,
    Wheel,
    WheelAcceleration,
    SmartReel,
];
const WHEEL_SLEEP: &[InputField] = &[
    Dpi,
    DpiStages,
    PollingRate,
    SleepAfter,
    Wheel,
    WheelAcceleration,
    SmartReel,
];

const LOGO: &[LightZone] = &[Logo];
const LOGO_WHEEL: &[LightZone] = &[Logo, WheelLight];
const LOGO_STRIP: &[LightZone] = &[Logo, Strip];
const LOGO_WHEEL_STRIP: &[LightZone] = &[Logo, WheelLight, Strip];
const LOGO_WHEEL_KEYS: &[LightZone] = &[Logo, WheelLight, Keys];
const WHEEL_STRIP: &[LightZone] = &[WheelLight, Strip];
const LOGO_KEYS: &[LightZone] = &[Logo, Keys];
const KEYS: &[LightZone] = &[Keys];

/// For lights that do not breathe, or where nobody says that they do.
const NO_BREATHING: &[LightEffect] = &[Off, Static, Spectrum];
const ONE_COLOUR: &[LightEffect] = &[Off, Static];
/// For the keys of a keyboard for which `OpenRazer` (d2ef6275, `razerkbd_driver.c` L2510-L2590, L2886-L2950, L3554-L3700) and `rztray` (6518c4db,
/// `catalog/gen/keyboards.rs`, and `catalog/verified.rs` L143-L154 for a `BlackWidow` V3 Pro) both list all of them, with the same bytes; or, for the family of
/// the `Huntsman` V3 Pro, a reading of the maker's firmware (`hall.rs`).
const ALL_EFFECTS: &[LightEffect] = &[
    Off,
    Static,
    Breathing,
    Spectrum,
    Wave,
    Reactive,
    BreathingTwo,
    WaveBack,
];
/// And the effects with colours that the device chooses, for which the sources have two bytes: `Glow::random`.
const RANDOM_EFFECTS: &[LightEffect] = &[
    Off,
    Static,
    Breathing,
    Spectrum,
    Wave,
    Reactive,
    BreathingTwo,
    BreathingRandom,
    WaveBack,
    Starlight,
];
/// And a ring around a key.
const EVERY_EFFECT: &[LightEffect] = &[
    Off,
    Static,
    Breathing,
    Spectrum,
    Wave,
    Reactive,
    BreathingTwo,
    BreathingRandom,
    WaveBack,
    Starlight,
    Ripple,
];
/// A real Huntsman V2: xp3z41x/OpenRazerProfiler d7ac6710, `docs/PROTOCOLO.md` L94-L101. It has no ring.
const HUNTSMAN_V2: Glow = Glow {
    random: Some([3, 0]),
    speeds: true,
};
/// A real `BlackWidow` V3 Pro: Couiz/rztray 6518c4db, `docs/protocol.md` L414-L441 ("verified").
const BLACKWIDOW_V3_PRO: Glow = Glow {
    random: Some([3, 3]),
    speeds: true,
};
/// A real Huntsman V2 Analog, and the firmware of the V3 Pro family, which has the same: easyrazer 695830eb, `huntsman-v2-analog/protocol.md` L153-L174 and
/// `huntsman-v3-analog/protocol.md` L103-L111.
const ANALOG: Glow = Glow {
    random: Some([0, 0]),
    speeds: true,
};
const STATIC_ONLY: &[LightEffect] = &[Static];

#[rustfmt::skip]
static BASILISKS: &[Has] = &[
    // Basilisk.
    Has::new(&[0x0064], 0x1F, 16_000).change(DPI_RATE).untried(STAGES).lights(LOGO_WHEEL),
    // Basilisk Essential. It reports no resolution forward and back.
    Has::new(&[0x0065], 0x1F, 6_400).change(RATE).lights(LOGO_WHEEL),
    // Basilisk X HyperSpeed.
    Has::new(&[0x0083], 0xFF, 16_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP),
    // Basilisk V2.
    Has::new(&[0x0085], 0x1F, 20_000).change(DPI_STAGES_RATE).lights(LOGO_WHEEL),
    // Basilisk Ultimate: cable, receiver.
    Has::new(&[0x0086], 0x1F, 20_000).change(DPI_RATE).sleep_id(0xFF).untried(STAGES_SLEEP).lights(LOGO_WHEEL),
    Has::new(&[0x0088], 0x1F, 20_000)
        .change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]).sleep_id(0xFF).untried(STAGES_SLEEP),
    // Basilisk V3.
    Has::new(&[0x0099], 0x1F, 26_000).stages_id(0xFF).choose(6, Banks::All).live(Live::All)
        .change(WHEEL).lights(LOGO_WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V3 35K.
    Has::new(&[0x00CB], 0x1F, 35_000).profiles(Profiles::Several).live(Live::All)
        .change(&[Dpi, DpiStages, PollingRate]).untried(THE_WHEEL).lights(LOGO_WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V3 Pro.
    Has::new(&[0x00AA, 0x00AB], 0x1F, 30_000).choose(6, Banks::All).live(Live::All)
        .change(WHEEL_SLEEP).lights(LOGO_WHEEL_STRIP),
    // Basilisk V3 Pro 35K.
    Has::new(&[0x00CC, 0x00CD], 0x1F, 35_000).choose(0x10, Banks::DpiAndLights).live(Live::All)
        .change(WHEEL_SLEEP).lights(LOGO_WHEEL_STRIP),
    // Basilisk V3 Pro 35K Phantom Green Edition.
    Has::new(&[0x00D6, 0x00D7], 0x1F, 35_000).profiles(Profiles::Several)
        .change(DPI_RATE)
        .untried(&[DpiStages, SleepAfter, Wheel, WheelAcceleration, SmartReel])
        .lights(WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V3 X HyperSpeed.
    Has::new(&[0x00B9], 0x1F, 18_000).profiles(Profiles::One).live(Live::Effect)
        .change(DPI_RATE_SLEEP).untried(STAGES).lights(&[WheelLight]),
    // Basilisk Mobile: cable, receiver.
    Has::new(&[0x00D3], 0x1F, 18_000).profiles(Profiles::Single).change(&[DpiStages, PollingRate, SleepAfter]).untried(DPI)
        .lights(LOGO).effects(ONE_COLOUR).never_dark(),
    Has::new(&[0x00D4], 0x1F, 18_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP)
        .lights(LOGO).effects(ONE_COLOUR).never_dark(),
    // Basilisk V4 Pro.
    Has::new(&[0x00E2, 0x00E3], 0x1F, 50_000).profiles(Profiles::Several).polling(Polling::High)
        .change(ALL_BUT_WHEEL).lights(LOGO_WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V4 HyperSpeed: receiver, cable.
    Has::new(&[0x00EA], 0x1F, 33_000).profiles(Profiles::Several).polling(Polling::PerProfile)
        .change(ALL_BUT_WHEEL).lights(&[Strip]).lit_by_zero(),
    Has::new(&[0x00EB], 0x1F, 33_000).profiles(Profiles::Several).polling(Polling::High).rates(TO_1000)
        .change(&[PollingRate, SleepAfter]).untried(&[Dpi, DpiStages]).lights(&[Strip]).lit_by_zero(),
];

#[rustfmt::skip]
static DEATHADDERS: &[Has] = &[
    // DeathAdder Chroma.
    Has::new(&[0x0043], 0x1F, 10_000).change(DPI_RATE),
    // DeathAdder 2000.
    Has::new(&[0x004F], 0x1F, 2_000).change(DPI_RATE),
    // DeathAdder Elite.
    Has::new(&[0x005C], 0x1F, 16_000).profiles(Profiles::Single).change(DPI_RATE).lights(LOGO_WHEEL),
    // DeathAdder Essential of 2018, and its White Edition. Their light has one colour.
    Has::new(&[0x006E, 0x0071], 0xFF, 6_400)
        .profiles(Profiles::Single).change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]),
    // DeathAdder Essential. The same.
    Has::new(&[0x0098], 0x1F, 6_400).profiles(Profiles::Single).change(&[Dpi, PollingRate, Brightness(Logo)]).untried(STAGES),
    // DeathAdder V2 Pro: cable, receiver.
    Has::new(&[0x007C], 0x1F, 20_000).change(DPI_RATE).sleep_id(0xFF).untried(STAGES_SLEEP).lights(LOGO),
    Has::new(&[0x007D], 0x1F, 20_000).change(ALL_BUT_WHEEL).lights(LOGO),
    // DeathAdder V2 Lite.
    Has::new(&[0x00A1], 0x1F, 8_500).stages_id(0xFF)
        .untried(&[Dpi, DpiStages, PollingRate, Light(Logo), Brightness(Logo)]).effects(NO_BREATHING),
    // DeathAdder V2.
    Has::new(&[0x0084], 0x1F, 20_000).change(&[Dpi, DpiStages, PollingRate]).lights(LOGO_WHEEL),
    // DeathAdder V2 Mini.
    Has::new(&[0x008C], 0x1F, 8_500).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES).lights(LOGO),
    // DeathAdder V2 X HyperSpeed.
    Has::new(&[0x009C], 0x1F, 14_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP),
    // DeathAdder V3.
    Has::new(&[0x00B2], 0x1F, 30_000).polling(Polling::High).change(DPI_RATE).untried(STAGES),
    // DeathAdder V3 Pro: cable and receiver, and the later ones.
    Has::new(&[0x00B6, 0x00B7], 0x1F, 30_000).profiles(Profiles::Single).change(DPI_RATE_SLEEP).untried(STAGES),
    Has::new(&[0x00C2], 0x1F, 30_000).profiles(Profiles::Single).untried(&[Dpi, DpiStages, SleepAfter]),
    Has::new(&[0x00C3], 0x1F, 30_000).profiles(Profiles::Single).change(DPI).untried(STAGES_SLEEP),
    // DeathAdder V3 HyperSpeed.
    Has::new(&[0x00C4, 0x00C5], 0x1F, 26_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP),
    // DeathAdder V4 Pro.
    Has::new(&[0x00BE, 0x00BF], 0x1F, 45_000).polling(Polling::High).rates(TO_8000).change(DPI_RATE).read(STAGES),
];

#[rustfmt::skip]
static VIPERS_AND_COBRAS: &[Has] = &[
    // Viper.
    Has::new(&[0x0078], 0x1F, 16_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES).lights(LOGO),
    // Viper Ultimate: cable, receiver.
    Has::new(&[0x007A], 0xFF, 20_000).lights_id(0x3F).change(DPI_RATE).untried(STAGES_SLEEP).lights(LOGO),
    Has::new(&[0x007B], 0xFF, 20_000).lights_id(0x3F)
        .change(&[Dpi, PollingRate, SleepAfter, Brightness(Logo)]).untried(&[DpiStages, Light(Logo)]),
    // Viper Mini.
    Has::new(&[0x008A], 0x1F, 8_500).profiles(Profiles::Single).change(DPI_RATE).stages_id(0xFF).untried(STAGES).lights(LOGO),
    // Viper 8KHz.
    Has::new(&[0x0091], 0x1F, 20_000).polling(Polling::High).change(DPI_STAGES_RATE).lights(LOGO),
    // Viper Mini Signature Edition.
    Has::new(&[0x009E], 0x1F, 30_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP),
    Has::new(&[0x009F], 0x1F, 30_000).profiles(Profiles::Single).polling(Polling::High).rates(TO_8000)
        .change(DPI).untried(&[DpiStages, PollingRate, SleepAfter]),
    // Viper V3 HyperSpeed.
    Has::new(&[0x00B8], 0x1F, 26_000).profiles(Profiles::Single).change(DPI_RATE_SLEEP).untried(STAGES),
    // Viper V2 Pro: cable, receiver.
    Has::new(&[0x00A5], 0x1F, 30_000).profiles(Profiles::Single)
        .change(&[DpiStages, PollingRate]).untried(&[Dpi, SleepAfter]),
    Has::new(&[0x00A6], 0x1F, 30_000).profiles(Profiles::Single)
        .change(&[DpiStages, PollingRate, SleepAfter]).untried(DPI),
    // Viper V3 Pro: cable, receiver.
    Has::new(&[0x00C0], 0x1F, 35_000).profiles(Profiles::Single).change(TURNED),
    Has::new(&[0x00C1], 0x1F, 35_000).profiles(Profiles::Single).polling(Polling::High)
        .rates(&[125, 500, 1000, 2000, 4000, 8000]).change(TURNED),
    // Viper V3 Pro SE: cable, receiver.
    Has::new(&[0x00DE], 0x1F, 35_000).profiles(Profiles::Single)
        .change(&[DpiStages, PollingRate]).untried(&[Dpi, SleepAfter]),
    Has::new(&[0x00DF], 0x1F, 35_000).profiles(Profiles::Single).change(DPI_STAGES_RATE).untried(SLEEP),
    // Viper V4 Pro: cable, receiver.
    Has::new(&[0x00E5], 0x1F, 45_000).polling(Polling::High).profiles(Profiles::Single).change(TURNED),
    Has::new(&[0x00E6], 0x1F, 45_000).polling(Polling::High).profiles(Profiles::Single).change(TURNED_LAMPS),
    // Cobra.
    Has::new(&[0x00A3], 0xFF, 8_500).lights_id(0x1F).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES).lights(LOGO),
    // Cobra Pro.
    Has::new(&[0x00AF, 0x00B0], 0x1F, 30_000).profiles(Profiles::Several).change(DPI_RATE)
        .untried(STAGES_SLEEP).lights(LOGO_WHEEL).effects(NO_BREATHING),
    // Cobra HyperSpeed.
    Has::new(&[0x00DA, 0x00DB], 0x1F, 26_000).change(DPI_RATE).untried(STAGES_SLEEP)
        .lights(LOGO_STRIP).effects(NO_BREATHING),
];

#[rustfmt::skip]
static NAGAS: &[Has] = &[
    // Naga Epic, cable. Its resolution has an older command.
    Has::new(&[0x001F], 0x1F, 5_600).change(RATE),
    // Naga 2014, Naga Hex V2, Naga Chroma.
    Has::new(&[0x0040], 0x1F, 8_200).change(DPI_RATE),
    Has::new(&[0x0050, 0x0053], 0x1F, 16_000).profiles(Profiles::Single).change(DPI_RATE),
    // Naga Trinity.
    Has::new(&[0x0067], 0x1F, 16_000).profiles(Profiles::Several).change(DPI_RATE),
    // Naga Classic Edition: a colour and its brightness were seen, the other effects have one source.
    Has::new(&[0x0093], 0x1F, 16_000).change(DPI_STAGES_RATE).lights(LOGO_WHEEL).effects(STATIC_ONLY),
    // Naga X. The light of its side has a number that no other model here has.
    Has::new(&[0x0096], 0x1F, 18_000).change(DPI_STAGES_RATE).lights(&[WheelLight]).effects(NO_BREATHING),
    // Naga Left Handed Edition.
    Has::new(&[0x008D], 0x1F, 20_000).change(DPI_RATE).untried(STAGES).lights(LOGO_WHEEL),
    // Naga Pro.
    Has::new(&[0x008F, 0x0090], 0x1F, 20_000).profiles(Profiles::Several).change(DPI_RATE)
        .untried(STAGES_SLEEP).lights(LOGO_WHEEL_KEYS),
    // Naga V2 Pro: cable, receiver.
    Has::new(&[0x00A7], 0x1F, 30_000).profiles(Profiles::Several).change(&[Dpi, PollingRate, WheelStage])
        .untried(STAGES_SLEEP).lights(LOGO_KEYS),
    Has::new(&[0x00A8], 0x1F, 30_000).profiles(Profiles::Several).change(DPI_RATE_SLEEP)
        .untried(&[DpiStages, WheelStage]).lights(LOGO_KEYS),
    // Naga V2 HyperSpeed.
    Has::new(&[0x00B4], 0x1F, 30_000).profiles(Profiles::One)
        .change(&[Dpi, DpiStages, PollingRate, SleepAfter]),
    // Naga V3 Pro.
    Has::new(&[0x00E7, 0x00E8], 0x1F, 50_000).profiles(Profiles::Several).wheel_of_three()
        .change(&[Dpi, DpiStages, PollingRate, SleepAfter, Wheel])
        .lights(LOGO_WHEEL_KEYS),
];

#[rustfmt::skip]
static OTHER_MICE: &[Has] = &[
    // Orochi 2013, Orochi V2 and its later receiver.
    Has::new(&[0x0039], 0x1F, 6_400).change(DPI_RATE),
    Has::new(&[0x0094, 0x00E0], 0x1F, 18_000).profiles(Profiles::Single).change(DPI_RATE)
        .sleep_id(0xFF).untried(STAGES_SLEEP),
    // Taipan.
    Has::new(&[0x0034], 0x1F, 8_200).change(DPI_RATE),
    // Mamba Chroma: cable, receiver. Mamba Tournament Edition.
    Has::new(&[0x0044], 0xFF, 16_000).untried(DPI_RATE),
    Has::new(&[0x0045], 0x1F, 16_000).change(DPI_RATE),
    Has::new(&[0x0046], 0x1F, 16_000).profiles(Profiles::Single).change(DPI_RATE),
    // Mamba Elite.
    Has::new(&[0x006C], 0x1F, 16_000).change(DPI_RATE).untried(STAGES).lights(LOGO_WHEEL),
    // Mamba HyperFlux. Its mat has the same number, so its lights are left alone.
    Has::new(&[0x0068], 0x1F, 16_000).change(DPI_STAGES_RATE),
    // Mamba Wireless: receiver, cable.
    Has::new(&[0x0072], 0x3F, 16_000).profiles(Profiles::Several).change(DPI_RATE)
        .sleep_id(0xFF).untried(STAGES_SLEEP).lights(LOGO_WHEEL),
    Has::new(&[0x0073], 0x1F, 16_000).profiles(Profiles::Several).change(DPI_RATE)
        .sleep_id(0xFF).untried(STAGES_SLEEP).lights(LOGO_WHEEL),
    // Diamondback Chroma.
    Has::new(&[0x004C], 0x1F, 16_000).change(DPI_RATE),
    // Lancehead, Lancehead Wireless: cable, receiver of each.
    Has::new(&[0x0059, 0x005A, 0x006F, 0x0070], 0x3F, 16_000).profiles(Profiles::Several)
        .stages_id(0xFF).sleep_id(0xFF).untried(NEW_WITH_LIGHTS),
    // Lancehead Tournament Edition.
    Has::new(&[0x0060], 0x1F, 16_000).change(DPI_RATE).untried(STAGES).lights(LOGO_WHEEL),
    // Atheris.
    Has::new(&[0x0062], 0x1F, 7_200).profiles(Profiles::Single).change(DPI_RATE).stages_id(0xFF).sleep_id(0xFF).untried(STAGES_SLEEP),
    // Abyssus Essential.
    Has::new(&[0x006B], 0x1F, 7_200).profiles(Profiles::Single)
        .change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]),
    // Abyssus Elite D.Va Edition.
    Has::new(&[0x006A], 0xFF, 7_200).lights_id(0x3F)
        .untried(&[Dpi, PollingRate, Light(Logo), Brightness(Logo)]).effects(NO_BREATHING),
    // Pro Click, Pro Click Mini.
    Has::new(&[0x0077, 0x0080], 0x1F, 16_000).profiles(Profiles::Single).change(DPI_RATE)
        .sleep_id(0xFF).untried(STAGES_SLEEP),
    Has::new(&[0x009A], 0x1F, 12_000).profiles(Profiles::Single).change(DPI_RATE).untried(STAGES_SLEEP),
    // Pro Click V2 Vertical Edition, Pro Click V2. Their light has no brightness.
    Has::new(&[0x00C7], 0x1F, 30_000).profiles(Profiles::Single)
        .change(&[Dpi, PollingRate, Light(Strip)]).untried(STAGES_SLEEP).effects(NO_BREATHING),
    Has::new(&[0x00C8], 0x1F, 30_000).profiles(Profiles::Single)
        .change(&[Dpi, PollingRate, SleepAfter, Light(Strip)]).untried(STAGES).effects(NO_BREATHING),
    Has::new(&[0x00D0, 0x00D1], 0x1F, 30_000).profiles(Profiles::Single)
        .change(&[Dpi, PollingRate, Light(Strip)]).untried(STAGES_SLEEP).effects(NO_BREATHING),
];

#[rustfmt::skip]
static KEYBOARDS: &[Has] = &[
    // Cynosa Chroma, Cynosa Lite.
    Has::new(&[0x022A], 0x3F, 0).lights(KEYS).effects(ALL_EFFECTS).seen(&[Wave]),
    Has::new(&[0x023F], 0x3F, 0).lights(KEYS),
    // Huntsman Mini. Both effects were chosen on a real one: OpenSnek 9fc182b, see `lists.rs`.
    Has::new(&[0x0257], 0x1F, 0).lights(KEYS).effects(ALL_EFFECTS).seen(&[Wave, Reactive]),
    // Tartarus Pro.
    Has::new(&[0x0244], 0x1F, 0).lights(KEYS).effects(ALL_EFFECTS),
    // Ornata V3, V3 X and V3 Tenkeyless.
    Has::new(&[0x028F, 0x02A1, 0x02A2, 0x02A3], 0x1F, 0).lights(KEYS),
    // DeathStalker V2 Pro: receiver, cable.
    Has::new(&[0x0290], 0x9F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    Has::new(&[0x0292], 0x3F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    // DeathStalker V2 Pro Tenkeyless: receiver, cable.
    Has::new(&[0x0296], 0xFF, 0).change(&[Brightness(Keys)]).untried(&[Light(Keys)]).effects(ALL_EFFECTS),
    Has::new(&[0x0298], 0x1F, 0).change(&[Brightness(Keys)]).untried(&[Light(Keys)]).effects(ALL_EFFECTS),
    // BlackWidow V3 Pro: cable, receiver.
    Has::new(&[0x025A], 0x1F, 0).lights_id(0x3F).choose(0x50, Banks::First).sleep_switch().change(SLEEP)
        .untried(NEW_KEYS).effects(EVERY_EFFECT).glow(BLACKWIDOW_V3_PRO),
    Has::new(&[0x025C], 0x9F, 0).choose(0x50, Banks::First).sleep_switch().change(&[SleepAfter, Light(Keys)])
        .untried(&[Brightness(Keys)]).effects(EVERY_EFFECT).glow(BLACKWIDOW_V3_PRO),
    // BlackWidow V3 Mini HyperSpeed: cable, receiver.
    Has::new(&[0x0258], 0x1F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    Has::new(&[0x0271], 0x9F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    // BlackWidow V4 Low-profile HyperSpeed: receiver, cable.
    // Its sleep time: secbird's pull request 28 (its owner), and rztray 6518c4d `keyboards.rs` L1732.
    Has::new(&[0x02C9], 0xFF, 0).change(SLEEP).sleep_switch().lights(KEYS),
    Has::new(&[0x02CC], 0x1F, 0).untried(NEW_KEYS),
    // BlackWidow V4 Mini HyperSpeed: receiver, cable.
    Has::new(&[0x02BA], 0x9F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    Has::new(&[0x02B9], 0x1F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    // Joro.
    Has::new(&[0x02CD], 0x1F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    // BlackWidow V4 Low-profile Tenkeyless HyperSpeed: receiver, cable.
    Has::new(&[0x02D2], 0xFF, 0).polling(Polling::High).rates(TO_1000).untried(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    Has::new(&[0x02D4], 0x1F, 0).polling(Polling::High).rates(TO_1000).untried(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    // BlackWidow V4 Tenkeyless HyperSpeed: receiver, cable.
    Has::new(&[0x02D5], 0x9F, 0).polling(Polling::High).rates(TO_1000).untried(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    Has::new(&[0x02D7], 0x1F, 0).polling(Polling::High).rates(TO_1000).untried(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    // BlackWidow V4 Pro 75%, cable.
    Has::new(&[0x02B3], 0x1F, 0).change(&[Light(Keys)]).untried(&[Brightness(Keys), ScreenBrightness]),
    // Huntsman V2.
    Has::new(&[0x026C], 0x1F, 0).polling(Polling::High).choose(0x10, Banks::DpiAndLights)
        .change(&[PollingRate, Light(Keys)]).untried(&[Brightness(Keys)]).effects(RANDOM_EFFECTS).glow(HUNTSMAN_V2)
        .seen(&[Wave, Reactive, BreathingTwo, BreathingRandom, WaveBack, Starlight]),
    // Huntsman V2 Tenkeyless, BlackWidow V4, BlackWidow V4 Pro, BlackWidow V4 75%.
    Has::new(&[0x026B, 0x0287, 0x028D, 0x02A5], 0x1F, 0).polling(Polling::High).untried(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    // BlackWidow V4 75% Xbox 25th Anniversary Edition: one source.
    Has::new(&[0x02F0], 0x1F, 0).polling(Polling::High).read(NEW_KEYS_RATE).effects(ALL_EFFECTS),
    // Huntsman V2 Analog. Its profile was chosen on a real one: easyrazer 695830eb, `huntsman-v2-analog/protocol.md` L51-L60.
    Has::new(&[0x0266], 0x1F, 0).choose(0x50, Banks::DpiAndLights).untried(NEW_KEYS).effects(EVERY_EFFECT).glow(ANALOG),
    // Those that real ones answered with this id: Huntsman Elite, BlackWidow (2019), Cynosa V2,
    // Huntsman V3 HE Magnetic Tenkeyless, Reclusa X Mini 65%.
    Has::new(&[0x0226, 0x0241, 0x025E, 0x02EA, 0x02E3], 0x1F, 0).untried(NEW_KEYS)
        .effects(ALL_EFFECTS),
    // Huntsman V3 Pro and its Tenkeyless (real ones answered with this id), and the others with analog keys, by a reading of the maker's app and firmware, which has the same light for all of them: `hall.rs`.
    Has::new(&[0x02A6, 0x02A7, 0x02B0, 0x02CF, 0x02D0, 0x02D8, 0x02E5, 0x02E6], 0x1F, 0).untried(NEW_KEYS_ANALOG)
        .effects(EVERY_EFFECT).glow(ANALOG),
    // And those that two sources describe: BlackWidow Elite, Ornata V2, Huntsman Mini Analog, BlackWidow V4 X, Ornata V3 X.
    Has::new(&[0x0228, 0x025D, 0x0282, 0x0293], 0x1F, 0).untried(NEW_KEYS).effects(ALL_EFFECTS),
    Has::new(&[0x0294], 0x1F, 0).untried(NEW_KEYS),
    // Ornata Chroma, Huntsman, Huntsman Tournament Edition, BlackWidow V3, DeathStalker V2, BlackWidow V3 Tenkeyless.
    Has::new(&[0x021E, 0x0227, 0x0243, 0x024E, 0x0295, 0x0A24], 0x3F, 0).untried(NEW_KEYS)
        .effects(ALL_EFFECTS),
    // Tartarus V2. The sources dim it by two different numbers.
    Has::new(&[0x022B], 0x1F, 0).untried(&[Light(Keys)]).read(&[Brightness(Keys)]).effects(ALL_EFFECTS),
];

/// Everything that is known.
pub(super) fn all() -> impl Iterator<Item = &'static Has> {
    BASILISKS
        .iter()
        .chain(DEATHADDERS)
        .chain(VIPERS_AND_COBRAS)
        .chain(NAGAS)
        .chain(OTHER_MICE)
        .chain(KEYBOARDS)
}

/// What the model with this USB product id has.
pub(super) fn of(product: u16) -> Option<&'static Has> {
    all().find(|m| m.products.contains(&product))
}
