//! The settings a protocol v2 device lists itself (`dc_protocol::sony::listed`): head gestures, the touch panel, ways of
//! listening, the codec and others. No table of models has them; the device's list and its answers do.
//!
//! A way of listening is turned on only when the device has just said that it would take it, and while no other one is
//! on: a WH-1000XM6 restarts when it is told to turn on one it calls unavailable (mos9527/SonyHeadphonesClient issue 76).

use dc_core::{Freshness, ReadError, Reading, Timestamp};
use dc_protocol::sony::frame::MessageType;
use dc_protocol::sony::listed::Listed;
use dc_protocol::sony::v1::{Message, Request};
use tracing::debug;

use super::values::{Want, freshness};
use super::write::{Target, confirmed_value, refusal};
use super::{Session, Stop};
use crate::session::reading::observe;
use crate::{ApiError, DeviceSnapshot};

/// The feature a refusal names.
pub(super) const FEATURE_LISTED: &str = "This setting";
/// Why a way of listening is not turned on: the device said no just now.
const NOT_AVAILABLE: &str = "The headphones say that this is not available now. Another setting or the voice assistant can be the reason.";
/// The same when another one is on.
const ANOTHER_ON: &str = "Only one way of listening can be on. Turn the other one off first.";

/// The settings whose value comes in the answer to `setting`.
fn with(setting: Listed) -> impl Iterator<Item = Listed> {
    Listed::ALL
        .into_iter()
        .filter(move |s| s.read_with() == setting)
}

/// The reading of `setting`, and of what is read with it, becomes `error`.
pub(super) fn unread(s: &mut DeviceSnapshot, setting: Listed, error: &ReadError) {
    for one in with(setting) {
        if let Some(reading) = s.listed.get_mut(&one) {
            *reading = Reading::Error(error.clone());
        }
    }
}

impl Session {
    /// The settings the device has, as far as it has said on this link.
    fn listed_now(&self) -> Vec<Listed> {
        self.protocol
            .context()
            .map_or_default(|context| context.own.all())
    }

    /// Gives each setting the device has a reading, and drops those it does not have. A general setting that is not
    /// named yet on this link keeps its old, stale value.
    pub(super) fn publish_listed(&self) {
        let now = self.listed_now();
        let waiting = self
            .protocol
            .context()
            .is_some_and(|context| !context.own.unnamed().is_empty());
        self.state.send_modify(|s| {
            s.listed_unnamed = waiting;
            if !waiting {
                s.listed.retain(|setting, _| now.contains(setting));
            }
            for setting in now {
                s.listed
                    .entry(setting)
                    .or_insert(Reading::Error(ReadError::NotReadYet));
            }
        });
    }

    /// Reads them: what the general settings are first, then the values.
    pub(super) async fn read_listed(&mut self) -> Result<(), Stop> {
        let unnamed = self
            .protocol
            .context()
            .map_or_default(|context| context.own.unnamed());
        let names = unnamed
            .into_iter()
            .map(|slot| (Request::GeneralName(slot), Want::GeneralName(slot)))
            .collect::<Vec<_>>();
        if !names.is_empty() {
            self.read_all(names, Vec::new()).await?;
            // One that was not named is not known to be there.
            let known = self.listed_now();
            self.state
                .send_modify(|s| s.listed.retain(|setting, _| known.contains(setting)));
            self.publish_listed();
            // What did not answer is not waited for any longer.
            self.state.send_modify(|s| s.listed_unnamed = false);
        }
        let values = self
            .listed_now()
            .into_iter()
            .filter(|setting| setting.read_with() == *setting)
            .map(|setting| (Request::Listed(setting), Want::Listed(setting)))
            .collect();
        self.read_all(values, Vec::new()).await
    }

    /// A message about one of them.
    pub(super) fn apply_listed(&mut self, message: &Message, now: Timestamp) {
        match message {
            Message::Listed {
                setting,
                value,
                room,
                pushed,
            } => {
                let want = Want::Listed(*setting);
                if self.hold_report(want, *pushed) {
                    debug!("setting report held: a write waits for its read-back");
                } else {
                    let freshness = freshness(*pushed, now);
                    self.state.send_modify(|s| {
                        if let Some(reading) = s.listed.get_mut(setting) {
                            observe(reading, *value, freshness);
                        }
                        if let (Some(room), Some(reading)) =
                            (room, s.listed.get_mut(&Listed::RoomSize))
                        {
                            observe(reading, *room, freshness);
                        }
                    });
                }
                self.replies.report(want, *pushed);
            }
            Message::GeneralNamed { slot, setting } => {
                debug!(slot, ?setting, "general setting named");
                self.publish_listed();
                self.replies.bump(Want::GeneralName(*slot));
            }
            Message::ListedAvailable {
                setting,
                available,
                pushed,
            } => {
                if !*pushed {
                    self.available = Some(*available);
                    self.replies.bump(Want::ListedAvailable(*setting));
                }
            }
            _ => {}
        }
    }

    /// A message about `setting` that did not decode.
    pub(super) fn listed_undecodable(&mut self, setting: Listed, error: &ReadError, pushed: bool) {
        let want = Want::Listed(setting);
        if self.hold_report(want, pushed) {
            debug!("undecodable reply held: a write waits for its read-back");
        } else {
            self.state.send_modify(|s| unread(s, setting, error));
        }
        self.replies.report(want, pushed);
    }

    /// Before a way of listening is turned on: no other one is on, and the device says now that it would take it. No
    /// answer is not a yes.
    pub(super) async fn check_available(
        &mut self,
        setting: Listed,
        value: u8,
    ) -> Result<Result<(), ApiError>, Stop> {
        if value == 0 || !setting.is_way_of_listening() {
            return Ok(Ok(()));
        }
        if let Err(error) = self.prepare_listed(setting, value) {
            return Ok(Err(error));
        }
        self.available = None;
        let want = Want::ListedAvailable(setting);
        let before = self.replies.get(want);
        self.replies.expect(want);
        let deadline = self
            .send_request(&Request::ListedAvailable(setting))
            .await?;
        self.pump_until(deadline, |s| s.replies.get(want) != before)
            .await?;
        Ok(match self.available {
            Some(true) => Ok(()),
            Some(false) | None => Err(ApiError::NotSupported {
                reason: NOT_AVAILABLE,
            }),
        })
    }

    /// Checks a change of `setting` and builds it.
    pub(super) fn prepare_listed(
        &self,
        setting: Listed,
        value: u8,
    ) -> Result<(Target, Vec<u8>, MessageType, Want), ApiError> {
        if !self.listed_now().contains(&setting) {
            return Err(self.not_on_model(FEATURE_LISTED));
        }
        if !self.is_current(setting) {
            return Err(Self::current_unknown("this setting"));
        }
        if value != 0 && setting.is_way_of_listening() {
            let state = self.state.borrow();
            for (other, reading) in &state.listed {
                if other.is_way_of_listening()
                    && *other != setting
                    && confirmed_value(reading) != Some(&0)
                {
                    return Err(ApiError::NotSupported { reason: ANOTHER_ON });
                }
            }
        }
        let request = Request::SetListed(setting, value);
        let payload = self
            .protocol
            .payload(&request, &self.model.caps)
            .map_err(|error| refusal(&error, self.model.name))?;
        Ok((
            Target::Listed(setting, value),
            payload,
            self.protocol.message_type(&request),
            Want::Listed(setting.read_with()),
        ))
    }

    /// Whether the device said on this link what the setting is now: that value is what can be put back.
    fn is_current(&self, setting: Listed) -> bool {
        match self.state.borrow().listed.get(&setting) {
            Some(Reading::Value {
                freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
                ..
            }) => true,
            Some(
                Reading::Value {
                    freshness: Freshness::Stale { .. },
                    ..
                }
                | Reading::Unsupported { .. }
                | Reading::Error(_),
            )
            | None => false,
        }
    }
}
