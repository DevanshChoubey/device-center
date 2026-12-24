//! The sound codec of a Bluetooth headset on this computer (feature 5; design/mock/index.html
//! `pageFConn` "Sound codec", approved 2026-12-05, and G121): the codec its music uses, the codecs
//! both the headset and this computer offer, and whether a call is using the link.
//!
//! The sound system confirms every change: a switch returns only after the new codec reads back
//! (rule A5), and one that does not read back is an error, never assumed.
//!
//! - Linux: WirePlumber, through `pw-dump` (read) and `wpctl set-profile` (write). See
//!   `WirePlumber` (Linux only) and `docs/codec-capture.md` (its shape observed on the owner's XM4).
//! - Windows and macOS: none. Both systems choose the codec themselves and offer apps no way to
//!   read or change it, so [`for_this_system`] gives no backend and the app shows `codec-os`.
//!
//! Headsets are named by [`DeviceId`], never by address (rule D7).

use std::collections::BTreeMap;
#[cfg(target_os = "linux")]
use std::time::Duration;

use dc_core::DeviceId;

use crate::DesktopError;
use crate::mic::DeviceIds;

#[cfg(target_os = "linux")]
pub(crate) mod wireplumber;
#[cfg(target_os = "linux")]
pub use wireplumber::WirePlumber;

/// A Bluetooth audio codec, by the short name PipeWire gives it (`spa/param/bluetooth/type-info.h`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Codec {
    /// `sbc`, the codec every headset has.
    Sbc,
    /// `sbc_xq`, SBC at a higher bit rate.
    SbcXq,
    /// `aac`.
    Aac,
    /// `aac_eld`.
    AacEld,
    /// `aptx`.
    Aptx,
    /// `aptx_hd`.
    AptxHd,
    /// `aptx_ll`.
    AptxLl,
    /// `ldac`.
    Ldac,
    /// `lc3`, LE Audio's codec.
    Lc3,
    /// `lhdc_v5`.
    LhdcV5,
    /// `faststream`.
    FastStream,
    /// `msbc`, wide-band call quality.
    Msbc,
    /// `cvsd`, narrow-band call quality.
    Cvsd,
    /// `lc3_swb`, super-wide-band call quality.
    Lc3Swb,
    /// Any other name the sound system gives, shown as it is.
    Other(String),
}

impl Codec {
    /// The codec PipeWire calls `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "sbc" => Self::Sbc,
            "sbc_xq" => Self::SbcXq,
            "aac" => Self::Aac,
            "aac_eld" => Self::AacEld,
            "aptx" => Self::Aptx,
            "aptx_hd" => Self::AptxHd,
            "aptx_ll" => Self::AptxLl,
            "ldac" => Self::Ldac,
            "lc3" => Self::Lc3,
            "lhdc_v5" => Self::LhdcV5,
            "faststream" => Self::FastStream,
            "msbc" => Self::Msbc,
            "cvsd" => Self::Cvsd,
            "lc3_swb" => Self::Lc3Swb,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The name people know it by ("LDAC", "aptX HD").
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Sbc => "SBC",
            Self::SbcXq => "SBC XQ",
            Self::Aac => "AAC",
            Self::AacEld => "AAC-ELD",
            Self::Aptx => "aptX",
            Self::AptxHd => "aptX HD",
            Self::AptxLl => "aptX LL",
            Self::Ldac => "LDAC",
            Self::Lc3 => "LC3",
            Self::LhdcV5 => "LHDC V5",
            Self::FastStream => "FastStream",
            Self::Msbc => "mSBC",
            Self::Cvsd => "CVSD",
            Self::Lc3Swb => "LC3-SWB",
            Self::Other(name) => name,
        }
    }
}

/// What a headset's audio link carries now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// Music, with this codec.
    Music(Codec),
    /// A call (an app uses the headset microphone), with this codec.
    Call(Codec),
    /// Connected, with no audio (the sound system's profile "Off").
    Off,
}

/// A codec the headset can be switched to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Offer {
    /// This codec.
    Named(Codec),
    /// The codec the sound system ranks first, which it names only while it is in use (G121
    /// "Best available").
    Best,
}

/// One headset's codec, as the sound system reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadsetCodec {
    /// What its link carries now.
    pub link: Link,
    /// The music codecs both it and this computer offer, the sound system's first choice first.
    pub offered: Vec<Offer>,
}

/// What the sound system reads now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecReading {
    /// The Bluetooth headsets the sound system lists, by device. One it lists in a shape this
    /// reader does not know is left out, never guessed.
    pub headsets: BTreeMap<DeviceId, HeadsetCodec>,
}

impl CodecReading {
    /// Whether `device` is on `to` now.
    #[must_use]
    pub fn is_on(&self, device: DeviceId, to: &Offer) -> bool {
        self.headsets
            .get(&device)
            .is_some_and(|h| match (&h.link, to) {
                (Link::Music(now), Offer::Named(asked)) => now == asked,
                // The first offer is the codec the sound system ranks first; named once it plays.
                (Link::Music(now), Offer::Best) => {
                    h.offered.first() == Some(&Offer::Named(now.clone()))
                }
                (Link::Call(_) | Link::Off, Offer::Named(_) | Offer::Best) => false,
            })
    }
}

/// One way to read and change headset codecs. Blocking: the desktop thread calls it.
pub trait Codecs: Send {
    /// What the sound system reads now.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when the sound system cannot be read by an app (Linux without
    /// PipeWire's tools); [`DesktopError::Refused`] when it did not answer.
    fn read(&mut self) -> Result<CodecReading, DesktopError>;

    /// Switches the music of `device` to `to`, and returns the reading that confirms it.
    ///
    /// # Errors
    /// As [`Codecs::read`]; [`DesktopError::Refused`] also when the headset is not listed, is in a
    /// call (a switch would end it), does not offer `to`, or the switch did not read back.
    fn switch(&mut self, device: DeviceId, to: &Offer) -> Result<CodecReading, DesktopError>;
}

/// This system's codec backend: WirePlumber on Linux, none on Windows and macOS (neither lets an
/// app read or change the codec). Nothing is asked of the system here. Called only by the app's
/// run path.
#[must_use]
pub fn for_this_system(ids: DeviceIds) -> Option<Box<dyn Codecs>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(WirePlumber::new(ids)))
    }
    #[cfg(not(target_os = "linux"))]
    {
        drop(ids);
        None
    }
}

/// A switch is read back this many times, this far apart (2 s): the headset's audio node goes
/// away and comes back while the link is set up again. Observed on the owner's XM4 (PipeWire
/// 1.6.2, 2026-12-06): 92 to 691 ms.
#[cfg(target_os = "linux")]
pub(crate) const CONFIRM_TRIES: u32 = 10;
#[cfg(target_os = "linux")]
pub(crate) const CONFIRM_EVERY: Duration = Duration::from_millis(200);

#[cfg(test)]
mod tests;
