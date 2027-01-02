//! Tests of the Soundcore wire guard: the lists, and that both encode paths obey them.

use super::*;
use crate::soundcore::eq::{EqBlock, EqChange, PRESETS, apply};
use crate::soundcore::frame::{Direction, Frame, FrameError, encode};
use crate::soundcore::messages::{
    AmbientMode, CycleSet, GestureAction, MODE_FIELD_NAMES, MessageError, ModeField, ModesFormat,
    NcMode, SoundModes, SoundcoreAutoPowerOff, TransparencyMode, TransportMode,
};
use crate::soundcore::models::{Button, Press, SOUNDCORE_MODELS, Side};

fn frame(command: u16) -> Frame {
    Frame {
        command,
        body: Vec::new(),
    }
}

fn every_sent_id() -> impl Iterator<Item = &'static SentId> {
    SENT_IDS.iter().chain(OTHER_SENT_IDS)
}

// Rule H2: every id we send has a second source besides BudsLink that gives the same id: a pinned
// file and line with the date it was read.
#[test]
fn every_sent_id_has_a_second_source_that_agrees() {
    for s in every_sent_id() {
        let label = format!("{:#06x} {}", s.id, s.budslink);
        assert!(!s.budslink.is_empty(), "{label}");
        assert!(s.second.agrees_id(s.id), "{label}");
        let Source::Command {
            name, url, date, ..
        } = s.second
        else {
            panic!("{label}: no second source with a pinned line");
        };
        assert!(!name.is_empty(), "{label}");
        assert!(url.starts_with("https://") && url.contains("/blob/"));
        assert!(url.contains("#L") && !url.contains("BudsLink"), "{label}");
        // 02 81 is the one that was added later, with a list of its own for its second source
        let read = if s.id == 0x0281 {
            "2026-12-25"
        } else {
            "2026-12-05"
        };
        assert_eq!(date, read, "{label}");
    }
}

#[test]
fn encode_sends_only_the_listed_ids() {
    for id in 0..=u16::MAX {
        let sent = every_sent_id().any(|s| s.id == id);
        let result = encode(Direction::HostToDevice, &frame(id));
        assert_eq!(result.is_ok(), sent, "{id:#06x}");
    }
}

#[test]
fn no_id_is_on_both_lists_and_each_is_listed_once() {
    for (i, s) in every_sent_id().enumerate() {
        assert!(every_sent_id().skip(i + 1).all(|o| o.id != s.id));
        assert!(
            !NEVER_SENT
                .iter()
                .any(|n| (n.first..=n.last).contains(&s.id))
        );
    }
    for n in NEVER_SENT {
        assert!(n.first <= n.last && !n.name.is_empty() && !n.what.is_empty());
    }
}

// derived-doc: PairFree CMM2_COMMANDS.md at 46e760b (setPowerOff 01 8f, setSoundQuality 01 ff,
// deleteUserData 05 81, delMacDeviceFromHistory 0b 83, setFindDevice 10 89, setHearProtectMaxValue
// 20 82). Typed out, so a change to the list cannot move with the test.
#[test]
fn dangerous_commands_are_refused_by_name() {
    for id in [0x018F, 0x01FF, 0x0581, 0x0B83, 0x1089, 0x2082] {
        assert!(
            matches!(
                encode(Direction::HostToDevice, &frame(id)),
                Err(FrameError::Refused(Refusal::NeverSent { .. }))
            ),
            "{id:#06x}"
        );
    }
    assert_eq!(check(0x0105), Err(Refusal::NotListed { id: 0x0105 }));
}

// derived-doc: the Liberty 5 Pro's state and sound mode bytes differ from the ones we have
// (docs/soundcore-id-audit.md), so it gets nothing, reads included.
#[test]
fn the_liberty_5_pro_is_sent_nothing() {
    for model in &SOUNDCORE_MODELS {
        let pro = model.id == SoundcoreModelId::Liberty5Pro;
        assert_eq!(model_off(model).is_some(), pro);
        for request in [Request::GetState, Request::GetLdac, Request::GetHosts] {
            let refused = matches!(
                request.frame(model),
                Err(MessageError::Refused(Refusal::Disabled { .. }))
            );
            assert_eq!(refused, pro, "{} {request:?}", model.name);
        }
    }
}

// derived-doc: Rock ends in +3, +3 dB in the vendor's app and +4, +5 dB in BudsLink
// (docs/soundcore-id-audit.md). The other 21 presets agree.
#[test]
fn only_the_disputed_preset_is_refused() {
    let model = SOUNDCORE_MODELS.first().unwrap();
    let mut bytes = [0x78u8; 71];
    bytes[..2].copy_from_slice(&[0, 0]);
    let block = EqBlock::decode(&bytes).unwrap();
    for preset in PRESETS {
        let next = apply(&block, EqChange::Preset(preset)).unwrap();
        let result = Request::SetEqualizer(Box::new(next)).frame(model);
        assert_eq!(result.is_err(), preset == EqPreset::Rock, "{preset:?}");
    }
}

// observed, second hand: captures/a3004_05.08_app.txt has Rock with +4 and +5 dB, so it is not disputed for the Q20i. For the P30i no
// recording has it.
#[test]
fn the_disputed_preset_is_sent_where_a_recording_has_it() {
    for (id, sent) in [
        (SoundcoreModelId::Q20i, true),
        (SoundcoreModelId::P30i, false),
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        let rock = Request::SetEqualizerDrc(EqChange::Preset(EqPreset::Rock));
        assert_eq!(rock.frame(model).is_ok(), sent, "{}", model.name);
        let pop = Request::SetEqualizerDrc(EqChange::Preset(EqPreset::Pop));
        assert!(pop.frame(model).is_ok(), "{}", model.name);
    }
}

// observed, second hand: captures/a3959_01.65.txt has 00 03 for "off" on the P30i, sent after index 2 was set. derived-upstream: OpenSCQ30
// keeps the index of the state (common/modules/auto_power_off/setting_handler.rs:107, b9d2bab), and BudsLink sends 00 00 to a
// Liberty 4 NC (soundcoreSocket.js setAutoPowerOff :261-266, c7d169b). So 00 00, which neither source of the P30i has, does not go to it (rule H2).
#[test]
fn power_off_off_has_the_bytes_of_the_model() {
    for (id, body) in [
        (SoundcoreModelId::P30i, [0, 3]),
        (SoundcoreModelId::Liberty4Nc, [0, 0]),
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        let set = |v| Request::SetAutoPowerOff(v).frame(model);
        let frame = set(SoundcoreAutoPowerOff::Off).unwrap();
        assert_eq!((frame.command, &frame.body[..]), (0x0186, &body[..]));
        assert!(
            set(SoundcoreAutoPowerOff::Minutes(30)).is_ok(),
            "{}",
            model.name
        );
    }
}

// observed, second hand: captures/a3959_01.65.txt sets 10, 20 and 30 minutes (01 00 to 01 02) and never 60. OpenSCQ30 has 60 as index 3
// (a3959.rs:53, b9d2bab), which the vendor's app sends with "off" (00 03).
#[test]
fn an_unrecorded_power_off_time_is_not_sent() {
    let reason = "not confirmed on this model yet, so Device Center does not set it";
    let set = |id, minutes| {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Minutes(minutes)).frame(model)
    };
    for minutes in [10, 20, 30] {
        assert!(set(SoundcoreModelId::P30i, minutes).is_ok(), "{minutes}");
    }
    assert_eq!(
        set(SoundcoreModelId::P30i, 60),
        Err(MessageError::Refused(Refusal::Disabled { reason }))
    );
    assert!(set(SoundcoreModelId::Liberty4Nc, 60).is_ok());
}

// derived-upstream: OpenSCQ30 a3936.rs:104, :114 and :124 with the lists of common/modules/button_configuration.rs, b9d2bab: a single tap of the
// Space A40 has volume, track and play, and the other taps noise control and voice assistant too. observed, second hand:
// captures/a3959_01.65.txt has all seven of the shared ids.
#[test]
fn an_action_no_source_has_for_a_tap_is_not_sent() {
    use GestureAction as A;
    let reason = "not confirmed on this model yet, so Device Center does not set it";
    for (id, press, action, sent) in [
        (
            SoundcoreModelId::SpaceA40,
            Press::Single,
            A::NoiseControl,
            false,
        ),
        (
            SoundcoreModelId::SpaceA40,
            Press::Single,
            A::VoiceAssistant,
            false,
        ),
        (SoundcoreModelId::SpaceA40, Press::Single, A::VolumeUp, true),
        (
            SoundcoreModelId::SpaceA40,
            Press::Single,
            A::VolumeDown,
            true,
        ),
        (SoundcoreModelId::SpaceA40, Press::Single, A::Previous, true),
        (SoundcoreModelId::SpaceA40, Press::Single, A::Next, true),
        (
            SoundcoreModelId::SpaceA40,
            Press::Single,
            A::PlayPause,
            true,
        ),
        (
            SoundcoreModelId::SpaceA40,
            Press::Double,
            A::NoiseControl,
            true,
        ),
        (
            SoundcoreModelId::SpaceA40,
            Press::Long,
            A::VoiceAssistant,
            true,
        ),
        (SoundcoreModelId::P30i, Press::Single, A::NoiseControl, true),
        (
            SoundcoreModelId::P30i,
            Press::Single,
            A::VoiceAssistant,
            true,
        ),
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        for side in [Side::Left, Side::Right] {
            let button = Button { press, side };
            let request = Request::SetGesture {
                button,
                action,
                current_raw: 0x11,
            };
            let result = request.frame(model);
            let label = format!("{} {press:?} {action:?}", model.name);
            assert_eq!(result.is_ok(), sent, "{label}");
            if !sent {
                let refused = Err(MessageError::Refused(Refusal::Disabled { reason }));
                assert_eq!(result, refused, "{label}");
            }
        }
    }
}

/// Every field, with whether a request that changes it is sent.
fn fields_sent(model: &SoundcoreModel, transport: TransportMode) -> Vec<ModeField> {
    let (_, format) = model.layout.sound_modes.unwrap();
    let reported = SoundModes::decode(&[0, 0x10, 0, 0, 0, 0, 0], format).unwrap();
    let mut sent = Vec::new();
    for field in MODE_FIELD_NAMES {
        let mut next = reported;
        match field {
            ModeField::Ambient => next.ambient = AmbientMode::Transparency,
            ModeField::NcMode => next.nc_mode = Some(NcMode::Adaptive),
            ModeField::ManualLevel => next.manual_level = Some(3),
            ModeField::AdaptiveLevel => next.adaptive_level = Some(2),
            ModeField::Transparency => next.transparency = Some(TransparencyMode::Vocal),
            ModeField::Transport => next.transport = Some(transport),
            ModeField::WindNoise => next.wind_noise = Some(true),
            ModeField::EnvironmentDetection => next.environment_detection = Some(true),
        }
        let result = Request::SetSoundModes(next).frame(model);
        if result.is_ok() {
            sent.push(field);
        } else if format.has(field) {
            let reason = ONE_SOURCE;
            assert_eq!(
                result,
                Err(MessageError::Refused(Refusal::Disabled { reason })),
                "{} {field:?}",
                model.name
            );
            assert_eq!(mode_field_off(model, field), Some(reason));
        } else {
            assert!(matches!(result, Err(MessageError::NotOnModel { .. })));
        }
    }
    sent
}

// Rule H2, per field of the sound modes block: the fields that OpenSCQ30 and a second source of its own both have for the model
// (docs/soundcore-id-audit.md, "Settings that can be changed"), written out here. observed, second hand: the recordings of the Space A40 and
// the Q20i change the ambient mode only, the P30i's changes five fields.
#[test]
fn a_noise_control_field_needs_two_sources_of_its_own() {
    let row = |id| SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
    let only_mode = [ModeField::Ambient];
    for id in [SoundcoreModelId::SpaceA40, SoundcoreModelId::Q20i] {
        assert_eq!(fields_sent(row(id), TransportMode::Outdoor), only_mode);
    }
    assert_eq!(
        fields_sent(row(SoundcoreModelId::P30i), TransportMode::Outdoor),
        [
            ModeField::Ambient,
            ModeField::NcMode,
            ModeField::ManualLevel,
            ModeField::Transport,
            ModeField::WindNoise
        ]
    );
    let liberty = fields_sent(row(SoundcoreModelId::Liberty4Nc), TransportMode::Train);
    assert_eq!(liberty, MODE_FIELD_NAMES);
}

// Rule H2: each listed field has two sources, is in the model's format, and belongs to a model that is listed for the command.
#[test]
fn every_noise_control_field_entry_is_complete() {
    for m in MODE_FIELDS {
        let model = SOUNDCORE_MODELS.iter().find(|r| r.id == m.model).unwrap();
        let (_, format) = model.layout.sound_modes.unwrap();
        assert!(check_model(model, 0x0681).is_ok(), "{}", model.name);
        for (i, f) in m.fields.iter().enumerate() {
            assert!(format.has(f.field) && !f.first.is_empty());
            assert!(m.fields.iter().skip(i + 1).all(|o| o.field != f.field));
            let written = "crates/dc-protocol/src/soundcore/captures/";
            match f.second {
                Source::Observed { capture } => assert!(capture.starts_with(written)),
                // no recording of the write: a pinned line of a source that is not OpenSCQ30, and the values a write carries back
                Source::Command {
                    name, url, date, ..
                } => {
                    assert!(
                        f.second.agrees_id(0x0681) && !name.is_empty(),
                        "{}",
                        model.name
                    );
                    let mut pins = pinned(model).iter();
                    assert!(
                        pins.any(|(pin, read)| url.contains(pin) && date == *read),
                        "{} {url}",
                        model.name
                    );
                    assert!(url.contains("#L") && !url.contains("OpenSCQ30"));
                    assert!(!m.carried.is_empty(), "{}", model.name);
                }
                Source::GalaxyBudsClient { .. }
                | Source::Gadgetbridge { .. }
                | Source::DerivedDoc { .. } => panic!("{} {:?}", model.name, f.field),
            }
        }
        assert!(m.carried.iter().all(|c| (1..format.len).contains(&c.at)));
    }
}

/// The commits, each with the day it was read, that the second sources of a model without a recording of a write are at. Which kind of source each is,
/// and that it does not copy the first, is in `docs/soundcore-id-audit.md`.
fn pinned(model: &SoundcoreModel) -> &'static [(&'static str, &'static str)] {
    let entry = PINNED.iter().find(|(id, _)| *id == model.id);
    entry.map_or(&[], |(_, pins)| *pins)
}

/// The commit in the address, and the day.
type Pins = &'static [(&'static str, &'static str)];

/// The entries of [`pinned`].
const PINNED: &[(SoundcoreModelId, Pins)] = &[
    (
        SoundcoreModelId::A30i,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2027-01-02",
        )],
    ),
    (
        SoundcoreModelId::LifeQ20Plus,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2027-01-02",
        )],
    ),
    (
        SoundcoreModelId::P31i,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2027-01-01",
        )],
    ),
    (
        SoundcoreModelId::LifeTune,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeQ35,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeTunePro,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LibertyAir2Pro,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeDot2Nc,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeA2Nc,
        &[(
            "/blob/67877f47ebce79ce2893799384f36ee48eb0e36e/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::SpaceOnePro,
        &[(
            "/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::Liberty4Pro,
        &[(
            "/SckraT/SoundcoreNext/blob/c1bf3e6881d2806972bf1fbe7f52fd5589997462/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::Liberty5,
        &[(
            "/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::Space2,
        &[(
            "/ncr/omarchy-headphones/blob/beb14a25716bac4aa62151943801deb31547f534/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::SpaceQ45,
        &[(
            "/gmallios/SoundcoreManager/blob/131ac405a1a372c689e6952e3b1b11f89ba4e54d/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::SpaceOne,
        &[(
            "/ikramulkayes/HeadphoneCatalyst/blob/943c2291c459e39fc9df7b66ab69d03ccec33cc0/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::Liberty3Pro,
        &[(
            "/pschmitt/Gadgetbridge/blob/a96c48882117e5b9414ba6f3fc9c529e21ae6d0a/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::R60iNc,
        &[(
            "/dewly-justice/r60i-control/blob/2719f545a38da2f404419005990aa67d303da508/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeP3,
        &[(
            "/binoverfl0w/SoundCoreLifeP3/blob/1709b0ba5f1b6990bde59e6ff405953e831c51e1/",
            "2026-12-25",
        )],
    ),
    (
        SoundcoreModelId::LifeQ30,
        &[
            (
                "/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
                "2026-12-21",
            ),
            (
                "/DamienStaebler/SoundcoreDesktop/blob/afbcb0c1585dd132e20c5410030c30ef5b3047b1/",
                "2026-12-25",
            ),
        ],
    ),
    (
        SoundcoreModelId::Liberty4,
        &[(
            "/blob/0ebba7871fb916dfbd3cf61c94c54fe7cfde4951/",
            "2026-12-21",
        )],
    ),
];

/// Models whose noise control has two sources and no recording of the vendor's app, with the block of a recorded state
/// (`captures/a3953_03.23.txt`, `a3028_04.33.txt`, `a3062_03.37.txt`, `a3954_04.29.txt`).
fn without_a_recording() -> [(&'static SoundcoreModel, Vec<u8>); 4] {
    let row = |id| SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
    [
        (row(SoundcoreModelId::Liberty4), vec![2, 0x30, 0, 0, 1, 1]),
        (row(SoundcoreModelId::LifeQ30), vec![0, 0, 0, 0]),
        (
            row(SoundcoreModelId::SpaceOnePro),
            vec![1, 0x50, 1, 1, 0, 5],
        ),
        (row(SoundcoreModelId::Liberty4Pro), vec![0, 11, 0, 1, 0xff]),
    ]
}

const MODE_ALONE: &str =
    "the noise control mode is the only setting of this model that this app changes yet";

/// The models of which two sources agree on the noise control mode and on nothing else that is written, with the block of a recorded state
/// (`captures/a3040_06.34.txt`, `d1402_02.59.txt`).
fn mode_alone() -> [(&'static SoundcoreModel, Vec<u8>); 2] {
    let row = |id| SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
    [
        (row(SoundcoreModelId::SpaceQ45), vec![0, 0x50, 1, 0, 0, 5]),
        (row(SoundcoreModelId::Space2), vec![0, 0x5f, 0xff, 0, 0, 1]),
    ]
}

// Rules H2 and H3: two sources agree on the mode of these two and on no other change, so the mode is all they take, and every other command says so.
#[test]
fn a_model_with_two_sources_for_the_mode_takes_the_mode_alone() {
    let reason = MODE_ALONE;
    for (model, block) in mode_alone() {
        assert_eq!(mode_only(model), Some(reason), "{}", model.name);
        assert_eq!(read_only(model), None, "{}", model.name);
        for s in every_sent_id().filter(|s| s.id & 0x80 != 0 && s.id != 0x0681) {
            let id = s.id;
            let refused = Err(Refusal::NotForModel { id, reason });
            assert_eq!(check_model(model, id), refused, "{} {id:#06x}", model.name);
        }
        let (_, format) = model.layout.sound_modes.unwrap();
        for field in MODE_FIELD_NAMES {
            let closed = format.has(field) && field != ModeField::Ambient;
            assert_eq!(mode_field_off(model, field).is_some(), closed, "{field:?}");
        }
        assert_mode_is_taken(model, &block);
    }
    for (model, block) in without_a_recording() {
        assert_mode_is_taken(model, &block);
    }
    for id in [
        SoundcoreModelId::Liberty4,
        SoundcoreModelId::Liberty4Nc,
        SoundcoreModelId::SpaceA40,
        SoundcoreModelId::P30i,
        SoundcoreModelId::Q20i,
        SoundcoreModelId::LifeTune,
        SoundcoreModelId::Liberty5Pro,
        SoundcoreModelId::Liberty5,
        SoundcoreModelId::Liberty4Pro,
        SoundcoreModelId::LifeQ30,
        SoundcoreModelId::SpaceOnePro,
        SoundcoreModelId::SpaceOne,
        SoundcoreModelId::P31i,
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        assert_eq!(mode_only(model), None, "{}", model.name);
    }
}

fn assert_mode_is_taken(model: &SoundcoreModel, block: &[u8]) {
    let (_, format) = model.layout.sound_modes.unwrap();
    let reported = SoundModes::decode(block, format).unwrap();
    for ambient in [
        AmbientMode::NoiseCancelling,
        AmbientMode::Transparency,
        AmbientMode::Normal,
    ] {
        let set = Request::SetSoundModes(SoundModes {
            ambient,
            ..reported
        });
        assert!(set.frame(model).is_ok(), "{} {ambient:?}", model.name);
    }
}

/// A model, a recorded block of its noise control, the parts with two sources and those without, but for the mode.
type Parts = (
    SoundcoreModelId,
    &'static [u8],
    &'static [ModeField],
    &'static [ModeField],
);

use ModeField as F;

const PARTS: [Parts; 11] = [
    (
        SoundcoreModelId::Liberty4,
        &[2, 0x30, 0, 0, 1, 1],
        &[F::WindNoise],
        &[],
    ),
    (
        SoundcoreModelId::LifeQ30,
        &[0, 0, 0, 0],
        &[F::NcMode],
        &[F::ManualLevel, F::Transparency],
    ),
    (
        SoundcoreModelId::SpaceOnePro,
        &[1, 0x50, 1, 1, 0, 5],
        &[],
        &[F::NcMode, F::ManualLevel, F::WindNoise],
    ),
    (
        SoundcoreModelId::Liberty4Pro,
        &[0, 11, 0, 1, 0xff],
        &[F::WindNoise],
        &[],
    ),
    (
        SoundcoreModelId::Space2,
        &[0, 0x5f, 0xff, 0, 0, 1],
        &[],
        &[F::ManualLevel],
    ),
    (
        SoundcoreModelId::SpaceQ45,
        &[0, 0x50, 1, 0, 0, 5],
        &[],
        &[F::NcMode, F::ManualLevel, F::WindNoise],
    ),
    (
        SoundcoreModelId::SpaceOne,
        &[0, 0x50, 0, 0, 1, 5],
        &[F::NcMode, F::ManualLevel],
        &[F::WindNoise],
    ),
    (
        SoundcoreModelId::Liberty5,
        &[0, 0x50, 0, 0, 0, 0, 0],
        &[],
        &[
            F::NcMode,
            F::ManualLevel,
            F::Transparency,
            F::Transport,
            F::WindNoise,
        ],
    ),
    (
        SoundcoreModelId::Liberty3Pro,
        &[2, 0x30, 0, 0, 1, 1],
        &[F::NcMode, F::ManualLevel, F::Transparency, F::WindNoise],
        &[],
    ),
    (
        SoundcoreModelId::R60iNc,
        &[0, 0x50, 0, 0, 0, 0, 0, 0],
        &[
            F::NcMode,
            F::ManualLevel,
            F::Transparency,
            F::Transport,
            F::WindNoise,
        ],
        &[],
    ),
    (
        SoundcoreModelId::LifeP3,
        &[2, 1, 0, 0],
        &[F::NcMode, F::Transparency],
        &[],
    ),
];

/// `reported` with another value of this part.
fn with_another(reported: SoundModes, field: ModeField) -> SoundModes {
    let format = reported.format;
    let mut next = reported;
    match field {
        F::NcMode => {
            let kinds = format.nc_mode.map_or(&[][..], |(_, names)| names);
            let other = kinds.iter().rev().map(|(_, kind)| *kind);
            // the last one that is not reported, but not the kind of the Life Q30 with a level of its own
            next.nc_mode = other.into_iter().find(|kind| {
                Some(*kind) != reported.nc_mode && (kinds.len() < 4 || *kind != NcMode::Manual)
            });
        }
        F::ManualLevel => next.manual_level = Some(2),
        F::Transparency => next.transparency = Some(TransparencyMode::Vocal),
        F::Transport => {
            let last = format.transport.and_then(|(_, names)| names.last());
            next.transport = last.map(|(_, place)| *place);
        }
        F::WindNoise => next.wind_noise = reported.wind_noise.map(|on| !on),
        F::Ambient | F::AdaptiveLevel | F::EnvironmentDetection => panic!("{field:?}"),
    }
    next
}

// Rules H2 and H3: the same command carries more than the mode; a part that one source alone has, or on which two disagree, goes back as it was.
#[test]
fn the_parts_without_two_sources_stay_closed() {
    let row = |id| SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
    for (id, block, open, closed) in PARTS {
        let model = row(id);
        let (_, format) = model.layout.sound_modes.unwrap();
        let reported = SoundModes::decode(block, format).unwrap();
        for field in open {
            let next = with_another(reported, *field);
            assert_eq!(next.changed(), [*field], "{}", model.name);
            let sent = Request::SetSoundModes(next).frame(model);
            assert!(sent.is_ok(), "{} {field:?}", model.name);
        }
        for field in closed {
            let next = with_another(reported, *field);
            assert_eq!(next.changed(), [*field], "{}", model.name);
            let reason = mode_only(model).unwrap_or(ONE_SOURCE);
            assert_eq!(
                Request::SetSoundModes(next).frame(model),
                Err(MessageError::Refused(Refusal::Disabled { reason })),
                "{} {field:?}",
                model.name
            );
        }
    }
    // the Sport X20 has two sources that differ on the length of the block, so it takes none of it
    let x20 = row(SoundcoreModelId::SportX20);
    assert!(check_model(x20, 0x0681).is_err() && read_only(x20).is_none());
}

// derived-upstream: the values OpenSCQ30 sends in the bytes a write carries back (a3953/structures.rs:36-46, the level 1 to 6 and the
// transparency option 0 to 2; common/structures/sound_modes.rs:67-98, the kind 0 to 3, the transparency 0 and 1, the level 0 to 10 or 255),
// b9d2bab. derived-doc: PairFree has the same limits, but for a transparency kind of 2 on the Life Q30
// (PROTOCOL_RESEARCH_2026_11_13.md:103-114 and PROTOCOL.md:402-409, 0ebba78, read 2026-12-21). Another value is one no source would send back.
// The Space One Pro: OpenSCQ30 a3062/structures.rs:42-53 and :121-164.
#[test]
fn a_block_with_a_value_no_source_sends_is_not_written() {
    let reason = "this device reports a noise control value that Device Center does not know, so it does not change its noise control";
    let [
        (liberty, first),
        (q30, second),
        (one_pro, third),
        (four_pro, fifth),
    ] = without_a_recording();
    for (model, block, at, known, unknown) in [
        (
            liberty,
            &first,
            1,
            vec![0x10, 0x30, 0x6f],
            vec![0, 0x0f, 0x70, 0xff],
        ),
        (liberty, &first, 2, vec![0, 2], vec![3, 0xff]),
        (q30, &second, 1, vec![0, 3], vec![4, 0xff]),
        (q30, &second, 2, vec![0, 1], vec![2, 0xff]),
        (q30, &second, 3, vec![0, 10, 0xff], vec![11, 0xfe]),
        (
            one_pro,
            &third,
            1,
            vec![0x10, 0x11, 0x50, 0x51, 0x55],
            vec![0, 0x05, 0x16, 0x60, 0xff],
        ),
        (one_pro, &third, 2, vec![1], vec![0, 2, 0xff]),
        (one_pro, &third, 3, vec![0, 1], vec![2, 0xff]),
        (one_pro, &third, 4, vec![0, 1], vec![2, 0xff]),
        (one_pro, &third, 5, vec![1, 5], vec![0, 6, 0xff]),
        (four_pro, &fifth, 2, vec![0, 1], vec![2, 0xff]),
        (four_pro, &fifth, 4, vec![0xff], vec![0, 1]),
    ] {
        let (_, format) = model.layout.sound_modes.unwrap();
        let write = |value: u8| {
            let mut block = block.clone();
            block[at] = value;
            let next = SoundModes {
                ambient: AmbientMode::Transparency,
                ..SoundModes::decode(&block, format).unwrap()
            };
            Request::SetSoundModes(next).frame(model)
        };
        for value in known {
            assert_eq!(write(value).unwrap().body[at], value, "{}", model.name);
        }
        for value in unknown {
            assert_eq!(
                write(value),
                Err(MessageError::Refused(Refusal::Disabled { reason })),
                "{} byte {at}: {value:#04x}",
                model.name
            );
        }
    }
}

// observed, second hand: 13 is the place a real Liberty 4 Pro reported in airplane mode (SoundcoreNext README.md:39, c1bf3e6). It is on no scale,
// so nothing is changed then, and neither with 0 or 12.
#[test]
fn a_liberty_4_pro_in_airplane_mode_is_left_alone() {
    let [.., (model, _)] = without_a_recording();
    for (place, taken) in [
        (0, false),
        (1, true),
        (6, true),
        (11, true),
        (12, false),
        (13, false),
    ] {
        let reported = [2, place, 0, 1, 0xff];
        let next = SoundModes {
            ambient: AmbientMode::NoiseCancelling,
            ..SoundModes::decode(&reported, &ModesFormat::LIBERTY_4_PRO).unwrap()
        };
        assert_eq!(
            Request::SetSoundModes(next).frame(model).is_ok(),
            taken,
            "{place}"
        );
    }
}

// observed, second hand: captures/a3936_06.43.txt has the equalizer write of the vendor's app (03 87, 92 bytes), and
// OpenSCQ30 has it too (common/packet/outbound/set_equalizer_and_custom_hear_id.rs, b9d2bab). So the reason is not a missing source.
#[test]
fn a_command_that_is_not_built_has_its_own_reason() {
    for entry in NOT_BUILT {
        let model = SOUNDCORE_MODELS
            .iter()
            .find(|m| m.id == entry.model)
            .unwrap();
        assert_ne!(entry.others, "");
        let (id, reason) = (entry.id, entry.reason);
        assert_eq!(
            check_model(model, id),
            Err(Refusal::NotForModel { id, reason })
        );
    }
    let a40 = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::SpaceA40)
        .unwrap();
    let Err(Refusal::NotForModel { reason, .. }) = check_model(a40, 0x0283) else {
        panic!("02 83 is not refused");
    };
    assert!(!reason.contains("sources"), "{reason}");
    // the write with those two sources is built now (captures/writes.rs), so it is listed
    assert_eq!(check_model(a40, 0x0387), Ok(()));
}

// A request is refused when its frame is built, before a write is marked pending, or not at all.
#[test]
fn every_request_is_refused_early_or_encodes() {
    let model = SOUNDCORE_MODELS.first().unwrap();
    let sound = SoundModes::decode(&[0, 0x10, 0, 0, 0, 0, 0], &ModesFormat::LIBERTY_4_NC).unwrap();
    let mut requests = vec![
        Request::GetState,
        Request::GetLdac,
        Request::GetHosts,
        Request::SetSoundModes(sound),
        Request::SetAutoPowerOff(SoundcoreAutoPowerOff::Off),
        Request::SetGesture {
            button: model.button_order[0],
            action: GestureAction::PlayPause,
            current_raw: 0,
        },
        Request::SetCycle {
            set: CycleSet::from_byte(3),
            current_raw: 0x77,
        },
        Request::SetEqualizer(Box::new(EqBlock::decode(&[0; 71]).unwrap())),
    ];
    requests.extend(
        model
            .layout
            .flags
            .iter()
            .map(|f| Request::SetFlag(f.flag, true)),
    );
    for request in requests {
        match request.frame(model) {
            Ok(frame) => assert!(encode(Direction::HostToDevice, &frame).is_ok()),
            Err(error) => {
                assert_eq!(request, Request::SetFlag(Flag::TouchLock, true), "{error}");
            }
        }
    }
}

// Rule H1: a model the guard does not list is sent nothing, whatever the other lists say. The
// Liberty 5 Pro has no entry.
#[test]
fn a_model_without_an_entry_is_refused_every_id() {
    let pro = SOUNDCORE_MODELS.get(1).unwrap();
    assert!(MODEL_SENDS.iter().all(|m| m.model != pro.id));
    for s in every_sent_id() {
        assert!(
            matches!(
                check_model(pro, s.id),
                Err(Refusal::NotForModel { id, .. }) if id == s.id
            ),
            "{:#06x}",
            s.id
        );
    }
    assert!(read_only(pro).is_some());
    let liberty = SOUNDCORE_MODELS.first().unwrap();
    assert!(SENT_IDS.iter().all(|s| check_model(liberty, s.id).is_ok()));
    // the ids that only other models have are refused
    assert!(
        OTHER_SENT_IDS
            .iter()
            .all(|s| check_model(liberty, s.id).is_err())
    );
    assert_eq!(read_only(liberty), None);
}

// Rules A1 and H1: a row without an entry gives a reason, so a new row is silent and says so without
// being put on another list. A model that is turned off keeps its own reason.
#[test]
fn a_model_that_is_sent_nothing_says_why() {
    for model in &SOUNDCORE_MODELS {
        let listed = MODEL_SENDS.iter().any(|m| m.model == model.id);
        assert_eq!(nothing_sent(model).is_none(), listed, "{}", model.name);
        assert!(listed || Request::GetState.frame(model).is_err());
    }
    let pro = SOUNDCORE_MODELS.get(1).unwrap();
    assert_eq!(nothing_sent(pro), model_off(pro));
    let new = SoundcoreModel {
        id: SoundcoreModelId::C30i,
        ..*SOUNDCORE_MODELS.first().unwrap()
    };
    assert_eq!(
        nothing_sent(&new),
        Some("not confirmed on this model yet, so Device Center reads nothing from it")
    );
}

// Rule H6: the silence check asks for the host list, so it runs only on a model listed for it.
#[test]
fn a_silence_check_needs_the_host_list() {
    for model in SOUNDCORE_MODELS.iter().filter(|m| m.silence_check) {
        assert!(check_model(model, 0x0B01).is_ok(), "{}", model.name);
    }
}

/// Every entry whose source is the maker's own.
const OFFICIAL: [(SoundcoreModelId, u16); 38] = [
    (SoundcoreModelId::A20i, 0x0183),
    (SoundcoreModelId::A20i, 0x0283),
    (SoundcoreModelId::A20i, 0x0481),
    (SoundcoreModelId::A30i, 0x0101),
    (SoundcoreModelId::A30i, 0x0681),
    (SoundcoreModelId::Liberty2ProPlus, 0x0101),
    (SoundcoreModelId::Liberty4, 0x0481),
    (SoundcoreModelId::Liberty4, 0x0681),
    (SoundcoreModelId::LibertyAir2Pro, 0x0101),
    (SoundcoreModelId::LibertyAir2Pro, 0x0681),
    (SoundcoreModelId::Life2Neo, 0x0101),
    (SoundcoreModelId::LifeA2Nc, 0x0101),
    (SoundcoreModelId::LifeA2Nc, 0x0681),
    (SoundcoreModelId::LifeDot2Nc, 0x0101),
    (SoundcoreModelId::LifeDot2Nc, 0x0681),
    (SoundcoreModelId::LifeDot2s, 0x0101),
    (SoundcoreModelId::LifeNote3, 0x0101),
    (SoundcoreModelId::LifeNote3s, 0x0101),
    (SoundcoreModelId::LifeNoteC, 0x0101),
    (SoundcoreModelId::LifeQ20Plus, 0x0101),
    (SoundcoreModelId::LifeQ20Plus, 0x0681),
    (SoundcoreModelId::LifeQ30, 0x0681),
    (SoundcoreModelId::LifeQ35, 0x0101),
    (SoundcoreModelId::LifeQ35, 0x0681),
    (SoundcoreModelId::LifeTune, 0x0681),
    (SoundcoreModelId::LifeTunePro, 0x0101),
    (SoundcoreModelId::LifeTunePro, 0x0681),
    (SoundcoreModelId::P20i, 0x0183),
    (SoundcoreModelId::P20i, 0x0187),
    (SoundcoreModelId::P20i, 0x0283),
    (SoundcoreModelId::P20i, 0x0481),
    (SoundcoreModelId::P31i, 0x0681),
    (SoundcoreModelId::P40i, 0x1281),
    (SoundcoreModelId::R50iVi, 0x0101),
    (SoundcoreModelId::R50iVi, 0x0183),
    (SoundcoreModelId::R50iVi, 0x0187),
    (SoundcoreModelId::R50iVi, 0x0283),
    (SoundcoreModelId::R50iVi, 0x0481),
];

// Rule H2, per model: a command a model is listed for is one we send at all, is never sent to it on
// one source, and is listed once.
#[test]
fn every_entry_says_what_kind_of_source_it_has() {
    let fields = MODE_FIELDS
        .iter()
        .flat_map(|m| m.fields.iter().map(|f| (m.model, 0x0681, f.second, f.kind)));
    let sends = MODEL_SENDS.iter().flat_map(|m| {
        let list = match m.sends {
            Sends::Only(list) => list,
            Sends::EveryListedId => &[],
        };
        list.iter().map(|s| (m.model, s.id, s.second, s.kind))
    });
    let mut official = Vec::new();
    for (model, id, second, kind) in sends.chain(fields) {
        let label = format!("{model:?} {id:#06x}");
        assert!(second.agrees_id(id), "{label}");
        let recorded = matches!(second, Source::Observed { .. });
        match kind {
            SourceKind::Official { app, place } => {
                assert!(
                    app.starts_with("Soundcore ") && !place.is_empty(),
                    "{label}"
                );
                assert!(!recorded, "{label}");
                official.push((model, id));
            }
            SourceKind::Seen => {}
            SourceKind::Separate => {
                let Source::Command { url, .. } = second else {
                    panic!("{label}: no line");
                };
                // the first is OpenSCQ30's or PairFree's; the second is another project
                assert!(!recorded && !url.contains("Oppzippy"), "{label}");
            }
        }
        if let Source::Command { url, date, .. } = second {
            assert!(url.contains("/blob/") && url.contains("#L"), "{label}");
            // read when the entry was written
            assert!(
                date.starts_with("2026-12-") || date.starts_with("2027-"),
                "{label}"
            );
        }
    }
    official.sort_unstable_by_key(|(m, id)| (format!("{m:?}"), *id));
    official.dedup();
    assert_eq!(official, OFFICIAL);
}

#[test]
fn every_model_entry_has_two_sources() {
    for (i, m) in MODEL_SENDS.iter().enumerate() {
        assert!(MODEL_SENDS.iter().skip(i + 1).all(|o| o.model != m.model));
        let Sends::Only(list) = m.sends else {
            assert_eq!(m.model, SoundcoreModelId::Liberty4Nc);
            continue;
        };
        for (i, s) in list.iter().enumerate() {
            let label = format!("{:?} {:#06x}", m.model, s.id);
            assert!(check(s.id).is_ok(), "{label}");
            assert!(s.second.agrees_id(s.id) && !s.first.is_empty(), "{label}");
            assert!(list.iter().skip(i + 1).all(|o| o.id != s.id), "{label}");
        }
    }
}

// PairFree PROTOCOL.md:401-421, 67877f4: the maker's app writes the A3951 family's four-byte block.
#[test]
fn a3951_family_only_writes_documented_noise_control() {
    for id in [
        SoundcoreModelId::LifeTune,
        SoundcoreModelId::LifeQ35,
        SoundcoreModelId::LifeTunePro,
        SoundcoreModelId::LibertyAir2Pro,
        SoundcoreModelId::LifeDot2Nc,
        SoundcoreModelId::LifeA2Nc,
    ] {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == id).unwrap();
        assert!(not_tried(model), "{}", model.name);
        assert!(Request::GetState.frame(model).is_ok(), "{}", model.name);
        assert!(check_model(model, 0x0681).is_ok(), "{}", model.name);
        for id in [0x0281, 0x0283, 0x0481, 0x0483, 0x0682] {
            assert!(check_model(model, id).is_err(), "{} {id:04x}", model.name);
        }
        assert_mode_is_taken(model, &[0, 0, 0, 0]);
        assert!(carried_off(model, &[0, 0, 0, 11]).is_some());
    }
}

// rule H2: OpenSCQ30 alone names these two settings for the Life P2 Mini, and the maker's app shows only that it builds the
// A3944 with the A3948's classes, which the reading itself says does not prove equal abilities.
#[test]
fn the_life_p2_mini_is_only_read() {
    let sends = MODEL_SENDS
        .iter()
        .find(|s| s.model == SoundcoreModelId::LifeP2Mini)
        .unwrap();
    let Sends::Only(sends) = sends.sends else {
        panic!("{sends:?}");
    };
    let ids: Vec<u16> = sends.iter().map(|s| s.id).collect();
    assert_eq!(ids, [0x0101]);
}
