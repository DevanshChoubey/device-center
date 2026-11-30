// Ported from BudsLink (https://github.com/maniacx/BudsLink), gfpsDevice.js (isGfps, lines 15-22)
// and gfpsConfig.js (GfpsUUID, line 4), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Recognising a device that speaks the Fast Pair message stream.

use crate::model::{DeviceFacts, GFPS_UUID, GOOGLE_MAESTRO_UUID, Uuid128};

/// The model label of every Fast Pair device: the maker is not known (naming a model from its
/// Fast Pair model ID needs Google's online lookup, rule D6), so the label says what it is.
pub const MODEL_LABEL: &str = "Fast Pair device";

/// The message stream UUID when the device advertises it and not the Pixel Buds Maestro UUID,
/// else `None`. Name and modalias are ignored, as upstream's `isGfps` reads only the UUIDs.
///
/// This is the last fallback: the caller asks it only after every brand module said no (plan
/// "Recognition and precedence"). Many Sony and Galaxy devices advertise the Fast Pair UUID too.
pub fn match_gfps(facts: &DeviceFacts<'_>) -> Option<Uuid128> {
    let has = |uuid: Uuid128| facts.uuids.contains(&uuid);
    (has(GFPS_UUID) && !has(GOOGLE_MAESTRO_UUID)).then_some(GFPS_UUID)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SPP_UUID;

    fn facts<'a>(name: Option<&'a str>, uuids: &'a [Uuid128]) -> DeviceFacts<'a> {
        DeviceFacts {
            name,
            modalias: None,
            uuids,
        }
    }

    // derived-upstream: gfpsDevice.js:15-22, c7d169b
    #[test]
    fn fast_pair_uuid_matches() {
        assert_eq!(match_gfps(&facts(None, &[GFPS_UUID])), Some(GFPS_UUID));
    }

    // derived-upstream: gfpsDevice.js:17-19 (the Maestro UUID is skipped), c7d169b
    #[test]
    fn maestro_uuid_wins() {
        assert_eq!(
            match_gfps(&facts(None, &[GFPS_UUID, GOOGLE_MAESTRO_UUID])),
            None
        );
    }

    #[test]
    fn no_uuid_no_match() {
        assert_eq!(match_gfps(&facts(None, &[])), None);
        assert_eq!(match_gfps(&facts(None, &[SPP_UUID])), None);
    }

    // derived-upstream: gfpsConfig.js:4 and gfpsDevice.js:18, c7d169b
    #[test]
    fn uuid_constants_parse() {
        assert_eq!(
            Uuid128::parse("df21fe2c-2515-4fdb-8886-f12c4d67927c"),
            Some(GFPS_UUID)
        );
        assert_eq!(
            Uuid128::parse("25e97ff7-24ce-4c4c-8951-f764a708f7b5"),
            Some(GOOGLE_MAESTRO_UUID)
        );
    }

    // derived-upstream: gfpsDevice.js:15-22 reads only the UUIDs; precedence is the caller's
    #[test]
    fn name_is_ignored() {
        assert_eq!(
            match_gfps(&facts(Some("WH-1000XM5"), &[GFPS_UUID])),
            Some(GFPS_UUID)
        );
    }
}
