// Our code. The bits that gate a read are derived-private: PN-OPPO-248 (3), PN-OPPO-418 (29) and
// PN-OPPO-369 (34).

//! The reads of a model, and which of them this link's command bitmap leaves out. Both sessions ask
//! [`Session::admit`], so a read is gated in one way whichever of them sends it.

use dc_core::ReadError;
use dc_protocol::oppo::bitmap::{BASS_LEVEL, BASS_TONES, CUSTOM_EQ, DUAL_HOSTS, GESTURES};
use dc_protocol::oppo::messages::Request;
use dc_protocol::oppo::models::{Bass, Feature, HEARING_PROFILE_QUERY, OppoModel};

use super::values::{Target, custom_eq_not_read, fail, gestures_not_listed, hosts_not_read};
use super::{Session, Stop};
use crate::REPLY_WAIT;
use crate::oppo::{
    CUSTOM_EQ_CAPS_NOT_READ, CUSTOM_EQ_NOT_LISTED, HOSTS_CAPS_NOT_READ, HOSTS_NOT_LISTED,
};

/// The question for the bass of `model`, in the form it has.
pub(super) fn bass_read(model: &OppoModel) -> Option<Request> {
    model.bass().map(|bass| match bass {
        Bass::Level => Request::BassLevel,
        Bass::Tones => Request::BassTones,
    })
}

impl Session {
    /// Asks for every reading the model has, one request at a time.
    pub(super) async fn read_all(&mut self) -> Result<(), Stop> {
        let Some(model) = self.model.or(self.by_name) else {
            return Ok(());
        };
        let mut reads = vec![Request::Battery];
        if !model.noise.is_empty() {
            reads.push(Request::NoiseControl);
        }
        if !model.features.is_empty() {
            reads.push(Request::FeatureSwitches(model.features));
        }
        if !model.eq_presets.is_empty() {
            reads.push(Request::EqPreset);
        }
        reads.extend(bass_read(model));
        // The paced session leaves out what the earbuds' bitmap does not list.
        reads.retain(|r| self.listed(r));
        if model.gestures().is_some() {
            reads.push(Request::Gestures);
        }
        if model.has_custom_eq() {
            reads.push(Request::CustomEqList);
        }
        if model.has(Feature::HearingProfile) {
            reads.push(Request::FeatureSwitches(&HEARING_PROFILE_QUERY));
        }
        if model.has(Feature::DualConnection) {
            reads.push(Request::Hosts);
        }
        for request in reads {
            if self.admit(&request) {
                self.ask(request, REPLY_WAIT).await?;
            }
        }
        Ok(())
    }

    /// Whether this link's bitmap lets `request` go out; when it does not, the readings it asks
    /// about say why. Only these reads are gated here:
    ///
    /// - the gesture table is left out only where the bitmap has bit 3 clear: without a bitmap it is
    ///   read;
    /// - the bass (bit 38, or 54 for three levels) is left out only where the bitmap has the bit clear;
    /// - the custom equalizer list (bit 34, derived-private: PN-OPPO-369) and the dual connection
    ///   device list (bit 29, PN-OPPO-418) are read only where the bitmap lists them, as the source
    ///   does: no bitmap, or none with a byte for the bit, is no leave. The names and addresses of
    ///   the second are masked in a recording (`oppo/scrub.rs`); no address is kept.
    pub(super) fn admit(&mut self, request: &Request) -> bool {
        let listed = |bit| {
            self.caps
                .as_ref()
                .filter(|caps| caps.covers(bit))
                .map(|caps| caps.has_bit(bit))
        };
        if *request == Request::Gestures {
            let admitted = listed(GESTURES).unwrap_or(true);
            if !admitted {
                self.state.send_modify(gestures_not_listed);
            }
            return admitted;
        }
        if let Some((_, bit)) = [
            (Request::BassLevel, BASS_LEVEL),
            (Request::BassTones, BASS_TONES),
        ]
        .into_iter()
        .find(|(bass, _)| bass == request)
        {
            // An answer that ends before the bit says nothing about it (a real realme Buds Air 5's does).
            let admitted = listed(bit).unwrap_or(true);
            if !admitted {
                self.state
                    .send_modify(|s| fail(s, Target::Bass, &ReadError::NotReported));
            }
            return admitted;
        }
        if *request == Request::CustomEqList {
            let why = match listed(CUSTOM_EQ) {
                Some(true) => return true,
                Some(false) => CUSTOM_EQ_NOT_LISTED,
                None => CUSTOM_EQ_CAPS_NOT_READ,
            };
            self.state.send_modify(|s| custom_eq_not_read(s, why));
            return false;
        }
        if *request == Request::Hosts {
            let why = match listed(DUAL_HOSTS) {
                Some(true) => return true,
                Some(false) => HOSTS_NOT_LISTED,
                None => HOSTS_CAPS_NOT_READ,
            };
            self.state.send_modify(|s| hosts_not_read(s, why));
            return false;
        }
        true
    }
}
