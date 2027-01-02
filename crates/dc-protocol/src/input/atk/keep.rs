//! Keep the active working profile on the source-backed first-protocol mice.

use super::battery::{first_identity, first_question, who};
use super::talk::{Ask, Heard, Pending};
use super::{Family, Identity, Model, V1, protocol};
use crate::input::Exchange;
use crate::input::guard::Proof;

pub(super) const WIRE: Proof = Proof {
    url: "https://github.com/NasirA1991/atk-control/blob/a976598af2d13d278e64f6c38a1022a527a361e8/atk_control/protocol.py#L859-L877",
    real: true,
};
/// hrtz's ATK HUB 3.2.32 reading independently documents the same commands and readback.
pub(super) const HUB: Proof = Proof {
    url: "https://github.com/azaek/hrtz/blob/5bd271814ede92d9fd8dcde4f75433a0e755601a/docs/PROTOCOL.md#atk",
    real: false,
};
const ROUND_TRIP: Proof = Proof {
    url: "https://github.com/NasirA1991/atk-control/blob/a976598af2d13d278e64f6c38a1022a527a361e8/docs/PROTOCOL.md#onboard-profile-commit",
    real: true,
};

/// Source-backed identities by USB link. The owner reports list the R1 Pro on 1K and 4K
/// receivers and the MAD R+ on cable and 8K. Issue #11 verifies the A9 Ultimate on both links.
const LINKS: &[((u16, u16), Identity, &str)] = &[
    (
        (0x3554, 0xF58A),
        Identity { cid: 2, mid: 8 },
        ROUND_TRIP.url,
    ),
    (
        (0x3554, 0xF505),
        Identity { cid: 2, mid: 8 },
        ROUND_TRIP.url,
    ),
    (
        (0x373B, 0x1040),
        Identity { cid: 2, mid: 54 },
        ROUND_TRIP.url,
    ),
    (
        (0x373B, 0x104B),
        Identity { cid: 2, mid: 54 },
        ROUND_TRIP.url,
    ),
    (
        (0x373B, 0x11B6),
        Identity { cid: 1, mid: 3 },
        "https://github.com/NasirA1991/atk-control/issues/11",
    ),
    (
        (0x373B, 0x11D9),
        Identity { cid: 1, mid: 3 },
        "https://github.com/NasirA1991/atk-control/issues/11",
    ),
];

fn evidence(model: &Model) -> Option<Identity> {
    (model.family == Family::Atk && protocol(model) == V1)
        .then(|| {
            LINKS
                .iter()
                .find(|(ids, _, _)| *ids == (model.vendor, model.product))
        })
        .flatten()
        .filter(|(_, _, source)| !source.is_empty())
        .map(|(_, identity, _)| *identity)
}

/// Whether this USB link is eligible. A fresh matching mouse identity is also required.
#[must_use]
pub fn eligible_link(model: &Model) -> bool {
    evidence(model).is_some()
}

/// The catalog name of the supported live mouse on this link.
#[must_use]
pub fn eligible_name(model: &Model) -> Option<&'static str> {
    evidence(model)?.name(model)
}

/// Reject profile writes through helper links outside the source-backed list: those that keeping needs, and the mice of Lamzu and
/// Pulsar on which the profile can be chosen.
#[must_use]
pub fn report_fits(model: &Model, report: &[u8]) -> bool {
    report.len() != super::V1_LENGTH
        || report.get(1) != Some(&super::SET_PROFILE_V1)
        || eligible_link(model)
        || super::series::of(model).is_some_and(|s| s.buttons().is_some())
}

pub(super) fn supported(model: &Model, identity: Identity) -> bool {
    evidence(model) == Some(identity)
}

/// What the mouse confirmed during the operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// No profile switch was sent.
    NotSent,
    /// Both the temporary switch and the return to the original profile were read back.
    Returned,
    /// Only the final return to the original profile was read back.
    SwitchUnconfirmed,
    /// The mouse might still be on the temporary profile.
    ReturnUnconfirmed,
}

enum Phase {
    Start,
    Original,
    Alternate,
    Recheck,
    VerifyReturn,
    Returned,
}

/// A single profile round trip. Both switches are sent once and checked by separate reads.
pub struct Keep {
    model: &'static Model,
    pending: Option<Pending>,
    phase: Phase,
    original: u8,
    alternate_seen: bool,
    outcome: Outcome,
}

impl Keep {
    /// Start on an eligible link. The first exchange is a presence or identity read.
    #[must_use]
    pub fn new(model: &'static Model) -> Option<Self> {
        eligible_link(model).then(|| Self {
            model,
            pending: Some(Pending::new(first_question(model))),
            phase: Phase::Start,
            original: 0,
            alternate_seen: false,
            outcome: Outcome::NotSent,
        })
    }

    /// The next exchange, if any.
    pub fn step(&mut self) -> Option<Exchange> {
        let pending = self.pending.as_mut()?;
        let write = matches!(pending.ask(), Ask::SetProfile(_));
        let next = pending.next()?;
        if write {
            self.outcome = Outcome::ReturnUnconfirmed;
            self.pending = Some(Pending::new(Ask::Profile));
        }
        Some(next)
    }

    /// Consume a reply to the pending read.
    pub fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let value = match pending.answer(report) {
            Heard::NotYet => {
                self.pending = Some(pending);
                return;
            }
            Heard::Value(value) => Some(value),
            Heard::Refused | Heard::Silence => None,
        };
        let data = value.as_deref().unwrap_or_default();
        let profile = match data {
            [profile] if *profile < 4 => Some(*profile),
            _ => None,
        };
        let next = match self.phase {
            Phase::Start | Phase::Recheck | Phase::VerifyReturn => {
                self.identify(pending.ask(), data)
            }
            Phase::Original => profile.map(|profile| {
                self.original = profile;
                self.phase = Phase::Alternate;
                Ask::SetProfile(self.alternate())
            }),
            Phase::Alternate => {
                self.alternate_seen = profile == Some(self.alternate());
                // An unexpected third profile can mean a switch made outside this operation.
                if profile.is_none_or(|p| p == self.original || p == self.alternate()) {
                    self.phase = Phase::Recheck;
                    Some(first_question(self.model))
                } else {
                    None
                }
            }
            Phase::Returned => {
                if profile == Some(self.original) {
                    self.outcome = if self.alternate_seen {
                        Outcome::Returned
                    } else {
                        Outcome::SwitchUnconfirmed
                    };
                }
                None
            }
        };
        self.pending = next.map(Pending::new);
    }

    fn identify(&mut self, ask: &Ask, data: &[u8]) -> Option<Ask> {
        if *ask == Ask::Online && data.first() == Some(&1) {
            return Some(who(self.model));
        }
        if *ask != Ask::Identity
            || !first_identity(data).is_some_and(|id| supported(self.model, id))
        {
            return None;
        }
        if matches!(self.phase, Phase::Start) {
            self.phase = Phase::Original;
            return Some(Ask::Profile);
        }
        let verify = matches!(self.phase, Phase::VerifyReturn);
        self.phase = Phase::Returned;
        Some(if verify {
            Ask::Profile
        } else {
            Ask::SetProfile(self.original)
        })
    }

    /// After a transport error, recheck the mouse on the same link before recovering.
    /// If restoration was already sent, only read back the profile.
    pub fn recover(&mut self) {
        let rest_sent = matches!(self.phase, Phase::Returned)
            && self
                .pending
                .as_ref()
                .is_some_and(|pending| *pending.ask() == Ask::Profile);
        self.phase = if rest_sent {
            Phase::VerifyReturn
        } else {
            Phase::Recheck
        };
        self.pending = Some(Pending::new(first_question(self.model)));
    }

    fn alternate(&self) -> u8 {
        // Slots 0 and 1 were used in the hardware tests. Always preserve the original slot.
        u8::from(self.original == 0)
    }

    /// The outcome when exchanges are finished or the link is lost.
    #[must_use]
    pub const fn outcome(&self) -> Outcome {
        self.outcome
    }
}
