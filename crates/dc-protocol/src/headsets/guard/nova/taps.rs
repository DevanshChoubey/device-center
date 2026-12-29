//! What a tap on the Arctis `GameBuds` does.
//!
//! All gestures go out in one report, `C9` and 26 bytes, and the answer to `B0` has the same 26 bytes. For each of eight gestures there are
//! three actions, over the dongle, over Bluetooth and during a call, and at the end a switch for holding each earbud. The order is one, two
//! and three taps on the right earbud, the same on the left one, then a longer press on the right and on the left.
//!
//! The maker's app offers one and two taps, and writes the same action for the dongle and for Bluetooth. So do we. Everything else goes back as
//! it was read. **Three taps and the longer press are never changed:** another action there stopped what the earbuds do by themselves, until a
//! reset in the maker's app (`loteran/Arctis-Sound-Manager`, issue 337).

use super::super::Refusal;
use crate::headsets::extras::Tap;
use crate::headsets::models::{Extra, ExtraOffer, Family, Model};
use crate::wire::{Basis, Source};

/// The command.
pub(super) const COMMAND: u8 = 0xC9;

/// Where the table starts in the answer to `B0`, counted from its first byte.
const FROM: usize = 14;

/// All gestures of the earbuds, as they say them.
pub type Taps = [u8; 26];

/// An action that is another one over Bluetooth. No action has this number.
pub const DIFFERENT: u8 = 0xFF;

/// What it rests on. The numbers of the actions are from the window of `SteelSeries GG` 123, and the places were compared with what a real
/// pair answered and with what the app sent to it (the message of the commit that added it, 31d3ec9).
pub(super) const BASIS: Basis = Basis::Official {
    app: "SteelSeries GG 123",
    place: "what it writes for the buttons of the GameBuds, and the actions in its window",
    read_in: Source::Command {
        name: "buttons",
        id: 0xC9,
        url: "https://github.com/loteran/Arctis-Sound-Manager/blob/cf5ece805f6ddc3077c94ff961bba224980d6bff/src/arctis_sound_manager/devices/gamebuds.yaml#L225-L254",
        date: "2026-12-29",
    },
};

/// The first of the three bytes of a gesture.
const fn place(tap: Tap) -> usize {
    match tap {
        Tap::RightSingle => 0,
        Tap::RightDouble => 3,
        Tap::LeftSingle => 9,
        Tap::LeftDouble => 12,
    }
}

/// The gestures that are never changed, each with the first of its three bytes, and why.
#[cfg(test)]
pub(super) const CLOSED: [(&str, usize); 4] = [
    ("three taps, right", 6),
    ("three taps, left", 15),
    ("longer press, right", 18),
    ("longer press, left", 21),
];
/// The reason: `loteran/Arctis-Sound-Manager` cf5ece8, `devices/gamebuds.yaml` L455-L468, and its commit 666c133.
#[cfg(test)]
pub(super) const WHY_CLOSED: &str =
    "another action there stopped what the earbuds do by themselves until a reset";

/// The table in an answer to `B0`. `None` when the first two gestures are all 0, which it says while no earbud is connected.
#[must_use]
pub fn taps(model: &Model, report: &[u8]) -> Option<Taps> {
    if model.family != Family::GameBuds {
        return None;
    }
    let table = Taps::try_from(report.get(FROM..)?.get(..26)?).ok()?;
    is_whole(&table).then_some(table)
}

fn is_whole(table: &Taps) -> bool {
    table.iter().take(6).any(|b| *b != 0)
}

/// What a gesture does, or [`DIFFERENT`].
#[must_use]
pub fn action(table: &Taps, tap: Tap) -> Option<u8> {
    match table.get(place(tap)..)? {
        [dongle, bluetooth, ..] if dongle == bluetooth => Some(*dongle),
        [_, _, ..] => Some(DIFFERENT),
        _ => None,
    }
}

/// Why such a gesture is locked.
pub const NO_WAY_BACK: &str =
    "change this tap in SteelSeries GG first: Device Center could not go back to what it does now";

/// Why the setting of `offer` is not changed while it is `now`: a gesture whose action is not on the list, or another one over Bluetooth, could not be put back.
#[must_use]
pub fn no_way_back(offer: &ExtraOffer, now: u8) -> Option<&'static str> {
    let locked = matches!(offer.what, Extra::Tap(_)) && !offer.takes(now);
    locked.then_some(NO_WAY_BACK)
}

/// The same table with another action for one gesture, over the dongle and over Bluetooth. `None` also when what it does now could not be put back.
#[must_use]
pub fn with_action(model: &Model, mut table: Taps, tap: Tap, value: u8) -> Option<Taps> {
    let now = action(&table, tap)?;
    let offer = model.extra(Extra::Tap(tap)).filter(|o| o.takes(value));
    offer.filter(|o| o.takes(now))?;
    for byte in table.iter_mut().skip(place(tap)).take(2) {
        *byte = value;
    }
    Some(table)
}

/// The last look at the finished bytes behind the command.
pub(super) fn check(model: &Model, rest: &[u8]) -> Result<(), Refusal> {
    let whole = Taps::try_from(rest).is_ok_and(|t| is_whole(&t));
    let its = model.family == Family::GameBuds;
    (whole && its)
        .then_some(())
        .ok_or(Refusal::Value(u32::from(COMMAND)))
}
