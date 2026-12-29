//! The settings of the newer models: what each rests on, where it is in two states real Buds3 Pro sent, and the bytes of each
//! change.

use super::super::{Message, decode};
use super::*;
use crate::galaxy::frame::Frame;
use crate::galaxy::guard;
use crate::galaxy::models::GALAXY_MODELS;

fn model(id: GalaxyModelId) -> &'static GalaxyModel {
    GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn state(id: GalaxyModelId, payload: &[u8]) -> ExtendedStatus {
    let frame = Frame {
        id: 0x61,
        payload: payload.to_vec(),
    };
    match decode(&frame, model(id)) {
        Ok(Message::ExtendedStatus(s)) => s,
        other => panic!("not a state: {other:?}"),
    }
}

/// What a session makes of a state: every switch, the touch lock, the custom ambient sound and the kept bytes.
fn beside(s: &ExtendedStatus) -> Beside {
    fn known<T>(f: Field<T>) -> Option<T> {
        match f {
            Field::Present(v) => Some(v),
            Field::Absent
            | Field::NotInRevision
            | Field::NotInLayout
            | Field::OutOfRange { .. } => None,
        }
    }
    let first = Beside::new(
        known(s.touch_lock).map(|locked| !locked),
        known(s.ambient_custom),
        s.kept,
    );
    GalaxySwitch::ALL
        .into_iter()
        .fold(first, |b, sw| b.with(sw, known(s.switches.get(sw))))
}

fn sent(id: GalaxyModelId, s: &ExtendedStatus, request: Request) -> (u8, Vec<u8>) {
    let m = model(id);
    let frame = request.beside(m, beside(s)).frame(m).unwrap();
    (frame.id, frame.payload)
}

// observed: Galaxy Buds3 Pro, firmware R630XXU0AXJ1, revision 2: Omega-Destroyer/PairFree 67877f4,
// `data/samsung/reports/SM-R630_R630XXU0AXJ1.txt` (a user's report; the colour codes are the model's).
const REVISION_2: &str = "02 08 62 63 01 00 33 56 00 04 cf 22 00 00 55 01 55 01 07 00 04 99 00 04 04 10 00 01 00 00 11 02 \
    00 00 00 00 00 00 00 00 00 00 00 14 00 00 00 00 01 02 00 00 00 00 ff 01 01 00";
// observed: the same model, firmware R630XXU0AZG2, revision 4: `data/samsung/reports/SM-R630_R630XXU0AZG2.txt`.
const REVISION_4: &str = "04 08 5f 00 00 01 10 00 00 00 ff 22 02 00 54 01 54 01 03 00 04 bb 00 03 04 10 00 01 01 00 11 02 \
    00 01 00 00 00 00 01 00 00 00 00 00 00 01 01 00 00 00 00 01 00 00 01 01 01 00 00 01 00";

const PRO: GalaxyModelId = GalaxyModelId::Buds3Pro;

#[test]
fn every_message_of_every_model_names_its_source() {
    for (model, message, basis) in BASES {
        assert_eq!(
            basis.lacks(u16::from(*message)),
            None,
            "{model:?} {message:#04x}"
        );
        assert!(guard::is_sent(*message), "{message:#04x}");
        assert!(guard::never_sent(*message).is_none(), "{message:#04x}");
    }
}

// The owner's rule H2: what one real pair took is evidence, but not enough for a change by itself.
#[test]
fn no_change_rests_on_one_real_pair_alone() {
    for (model, message, basis) in BASES {
        assert!(!matches!(basis, Basis::Seen(_)), "{model:?} {message:02X}");
    }
    // the six bytes of the Buds2 Pro are known from one project, and the others have four
    assert_eq!(basis(GalaxyModelId::Buds2Pro, id::AMBIENT_CUSTOM), None);
    for message in [id::CALLS_IN_EAR, id::CLEAR_CALLS, id::TOUCH_LOCK] {
        assert!(basis(GalaxyModelId::Buds2Pro, message).is_some());
    }
    assert_eq!(more_not_tried(GalaxyModelId::Buds2Pro), [""; 0]);
    assert_eq!(more_not_tried(GalaxyModelId::Buds2), [""; 0]);
}

#[test]
fn a_model_without_an_entry_takes_none_of_it() {
    for m in &GALAXY_MODELS {
        for switch in GalaxySwitch::ALL {
            let request = Request::SetBeside(Change::Switch(switch, true), Beside::all_known());
            assert_eq!(
                request.frame(m).is_ok(),
                switch.on_model(m.id),
                "{} {switch:?}",
                m.name
            );
            if switch.on_model(m.id) {
                assert!(
                    basis(m.id, switch.message()).is_some(),
                    "{} {switch:?}",
                    m.name
                );
            }
        }
        let curve = Request::SetCurve(GalaxyCurve([0; CURVE_BANDS]));
        assert_eq!(curve.frame(m).is_ok(), has_curve(m.id), "{}", m.name);
        assert_eq!(
            Request::Curves.frame(m).is_ok(),
            has_curve(m.id),
            "{}",
            m.name
        );
    }
}

// derived-doc: PairFree 67877f4, `docs/samsung/PROTOCOL.md` L445-L449 (the Buds3 FE's app shows neither the pause nor the siren),
// L346-L356 (the Buds4 family's list per model); openbuds db6d2ca, `re/vendors/samsung/PROTOCOL.md` L180-L216.
#[test]
fn each_model_has_the_switches_its_own_app_shows() {
    use GalaxySwitch as S;
    let shown = |id| {
        GalaxySwitch::ALL
            .into_iter()
            .filter(|s| s.on_model(id) && s.message() != 0x90)
            .collect::<Vec<_>>()
    };
    let cases: [(GalaxyModelId, &[S]); 9] = [
        (GalaxyModelId::BudsPro, &[]),
        (GalaxyModelId::Buds2, &[]),
        (GalaxyModelId::Buds2Pro, &[S::CallsInEar, S::ClearCalls]),
        (GalaxyModelId::BudsFe, &[S::CallsInEar]),
        (GalaxyModelId::BudsCore, &[S::CallsInEar]),
        (GalaxyModelId::Buds3, &[S::PauseMedia]),
        (GalaxyModelId::Buds3Fe, &[S::CallsInEar]),
        (
            PRO,
            &[
                S::PauseMedia,
                S::CallsInEar,
                S::Siren,
                S::AdaptiveVolume,
                S::VoiceBoost,
                S::EvenVolume,
                S::ConversationBoost,
            ],
        ),
        (
            GalaxyModelId::Buds4,
            &[S::CallsInEar, S::SoundFit, S::VoiceBoost, S::EvenVolume],
        ),
    ];
    for (id, switches) in cases {
        assert_eq!(shown(id), switches, "{id:?}");
    }
}

// The expected values are read off the recorded bytes with the places of openbuds db6d2ca, L99-L156.
#[test]
fn a_recorded_buds3_pro_is_read() {
    use GalaxySwitch as S;
    let s = state(PRO, &hex(REVISION_4));
    let on = |sw| s.switches.get(sw);
    assert_eq!(on(S::CallsInEar), Field::Present(true)); // byte 34: 0
    assert_eq!(on(S::ConversationBoost), Field::Present(false)); // 36
    assert_eq!(on(S::PauseMedia), Field::Present(true)); // 46: 1
    assert_eq!(on(S::AdaptiveVolume), Field::Present(false)); // 50
    assert_eq!(on(S::Siren), Field::Present(false)); // 53
    assert_eq!(on(S::VoiceBoost), Field::Present(false)); // 58
    assert_eq!(on(S::EvenVolume), Field::Present(true)); // 59: 1
    assert_eq!(on(S::SoundFit), Field::NotInLayout);
    // byte 10 is 0xff: every gesture is on and touch is not locked
    assert_eq!(s.touch_lock, Field::Present(false));
    for g in [
        S::SingleTap,
        S::DoubleTap,
        S::TripleTap,
        S::TouchHold,
        S::Swipe,
    ] {
        assert_eq!(on(g), Field::Present(true), "{g:?}");
    }

    // revision 2: byte 10 is 0xcf, so the two gestures for calls are off; no voice settings yet
    let s = state(PRO, &hex(REVISION_2));
    assert_eq!(s.switches.get(S::DoubleTapCalls), Field::Present(false));
    assert_eq!(s.switches.get(S::TouchHoldCalls), Field::Present(false));
    assert_eq!(s.switches.get(S::Swipe), Field::Present(true));
    assert_eq!(s.switches.get(S::VoiceBoost), Field::NotInRevision);
    // byte 43 is 0x14: both earbuds are charging, and byte 6 has both in the case (3)
    assert!(matches!(s.charging, Field::Present(c) if c.left && c.right && !c.case));
}

// derived-doc: openbuds db6d2ca, `re/vendors/samsung/PROTOCOL.md` L185, L192, L196, L197, L203, L204, L208, L209. The bytes beside
// the change are those of the recorded state.
#[test]
fn a_change_on_the_buds3_pro_keeps_what_is_beside_it() {
    use GalaxySwitch as S;
    let s = state(PRO, &hex(REVISION_4));
    let set = |sw, on| {
        let m = model(PRO);
        let request = Request::SetBeside(Change::Switch(sw, on), beside(&s));
        let frame = request.frame(m).unwrap();
        (frame.id, frame.payload)
    };
    assert_eq!(set(S::PauseMedia, false), (0x6C, vec![0]));
    assert_eq!(set(S::CallsInEar, false), (0x6E, vec![1])); // 0 is on
    assert_eq!(set(S::CallsInEar, true), (0x6E, vec![0]));
    assert_eq!(set(S::Siren, true), (0xDE, vec![1]));
    assert_eq!(set(S::AdaptiveVolume, true), (0xD9, vec![1]));
    assert_eq!(set(S::VoiceBoost, true), (0x6A, vec![1, 1]));
    assert_eq!(set(S::EvenVolume, false), (0x6A, vec![0, 0]));
    // on 0, left 1 and right 1, the boost, then bytes 40 and 37 as they were
    assert_eq!(
        set(S::ConversationBoost, true),
        (0x82, vec![0, 1, 1, 1, 0, 0])
    );
    // lights 1 (byte 51) and the longer pinch 0 (byte 52) go back as they were
    assert_eq!(
        set(S::DoubleTap, false),
        (0x90, vec![1, 1, 0, 1, 1, 1, 1, 1, 1, 0])
    );
    // revision 4: four bytes, the assistants (byte 60) as they were
    let options = TouchAndHold { left: 1, right: 2 };
    assert_eq!(
        sent(PRO, &s, Request::SetTouch(options)),
        (0x92, vec![1, 2, 0, 0])
    );
    // revision 2 has no assistant byte: two bytes
    let old = state(PRO, &hex(REVISION_2));
    assert_eq!(
        sent(PRO, &old, Request::SetTouch(options)),
        (0x92, vec![1, 2])
    );
}

// derived-doc: PairFree 67877f4, `docs/samsung/PROTOCOL.md` L287-L319, L351-L353. No recording of the model: the state is made
// from the table there.
#[test]
fn the_buds4_family_has_its_own_places_and_forms() {
    use GalaxySwitch as S;
    let mut p = vec![0; 60];
    p[0] = 4;
    p[10] = 0b1000_1001; // touch works, single and hold
    p[34] = 1; // calls: off
    p[49] = 3; // fitted: any value but 0
    p[58] = 1;
    p[59] = 0x21;
    let id = GalaxyModelId::Buds4;
    let s = state(id, &p);
    assert_eq!(s.switches.get(S::CallsInEar), Field::Present(false));
    assert_eq!(s.switches.get(S::SoundFit), Field::Present(true));
    assert_eq!(s.switches.get(S::VoiceBoost), Field::Present(false));
    assert_eq!(s.switches.get(S::EvenVolume), Field::Present(true));
    let set = |sw, on| {
        let request = Request::SetBeside(Change::Switch(sw, on), beside(&s));
        let frame = request.frame(model(id)).unwrap();
        (frame.id, frame.payload)
    };
    assert_eq!(set(S::SoundFit, false), (0xDA, vec![0]));
    assert_eq!(set(S::VoiceBoost, true), (0x6A, vec![1, 1]));
    // the two bytes after the swipe are 1 and 1
    assert_eq!(
        set(S::DoubleTap, true),
        (0x90, vec![1, 1, 1, 0, 1, 0, 0, 0, 1, 1])
    );
    // an assistant is named only on a side whose option is the digital assistant (3)
    let options = TouchAndHold { left: 6, right: 3 };
    assert_eq!(
        sent(id, &s, Request::SetTouch(options)),
        (0x92, vec![6, 3, 0, 1])
    );
}

#[test]
fn what_was_not_reported_is_never_filled_in() {
    let empty = Beside::new(None, None, Kept::default());
    let m = model(PRO);
    for change in [
        Change::Switch(GalaxySwitch::VoiceBoost, true),
        Change::Switch(GalaxySwitch::ConversationBoost, true),
        Change::Switch(GalaxySwitch::Swipe, true),
    ] {
        assert!(
            matches!(
                Request::SetBeside(change, empty).frame(m),
                Err(MessageError::NotRead { .. })
            ),
            "{change:?}"
        );
    }
    let lock = Request::SetBeside(Change::TouchOn(false), empty);
    let refused = lock.frame(model(GalaxyModelId::Buds4));
    assert!(matches!(refused, Err(MessageError::NotRead { .. })));
    let alone = Change::Switch(GalaxySwitch::PauseMedia, true);
    assert!(Request::SetBeside(alone, empty).frame(m).is_ok());
}

// derived-doc: openbuds db6d2ca L174, L193, L194; PairFree 67877f4 L156-L159, L330-L331, L339-L340, `data/samsung/messages.json` L29.
#[test]
fn the_own_curve() {
    let m = model(GalaxyModelId::Buds4Pro);
    let curve = GalaxyCurve([-10, -1, 0, 1, 2, 3, 4, 5, 10]);
    let frame = Request::SetCurve(curve).frame(m).unwrap();
    assert_eq!(frame.id, 0x89);
    assert_eq!(
        frame.payload,
        [9, 0xF6, 0xFF, 0, 1, 2, 3, 4, 5, 10],
        "how many bands, then a signed byte each"
    );
    let eq = Request::SetEq(super::super::GalaxyEq::Custom);
    assert_eq!(eq.frame(m).unwrap().payload, [6]);
    assert!(eq.frame(model(GalaxyModelId::BudsPro)).is_err());
    let loud = GalaxyCurve([11, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(Request::SetCurve(loud).frame(m).is_err());

    let reply = |presets: u8, curves: usize| {
        let mut payload = vec![presets, 9];
        for i in 0..curves {
            payload.extend([u8::try_from(i).unwrap(); CURVE_BANDS]);
        }
        let frame = Frame { id: 0x69, payload };
        decode(&frame, m)
    };
    assert_eq!(reply(6, 6), Ok(Message::Curve(GalaxyCurve([5; 9]))));
    assert_eq!(reply(5, 6), Ok(Message::Curve(GalaxyCurve([5; 9]))));
    assert!(reply(6, 5).is_err(), "a curve is missing");
    assert!(reply(6, 8).is_err(), "one too many");
    assert!(reply(12, 12).is_err(), "a gain of 11 is not one");
}

#[test]
fn the_state_names_the_own_curve_only_where_the_model_has_one() {
    use super::super::GalaxyEq;
    let mut p = hex(REVISION_4);
    p[9] = 6;
    assert_eq!(state(PRO, &p).eq, Field::Present(GalaxyEq::Custom));
    let fe = state(GalaxyModelId::BudsFe, &p);
    assert_eq!(fe.eq, Field::Present(GalaxyEq::Unknown(6)));
}

// observed: seven bytes on three real models, each with every flag on but the one named. Buds2 (firmware R177XXU0AWB1, revision
// 10): MacBuds f0df28a, `docs/PROTOCOL.md` L411, L526, `Tests/BudsProtocolTests/CommandTests.swift` L81. Buds2 Pro: BudsSwitch
// 4e6f679, `docs/PROTOCOL.md` L129, `SelfTest.cs` L294 (locked: `00 01 01 01 01 01 01`). Buds Core (R410XXU0AYI2): buds-studio
// a0ef0a2, `docs/PROTOCOLO.md` L492, `tests/test_services.py` L109 (no triple tap: `01 01 01 00 01 01 01`).
#[test]
fn the_older_models_take_seven_bytes() {
    use GalaxySwitch as S;
    let p = |revision: u8| {
        let mut p = vec![0; 48];
        p[0] = revision;
        p[10] = 0xBF;
        p
    };
    for (id, revision) in [
        (GalaxyModelId::Buds2, 10),
        (GalaxyModelId::Buds2Pro, 13),
        (GalaxyModelId::BudsCore, 0),
        (GalaxyModelId::BudsFe, 3),
    ] {
        let s = state(id, &p(revision));
        assert_eq!(s.touch_lock, Field::Present(false), "{id:?}");
        assert_eq!(s.switches.get(S::TripleTap), Field::Present(true), "{id:?}");
        assert_eq!(s.switches.get(S::Swipe), Field::NotInLayout, "{id:?}");
        assert_eq!(
            sent(id, &s, Request::SetTouchLock(true)),
            (0x90, vec![0, 1, 1, 1, 1, 1, 1]),
            "{id:?}"
        );
        let no_triple = Request::SetBeside(Change::Switch(S::TripleTap, false), beside(&s));
        assert_eq!(
            sent(id, &s, no_triple),
            (0x90, vec![1, 1, 1, 0, 1, 1, 1]),
            "{id:?}"
        );
    }
    // MacBuds L526: before revision 7 the Buds2 have no flags for calls, before 4 a lock of another form
    let s = state(GalaxyModelId::Buds2, &p(5));
    assert_eq!(s.switches.get(S::DoubleTapCalls), Field::NotInRevision);
    assert_eq!(
        sent(GalaxyModelId::Buds2, &s, Request::SetTouchLock(true)),
        (0x90, vec![0, 1, 1, 1, 1])
    );
    let s = state(GalaxyModelId::Buds2, &p(3));
    assert_eq!(s.touch_lock, Field::NotInRevision);
    let m = model(GalaxyModelId::Buds2);
    let lock = Request::SetTouchLock(true).beside(m, beside(&s));
    assert!(matches!(lock.frame(m), Err(MessageError::NotRead { .. })));
}

// observed: BudsSwitch 4e6f679, `docs/PROTOCOL.md` L128, L142-L145: six bytes on a real Buds2 Pro, the last two sent back as
// bytes 36 and 37 had them. derived-doc: buds-studio a0ef0a2, `docs/PROTOCOLO.md` L488, L559-L560 (Buds Core).
#[test]
fn the_custom_ambient_sound_with_a_tone_keeps_its_last_two_bytes() {
    let mut p = vec![0; 48];
    p[0] = 13;
    p[29] = 1;
    p[30] = 0x12;
    p[31] = 2;
    p[36] = 0x54;
    p[37] = 0xB7;
    let custom = AmbientCustom {
        enabled: true,
        left: 2,
        right: 0,
        tone: 4,
    };
    let core = GalaxyModelId::BudsCore;
    let s = state(core, &p);
    assert_eq!(
        sent(core, &s, Request::SetAmbientCustom(custom)),
        (0x82, vec![1, 2, 0, 4, 0x54, 0xB7])
    );
    // the form the models without a second source would take is not sent
    for id in [GalaxyModelId::BudsFe, GalaxyModelId::Buds2Pro] {
        let m = model(id);
        let request = Request::SetAmbientCustom(custom).beside(m, beside(&state(id, &p)));
        assert!(request.frame(m).is_err(), "{id:?}");
    }
}

// observed: Pinna 9c74af4, `docs/PROTOCOL.md` L75-L81: a real Buds3 Pro ignored the lock and took the single gestures.
#[test]
fn the_lock_of_the_buds3_pro_is_only_shown() {
    let s = state(PRO, &hex(REVISION_4));
    let m = model(PRO);
    let lock = Request::SetTouchLock(true).beside(m, beside(&s));
    assert!(matches!(lock.frame(m), Err(MessageError::Unproven { .. })));
}

// derived-doc: PairFree 67877f4, `data/samsung/devices.json` L1001-L1048 and `docs/samsung/PROTOCOL.md` L271-L343. No recording of a
// T1: the state is made from the table there.
#[test]
fn the_t1_has_what_the_app_lists_for_it() {
    use GalaxySwitch as S;
    let id = GalaxyModelId::T1;
    for (switch, has) in [
        (S::Siren, true),
        (S::AdaptiveVolume, true),
        (S::Swipe, true),
        (S::PauseMedia, false),
        (S::CallsInEar, false),
        (S::VoiceBoost, false),
        (S::SoundFit, false),
    ] {
        assert_eq!(switch.on_model(id), has, "{switch:?}");
    }
    let mut p = vec![0; 61];
    p[2] = 80;
    p[24] = 4;
    p[52] = 1;
    let s = state(id, &p);
    assert_eq!(s.anc_level, Field::Present(4));
    assert_eq!(s.switches.get(S::Siren), Field::Present(true));
    assert_eq!(s.noise_cycle, Field::NotInLayout);
    let m = model(id);
    // The app shows no noise control card for it, and nobody gives the number of its noise cancelling levels.
    for mode in [
        super::super::NoiseControl::Off,
        super::super::NoiseControl::NoiseReduction,
        super::super::NoiseControl::Ambient,
        super::super::NoiseControl::Adaptive,
    ] {
        let request = Request::SetNoiseControl(mode);
        assert!(request.frame(m).is_err(), "{mode:?}");
    }
    for level in 0..=4 {
        assert!(Request::SetAncLevel(level).frame(m).is_err(), "{level}");
        assert!(Request::SetAmbientLevel(level).frame(m).is_ok(), "{level}");
    }
    assert!(Request::SetAmbientLevel(5).frame(m).is_err());
    let touch = Request::SetTouch(TouchAndHold { left: 2, right: 2 });
    assert!(touch.frame(m).is_err(), "two bytes are not its form");
    assert_eq!(sent(id, &s, touch), (0x92, vec![2, 2, 0, 0]));
}
