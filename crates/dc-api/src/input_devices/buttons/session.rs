//! What is done with one mouse whose buttons are wanted.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use dc_core::buttons::ButtonMove;
use dc_protocol::input::logitech::divert::{self, Control, Job, Presses, Report, Talk};
use dc_protocol::input::{Family, Plug};
use dc_transport::input::{HidError, InputBus, InputLink};

use super::bus::Gate;
use super::{ButtonInfo, ButtonsState, Place};
use crate::input_devices::talk::exchange;

/// How soon a mouse is asked again after one answer did not come, and how often before its buttons are given back.
const RETRY: Duration = Duration::from_secs(1);
const TRIES: u8 = 3;
/// Why a button that the mouse did not confirm does what it always does.
const UNSURE: &str = "the mouse did not confirm every button, so those were given back; if one does nothing, switch the mouse off and on";
/// How long before a mouse that gave no answer is asked again.
const AGAIN: Duration = Duration::from_secs(5);
/// How often it is asked whether its buttons still report to us: a mouse that was off in between has them back.
const LOOK: Duration = Duration::from_secs(30);

pub(super) struct Session {
    pub(super) place: Place,
    link: Option<Box<dyn InputLink>>,
    /// Whether the gate is held for [`Self::link`].
    heard: bool,
    gate: Option<Arc<Gate>>,
    buttons: Vec<ButtonInfo>,
    /// What the mouse confirmed as diverted, with its movement.
    taken: BTreeMap<u16, bool>,
    /// What it confirmed as given back, not yet said to the caller.
    given: Option<BTreeSet<u16>>,
    index: Option<u8>,
    back: Option<u8>,
    presses: Presses,
    /// Not before this.
    next: Option<Instant>,
    look: Option<Instant>,
    /// What was last tried to take, so that what it cannot do is not asked again and again.
    tried: BTreeMap<u16, bool>,
    problem: Option<String>,
    listed: bool,
    /// Conversations in a row that did not end as they should.
    misses: u8,
    /// Something is wanted that is not taken: its notice that it is connected again is waited for.
    waiting: bool,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

fn name_of(button: u16) -> String {
    Control::name(button).map_or_else(|| format!("Button {button:#06X}"), str::to_owned)
}

impl Session {
    pub(super) fn new(place: Place) -> Self {
        Self {
            place,
            link: None,
            heard: false,
            gate: None,
            buttons: Vec::new(),
            taken: BTreeMap::new(),
            given: None,
            index: None,
            back: None,
            presses: Presses::default(),
            next: None,
            look: None,
            tried: BTreeMap::new(),
            problem: None,
            listed: false,
            misses: 0,
            waiting: false,
        }
    }

    pub(super) fn state(&self) -> ButtonsState {
        ButtonsState {
            buttons: self.buttons.clone(),
            taken: self.taken.keys().copied().collect(),
            problem: self.problem.clone(),
        }
    }

    /// Whether reports are being waited for.
    pub(super) fn listens(&self) -> bool {
        let heard = !self.taken.is_empty() || self.waiting && self.index.is_some();
        self.link.is_some() && heard
    }

    /// Whether nothing more is to be done with it.
    pub(super) fn is_done(&self) -> bool {
        self.listed && self.taken.is_empty()
    }

    pub(super) fn take_given_back(&mut self) -> Option<BTreeSet<u16>> {
        self.given.take()
    }

    fn close(&mut self) {
        self.link = None;
        if self.heard {
            self.heard = false;
            if let Some(gate) = &self.gate {
                gate.let_go(&self.place.interface.identity);
            }
        }
    }

    fn open(&mut self, bus: &dyn InputBus, gate: &Arc<Gate>) -> bool {
        let bluetooth = self.place.interface.model.plug == Plug::Bluetooth;
        if self.link.is_some() {
            // The other thread wants to talk with it.
            if bluetooth && !gate.free(&self.place.interface.identity) {
                self.close();
                self.presses.forget();
            }
            return self.link.is_some();
        }
        if bluetooth {
            if !gate.hear(&self.place.interface.identity) {
                return false;
            }
            self.heard = true;
            self.gate = Some(Arc::clone(gate));
        }
        match bus.open(&self.place.interface) {
            Ok(link) => {
                self.link = Some(link);
                true
            }
            Err(e) => {
                self.failed(&e);
                false
            }
        }
    }

    fn failed(&mut self, error: &HidError) {
        self.problem = Some(match error {
            HidError::PermissionDenied => "the system does not let this app open the mouse".into(),
            HidError::Unplugged => "the mouse is not there".into(),
            HidError::Os(_) | HidError::NotTheListedInterface | HidError::NotOnThisPlatform => {
                "the mouse could not be opened or read".into()
            }
        });
        self.close();
        // A mouse that was away has its own buttons again.
        self.taken.clear();
        self.presses.forget();
        self.misses = self.misses.saturating_add(1);
        let wait = if self.misses < TRIES { RETRY } else { AGAIN };
        self.next = Instant::now().checked_add(wait);
    }

    /// Has the conversation over the open link.
    fn converse(&mut self, job: Job) -> Option<Report> {
        let model = self.place.interface.model;
        let mut talk = Talk::new(model, self.place.slot, job)?;
        let link = self.link.as_mut()?;
        // Never cut off: giving back has to be finished also while the app ends.
        let never = AtomicBool::new(false);
        let mut error = None;
        while let Some(next) = talk.next() {
            match exchange(&mut **link, &next, &never) {
                Ok(Some(report)) => talk.answer(&report),
                Ok(None) => {}
                Err(e) => {
                    error = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = error {
            self.failed(&e);
            return None;
        }
        Some(talk.report().clone())
    }

    fn see(&mut self, report: &Report) {
        self.index = report.index.or(self.index);
        self.back = report.back.or(self.back);
        if !report.controls.is_empty() {
            self.listed = true;
            self.buttons = report
                .controls
                .iter()
                .map(|c| ButtonInfo {
                    button: c.cid,
                    name: name_of(c.cid),
                    movement: c.movement,
                })
                .collect();
        }
        self.problem = report.failed.as_ref().map(|e| {
            if self.index.is_none() {
                "this mouse has no buttons that can be given to the app".to_owned()
            } else {
                e.to_string()
            }
        });
        if report.failed.is_some() {
            self.next = Instant::now().checked_add(AGAIN);
        }
    }

    fn give_back(&mut self, wanted: Vec<(u16, bool)>) {
        let wanted_len = wanted.len();
        let Some(report) = self.converse(Job::GiveBack(wanted)) else {
            return;
        };
        self.see(&report);
        for cid in &report.given_back {
            self.taken.remove(cid);
        }
        if report.given_back.len() < wanted_len {
            self.next = Instant::now().checked_add(AGAIN);
        }
        self.given.get_or_insert_default().extend(report.given_back);
    }

    /// Gives back everything in `had` or taken now, and closes. Which were confirmed; `None` when the mouse could not
    /// be talked with.
    pub(super) fn give_all_back(
        &mut self,
        bus: &dyn InputBus,
        gate: &Arc<Gate>,
        had: &BTreeMap<u16, bool>,
    ) -> Option<BTreeSet<u16>> {
        let mut all = had.clone();
        all.extend(self.taken.clone());
        if all.is_empty() || !self.open(bus, gate) {
            return None;
        }
        self.give_back(all.into_iter().collect());
        self.close();
        self.given.take()
    }

    /// Does what is due, and listens for a moment. What was done on the mouse meanwhile.
    pub(super) fn step(
        &mut self,
        bus: &dyn InputBus,
        gate: &Arc<Gate>,
        desired: &BTreeMap<u16, bool>,
        noted: Option<&BTreeMap<u16, bool>>,
    ) -> Vec<(u16, ButtonMove)> {
        let now = Instant::now();
        if self.place.interface.model.family != Family::Logitech {
            return Vec::new();
        }
        // What changed since the last work is done at once; the rest waits its turn.
        let changed = *desired != self.tried;
        let unwanted: BTreeMap<u16, bool> = noted
            .into_iter()
            .flatten()
            .chain(&self.taken)
            .filter(|(cid, movement)| desired.get(cid) != Some(movement))
            .map(|(c, m)| (*c, *m))
            .collect();
        let missing: Vec<(u16, bool)> = desired
            .iter()
            .filter(|(cid, movement)| self.taken.get(cid) != Some(movement))
            .map(|(c, m)| (*c, *m))
            .collect();
        let look = !self.taken.is_empty() && self.look.is_some_and(|l| now >= l);
        let list = desired.is_empty() && unwanted.is_empty() && !self.listed;
        let take = !missing.is_empty();
        let work = !unwanted.is_empty() || take || look || list;
        let may = changed || look || self.next.is_none_or(|n| now >= n);
        if work && may && self.open(bus, gate) {
            self.next = None;
            self.tried = desired.clone();
            if !unwanted.is_empty() {
                self.give_back(unwanted.into_iter().collect());
            }
            if list && let Some(report) = self.converse(Job::List) {
                self.see(&report);
                self.listed = report.failed.is_none() || report.index.is_none();
            }
            if take {
                self.take(&missing);
            } else if look {
                self.check_taken();
            }
        } else if self.listens() {
            // By Bluetooth the other thread can want the mouse meanwhile.
            let _ = self.open(bus, gate);
        }
        self.waiting = !desired.is_empty();
        if desired.is_empty() && self.taken.is_empty() {
            self.close();
            return Vec::new();
        }
        self.hear(desired)
    }

    fn take(&mut self, missing: &[(u16, bool)]) {
        let Some(report) = self.converse(Job::Take(missing.to_vec())) else {
            return;
        };
        self.see(&report);
        for (cid, movement) in missing {
            if report.taken.contains(cid) {
                self.taken.insert(*cid, *movement);
            }
        }
        self.look = Instant::now().checked_add(LOOK);
        // What the mouse says it cannot do is not a lost answer.
        let lost: Vec<(u16, bool)> = missing
            .iter()
            .filter(|(cid, movement)| {
                let can = |b: &ButtonInfo| b.button == *cid && (b.movement || !movement);
                !report.taken.contains(cid)
                    && (self.buttons.is_empty() || self.buttons.iter().any(can))
            })
            .copied()
            .collect();
        if lost.is_empty() {
            self.misses = 0;
            if missing.iter().any(|m| !report.taken.contains(&m.0)) {
                self.problem = Some("the mouse did not confirm every button".to_owned());
                self.next = Instant::now().checked_add(LOOK);
            }
            return;
        }
        self.misses = self.misses.saturating_add(1);
        if self.misses < TRIES {
            self.next = Instant::now().checked_add(RETRY);
        } else {
            self.misses = 0;
            // It may have taken one without our hearing it: then it must not stay dead.
            self.give_back(lost);
            self.problem = Some(UNSURE.to_owned());
            self.next = Instant::now().checked_add(LOOK);
        }
    }

    /// A mouse that was off in between, or that another program changed, reports its buttons to itself again.
    fn check_taken(&mut self) {
        let all: Vec<(u16, bool)> = self.taken.iter().map(|(c, m)| (*c, *m)).collect();
        let Some(report) = self.converse(Job::Look(all.clone())) else {
            return;
        };
        if report.failed.is_none() {
            self.misses = 0;
            self.taken.retain(|cid, _| report.taken.contains(cid));
            self.look = Instant::now().checked_add(LOOK);
            return;
        }
        self.misses = self.misses.saturating_add(1);
        if self.misses < TRIES {
            self.look = Instant::now().checked_add(RETRY);
        } else {
            self.misses = 0;
            self.give_back(all);
            self.taken.clear();
            self.problem = Some(UNSURE.to_owned());
            self.next = Instant::now().checked_add(LOOK);
        }
    }

    /// Waits a moment for what the mouse says by itself.
    fn hear(&mut self, desired: &BTreeMap<u16, bool>) -> Vec<(u16, ButtonMove)> {
        let (model, slot) = (self.place.interface.model, self.place.slot);
        let (Some(link), Some(index)) = (self.link.as_mut(), self.index) else {
            return Vec::new();
        };
        // Also with nothing taken: a mouse that was asleep says when it is back.
        match link.listen(divert::LISTEN) {
            Ok(report) => {
                let Some(event) = divert::event(model, slot, &report, index, self.back) else {
                    return Vec::new();
                };
                if event == divert::Event::Back {
                    // It has its own buttons again: they are taken anew at once.
                    self.taken.clear();
                    self.tried.clear();
                }
                let moves = |cid| desired.get(&cid) == Some(&true);
                self.presses.take(&event, moves)
            }
            Err(e) => {
                self.failed(&e);
                Vec::new()
            }
        }
    }
}
