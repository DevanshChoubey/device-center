//! The models whose settings are known, and what each has.
//!
//! The sources of every line: `docs/input-id-audit.md`, "Razer settings".

use dc_core::input::InputField::{
    self, Brightness, Dpi, DpiStages, Light, PollingRate, SleepAfter, SmartReel, Wheel,
    WheelAcceleration,
};
use dc_core::input::LightEffect::{self, Off, Spectrum, Static};
use dc_core::input::LightZone::{self, Keys, Logo, Strip, Wheel as WheelLight};

use super::offers::{Banks, Has, Live, Polling, Profiles};

const DPI: &[InputField] = &[Dpi];
const RATE: &[InputField] = &[PollingRate];
const DPI_RATE: &[InputField] = &[Dpi, PollingRate];
const DPI_RATE_SLEEP: &[InputField] = &[Dpi, PollingRate, SleepAfter];
const STAGES: &[InputField] = &[DpiStages];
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
const LOGO_KEYS: &[LightZone] = &[Logo, Keys];
const KEYS: &[LightZone] = &[Keys];

/// For lights that do not breathe, or where nobody says that they do.
const NO_BREATHING: &[LightEffect] = &[Off, Static, Spectrum];
const ONE_COLOUR: &[LightEffect] = &[Off, Static];

#[rustfmt::skip]
static BASILISKS: &[Has] = &[
    // Basilisk.
    Has::new(&[0x0064], 0x1F, 16_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    // Basilisk Essential. It reports no resolution forward and back.
    Has::new(&[0x0065], 0x1F, 6_400).change(RATE).lights(LOGO_WHEEL),
    // Basilisk X HyperSpeed.
    Has::new(&[0x0083], 0xFF, 16_000).change(DPI_RATE).read(STAGES),
    // Basilisk V2.
    Has::new(&[0x0085], 0x1F, 20_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    // Basilisk Ultimate: cable, receiver.
    Has::new(&[0x0086], 0x1F, 20_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    Has::new(&[0x0088], 0x1F, 20_000)
        .change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]).read(STAGES),
    // Basilisk V3.
    Has::new(&[0x0099], 0x1F, 26_000).stages_id(0xFF).choose(6, Banks::All).live(Live::All)
        .change(WHEEL).lights(LOGO_WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V3 35K.
    Has::new(&[0x00CB], 0x1F, 35_000).profiles(Profiles::Several).live(Live::All)
        .change(&[Dpi, DpiStages, PollingRate]).lights(LOGO_WHEEL_STRIP).effects(NO_BREATHING),
    // Basilisk V3 Pro.
    Has::new(&[0x00AA, 0x00AB], 0x1F, 30_000).choose(6, Banks::All).live(Live::All)
        .change(WHEEL_SLEEP).lights(LOGO_WHEEL_STRIP),
    // Basilisk V3 Pro 35K.
    Has::new(&[0x00CC, 0x00CD], 0x1F, 35_000).choose(0x10, Banks::DpiAndLights).live(Live::All)
        .change(WHEEL_SLEEP).lights(LOGO_WHEEL_STRIP),
    // Basilisk V3 Pro 35K Phantom Green Edition.
    Has::new(&[0x00D6, 0x00D7], 0x1F, 35_000).profiles(Profiles::Several).change(DPI_RATE).read(STAGES),
    // Basilisk V3 X HyperSpeed.
    Has::new(&[0x00B9], 0x1F, 18_000).profiles(Profiles::One).live(Live::Effect)
        .change(DPI_RATE_SLEEP).read(STAGES).lights(&[WheelLight]),
    // Basilisk Mobile: cable, receiver.
    Has::new(&[0x00D3], 0x1F, 18_000).change(&[DpiStages, PollingRate, SleepAfter]).read(DPI)
        .lights(LOGO).effects(ONE_COLOUR).never_dark(),
    Has::new(&[0x00D4], 0x1F, 18_000).change(DPI_RATE).read(STAGES)
        .lights(LOGO).effects(ONE_COLOUR).never_dark(),
    // Basilisk V4 Pro.
    Has::new(&[0x00E2, 0x00E3], 0x1F, 35_000).profiles(Profiles::Several).polling(Polling::High)
        .change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL).effects(NO_BREATHING),
    // Basilisk V4 HyperSpeed, receiver.
    Has::new(&[0x00EA], 0x1F, 33_000).profiles(Profiles::Several).polling(Polling::PerProfile)
        .change(DPI_RATE_SLEEP).read(&[DpiStages, Brightness(Strip)]),
];

#[rustfmt::skip]
static DEATHADDERS: &[Has] = &[
    // DeathAdder Chroma.
    Has::new(&[0x0043], 0x1F, 10_000).change(DPI_RATE),
    // DeathAdder 2000.
    Has::new(&[0x004F], 0x1F, 2_000).change(DPI_RATE),
    // DeathAdder Elite.
    Has::new(&[0x005C], 0x1F, 16_000).change(DPI_RATE).lights(LOGO_WHEEL),
    // DeathAdder Essential of 2018, and its White Edition. Their light has one colour.
    Has::new(&[0x006E, 0x0071], 0xFF, 6_400)
        .change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]),
    // DeathAdder Essential. The same.
    Has::new(&[0x0098], 0x1F, 6_400).change(&[Dpi, PollingRate, Brightness(Logo)]).read(STAGES),
    // DeathAdder V2 Pro: cable, receiver.
    Has::new(&[0x007C], 0x1F, 20_000).change(DPI_RATE).read(STAGES).lights(LOGO),
    Has::new(&[0x007D], 0x1F, 20_000).change(DPI_RATE).lights(LOGO),
    // DeathAdder V2.
    Has::new(&[0x0084], 0x1F, 20_000).change(&[Dpi, DpiStages, PollingRate]).lights(LOGO_WHEEL),
    // DeathAdder V2 Mini.
    Has::new(&[0x008C], 0x1F, 8_500).change(DPI_RATE).read(STAGES).lights(LOGO),
    // DeathAdder V2 X HyperSpeed.
    Has::new(&[0x009C], 0x1F, 14_000).change(DPI_RATE).read(STAGES),
    // DeathAdder V3.
    Has::new(&[0x00B2], 0x1F, 30_000).polling(Polling::High).change(DPI_RATE).read(STAGES),
    // DeathAdder V3 Pro: cable and receiver, and the later receiver.
    Has::new(&[0x00B6, 0x00B7], 0x1F, 30_000).change(DPI_RATE).read(STAGES),
    Has::new(&[0x00C3], 0x1F, 30_000).change(DPI).read(STAGES),
    // DeathAdder V3 HyperSpeed.
    Has::new(&[0x00C4, 0x00C5], 0x1F, 26_000).change(DPI_RATE).read(STAGES),
    // DeathAdder V4 Pro.
    Has::new(&[0x00BE, 0x00BF], 0x1F, 45_000).change(DPI).read(STAGES),
];

#[rustfmt::skip]
static VIPERS_AND_COBRAS: &[Has] = &[
    // Viper.
    Has::new(&[0x0078], 0x1F, 16_000).change(DPI_RATE).read(STAGES).lights(LOGO),
    // Viper Ultimate: cable, receiver.
    Has::new(&[0x007A], 0xFF, 20_000).lights_id(0x3F).change(DPI_RATE).lights(LOGO),
    Has::new(&[0x007B], 0xFF, 20_000).lights_id(0x3F)
        .change(&[Dpi, PollingRate, SleepAfter, Brightness(Logo)]).read(&[Light(Logo)]),
    // Viper Mini.
    Has::new(&[0x008A], 0x1F, 8_500).change(DPI_RATE).lights(LOGO),
    // Viper 8KHz.
    Has::new(&[0x0091], 0x1F, 20_000).polling(Polling::High).change(DPI_RATE).read(STAGES).lights(LOGO),
    // Viper Mini Signature Edition.
    Has::new(&[0x009E, 0x009F], 0x1F, 30_000).change(DPI),
    // Viper V3 HyperSpeed.
    Has::new(&[0x00B8], 0x1F, 26_000).change(DPI_RATE).read(STAGES),
    // Viper V3 Pro, receiver.
    Has::new(&[0x00C1], 0x1F, 35_000).change(DPI).read(STAGES),
    // Viper V3 Pro SE, receiver.
    Has::new(&[0x00DF], 0x1F, 35_000).change(DPI_RATE).read(STAGES),
    // Viper V4 Pro.
    Has::new(&[0x00E5, 0x00E6], 0x1F, 45_000).polling(Polling::High).change(DPI_RATE).read(STAGES),
    // Cobra.
    Has::new(&[0x00A3], 0xFF, 8_500).lights_id(0x1F).change(DPI_RATE).lights(LOGO),
    // Cobra Pro.
    Has::new(&[0x00AF, 0x00B0], 0x1F, 30_000).profiles(Profiles::Several).change(DPI_RATE).read(STAGES)
        .lights(LOGO_WHEEL).effects(NO_BREATHING),
    // Cobra HyperSpeed.
    Has::new(&[0x00DA, 0x00DB], 0x1F, 26_000).change(DPI_RATE).read(STAGES)
        .lights(LOGO_STRIP).effects(NO_BREATHING),
];

#[rustfmt::skip]
static NAGAS: &[Has] = &[
    // Naga Epic, cable. Its resolution has an older command.
    Has::new(&[0x001F], 0x1F, 5_600).change(RATE),
    // Naga 2014, Naga Hex V2, Naga Chroma.
    Has::new(&[0x0040], 0x1F, 8_200).change(DPI_RATE),
    Has::new(&[0x0050, 0x0053], 0x1F, 16_000).change(DPI_RATE),
    // Naga Trinity.
    Has::new(&[0x0067], 0x1F, 16_000).profiles(Profiles::Several).change(DPI_RATE),
    // Naga Left Handed Edition.
    Has::new(&[0x008D], 0x1F, 20_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    // Naga Pro.
    Has::new(&[0x008F, 0x0090], 0x1F, 20_000).profiles(Profiles::Several).change(DPI_RATE).read(STAGES)
        .lights(LOGO_WHEEL_KEYS),
    // Naga V2 Pro: cable, receiver.
    Has::new(&[0x00A7], 0x1F, 30_000).profiles(Profiles::Several).change(DPI_RATE).read(STAGES)
        .lights(LOGO_KEYS),
    Has::new(&[0x00A8], 0x1F, 30_000).profiles(Profiles::Several).change(DPI_RATE_SLEEP).read(STAGES)
        .lights(LOGO_KEYS),
    // Naga V2 HyperSpeed.
    Has::new(&[0x00B4], 0x1F, 30_000).profiles(Profiles::One)
        .change(&[Dpi, DpiStages, PollingRate, SleepAfter]),
    // Naga V3 Pro.
    Has::new(&[0x00E7, 0x00E8], 0x1F, 50_000).profiles(Profiles::Several).change(DPI_RATE_SLEEP)
        .read(STAGES).lights(LOGO_WHEEL_KEYS),
];

#[rustfmt::skip]
static OTHER_MICE: &[Has] = &[
    // Orochi 2013, Orochi V2 and its later receiver.
    Has::new(&[0x0039], 0x1F, 6_400).change(DPI_RATE),
    Has::new(&[0x0094, 0x00E0], 0x1F, 18_000).change(DPI_RATE).read(STAGES),
    // Taipan.
    Has::new(&[0x0034], 0x1F, 8_200).change(DPI_RATE),
    // Mamba Chroma on its receiver, Mamba Tournament Edition.
    Has::new(&[0x0045], 0x1F, 16_000).change(DPI_RATE),
    Has::new(&[0x0046], 0x1F, 16_000).change(DPI),
    // Mamba Elite.
    Has::new(&[0x006C], 0x1F, 16_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    // Mamba Wireless: receiver, cable.
    Has::new(&[0x0072], 0x3F, 16_000).profiles(Profiles::Several).change(DPI_RATE).lights(LOGO_WHEEL),
    Has::new(&[0x0073], 0x1F, 16_000).profiles(Profiles::Several).change(DPI_RATE).read(STAGES)
        .lights(LOGO_WHEEL),
    // Diamondback Chroma.
    Has::new(&[0x004C], 0x1F, 16_000).change(DPI),
    // Lancehead Tournament Edition.
    Has::new(&[0x0060], 0x1F, 16_000).change(DPI_RATE).read(STAGES).lights(LOGO_WHEEL),
    // Atheris.
    Has::new(&[0x0062], 0x1F, 7_200).change(DPI_RATE),
    // Abyssus Essential.
    Has::new(&[0x006B], 0x1F, 7_200)
        .change(&[Dpi, PollingRate, Brightness(Logo), Brightness(WheelLight)]),
    // Pro Click, Pro Click Mini.
    Has::new(&[0x0077, 0x0080], 0x1F, 16_000).change(DPI_RATE).read(STAGES),
    Has::new(&[0x009A], 0x1F, 12_000).change(DPI_RATE).read(STAGES),
    // Pro Click V2 Vertical Edition, Pro Click V2. Their light has no brightness.
    Has::new(&[0x00C7, 0x00C8, 0x00D0, 0x00D1], 0x1F, 30_000)
        .change(&[Dpi, PollingRate, Light(Strip)]).read(STAGES).effects(NO_BREATHING),
];

#[rustfmt::skip]
static KEYBOARDS: &[Has] = &[
    // Cynosa Chroma, Cynosa Lite.
    Has::new(&[0x022A, 0x023F], 0x3F, 0).lights(KEYS),
    // Huntsman Mini.
    Has::new(&[0x0257], 0x1F, 0).lights(KEYS),
    // Tartarus Pro.
    Has::new(&[0x0244], 0x1F, 0).lights(KEYS),
    // Ornata V3, V3 X and V3 Tenkeyless.
    Has::new(&[0x028F, 0x02A1, 0x02A2, 0x02A3], 0x1F, 0).lights(KEYS),
    // DeathStalker V2 Pro Tenkeyless: receiver, cable.
    Has::new(&[0x0296], 0xFF, 0).change(&[Brightness(Keys)]),
    Has::new(&[0x0298], 0x1F, 0).change(&[Brightness(Keys)]),
    // BlackWidow V4 Low-profile HyperSpeed, receiver.
    Has::new(&[0x02C9], 0xFF, 0).lights(KEYS),
    // BlackWidow V4 Low-profile Tenkeyless HyperSpeed, receiver.
    Has::new(&[0x02D2], 0xFF, 0).polling(Polling::High).read(&[PollingRate, Brightness(Keys)]),
    // BlackWidow V4 Pro 75%, cable.
    Has::new(&[0x02B3], 0x1F, 0).change(&[Light(Keys)]).read(&[Brightness(Keys)]),
    // Huntsman V2.
    Has::new(&[0x026C], 0x1F, 0).polling(Polling::High)
        .change(&[PollingRate, Light(Keys)]).read(&[Brightness(Keys)]),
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
