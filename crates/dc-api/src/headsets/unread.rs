//! "Send": a headset that never says what it is set to (rule H2 in `docs/engineering-rules.md`).
//!
//! What was sent is told with its time ([`HeadsetSent`]) and is never a reading: [`super::HeadsetSnapshot::sidetone`] and `power_off` stay
//! `Unsupported`. Keeping is offered only after something was sent here, because it also keeps what another program set.

use dc_core::Timestamp;
use dc_protocol::headsets::guard::{Frame, Refusal};
use dc_protocol::headsets::models::Model;
use dc_protocol::headsets::unread;
pub use dc_protocol::headsets::unread::{
    BAND_LIMIT as HEADSET_BAND_LIMIT, Offers as HeadsetOffers, Unread as HeadsetUnread,
};

use super::HeadsetSnapshot;
use crate::ApiError;

const NOT_HERE: &str = "this cannot be sent to this headset";
const NOTHING_SENT: &str =
    "nothing was sent from here since the dongle was plugged in, so there is nothing to keep";

/// What was sent last, and when. It says nothing about what the headset has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadsetSent {
    /// What it was.
    pub what: HeadsetUnread,
    /// When it went out.
    pub at: Timestamp,
}

/// What this very headset can be sent; `None` for one that says what it is set to, and for all others.
pub(super) fn offers(product: u16) -> Option<&'static HeadsetOffers> {
    unread::offers(product)
}

/// The report for `what`, where it can be sent now.
pub(super) fn frame(
    model: &Model,
    product: u16,
    what: HeadsetUnread,
    can_keep: bool,
) -> Result<Frame, ApiError> {
    if what == HeadsetUnread::Keep && !can_keep {
        return Err(ApiError::Refused {
            reason: NOTHING_SENT,
        });
    }
    unread::encode(model, product, what).map_err(|refusal| match refusal {
        Refusal::Value(_) => ApiError::InvalidValue {
            what: "value for this headset",
        },
        Refusal::NeverSent(_) | Refusal::NotOnModel(_) | Refusal::NotListed(_) => {
            ApiError::Refused { reason: NOT_HERE }
        }
    })
}

/// The levels of the sidetone that are offered, by name: they mean something else on each headset.
#[must_use]
pub fn headset_levels(offers: &HeadsetOffers) -> Vec<(&'static str, HeadsetUnread)> {
    let names = ["Off", "Low", "Medium", "High"];
    let levels = offers.sidetone.iter().copied();
    names
        .into_iter()
        .zip(levels.map(HeadsetUnread::Sidetone))
        .collect()
}

/// One of them, in a sentence.
#[must_use]
pub fn headset_unread_line(offers: &HeadsetOffers, what: HeadsetUnread) -> String {
    match what {
        HeadsetUnread::Sidetone(_) => {
            let named = headset_levels(offers).into_iter().find(|l| l.1 == what);
            format!("sidetone {}", named.map_or("", |l| l.0).to_lowercase())
        }
        HeadsetUnread::PowerOff(0) => "never switch off by itself".to_owned(),
        HeadsetUnread::PowerOff(minutes) => format!("switch off after {minutes} minutes"),
        HeadsetUnread::Extra(what, value) => {
            let offer = offers.extras.iter().find(|o| o.what == what);
            let words = offer.map_or_else(String::new, |o| o.words(value));
            format!("{}: {}", what.title().to_lowercase(), words.to_lowercase())
        }
        HeadsetUnread::Bands(gains) => {
            let gains: Vec<String> = gains.into_iter().map(headset_gain).collect();
            format!("{} dB", gains.join(", "))
        }
        HeadsetUnread::Keep => "what it has now is to be kept".to_owned(),
    }
}

/// A gain in half decibels, without its unit: "+1.5", "-3", "0".
#[must_use]
pub fn headset_gain(halves: i8) -> String {
    let sign = match halves.signum() {
        1 => "+",
        -1 => "-",
        _ => "",
    };
    let of = halves.unsigned_abs();
    let half = if of % 2 == 1 { ".5" } else { "" };
    format!("{sign}{}{half}", of / 2)
}

impl HeadsetSnapshot {
    /// The time and what was sent, once it went out.
    pub(super) fn was_sent(&mut self, what: HeadsetUnread, at: Timestamp) {
        self.last_sent = Some(HeadsetSent { what, at });
        let keeps = self.sends.is_some_and(|o| o.keep);
        self.can_keep = keeps && what != HeadsetUnread::Keep;
    }

    /// Its dongle was unplugged: what was not kept may be gone, and nobody knows what is set.
    pub(super) fn forget_sent(&mut self) {
        (self.last_sent, self.can_keep) = (None, false);
    }
}
