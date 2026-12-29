//! Which functions the touch sensors of a protocol v2 device can have, as the device lists them (`dc_protocol::sony::v2`,
//! `TouchChoices`). Sony's app goes by the same list. The table of models stays for a device that does not answer.

use dc_core::{DeviceClass, ReadError, Reading};
use dc_protocol::sony::v1::Request;
use dc_protocol::sony::v2::{TouchChoices, TouchListing};
use tracing::debug;

use super::values::Want;
use super::{Session, Stop, has_setting};

impl Session {
    /// Whether the model, or the device on this link, has the setting behind `want`.
    pub(super) fn has_setting(&self, want: Want) -> bool {
        has_setting(self.model, want)
            || (want == Want::TouchFunctions
                && self
                    .protocol
                    .context()
                    .is_some_and(|c| c.touch_choices.is_some()))
    }

    /// Asks earbuds that list the touch setting which functions each side can have, and then reads the functions if the table of
    /// models had no reason to. Headphones have other keys there.
    pub(super) async fn read_touch_choices(&mut self) -> Result<(), Stop> {
        let listed = self
            .protocol
            .context()
            .is_some_and(|c| c.touch != TouchListing::NotListed);
        let known = self.state.borrow().touch_choices.is_some();
        if !listed || known || self.model.class != DeviceClass::Earbuds {
            return Ok(());
        }
        let read_already = self.setting_on(Want::TouchFunctions);
        self.read_all(
            vec![(Request::TouchChoices, Want::TouchChoices)],
            Vec::new(),
        )
        .await?;
        if read_already || !self.setting_on(Want::TouchFunctions) {
            return Ok(());
        }
        self.state
            .send_modify(|s| s.touch_functions = Reading::Error(ReadError::NotReadYet));
        self.read_all(
            vec![(Request::TouchFunctions, Want::TouchFunctions)],
            Vec::new(),
        )
        .await
    }

    /// The device's list arrived.
    pub(super) fn learn_touch_choices(&mut self, choices: TouchChoices) {
        debug!(
            left = choices.left.len(),
            right = choices.right.len(),
            "touch choices"
        );
        if self.protocol.keep_touch_choices(&choices) {
            self.state.send_modify(|s| s.touch_choices = Some(choices));
        }
        self.replies.bump(Want::TouchChoices);
    }
}
