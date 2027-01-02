//! A change of a curve the earbuds already keep (`0x0418` action 2; `docs/oppo-id-audit.md`,
//! "Custom equalizer").
//!
//! In this order: the list is read, the curve as it is goes to disk, one frame is sent, and the list
//! is read again until the wanted curve is there with every other one unchanged, or 5 s have passed.
//! Nothing is sent again. The change selects the curve, so the preset in use is read after it.

use dc_core::{ReadError, Reading};
use dc_protocol::oppo::custom_eq::{CustomPreset, change_payload};
use dc_protocol::oppo::frame::MAX_PAYLOAD;
use dc_protocol::oppo::guard::{Refusal, encode_custom_eq};
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::OppoModel;
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::values::{Target, fail};
use super::write::{ACK_WAIT, ASK_AGAIN, CONFIRM_WINDOW, REFUSED};
use super::{Session, Stop};
use crate::oppo::{
    CUSTOM_EQ_BANDS_NOT_KNOWN, CUSTOM_EQ_CHANGED, CUSTOM_EQ_NAME, CUSTOM_EQ_NAME_LONG,
    CUSTOM_EQ_NONE_SAVED, CUSTOM_EQ_NOT_SAVED_HERE, CUSTOM_EQ_NOTHING_BACK, CUSTOM_EQ_SAME_NUMBER,
    CustomCurve, same_number,
};
use crate::saved_curves::Curve;
use crate::{ApiError, REPLY_WAIT, WriteOutcome};

/// The feature named in errors.
const CUSTOM_EQ: &str = "custom equalizer";
/// The reply of `0x0418`.
const SET_REPLY: u16 = 0x8418;

/// The preset `curve` changes in `list`, and the payload that does it. Nothing is sent.
///
/// # Errors
/// [`ApiError::NotSupported`] where the earbuds keep no curve, report other bands or another range
/// than their model is known to have, or a name that cannot be sent back;
/// [`ApiError::FeatureNotOnModel`] where the model has no curve; [`ApiError::InvalidValue`] for a
/// preset that is not in the list, another band count or a gain outside its range.
pub(super) fn change_of<'a>(
    model: &OppoModel,
    list: &'a [CustomPreset],
    curve: CustomCurve,
) -> Result<(&'a CustomPreset, Vec<u8>), ApiError> {
    if !model.has_custom_eq() {
        return Err(ApiError::FeatureNotOnModel {
            feature: CUSTOM_EQ,
            model: model.name,
        });
    }
    let not = |reason| ApiError::NotSupported { reason };
    let invalid = |what| ApiError::InvalidValue { what };
    if list.is_empty() {
        return Err(not(CUSTOM_EQ_NONE_SAVED));
    }
    if same_number(list) {
        return Err(not(CUSTOM_EQ_SAME_NUMBER));
    }
    let preset = list.iter().find(|p| p.id == curve.preset());
    let preset = preset.ok_or(invalid("custom equalizer preset"))?;
    if preset.bands.len() != curve.gains().len() {
        return Err(invalid("custom equalizer band count"));
    }
    let outside = |gain: &i8| !(preset.min..=preset.max).contains(gain);
    if curve.gains().iter().any(outside) {
        return Err(invalid("custom equalizer gain"));
    }
    let payload = change_payload(preset, curve.gains()).ok_or(not(CUSTOM_EQ_NAME))?;
    if payload.len() > MAX_PAYLOAD {
        return Err(not(CUSTOM_EQ_NAME_LONG));
    }
    match encode_custom_eq(model.product_id, 0, &payload) {
        Ok(_) => Ok((preset, payload)),
        Err(Refusal::NeverSent(_) | Refusal::NotListed(_)) => Err(not(super::write::NOT_SENT)),
        Err(Refusal::Payload(_)) => Err(not(CUSTOM_EQ_BANDS_NOT_KNOWN)),
    }
}

/// Whether `after` is `before` with preset `curve.preset()` given its gains and nothing else
/// changed. Which preset is selected does not count: the change selects its own.
fn only_changed(before: &[CustomPreset], after: &[CustomPreset], curve: CustomCurve) -> bool {
    before.len() == after.len()
        && before.iter().zip(after).all(|(old, new)| {
            let mut wanted = old.clone();
            wanted.selected = new.selected;
            if old.id == curve.preset() {
                for (band, gain) in wanted.bands.iter_mut().zip(curve.gains()) {
                    band.gain = *gain;
                }
            }
            wanted == *new
        })
}

impl Session {
    /// One change of a saved curve, answered when the list shows it or does not in time. A link that
    /// ends after the frame went out leaves it not confirmed.
    pub(super) async fn change_curve(
        &mut self,
        curve: CustomCurve,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        let mut sent = false;
        match self.curve_change(curve, &mut sent).await {
            Ok(outcome) => {
                debug!(?outcome, "curve change finished");
                let _ = reply.send(outcome);
                Ok(())
            }
            Err(stop) => {
                let _ = reply.send(if sent {
                    Ok(WriteOutcome::NotConfirmed)
                } else {
                    Err(ApiError::NotConnected)
                });
                Err(stop)
            }
        }
    }

    async fn curve_change(
        &mut self,
        curve: CustomCurve,
        sent: &mut bool,
    ) -> Result<Result<WriteOutcome, ApiError>, Stop> {
        let unknown = ApiError::StateUnknown { feature: CUSTOM_EQ };
        let Some(model) = self.changed_as() else {
            return Ok(Err(self.no_model()));
        };
        // Refused on what is shown first, so a change that cannot be made asks nothing.
        let shown = self.curves_shown();
        if shown.is_none() && model.has_custom_eq() {
            return Ok(Err(unknown));
        }
        let shown = shown.unwrap_or_default();
        let shown = match change_of(model, &shown, curve) {
            Ok((preset, _)) => saved(preset),
            Err(error) => return Ok(Err(error)),
        };
        let Some(before) = self.curves_now().await? else {
            return Ok(Err(unknown));
        };
        if self.changed_as() != Some(model) {
            return Ok(Err(unknown));
        }
        let (preset, payload) = match change_of(model, &before, curve) {
            Ok(change) => change,
            Err(error) => return Ok(Err(error)),
        };
        // A change made elsewhere since it was shown: the person decided on another curve.
        if saved(preset) != shown {
            return Ok(Err(ApiError::NotSupported {
                reason: CUSTOM_EQ_CHANGED,
            }));
        }
        let device = self.state.borrow().id;
        let now = curve_now(preset);
        let wanted = bytes_of(curve.gains());
        if curve.is_put_back() && self.curves.before(device, &now) != Some(wanted.clone()) {
            return Ok(Err(ApiError::NotSupported {
                reason: CUSTOM_EQ_NOTHING_BACK,
            }));
        }
        if self.curves.keep(device, &now, &now.mark, &wanted).is_err() {
            return Ok(Err(ApiError::NotSupported {
                reason: CUSTOM_EQ_NOT_SAVED_HERE,
            }));
        }
        self.show_kept_curves();
        let due = Instant::now()
            .checked_add(CONFIRM_WINDOW)
            .unwrap_or_else(Instant::now);
        self.drain()?;
        let seq = self.next_seq();
        let Ok(bytes) = encode_custom_eq(model.product_id, seq, &payload) else {
            return Ok(Err(ApiError::NotSupported {
                reason: super::write::NOT_SENT,
            }));
        };
        self.refused = None;
        *sent = true;
        self.send_frame(seq, SET_REPLY, bytes, ACK_WAIT).await?;
        if self.refused.take().is_some() {
            // What they keep after refusing is read, not assumed.
            self.curves_now().await?;
            return Ok(Err(ApiError::Refused { reason: REFUSED }));
        }
        let mut confirmed = false;
        while !confirmed && Instant::now() < due {
            confirmed = self
                .curves_now()
                .await?
                .is_some_and(|after| only_changed(&before, &after, curve));
            if !confirmed {
                let again = Instant::now().checked_add(ASK_AGAIN).unwrap_or(due);
                self.pump_until(again.min(due), |_| false).await?;
            }
        }
        // The change selects the curve, or does not: what the earbuds say is in use is shown.
        self.state
            .send_modify(|s| fail(s, Target::Eq, &ReadError::NotReadYet));
        self.ask(Request::EqPreset, REPLY_WAIT).await?;
        Ok(Ok(if confirmed {
            WriteOutcome::Confirmed
        } else {
            WriteOutcome::NotConfirmed
        }))
    }

    /// The list in the snapshot, if it is one read on this link.
    fn curves_shown(&self) -> Option<Vec<CustomPreset>> {
        let state = self.state.borrow();
        match &state.oppo.as_ref()?.custom_eq {
            Reading::Value { value, .. } => Some(value.clone()),
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        }
    }

    /// The list as the earbuds give it now. The one shown stays while it is asked for, and an older list is never taken
    /// for this answer: without one, what is shown is dropped.
    async fn curves_now(&mut self) -> Result<Option<Vec<CustomPreset>>, Stop> {
        let replies = self.list_replies;
        self.ask(Request::CustomEqList, REPLY_WAIT).await?;
        if self.list_replies == replies {
            self.state
                .send_modify(|s| fail(s, Target::CustomEq, &ReadError::NotReadYet));
        }
        Ok(self.curves_shown())
    }

    /// Puts in the snapshot the old copies that can be put back on the curves listed now.
    pub(super) fn show_kept_curves(&self) {
        let device = self.state.borrow().id;
        let kept: Vec<CustomCurve> = self
            .curves_shown()
            .unwrap_or_default()
            .iter()
            .filter_map(|preset| {
                let old = self.curves.before(device, &curve_now(preset))?;
                let gains: Vec<i8> = old.iter().map(|b| i8::from_ne_bytes([*b])).collect();
                CustomCurve::new(preset.id, &gains)
            })
            .collect();
        self.state.send_if_modified(|s| {
            let Some(o) = s.oppo.as_mut().filter(|o| o.custom_before != kept) else {
                return false;
            };
            o.custom_before.clone_from(&kept);
            true
        });
    }
}

/// What tells a saved curve apart: its number, its name and its gains.
fn saved(preset: &CustomPreset) -> (u8, String, Vec<u8>) {
    (preset.id, preset.name.clone(), curve_now(preset).mark)
}

fn curve_now(preset: &CustomPreset) -> Curve<'_> {
    let gains: Vec<i8> = preset.bands.iter().map(|b| b.gain).collect();
    Curve {
        slot: preset.id,
        name: &preset.name,
        mark: bytes_of(&gains),
    }
}

fn bytes_of(gains: &[i8]) -> Vec<u8> {
    gains.iter().map(|g| g.to_ne_bytes()[0]).collect()
}
