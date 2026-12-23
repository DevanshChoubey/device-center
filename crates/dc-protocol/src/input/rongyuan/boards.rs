//! Which command set a model has, and what of it may be changed.
//!
//! One byte means different things in the two sets, so a model whose set is not certain is asked nothing beyond
//! its id. Certain means: dniminenn/sharkfin 5402ec28, `app/src-tauri/data/devices.json` (`family`), and the chip
//! in the maker's name of the board in echtzeit-solutions/monsgeek-akko-linux b9bce32b, `data/devices.json`, say
//! the same. 4010 has another chip name; its owner's answers to sharkfin show the newer set
//! (`devices.extra.json`). Both lists come from the maker, so the dialog also has the keyboard prove its set
//! before it uses it.

use dc_core::input::LightEffect;

/// One of the two command sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Commands {
    /// The newer boards, called `gen2` in the sources.
    New,
    /// The older ones, called `yc500`.
    Old,
}

/// How a board writes its light, where someone saw it on that board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lights {
    /// The low half of byte 4 for one fixed colour. It differs from board to board.
    pub(super) fixed: u8,
    /// The same for all colours in turn.
    pub(super) rainbow: u8,
    /// The effects that may be set; none when the light is only read.
    pub(super) effects: &'static [LightEffect],
}

/// What someone changed on a real keyboard with this model id, and read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Tried {
    /// How many profiles were switched to; 0 when none was.
    pub(super) profiles: u8,
    /// Whether the sleep timers were changed.
    pub(super) sleep: bool,
    /// What is known of its light.
    pub(super) lights: Option<Lights>,
}

/// A model we may ask for its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Board {
    pub(super) id: u32,
    pub(super) commands: Commands,
    /// Whether it works without a cable, so that its sleep timers mean something.
    pub(super) wireless: bool,
    /// Whether its stored report rate is worth showing.
    pub(super) rate: bool,
    pub(super) tried: Tried,
}

/// Model ids of the newer set, by rising id, and whether both sleep timers are listed for the model (sharkfin).
#[rustfmt::skip]
static NEW: &[(u32, bool)] = &[
    (2247, true), (2268, false), (2270, false), (2299, true), (2304, false), (2305, true),
    (2306, true), (2307, true), (2308, true), (2352, false), (2356, true), (2370, true),
    (2381, false), (2387, true), (2453, true), (2464, false), (2472, false), (2536, true),
    (2552, false), (2581, true), (2585, true), (2600, false), (2601, true), (2619, true),
    (2633, true), (2648, false), (2650, true), (2660, true), (2679, true), (2721, true),
    (2743, true), (2755, false), (2769, true), (2782, false), (2785, true), (2792, true),
    (2793, true), (2798, true), (2811, true), (2819, true), (2833, true), (2839, true),
    (2844, false), (2845, true), (2852, true), (2871, true), (2874, true), (2881, true),
    (2885, true), (2901, true), (2902, false), (2903, true), (2924, false), (2935, true),
    (2938, true), (2942, false), (2949, true), (2968, true), (2978, true), (2982, false),
    (3052, false), (3086, false), (3091, true), (3099, false), (3105, true), (3113, false),
    (3123, false), (3162, true), (3163, true), (3187, false), (3200, false), (3221, true),
    (3269, true), (3270, false), (3273, true), (3275, true), (3299, true), (3300, true),
    (3321, false), (3322, false), (3334, false), (3341, true), (3357, true), (3359, true),
    (3378, false), (3401, true), (3402, false), (3424, true), (3429, false), (3460, true),
    (3463, false), (3640, true), (3643, true), (3650, false), (3722, true), (3773, true),
    (3779, true), (3782, true), (3785, true), (3791, true), (3800, true), (3813, true),
    (3815, true), (3820, false), (3827, true), (3842, true), (3853, true), (3869, true),
    (3900, true), (3906, true), (3951, false), (3956, true), (3964, true), (4010, true),
    (4031, true), (4049, false), (4060, false), (4088, false), (4158, true), (4176, true),
    (4177, true), (4208, true), (4211, true), (4212, true), (4341, false), (4372, false),
];

/// The same for the older set.
#[rustfmt::skip]
static OLD: &[(u32, bool)] = &[
    (594, true), (1023, true), (1042, true), (1168, true), (1200, true), (1215, true),
    (1280, true), (1343, true), (1395, true), (1419, true), (1466, false), (1528, true),
    (1588, true), (1604, true), (1637, true), (1674, false), (1679, false), (1714, true),
    (1724, true), (1923, true), (1933, true), (1967, true), (1996, true), (2567, true),
    (2735, false), (2950, true), (3039, false), (3160, true), (3161, true), (3296, false),
    (3368, false), (3369, false), (3656, false),
];

/// Models that store a report rate and do not go by it: measured on 2307, a FUN60 Ultra, and the maker's app does
/// not offer the rate for its class (`OpenFun60` 2da31a06, `docs/PROTOCOL.md` lines 31 and 111 to 123). Showing it
/// there would show a rate the keyboard does not have.
const RATE_NOT_USED: [u32; 6] = [2247, 2305, 2306, 2307, 2352, 2387];

/// What was tried on a real keyboard, by model id.
fn tried(id: u32) -> Tried {
    use LightEffect::{Breathing, Reactive, Spectrum, Static, Wave};
    match id {
        // MonsGeek FUN60 Ultra. inarisound/OpenFun60 2da31a06, docs/PROTOCOL.md lines 27, 32, 34 and 142.
        2307 => Tried {
            profiles: 4,
            sleep: true,
            lights: Some(Lights {
                fixed: 8,
                rainbow: 7,
                effects: &[Static, Breathing, Spectrum, Wave, Reactive],
            }),
        },
        // Akko MOD68. sharkfin 5402ec28, devices.extra.json: four profiles switched.
        3163 => Tried {
            profiles: 4,
            ..Tried::default()
        },
        // Akko Air01. The same file: four profiles switched, 7 seen as rainbow. Which other light values were
        // sent is not told, so its light is only read.
        4010 => Tried {
            profiles: 4,
            sleep: false,
            lights: Some(Lights {
                fixed: 8,
                rainbow: 7,
                effects: &[],
            }),
        },
        // Attack Shark X86. sharkfin 5402ec28, docs/PROTOCOL.md lines 105 to 111: the light written, read back and
        // restored. The effects are those STACKSKB/byakko and alkaiyali/keydous-nj81-linux also set on
        // keyboards of the older set. How many profiles were switched is not told.
        1967 => Tried {
            lights: Some(Lights {
                fixed: 7,
                rainbow: 8,
                effects: &[Static, Breathing, Wave],
            }),
            ..Tried::default()
        },
        _ => Tried::default(),
    }
}

/// The board with this model id; `None` when its command set is not certain.
pub(super) fn board(id: u32) -> Option<Board> {
    let find = |list: &'static [(u32, bool)]| {
        let at = list.binary_search_by_key(&id, |(known, _)| *known).ok()?;
        list.get(at).map(|(_, wireless)| *wireless)
    };
    let (commands, wireless) = find(NEW)
        .map(|w| (Commands::New, w))
        .or_else(|| find(OLD).map(|w| (Commands::Old, w)))?;
    Some(Board {
        id,
        commands,
        wireless,
        rate: !RATE_NOT_USED.contains(&id),
        tried: tried(id),
    })
}

#[cfg(test)]
pub(super) fn all() -> impl Iterator<Item = Board> {
    NEW.iter().chain(OLD).filter_map(|(id, _)| board(*id))
}

#[cfg(test)]
mod tests {
    use super::super::names::NAMES;
    use super::*;

    #[test]
    fn the_lists_are_in_order_share_no_id_and_name_every_board() {
        for list in [NEW, OLD] {
            assert!(list.windows(2).all(|w| w[0].0 < w[1].0));
        }
        assert!(OLD.iter().all(|(id, _)| NEW.iter().all(|n| n.0 != *id)));
        assert!(all().all(|b| NAMES.iter().any(|n| n.0 == b.id)));
    }

    // The two sources name another command set for these, or one of them none.
    #[test]
    fn a_model_with_an_uncertain_command_set_is_no_board() {
        for id in [
            0,
            969,
            2408,
            2730,
            2739,
            3263,
            3582,
            4311,
            4397,
            0x00FF_0000,
            u32::MAX,
        ] {
            assert_eq!(board(id), None, "{id}");
        }
    }
}
