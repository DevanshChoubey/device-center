// derived-doc: GalaxyBudsClient, commit 9896f5eac3bee0a45e4e29f1fceb265dce0935f7, read 2026-12-21:
// `GalaxyBudsRFCommProtocol.md:302-306` and `Model/Constants.cs:305-307` (the ids 0x016B to 0x016D),
// `Model/Specifications/DeviceSpecHelper.cs:35-55` (the id first, then "Galaxy Able", then the name).

//! The Galaxy Buds On (SM-U600): recognised, and nothing more.
//!
//! `GalaxyBudsClient` is the only source and its status test is synthetic, so no status layout is
//! proven. The model has no row in [`GALAXY_MODELS`](super::models::GALAXY_MODELS) and no session:
//! nothing is sent to it and nothing is read from it (`docs/galaxy-id-audit.md`, "Galaxy Buds On").

use crate::model::{DeviceFacts, GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID};

use super::models::{color_id, model_for_color_id};

/// What the app calls the model.
pub const NAME: &str = "Galaxy Buds On";

/// Whether a colour id is a Galaxy Buds On.
pub(crate) fn is_color_id(id: u16) -> bool {
    (0x016B..=0x016D).contains(&id)
}

/// Whether a name is a Galaxy Buds On's: "Galaxy Buds On" as whole words, so that "Buds One" is not
/// it, or "Galaxy Able", the name `GalaxyBudsClient` also has for it.
pub(crate) fn is_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["galaxy buds on", "galaxy able"].into_iter().any(|wanted| {
        lower
            .split_once(wanted)
            .is_some_and(|(_, rest)| !rest.starts_with(char::is_alphanumeric))
    })
}

/// Whether a paired device is a Galaxy Buds On: by its colour id, else, when it has no colour id of
/// another model, by its name together with one of Samsung's own services.
#[must_use]
pub fn is_buds_on(facts: &DeviceFacts<'_>) -> bool {
    match color_id(facts.uuids) {
        Some(id) if is_color_id(id) => true,
        Some(id) if model_for_color_id(id).is_some() => false,
        Some(_) | None => {
            facts.name.is_some_and(is_name)
                && [GALAXY_MEP_UUID, GALAXY_NEW_SPP_UUID]
                    .iter()
                    .any(|u| facts.uuids.contains(u))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::models::{GalaxyModelId, match_galaxy};
    use crate::model::{SPP_UUID, Uuid128};

    fn id_uuid(id: u16) -> Uuid128 {
        Uuid128::parse(&format!("d908aab5-7a90-4cbe-8641-86a553db{id:04x}")).unwrap()
    }

    /// (is a Buds On, the model of the Galaxy table).
    fn found(name: &str, uuids: &[Uuid128]) -> (bool, Option<GalaxyModelId>) {
        let facts = DeviceFacts {
            name: Some(name),
            modalias: None,
            uuids,
        };
        (is_buds_on(&facts), match_galaxy(&facts).map(|m| m.model.id))
    }

    // provenance: derived-upstream: GalaxyBudsClient BudsOn/ProfileTests.cs:27-37 (9896f5e): the id wins
    // over the name, and 0x0167 stays a Buds4 Pro.
    #[test]
    fn the_color_id_decides() {
        let with = |id| [GALAXY_MEP_UUID, SPP_UUID, id_uuid(id)];
        for id in 0x016B..=0x016D {
            assert_eq!(found("My Buds", &with(id)), (true, None), "{id:04x}");
            assert_eq!(found("Galaxy Buds2", &with(id)), (true, None), "{id:04x}");
        }
        for id in [0x016A, 0x016E] {
            assert_eq!(found("My Buds", &with(id)), (false, None), "{id:04x}");
        }
        assert_eq!(
            found("Galaxy Buds On", &with(0x0167)),
            (false, Some(GalaxyModelId::Buds4Pro))
        );
    }

    // provenance: derived-upstream: GalaxyBudsClient BudsOn/ProfileTests.cs:18-25 (9896f5e) for the two
    // names. Our rule: the name needs a Samsung service beside it, and whole words.
    #[test]
    fn the_name_decides_only_with_a_samsung_service() {
        for name in [
            "Galaxy Buds On (9A2F)",
            "Galaxy Able (9A2F)",
            "galaxy buds on",
        ] {
            assert_eq!(found(name, &[GALAXY_NEW_SPP_UUID]), (true, None), "{name}");
            assert_eq!(found(name, &[SPP_UUID]), (false, None), "{name}");
        }
        for name in ["Galaxy Buds One", "Buds On", "Galaxy Buds"] {
            assert!(!found(name, &[GALAXY_NEW_SPP_UUID]).0, "{name}");
        }
    }
}
