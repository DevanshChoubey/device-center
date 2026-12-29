//! The extended statuses recorded from real earbuds, decoded through our frame reader, every
//! field compared with what the recording says.
//
// derived-upstream: PairFree data/samsung/test_vectors.json (`galaxybudsclient_extended_status`),
// commit 46e760b52cf5f172083491f3366afd7da3ee820b: GalaxyBudsClient's own tests of its parser
// (github.com/timschneeb/GalaxyBudsClient, commit 754b6fd), each frame as recorded from the
// earbuds. The values below are that file's `expect` mapped to our fields (a field of ours that
// has no `expect` entry, or is not read by design, is `NotInLayout`). `low_latency` is the file's
// `adjust_sound_sync` (false in every recording; the 2019 Buds have none; read at 0ebba78). Where our reading differs
// from the file, the test says why.

use super::*;
use crate::galaxy::frame::{Decoder, Framing};
use crate::galaxy::messages::more::Switches;
use crate::galaxy::messages::{GalaxySwitch, Kept};

/// The frame as recorded, read by the frame reader of the model's framing.
fn recorded(id: GalaxyModelId, hex: &str) -> ExtendedStatus {
    let m = model(id);
    let raw = bytes(hex);
    let mut reader = Decoder::new(Framing::of(&m.caps));
    let mut out = reader.push(&raw);
    assert_eq!(out.len(), 1, "{}: one frame", m.name);
    assert!(reader.push(&[]).is_empty(), "{}: nothing left over", m.name);
    assert_eq!(reader.skipped(), 0, "{}: no byte skipped", m.name);
    let frame = out.remove(0).unwrap();
    assert_eq!(frame.id, 0x61, "{}", m.name);
    extended(m, &frame.payload)
}

fn both(w: WearState) -> Field<Wear> {
    Present(Wear { left: w, right: w })
}

fn touch(left: u8, right: u8) -> Field<TouchAndHold> {
    Present(TouchAndHold { left, right })
}

fn set(off: bool, ambient: bool, anc: bool) -> CycleSet {
    CycleSet {
        off,
        ambient,
        anc,
        adaptive: false,
    }
}

fn not_charging() -> Field<Charging> {
    Present(Charging {
        left: false,
        right: false,
        case: false,
    })
}

// SM-R170, revision 3: the 2019 Buds, `FE .. EE` framing. The file says wear_state 0 with both
// earbuds idle; the byte cannot tell idle from in the case, so ours says neither (see NOT_WORN).
// equalizer_mode 7 is a legacy type past the five named presets: it stays Unknown(7).
#[test]
fn recorded_galaxy_buds() {
    let s = recorded(
        GalaxyModelId::Buds,
        "fe0112610300465f0100000000020107002201a575ee",
    );
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(3),
            left: Present(70),
            right: Present(95),
            wear: both(NOT_WORN),
            case: NotInLayout,
            eq: Present(GalaxyEq::Unknown(7)),
            touch_lock: Present(false),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::Off),
            noise_cycle: NotInLayout,
            ambient_level: Present(2),
            anc_level: NotInLayout,
            detect_conversations: NotInLayout,
            conversation_timeout: NotInLayout,
            stereo_balance: NotInLayout,
            outside_double_tap: NotInLayout,
            one_earbud: NotInLayout,
            ambient_custom: NotInLayout,
            sidetone: NotInLayout,
            low_latency: NotInLayout,
            charging: NotInLayout,
            switches: Switches::NONE,
            kept: Kept::default(),
        }
    );
}

// SM-R175, revision 13. battery_case 101 is kept raw (above 100 means no reading, as on the Pro).
#[test]
fn recorded_galaxy_buds_plus() {
    let s = recorded(
        GalaxyModelId::BudsPlus,
        "fd1b10610d00575401001165000000030022010401040100000003001e55dd",
    );
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(13),
            left: Present(87),
            right: Present(84),
            wear: both(WearState::Wearing),
            case: Present(101),
            eq: Present(GalaxyEq::Dynamic),
            touch_lock: Present(false),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::Off),
            noise_cycle: NotInLayout,
            ambient_level: Present(0),
            anc_level: NotInLayout,
            detect_conversations: NotInLayout,
            conversation_timeout: NotInLayout,
            stereo_balance: NotInLayout,
            outside_double_tap: Present(true),
            one_earbud: NotInLayout,
            ambient_custom: NotInLayout,
            sidetone: Present(false),
            low_latency: Present(false),
            charging: NotInLayout,
            switches: Switches::NONE,
            kept: Kept::default(),
        }
    );
}

// SM-R180, revision 9. noise_cancelling true is the noise cancelling byte, so NoiseReduction.
#[test]
fn recorded_galaxy_buds_live() {
    let s = recorded(
        GalaxyModelId::BudsLive,
        "fd1c106109010f610100116400000022010017011701000003001000000281dd",
    );
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(9),
            left: Present(15),
            right: Present(97),
            wear: both(WearState::Wearing),
            case: Present(100),
            eq: Present(GalaxyEq::Off),
            touch_lock: Present(false),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::NoiseReduction),
            noise_cycle: NotInLayout,
            ambient_level: NotInLayout,
            anc_level: NotInLayout,
            detect_conversations: NotInLayout,
            conversation_timeout: NotInLayout,
            stereo_balance: Present(16),
            outside_double_tap: NotInLayout,
            one_earbud: NotInLayout,
            ambient_custom: NotInLayout,
            sidetone: NotInLayout,
            low_latency: Present(false),
            charging: NotInLayout,
            switches: Switches::NONE,
            kept: Kept::default(),
        }
    );
}

// SM-R190, revision 10: the layout that was ported first. The Pro has no charging byte.
#[test]
fn recorded_galaxy_buds_pro() {
    let s = recorded(
        GalaxyModelId::BudsPro,
        "fd290c610a02595e010113640001002200002a012a0101000355000201000002001000010000220200009d24dd",
    );
    let cycle = NoiseCycle {
        left: set(true, false, true),
        right: set(true, false, true),
    };
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(10),
            left: Present(89),
            right: Present(94),
            wear: Present(Wear {
                left: WearState::Wearing,
                right: WearState::Case,
            }),
            case: Present(100),
            eq: Present(GalaxyEq::BassBoost),
            touch_lock: Present(false),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::Off),
            noise_cycle: Present(cycle),
            ambient_level: Present(2),
            anc_level: Present(1),
            detect_conversations: Present(false),
            conversation_timeout: Present(ConversationTimeout::Seconds15),
            stereo_balance: Present(16),
            outside_double_tap: Present(true),
            one_earbud: Present(false),
            ambient_custom: Present(AmbientCustom {
                enabled: false,
                left: 2,
                right: 2,
                tone: 2,
            }),
            sidetone: Present(false),
            low_latency: Present(false),
            charging: NotInLayout,
            switches: Switches::NONE,
            kept: Kept::default(),
        }
    );
}

// SM-R177, revision 10. The ambient level is the file's ambient_sound_volume 1. The Buds2 has no noise
// reduction level in the model table, so that byte (the file's noise_reduction_level 0) is not read. The advanced touch lock byte (63) stays unported. The file has no detect_conversations for it.
#[test]
fn recorded_galaxy_buds2() {
    let s = recorded(
        GalaxyModelId::Buds2,
        "fd2810610a0364640101113300033f2201003c013c0102000366000100100000000011020101000000bea3dd",
    );
    let cycle = NoiseCycle {
        left: set(false, true, true),
        right: set(false, true, true),
    };
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(10),
            left: Present(100),
            right: Present(100),
            wear: both(WearState::Wearing),
            case: Present(51),
            eq: Present(GalaxyEq::Dynamic),
            // byte 10 is 0x3f: every gesture on, all touch locked
            touch_lock: Present(true),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::NoiseReduction),
            noise_cycle: Present(cycle),
            ambient_level: Present(1),
            anc_level: NotInLayout,
            detect_conversations: NotInLayout,
            conversation_timeout: NotInLayout,
            stereo_balance: Present(16),
            outside_double_tap: Present(true),
            one_earbud: Present(false),
            ambient_custom: Present(AmbientCustom {
                enabled: false,
                left: 1,
                right: 1,
                tone: 2,
            }),
            sidetone: Present(true),
            low_latency: Present(false),
            charging: not_charging(),
            switches: s.switches,
            kept: s.kept,
        }
    );
    assert_eq!(s.switches.get(GalaxySwitch::TripleTap), Present(true));
}

// SM-R510, revision 13. The file has ambient_custom_volume_left 3, above the table's largest
// customised ambient volume for this model (2, BudsLink GalaxyBuds2Pro.js ambientCustomizeVolume;
// the file's own max_ambient_volume for it is also 2). Revision 13 of the Buds2 Pro adds a louder
// ambient level (`ambient_extra_loud: 13`), which may be why; the two sources disagree, so the value
// is not shown (OutOfRange, never clamped) until a hardware check settles it.
#[test]
fn recorded_galaxy_buds2_pro() {
    let s = recorded(
        GalaxyModelId::Buds2Pro,
        "fd3100610d046464010033580001bf220001460146010000033500030010010101013203010101000cae0100030001000101b637dd",
    );
    let cycle = NoiseCycle {
        left: set(true, true, false),
        right: set(true, false, true),
    };
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(13),
            left: Present(100),
            right: Present(100),
            wear: both(WearState::Case),
            case: Present(88),
            eq: Present(GalaxyEq::BassBoost),
            touch_lock: Present(false),
            touch: touch(2, 2),
            noise_control: Present(NoiseControl::Off),
            noise_cycle: Present(cycle),
            // 3 is the extra high volume (0x96, a setting of its own), above the three levels.
            ambient_level: OutOfRange { raw: 3 },
            anc_level: NotInLayout,
            detect_conversations: Present(true),
            conversation_timeout: Present(ConversationTimeout::Seconds10),
            stereo_balance: Present(16),
            outside_double_tap: Present(true),
            one_earbud: Present(true),
            ambient_custom: OutOfRange { raw: 3 },
            sidetone: Present(true),
            low_latency: Present(false),
            charging: not_charging(),
            switches: s.switches,
            kept: s.kept,
        }
    );
    // byte 34 is 1, which is off; byte 44 is 1
    assert_eq!(s.switches.get(GalaxySwitch::CallsInEar), Present(false));
    assert_eq!(s.switches.get(GalaxySwitch::ClearCalls), Present(true));
}

// SM-R400N, revision 2. The Buds FE's noise cycle byte (101) is not read: its BudsLink config
// doubts which bit order it has. The model has no voice detection or outside double tap, so the
// file's detect_conversations and outside_double_tap are not read.
#[test]
fn recorded_galaxy_buds_fe() {
    use GalaxySwitch as S;

    let s = recorded(
        GalaxyModelId::BudsFe,
        "fd31106102063a590100110000008f3300004a014a01030004650001001000000101110300000000e80300009d0e1d005000c2cfdd",
    );
    assert_eq!(
        s,
        ExtendedStatus {
            revision: Present(2),
            left: Present(58),
            right: Present(89),
            wear: both(WearState::Wearing),
            case: Present(0),
            eq: Present(GalaxyEq::Off),
            touch_lock: Present(false),
            touch: touch(3, 3),
            noise_control: Present(NoiseControl::Off),
            noise_cycle: NotInLayout,
            ambient_level: NotInLayout,
            anc_level: NotInLayout,
            detect_conversations: NotInLayout,
            conversation_timeout: NotInLayout,
            stereo_balance: Present(16),
            outside_double_tap: NotInLayout,
            one_earbud: Present(true),
            ambient_custom: Present(AmbientCustom {
                enabled: true,
                left: 1,
                right: 1,
                tone: 3,
            }),
            sidetone: Present(false),
            low_latency: Present(false),
            charging: not_charging(),
            switches: s.switches,
            kept: Kept::default(),
        }
    );
    // byte 34 is 0: calls go to the earbuds when they are worn. Byte 10 is 0x8f: the four gestures work, not those in calls.
    for switch in S::ALL {
        let expected = match switch {
            S::CallsInEar | S::SingleTap | S::DoubleTap | S::TripleTap | S::TouchHold => {
                Present(true)
            }
            S::DoubleTapCalls | S::TouchHoldCalls => Present(false),
            S::PauseMedia
            | S::ClearCalls
            | S::Siren
            | S::AdaptiveVolume
            | S::SoundFit
            | S::VoiceBoost
            | S::EvenVolume
            | S::ConversationBoost
            | S::Swipe => NotInLayout,
        };
        assert_eq!(s.switches.get(switch), expected, "{switch:?}");
    }
}

// SM-R640, revision 4. provenance: derived-upstream: GalaxyBudsClient (9896f5e)
// GalaxyBudsClient.Tests/TestData/ExtendedStatusUpdate/Buds4Pro_rev4.bin, a frame recorded from the
// earbuds, and Buds4Pro/ExtendedStatusUpdateTests.cs:175-191: noise cancelling, cycle left noise
// cancelling and ambient, right noise cancelling and adaptive (byte 21 = 0x9a). Only the fields
// this test is about are compared.
#[test]
fn recorded_galaxy_buds4_pro_has_adaptive_in_its_noise_cycle() {
    let s = recorded(
        GalaxyModelId::Buds4Pro,
        "fd411061040d4659010111000000ff220100670167010700049a00020410000000001102000000000000000000000000000000000101000000ff01010000000c00013825dd",
    );
    assert_eq!(s.revision, Present(4));
    assert_eq!(s.left, Present(70));
    assert_eq!(s.right, Present(89));
    assert_eq!(s.noise_control, Present(NoiseControl::NoiseReduction));
    assert_eq!(
        s.noise_cycle,
        Present(NoiseCycle {
            left: set(false, true, true),
            right: CycleSet {
                adaptive: true,
                ..set(false, false, true)
            },
        })
    );
}

// SM-R630, two owners' states (message 97 without its frame). provenance: derived-upstream: PairFree
// (0ebba78) data/samsung/reports/SM-R630_R630XXU0AXJ1.txt (revision 2, byte 21 = 0x99) and
// SM-R630_R630XXU0AZG2.txt (revision 4, byte 21 = 0xbb, listed there as ambient, adaptive and noise
// cancelling on both sides). Bits 3 and 7 are set in both; the old order has no such bits.
#[test]
fn recorded_galaxy_buds3_pro_noise_cycles_are_in_the_newer_order() {
    let m = model(GalaxyModelId::Buds3Pro);
    let both = |c: CycleSet| Present(NoiseCycle { left: c, right: c });
    let axj1 = extended(
        m,
        &bytes(
            "02086263010033560004cf22000055015501070004990004041000010000110200000000000000000000001400000000010200000000ff010100",
        ),
    );
    assert_eq!(axj1.noise_control, Present(NoiseControl::Off));
    assert_eq!(axj1.noise_cycle, both(set(false, true, true)));
    let azg2 = extended(
        m,
        &bytes(
            "04085f00000110000000ff22020054015401030004bb000304100001010011020001000000000100000000000001010000000001000001010100000100",
        ),
    );
    assert_eq!(azg2.noise_control, Present(NoiseControl::Ambient));
    assert_eq!(
        azg2.noise_cycle,
        both(CycleSet {
            adaptive: true,
            ..set(false, true, true)
        })
    );
}
