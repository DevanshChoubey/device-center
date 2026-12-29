//! Pause when an earbud comes out (feature 3): the app's side. `dc_api::pause::EarPause` decides
//! when; the desktop thread pauses and resumes the players; this keeps what each pause did, for
//! the Ear Detection page and the notification.
//!
//! - The checks run whether the switches are on or not, so turning one on does not act on an
//!   earbud that came out long ago (as the low-battery alerts do).
//! - Only players the desktop confirmed paused are given to `EarPause`, so only those can be
//!   resumed; one that stayed playing makes the page say so.
//! - An answer that comes after the earbuds are back in (or after a newer pause) is not used: its
//!   players are let go, never resumed.
//! - A player someone used meanwhile is let go too (the desktop reports it).

use std::collections::BTreeMap;

use dc_api::DeviceSnapshot;
use dc_api::desktop::DesktopError;
use dc_api::desktop::notify::Notice;
use dc_api::desktop::player::{PauseReport, PlayerToken};
use dc_api::desktop::service::{Command, Desktop, PlayerCommand};
use dc_api::pause::{EarPause, PauseAction, PlayerId};
use dc_core::{DeviceId, Timestamp};

use super::notice;
use crate::prefs::EarPrefs;
use crate::view::galaxy::ear::{Outcome, reports_wear};

/// A pause asked of the desktop and not answered yet.
#[derive(Debug)]
struct Asked {
    device: DeviceId,
    /// When the earbud was read out.
    out_at: Timestamp,
    /// The notification to show if something is paused.
    notice: Option<Notice>,
}

/// The app's side of pausing and resuming.
#[derive(Debug, Default)]
pub struct Ears {
    logic: EarPause,
    /// Whether the desktop was asked if players can be paused.
    probed: bool,
    /// Its answer.
    players: Option<Result<(), DesktopError>>,
    next: u64,
    asked: BTreeMap<u64, Asked>,
    /// The newest pause asked for each device.
    newest: BTreeMap<DeviceId, u64>,
    outcomes: BTreeMap<DeviceId, Outcome>,
}

impl Ears {
    /// Takes the device list. Asks the desktop, once, whether players can be paused when an
    /// earbud that reports wear is listed; then pauses or resumes as `EarPause` says, when the
    /// switches are on. Returns whether the page's state changed.
    pub fn check(
        &mut self,
        desktop: &Desktop,
        devices: &[DeviceSnapshot],
        prefs: EarPrefs,
        now: Timestamp,
    ) -> bool {
        if !self.probed && devices.iter().any(reports_wear) {
            self.probed = desktop.send(Command::Players(PlayerCommand::Probe));
        }
        let mut changed = false;
        for action in self.logic.check(devices) {
            changed = true;
            match action {
                PauseAction::Pause { device } => self.pause(desktop, devices, device, prefs, now),
                PauseAction::Resume { device: _, players } => {
                    let tokens = tokens(&players);
                    let command = if prefs.pause && prefs.resume {
                        let request = self.request();
                        PlayerCommand::Resume {
                            request,
                            players: tokens,
                        }
                    } else {
                        PlayerCommand::Forget(tokens)
                    };
                    if !desktop.send(Command::Players(command)) {
                        tracing::warn!("a resume was dropped: the desktop thread is behind");
                    }
                }
            }
        }
        // A pause that is over (the earbuds are back in, or the link went) says nothing more.
        let before = self.outcomes.len();
        let logic = &self.logic;
        self.outcomes.retain(|device, _| logic.is_out(*device));
        changed | (self.outcomes.len() != before)
    }

    fn request(&mut self) -> u64 {
        self.next = self.next.wrapping_add(1);
        self.next
    }

    fn pause(
        &mut self,
        desktop: &Desktop,
        devices: &[DeviceSnapshot],
        device: DeviceId,
        prefs: EarPrefs,
        now: Timestamp,
    ) {
        // Switched off, or no way to pause here: nothing is asked and nothing is claimed.
        if !prefs.pause || !self.players_here() || !desktop.present() {
            return;
        }
        let request = self.request();
        if !desktop.send(Command::Players(PlayerCommand::Pause { request })) {
            tracing::warn!("a pause was dropped: the desktop thread is behind");
            self.outcomes
                .insert(device, Outcome::Failed { out_at: now });
            return;
        }
        let (parts, unnamed) = (self.logic.came_out(device), self.logic.unnamed_out(device));
        let notice = devices
            .iter()
            .find(|d| d.id == device)
            .and_then(|d| notice::music_paused(d, &parts, unnamed));
        self.asked.insert(
            request,
            Asked {
                device,
                out_at: now,
                notice,
            },
        );
        self.newest.insert(device, request);
        self.outcomes.insert(device, Outcome::Pausing);
    }

    /// Takes the desktop's answer to a pause. Returns the notification to show, if any.
    pub fn paused(
        &mut self,
        desktop: &Desktop,
        request: u64,
        result: Result<PauseReport, DesktopError>,
        now: Timestamp,
    ) -> Option<Notice> {
        let asked = self.asked.remove(&request)?;
        let device = asked.device;
        let current = self.newest.get(&device) == Some(&request) && self.logic.is_out(device);
        if self.newest.get(&device) == Some(&request) {
            self.newest.remove(&device);
        }
        match result {
            Ok(report) => {
                if !current {
                    // Too late: nothing will resume these, so the desktop lets them go.
                    if !report.paused.is_empty() {
                        desktop.send(Command::Players(PlayerCommand::Forget(report.paused)));
                    }
                    return None;
                }
                let paused = !report.paused.is_empty();
                self.logic.paused(device, ids(&report.paused));
                let outcome = if report.still_playing > 0 {
                    Outcome::Failed {
                        out_at: asked.out_at,
                    }
                } else if paused {
                    Outcome::Paused { at: now }
                } else {
                    Outcome::NothingPlaying
                };
                self.outcomes.insert(device, outcome);
                paused.then_some(asked.notice).flatten()
            }
            Err(DesktopError::NotOnThisSystem) => {
                self.players = Some(Err(DesktopError::NotOnThisSystem));
                self.outcomes.remove(&device);
                None
            }
            Err(error) => {
                tracing::warn!(%error, "the players could not be paused");
                if current {
                    self.outcomes.insert(
                        device,
                        Outcome::Failed {
                            out_at: asked.out_at,
                        },
                    );
                }
                None
            }
        }
    }

    /// Takes the desktop's answer to [`PlayerCommand::Probe`].
    pub fn players(&mut self, result: Result<(), DesktopError>) {
        self.players = Some(result);
    }

    /// Someone used `player`: it is not resumed.
    pub fn touched(&mut self, player: PlayerToken) {
        self.logic.touched(&id(player));
    }

    /// Whether players can be paused here, as far as the desktop said: `false` only once it said
    /// this system cannot (`ear-os`). Not asked yet, a replay with no desktop, or another error
    /// is not "this system cannot".
    pub fn players_here(&self) -> bool {
        !matches!(self.players, Some(Err(DesktopError::NotOnThisSystem)))
    }

    /// What the last pause of `device` did, while its earbuds are out.
    pub fn outcome(&self, device: DeviceId) -> Option<Outcome> {
        self.outcomes.get(&device).copied()
    }
}

/// The desktop's token as `EarPause` names a player.
fn id(token: PlayerToken) -> PlayerId {
    PlayerId(token.number().to_string())
}

fn ids(tokens: &[PlayerToken]) -> Vec<PlayerId> {
    tokens.iter().copied().map(id).collect()
}

/// The tokens back from `EarPause`'s names; a name the app did not make is dropped.
fn tokens(players: &[PlayerId]) -> Vec<PlayerToken> {
    players
        .iter()
        .filter_map(|p| p.0.parse().ok().map(PlayerToken::from_number))
        .collect()
}
