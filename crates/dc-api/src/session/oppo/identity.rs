// Our addition, not upstream. The behaviour it is for: device-center issue 207 (docs/oppo-id-audit.md,
// "Earbuds that never name their model").

//! Earbuds that have not said which model they are.
//!
//! - They are asked again: the paced init asks twice, the lockstep one too, and the idle session
//!   [`ASK_AGAIN`] times more. Then only a refresh asks. The answer counts whenever it comes: it says what
//!   the earbuds are, which no wait changes. Then everything is read as that model's.
//! - Meanwhile, if the device is on the family's own service and its Bluetooth name is, letter for letter,
//!   the full name of one model, the readings are read as that model's ([`Session::by_name`],
//!   [`crate::oppo::OppoReadings::by_name`]). The snapshot does not name the model: a name is what somebody
//!   wrote.
//! - On a model an owner has confirmed, a setting they answered on this link with a value of that model is
//!   changed too ([`Session::changed_as`]): the name and the answer agree. The checks, the guard and the
//!   read-back are those of a model that named itself. Any other model is only read.
//! - An answer that names another model ends that at once: a change that waits is refused, and one on its
//!   way ends as not confirmed.

use std::time::Duration;

use dc_protocol::oppo::frame::Frame;
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::OppoModel;
use tokio::time::Instant;
use tracing::debug;

use super::find::is_stop;
use super::values::name_only;
use super::{Held, Identity, Session, Stop};
use crate::oppo::takes_changes_by_name;
use crate::session::SessionCommand;
use crate::{ApiError, REPLY_WAIT, Silence};

/// How long the idle session waits before it asks for the product id again, ask by ask. Our choice: rare
/// enough to disturb nothing, and over within about a minute.
const ASK_AGAIN: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(45)];

/// Why a change asked for on the page of one model is not sent to another.
const ANOTHER_MODEL: &str =
    "the earbuds have said that they are another model than their name, so nothing was sent";

/// Refuses `command` if it is a change; stopping a sound is always meant.
pub(super) fn refuse_change(command: SessionCommand) -> Option<SessionCommand> {
    match command {
        SessionCommand::Set(setting, reply) if !is_stop(&setting) => {
            let _ = reply.send(Err(ApiError::NotSupported {
                reason: ANOTHER_MODEL,
            }));
            None
        }
        other @ (SessionCommand::Set(..)
        | SessionCommand::Refresh
        | SessionCommand::Allow(_)
        | SessionCommand::Close) => Some(other),
    }
}

impl Session {
    /// Whether nothing has said yet which model the earbuds are.
    pub(super) fn unnamed(&self) -> bool {
        self.model.is_none() && self.identity == Identity::Unknown
    }

    /// From now on the earbuds are read as the model their name is, if it is one.
    pub(super) fn read_by_name(&mut self) {
        let Some(model) = self
            .named
            .filter(|_| self.unnamed() && self.by_name.is_none())
        else {
            return;
        };
        debug!("no product id yet; reading as the model of this name");
        self.by_name = Some(model);
        self.state.send_modify(|s| name_only(s, model));
        self.show_link_switches();
    }

    /// The model a change is checked against and sent to: the one the earbuds named, or the one of their
    /// name, where that is enough ([`takes_changes_by_name`]). Never set on the shared service by a
    /// name.
    pub(super) fn changed_as(&self) -> Option<&'static OppoModel> {
        self.model
            .or_else(|| self.by_name.filter(|m| takes_changes_by_name(m)))
    }

    /// The earbuds named another model than their name: nothing that was asked for before is meant for it.
    pub(super) fn not_what_the_name_says(&mut self) {
        debug!("the earbuds are not the model of their name");
        self.end_write_unconfirmed();
        self.outdated = self.commands.len();
        for held in std::mem::take(&mut self.deferred) {
            if let Some(command) = refuse_change(held.command) {
                self.deferred.push_back(Held { command, ..held });
            }
        }
    }

    /// `command`, unless it is a change that was asked for before the earbuds named another model than
    /// their name; that one is refused here.
    pub(super) fn still_meant(&mut self, command: SessionCommand) -> Option<SessionCommand> {
        if self.outdated == 0 {
            return Some(command);
        }
        self.outdated = self.outdated.saturating_sub(1);
        refuse_change(command)
    }

    /// The product id was asked for with this sequence number (each is kept once, so the list is
    /// bounded by the counter).
    pub(super) fn note_product_ask(&mut self, seq: u8) {
        if !self.product_asks.contains(&seq) {
            self.product_asks.push(seq);
        }
    }

    /// Plans the first of the idle session's questions for the product id.
    pub(super) fn ask_product_id_later(&mut self) {
        self.product_idle_asks = 0;
        self.plan_product_id();
    }

    fn plan_product_id(&mut self) {
        self.product_due = ASK_AGAIN
            .get(self.product_idle_asks)
            .filter(|_| self.unnamed())
            .and_then(|wait| Instant::now().checked_add(*wait));
    }

    /// One more question for the product id, on an idle link.
    pub(super) async fn ask_product_id_again(&mut self) -> Result<(), Stop> {
        self.product_due = None;
        self.product_idle_asks = self.product_idle_asks.saturating_add(1);
        self.ask(Request::ProductId, REPLY_WAIT).await?;
        if self.identity == Identity::Known {
            self.refresh_due = true;
        }
        self.plan_product_id();
        Ok(())
    }

    /// A product id reply nobody waits for any more, to a question asked on this link: taken while the
    /// model is not known. Returns whether it was one. On the shared service only a reply in time
    /// counts, as before: nothing else may go out there.
    pub(super) fn late_product_id(&mut self, frame: &Frame) -> bool {
        let ours = frame.command == Request::ProductId.reply_command()
            && self.product_asks.contains(&frame.seq);
        if !ours || !self.unnamed() || self.identify_first {
            return false;
        }
        debug!("a late product id reply");
        self.reply(frame, None);
        self.refresh_due |= self.identity == Identity::Known;
        true
    }

    /// Bytes came: the first ones on this link end what the silent link before it left.
    pub(super) fn first_byte(&mut self) {
        if std::mem::replace(&mut self.heard_any, true) {
            return;
        }
        self.state.send_if_modified(|s| {
            let silent = s.oppo.as_mut().map(|o| &mut o.silent_link);
            let was = silent.is_some_and(std::mem::take);
            if was {
                s.silence = Silence::Answering;
            }
            was
        });
    }
}
