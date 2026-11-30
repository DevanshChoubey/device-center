use super::{Request, Write};
use crate::sennheiser::message::MessageError;
use crate::sennheiser::values::{AntiWind, AudioMode, AutoPowerOff, Crossfeed};

fn bytes(request: Request) -> Vec<u8> {
    request.encode().expect("encodes")
}

#[test]
fn model_id_get() {
    // derived-upstream: senhBudsSocket.js:496-499, c7d169b
    assert_eq!(
        bytes(Request::ModelId),
        [0xff, 0x03, 0, 0, 0x04, 0x95, 0x12, 0x06]
    );
}

#[test]
fn register_notification() {
    // derived-upstream: senhBudsSocket.js:525-533, c7d169b
    assert_eq!(
        bytes(Request::Register(0x0d)),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x00, 0x07, 0x0d]
    );
}

#[test]
fn battery_get() {
    // derived-upstream: senhBudsSocket.js:626-629, c7d169b
    assert_eq!(
        bytes(Request::BatteryLevel),
        [0xff, 0x03, 0, 0, 0x04, 0x95, 0x06, 0x03]
    );
    assert_eq!(
        bytes(Request::BatteryStatus),
        [0xff, 0x03, 0, 0, 0x04, 0x95, 0x06, 0x02]
    );
}

#[test]
fn plain_gets_have_no_payload() {
    // derived-upstream: senhBudsSocket.js:600-603 (firmware), :673-676 (in-ear state), :706-709,
    // :730-733, :759-762, :781-784, :863-866, :1043-1046, :1067-1070, :1091-1094, :1114-1117,
    // :1137-1140, :1160-1163, :1183-1186, :1236-1239, c7d169b
    let cases: [(Request, u16); 15] = [
        (Request::Firmware, 0x1202),
        (Request::InEarState, 0x0402),
        (Request::AncStatus, 0x1a05),
        (Request::AncMode, 0x1a01),
        (Request::NoiseLevel, 0x1a03),
        (Request::AudioMode, 0x0804),
        (Request::BassBoost, 0x1009),
        (Request::Crossfeed, 0x2e01),
        (Request::Sidetone, 0x0806),
        (Request::ComfortCall, 0x0815),
        (Request::PauseOnTransparency, 0x1801),
        (Request::OnHeadDetection, 0x0401),
        (Request::SmartPause, 0x080d),
        (Request::AutoAnswer, 0x080b),
        (Request::Codec, 0x0800),
    ];
    for (request, command) in cases {
        let [hi, lo] = command.to_be_bytes();
        assert_eq!(
            bytes(request),
            [0xff, 0x03, 0, 0, 0x04, 0x95, hi, lo],
            "{request:?}"
        );
    }
}

#[test]
fn eq_get_asks_for_band_zero() {
    // derived-upstream: senhBudsSocket.js:824-834 sends one GET per band index; we send `[00]` once
    // and expect all five gains back (deviation, plan Call 8).
    assert_eq!(
        bytes(Request::EqBands),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x10, 0x02, 0x00]
    );
}

#[test]
fn auto_power_off_get() {
    // derived-upstream: senhBudsSocket.js:1206-1210, c7d169b
    assert_eq!(
        bytes(Request::AutoPowerOff),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x06, 0x01, 0x00]
    );
}

#[test]
fn anc_toggle() {
    // derived-upstream: senhBudsSocket.js:724-728, c7d169b
    assert_eq!(
        bytes(Request::Set(Write::Anc(false))),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x1a, 0x04, 0x00]
    );
    assert_eq!(
        bytes(Request::Set(Write::Anc(true))),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x1a, 0x04, 0x01]
    );
}

#[test]
fn anc_mode_pairs() {
    // derived-upstream: senhBudsSocket.js:748-757 (`[mode, state]`; mode 1 wind, 2 comfort, 3 adaptive;
    // wind keeps its value, the others are 0 or 1), c7d169b
    assert_eq!(
        bytes(Request::Set(Write::AntiWind(AntiWind::Max))),
        [0xff, 0x03, 0, 2, 0x04, 0x95, 0x1a, 0x00, 0x01, 0x01]
    );
    assert_eq!(
        bytes(Request::Set(Write::Adaptive(false))),
        [0xff, 0x03, 0, 2, 0x04, 0x95, 0x1a, 0x00, 0x03, 0x00]
    );
    assert_eq!(
        bytes(Request::Set(Write::Adaptive(true))),
        [0xff, 0x03, 0, 2, 0x04, 0x95, 0x1a, 0x00, 0x03, 0x01]
    );
}

#[test]
fn noise_level_70() {
    // derived-upstream: senhBudsSocket.js:775-779, c7d169b
    assert_eq!(
        bytes(Request::Set(Write::NoiseLevel(70))),
        [0xff, 0x03, 0, 1, 0x04, 0x95, 0x1a, 0x02, 0x46]
    );
}

#[test]
fn audio_mode_podcast() {
    // derived-upstream: senhBudsSocket.js:799-803 (`[0x00, mode]`), c7d169b
    assert_eq!(
        bytes(Request::Set(Write::AudioMode(AudioMode::Podcast))),
        [0xff, 0x03, 0, 2, 0x04, 0x95, 0x08, 0x03, 0x00, 0x02]
    );
}

#[test]
fn eq_band4_minus_2_5db() {
    // derived-upstream: senhBudsSocket.js:840-843 and :856-861 (`[index, gain byte]`, -2.5 dB is -25
    // tenths, 256 - 25 = 0xe7), c7d169b
    assert_eq!(
        bytes(Request::Set(Write::EqBand {
            index: 4,
            gain_tenths: -25
        })),
        [0xff, 0x03, 0, 2, 0x04, 0x95, 0x10, 0x01, 0x04, 0xe7]
    );
}

#[test]
fn booleans_and_enums() {
    // derived-upstream: senhBudsSocket.js:879-883, :1061-1065, :1085-1089, :1108-1112, :1131-1135,
    // :1154-1158, :1177-1181, :1200-1204, c7d169b
    let cases: [(Write, u16, u8); 8] = [
        (Write::BassBoost(true), 0x1008, 1),
        (Write::Crossfeed(Crossfeed::Off), 0x2e00, 2),
        (Write::Sidetone(3), 0x0805, 3),
        (Write::ComfortCall(false), 0x0814, 0),
        (Write::PauseOnTransparency(true), 0x1800, 1),
        (Write::OnHeadDetection(true), 0x0400, 1),
        (Write::SmartPause(false), 0x080c, 0),
        (Write::AutoAnswer(true), 0x080a, 1),
    ];
    for (write, command, value) in cases {
        let [hi, lo] = command.to_be_bytes();
        assert_eq!(
            bytes(Request::Set(write)),
            [0xff, 0x03, 0, 1, 0x04, 0x95, hi, lo, value],
            "{write:?}"
        );
    }
}

#[test]
fn auto_power_off_set() {
    // derived-upstream: senhBudsSocket.js:1229-1234 (`[0, seconds hi, seconds lo]`), c7d169b
    assert_eq!(
        bytes(Request::Set(Write::AutoPowerOff(AutoPowerOff::Min30))),
        [0xff, 0x03, 0, 3, 0x04, 0x95, 0x06, 0x00, 0x00, 0x07, 0x08]
    );
    assert_eq!(
        bytes(Request::Set(Write::AutoPowerOff(AutoPowerOff::Min60))),
        [0xff, 0x03, 0, 3, 0x04, 0x95, 0x06, 0x00, 0x00, 0x0e, 0x10]
    );
}

#[test]
fn out_of_range_writes_are_refused() {
    // Our rules: sliderBin.js:60-65 (0 to 100), configureWindow.js:683 (sidetone 0 to levels - 1 = 4),
    // deviceConfigs/MomentumWireless4.js:21 (`range: 6`), five bands.
    let refused = [
        (Write::NoiseLevel(101), "noise level", 101),
        (Write::Sidetone(5), "sidetone", 5),
        (
            Write::EqBand {
                index: 5,
                gain_tenths: 0,
            },
            "eq band",
            5,
        ),
        (
            Write::EqBand {
                index: 0,
                gain_tenths: 61,
            },
            "eq gain",
            61,
        ),
        (
            Write::EqBand {
                index: 0,
                gain_tenths: -61,
            },
            "eq gain",
            0xc3,
        ),
        (Write::AudioMode(AudioMode::Unknown(9)), "audio mode", 9),
        (Write::AntiWind(AntiWind::Unknown(9)), "anti wind", 9),
        (Write::Crossfeed(Crossfeed::Unknown(9)), "crossfeed", 9),
    ];
    for (write, what, raw) in refused {
        let got = Request::Set(write).encode().expect_err("refused");
        assert!(
            matches!(got, MessageError::InvalidValue { what: w, raw: r, .. } if w == what && r == raw),
            "{write:?}: {got:?}"
        );
    }
}

#[test]
fn eq_limits_are_accepted() {
    assert!(Request::Set(Write::NoiseLevel(100)).encode().is_ok());
    assert!(Request::Set(Write::Sidetone(4)).encode().is_ok());
    assert!(
        Request::Set(Write::EqBand {
            index: 4,
            gain_tenths: 60
        })
        .encode()
        .is_ok()
    );
    assert!(
        Request::Set(Write::EqBand {
            index: 0,
            gain_tenths: -60
        })
        .encode()
        .is_ok()
    );
}

#[test]
fn reply_command_is_the_request_or_0x0100() {
    // derived-upstream: senhBudsSocket.js:95-97, c7d169b
    assert_eq!(Request::ModelId.reply_command(), 0x1306);
    assert_eq!(Request::Set(Write::Anc(true)).reply_command(), 0x1b04);
    assert_eq!(Request::Set(Write::BassBoost(true)).reply_command(), 0x1108);
    assert_eq!(
        Request::Set(Write::PauseOnTransparency(true)).reply_command(),
        0x1900
    );
    assert_eq!(Request::PauseOnTransparency.reply_command(), 0x1901);
}

#[test]
fn read_for_maps_replies_and_notifications_back() {
    for request in Request::READS {
        assert_eq!(
            Request::read_for(request.reply_command()),
            Some(request),
            "{request:?}"
        );
    }
    // Notifications are the GET command with 0x0080 set.
    assert_eq!(Request::read_for(0x0683), Some(Request::BatteryLevel));
    assert_eq!(Request::read_for(0x1082), Some(Request::EqBands));
    // Replies to sets, and commands we do not read, map to nothing.
    assert_eq!(Request::read_for(0x1b04), None);
    assert_eq!(Request::read_for(0x1100), None);
}

#[test]
fn every_write_reads_back_its_own_setting() {
    // derived-upstream: senhBudsConfig.js:31-209 (each `*_SET` command and the `*_GET` that
    // reads the same value), c7d169b
    let cases = [
        (Write::Anc(true), 0x1a05),
        (Write::Adaptive(true), 0x1a01),
        (Write::AntiWind(AntiWind::Max), 0x1a01),
        (Write::NoiseLevel(1), 0x1a03),
        (Write::AudioMode(AudioMode::Eq), 0x0804),
        (
            Write::EqBand {
                index: 0,
                gain_tenths: 0,
            },
            0x1002,
        ),
        (Write::BassBoost(true), 0x1009),
        (Write::Crossfeed(Crossfeed::Off), 0x2e01),
        (Write::Sidetone(1), 0x0806),
        (Write::ComfortCall(true), 0x0815),
        (Write::PauseOnTransparency(true), 0x1801),
        (Write::OnHeadDetection(true), 0x0401),
        (Write::SmartPause(true), 0x080d),
        (Write::AutoAnswer(true), 0x080b),
        (Write::AutoPowerOff(AutoPowerOff::Never), 0x0601),
    ];
    for (write, get) in cases {
        let read = write.read_back();
        assert_eq!(read.command(), get, "{write:?}");
        assert!(Request::READS.contains(&read), "{write:?}");
    }
}
