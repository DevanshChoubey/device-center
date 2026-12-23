// Our addition, not upstream. The behaviour it is for: device-center issue 207 (docs/oppo-id-audit.md,
// "Earbuds that never name their model").

//! Earbuds that have not said which model they are.
//!
//! - They are asked again: the paced init asks twice, the lockstep one too, and the idle session
//!   [`ASK_AGAIN`] times more. Then only a refresh asks. The answer counts whenever it comes: it says what
//!   the earbuds are, which no wait changes. Then everything is read as that model's.
//! - Meanwhile, if the device is on the family's own service and its Bluetooth name is, letter for letter,
//!   the full name of one model, the readings are read as that model's ([`Session::by_name`],
//!   [`crate::oppo::OppoReadings::by_name`]). The snapshot does not name the model, and every change is
//!   refused before a byte: a name is what somebody wrote.

use std::time::Duration;

use dc_protocol::oppo::frame::Frame;
use dc_protocol::oppo::messages::Request;
use tokio::time::Instant;
use tracing::debug;

use super::values::name_only;
use super::{Identity, Session, Stop};
use crate::{REPLY_WAIT, Silence};

/// How long the idle session waits before it asks for the product id again, ask by ask. Our choice: rare
/// enough to disturb nothing, and over within about a minute.
const ASK_AGAIN: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(45)];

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
