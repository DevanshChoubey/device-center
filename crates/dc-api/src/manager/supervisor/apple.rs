//! The supervisor's side of a link to AirPods that is opened only when the person chose it
//! ([`crate::apple_link`]): wait for the choice, give up after the second trouble, and close when
//! it is taken back.

use dc_core::LinkState;
use dc_transport::TransportError;
use tokio::sync::watch;
use tracing::info;

use super::{Exit, SessionKind, Shared, Supervisor, Target};
use crate::airpods::{airpods_closed, airpods_unreadable};
use crate::apple_link::{AppleLink, Attempts, NOT_CHOSEN, Trouble, Wish};
use crate::manager::{Control, cancelled};

/// What a check says of a link that was given up; the device's readings say why.
const GIVEN_UP: &str = "Device Center stopped opening its link to these earbuds";

/// What a supervisor holds about such a link.
pub(super) struct Own {
    wish: watch::Receiver<Wish>,
    /// The last asking this supervisor has seen.
    presses: u64,
    attempts: Attempts,
    /// Why it was given up, until the person asks again.
    given_up: Option<String>,
}

impl Own {
    /// `None` for every device whose link opens by itself.
    pub(super) fn of(shared: &Shared, target: &Target) -> Option<Self> {
        let asks = shared.config().asks_before_apples_link
            && matches!(target.kind, SessionKind::Airpods { .. });
        asks.then(|| {
            let wish = shared.apple_links.follow(target.id);
            let presses = wish.borrow().presses;
            Self {
                wish,
                presses,
                attempts: Attempts::default(),
                given_up: None,
            }
        })
    }

    /// Where the link stands now; asking again starts over.
    fn now(&mut self) -> AppleLink {
        let wish = *self.wish.borrow_and_update();
        if wish.presses != self.presses {
            self.presses = wish.presses;
            self.attempts = Attempts::default();
            self.given_up = None;
        }
        match (&self.given_up, wish.on) {
            (_, false) => AppleLink::Off,
            (Some(why), true) => AppleLink::Stopped(why.clone()),
            (None, true) => AppleLink::On,
        }
    }
}

/// Answers once the person takes the choice back; never for a link without one.
pub(super) async fn turned_off(wish: &mut Option<watch::Receiver<Wish>>) {
    let Some(wish) = wish else {
        return std::future::pending().await;
    };
    // The manager holds the sender for as long as it runs.
    if wish.wait_for(|w| !w.on).await.is_err() {
        std::future::pending::<()>().await;
    }
}

impl Supervisor {
    pub(super) fn wish(&self) -> Option<watch::Receiver<Wish>> {
        self.own.as_ref().map(|own| own.wish.clone())
    }

    pub(super) fn turned_off(&self) -> bool {
        self.own.as_ref().is_some_and(|own| !own.wish.borrow().on)
    }

    pub(super) fn given_up(&self) -> bool {
        self.own.as_ref().is_some_and(|own| own.given_up.is_some())
    }

    /// Returns when a link may be opened; until then nothing is, and the device says why.
    pub(super) async fn wait_until_wanted(&mut self) -> Result<(), Exit> {
        loop {
            let Some(own) = &mut self.own else {
                return Ok(());
            };
            let link = own.now();
            let why = match &link {
                AppleLink::On => {
                    self.show_wanted();
                    return Ok(());
                }
                AppleLink::Off => NOT_CHOSEN.to_owned(),
                AppleLink::Stopped(why) => why.clone(),
            };
            self.show_closed(link, &why);
            if !self.listed_connected().await? {
                return Err(Exit::Gone);
            }
            let Some(mut wish) = self.wish() else {
                return Ok(());
            };
            tokio::select! {
                biased;
                () = cancelled(&mut self.cancel) => return Err(Exit::Shutdown),
                () = super::gone(&mut self.os_connected) => return Err(Exit::Gone),
                changed = wish.changed() => if changed.is_err() {
                    return Err(Exit::Shutdown);
                },
            }
        }
    }

    /// The device is connected and no link is opened: say so.
    fn show_closed(&mut self, link: AppleLink, why: &str) {
        let SessionKind::Airpods { model } = self.target.kind else {
            return;
        };
        info!("no link is opened until the person asks for it");
        self.shared.journal.stopped(
            self.target.id,
            if link == AppleLink::Off {
                NOT_CHOSEN
            } else {
                GIVEN_UP
            },
        );
        self.parked = true;
        self.attempt = 0;
        self.busy_since = None;
        self.unreached_since = None;
        self.set_control(Control::NotChosen);
        let now = self.now();
        self.state.send_if_modified(|s| {
            let before = s.clone();
            if !matches!(s.link, LinkState::Connected { .. }) {
                s.link = LinkState::Connected { since: now };
            }
            airpods_closed(s, model, why);
            if let Some(a) = &mut s.airpods {
                a.link = Some(link);
            }
            *s != before
        });
    }

    /// A link is about to be opened: what said why none was goes.
    fn show_wanted(&mut self) {
        let SessionKind::Airpods { model } = self.target.kind else {
            return;
        };
        let was_parked = std::mem::take(&mut self.parked);
        if was_parked {
            self.set_control(Control::Idle);
        }
        self.state.send_if_modified(|s| {
            let before = s.clone();
            if was_parked {
                s.link = LinkState::Connecting;
                airpods_unreadable(s, model, &dc_core::ReadError::NotReadYet);
            }
            if let Some(a) = &mut s.airpods {
                a.link = Some(AppleLink::On);
            }
            *s != before
        });
    }

    /// An open failed: counted when it says something about the link, not when the device left.
    pub(super) fn own_open_failed(&mut self, error: &TransportError) {
        match error {
            TransportError::ProfileBusy
            | TransportError::HeldBySystem
            | TransportError::ConnectionRefused
            | TransportError::Timeout
            | TransportError::ServiceNotFound
            | TransportError::NotOnThisPlatform
            | TransportError::Os(_) => self.trouble(Trouble::NotOpened(&error.to_string())),
            // Said by the refusal, or the device is not there.
            TransportError::Unsupported { .. }
            | TransportError::PermissionDenied
            | TransportError::NotConnected
            | TransportError::NotPaired
            | TransportError::AdapterMissing
            | TransportError::ServiceGone
            | TransportError::AdapterOff => {}
        }
    }

    /// A link that nobody closed ended.
    pub(super) fn own_link_closed(&mut self) {
        self.trouble(Trouble::Closed);
    }

    fn trouble(&mut self, what: Trouble<'_>) {
        if let Some(own) = &mut self.own
            && let Some(why) = own.attempts.trouble(what)
        {
            own.given_up = Some(why);
        }
    }
}
