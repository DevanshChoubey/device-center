//! What the vendor's app sent to three models, and that this app builds the same bytes from what the device
//! reported before. Two more models have the noise control write in two sources and no recording of that app;
//! one of them has a write by another project's program.

use super::super::eq::{
    Channel, EqBlock, EqChange, EqError, EqFormat, EqLayout, EqPreset, HearingBytes, HearingWrite,
    PRESETS,
};
use super::super::frame::{Direction, Frame, encode};
use super::super::guard::{MODE_FIELDS, Refusal, check_model, not_tried};
use super::super::messages::{
    AmbientMode, CycleSet, GestureAction, MODE_FIELD_NAMES, Message, MessageError, ModeField,
    Request, SoundModes, SoundcoreAutoPowerOff, decode,
};
use super::super::models::{
    Button, Flag, Press, SOUNDCORE_MODELS, Side, SoundcoreModel, SoundcoreModelId,
};
use super::frames_of;
use super::states::{model_of, state};

const A3936: &str = include_str!("a3936_06.43.txt");
/// Another Space A40, with 0 where the recorded one has `ff` for a curve that is not there.
const A3936_OLDER: &str = include_str!("a3936_05.33.txt");
const A3959: &str = include_str!("a3959_01.65.txt");
const A3004: &str = include_str!("a3004_05.08_app.txt");
const A3954: &str = include_str!("a3954_04.29.txt");
/// A change of the mode by another project's program, on an owner's headphones.
const A3028: &str = include_str!("a3028_05.24.txt");

fn row(suffix: u128) -> &'static SoundcoreModel {
    model_of(0x0cf1_2d31_fac3_4553_bd80_d683_2e7b_0000 | suffix).expect("recognised")
}

/// Every frame of a capture in its order: whether the app sent it, and the frame.
fn in_order(capture: &str) -> Vec<(bool, Frame)> {
    capture
        .lines()
        .filter(|line| line.starts_with(['>', '<']))
        .map(|line| {
            let sent = line.starts_with('>');
            let dir = if sent { ">" } else { "<" };
            (sent, frames_of(line, dir).remove(0))
        })
        .collect()
}

fn sent(capture: &str, command: u16) -> Vec<Vec<u8>> {
    frames_of(capture, ">")
        .into_iter()
        .filter(|f| f.command == command)
        .map(|f| f.body)
        .collect()
}

fn built(model: &SoundcoreModel, request: &Request) -> (u16, Vec<u8>) {
    let frame = request.build(model).unwrap();
    (frame.command, frame.body)
}

// observed, second hand: the captures named in the constants. Each write is built as this app does it: the block the device
// last reported, with the fields that the app changed. The wind noise byte of the Q20i (8d) goes back as 01.
#[test]
fn noise_control_writes_are_built_the_same() {
    for (suffix, capture, count) in [
        (0x3936, A3936, 7),
        (0x3959, A3959, 25),
        (0x3004, A3004, 3),
        (0x3028, A3028, 1),
    ] {
        let model = row(suffix);
        let (_, format) = model.layout.sound_modes.unwrap();
        let mut last = state(model, capture).sound_modes.unwrap();
        let mut seen = 0;
        for (sent, frame) in in_order(capture) {
            match (sent, frame.command) {
                (false, 0x0601) => last = SoundModes::decode(&frame.body, format).unwrap(),
                (true, 0x0681) => {
                    let wanted = SoundModes::decode(&frame.body, format).unwrap();
                    let mut next = SoundModes {
                        raw: last.raw,
                        ..wanted
                    };
                    // the level that adaptive noise cancelling has is the device's
                    next.adaptive_level = last.adaptive_level;
                    let request = Request::SetSoundModes(next);
                    assert_eq!(
                        built(model, &request),
                        (0x0681, frame.body),
                        "{}",
                        model.name
                    );
                    last = wanted;
                    seen += 1;
                }
                _ => {}
            }
        }
        assert_eq!(seen, count, "{}", model.name);
    }
}

// observed, second hand: the same captures. The fields that differ between the recorded noise control writes, which is the second source of
// each entry. The adaptive level of the P30i differs too (15 and 51), and this app has no setting for it.
#[test]
fn the_guard_lists_only_noise_control_fields_a_recording_changes() {
    use ModeField as F;
    let p30i = [
        F::Ambient,
        F::NcMode,
        F::ManualLevel,
        F::AdaptiveLevel,
        F::Transport,
        F::WindNoise,
    ];
    for (code, capture, expected) in [
        (0x3936, A3936, &[F::Ambient][..]),
        (0x3959, A3959, &p30i[..]),
        (0x3004, A3004, &[F::Ambient][..]),
    ] {
        let model = row(code);
        let (_, format) = model.layout.sound_modes.unwrap();
        let writes = sent(capture, 0x0681);
        let first = SoundModes::decode(&writes[0], format).unwrap();
        let mut differ = Vec::new();
        for body in &writes {
            let next = SoundModes::decode(body, format).unwrap();
            differ.extend(
                SoundModes {
                    raw: first.raw,
                    ..next
                }
                .changed(),
            );
        }
        differ.sort_by_key(|field| MODE_FIELD_NAMES.iter().position(|name| name == field));
        differ.dedup();
        assert_eq!(differ, expected, "{}", model.name);
        let listed = MODE_FIELDS.iter().find(|m| m.model == model.id).unwrap();
        assert!(
            listed.fields.iter().all(|f| differ.contains(&f.field)),
            "{}",
            model.name
        );
    }
}

/// The noise control write of each mode, from a state with this block.
fn mode_writes(model: &SoundcoreModel, block: &[u8]) -> [Vec<u8>; 3] {
    let (_, format) = model.layout.sound_modes.unwrap();
    let reported = SoundModes::decode(block, format).unwrap();
    [
        AmbientMode::NoiseCancelling,
        AmbientMode::Transparency,
        AmbientMode::Normal,
    ]
    .map(|ambient| {
        let next = SoundModes {
            ambient,
            ..reported
        };
        let frame = Request::SetSoundModes(next).frame(model).unwrap();
        assert_eq!(frame.command, 0x0681);
        frame.body
    })
}

// derived-doc: what the vendor's app 2.9.9 sent over Bluetooth to a simulated Life Q30, PairFree data/soundcore/emulator_vectors.json:285-324
// (0ebba78, read 2026-12-21): 00000000, 01000000 and 02000000, with `00 00 00` after the mode in the state. The last is the whole frame. The
// same bytes: OpenSCQ30 common/structures/sound_modes.rs:51-58, b9d2bab.
#[test]
fn the_life_q30_writes_are_those_of_the_vendors_app() {
    let q30 = row(0x3028);
    let expected = [[0, 0, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0]].map(|b| b.to_vec());
    assert_eq!(mode_writes(q30, &[0, 0, 0, 0]), expected);
    let normal = Frame {
        command: 0x0681,
        body: expected[2].clone(),
    };
    assert_eq!(
        encode(Direction::HostToDevice, &normal).unwrap(),
        [
            0x08, 0xee, 0, 0, 0, 0x06, 0x81, 0x0e, 0, 0x02, 0, 0, 0, 0x8d
        ]
    );
    // the kind of place and the rest of a real state (captures/a3028_05.19.txt: 01 01 00 00) go back as reported
    let expected = [[0, 1, 0, 0], [1, 1, 0, 0], [2, 1, 0, 0]].map(|b| b.to_vec());
    assert_eq!(mode_writes(q30, &[1, 1, 0, 0]), expected);
}

// derived-upstream: OpenSCQ30 a3953/structures.rs:36-46, b9d2bab: the mode, the level and option byte, the transparency option, the automation,
// the wind noise setting alone, the sensitivity. derived-doc: the same six bytes in PairFree PROTOCOL_RESEARCH_2026_11_13.md:103-111, 0ebba78,
// read 2026-12-21. The block is that of captures/a3953_03.23.txt; `03` is wind noise reduction on with wind heard (a3953/structures.rs:19).
#[test]
fn the_liberty_4_writes_are_those_of_two_sources() {
    let liberty = row(0x3953);
    let recorded = state(liberty, include_str!("a3953_03.23.txt"))
        .sound_modes
        .unwrap();
    assert_eq!(recorded.raw[..6], [2, 0x30, 0, 0, 1, 1]);
    for wind in [1, 3] {
        let expected = [0, 1, 2].map(|mode| vec![mode, 0x30, 0, 0, 1, 1]);
        assert_eq!(
            mode_writes(liberty, &[2, 0x30, 0, 0, wind, 1]),
            expected,
            "{wind}"
        );
    }
}

// observed, second hand: captures/a3954_04.29.txt: the vendor's app moved one slider over its eleven places, and the mode is that of the place. Ours
// are the three places that the owner set and read back (SoundcoreNext .scratch/a3954-settings/issues/04-live-acceptance.md:39-45, c1bf3e6):
// each of them is one of the recorded writes, and a mode that stays keeps its place.
#[test]
fn the_liberty_4_pro_writes_are_among_those_of_the_vendors_app() {
    let model = row(0x3954);
    let recorded = sent(A3954, 0x0681);
    assert_eq!(recorded.len(), 11);
    for body in &recorded {
        let mode = match body[1] {
            1..=5 => 1,
            6 => 2,
            _ => 0,
        };
        assert_eq!((body[0], &body[2..]), (mode, &[0, 1, 0xff][..]));
    }
    let writes = mode_writes(model, &[1, 3, 0, 1, 0xff]);
    assert_eq!(writes[0], [0, 11, 0, 1, 0xff]);
    assert_eq!(writes[1], [1, 3, 0, 1, 0xff]);
    assert_eq!(writes[2], [2, 6, 0, 1, 0xff]);
    for body in writes {
        assert!(recorded.contains(&body), "{body:02x?}");
    }
    // wind that is heard (bit 1) is not sent, and the pressure update goes back as reported
    let writes = mode_writes(model, &[2, 6, 1, 3, 0xff]);
    assert_eq!(writes[0], [0, 11, 1, 1, 0xff]);
    assert_eq!(writes[1], [1, 1, 1, 1, 0xff]);
}

// observed, second hand: SckraT/SoundcoreNext `.scratch/windows-sound-modes/issues/01-sound-mode-core.md:32-66`, c1bf3e6, read 2026-12-25: a real
// Space One Pro, firmware 04.39, Windows, 2026-11-21, took `[mode, 51, 01, 01, 00, 05]` for each mode and showed it at byte 69 of the next state.
// It reported `02 11 01 00 00 01` before. The checksum of the whole frame is the sum of the bytes before it.
#[test]
fn the_space_one_pro_writes_are_those_a_real_one_took() {
    let model = row(0x3062);
    let expected = [0, 1, 2].map(|mode| vec![mode, 0x51, 1, 1, 0, 5]);
    assert_eq!(mode_writes(model, &[2, 0x51, 1, 1, 0, 5]), expected);
    let expected = [0, 1, 2].map(|mode| vec![mode, 0x11, 1, 0, 0, 1]);
    assert_eq!(mode_writes(model, &[2, 0x11, 1, 0, 0, 1]), expected);
    let normal = Frame {
        command: 0x0681,
        body: vec![2, 0x51, 1, 1, 0, 5],
    };
    assert_eq!(
        encode(Direction::HostToDevice, &normal).unwrap(),
        [
            0x08, 0xee, 0, 0, 0, 0x06, 0x81, 0x10, 0, 0x02, 0x51, 1, 1, 0, 5, 0xe7
        ]
    );
    let recorded = state(model, include_str!("a3062_03.37.txt"));
    let block = recorded.sound_modes.unwrap().raw[..6].to_vec();
    let expected = [0, 1, 2].map(|mode| vec![mode, 0x50, 1, 1, 0, 5]);
    assert_eq!(mode_writes(model, &block), expected);
}

// observed, second hand: both states of the P30i have ff in byte 5, and every write of the vendor's app has 00. No recording has another value, so
// our rule: any other value goes back as it was reported.
#[test]
fn only_the_recorded_value_of_a_carried_byte_is_changed() {
    let (_, format) = row(0x3959).layout.sound_modes.unwrap();
    for (reported, written) in [
        (0xff, 0),
        (0, 0),
        (1, 1),
        (2, 2),
        (0x0a, 0x0a),
        (0x80, 0x80),
        (0xfe, 0xfe),
    ] {
        let block = [0, 0x55, 0, 0, 1, reported, 1];
        let next = SoundModes {
            ambient: AmbientMode::Normal,
            ..SoundModes::decode(&block, format).unwrap()
        };
        let body = Request::SetSoundModes(next)
            .frame(row(0x3959))
            .unwrap()
            .body;
        assert_eq!(body, [2, 0x55, 0, 0, 1, written, 1], "{reported:#04x}");
    }
}

// observed, second hand: the same captures. The high half of the action byte is the one of the state: it is kept.
#[test]
fn touch_control_writes_are_built_the_same() {
    for (suffix, capture, count) in [(0x3936, A3936, 2), (0x3959, A3959, 24)] {
        let model = row(suffix);
        let gestures = state(model, capture).gestures;
        let writes = sent(capture, 0x0481);
        assert_eq!(writes.len(), count, "{}", model.name);
        for body in writes {
            let [side, press, raw] = body[..] else {
                panic!("{body:?}");
            };
            let (button, reported) = gestures
                .iter()
                .find(|(b, _)| (b.side.wire(), b.press.wire()) == (side, press))
                .unwrap();
            let request = Request::SetGesture {
                button: *button,
                action: GestureAction::from_byte(raw & 0x0F),
                current_raw: reported.raw,
            };
            assert_eq!(built(model, &request), (0x0481, body), "{}", model.name);
        }
    }
}

/// The preset or the curve a recorded equalizer write sets.
fn check_equalizer(model: &SoundcoreModel, format: &EqFormat, body: &[u8]) -> Option<EqPreset> {
    let id = u16::from_le_bytes([body[0], body[1]]);
    let channel: Channel = body[2..12].try_into().unwrap();
    assert_eq!(EqFormat::body(id, &channel), body, "{id:#06x}");
    let preset = PRESETS.into_iter().find(|p| format.id_of(*p) == Some(id))?;
    let request = Request::SetEqualizerDrc(EqChange::Preset(preset));
    assert_eq!(
        built(model, &request),
        (0x0283, body.to_vec()),
        "{preset:?}"
    );
    Some(preset)
}

// observed, second hand: the same captures: every preset of the Q20i, Rock with +4 and +5 dB and Bass Booster as 7e7e
// among them, and seven of the P30i. The curves the users made have fractions of a dB, which this app does not set.
#[test]
fn short_equalizer_writes_are_built_the_same() {
    for (suffix, capture, format, presets) in [
        (0x3959, A3959, &EqFormat::ONE_CHANNEL, 7),
        (0x3004, A3004, &EqFormat::Q20I, 22),
    ] {
        let model = row(suffix);
        let mut seen = Vec::new();
        for body in sent(capture, 0x0283) {
            if let Some(preset) = check_equalizer(model, format, &body)
                && !seen.contains(&preset)
            {
                seen.push(preset);
            }
        }
        assert_eq!(seen.len(), presets, "{} {seen:?}", model.name);
    }
    let flat = Request::SetEqualizerDrc(EqChange::Custom([0; 8]));
    assert_eq!(built(row(0x3004), &flat).1, sent(A3004, 0x0283)[0]);
}

// derived-upstream: OpenSCQ30 lib/src/devices/soundcore/a3948.rs (`equalizer_with_drc_tws(common_settings_type_2())`, whose own
// curve is preset fefe; `touch_tone`; the buttons in the order left and right single, double, long), b9d2bab; PairFree
// data/soundcore/devices.json `A3948`, 67877f4. No recording of a write from an A20i.
#[test]
fn the_a3948_settings_are_sent() {
    let a20i = row(0x3948);
    for on in [false, true] {
        let frame = Request::SetFlag(Flag::TouchTone, on).frame(a20i).unwrap();
        assert_eq!((frame.command, frame.body), (0x0183, vec![u8::from(on)]));
    }
    let preset = Request::SetEqualizerDrc(EqChange::Preset(EqPreset::Piano));
    let same = preset.frame(row(0x3949)).unwrap();
    assert_eq!(preset.frame(a20i).unwrap(), same);
    let own = Request::SetEqualizerDrc(EqChange::Custom([1; 8]));
    let frame = own.frame(a20i).unwrap();
    assert_eq!(
        (frame.command, frame.body.len(), &frame.body[..2]),
        (0x0283, 22, &[0xfe, 0xfe][..])
    );
    let button = Button {
        press: Press::Double,
        side: Side::Right,
    };
    let change = Request::SetGesture {
        button,
        action: GestureAction::Next,
        current_raw: 0x36,
    };
    let frame = change.frame(a20i).unwrap();
    assert_eq!((frame.command, frame.body), (0x0481, vec![1, 0, 0x33]));
}

/// A P20i row by its service, and the R50i VI, which no service names.
fn a3949_rows() -> [&'static SoundcoreModel; 2] {
    let vi = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.id == SoundcoreModelId::R50iVi)
        .unwrap();
    [row(0x3949), vi]
}

// derived-upstream: OpenSCQ30 lib/src/devices/soundcore/a3949.rs `r50i_set_eq_matches_soundcore_app`, b9d2bab: Piano on an R50i, the
// preset, the curve and the curve after correction. PairFree data/soundcore/test_vectors.json, 67877f4, has the same case. For the R50i
// VI (no vector of its own) derived: the maker's app uses the P20i's classes for it (PairFree PROTOCOL.md:642).
#[test]
fn the_a3949_equalizer_write_is_that_of_the_vendors_app() {
    let body = vec![
        0x0e, 0x00, 0x78, 0x96, 0x96, 0x8c, 0xa0, 0xaa, 0x96, 0xa0, 0x78, 0x00, 0x77, 0x7b, 0x7a,
        0x78, 0x7b, 0x7c, 0x78, 0x7d, 0x78, 0x00,
    ];
    let request = Request::SetEqualizerDrc(EqChange::Preset(EqPreset::Piano));
    for model in a3949_rows() {
        let frame = request.frame(model).unwrap();
        assert_eq!(
            (frame.command, frame.body),
            (0x0283, body.clone()),
            "{}",
            model.name
        );
    }
}

// derived-upstream: OpenSCQ30 a3949.rs (`equalizer_with_drc_tws` with no custom preset, `gaming_mode`, `touch_tone`, the buttons in the
// order left and right single, double, long, with the presses 2, 0 and 1 and the actions without sound modes), b9d2bab; the commands
// 01 87, 01 83 and 04 81: PairFree docs/soundcore/CMM2_COMMANDS.md:22, :25 and :64, 67877f4.
#[test]
fn the_a3949_settings_are_sent() {
    for model in a3949_rows() {
        for (flag, id) in [(Flag::GamingMode, 0x0187), (Flag::TouchTone, 0x0183)] {
            for on in [false, true] {
                let frame = Request::SetFlag(flag, on).frame(model).unwrap();
                assert_eq!((frame.command, frame.body), (id, vec![u8::from(on)]));
            }
        }
        for (press, wire) in [(Press::Single, 2), (Press::Double, 0), (Press::Long, 1)] {
            for side in [Side::Left, Side::Right] {
                let button = Button { press, side };
                let set = |action| Request::SetGesture {
                    button,
                    action,
                    current_raw: 0x66,
                };
                for (action, id) in [
                    (GestureAction::VolumeUp, 0),
                    (GestureAction::VolumeDown, 1),
                    (GestureAction::Previous, 2),
                    (GestureAction::Next, 3),
                    (GestureAction::VoiceAssistant, 5),
                    (GestureAction::PlayPause, 6),
                    (GestureAction::NoAction, 0x0f),
                ] {
                    let frame = set(action).frame(model).unwrap();
                    let body = vec![side.wire(), wire, 0x60 | id];
                    assert_eq!((frame.command, frame.body), (0x0481, body), "{press:?}");
                }
                // no noise control on these earbuds
                assert!(set(GestureAction::NoiseControl).frame(model).is_err());
            }
        }
        // no custom curve, not the disputed preset, and nothing the sources do not have
        let flat = Request::SetEqualizerDrc(EqChange::Custom([0; 8]));
        assert!(flat.frame(model).is_err(), "{}", model.name);
        let rock = Request::SetEqualizerDrc(EqChange::Preset(EqPreset::Rock));
        assert!(rock.frame(model).is_err(), "{}", model.name);
        for id in [
            0x0186, 0x0281, 0x0387, 0x0681, 0x0682, 0x1082, 0x0b01, 0x017f,
        ] {
            assert!(check_model(model, id).is_err(), "{} {id:04x}", model.name);
        }
        assert!(not_tried(model), "{}", model.name);
    }
}

/// The hearing test bytes of the state in a capture.
fn hearing(capture: &str) -> HearingBytes {
    let equalizer = state(row(0x3936), capture).equalizer.unwrap();
    equalizer.hearing().unwrap()
}

fn a40_equalizer(change: EqChange, hearing: HearingBytes) -> Request {
    Request::SetEqualizerWithHearing { change, hearing }
}

// observed, second hand: a3936_06.43.txt, all seven 03 87 of the vendor's app 6.4.0 (Space A40, firmware 06.43), each from the state before it: two
// of the custom curves have a band at +6 or -6 dB, and the last is preset 0. The same request goes through the guard.
#[test]
fn the_space_a40_equalizer_writes_are_built_the_same() {
    let model = row(0x3936);
    let mut last = None;
    let mut changes = Vec::new();
    for (sent, frame) in in_order(A3936) {
        match (sent, frame.command) {
            (false, 0x0101) => {
                let Message::State(state) = decode(&frame, model).unwrap() else {
                    panic!("not a state");
                };
                last = state.equalizer.unwrap().hearing();
            }
            (true, 0x0387) => {
                let id = u16::from_le_bytes([frame.body[0], frame.body[1]]);
                let change = if id == 0xFEFE {
                    let mut bands = [0i8; 8];
                    for (band, byte) in bands.iter_mut().zip(&frame.body[4..12]) {
                        let tenths = i16::from(*byte) - 120;
                        assert_eq!(tenths % 10, 0);
                        *band = i8::try_from(tenths / 10).unwrap();
                    }
                    EqChange::Custom(bands)
                } else {
                    EqChange::Preset(EqPreset::from_id(id))
                };
                let request = a40_equalizer(change, last.unwrap());
                assert_eq!(request.frame(model).unwrap(), frame, "{change:?}");
                changes.push(change);
            }
            _ => {}
        }
    }
    let flat = EqChange::Custom([0; 8]);
    assert_eq!(
        changes,
        [
            flat,
            flat,
            EqChange::Custom([6, 0, 0, 0, 0, 0, 0, 0]),
            flat,
            EqChange::Custom([0, 0, 0, 0, 0, 0, 0, -6]),
            flat,
            EqChange::Preset(EqPreset::SoundcoreSignature),
        ]
    );
}

// our rule H2: the write has the gender, which no state reports, and only earbuds that report the bytes of a3936_06.43.txt have a recorded
// value for it. So a change of any one of the 49 bytes from the age to the genre refuses the write, and so does the state of
// a3936_05.33.txt (observed, second hand), whose curves are 0.
#[test]
fn a_hearing_test_is_never_written_over() {
    let model = row(0x3936);
    let refused = Err(MessageError::Equalizer(EqError::HearingTest));
    let pop = EqChange::Preset(EqPreset::Pop);
    let body = super::states::state_frame(A3936).body;
    let block = &body[32..103];
    let unchanged = HearingBytes::decode(&HearingWrite::SPACE_A40, block).unwrap();
    assert!(a40_equalizer(pop, unchanged).frame(model).is_ok());
    for at in 22..71 {
        let mut other = block.to_vec();
        other[at] ^= 0x01;
        let hearing = HearingBytes::decode(&HearingWrite::SPACE_A40, &other).unwrap();
        assert_eq!(a40_equalizer(pop, hearing).frame(model), refused, "{at}");
    }
    assert_eq!(
        HearingBytes::decode(&HearingWrite::SPACE_A40, &block[..70]),
        None
    );
    let older = hearing(A3936_OLDER);
    assert_eq!(a40_equalizer(pop, older).frame(model), refused);
    // the bytes are a test result, so they are not printed
    assert_eq!(format!("{older:?}"), "HearingBytes { untested: false, .. }");
}

// derived-doc: PairFree docs/UPSTREAM.md:30, 0ebba78: the table of the vendor's app 3.3.0 for the A3936 ends Rock in +3 and +3 dB, and
// OpenSCQ30's for it (a3936.rs:50, common_settings_type_2, b9d2bab) in +4 and +5 dB. The other 21 agree.
#[test]
fn the_space_a40_takes_every_preset_but_the_disputed_one() {
    let hearing = hearing(A3936);
    for preset in PRESETS {
        let result = a40_equalizer(EqChange::Preset(preset), hearing).frame(row(0x3936));
        assert_eq!(result.is_err(), preset == EqPreset::Rock, "{preset:?}");
    }
}

const WRITES: [&HearingWrite; 5] = [
    &HearingWrite::SPACE_A40,
    &HearingWrite::LIBERTY_4_PRO,
    &HearingWrite::R60I_NC,
    &HearingWrite::SPACE_ONE_PRO,
    &HearingWrite::SPACE_ONE,
];

// Six arrangements share 03 87 (93 bytes on the Liberty 4 NC, 92 on the Space A40, 114 and 53 on the others), so no model takes another's.
#[test]
fn an_equalizer_write_of_another_model_is_refused() {
    let what = "equalizer";
    let block = EqBlock::decode(&super::states::state_frame(A3936).body[32..103]).unwrap();
    assert_eq!(
        Request::SetEqualizer(Box::new(block)).frame(row(0x3936)),
        Err(MessageError::NotOnModel { what })
    );
    // five models have a write that carries HearID, each with its own bytes
    for write in WRITES {
        let request = a40_equalizer(
            EqChange::Preset(EqPreset::Pop),
            HearingBytes::untested(write),
        );
        let takes = |m: &&SoundcoreModel| request.frame(m).is_ok();
        let layout = |m: &SoundcoreModel| m.layout.equalizer.map(|(_, l)| l);
        let of = |m: &&SoundcoreModel| matches!(layout(m), Some(EqLayout::ShownWithHearing(_, w)) if w == write);
        let names: Vec<_> = SOUNDCORE_MODELS
            .iter()
            .filter(takes)
            .map(|m| m.name)
            .collect();
        let own: Vec<_> = SOUNDCORE_MODELS.iter().filter(of).map(|m| m.name).collect();
        assert_eq!(names, own);
        assert_eq!(own.len(), 1);
    }
}

// observed, second hand: the same captures: touch tone and gaming mode of the Space A40, and the rest of the P30i. Its app sends
// index 3 with "off" (00 03), and so does this app.
#[test]
fn the_other_writes_of_these_models_are_built_the_same() {
    let a40 = row(0x3936);
    let p30i = row(0x3959);
    for (model, capture, command) in [
        (a40, A3936, 0x0183),
        (a40, A3936, 0x0187),
        (p30i, A3959, 0x0183),
        (p30i, A3959, 0x0286),
        (p30i, A3959, 0x0187),
        (p30i, A3959, 0x1082),
    ] {
        let slot = |f: &&super::super::models::FlagSlot| u16::from_be_bytes(f.command) == command;
        let flag = model.layout.flags.iter().find(slot).unwrap().flag;
        let writes = sent(capture, command);
        assert!(writes.contains(&vec![0]) && writes.contains(&vec![1]));
        for body in writes {
            let request = Request::SetFlag(flag, body == [1]);
            assert_eq!(built(model, &request), (command, body));
        }
    }
    // the settings that the recorded writes make, in their order
    let minutes = SoundcoreAutoPowerOff::Minutes;
    let off = SoundcoreAutoPowerOff::Off;
    let expected = [minutes(10), minutes(20), minutes(30), off, minutes(30)];
    let writes = sent(A3959, 0x0186);
    assert_eq!(writes.len(), expected.len());
    for (setting, body) in expected.into_iter().zip(writes) {
        let request = Request::SetAutoPowerOff(setting);
        assert_eq!(built(p30i, &request), (0x0186, body), "{setting:?}");
    }
    let reported = state(p30i, A3959).cycle.unwrap();
    for body in sent(A3959, 0x0682) {
        let request = Request::SetCycle {
            set: CycleSet::from_byte(body[0]),
            current_raw: reported,
        };
        assert_eq!(built(p30i, &request), (0x0682, body));
    }
}

// Only OpenSCQ30 has gaming mode as a touch action, so it is shown and not set.
#[test]
fn gaming_mode_is_not_set_as_a_touch_action() {
    let request = Request::SetGesture {
        button: Button {
            press: Press::Double,
            side: Side::Left,
        },
        action: GestureAction::GamingMode,
        current_raw: 0x66,
    };
    assert!(request.build(row(0x3936)).is_err());
    // a Space A40 can have it on a touch (its action 9), so the reason is not that the model lacks it
    let reason = "not confirmed on this model yet, so Device Center does not set it";
    assert_eq!(
        request.frame(row(0x3936)),
        Err(MessageError::Refused(Refusal::Disabled { reason }))
    );
    // no source shows the action on any other model (OpenSCQ30 b9d2bab has it in a3936.rs alone), so there the model lacks it
    for model in SOUNDCORE_MODELS
        .iter()
        .filter(|m| m.name != "Space A40" && m.layout.buttons.is_some())
    {
        let what = "gaming mode as a touch control";
        assert_eq!(
            request.build(model),
            Err(MessageError::NotOnModel { what }),
            "{}",
            model.name
        );
    }
}

// our rule A1: the host list is read and not set, so what stands in its place does not speak of a setting. The one entry with two
// sources is the Liberty 4 NC's (BudsLink, c7d169b, and a recording, see `guard::SENT_IDS`).
#[test]
fn a_host_list_that_is_not_asked_for_is_not_called_a_setting() {
    let reason = "not confirmed on this model yet, so Device Center does not show it";
    assert_eq!(
        Request::GetHosts.frame(row(0x3936)),
        Err(MessageError::Refused(Refusal::NotForModel {
            id: 0x0B01,
            reason
        }))
    );
}

// observed, second hand: the same captures. A switch that the vendor's app or PairFree's changes on a model is one that the model has:
// this app changes it, or says why not, and never that the model lacks it (rule A1). The commands are those of the Liberty 4 NC's flags
// (BudsLink Liberty-4-NC.js, c7d169b) and `01 87`, gaming mode on the other models (OpenSCQ30 a3936 and a3959, b9d2bab).
#[test]
fn a_recorded_switch_is_never_called_missing() {
    const SWITCHES: [(u16, Flag); 9] = [
        (0x1086, Flag::SoundLeakCompensation),
        (0x1085, Flag::GamingMode),
        (0x0187, Flag::GamingMode),
        (0x0183, Flag::TouchTone),
        (0x0286, Flag::SurroundSound),
        (0x0181, Flag::AutoPlayPause),
        (0x018C, Flag::WearingTone),
        (0x0486, Flag::TouchLock),
        (0x1082, Flag::LowBatteryPrompt),
    ];
    let mut not_yet = Vec::new();
    for (code, capture) in [(0x3936, A3936), (0x3959, A3959), (0x3004, A3004)] {
        let model = row(code);
        for (command, flag) in SWITCHES {
            if sent(capture, command).is_empty() {
                continue;
            }
            match Request::SetFlag(flag, true).frame(model) {
                Ok(frame) => assert_eq!(frame.command, command),
                Err(MessageError::Refused(Refusal::Disabled { reason })) => {
                    not_yet.push((code, flag, reason));
                }
                Err(other) => panic!("{} {flag:?}: {other}", model.name),
            }
        }
    }
    let reason = "this app does not read or change this setting on this model yet";
    assert_eq!(not_yet, [(0x3936, Flag::SurroundSound, reason)]);
}

// derived-upstream: OpenSCQ30 a3959/packets/inbound/state_update.rs:86-88 (after the auto power off bytes, 75 and 76, the low battery
// prompt and gaming mode), b9d2bab. observed, second hand: captures/a3959_01.65.txt, whose state before the writes has 01 and 00 there: the
// vendor's app then turns the prompt off first and gaming mode on first.
#[test]
fn the_p30i_reads_the_prompt_and_gaming_mode_from_their_bytes() {
    let model = row(0x3959);
    let mut frame = frames_of(A3959, "<")
        .into_iter()
        .find(|f| f.command == 0x0101)
        .unwrap();
    assert_eq!(frame.body[77..79], [1, 0]);
    assert_eq!(sent(A3959, 0x1082), [[0], [1]]);
    assert_eq!(sent(A3959, 0x0187), [[1], [0]]);
    for (prompt, gaming) in [(1, 0), (0, 0), (1, 1), (0, 1)] {
        frame.body[77..79].copy_from_slice(&[prompt, gaming]);
        let Ok(Message::State(state)) = decode(&frame, model) else {
            panic!("not a state");
        };
        let read = |flag| state.flags.iter().find(|(f, _)| *f == flag).unwrap().1;
        assert_eq!(read(Flag::LowBatteryPrompt), prompt);
        assert_eq!(read(Flag::GamingMode), gaming);
    }
}

// Rule A1: a setting that needs a certain firmware is one that the row reads, listed once, with its reason.
#[test]
fn every_firmware_entry_is_for_a_setting_of_the_row() {
    use super::super::models::FLAG_FIRMWARE;
    for (i, entry) in FLAG_FIRMWARE.iter().enumerate() {
        let model = SOUNDCORE_MODELS.iter().find(|m| m.id == entry.model);
        let flags = model.unwrap().layout.flags;
        assert!(flags.iter().any(|slot| slot.flag == entry.flag));
        assert!(!entry.ranges.is_empty() && !entry.sources.is_empty());
        assert_ne!(entry.outside, "");
        let key = (entry.model, entry.flag);
        let mut rest = FLAG_FIRMWARE.iter().skip(i + 1);
        assert!(rest.all(|o| (o.model, o.flag) != key));
    }
}
