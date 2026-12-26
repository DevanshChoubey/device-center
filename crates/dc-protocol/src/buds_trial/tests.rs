use std::collections::BTreeSet;

use super::*;
use crate::soundcore::messages::{AmbientMode, ModeField, SoundModes};
use crate::soundcore::models::{SOUNDCORE_MODELS, SoundcoreModel, row as soundcore};
use crate::{edifier, huawei, jabra, nothing, soundcore as sc};

fn hex(text: &str) -> Vec<u8> {
    let bytes = text.split_whitespace();
    bytes.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// The bytes after the command that the list says are sent.
fn data(tried: &Tried) -> Vec<Vec<u8>> {
    let after = |s: &&str| hex(s.split_once(": ").unwrap().1);
    tried.sends.iter().map(after).collect()
}

fn ends_with(frame: &[u8], data: &[u8], sum: usize) -> bool {
    let end = frame.len().checked_sub(sum).unwrap();
    frame.get(..end).unwrap().ends_with(data)
}

// Rule H2, "Try it": each names its source, and the command in the text is the one of the source.
#[test]
fn each_has_one_pinned_source_that_agrees() {
    let mut seen = BTreeSet::new();
    for t in TRIED {
        assert!(seen.insert(t.model), "{} once", t.model);
        let Source::Command { id, url, .. } = t.source else {
            panic!("{}", t.model);
        };
        assert!(url.contains("/blob/") && url.contains("#L"), "{url}");
        assert_eq!(crate::sources::official(url), None, "then it is no trial");
        for sent in t.sends {
            let command = hex(sent.split_once(':').unwrap().0);
            let number = command.iter().fold(0, |n, b| n << 8 | u16::from(*b));
            assert!(t.source.agrees_id(number), "{sent}: {id:04X}");
        }
    }
}

#[test]
fn the_weaker_strengths_go_out_with_the_row_of_a_trial_alone() {
    use nothing::message::Request;
    use nothing::models::{NOTHING_MODELS, row};
    let tried = tried("CMF Buds").unwrap();
    let (plain, open) = (row(0xB168, false).unwrap(), row(0xB168, true).unwrap());
    assert_eq!((plain.name, open.name), (tried.model, tried.model));
    for want in data(tried) {
        let set = Request::SetAnc(want[1]);
        assert!(set.frame(Some(plain), 1).is_err(), "{want:02X?}");
        let frame = set.frame(Some(open), 1).unwrap();
        assert_eq!(set.payload(), want);
        // Two bytes of a sum at the end.
        assert!(ends_with(&frame, &want, 2));
    }
    // 04 is the one that is wrong on this model.
    assert!(Request::SetAnc(4).frame(Some(open), 1).is_err());
    assert_eq!((plain.eq, plain.caps), (open.eq, open.caps));
    for m in NOTHING_MODELS.iter().filter(|m| m.id != 0xB168) {
        assert_eq!(row(m.id, true), None, "{}", m.name);
    }
}

#[test]
fn the_noise_mode_of_the_elite_7_active_does_not_let_sound_in() {
    use jabra::messages::{NoiseMode, Request};
    use jabra::models::{JABRA_MODELS, row};
    let tried = tried("Jabra Elite 7 Active").unwrap();
    assert_eq!(row(tried.model, false).unwrap().modes(), []);
    let open = row(tried.model, true).unwrap();
    assert_eq!(open.modes(), [NoiseMode::Off, NoiseMode::Anc]);
    assert!(!open.sets_equalizer() && !open.has_settings());
    let frame = Request::SetMode(NoiseMode::Anc).encode(1).unwrap();
    assert!(ends_with(&frame, &hex("13 BE 01 04"), 0), "{frame:02X?}");
    let others = JABRA_MODELS.iter().filter(|m| m.name != tried.model);
    assert!(others.into_iter().all(|m| row(m.name, true).is_none()));
}

/// The block of the noise control in a recorded state (`captures/d1202_01.83.txt`, `a3955_01.61.txt`).
fn block(model: &SoundcoreModel) -> Vec<u8> {
    let text = match model.name {
        "P31i" => include_str!("../soundcore/captures/d1202_01.83.txt"),
        _ => include_str!("../soundcore/captures/a3955_01.61.txt"),
    };
    let state = text
        .lines()
        .find_map(|l| l.strip_prefix("< 0101 "))
        .unwrap();
    let (at, format) = model.layout.sound_modes.unwrap();
    hex(state).split_off(at)[..format.len].to_vec()
}

#[test]
fn a_soundcore_block_goes_back_byte_for_byte_but_for_the_mode() {
    use sc::guard::{check_model, read_only};
    use sc::messages::Request;
    for name in ["P31i", "P40i"] {
        assert_eq!(tried(name).unwrap().trial, BudsTrial::NoiseMode);
        let plain = SOUNDCORE_MODELS.iter().find(|m| m.name == name).unwrap();
        let open = soundcore(plain.id, true).unwrap();
        assert!(read_only(plain).is_some() && read_only(open).is_none());
        let had = block(plain);
        let (_, format) = open.layout.sound_modes.unwrap();
        let reported = SoundModes::decode(&had, format).unwrap();
        for (ambient, byte) in [
            (AmbientMode::NoiseCancelling, 0),
            (AmbientMode::Transparency, 1),
            (AmbientMode::Normal, 2),
        ] {
            let set = Request::SetSoundModes(SoundModes {
                ambient,
                ..reported
            });
            assert!(set.frame(plain).is_err(), "{name}");
            let frame = set.frame(open).unwrap();
            let mut want = had.clone();
            want[0] = byte;
            assert_eq!((frame.command, &frame.body), (0x0681, &want), "{name}");
        }
        // No other part of the block, and no other command.
        for field in [
            ModeField::NcMode,
            ModeField::ManualLevel,
            ModeField::Transparency,
            ModeField::WindNoise,
            ModeField::Transport,
        ] {
            let off = sc::guard::mode_field_off(open, field);
            assert!(off.is_some() || !format.has(field), "{name} {field:?}");
        }
        for id in [0x0387, 0x0183, 0x1082, 0x0186, 0x0481, 0x0682] {
            assert!(check_model(open, id).is_err(), "{name} {id:04X}");
        }
    }
    let of_a_trial = SOUNDCORE_MODELS
        .iter()
        .filter(|m| soundcore(m.id, true).is_some());
    assert_eq!(of_a_trial.count(), 2);
    assert!(SOUNDCORE_MODELS.iter().all(|m| m.tried.is_none()));
}

#[test]
fn a_huawei_trial_adds_the_equalizer_and_nothing_else() {
    use huawei::guard::encode;
    use huawei::messages::{EqPreset, Request};
    use huawei::models::row;
    for name in ["HUAWEI FreeBuds SE 2", "HUAWEI FreeLace Pro 2"] {
        let (plain, open) = (row(name, false).unwrap(), row(name, true).unwrap());
        for (preset, want) in [EqPreset::Voice, EqPreset::Default]
            .into_iter()
            .zip(data(tried(name).unwrap()))
        {
            let set = Request::SetEqualizer(preset);
            assert!(encode(plain, set).is_err() && encode(plain, Request::Equalizer).is_err());
            assert!(ends_with(&encode(open, set).unwrap(), &want, 2));
        }
        let same = huawei::models::HuaweiModel {
            presets: open.presets,
            ..*plain
        };
        assert_eq!(same, *open, "{name}");
    }
}

#[test]
fn an_edifier_trial_adds_the_presets() {
    use edifier::catalog::row;
    use edifier::guard::encode_for;
    use edifier::messages::{EqPreset, Request, SoundMode};
    let tried = tried("W200BT Plus").unwrap();
    let plain = row(tried.model, false).unwrap().protocol;
    let open = row(tried.model, true).unwrap().protocol;
    for (preset, want) in [EqPreset::Classical, EqPreset::Classic]
        .into_iter()
        .zip(data(tried))
    {
        let set = Request::SetEqualizer(preset);
        assert!(encode_for(plain, set).is_err());
        // Version 1 has the command before the data, and two bytes of a sum.
        let frame = encode_for(open, set).unwrap();
        assert_eq!(frame[2..frame.len() - 2], [&[0xC4], &want[..]].concat());
    }
    assert!(encode_for(open, Request::SetSoundMode(SoundMode::Game)).is_err());
    assert!(encode_for(open, Request::NoiseControl).is_err());
}
