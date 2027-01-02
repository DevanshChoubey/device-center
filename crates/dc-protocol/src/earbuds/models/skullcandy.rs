//! Skullcandy: the two models whose whole configuration the maker's SDK has on Airoha's RACE (`PairFree` 67877f47,
//! `docs/skullcandy/PROTOCOL.md` section 16). The names are those the SDK matches (section 9).
//!
//! Left out: every other model of the app's catalogue, which speaks text lines, Skullcandy's own remote calls, Qualcomm's or BES's
//! protocols, or whose service is not known (`docs/earbuds-id-audit.md`).

use super::super::Protocol;
use super::{Body, Maker, Model, first};

const fn skullcandy(names: &'static [&'static str]) -> Model {
    Model {
        name: first(names),
        maker: Maker::Skullcandy,
        names,
        protocol: Protocol::SkullcandyRail,
        body: Body::Earbuds,
        codes: &[],
        tried: &[],
        groups: &[],
    }
}

pub(super) static SKULLCANDY: &[Model] = &[
    skullcandy(&["Rail", "S2RLW-Q740"]),
    skullcandy(&["Rail ANC", "S2IPW-P740"]),
];
