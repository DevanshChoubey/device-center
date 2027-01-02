//! One trial on earbuds, from the old value on the disk to the report, and what the sessions are told after a yes.

use std::fs::File;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceId, LinkState};
use dc_protocol::buds_trial::Tried;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use super::report::{self, Seen};
use super::store::{Running, State, Store};
use super::values::{BudsValue, not_from, now, ways};
use super::{
    BudsOpened, BudsTrialView, NOT_KEPT, NOT_THIS_ONE, NOTHING_RUNS, UNFINISHED, UNREADABLE, known,
    lock, refused,
};
use crate::input_devices::{Because, StuckBy, TrialStage};
use crate::manager::Shared;
use crate::session::SessionCommand;
use crate::ticket::Completer;
use crate::{ApiError, DeviceSnapshot, WriteOutcome};

const NO_OLD_VALUE: &str = "the device did not say what it has now, or it has something that could not be put back. Nothing was sent";

/// How long the device has to say what it has. Some sessions ask one thing after the other.
const READ_WITHIN: Duration = Duration::from_secs(20);

/// The session of a device: what it is told, and what it says.
struct Line {
    sender: mpsc::Sender<SessionCommand>,
    state: watch::Receiver<DeviceSnapshot>,
}

impl Line {
    fn of(shared: &Shared, id: DeviceId) -> Result<Self, ApiError> {
        let (sender, state) = shared.session_line(id)?;
        Ok(Self { sender, state })
    }

    fn connected(s: &DeviceSnapshot) -> bool {
        matches!(s.link, LinkState::Connected { .. })
    }

    /// Asks the device what it has, with the row of the trial, and waits for the answer to this question.
    async fn ask(&mut self, shared: &Shared, tried: &Tried) -> Option<BudsValue> {
        let asked = shared.clock().now();
        self.state.borrow_and_update();
        let told = self.sender.send(SessionCommand::Allow(true));
        tokio::time::timeout(READ_WITHIN, told).await.ok()?.ok()?;
        let answer = async {
            loop {
                self.state.changed().await.ok()?;
                let s = self.state.borrow_and_update();
                if !Self::connected(&s) {
                    return None;
                }
                if let Some((value, _)) = now(tried, &s).filter(|(_, at)| *at >= asked) {
                    return Some(value);
                }
            }
        };
        tokio::time::timeout(READ_WITHIN, answer).await.ok()?
    }

    /// Sends `value` once. Whether the device confirmed it.
    async fn set(&self, value: BudsValue) -> Result<bool, ApiError> {
        let (reply, answer) = oneshot::channel();
        let set = SessionCommand::Set(value.setting(), reply);
        self.sender
            .send(set)
            .await
            .map_err(|_| ApiError::NotConnected)?;
        let outcome = answer.await.map_err(|_| ApiError::NotConnected)??;
        Ok(outcome == WriteOutcome::Confirmed)
    }

    /// Back to the row everybody has.
    async fn close(&self) {
        let _ = self.sender.send(SessionCommand::Allow(false)).await;
    }
}

/// Holds a device for a trial, and lets go of it however the trial ends.
struct Hold<'a> {
    shared: &'a Shared,
    /// No other Device Center touches a trial that runs here.
    _lock: File,
}

impl<'a> Hold<'a> {
    fn on(shared: &'a Shared, id: DeviceId, store: &Store) -> Result<Self, ApiError> {
        let mut table = shared.buds.table();
        if table.busy.is_some() {
            return Err(refused(UNFINISHED));
        }
        let lock = lock(store)?;
        table.busy = Some(id);
        drop(table);
        Ok(Self {
            shared,
            _lock: lock,
        })
    }
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        let mut table = self.shared.buds.table();
        table.busy = None;
        table.answer = None;
    }
}

fn show(shared: &Shared, view: Option<BudsTrialView>) {
    shared.buds.table().view = view;
    (shared.repaint())();
}

/// The trial itself; `done` is answered once the person is asked, or it is over before that.
pub(super) async fn start(shared: Arc<Shared>, id: DeviceId, done: Completer<()>) {
    let mut done = Some(done);
    let result = whole(&shared, id, &mut done).await;
    tell_all(&shared);
    if let Some(done) = done {
        done.complete(result);
    }
}

async fn whole(
    shared: &Shared,
    id: DeviceId,
    done: &mut Option<Completer<()>>,
) -> Result<(), ApiError> {
    let store = shared.buds.store()?;
    let _hold = Hold::on(shared, id, &store)?;
    let mut state = store.load().map_err(|_| refused(UNREADABLE))?;
    if state.running.is_some() {
        return Err(refused(UNFINISHED));
    }
    let mut line = Line::of(shared, id)?;
    let first = line.state.borrow().clone();
    let (tried, firmware) = known(&first).ok_or(refused(NOT_THIS_ONE))?;
    if shared.buds.opened_on(&first).is_some() {
        return Err(refused(NOT_THIS_ONE));
    }
    let before = before(shared, &mut line, tried).await;
    let (old, new) = match before {
        Ok(both) => both,
        Err(why) => {
            line.close().await;
            return Err(refused(why));
        }
    };
    let is = BudsOpened {
        trial: tried.trial,
        model: tried.model.to_owned(),
        firmware: firmware.to_owned(),
    };
    let running = Running {
        device: id,
        is,
        old,
        new,
    };
    state.running = Some(running.clone());
    if store.save(&state).is_err() {
        line.close().await;
        return Err(refused(NOT_KEPT));
    }
    show(shared, Some(running.view(TrialStage::Sending)));
    let began = Instant::now();
    // Whatever the session made of it, the device is asked.
    let sent = line.set(new).await;
    tracing::debug!(?sent, "a trial was sent");
    let mut seen = Seen {
        after: line.ask(shared, tried).await,
        said: None,
    };
    let because = if seen.after == Some(new) {
        let answer = question(shared, &running, &mut line, done).await;
        let after = began.elapsed();
        match answer {
            Some(worked) => {
                seen.said = Some((worked, after));
                if worked && keep(shared, &store, &running, seen) {
                    return Ok(());
                }
                Because::No
            }
            None => Because::Late,
        }
    } else {
        Because::NotTaken
    };
    goes_back(shared, &store, &running, because, seen).await;
    Ok(())
}

/// The old value and the one to send, or why nothing is sent.
async fn before(
    shared: &Shared,
    line: &mut Line,
    tried: &Tried,
) -> Result<(BudsValue, BudsValue), &'static str> {
    let old = line.ask(shared, tried).await.ok_or(NO_OLD_VALUE)?;
    if let Some(why) = not_from(old) {
        return Err(why);
    }
    let new = ways(tried).into_iter().find(|w| *w != old);
    new.map(|new| (old, new)).ok_or(NOT_THIS_ONE)
}

/// Asks the person. `None` when nobody said anything in time, or the device went away.
async fn question(
    shared: &Shared,
    running: &Running,
    line: &mut Line,
    done: &mut Option<Completer<()>>,
) -> Option<bool> {
    let (answer, said) = oneshot::channel();
    let limit = {
        let mut table = shared.buds.table();
        if table.leaving {
            return Some(false);
        }
        table.answer = Some(answer);
        table.limit
    };
    let until = std::time::Instant::now().checked_add(limit)?;
    show(shared, Some(running.view(TrialStage::Asking { until })));
    if let Some(done) = done.take() {
        done.complete(Ok(()));
    }
    let gone = |s: &DeviceSnapshot| !Line::connected(s);
    tokio::select! {
        said = said => said.ok(),
        () = tokio::time::sleep(limit) => None,
        _ = line.state.wait_for(gone) => None,
    }
}

/// The person said yes. `false` when that could not be written down: then the old value goes back, because without the file nobody
/// would know later that it is open.
fn keep(shared: &Shared, store: &Store, running: &Running, seen: Seen) -> bool {
    let saved = store.load().and_then(|mut state| {
        state.running = None;
        let is = &running.is;
        state.opened.retain(|o| o != is);
        state.opened.push(is.clone());
        store.save(&state).map(|()| state.opened)
    });
    let Ok(opened) = saved else {
        return false;
    };
    {
        let mut table = shared.buds.table();
        table.opened = opened;
        // The row of the trial is in use there already.
        if let Ok((sender, _)) = shared.session_line(running.device) {
            table.told.insert(running.device, sender);
        }
    }
    let mut view = running.view(TrialStage::Kept);
    view.report = Some(report::text(running, seen, None));
    show(shared, Some(view));
    true
}

async fn goes_back(
    shared: &Shared,
    store: &Store,
    running: &Running,
    because: Because,
    seen: Seen,
) {
    show(shared, Some(running.view(TrialStage::PuttingBack)));
    let (stage, now) = send_back(shared, store, running, because).await;
    let mut view = running.view(stage);
    view.report = Some(report::text(running, seen, Some((stage, now))));
    show(shared, Some(view));
}

/// Sends the old value once, unless the device has it. It is forgotten only when the device says so.
async fn send_back(
    shared: &Shared,
    store: &Store,
    running: &Running,
    because: Because,
) -> (TrialStage, Option<BudsValue>) {
    let stuck = |by| (TrialStage::Stuck(by), None);
    let Ok(mut line) = Line::of(shared, running.device) else {
        return stuck(StuckBy::Away);
    };
    let tried = running.tried();
    // The device is the one the value was read from: the same model with the same firmware.
    let is = {
        let s = line.state.borrow();
        let firmware = s.firmware.value().filter(|f| !f.trim().is_empty());
        let now = s.model.zip(firmware);
        now.map(|(model, firmware)| running.is.is(model, running.is.trial, firmware))
    };
    let (Some(is), Some(tried)) = (is, tried) else {
        // Its firmware was not read yet.
        return stuck(StuckBy::Away);
    };
    if !is {
        return stuck(StuckBy::OtherDevice);
    }
    let mut has = line.ask(shared, tried).await;
    if has.is_some_and(|h| h != running.old) {
        let sent = line.set(running.old).await;
        tracing::debug!(?sent, "the old value of a trial was sent");
        has = line.ask(shared, tried).await;
    }
    line.close().await;
    let stage = match has {
        Some(h) if h == running.old => {
            forget(store);
            TrialStage::Back(because)
        }
        Some(_) => TrialStage::Stuck(StuckBy::NotTaken),
        None => TrialStage::Stuck(StuckBy::Away),
    };
    (stage, has)
}

fn forget(store: &Store) {
    let forgotten = store.load().and_then(|mut state: State| {
        state.running = None;
        store.save(&state)
    });
    if let Err(failure) = forgotten {
        tracing::warn!(?failure, "a trial that is over is still in its file");
    }
}

/// Puts right what was cut off or did not go back.
pub(super) async fn put_right(shared: &Shared) -> Result<(), ApiError> {
    let store = shared.buds.store()?;
    let kept = store.load().map_err(|_| refused(UNREADABLE))?;
    let running = kept.running.ok_or(refused(NOTHING_RUNS))?;
    let hold = Hold::on(shared, running.device, &store)?;
    show(shared, Some(running.view(TrialStage::PuttingBack)));
    let (stage, _) = send_back(shared, &store, &running, Because::CutOff).await;
    show(shared, Some(running.view(stage)));
    drop(hold);
    tell_all(shared);
    Ok(())
}

/// Tells each session whether a person opened something on its device: with this model and this firmware.
pub(super) fn tell_all(shared: &Shared) {
    for id in shared.listed_ids() {
        let line = shared.session_line(id).ok();
        let open = shared
            .snapshot_of(id)
            .is_some_and(|s| shared.buds.opened_on(&s).is_some());
        let mut table = shared.buds.table();
        // A trial that runs says itself what is used.
        if table.busy == Some(id) {
            continue;
        }
        let Some((sender, _)) = line else {
            table.told.remove(&id);
            continue;
        };
        let told = table.told.get(&id).is_some_and(|t| t.same_channel(&sender));
        if told == open {
            continue;
        }
        // One that is full is told with the next change of the device.
        if sender.try_send(SessionCommand::Allow(open)).is_ok() {
            if open {
                table.told.insert(id, sender);
            } else {
                table.told.remove(&id);
            }
        }
    }
}

/// Does that whenever something changed, until the manager ends.
pub(super) async fn tell_sessions(shared: Arc<Shared>) {
    let mut changes = shared.subscribe_hub();
    let mut ends = shared.shutdown_signal();
    loop {
        tell_all(&shared);
        tokio::select! {
            change = changes.recv() => if change.is_none() { return },
            _ = ends.wait_for(|e| *e) => return,
        }
    }
}
