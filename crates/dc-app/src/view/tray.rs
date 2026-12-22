//! The tray popover (design/mock/index.html `trayHtml`, `fTrayBtns`; New features approved by
//! the owner 2026-12-05), as a view. Built and tested, not shown yet: Linux trays show the text
//! menu (`desktop::menu`), and no Linux tray places a window beside its icon (coordinator ruling
//! B, 2026-12-05; gap G114).
//!
//! Each device keeps Home's card (name, batteries, freshness, button), so the popover never shows
//! what Home would not (rules A1, A2).

use dc_api::DeviceSnapshot;
use dc_core::{DeviceClass, DeviceId};

use super::batteries::TrayOthers;
use super::device::art_of;
use super::home::{Card, Standing, home};
use super::labels::{ModeBlock, ModeView, mode_block};
use super::time::Now;
use crate::link_requests::LinkRequest;
use crate::paint::svg::Art;

/// One device of the popover.
#[derive(Debug, Clone)]
pub enum PopRow {
    /// A device whose link is up, or that kept dated values: name, then its line at the right,
    /// batteries, and modes while it is live.
    Device {
        /// Home's card of it.
        card: Card,
        /// Its drawing.
        art: Art,
        /// The quick buttons (`fTrayBtns`): a dot titled "Connected" and Disconnect, for
        /// connected headphones and earbuds. The microphone button comes with that feature.
        buttons: bool,
        /// The modes, while it is live and has them.
        modes: Option<ModeBlock>,
    },
    /// A device that is not connected: one dim line and its button.
    Off {
        /// Home's card of it.
        card: Card,
        /// Its drawing.
        art: Art,
        /// "Studio Cans · not connected" or "· could not connect".
        line: String,
    },
}

/// The whole popover: its devices, or "No devices yet".
#[derive(Debug, Clone)]
pub struct Popover {
    /// Connected devices first, then those with dated values, then those not connected.
    pub rows: Vec<PopRow>,
    /// The other wireless devices' batteries, under them (gap G151).
    pub others: Option<TrayOthers>,
}

impl Popover {
    /// With the "Other devices" section (`AppCore::tray_others`).
    #[must_use]
    pub fn with_others(mut self, others: Option<TrayOthers>) -> Self {
        self.others = others;
        self
    }

    /// Whether it says "No devices yet" (with Add device): the app has none of its own.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// The popover of `devices` at `now`, with the connects and disconnects asked for here.
pub fn popover(
    devices: &[DeviceSnapshot],
    now: &Now,
    link_request: impl Fn(DeviceId) -> Option<LinkRequest>,
) -> Popover {
    let view = home(devices, now).with_link_requests(link_request);
    let snapshot = |id: DeviceId| devices.iter().find(|d| d.id == id);
    let mut rows = Vec::new();
    let mut off = Vec::new();
    for card in view.connected.into_iter().chain(view.not_connected) {
        let Some(device) = snapshot(card.id) else {
            continue;
        };
        let art = art_of(device);
        match card.standing {
            Standing::NotConnected | Standing::Connecting => {
                let state = if card.request == Some(LinkRequest::ConnectFailed) {
                    "could not connect"
                } else {
                    "not connected"
                };
                let line = format!("{} \u{b7} {state}", card.name);
                off.push(PopRow::Off { card, art, line });
            }
            Standing::Up | Standing::NotResponding | Standing::Lost | Standing::Reconnecting => {
                let live = card.standing == Standing::Up;
                let modes = match mode_block(device, now, None) {
                    ModeView::Block(block) if live && !device.listening_modes.is_empty() => {
                        Some(block)
                    }
                    ModeView::Block(_) | ModeView::Unsupported | ModeView::Unavailable(_) => None,
                };
                rows.push(PopRow::Device {
                    buttons: live && is_audio(device) && device.galaxy.is_none(),
                    card,
                    art,
                    modes,
                });
            }
        }
    }
    rows.extend(off);
    Popover { rows, others: None }
}

fn is_audio(device: &DeviceSnapshot) -> bool {
    match device.class {
        Some(DeviceClass::Headphones | DeviceClass::Earbuds) => true,
        Some(
            DeviceClass::Watch
            | DeviceClass::Band
            | DeviceClass::Ring
            | DeviceClass::Mic
            | DeviceClass::Other,
        )
        | None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::fixtures::{commute_buds, gym_buds, lost, now, studio_cans};

    fn kinds(p: &Popover) -> Vec<(String, &'static str)> {
        p.rows
            .iter()
            .map(|r| match r {
                PopRow::Device { card, buttons, .. } => {
                    (card.name.clone(), if *buttons { "buttons" } else { "line" })
                }
                PopRow::Off { line, .. } => (line.clone(), "off"),
            })
            .collect()
    }

    // derived-doc: design/mock/index.html `trayHtml` (up, then down with values, then off rows).
    #[test]
    fn connected_then_dated_then_not_connected() {
        let devices = vec![gym_buds(), lost(studio_cans(72)), commute_buds()];
        let p = popover(&devices, &now(), |_| None);
        assert_eq!(
            kinds(&p),
            [
                ("Commute Buds".to_owned(), "buttons"),
                ("Studio Cans".to_owned(), "line"),
                ("Gym Buds \u{b7} not connected".to_owned(), "off"),
            ]
        );
    }

    #[test]
    fn modes_only_while_live_and_a_failed_connect_says_so() {
        let devices = [studio_cans(72), lost(studio_cans(72))];
        let live = popover(&devices[..1], &now(), |_| None);
        assert!(matches!(
            &live.rows[0],
            PopRow::Device { modes: Some(_), .. }
        ));
        let gone = popover(&devices[1..], &now(), |_| None);
        assert!(matches!(&gone.rows[0], PopRow::Device { modes: None, .. }));
        let failed = popover(&[gym_buds()], &now(), |_| Some(LinkRequest::ConnectFailed));
        assert!(matches!(
            &failed.rows[0],
            PopRow::Off { line, .. } if line == "Gym Buds \u{b7} could not connect"
        ));
    }

    #[test]
    fn no_devices_is_empty() {
        assert!(popover(&[], &now(), |_| None).is_empty());
    }
}
