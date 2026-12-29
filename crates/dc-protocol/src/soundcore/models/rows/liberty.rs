// derived-upstream (facts only, no code): OpenSCQ30, see ../rows.rs for the commit and the files.

//! The Liberty series.

use super::{
    Body, HEAD, Personal, SINGLE_DOUBLE_LONG, SINGLE_DOUBLE_TRIPLE_LONG, age_and_hear_id, blank,
    carrying, flag, shown,
};
use crate::soundcore::eq::{EqFormat, HearIdAt, HearingWrite};
use crate::soundcore::messages::{ButtonFormat, ModesFormat};
use crate::soundcore::models::{
    Feature, Flag, Press, Series, Side, SoundcoreModel, SoundcoreModelId, StateLayout, TIMING,
    Timing, Unported, button,
};

/// Liberty 3 Pro. Its wearing detection has the command and meaning of `auto-play-pause`.
pub(in super::super) const LIBERTY_3_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty3Pro,
    name: "Liberty 3 Pro",
    upstream_name: "Soundcore Liberty 3 Pro",
    series: Series::A,
    code: [0x39, 0x52],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 153,
        // the last 12 bytes are not known; half of them look like a time in the capture
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(54);
            [age, curves, time, custom, blank(141, 12, 0xff)]
        }),
        case_battery: Some(130),
        flags: &[
            flag(Flag::TouchTone, 127, [0x01, 0x83]),
            flag(Flag::AutoPlayPause, 128, [0x01, 0x81]),
            flag(Flag::WearingTone, 136, [0x01, 0x8C]),
        ],
        auto_power_off: Some(138),
        ambient_cycle: Some(120),
        ldac: Some(133),
        sound_modes: Some((121, &ModesFormat::THREE_LEVELS)),
        buttons: Some((104, &ButtonFormat::LIBERTY_3_PRO)),
        equalizer: Some(shown(32, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[30, 60, 90, 120],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: false,
    button_order: SINGLE_DOUBLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

const NO_SCALE: &str = "the scale of this model's battery levels is not known";

/// Liberty 4. The levels are not read: `OpenSCQ30` takes 5 as full, and says that it has seen only 5. Byte 103
/// is the length of the block after it, and the offsets hold for 18. Long presses are left out, as there:
/// setting one has no effect.
pub(in super::super) const LIBERTY_4: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty4,
    name: "Liberty 4",
    upstream_name: "Soundcore Liberty 4",
    series: Series::A,
    code: [0x39, 0x53],
    body: Body::Earbuds,
    battery_offset: 0,
    // not used while the scale is not known
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 158,
        marker: Some((103, 18)),
        // then the time and result of a noise cancelling test, the HearID volume, the health fields
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(54);
            [
                age,
                curves,
                time,
                custom,
                blank(127, 6, 0),
                blank(142, 1, 0),
                blank(147, 5, 0),
            ]
        }),
        dual_enabled: Some(139),
        flags: &[
            flag(Flag::AutoPlayPause, 133, [0x01, 0x81]),
            flag(Flag::WearingTone, 143, [0x01, 0x8C]),
            flag(Flag::LowBatteryPrompt, 144, [0x10, 0x82]),
        ],
        auto_power_off: Some(140),
        ambient_cycle: Some(120),
        ldac: Some(138),
        sound_modes: Some((121, &ModesFormat::LIBERTY_4)),
        buttons: Some((104, &ButtonFormat::LIBERTY_4)),
        equalizer: Some(shown(32, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: &[
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
        button(Press::Double, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Triple, Side::Left),
        button(Press::Triple, Side::Right),
    ],
    unported: &[
        Unported {
            feature: Feature::EarbudBattery,
            reason: NO_SCALE,
        },
        Unported {
            feature: Feature::CaseBattery,
            reason: NO_SCALE,
        },
    ],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Liberty 5. A level of 0 is one step of ten, and 9 is full.
pub(in super::super) const LIBERTY_5: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty5,
    name: "Liberty 5",
    upstream_name: "Soundcore Liberty 5",
    series: Series::A,
    code: [0x39, 0x57],
    body: Body::Earbuds,
    battery_offset: 1,
    battery_max: 10,
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 154,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(60);
            [age, curves, time, custom, blank(148, 6, 0xff)]
        }),
        case_battery: Some(37),
        dual_enabled: Some(130),
        flags: &[
            flag(Flag::WearingTone, 127, [0x01, 0x8C]),
            flag(Flag::LowBatteryPrompt, 128, [0x10, 0x82]),
            flag(Flag::SoundLeakCompensation, 143, [0x10, 0x86]),
            flag(Flag::AutoPlayPause, 144, [0x01, 0x81]),
            flag(Flag::TouchTone, 145, [0x01, 0x83]),
            flag(Flag::GamingMode, 146, [0x10, 0x85]),
        ],
        auto_power_off: Some(131),
        limit_volume: Some(133),
        ambient_cycle: Some(118),
        ldac: Some(129),
        sound_modes: Some((119, &ModesFormat::LIBERTY_5)),
        buttons: Some((110, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(shown(38, &EqFormat::TWO_CHANNELS)),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Liberty 4 Pro. The level of an earbud is a percentage, and that of the case a step of ten, where 0 is one step. The state also has
/// the serial number of the case (bytes 38 to 43), the case's own settings, the air pressure, spatial audio, easy chat and what a
/// slide does (from byte 132 on), which the app has no reading for. The earbuds drop a command that comes less than 250 ms after
/// another one, so more time is left (`SoundcoreNext` `.scratch/a3954-settings/issues/04-live-acceptance.md:73-81`, c1bf3e6).
pub(in super::super) const LIBERTY_4_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty4Pro,
    name: "Liberty 4 Pro",
    upstream_name: "Soundcore Liberty 4 Pro",
    series: Series::A,
    code: [0x39, 0x54],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 100,
    case_battery_max: 10,
    layout: StateLayout {
        body_len: 165,
        personal: Personal::At(&{
            let [age, curves, time, custom] = age_and_hear_id(66);
            [blank(38, 6, 0), age, curves, time, custom]
        }),
        case_battery: Some(37),
        case_battery_none: Some(0xff),
        case_battery_offset: Some(1),
        dual_enabled: Some(142),
        flags: &[
            flag(Flag::LowBatteryPrompt, 140, [0x10, 0x82]),
            flag(Flag::SoundLeakCompensation, 153, [0x10, 0x9A]),
            flag(Flag::AutoPlayPause, 159, [0x01, 0x81]),
        ],
        auto_power_off: Some(143),
        limit_volume: Some(145),
        ambient_cycle: Some(124),
        cycle_by_link: true,
        ldac: Some(141),
        sound_modes: Some((125, &ModesFormat::LIBERTY_4_PRO)),
        buttons: Some((116, &ButtonFormat::ONE_BYTE)),
        equalizer: Some(carrying(
            44,
            &EqFormat::TWO_CHANNELS,
            &HearingWrite::LIBERTY_4_PRO,
        )),
        spatial_audio: Some(148),
        ..HEAD
    },
    auto_power_off_minutes: &[10, 20, 30, 60],
    eq_bands: None,
    eq_range_db: None,
    ldac: true,
    dual_connection: true,
    button_order: SINGLE_DOUBLE_TRIPLE_LONG,
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: Timing {
        tx_gap_ms: 350,
        ..TIMING
    },
};

/// Liberty 2 Pro. Its state ends after the touch controls and has no firmware and no serial number: `OpenSCQ30`
/// asks for those with `01 05`, which this app does not send.
pub(in super::super) const LIBERTY_2_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty2Pro,
    name: "Liberty 2 Pro",
    upstream_name: "Soundcore Liberty 2 Pro",
    series: Series::A,
    code: [0x39, 0x09],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    // not used: the layout has no case battery
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 36,
        // the gender and the age, then HearID with two channels of eight bands and no custom curve
        personal: Personal::At(&[blank(8, 2, 0xff), blank(10, 21, 0)]),
        firmware_left: None,
        firmware_right: None,
        serial: None,
        code_in_serial: false,
        buttons: Some((31, &ButtonFormat::LIBERTY_2_PRO)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
    ],
    unported: &[
        Unported {
            feature: Feature::Firmware,
            reason: "this model gives its firmware version in a reply that this app does not ask for",
        },
        Unported {
            feature: Feature::Equalizer,
            reason: "the equalizer preset this model reports does not follow the earbuds",
        },
    ],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Liberty 2 Pro+: Soundcore 2.9.9's A3951 manager and `OpenSCQ30`'s A3930 state layout.
/// This state has no serial or firmware; it cannot establish the model on its own.
pub(in super::super) const LIBERTY_2_PRO_PLUS: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::Liberty2ProPlus,
    name: "Liberty 2 Pro+",
    upstream_name: "Soundcore Liberty 2 Pro+",
    series: Series::A,
    code: [0x39, 0x30],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 82,
        other_lens: &[84],
        firmware_left: None,
        firmware_right: None,
        serial: None,
        code_in_serial: false,
        personal: Personal::NotMapped,
        sound_modes: Some((77, &ModesFormat::LIFE_P3)),
        buttons: Some((65, &ButtonFormat::LIFE_P3)),
        equalizer: Some(shown(
            6,
            &EqFormat {
                bands: 8,
                hear_id: Some(HearIdAt {
                    switch: 20,
                    kind_and_genre: Some((41, 42)),
                    ff_is_none: false,
                }),
                ..EqFormat::TWO_CHANNELS
            },
        )),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
    ],
    unported: &[],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

/// Liberty Air 2 Pro. Soundcore 2.9.9's A3951 manager and `OpenSCQ30` describe the
/// same state fields. Firmware and serial are in a separate reply. The 88-byte variant
/// has an alternate battery scale, which this layout does not yet read.
pub(in super::super) const LIBERTY_AIR_2_PRO: SoundcoreModel = SoundcoreModel {
    id: SoundcoreModelId::LibertyAir2Pro,
    name: "Liberty Air 2 Pro",
    upstream_name: "Soundcore Liberty Air 2 Pro",
    series: Series::A,
    code: [0x39, 0x51],
    body: Body::Earbuds,
    battery_offset: 0,
    battery_max: 5,
    case_battery_max: 5,
    layout: StateLayout {
        body_len: 84,
        other_lens: &[86],
        firmware_left: None,
        firmware_right: None,
        serial: None,
        code_in_serial: false,
        // Gender, age and the two eight-band HearID curves and their timestamp.
        personal: Personal::At(&[blank(24, 2, 0xff), blank(27, 20, 0), blank(49, 16, 0)]),
        sound_modes: Some((77, &ModesFormat::LIFE_Q30)),
        equalizer: Some(shown(6, &EqFormat::LIBERTY_AIR_2_PRO)),
        flags: &[
            flag(Flag::AutoPlayPause, 82, [0x01, 0x81]),
            flag(Flag::TouchTone, 83, [0x01, 0x83]),
        ],
        buttons: Some((65, &ButtonFormat::LIFE_P3)),
        ..HEAD
    },
    auto_power_off_minutes: &[],
    eq_bands: None,
    eq_range_db: None,
    ldac: false,
    dual_connection: false,
    button_order: &[
        button(Press::Double, Side::Left),
        button(Press::Long, Side::Left),
        button(Press::Double, Side::Right),
        button(Press::Long, Side::Right),
        button(Press::Single, Side::Left),
        button(Press::Single, Side::Right),
    ],
    unported: &[Unported {
        feature: Feature::Firmware,
        reason: "this model gives its firmware version in a reply that this app does not ask for",
    }],
    low_battery_firmware: None,
    silence_check: false,
    tried: None,
    timing: TIMING,
};

#[cfg(test)]
mod air_2_pro_tests {
    use super::*;
    use crate::soundcore::messages::{ModeField, SoundModes};

    // derived-upstream: OpenSCQ30 a3951/packets/state_update_packet.rs and PairFree
    // data/soundcore/devices.json A3951; official app interpretation in PairFree
    // docs/soundcore/PROTOCOL.md, A3951 family. This body is synthetic, not a capture.
    #[test]
    fn reads_the_a3951_noise_block_after_the_buttons() {
        let layout = &LIBERTY_AIR_2_PRO.layout;
        assert_eq!((layout.body_len, layout.other_lens), (84, &[86][..]));
        assert_eq!(layout.battery, 2);
        assert_eq!(layout.buttons.map(|(at, _)| at), Some(65));
        assert!(!layout.code_in_serial);
        let (at, format) = layout.sound_modes.unwrap();
        assert_eq!(at, 77);
        let modes = SoundModes::decode(&[0, 3, 1, 10], format).unwrap();
        assert!(modes.format.has(ModeField::Ambient));
        assert!(modes.format.has(ModeField::NcMode));
        assert!(modes.format.has(ModeField::Transparency));
        assert!(modes.format.has(ModeField::ManualLevel));
    }
}
