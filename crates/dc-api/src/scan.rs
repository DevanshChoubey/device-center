//! Scanning for devices to pair: the model hint, the rows a front end lists, and the [`Scan`]
//! handle (rule D1: the handle never blocks, it reads a `watch` value the scan task publishes).
//!
//! The rows are keyed with the manager's id key, as paired devices are, so a front end never
//! holds an address (rule D7). The manager keeps `DeviceId -> BtAddr` for the live scan so
//! [`DeviceManager::pair`](crate::DeviceManager::pair) can find the address.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use dc_core::{Brand, DeviceId};
use dc_protocol::galaxy::buds_on;
use dc_protocol::hint::{NameMatch, sony_family_by_model};
use dc_protocol::jabra::models::JabraModel;
use dc_protocol::model::{Family, Uuid128};
use dc_transport::{AdapterState, BtAddr, Nearby, ScanEvent, ScanSession};
use tokio::sync::watch;
use tokio::task::AbortHandle;
use tracing::debug;

use crate::ApiError;
use crate::device_id::device_id;
use crate::manager::{Shared, cancelled};

/// The major device class of audio/video devices (bits 8 to 12 of the Class of Device).
const MAJOR_CLASS_AUDIO_VIDEO: u32 = 0x04;

/// The service numbers of a device that takes or makes sound itself: Audio Sink, headset and
/// handsfree unit (classic), and Published Audio Capabilities, Audio Stream Control and Hearing
/// Access (LE Audio). The sides a phone or computer has (Audio Source, the gateways) are left out.
const AUDIO_SERVICES: [u16; 6] = [0x110B, 0x1108, 0x111E, 0x1850, 0x184E, 0x1854];

/// Whether the LE Appearance or the services of `n` say it is an audio device.
fn announces_audio(n: &Nearby) -> bool {
    n.appearance.is_some_and(audio_appearance)
        || n.uuids
            .iter()
            .any(|uuid| assigned_number(uuid).is_some_and(|short| AUDIO_SERVICES.contains(&short)))
}

/// Whether a GAP Appearance is an audio device: Audio Sink, Audio Source (generic and microphone),
/// Wearable Audio Device or Hearing aid. The category is in the bits above the lowest six.
fn audio_appearance(appearance: u16) -> bool {
    matches!(appearance >> 6, 0x21 | 0x25 | 0x29) || matches!(appearance, 0x0880 | 0x0881)
}

/// The 16-bit number of a service UUID made from the Bluetooth base UUID, if it is one.
fn assigned_number(uuid: &Uuid128) -> Option<u16> {
    const BASE: [u8; 12] = [
        0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
    ];
    match uuid.0 {
        [0, 0, high, low, rest @ ..] if rest == BASE => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}

/// What the app can do with a device once it is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// The app reads and controls it.
    InApp,
    /// Only the command line does.
    CliOnly,
    /// Its protocol is not ported: it pairs as a normal audio device.
    NotPorted,
}

/// A model guessed from a name alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    /// The model's name in its table.
    pub model: &'static str,
    /// The maker.
    pub brand: Brand,
    /// What the app can do with it.
    pub support: Support,
}

/// What the app can do with a Galaxy model: every layout is decoded, so every model has a session,
/// and the app has its Galaxy pages for it.
pub(crate) fn galaxy_support() -> Support {
    Support::InApp
}

/// What the app can do with a Sony model of this family: v2 is read and written by the command
/// line only, until the app has v2 screens.
pub(crate) fn sony_support(family: Family) -> Support {
    match family {
        Family::SonyV1 => Support::InApp,
        Family::SonyV2 => Support::CliOnly,
    }
}

/// What the app can do with a Jabra model: settings, or nothing beyond plain audio.
pub(crate) fn jabra_support(model: &JabraModel) -> Support {
    if model.readable() {
        Support::CliOnly
    } else {
        Support::NotPorted
    }
}

/// The model a device name points at, with what the app can do with it, or `None`.
///
/// Support follows the model's family, not `SettingsSupport`: Sony v1 and a Galaxy model with a
/// session are `InApp` (every Galaxy model has one), Sony v2 is `CliOnly`.
#[must_use]
pub fn likely_model_by_name(name: &str) -> Option<Hint> {
    match dc_protocol::hint::likely_model_by_name(name)? {
        NameMatch::Galaxy(model) => Some(Hint {
            model: model.name,
            brand: Brand::Samsung,
            support: galaxy_support(),
        }),
        NameMatch::GalaxyBudsOn => Some(Hint {
            model: buds_on::NAME,
            brand: Brand::Samsung,
            support: Support::NotPorted,
        }),
        NameMatch::Nothing(model) => Some(Hint {
            model: model.name,
            brand: Brand::Nothing,
            support: Support::CliOnly,
        }),
        NameMatch::Vivo(model) => Some(Hint {
            model: model.name,
            brand: crate::vivo::brand_of(Some(model)),
            support: crate::vivo::support(model),
        }),
        NameMatch::Earbuds(model) => Some(Hint {
            model: model.name,
            brand: crate::earbuds::brand(model),
            support: Support::CliOnly,
        }),
        NameMatch::Huawei(model) => Some(Hint {
            model: model.name,
            brand: crate::huawei::brand(model),
            support: crate::huawei::support(model),
        }),
        NameMatch::Sony(model) => Some(Hint {
            model: model.name,
            brand: Brand::Sony,
            support: sony_support(sony_family_by_model(model)),
        }),
        NameMatch::Jabra(model) => Some(Hint {
            model: model.name,
            brand: Brand::Jabra,
            support: jabra_support(model),
        }),
    }
}

/// One device seen in the scan.
#[derive(Clone, PartialEq, Eq)]
pub struct NearbyRow {
    /// Its id, keyed as a paired device's is.
    pub id: DeviceId,
    /// The name it advertises, if any.
    pub name: Option<String>,
    /// The model its name points at, if any.
    pub hint: Option<Hint>,
    /// Whether the OS already has a bond with it.
    pub paired: bool,
    /// Whether its class, its name, its LE Appearance or its services say audio; the app decides
    /// what to show.
    pub audio_looking: bool,
    /// Whether it was heard over Bluetooth LE only (it has no Class of Device).
    pub low_energy: bool,
}

impl NearbyRow {
    /// Whether a list only counts this device instead of showing a row: it has no name, and is not
    /// an audio device that answered a classic inquiry.
    #[must_use]
    pub fn counted_only(&self) -> bool {
        self.name.as_deref().is_none_or(|n| n.trim().is_empty())
            && (self.low_energy || !self.audio_looking)
    }

    /// Whether pairing it now can work: sound needs the classic connection, so an audio device
    /// heard over LE only cannot be paired yet.
    #[must_use]
    pub fn pairable(&self) -> bool {
        !(self.low_energy && self.audio_looking)
    }
}

impl fmt::Debug for NearbyRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Rule D7: the keyed short id, a name only as its length, and no model text (a model
        // hint of "Galaxy Buds Pro" would print the name).
        f.debug_struct("NearbyRow")
            .field("id", &self.id.short())
            .field(
                "name",
                &self
                    .name
                    .as_ref()
                    .map(|n| format!("<{} chars>", n.chars().count())),
            )
            .field("hinted", &self.hint.is_some())
            .field("paired", &self.paired)
            .field("audio_looking", &self.audio_looking)
            .field("low_energy", &self.low_energy)
            .finish()
    }
}

/// The state of the Bluetooth adapter, as the scan sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterView {
    /// Nothing is known: the transport has not reported the adapter yet, or the scan ended (it was
    /// replaced, the transport closed it, or the manager shut down) and the last report is stale.
    Unknown,
    /// An adapter is present and switched on.
    Ready,
    /// An adapter is present and switched off.
    PoweredOff,
    /// There is no Bluetooth adapter.
    NoAdapter,
    /// The Bluetooth service did not answer.
    ServiceUnavailable {
        /// What went wrong, as text that holds no address or name.
        error: String,
    },
    /// This build cannot scan on this platform.
    NotOnThisPlatform,
}

/// What a scan shows right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanView {
    /// The adapter's state.
    pub adapter: AdapterView,
    /// Every device seen, in first-seen order. Empty once the scan ended: those rows are stale.
    pub rows: Vec<NearbyRow>,
}

/// A running scan. Dropping it stops discovery and forgets its rows.
pub struct Scan {
    view: watch::Receiver<ScanView>,
    task: AbortHandle,
    shared: Arc<Shared>,
    generation: u64,
}

impl fmt::Debug for Scan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scan").finish_non_exhaustive()
    }
}

impl Scan {
    /// What the scan shows now. Never blocks.
    #[must_use]
    pub fn view(&self) -> ScanView {
        self.view.borrow().clone()
    }

    /// Waits until the view changed since it was last read, then returns it. If the scan task has
    /// ended, the view cannot change again and this never resolves.
    pub async fn changed(&mut self) -> ScanView {
        if self.view.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
        self.view.borrow_and_update().clone()
    }

    pub(crate) fn start(shared: &Arc<Shared>) -> Self {
        let (tx, rx) = watch::channel(ScanView {
            adapter: AdapterView::Unknown,
            rows: Vec::new(),
        });
        let (generation, pause_rx) = shared.scans().begin();
        let task = shared
            .runtime()
            .spawn(run(Arc::clone(shared), generation, tx, pause_rx))
            .abort_handle();
        Self {
            view: rx,
            task,
            shared: Arc::clone(shared),
            generation,
        }
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        // Aborting drops the transport's scan session, which stops discovery.
        self.task.abort();
        self.shared.scans().end(self.generation);
    }
}

/// The live scan, as the manager keeps it so `pair` can find an address and pause discovery.
#[derive(Default)]
pub(crate) struct Registry {
    next: u64,
    current: Option<Active>,
    pairing: bool,
}

struct Active {
    generation: u64,
    rows: BTreeMap<DeviceId, (BtAddr, bool)>,
    pause: watch::Sender<bool>,
}

/// Where a row to pair is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Target {
    pub(crate) addr: BtAddr,
    pub(crate) paired: bool,
    pub(crate) generation: u64,
}

impl Registry {
    /// Starts a scan, replacing the live one. It starts paused while a pairing holds the slot
    /// (discovery stays off for as long as a pairing runs).
    fn begin(&mut self) -> (u64, watch::Receiver<bool>) {
        self.next = self.next.saturating_add(1);
        let (pause, pause_rx) = watch::channel(self.pairing);
        self.current = Some(Active {
            generation: self.next,
            rows: BTreeMap::new(),
            pause,
        });
        (self.next, pause_rx)
    }

    fn end(&mut self, generation: u64) {
        if self
            .current
            .as_ref()
            .is_some_and(|a| a.generation == generation)
        {
            self.current = None;
        }
    }

    fn set_rows(&mut self, generation: u64, rows: BTreeMap<DeviceId, (BtAddr, bool)>) {
        if let Some(active) = self.current.as_mut().filter(|a| a.generation == generation) {
            active.rows = rows;
        }
    }

    /// The row `id` of the live scan: [`ApiError::InvalidValue`] when no scan is live (the
    /// confirmation belongs to a scan that ended), [`ApiError::DeviceUnknown`] when the row left.
    pub(crate) fn target(&self, id: DeviceId) -> Result<Target, ApiError> {
        let active = self.current.as_ref().ok_or(ApiError::InvalidValue {
            what: "confirmation",
        })?;
        let (addr, paired) = active
            .rows
            .get(&id)
            .copied()
            .ok_or(ApiError::DeviceUnknown)?;
        Ok(Target {
            addr,
            paired,
            generation: active.generation,
        })
    }

    /// Takes the single pairing slot; `false` when a pairing already holds it.
    pub(crate) fn claim_pairing(&mut self) -> bool {
        !std::mem::replace(&mut self.pairing, true)
    }

    /// Gives the pairing slot back and resumes discovery of whichever scan is live now (it may
    /// not be the one that was paused when the pairing began).
    pub(crate) fn release_pairing(&mut self) {
        self.pairing = false;
        if let Some(active) = self.current.as_ref() {
            active.pause.send_replace(false);
        }
    }

    /// Pauses (`true`) or resumes discovery of scan `generation`, if it is still the live one.
    pub(crate) fn pause(&self, generation: u64, on: bool) {
        if let Some(active) = self.current.as_ref().filter(|a| a.generation == generation) {
            active.pause.send_replace(on);
        }
    }
}

/// The rows of one scan, in first-seen order.
struct Rows {
    key: [u8; 32],
    list: Vec<(BtAddr, NearbyRow)>,
}

impl Rows {
    fn row_of(&self, n: &Nearby) -> NearbyRow {
        let hint = n.name.as_deref().and_then(likely_model_by_name);
        let audio_class = n
            .class
            .is_some_and(|c| (c >> 8) & 0x1f == MAJOR_CLASS_AUDIO_VIDEO);
        NearbyRow {
            id: device_id(&self.key, n.addr),
            name: n.name.clone(),
            hint,
            paired: n.paired,
            audio_looking: audio_class || hint.is_some() || announces_audio(n),
            low_energy: n.class.is_none(),
        }
    }

    /// Adds the device or updates it where it is (a `Changed` for one never seen is a `Found`).
    fn upsert(&mut self, n: &Nearby) {
        let row = self.row_of(n);
        match self.list.iter_mut().find(|(a, _)| *a == n.addr) {
            Some(slot) => slot.1 = row,
            None => self.list.push((n.addr, row)),
        }
    }

    fn remove(&mut self, addr: BtAddr) {
        self.list.retain(|(a, _)| *a != addr);
    }

    fn view_rows(&self) -> Vec<NearbyRow> {
        self.list.iter().map(|(_, r)| r.clone()).collect()
    }

    fn map(&self) -> BTreeMap<DeviceId, (BtAddr, bool)> {
        self.list
            .iter()
            .map(|(a, r)| (r.id, (*a, r.paired)))
            .collect()
    }
}

fn adapter_view(state: AdapterState) -> AdapterView {
    match state {
        AdapterState::Ready => AdapterView::Ready,
        AdapterState::PoweredOff => AdapterView::PoweredOff,
        AdapterState::NoAdapter => AdapterView::NoAdapter,
        AdapterState::ServiceUnavailable { error } => AdapterView::ServiceUnavailable { error },
        AdapterState::NotOnThisPlatform => AdapterView::NotOnThisPlatform,
    }
}

/// The scan task: starts the transport's scan, publishes what it reports, and pauses or resumes
/// discovery when a pairing asks. When the event channel closes every row is stale, so the list
/// is cleared (and the task ends).
async fn run(
    shared: Arc<Shared>,
    generation: u64,
    tx: watch::Sender<ScanView>,
    mut pause: watch::Receiver<bool>,
) {
    let mut shutdown = shared.shutdown_signal();
    let mut session = shared.transport().scan().await;
    if *pause.borrow_and_update() {
        session.set_discovering(false);
    }
    let mut rows = Rows {
        key: shared.config().id_key,
        list: Vec::new(),
    };
    loop {
        match next(&mut pause, &mut shutdown, &mut session).await {
            Next::Pause(on) => session.set_discovering(!on),
            Next::Event(event) => apply(&shared, generation, &tx, &mut rows, event),
            Next::End(why) => {
                debug!("{why}; the scan's rows are stale");
                end(&shared, generation, &tx, &mut rows);
                return;
            }
        }
    }
}

/// What the scan task waits for next.
enum Next {
    /// Discovery is to be paused (`true`) or resumed.
    Pause(bool),
    /// The transport reported something.
    Event(ScanEvent),
    /// The scan is over, for this reason.
    End(&'static str),
}

async fn next(
    pause: &mut watch::Receiver<bool>,
    shutdown: &mut watch::Receiver<bool>,
    session: &mut ScanSession,
) -> Next {
    tokio::select! {
        biased;
        changed = pause.changed() => {
            if changed.is_err() {
                // The registry dropped this scan: a newer one replaced it.
                Next::End("the scan was replaced")
            } else {
                Next::Pause(*pause.borrow_and_update())
            }
        }
        () = cancelled(shutdown) => Next::End("the manager is shutting down"),
        event = session.events.recv() => match event {
            Some(event) => Next::Event(event),
            None => Next::End("the scan's event channel closed"),
        },
    }
}

/// Applies one scan event to the rows and publishes the result.
fn apply(
    shared: &Shared,
    generation: u64,
    tx: &watch::Sender<ScanView>,
    rows: &mut Rows,
    event: ScanEvent,
) {
    match event {
        ScanEvent::Adapter(state) => {
            let adapter = adapter_view(state);
            publish(shared, generation, tx, rows, Some(&adapter));
        }
        ScanEvent::Found(n) | ScanEvent::Changed(n) => {
            rows.upsert(&n);
            publish(shared, generation, tx, rows, None);
        }
        ScanEvent::Gone(addr) => {
            rows.remove(addr);
            publish(shared, generation, tx, rows, None);
        }
        // Discovery ended by itself; the rows are not stale yet, and the view has no place for it.
        ScanEvent::Stopped => {}
    }
}

/// The scan is over: every row is stale, and so is the last adapter report, which came from a
/// source that is gone. Only "not on this platform" stays: it is a fact about this build, not a
/// reading, and it is what the transport reports just before it closes the channel.
fn end(shared: &Shared, generation: u64, tx: &watch::Sender<ScanView>, rows: &mut Rows) {
    rows.list.clear();
    let withdrawn = match tx.borrow().adapter {
        AdapterView::NotOnThisPlatform => None,
        AdapterView::Unknown
        | AdapterView::Ready
        | AdapterView::PoweredOff
        | AdapterView::NoAdapter
        | AdapterView::ServiceUnavailable { .. } => Some(AdapterView::Unknown),
    };
    publish(shared, generation, tx, rows, withdrawn.as_ref());
}

/// Publishes the rows (and the adapter, if it changed) and repaints once if the view changed.
fn publish(
    shared: &Shared,
    generation: u64,
    tx: &watch::Sender<ScanView>,
    rows: &Rows,
    adapter: Option<&AdapterView>,
) {
    shared.scans().set_rows(generation, rows.map());
    let view_rows = rows.view_rows();
    let changed = tx.send_if_modified(|view| {
        let new_adapter = adapter.cloned().unwrap_or_else(|| view.adapter.clone());
        if view.adapter == new_adapter && view.rows == view_rows {
            return false;
        }
        view.adapter = new_adapter;
        view.rows = view_rows;
        true
    });
    if changed {
        (shared.repaint())();
    }
}

#[cfg(test)]
mod nothing_tests {
    use super::*;

    #[test]
    fn scan_hints_nothing_cli_only() {
        let hint = likely_model_by_name("Nothing Ear (a)").expect("a hint");
        assert_eq!(hint.model, "Nothing Ear (a)");
        assert_eq!(hint.brand, Brand::Nothing);
        assert_eq!(hint.support, Support::CliOnly);
    }
}

#[cfg(test)]
mod row_tests {
    use super::*;

    fn nearby(class: Option<u32>) -> Nearby {
        Nearby {
            addr: BtAddr([2, 0, 0, 0, 0, 1]),
            name: Some("Thing".to_owned()),
            class,
            uuids: Vec::new(),
            modalias: None,
            appearance: None,
            paired: false,
        }
    }

    fn row(n: &Nearby) -> NearbyRow {
        Rows {
            key: [7; 32],
            list: Vec::new(),
        }
        .row_of(n)
    }

    fn assigned(short: u16) -> Uuid128 {
        let mut b = [
            0, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0x80, 0x5f, 0x9b, 0x34, 0xfb,
        ];
        let [high, low] = short.to_be_bytes();
        b[2] = high;
        b[3] = low;
        Uuid128(b)
    }

    // derived-doc: BlueZ src/shared/util.c `appearance_table` (the Appearance is the category in
    // bits 6 to 15 and a sub-category: Audio Sink 0x21, Audio Source 0x22 with Microphone 1,
    // Wearable Audio Device 0x25, Hearing aid 0x29), commit 51e6460b, read 2027-01-01.
    #[test]
    fn an_audio_appearance_looks_like_audio() {
        for appearance in [0x0840, 0x0841, 0x0880, 0x0881, 0x0941, 0x0943, 0x0A41] {
            let n = Nearby {
                appearance: Some(appearance),
                ..nearby(None)
            };
            assert!(row(&n).audio_looking, "{appearance:#06x}");
        }
        // Generic phone, keyboard, mouse, watch, and an alarm (an Audio Source that is no audio
        // device to a person).
        for appearance in [0x0040, 0x03C1, 0x03C2, 0x00C0, 0x0882] {
            let n = Nearby {
                appearance: Some(appearance),
                ..nearby(None)
            };
            assert!(!row(&n).audio_looking, "{appearance:#06x}");
        }
    }

    // derived-doc: BlueZ lib/bluetooth/uuid.h (Audio Sink 110B, headset 1108, handsfree 111E,
    // PACS 1850, ASCS 184E) and src/shared/util.c (Hearing Aid 1854), commit 51e6460b, read
    // 2027-01-01. A phone has Audio Source (110A) and the gateway sides, which do not count.
    #[test]
    fn an_audio_service_looks_like_audio() {
        for short in [0x110B, 0x1108, 0x111E, 0x1850, 0x184E, 0x1854] {
            let n = Nearby {
                uuids: vec![assigned(short)],
                ..nearby(None)
            };
            assert!(row(&n).audio_looking, "{short:#06x}");
        }
        for short in [0x110A, 0x1112, 0x111F, 0x1812, 0x180F] {
            let n = Nearby {
                uuids: vec![assigned(short)],
                ..nearby(None)
            };
            assert!(!row(&n).audio_looking, "{short:#06x}");
        }
    }

    // A device with no Class was heard over Bluetooth LE only. Its sound cannot be paired from
    // that, as audio over classic Bluetooth needs the classic connection.
    #[test]
    fn only_audio_heard_over_low_energy_alone_cannot_be_paired() {
        let le_audio = Nearby {
            appearance: Some(0x0941),
            ..nearby(None)
        };
        assert!(row(&le_audio).low_energy);
        assert!(!row(&le_audio).pairable());
        let le_mouse = Nearby {
            appearance: Some(0x03C2),
            ..nearby(None)
        };
        assert!(row(&le_mouse).pairable());
        let classic = nearby(Some(0x0024_0404));
        assert!(!row(&classic).low_energy);
        assert!(row(&classic).pairable());
    }

    // Nameless devices are counted, not listed, except a classic audio device, which was listed
    // (as "Unnamed device") before and can be paired.
    #[test]
    fn a_nameless_device_is_only_counted_unless_it_is_classic_audio() {
        for (class, counted) in [
            (Some(0x0024_0404), false),
            (Some(0x0000_0104), true),
            (None, true),
        ] {
            let n = Nearby {
                name: None,
                ..nearby(class)
            };
            assert_eq!(row(&n).counted_only(), counted, "{class:?}");
        }
        let blank = Nearby {
            name: Some("  ".to_owned()),
            ..nearby(None)
        };
        assert!(row(&blank).counted_only());
        assert!(!row(&nearby(None)).counted_only());
    }
}
