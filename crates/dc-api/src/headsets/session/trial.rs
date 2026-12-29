//! What a trial of the Bluetooth equalizer of an Arctis Nova 5 asks and sends ([`super::super::trials`]).

use dc_protocol::headsets::guard::nova::{
    Ask, Bands, Curve, Versions, encode, encode_tried, versions,
};

use super::{Fault, Features, HeadsetSnapshot, REPLY_SLICES, Session, Talk};
use crate::ApiError;

impl Session<'_> {
    /// The firmware and the ten bands, as the headset says them now; `None` when it does not.
    pub(in crate::headsets) fn bluetooth_now(
        &self,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
    ) -> Result<Option<(Versions, Bands)>, ApiError> {
        let said = self.about_bluetooth(s, features, None)?;
        Ok(features.five.versions.clone().zip(said))
    }

    /// Sends `bands` once, and asks what the headset has then.
    pub(in crate::headsets) fn try_bluetooth(
        &self,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
        bands: &Bands,
    ) -> Result<Option<Bands>, ApiError> {
        self.about_bluetooth(s, features, Some(bands))
    }

    fn about_bluetooth(
        &self,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
        send: Option<&Bands>,
    ) -> Result<Option<Bands>, ApiError> {
        let end = self.open().and_then(|mut talk| {
            talk.is_on(features)?;
            if let Some(bands) = send {
                talk.send_tried(bands)?;
                talk.is_on(features)?;
            } else {
                features.five.versions = Some(talk.nova_versions()?);
            }
            let bands = talk.nova_bands(Curve::Bluetooth)?;
            // The page shows what it has now, also while a trial runs.
            for extra in &mut s.extras {
                if super::super::trials::is_tried(extra.offer.what) {
                    let answer = talk.nova_extra(extra.offer.what);
                    self.settle(&mut extra.reading, answer, super::NOT_THERE)?;
                }
            }
            Ok(bands)
        });
        match end {
            Ok(bands) => Ok(Some(bands)),
            Err(fault @ (Fault::Off | Fault::Hid(_))) => {
                self.give_up(s, &fault);
                Err(ApiError::NotConnected)
            }
            Err(Fault::Refused) => Err(ApiError::Shutdown),
            Err(
                Fault::NoReply
                | Fault::Declined
                | Fault::Invalid(_)
                | Fault::Missing
                | Fault::ChangedMore { .. },
            ) => Ok(None),
        }
    }

    /// Asks a headset for its firmware, where something may be open on it.
    pub(in crate::headsets) fn versions(&self, features: &mut Features) {
        let asked = self.open().and_then(|mut talk| talk.nova_versions());
        features.five.versions = asked.ok();
    }
}

impl Talk<'_> {
    /// The firmware of a Nova 5 and of its dongle.
    fn nova_versions(&mut self) -> Result<Versions, Fault> {
        let frame = encode(self.model, &Ask::Versions)?;
        self.link.write(&frame)?;
        self.hear(REPLY_SLICES, |r| Some(Ok(versions(r)?)))
    }

    /// The ten bands by a command that is open only here, by a trial or a yes.
    pub(super) fn send_tried(&mut self, bands: &Bands) -> Result<(), Fault> {
        let frame = encode_tried(self.model, bands)?;
        self.sent = true;
        self.said.heard.clear();
        self.link.write(&frame)?;
        self.pause(1)
    }
}
