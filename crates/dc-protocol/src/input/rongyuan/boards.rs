//! Which command set a model has, and what of it may be changed.
//!
//! One byte means different things in the two sets, so a model whose set is not certain is asked nothing beyond
//! its id. Certain means that the keyboard itself showed it ([`super::seen`]), or that two lists agree: dniminenn/sharkfin 5402ec28, `app/src-tauri/data/devices.json` (`family`), and the chip
//! in the maker's name of the board in echtzeit-solutions/monsgeek-akko-linux b9bce32b, `data/devices.json`, say
//! the same. 4010 has another chip name; its owner's answers to sharkfin show the newer set
//! (`devices.extra.json`). So do those of a 3013 (`GhadiSaab/akko-air01-linux` e70559dc, `docs/PROTOCOL.md` lines 1 to
//! 12), and those of a 983 the older one (`kaskabayev/monsgeek-m1w-switch` 5921bc42, `README.md` lines 16 and 45 to
//! 56), and those of a 2730 (`Prog-Vinsu/k86-screen-config` 2df93f4, `README.md` line 56), a 3451
//! (`rouri404/dorsal` 237f5c9, `docs/protocol.md`) and a 3461 (`kaiizu/openkey` 251ddea, `docs/PROTOCOL.md`) the newer
//! one.
//!
//! A board whose name says YC3123 is of the newer set, too: `family` says so for all 128 of that chip, sharkfin read it in the firmware of
//! two (`docs/PROTOCOL.md` lines 1021 to 1026), five models of it showed it themselves (2730, 2895, 3013, 3451, 3461), and
//! ravileal/epomaker-linux 792cf516 has the same from another program of the maker (`inventory.json`, `protoFamily`). For RY6602, RY6609 and
//! PAN1086 there is one real keyboard or none, and YC3121 is of both sets: those stay out.
//!
//! Both lists come from the maker, so the dialog also has the keyboard prove its set
//! before it uses it.

use dc_core::input::LightEffect;

use super::seen::seen;

/// One of the two command sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Commands {
    /// The newer boards, called `gen2` in the sources.
    New,
    /// The older ones, called `yc500`.
    Old,
}

/// What is known of the light of a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Lights {
    /// The low half of byte 4 for one fixed colour, and for all colours in turn. They differ from board to board.
    pub(super) colours: Option<(u8, u8)>,
    /// The effects that may be set.
    pub(super) effects: &'static [LightEffect],
    /// Whether the brightness may be set.
    pub(super) brightness: bool,
    /// Whether that of the light at its sides may be: only where the person found out on this keyboard that it works.
    pub(super) sides: bool,
    /// The bytes for the slowest and the fastest speed.
    pub(super) speeds: Option<(u8, u8)>,
}

/// 7 is fixed and 8 all colours, as on most boards.
const USUAL: Option<(u8, u8)> = Some((7, 8));
/// The other way round, as on most of Akko and `MonsGeek`.
const TURNED: Option<(u8, u8)> = Some((8, 7));

/// Settings of one model: those that may be changed, or those someone was seen to change on a real one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Changes {
    /// How many profiles can be switched to; 0 for none.
    pub(super) profiles: u8,
    /// The sleep timers.
    pub(super) sleep: bool,
    /// The debounce.
    pub(super) debounce: bool,
    /// The options.
    pub(super) options: bool,
    /// Its light.
    pub(super) lights: Lights,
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
    /// What may be changed: what was seen on this model, and what two separate sources say of its command set.
    pub(super) may: Changes,
    /// What someone changed on a real keyboard with this model id, and read back.
    pub(super) seen: Changes,
}

/// Model ids of the newer set, by rising id, and whether both sleep timers are listed for the model (sharkfin).
#[rustfmt::skip]
static NEW: &[(u32, bool)] = &[
    (2247, true), (2268, false), (2270, false), (2299, true), (2304, false), (2305, true),
    (2306, true), (2307, true), (2308, true), (2352, false), (2356, true), (2370, true),
    (2381, false), (2387, true), (2453, true), (2464, false), (2472, false), (2536, true),
    (2552, false), (2581, true), (2585, true), (2600, false), (2601, true), (2619, true),
    (2633, true), (2648, false), (2650, true), (2660, true), (2679, true), (2721, true),
    (2730, true), (2739, true), (2743, true), (2755, false), (2769, true), (2782, false),
    (2785, true), (2786, true), (2792, true), (2793, true), (2798, true), (2804, true),
    (2811, true), (2819, true), (2833, true), (2839, true), (2844, false), (2845, true),
    (2852, true), (2864, true), (2871, true), (2874, true), (2881, true), (2885, true),
    (2901, true), (2902, false), (2903, true), (2924, false), (2934, true), (2935, true),
    (2938, true), (2942, false), (2949, true), (2952, true), (2968, true), (2978, true),
    (2982, false), (3008, true), (3013, true), (3031, true), (3034, true), (3052, false),
    (3086, false), (3091, true), (3099, false), (3105, true), (3113, false), (3123, false),
    (3130, false), (3147, true), (3162, true), (3163, true), (3187, false), (3200, false),
    (3221, true), (3245, true), (3269, true), (3270, false), (3273, true), (3275, true),
    (3285, true), (3299, true), (3300, true), (3321, false), (3322, false), (3334, false),
    (3341, true), (3357, true), (3359, true), (3378, false), (3401, true), (3402, false),
    (3424, true), (3429, false), (3451, true), (3452, true), (3460, true), (3461, true),
    (3463, false), (3504, true), (3640, true), (3643, true), (3650, false), (3722, true),
    (3773, true), (3779, true), (3782, true), (3785, true), (3791, true), (3800, true),
    (3813, true), (3815, true), (3820, false), (3827, true), (3842, true), (3853, true),
    (3869, true), (3900, true), (3906, true), (3951, false), (3956, true), (3964, true),
    (4010, true), (4031, true), (4049, false), (4060, false), (4088, false), (4158, true),
    (4176, true), (4177, true), (4208, true), (4211, true), (4212, true), (4341, false),
    (4372, false),
];

/// The same for the older set.
#[rustfmt::skip]
static OLD: &[(u32, bool)] = &[
    (594, true), (983, true), (1023, true), (1042, true), (1168, true), (1200, true),
    (1215, true), (1280, true), (1343, true), (1395, true), (1419, true), (1466, false),
    (1528, true), (1588, true), (1604, true), (1637, true), (1674, false), (1679, false),
    (1714, true), (1724, true), (1923, true), (1933, true), (1967, true), (1996, true),
    (2567, true), (2735, false), (2950, true), (3039, false), (3160, true), (3161, true),
    (3296, false), (3368, false), (3369, false), (3656, false),
];

/// Boards of the newer set with a light at their sides, by rising id: `hasSideLight` in the maker's own list of models, as
/// echtzeit-solutions/monsgeek-akko-linux b9bce32b has it (`data/devices.json`). A board without one answers the question for it, too.
#[rustfmt::skip]
const SIDES: &[u32] = &[
    2356, 2721, 2730, 2743, 2845, 2852, 2881, 2924, 2935, 2968, 3013, 3086,
    3099, 3105, 3123, 3130, 3200, 3221, 3269, 3270, 3357, 3359, 3424, 3452,
    3460, 3461, 3463, 3640, 3643, 3650, 4010, 4049,
];

/// Whether this board has a light at its sides whose commands are known ([`super::settings::trial`]).
pub(super) fn has_sides(board: Board) -> bool {
    board.commands == Commands::New && SIDES.binary_search(&board.id).is_ok()
}

/// Models that store a report rate and do not go by it: measured on 2307, a FUN60 Ultra, and the maker's app does
/// not offer the rate for its class (`OpenFun60` 2da31a06, `docs/PROTOCOL.md` lines 31 and 105 to 126). Showing it
/// there would show a rate the keyboard does not have.
const RATE_NOT_USED: [u32; 7] = [2247, 2305, 2306, 2307, 2352, 2387, 2505];

/// `MonsGeek` M1 V5 TMR with cable id 38EE:0040: 4211 (ISO) and 4212 (ANSI).
///
/// The owner of a 4211 with firmware 5.01 switched its profiles and light effects, and changed debounce and options,
/// read back. Which option is not told; what each byte of them means was read in the firmware of the 4211 (`PlayerintheBUG/monsgeek-m1-v5-tmr-iso-driver-linux` 1f28144e: `WEBDRIVER-PLAN.md` lines 293 to 314,
/// `ui/PROTOCOLLO.md`, commit 473586e). The sleep timers were not tried on it: that source read in the firmware of
/// 4211 what the command does, and `OpenFun60` changed them on a 2307, which has the same module in the maker's app
/// (sharkfin, `led-flags.vendor.json`: 5b054c21 for all three).
///
/// 4212 is the same entry in the lists of sharkfin and of monsgeek-akko-linux but for the key layout and one letter
/// of the board name.
const M1_V5: [u32; 2] = [4211, 4212];

/// What is known of the light of a model, and from whom. Sources as in [`seen_changes`].
fn lights(id: u32) -> Lights {
    use LightEffect::{Breathing, Reactive, Spectrum, Static, Wave};
    let seen = |colours, effects| Lights {
        colours,
        effects,
        ..Lights::default()
    };
    match id {
        // MonsGeek FUN60 Ultra. OpenFun60 2da31a06, docs/PROTOCOL.md lines 32 and 143.
        2307 => Lights {
            colours: TURNED,
            effects: &[Static, Breathing, Spectrum, Wave, Reactive],
            brightness: true,
            speeds: Some((4, 0)),
            sides: false,
        },
        // MonsGeek M1 V5 TMR, see `M1_V5`. What is one fixed colour is not settled: its driver says 7, sharkfin 8.
        4211 | 4212 => Lights {
            colours: None,
            effects: &[Static, Breathing, Spectrum, Wave, Reactive],
            brightness: true,
            speeds: Some((4, 0)),
            sides: false,
        },
        // Attack Shark X85 PRO. rouri404/dorsal 237f5c9, docs/protocol.md lines 45, 55 to 57 and 143. EPOMAKER HE75 V2.
        // masternazz/he75-toolkit a057e15, README.md lines 8 and 38, light.ps1 line 4. YUNZII RT75 PRO. rt75-studio
        // 657f7dc, CLAUDE.md lines 120 to 123.
        // Attack Shark R85HE. attackshark-r85he-linux 0a57d208, README.md line 68: effects, brightness, speed and
        // colour, by the maker's own app.
        2865 | 3123 | 3451 | 3518 => Lights {
            colours: USUAL,
            effects: &[Static, Breathing, Spectrum, Wave, Reactive],
            brightness: true,
            speeds: Some((4, 0)),
            sides: false,
        },
        // Attack Shark X820 Ultra. kaiizu/openkey 251ddea, docs/PROTOCOL.md lines 148 to 155 and 371: the brightness.
        3461 => Lights {
            brightness: true,
            ..seen(USUAL, &[])
        },
        // YUNZII B75 PRO. hotross/yunzii-led 7c7c060, README.md lines 15, 37 to 41 and 95 to 102. All colours are 6
        // there.
        1882 => Lights {
            colours: Some((7, 6)),
            effects: &[Static, Breathing, Wave, Reactive],
            brightness: true,
            speeds: Some((5, 1)),
            sides: false,
        },
        // Attack Shark K86. mehmetnadir/keyboard-studio 0c940d7f, .claude/docs/feature-parity.md line 10 and
        // Sources/KeyboardKit/RoyuanProtocol.swift line 63.
        // The speed: PedrocaODev/ashk86 54b38cc, docs/protocol-js.md line 65.
        1168 => Lights {
            brightness: true,
            speeds: Some((5, 1)),
            ..seen(USUAL, &[Static, Breathing, Wave])
        },
        // Akko Air01. akko-air01-linux e70559dc, docs/PROTOCOL.md lines 41 to 71; its owner saw the fixed colour.
        3013 => seen(TURNED, &[Static, Breathing, Wave]),
        // Akko MOD007B ISO HE. Diddlik/hallforge 96198ba4, docs/hardware-compatibility.md: the brightness was changed
        // with an effect that has no name here.
        1778 => Lights {
            colours: TURNED,
            brightness: true,
            ..Lights::default()
        },
        // Attack Shark X86. sharkfin 5402ec28, docs/PROTOCOL.md lines 105 to 111 and 253 to 259: written, read back and
        // restored. The effects are those byakko and keydous-nj81-linux also set on keyboards of the older set.
        1967 => Lights {
            colours: USUAL,
            effects: &[Static, Breathing, Wave],
            brightness: true,
            speeds: Some((5, 1)),
            sides: false,
        },
        // Menel Nia87. byakko b5dfb924, docs/lighting-protocol.md and Research/configuration-fault-verification.md
        // lines 306 to 334. It and sharkfin differ on the scale of the speed.
        2399 => seen(USUAL, &[Static, Wave]),
        // A fixed colour and all colours were set and seen.
        655 | 909 | 1074 | 1798 | 2379 => seen(USUAL, &[Static]),
        4010 => seen(TURNED, &[Static]),
        // Which one is all colours was seen; what else was sent is not told.
        742 | 762 | 840 | 1265 | 1768 | 3489 => seen(USUAL, &[]),
        1042 | 2505 => seen(TURNED, &[]),
        // The brightness was set, read back and restored.
        2403 => Lights {
            brightness: true,
            ..Lights::default()
        },
        _ => Lights::default(),
    }
}

/// What was tried on a real keyboard, by model id. Where no other source is named: sharkfin 5402ec28,
/// `devices.extra.json`, `_evidence` of that id.
fn seen_changes(id: u32) -> Changes {
    let profiles = match id {
        // Four profiles switched. 2307: OpenFun60 2da31a06, docs/PROTOCOL.md line 27.
        // 983: monsgeek-m1w-switch 5921bc42, README.md line 52. 3013: akko-air01-linux e70559dc, docs/PROTOCOL.md line
        // 23. 3123: TarikTopalovic/attackshark-r85he-linux 0a57d208, README.md line 66.
        // 2865: umarhamzy/rt75-studio 657f7dc, CLAUDE.md lines 106 to 113. 3804: SqrtMz/sk75-tmr-driver 14d92c2,
        // PROTOCOL.md lines 449 to 454.
        655 | 2865 | 3804 | 983 | 3013 | 3123 | 742 | 762 | 840 | 909 | 1074 | 1265 | 1768
        | 1798 | 1819 | 1855 | 2307 | 2379 | 2505 | 3163 | 3489 | 4010 | 4211 | 4212 | 4258 => 4,
        // kaiizu/openkey 251ddea, docs/PROTOCOL.md line 376.
        3461 => 2,
        _ => 0,
    };
    Changes {
        profiles,
        // OpenFun60, line 34; rt75-studio 657f7dc, CLAUDE.md line 113; dorsal 237f5c9, docs/protocol.md lines 55 to 57;
        // and `M1_V5`.
        sleep: matches!(id, 2307 | 2865 | 3451) || M1_V5.contains(&id),
        // OpenFun60, line 30; dorsal, the same lines; and `M1_V5`.
        debounce: matches!(id, 2307 | 3451) || M1_V5.contains(&id),
        // 2949: monsgeek-akko-linux b9bce32b, docs/PROTOCOL.md lines 490 to 497.
        options: id == 2949 || M1_V5.contains(&id),
        lights: lights(id),
    }
}

/// The five effects both command sets number alike: sharkfin, `docs/PROTOCOL.md`, and for the newer set hallboard
/// e44694eb, `hallboard/protocol.py` lines 32 to 38, for the older one keydous-nj81-linux 9853de72,
/// `keydous/protocol.py` lines 333 to 360.
const EFFECTS: &[LightEffect] = &[
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
    LightEffect::Wave,
    LightEffect::Reactive,
];
/// The same without the one that lights a pressed key: on the older set keydous-nj81-linux says that its colour byte
/// is something else (the same file, lines 361 to 380).
const EFFECTS_OLD: &[LightEffect] = &[
    LightEffect::Static,
    LightEffect::Breathing,
    LightEffect::Spectrum,
    LightEffect::Wave,
];

/// Models whose light stays as it is. 1151, Keydous NJ87: it gives a colour back darker than it was sent (sharkfin,
/// `devices.extra.json`), so each change would darken it more. 2299, `MonsGeek` FUN60: the maker's own name of its
/// board says that it has none (`ry5088_fun60_nolight`).
const NO_LIGHT: [u32; 2] = [1151, 2299];

/// Models of the older set for which sharkfin's list does not say that the keyboard has a debounce to set.
#[rustfmt::skip]
const NO_DEBOUNCE: [u32; 24] = [
    69, 138, 447, 768, 909, 946, 983, 1025, 1042, 1192, 1259, 1466, 1549, 1604, 1637, 1694, 1721, 1748, 1778, 1951,
    2399, 2567, 3160, 3161,
];

/// The fixed colour and all colours, where the firmware of the model (sharkfin, `led-flags.json`) and the maker's app
/// (`led-flags.vendor.json`) say the same. For 2268 they do not; for every other model only the app is known.
fn colours_told_twice(id: u32) -> Option<(u8, u8)> {
    match id {
        2730 | 2755 => USUAL,
        594 | 2782 | 2874 | 2949 => TURNED,
        _ => None,
    }
}

/// How many profiles both sharkfin's list and `data/devices.json` of monsgeek-akko-linux give a model, the smaller
/// number where they differ. The keyboards of [`super::seen`] are only in the first, but for a few. 0 when not told.
fn profiles_told(id: u32, listed: bool) -> u8 {
    match id {
        1466 | 2782 | 2811 | 2845 | 2874 | 2949 | 3162 | 3163 | 3221 | 3270 | 3300 | 3341
        | 3378 | 3461 | 3518 | 4158 | 4211 | 4212 => 2,
        1168 | 1343 | 1679 | 1724 | 1882 | 1967 | 1996 | 2268 | 2552 | 2730 | 2935 | 2938
        | 2942 | 3086 | 3334 | 3451 | 2934 | 2952 | 3008 | 3031 | 3504 => 3,
        2255 | 2865 | 2895 | 3417 | 3804 => 4,
        _ if listed => 4,
        _ => 0,
    }
}

/// What may be changed on a model whose command set is certain: what was `seen` on it, and what two separate sources
/// say of that set. Which sources: beside each command in [`super::SENT`], and in `docs/input-id-audit.md`.
///
/// Not of the older set: the sleep timers (their command is never sent), the options (the sources differ on them) and
/// the speed of the light (sharkfin counts it from 1 to 5, keydous-nj81-linux from 0 to 4).
fn may_change(id: u32, commands: Commands, listed: bool, seen: Changes) -> Changes {
    let new = commands == Commands::New;
    let lights = if NO_LIGHT.contains(&id) {
        Lights::default()
    } else {
        let reactive = new || seen.lights.effects.contains(&LightEffect::Reactive);
        Lights {
            colours: seen.lights.colours.or_else(|| colours_told_twice(id)),
            effects: if reactive { EFFECTS } else { EFFECTS_OLD },
            brightness: true,
            speeds: if new {
                Some((4, 0))
            } else {
                seen.lights.speeds
            },
            sides: false,
        }
    };
    Changes {
        profiles: seen.profiles.max(profiles_told(id, listed)),
        sleep: new,
        debounce: new || !NO_DEBOUNCE.contains(&id),
        options: new,
        lights,
    }
}

/// The board with this model id; `None` when its command set is not certain.
pub(super) fn board(id: u32) -> Option<Board> {
    let find = |list: &'static [(u32, bool)]| {
        let at = list.binary_search_by_key(&id, |(known, _)| *known).ok()?;
        list.get(at).map(|(_, wireless)| *wireless)
    };
    let listed = find(NEW)
        .map(|w| (Commands::New, w))
        .or_else(|| find(OLD).map(|w| (Commands::Old, w)));
    let (commands, wireless) =
        listed.or_else(|| seen(id).map(|(commands, wireless, _)| (commands, wireless)))?;
    let changed = seen_changes(id);
    Some(Board {
        id,
        commands,
        wireless,
        rate: !RATE_NOT_USED.contains(&id),
        may: may_change(id, commands, listed.is_some(), changed),
        seen: changed,
    })
}

#[cfg(test)]
pub(super) fn all() -> impl Iterator<Item = Board> {
    let listed = NEW.iter().chain(OLD).map(|(id, _)| *id);
    let seen = super::seen::SEEN.iter().map(|row| row.0);
    listed.chain(seen).filter_map(board)
}

#[cfg(test)]
mod tests {
    use super::super::names::{NAMES, name_of};
    use super::super::seen::SEEN;
    use super::*;

    #[test]
    fn the_lists_are_in_order_share_no_id_and_name_every_board() {
        for list in [NEW, OLD] {
            assert!(list.windows(2).all(|w| w[0].0 < w[1].0));
        }
        assert!(OLD.iter().all(|(id, _)| NEW.iter().all(|n| n.0 != *id)));
        assert!(SEEN.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(SIDES.windows(2).all(|w| w[0] < w[1]));
        assert!(SIDES.iter().all(|id| board(*id).is_some_and(has_sides)));
        // The light of these is left alone.
        assert!(NO_LIGHT.iter().all(|id| !SIDES.contains(id)));
        let twice = |id: u32| NAMES.iter().any(|n| n.0 == id);
        assert!(SEEN.iter().all(|row| !twice(row.0)));
        assert!(all().all(|b| name_of(b.id).is_some()));
    }

    // The two sources name another command set for these, or one of them none.
    #[test]
    fn a_model_with_an_uncertain_command_set_is_no_board() {
        for id in [
            0,
            969,
            2408,
            1991,
            2655,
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
