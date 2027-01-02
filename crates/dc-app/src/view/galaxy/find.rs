//! Find my earbuds on a Galaxy device (gap G129): the "Find My Buds…" row, the banner every page of
//! the device opens with while the earbuds may ring, and the note beside its name.
//!
//! No source shows the earbuds answering a start, so nothing here says that they ring: only that
//! the sound was sent. The state is shared with the other brands ([`crate::finds`]). Copy and states are the mock's `gxFindRow` and `gxBanner`
//! (`design/mock/index.html`, scenes `galaxy-find*`), approved 2026-12-21 by the coordinator, under
//! the owner's delegation.

use dc_api::oppo::FindAction;
use dc_api::{
    ApiError, DeviceSnapshot, FindSound, FindWear, GALAXY_FIND_WEAR_NOT_KNOWN, GALAXY_FIND_WORN,
    Silence,
};

use super::{Field, GalaxyStatus, refused_text, status, write_waiting};
use crate::finds::FindAsk;
use crate::view::device::{display_name, link_is_connected};
use crate::view::headphones::{BannerAction, BannerTone, LinkBanner};
use crate::view::time::{Now, at_phrase};

/// The row's title.
pub const FIND_TITLE: &str = "Find My Buds\u{2026}";
/// The row's line while a sound can be started.
pub const FIND_SUB: &str = "Plays a loud sound from the buds";
/// The row's line while the device is not connected.
pub const FIND_CONNECT: &str = "Connect first to play a sound";
/// The row's line while another app holds the control channel (the words of the Firmware row).
pub const FIND_BUSY: &str = "Another app has the control channel";
/// The row's line while the wear state is not known.
pub const FIND_NOT_SAID: &str =
    "The earbuds have not said whether they are worn, so no sound can be played.";
/// The row's line while the earbuds may ring though a stop was asked for, or the link was lost.
pub const FIND_MAY_RING: &str = "They may still be ringing";
/// The note while they may ring though a stop was asked for, or the link was lost.
const NOTE_MAY_RING: &str = "May still be ringing";
/// Under the row: an earbud went in after the dialog opened.
pub const FIND_PUT_IN: &str =
    "No sound was played. An earbud was put in your ear before it started.";
/// Under the row: an earbud stopped saying whether it is worn after the dialog opened.
pub const FIND_NOT_KNOWN_ANY_MORE: &str =
    "No sound was played. It was not known whether both earbuds were out of your ears.";

/// What stands at the right of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindControl {
    /// Nothing: no sound can be started now.
    None,
    /// The row is a link that opens the confirmation.
    Open,
    /// "Starting…" with a spinner.
    Starting,
    /// The Stop button.
    Stop,
    /// "Stopping…" with a spinner.
    Stopping,
}

/// The "Find My Buds…" row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindRow {
    /// The line under the title.
    pub sub: String,
    /// The control at the right.
    pub control: FindControl,
    /// The error under the row: the last start was refused and nothing was sent.
    pub refused: Option<String>,
}

/// What the earbuds may be doing, for the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ringing {
    /// Nothing this app started goes on.
    No,
    /// Sent, no stop.
    Sent,
    /// A stop waits for its answer.
    Stopping,
    /// The earbuds did not confirm the stop.
    StopNotConfirmed,
    /// The stop was not sent.
    StopNotSent,
    /// The link ended after the start and is back.
    Back,
    /// The link is gone.
    Lost,
}

/// Whether a stop can reach the device: its link is up. A device that stopped answering is drawn as
/// reconnecting with its silence (`core::drawn`), but its link is still there.
fn reachable(s: &DeviceSnapshot) -> bool {
    link_is_connected(s) || matches!(s.silence, Silence::Silent { .. })
}

fn ringing(s: &DeviceSnapshot, ask: &FindAsk) -> Ringing {
    let sound = s.find_sound();
    if sound == FindSound::Quiet {
        return Ringing::No;
    }
    if !reachable(s) {
        return Ringing::Lost;
    }
    if ask.stopping {
        return Ringing::Stopping;
    }
    if matches!(ask.refused, Some((FindAction::Stop, _))) {
        return Ringing::StopNotSent;
    }
    match sound {
        FindSound::Quiet => Ringing::No,
        // Galaxy earbuds do not answer a start, so only `Sent` is reached.
        FindSound::Starting { .. } | FindSound::Accepted { .. } | FindSound::Sent { .. } => {
            Ringing::Sent
        }
        FindSound::Stopping { .. } => Ringing::Stopping,
        FindSound::StopNotConfirmed { .. } => Ringing::StopNotConfirmed,
        FindSound::LinkEnded { .. } => Ringing::Back,
    }
}

/// Whether `error` says the start never reached the earbuds, rather than that dc-api refused it.
fn not_reached(error: &ApiError) -> bool {
    matches!(
        error,
        ApiError::NotConnected
            | ApiError::Transport(_)
            | ApiError::BluetoothOff
            | ApiError::NoBluetoothAdapter
            | ApiError::BluetoothServiceGone
            | ApiError::DeviceUnknown
            | ApiError::Shutdown
    )
}

/// The banner over every page of the device, if it has one. Every state in which the earbuds may
/// ring and can be reached has the Stop button, also while a stop waits for its answer: it can be
/// pressed again at any time.
pub fn find_banner(s: &DeviceSnapshot, ask: &FindAsk) -> Option<LinkBanner> {
    let name = display_name(s);
    let make = |tone, bold: &str, rest: String, stop: bool| {
        Some(LinkBanner {
            tone,
            bold: bold.to_owned(),
            rest,
            actions: if stop {
                vec![BannerAction::StopSound]
            } else {
                Vec::new()
            },
            retry_without_settings: false,
        })
    };
    let keep_out = "They may still be ringing. Keep them out of your ears.";
    match ringing(s, ask) {
        Ringing::Sent => make(
            BannerTone::Info,
            "The earbuds should be ringing.",
            format!(
                "{name} does not confirm this, so listen for them. Press Stop when you have found \
                 them."
            ),
            true,
        ),
        Ringing::Stopping => make(
            BannerTone::Info,
            "Stopping the sound\u{2026}",
            format!("Waiting for {name} to confirm."),
            true,
        ),
        Ringing::StopNotConfirmed => make(
            BannerTone::Err,
            &format!("{name} did not confirm the stop."),
            keep_out.to_owned(),
            true,
        ),
        Ringing::StopNotSent => make(
            BannerTone::Err,
            "The stop could not be sent.",
            keep_out.to_owned(),
            true,
        ),
        Ringing::Back => make(
            BannerTone::Err,
            "The earbuds may still be ringing.",
            "The connection ended after the sound was sent, and is back. Keep them out of your \
             ears and press Stop."
                .to_owned(),
            true,
        ),
        Ringing::Lost => make(
            BannerTone::Err,
            "The earbuds may still be ringing.",
            format!(
                "The connection ended before {name} said the sound had stopped. Device Center can \
                 stop it once they connect again."
            ),
            false,
        ),
        Ringing::No => match &ask.refused {
            Some((FindAction::Start, error)) if not_reached(error) => make(
                BannerTone::Err,
                "The sound could not be sent.",
                format!("Device Center could not reach {name}. It does not try again by itself."),
                false,
            ),
            Some(_) | None => None,
        },
    }
}

/// The row's line for an earbud that is worn or does not say so; `None` when both are out.
fn wear_text(wear: FindWear) -> Option<String> {
    let one = |left: bool| if left { "left" } else { "right" };
    Some(match wear {
        FindWear::Out => return None,
        FindWear::Worn {
            left: true,
            right: true,
        } => "Both earbuds are in your ears. Take them out first.".to_owned(),
        FindWear::Worn { left, .. } => format!(
            "The {} earbud is in your ear. Take both earbuds out first.",
            one(left)
        ),
        FindWear::NotKnown {
            left_away: true,
            right_away: true,
        } => {
            "The earbuds are not connected, so it is not known whether they are worn. No sound can \
              be played."
                .to_owned()
        }
        FindWear::NotKnown {
            left_away: false,
            right_away: false,
        } => FIND_NOT_SAID.to_owned(),
        FindWear::NotKnown { left_away, .. } => format!(
            "The {} earbud is not connected, so it is not known whether it is worn. No sound can \
             be played.",
            one(left_away)
        ),
    })
}

/// What the row says under it of a start that dc-api refused.
fn refused_line(ask: &FindAsk) -> Option<String> {
    match &ask.refused {
        Some((FindAction::Start, error)) if !not_reached(error) => Some(match error {
            ApiError::NotSupported { reason } if *reason == GALAXY_FIND_WORN => {
                FIND_PUT_IN.to_owned()
            }
            ApiError::NotSupported { reason } if *reason == GALAXY_FIND_WEAR_NOT_KNOWN => {
                FIND_NOT_KNOWN_ANY_MORE.to_owned()
            }
            other @ (ApiError::DeviceUnknown
            | ApiError::NotConnected
            | ApiError::FeatureNotOnModel { .. }
            | ApiError::WritePending
            | ApiError::InvalidValue { .. }
            | ApiError::Refused { .. }
            | ApiError::TimerNotOurs { .. }
            | ApiError::ChangedMore { .. }
            | ApiError::SentInPart
            | ApiError::ControlChannelBusy
            | ApiError::HeldBySystem
            | ApiError::ConnectionRefused
            | ApiError::Transport(_)
            | ApiError::StateUnknown { .. }
            | ApiError::ConnectFailed
            | ApiError::LinkNotConfirmed { .. }
            | ApiError::BluetoothOff
            | ApiError::NoBluetoothAdapter
            | ApiError::BluetoothServiceGone
            | ApiError::PermissionDenied
            | ApiError::TooManyRequests
            | ApiError::NotSupported { .. }
            | ApiError::IdKey(_)
            | ApiError::Startup(_)
            | ApiError::CorsairCoolingDown { .. }
            | ApiError::CorsairWakeUnavailable
            | ApiError::Shutdown) => format!("No sound was played: {other}."),
        }),
        Some(_) | None => None,
    }
}

/// The "Find My Buds…" row of a Galaxy device; `None` for any other. `write_pending` is whether a
/// change of the device waits for an answer: a sound is not started then, but always stopped.
pub fn find_row(
    s: &DeviceSnapshot,
    ask: &FindAsk,
    write_pending: bool,
    now: &Now,
) -> Option<FindRow> {
    let g = s.galaxy.as_ref()?;
    let plain = |sub: String, control| FindRow {
        sub,
        control,
        refused: None,
    };
    let sent = || {
        g.find.sent_at().map_or_else(
            || FIND_SUB.to_owned(),
            |at| format!("Sound sent {}", at_phrase(at, now)),
        )
    };
    match ringing(s, ask) {
        Ringing::Sent => return Some(plain(sent(), FindControl::Stop)),
        Ringing::Stopping => return Some(plain(sent(), FindControl::Stopping)),
        Ringing::StopNotConfirmed | Ringing::StopNotSent | Ringing::Back => {
            return Some(plain(FIND_MAY_RING.to_owned(), FindControl::Stop));
        }
        Ringing::No | Ringing::Lost => {}
    }
    // dc-api's answer for the model, before anything of the link: it does not change.
    if let Some(why) = refused_text(s, Field::Find) {
        return Some(plain(why, FindControl::None));
    }
    if !link_is_connected(s) {
        return Some(plain(FIND_CONNECT.to_owned(), FindControl::None));
    }
    if ask.starting {
        return Some(plain(FIND_SUB.to_owned(), FindControl::Starting));
    }
    if status(s) == Some(GalaxyStatus::Busy) {
        return Some(plain(FIND_BUSY.to_owned(), FindControl::None));
    }
    let wear = wear_text(FindWear::of(&g.wear));
    let control = if wear.is_some() || write_pending || ask.stopping || write_waiting(g) {
        FindControl::None
    } else {
        FindControl::Open
    };
    Some(FindRow {
        sub: wear.unwrap_or_else(|| FIND_SUB.to_owned()),
        control,
        refused: refused_line(ask),
    })
}

/// The note beside the device's name (the sidebar and the card) while the earbuds may ring and are
/// connected, in place of the mode.
pub fn find_note(s: &DeviceSnapshot) -> Option<&'static str> {
    if !link_is_connected(s) {
        return None;
    }
    match s.galaxy.as_ref()?.find {
        FindSound::Quiet => None,
        FindSound::Starting { .. } | FindSound::Accepted { .. } | FindSound::Sent { .. } => {
            Some("Find sound sent")
        }
        FindSound::Stopping { .. } => Some("Stopping the sound"),
        FindSound::StopNotConfirmed { .. } | FindSound::LinkEnded { .. } => Some(NOTE_MAY_RING),
    }
}

/// The note when a stop could not be sent, which the snapshot does not know: it replaces
/// [`find_note`]'s (`gx.find` `stopunsent`).
pub fn unsent_note(s: &DeviceSnapshot, ask: &FindAsk) -> Option<&'static str> {
    (s.galaxy.is_some() && link_is_connected(s) && ringing(s, ask) == Ringing::StopNotSent)
        .then_some(NOTE_MAY_RING)
}
