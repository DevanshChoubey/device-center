//! The automatic power-off timer of the models from the maker's list: how long the earbuds wait, in minutes, by the menu they
//! name in byte 9 of their capability answer.
//!
//! derived-upstream: PairFree 67877f47 (a reading of Edifier Connect's `CommandParserHelper.getTimedShutdownOptions`),
//! `EdifierSession.kt` `AUTO_POWER_OFF_MENUS` and `docs/edifier/PROTOCOL.md` L119-L134. Opened by the owner on 2027-01-02.
//! Nobody is known to have tried a change.

/// The durations of menu `group` in minutes, without off. `None` for a number that names no menu.
#[must_use]
pub fn durations(group: u8) -> Option<&'static [u16]> {
    match group {
        1 => Some(&[10, 20, 30, 60, 90]),
        2 => Some(&[5, 15, 30, 60, 180]),
        3 => Some(&[10, 20, 30, 60, 120, 180]),
        _ => None,
    }
}
