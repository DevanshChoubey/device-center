//! An Arctis 9: the gain of its microphone, surround sound and the equalizer.

use dc_protocol::headsets::guard::nine::{Ask, Gains, encode, gains, value as value_in};
use dc_protocol::headsets::models::Extra;

use super::{Fault, Features, Talk, out_of_range};

/// The frequencies of its bands (milescoviello/steelmc 7f97b20b, `arctis/src/protocol.rs` L45).
const HERTZ: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000];

impl Talk<'_> {
    pub(super) fn nine_gains(&mut self) -> Result<Gains, Fault> {
        if let Some(gains) = self.said.nine_gains {
            return Ok(gains);
        }
        let frame = encode(self.model, Ask::Gains)?;
        self.link.write(&frame)?;
        let said = self.hear(super::REPLY_SLICES, |r| gains(r).map(Ok))?;
        // Another program can have set one between two steps.
        let said = said.map_err(|_| out_of_range("equalizer", 0))?;
        self.said.nine_gains = Some(said);
        Ok(said)
    }

    pub(super) fn nine_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        if !self.said.nine_known {
            self.is_known_nine()?;
        }
        if let Some(band) = what.band() {
            let band = usize::from(band);
            self.said.hertz = HERTZ.get(band).copied();
            return self.nine_gains()?.get(band).copied().ok_or(Fault::Missing);
        }
        let frame = encode(self.model, Ask::Value(what))?;
        self.link.write(&frame)?;
        self.hear(super::REPLY_SLICES, |r| value_in(what, r).map(Ok))
    }

    pub(super) fn nine_change(
        &mut self,
        features: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        self.is_known_nine()?;
        self.is_connected_nine()?;
        if what.band().is_some() {
            return self.change_band(features, what, value);
        }
        self.nine_send(Ask::Set(what, value))?;
        self.nine_extra(what)
    }

    /// Sends a change, and waits until the headset can be asked again.
    pub(super) fn nine_send(&mut self, ask: Ask) -> Result<(), Fault> {
        let frame = encode(self.model, ask)?;
        self.sent = true;
        self.said.nine_gains = None;
        self.link.write(&frame)?;
        self.pause(1)?;
        self.is_connected_nine()
    }
}
