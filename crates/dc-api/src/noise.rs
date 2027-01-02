//! The noise control mode of any brand, in one set of words, for a front end that shows devices
//! side by side (`dcx batteries`). A brand's page uses the brand's own modes.

use dc_core::{Brand, Reading};

use crate::bose::{AnrMode, AudioMode, BoseReadings};
use crate::cambridge::NoiseControl as Cambridge;
use crate::earbuds::{Choice, What};
use crate::edifier::NoiseMode as Edifier;
use crate::huawei::NoiseMode as Huawei;
use crate::jabra::NoiseMode as Jabra;
use crate::jbl::NoiseMode as Jbl;
use crate::nothing::NothingNoise;
use crate::oppo::NoiseMode as Oppo;
use crate::pixel::NoiseMode as Pixel;
use crate::sennheiser::NoiseMode as Sennheiser;
use crate::soundcore::AmbientMode;
use crate::vivo::NoiseMode as Vivo;
use crate::xiaomi::NoiseControl as Xiaomi;
use crate::{AncState, DeviceSnapshot, ListeningMode, NoiseControl as Galaxy};

/// What a device's noise control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Noise {
    /// Noise cancelling, at any level.
    NoiseCancelling,
    /// Ambient sound, for the makers that call it that (Sony, Samsung, JBL, Edifier).
    Ambient,
    /// Transparency, for the makers that call it that, awareness or hear-through.
    Transparency,
    /// The device chooses between them.
    Adaptive,
    /// Wind noise reduction.
    Wind,
    /// Neither.
    Off,
}

/// The mode the device last reported, never one asked for and not confirmed. `None` when the model
/// has no noise control the app reads, or is in a mode none of the words fits.
#[must_use]
pub fn noise(s: &DeviceSnapshot) -> Option<Reading<Noise>> {
    // The order of `json::readings`: a JBL device can be read over Fast Pair.
    if let Some(g) = &s.galaxy {
        word(&g.noise_control, |m| galaxy(*m.shown()))
    } else if let Some(p) = &s.pixel {
        word(&p.noise_control, |m| pixel_state(m.shown()))
    } else if let Some(g) = &s.gfps {
        word(&g.noise_control, |m| fast_pair(*m.shown()))
    } else if let Some(b) = &s.bose {
        bose(b)
    } else if let Some(n) = &s.nothing {
        word(&n.noise_control, |m| Some(nothing(*m.shown())))
    } else if let Some(c) = &s.soundcore {
        word(&c.ambient, |m| soundcore(*m.shown()))
    } else if let Some(o) = &s.oppo {
        word(&o.noise_control, |m| Some(oppo(*m.shown())))
    } else if let Some(c) = &s.cambridge {
        word(&c.noise_control, |m| Some(cambridge(*m)))
    } else if let Some(x) = &s.xiaomi {
        word(&x.noise_control, |m| xiaomi(*m.shown()))
    } else if let Some(h) = &s.sennheiser {
        // Where two switches decide what is heard, both are needed; on the other models neither
        // is known to win.
        let mode = h.noise_mode(crate::sennheiser::model_of(s)?)?;
        word(&mode, |m| Some(sennheiser(*m)))
    } else if let Some(a) = &s.airpods {
        word(&a.noise_control, |m| Some(airpods(*m.shown())))
    } else if let Some(e) = &s.edifier {
        word(&e.noise_control, |m| Some(edifier(*m.shown())))
    } else if let Some(v) = &s.vivo {
        word(&v.noise_control, |m| Some(vivo(*m.shown())))
    } else if let Some(e) = &s.earbuds {
        word(e.get(What::Noise)?, |m| earbuds(*m.shown()))
    } else if let Some(j) = &s.jbl {
        word(&j.noise_control, |m| jbl(*m.shown()))
    } else if let Some(h) = &s.huawei {
        word(&h.noise_control, |m| Some(huawei(*m.shown())))
    } else if let Some(j) = &s.jabra {
        word(&j.noise_mode, |m| Some(jabra(*m.shown())))
    } else if s.brand == Some(Brand::Sony) {
        word(&s.listening, |m| Some(sony(m.shown().mode)))
    } else {
        None
    }
}

/// The reading in words. What the model lacks is no reading, and so is a mode without a word.
fn word<T>(r: &Reading<T>, of: impl Fn(&T) -> Option<Noise>) -> Option<Reading<Noise>> {
    match r {
        Reading::Value { value, freshness } => of(value).map(|value| Reading::Value {
            value,
            freshness: *freshness,
        }),
        Reading::Unsupported { .. } => None,
        Reading::Error(e) => Some(Reading::Error(e.clone())),
    }
}

fn sony(m: ListeningMode) -> Noise {
    match m {
        ListeningMode::NoiseCancelling => Noise::NoiseCancelling,
        ListeningMode::Ambient => Noise::Ambient,
        ListeningMode::Wind => Noise::Wind,
        ListeningMode::Off => Noise::Off,
    }
}

fn galaxy(m: Galaxy) -> Option<Noise> {
    match m {
        Galaxy::Off => Some(Noise::Off),
        Galaxy::NoiseReduction => Some(Noise::NoiseCancelling),
        Galaxy::Ambient => Some(Noise::Ambient),
        Galaxy::Adaptive => Some(Noise::Adaptive),
        Galaxy::Unknown(_) => None,
    }
}

fn pixel_state(m: &crate::pixel::AncState) -> Option<Noise> {
    match m {
        crate::pixel::AncState::Known(mode) => Some(match mode {
            Pixel::Off => Noise::Off,
            Pixel::Transparency => Noise::Transparency,
            Pixel::NoiseCancelling => Noise::NoiseCancelling,
            Pixel::Adaptive => Noise::Adaptive,
        }),
        crate::pixel::AncState::Unavailable | crate::pixel::AncState::Unknown(_) => None,
    }
}

fn fast_pair(m: AncState) -> Option<Noise> {
    match m {
        AncState::Off => Some(Noise::Off),
        AncState::Transparency => Some(Noise::Transparency),
        AncState::Adaptive => Some(Noise::Adaptive),
        AncState::NoiseCancelling => Some(Noise::NoiseCancelling),
        AncState::Unknown(_) => None,
    }
}

/// The `QuietComfort` 35 family reports noise cancelling itself; the later models an audio mode, of
/// which Quiet and Aware are the two that say what it does.
fn bose(b: &BoseReadings) -> Option<Reading<Noise>> {
    let anr = word(&b.anr, |m| match m.shown() {
        AnrMode::Off => Some(Noise::Off),
        AnrMode::Low | AnrMode::High => Some(Noise::NoiseCancelling),
        AnrMode::Unknown(_) => None,
    });
    match &b.anr {
        Reading::Unsupported { .. } => word(&b.audio_mode, |m| bose_mode(*m.shown())),
        Reading::Value { .. } | Reading::Error(_) => anr,
    }
}

fn bose_mode(m: AudioMode) -> Option<Noise> {
    // The names of the model table (`bose/models.rs`), an open list: Immersion and a mode the user
    // made can have any noise cancelling level.
    match m.name {
        Some("Quiet") => Some(Noise::NoiseCancelling),
        Some("Aware") => Some(Noise::Transparency),
        Some(_) | None => None,
    }
}

fn nothing(m: NothingNoise) -> Noise {
    match m {
        NothingNoise::Off => Noise::Off,
        NothingNoise::Transparency => Noise::Transparency,
        // The adaptive one is a level of noise cancelling.
        NothingNoise::NoiseCancelling
        | NothingNoise::AncLow
        | NothingNoise::AncMid
        | NothingNoise::AncHigh
        | NothingNoise::AncAdaptive => Noise::NoiseCancelling,
    }
}

fn soundcore(m: AmbientMode) -> Option<Noise> {
    match m {
        AmbientMode::NoiseCancelling => Some(Noise::NoiseCancelling),
        AmbientMode::Transparency => Some(Noise::Transparency),
        // Soundcore's word for neither.
        AmbientMode::Normal => Some(Noise::Off),
        AmbientMode::Unknown(_) => None,
    }
}

fn oppo(m: Oppo) -> Noise {
    match m {
        Oppo::Off => Noise::Off,
        Oppo::Transparency => Noise::Transparency,
        Oppo::NoiseCancelling { .. } => Noise::NoiseCancelling,
        Oppo::Adaptive => Noise::Adaptive,
    }
}

fn cambridge(m: Cambridge) -> Noise {
    match m {
        Cambridge::Off => Noise::Off,
        Cambridge::NoiseCancelling => Noise::NoiseCancelling,
        Cambridge::Transparency => Noise::Transparency,
    }
}

fn xiaomi(m: Xiaomi) -> Option<Noise> {
    match m {
        Xiaomi::Off => Some(Noise::Off),
        Xiaomi::NoiseCancelling => Some(Noise::NoiseCancelling),
        Xiaomi::Transparency => Some(Noise::Transparency),
        Xiaomi::Unknown(_) => None,
    }
}

fn sennheiser(m: Sennheiser) -> Noise {
    match m {
        Sennheiser::NoiseCancelling => Noise::NoiseCancelling,
        Sennheiser::Transparency => Noise::Transparency,
        Sennheiser::Off => Noise::Off,
    }
}

fn airpods(m: crate::airpods::NoiseMode) -> Noise {
    match m {
        crate::airpods::NoiseMode::Off => Noise::Off,
        crate::airpods::NoiseMode::NoiseCancelling => Noise::NoiseCancelling,
        crate::airpods::NoiseMode::Transparency => Noise::Transparency,
        crate::airpods::NoiseMode::Adaptive => Noise::Adaptive,
    }
}

fn edifier(m: Edifier) -> Noise {
    match m {
        Edifier::Ambient => Noise::Ambient,
        Edifier::Off => Noise::Off,
        Edifier::Wind => Noise::Wind,
        Edifier::NoiseCancelling
        | Edifier::Deep
        | Edifier::Comfort
        | Edifier::Light
        | Edifier::Broadband
        | Edifier::Adaptive => Noise::NoiseCancelling,
    }
}

/// The other values are kinds of noise cancelling, each with its own place on the list of its model.
const fn earbuds(m: Choice) -> Option<Noise> {
    match m {
        Choice::NoiseCancelling
        | Choice::Level(_)
        | Choice::Wind
        | Choice::Strong
        | Choice::Mild
        // the scenes of the Bowie MH1
        | Choice::Indoor
        | Choice::Outdoor
        | Choice::Commuting
        | Choice::Travelling => Some(Noise::NoiseCancelling),
        Choice::Off => Some(Noise::Off),
        // The last two are kinds of it, on 1MORE.
        Choice::Transparency | Choice::Full | Choice::Voice => Some(Noise::Transparency),
        Choice::Adaptive => Some(Noise::Adaptive),
        Choice::AmbientAware => Some(Noise::Ambient),
        Choice::On
        | Choice::EarAdaptive
        | Choice::Standard
        | Choice::Balanced
        | Choice::Traffic
        | Choice::Natural
        | Choice::Automatic
        | Choice::Left
        | Choice::Right
        | Choice::Minutes(_)
        | Choice::Never
        | Choice::Nothing
        | Choice::PlayPause
        | Choice::Next
        | Choice::Previous
        | Choice::VolumeUp
        | Choice::VolumeDown
        | Choice::Assistant
        | Choice::GameMode
        | Choice::NoiseControl
        | Choice::NoiseSwitch
        | Choice::Redial
        | Choice::SpatialAudio
        | Choice::Bass
        | Choice::HighQuality
        | Choice::Pause
        | Choice::PauseAndPlay
        | Choice::Attention
        | Choice::Slot(_)
        | Choice::Step(_)
        | Choice::TalkThru
        | Choice::Spoken
        | Choice::Tones
        | Choice::LowLatency
        | Choice::HighStability
        | Choice::Music
        | Choice::Video
        | Choice::Preset(_)
        | Choice::Curve(_)
        | Choice::Unknown(_) => None,
    }
}

fn vivo(m: Vivo) -> Noise {
    match m {
        Vivo::NoiseCancelling => Noise::NoiseCancelling,
        Vivo::Off => Noise::Off,
        Vivo::Transparency => Noise::Transparency,
    }
}

fn jbl(m: Jbl) -> Option<Noise> {
    match m {
        Jbl::NoiseCancelling => Some(Noise::NoiseCancelling),
        Jbl::AmbientAware => Some(Noise::Ambient),
        // Lowers the music for a conversation: none of the words.
        Jbl::TalkThru => None,
        Jbl::Off => Some(Noise::Off),
    }
}

fn huawei(m: Huawei) -> Noise {
    match m {
        Huawei::Off => Noise::Off,
        Huawei::NoiseCancelling => Noise::NoiseCancelling,
        Huawei::Awareness => Noise::Transparency,
    }
}

fn jabra(m: Jabra) -> Noise {
    match m {
        Jabra::Off => Noise::Off,
        Jabra::HearThrough => Noise::Transparency,
        Jabra::Anc => Noise::NoiseCancelling,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dc_core::{DeviceId, Freshness, ReadError, Timestamp, WriteState};

    fn reading<T>(value: T) -> Reading<T> {
        Reading::Value {
            value,
            freshness: Freshness::Live {
                received_at: Timestamp::from_millis(5),
            },
        }
    }

    // derived-doc: docs/json.md, "Batteries", `noise`, against the mode names of each brand's table.
    #[test]
    fn each_brand_s_modes_have_the_word_of_the_docs() {
        assert_eq!(sony(ListeningMode::Wind), Noise::Wind);
        assert_eq!(sony(ListeningMode::Ambient), Noise::Ambient);
        assert_eq!(galaxy(Galaxy::NoiseReduction), Some(Noise::NoiseCancelling));
        assert_eq!(galaxy(Galaxy::Unknown(9)), None);
        assert_eq!(pixel_state(&crate::pixel::AncState::Unavailable), None);
        assert_eq!(nothing(NothingNoise::AncAdaptive), Noise::NoiseCancelling);
        assert_eq!(soundcore(AmbientMode::Normal), Some(Noise::Off));
        assert_eq!(jbl(Jbl::TalkThru), None);
        assert_eq!(jabra(Jabra::HearThrough), Noise::Transparency);
        assert_eq!(huawei(Huawei::Awareness), Noise::Transparency);
        let bose = |name| bose_mode(AudioMode { index: 0, name });
        assert_eq!(bose(Some("Quiet")), Some(Noise::NoiseCancelling));
        assert_eq!(bose(Some("Aware")), Some(Noise::Transparency));
        assert_eq!((bose(Some("Immersion")), bose(None)), (None, None));
    }

    // Rule A5: a change on its way is not what the device does.
    #[test]
    fn a_pending_change_is_not_the_mode() {
        let id = DeviceId::from_bytes([1; 16]);
        let mut s = DeviceSnapshot::not_connected(id, None, Some("WH-1000XM4"), None);
        assert_eq!(noise(&s), None, "no brand: no noise control is known");
        s.brand = Some(Brand::Sony);
        assert_eq!(noise(&s), Some(Reading::Error(ReadError::NotConnected)));
        let mode = |mode| crate::NcAsmSetting {
            mode,
            focus_on_voice: false,
            ambient_level: 0,
        };
        s.listening = reading(WriteState::Pending {
            requested: mode(ListeningMode::Off),
            last_confirmed: mode(ListeningMode::Ambient),
            since: Timestamp::from_millis(6),
        });
        assert_eq!(noise(&s), Some(reading(Noise::Ambient)));
    }
}
