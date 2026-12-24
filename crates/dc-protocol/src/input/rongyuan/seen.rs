//! Models of any maker whose owner had one read, so that the keyboard itself said its model id and answered as
//! one of the two command sets does.
//!
//! dniminenn/sharkfin 5402ec28, `app/src-tauri/data/devices.extra.json` (`_evidence` of each id); 3417,
//! ravileal/epomaker-linux 792cf516, `docs/HARDWARE-LOG.md` line 3; 1778, `Diddlik/hallforge` 96198ba4, `docs/hardware-compatibility.md`; 1882, `hotross/yunzii-led`
//! 7c7c060, `README.md`; 2255, `jazz-crab/ak680-max` f83986d, `PROVISIONING.md` line 76; 2865, `umarhamzy/rt75-studio`
//! 657f7dc, `CLAUDE.md`; 2895, `Ccalibur/rt85-manager` 47107a4, `AGENTS.md` lines 294 to 296; 3518,
//! `masternazz/he75-toolkit` a057e15, `README.md` line 11; 3804, `SqrtMz/sk75-tmr-driver` 14d92c2, `PROTOCOL.md` line
//! 127. The ids that two lists of the maker name are in
//! [`super::names`] and [`super::boards`].

use super::boards::Commands::{self, New, Old};

/// Id, command set, whether its sleep timers mean something, name; by rising id.
#[rustfmt::skip]
pub(super) static SEEN: &[(u32, Commands, bool, &str)] = &[
    (69, Old, false, "Akko 3098B"),
    (138, Old, false, "Akko MOD003"),
    (391, Old, true, "CoolKiller CK75"),
    (447, Old, true, "Akko 3068B Plus"),
    (524, Old, false, "SIKAKEYB SK5"),
    (606, Old, true, "Akko ACR75 v2"),
    (655, Old, true, "Keydous NJ80 AP500"),
    (742, Old, true, "EPOMAKER TH80"),
    (762, Old, true, "FEKER IK75 PRO"),
    (768, Old, true, "ROYALAXE L98"),
    (840, Old, true, "OUSAID DK67 V2"),
    (909, Old, false, "ROYALAXE Y98"),
    (946, Old, false, "EPOMAKER RT100"),
    (957, Old, true, "Darmoshark Top75"),
    (1025, Old, true, "Attack Shark X65HE"),
    (1033, Old, true, "Akko 5075B Plus-S"),
    (1074, Old, true, "Kwumsy K3"),
    (1087, Old, true, "KOODO Solar"),
    (1151, Old, true, "Keydous NJ87"),
    (1192, Old, true, "KiiP Y87"),
    (1259, Old, true, "Keydous NJ98-CP"),
    (1265, Old, false, "EPOMAKER RT100"),
    (1478, Old, true, "VGN A75"),
    (1549, Old, true, "Monka A75"),
    (1694, Old, true, "AJAZZ AK820 MAX"),
    (1721, Old, true, "Machenike K600-B82"),
    (1748, Old, false, "EPOMAKER Cypher 81"),
    (1768, Old, true, "KiiBoom KiiBoom81 V3"),
    (1778, Old, true, "Akko MOD007B ISO HE"),
    (1798, Old, true, "Akko MU01"),
    (1819, Old, true, "Gamakay TK75-PRO"),
    (1855, Old, true, "Luminkey60 Pro"),
    (1882, Old, true, "YUNZII B75 PRO"),
    (1951, Old, true, "ROYUAN Sky100Pro"),
    (2045, Old, true, "Typhoon Ultimate TKL"),
    (2254, Old, true, "Akko 5098B"),
    (2255, New, false, "AJAZZ AK680 MAX"),
    (2303, New, false, "AJAZZ ALUX68 PLUS"),
    (2379, Old, true, "Atas A75"),
    (2399, Old, true, "Menel Nia87"),
    (2403, New, false, "AJAZZ ALUX68 MAX"),
    (2505, New, false, "MonsGeek FUN60 PRO UK"),
    (2570, Old, true, "Fire Phoenix BK-11"),
    (2865, New, true, "YUNZII RT75 PRO"),
    (2895, New, true, "EPOMAKER RT85"),
    (3098, New, true, "Cherry MX8.2 TMR DE"),
    (3288, New, true, "VGN Neon75 Extreme"),
    (3391, New, true, "VGN Neon75 Extreme"),
    (3417, New, false, "EPOMAKER HE65 V2"),
    (3488, New, true, "Siukie ACH105W"),
    (3489, New, true, "Siukie PL87W"),
    (3518, New, true, "EPOMAKER HE75 V2"),
    (3599, New, true, "Hator SKYFALL 80 PRO"),
    (3804, New, true, "Womier SK75 TMR"),
    (4258, New, true, "Nyfter HE 82K"),
];

/// The model with this id.
pub(super) fn seen(id: u32) -> Option<(Commands, bool, &'static str)> {
    let at = SEEN.binary_search_by_key(&id, |row| row.0).ok()?;
    SEEN.get(at).map(|row| (row.1, row.2, row.3))
}
