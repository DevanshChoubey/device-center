//! The Add a device flow's view models: what each page of the flow says, worked out from the
//! flow's state with no egui type, so every line of copy can be tested without a window.
//!
//! Mock: `design/mock/index.html:1099-1200`, commit ad7aa27 (`ADD_STATES`, `TARGETS`, `TIPS`,
//! `pageAdd`, `addDialog`). Where the mock is corrected (gaps G52, G61-G64, G68) the copy is the plan's
//! copy table. Nothing here keeps state: `add_view` asks the flow again each frame.

use std::fmt;

use dc_api::sennheiser::{Body, SENNHEISER_MODELS};
use dc_api::{
    AdapterView, CancelReason, DeviceSnapshot, Hint, NearbyRow, PairDone, PairFailure, PairView,
    Prompt, Recognition, ScanView, Support,
};
use dc_core::{Brand, DeviceId};

use crate::add::{AddFlow, AddIntent, FlowStep, Notice};
use crate::link_requests::LinkRequest;
use crate::view::device::{Scope, brand_model_label, model_label};
use crate::view::headphones::request_link_banner;
use crate::view::home::{Standing, device_standing};
use crate::view::time::Now;

/// The device shown for a page: a scanned row, as the flow's pages name it.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    /// Its id.
    pub id: DeviceId,
    /// The name it advertises; a device with none is "Unnamed device".
    pub name: String,
    /// The model its name points at, if any.
    pub hint: Option<Hint>,
    /// Whether it looks like an audio device.
    pub audio_looking: bool,
    /// Whether it was heard over Bluetooth LE only.
    pub low_energy: bool,
}

impl fmt::Debug for Target {
    /// Rule D7: a name only as its length.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Target")
            .field("id", &self.id.short())
            .field(
                "name",
                &format_args!("<{} chars>", self.name.chars().count()),
            )
            .field("hinted", &self.hint.is_some())
            .field("audio_looking", &self.audio_looking)
            .field("low_energy", &self.low_energy)
            .finish()
    }
}

/// What a nameless device is called.
pub const UNNAMED: &str = "Unnamed device";

/// Where a hero's art comes from (mock `TARGETS.cls`, :1109-1113).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtKind {
    /// `earbuds`.
    Earbuds,
    /// `headphones`.
    Headphones,
    /// `mic`: a device with no hint.
    Mic,
}

/// The hero's tone (mock `TARGETS.tone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneKind {
    /// The Galaxy tone `#ec6aa5`.
    Galaxy,
    /// Sony indigo `#6c7bff`.
    Sony,
    /// `#93a0b8`.
    Neutral,
}

/// The pairing tip a hint selects (mock `TIPS`, :1116-1122).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tip {
    /// The Galaxy Buds Pro's.
    Galaxy,
    /// The WH-1000XM5's.
    Xm5,
    /// Every other device.
    Other,
}

/// Whether the model of the makers' shared list with this name is worn as headphones.
fn headband(model: &str) -> bool {
    dc_api::earbuds::model_by_name(model)
        .is_some_and(|m| m.body == dc_api::earbuds::Body::Headphones)
}

impl Target {
    /// The target of a scanned row.
    #[must_use]
    pub fn of(row: &NearbyRow) -> Self {
        Self {
            id: row.id,
            name: row
                .name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .unwrap_or(UNNAMED)
                .to_owned(),
            hint: row.hint,
            audio_looking: row.audio_looking,
            low_energy: row.low_energy,
        }
    }

    /// `"<brand label> <model>"` of the hint, if there is one.
    #[must_use]
    pub fn hinted_model(&self) -> Option<String> {
        self.hint.map(|h| brand_model_label(h.brand, h.model))
    }

    /// The hero's model line while the device is not paired: `"Likely <brand label> <model>"`
    /// (G52, ruling 17) or "Not recognised".
    #[must_use]
    pub fn likely_line(&self) -> String {
        self.hinted_model()
            .map_or_else(|| "Not recognised".to_owned(), |m| format!("Likely {m}"))
    }

    /// The hero's drawing.
    #[must_use]
    pub fn art(&self) -> ArtKind {
        match self.hint {
            None => ArtKind::Mic,
            Some(h) => match h.brand {
                // Nothing's over-ear models say "Headphone" in their names; the neckband and the
                // earbuds are drawn as earbuds.
                Brand::Nothing if h.model.contains("Headphone") => ArtKind::Headphones,
                Brand::Bose if !h.model.contains("Earbuds") => ArtKind::Headphones,
                // The model table says which Sennheiser models are earbuds (the Momentum Sport's
                // name does not).
                Brand::Sennheiser
                    if !SENNHEISER_MODELS
                        .iter()
                        .any(|m| m.body == Body::Earbuds && h.model.ends_with(m.name)) =>
                {
                    ArtKind::Headphones
                }
                // Apple's headbands are the AirPods Max and the Beats Solo and Studio headphones.
                Brand::Apple
                    if h.model.contains("Max")
                        || (h.model.starts_with("Beats S") && !h.model.contains("Buds")) =>
                {
                    ArtKind::Headphones
                }
                // vivo's and iQOO's headbands are the two models called "Headphones".
                Brand::Vivo | Brand::Iqoo if h.model.ends_with("Headphones") => ArtKind::Headphones,
                Brand::Soundpeats
                | Brand::Truefree
                | Brand::Earfun
                | Brand::OneMore
                | Brand::Technics
                | Brand::Moondrop
                | Brand::Motorola
                | Brand::Baseus
                | Brand::Haylou
                | Brand::Qcy
                | Brand::Tozo
                | Brand::Shokz
                | Brand::Skullcandy
                    if headband(h.model) =>
                {
                    ArtKind::Headphones
                }
                // JBL's Live 770NC is a headband.
                Brand::Jbl if h.model.contains("770NC") => ArtKind::Headphones,
                // The FreeBuds Studio are Huawei's only headband here.
                Brand::Huawei if h.model.contains("Studio") => ArtKind::Headphones,
                Brand::Google
                | Brand::Bose
                | Brand::Samsung
                | Brand::Nothing
                | Brand::Soundcore
                | Brand::OnePlus
                | Brand::Realme
                | Brand::CambridgeAudio
                | Brand::Xiaomi
                | Brand::Sennheiser
                | Brand::Apple
                | Brand::Edifier
                | Brand::Oppo
                | Brand::Dizo
                | Brand::Vivo
                | Brand::Soundpeats
                | Brand::Truefree
                | Brand::Earfun
                | Brand::OneMore
                | Brand::Technics
                | Brand::Moondrop
                | Brand::Motorola
                | Brand::Baseus
                | Brand::Haylou
                | Brand::Qcy
                | Brand::Tozo
                | Brand::Shokz
                | Brand::Skullcandy
                | Brand::Iqoo
                | Brand::Huawei
                | Brand::Honor
                | Brand::Jbl => ArtKind::Earbuds,
                // The hint's model says its shape (Elite 45h, 85h and the Evolve headbands).
                Brand::Jabra => match dc_api::jabra::model_by_name(h.model).map(|m| m.body) {
                    Some(dc_api::jabra::Body::Headband) => ArtKind::Headphones,
                    Some(dc_api::jabra::Body::Earbuds | dc_api::jabra::Body::Neckband) | None => {
                        ArtKind::Earbuds
                    }
                },
                // Sony's in-ear models are the WF series, the rest are headbands.
                Brand::Sony if h.model.starts_with("WF") => ArtKind::Earbuds,
                Brand::Sony => ArtKind::Headphones,
            },
        }
    }

    /// The hero's tone.
    #[must_use]
    pub fn tone(&self) -> ToneKind {
        match self.hint {
            // A model whose protocol is not ported has the neutral tone (mock `buds2`, :1111).
            Some(h) if h.support == Support::NotPorted => ToneKind::Neutral,
            Some(h) => match h.brand {
                Brand::Samsung => ToneKind::Galaxy,
                Brand::Sony => ToneKind::Sony,
                // The mock has no tone for these.
                Brand::Nothing
                | Brand::Soundcore
                | Brand::Bose
                | Brand::Google
                | Brand::OnePlus
                | Brand::Realme
                | Brand::CambridgeAudio
                | Brand::Xiaomi
                | Brand::Sennheiser
                | Brand::Apple
                | Brand::Edifier
                | Brand::Oppo
                | Brand::Dizo
                | Brand::Vivo
                | Brand::Soundpeats
                | Brand::Truefree
                | Brand::Earfun
                | Brand::OneMore
                | Brand::Technics
                | Brand::Moondrop
                | Brand::Motorola
                | Brand::Baseus
                | Brand::Haylou
                | Brand::Qcy
                | Brand::Tozo
                | Brand::Shokz
                | Brand::Skullcandy
                | Brand::Iqoo
                | Brand::Huawei
                | Brand::Honor
                | Brand::Jbl
                | Brand::Jabra => ToneKind::Neutral,
            },
            None => ToneKind::Neutral,
        }
    }

    /// The tip for this device (keyed by the hint's model).
    #[must_use]
    pub fn tip(&self) -> Tip {
        match self.hint.map(|h| h.model) {
            Some("Galaxy Buds Pro") => Tip::Galaxy,
            Some("WH-1000XM5") => Tip::Xm5,
            Some(_) | None => Tip::Other,
        }
    }

    /// Whether it was heard over Bluetooth LE only and is not an audio device: nothing may call it
    /// one.
    #[must_use]
    pub fn not_audio(&self) -> bool {
        self.low_energy && !self.audio_looking
    }

    /// Whether it pairs as a normal audio device with no controls: no hint, or a model whose
    /// protocol is not ported.
    #[must_use]
    pub fn audio_only(&self) -> bool {
        !self.hint.is_some_and(|h| has_controls(h.support))
    }
}

/// Whether the app has controls for a model. dc-api says [`Support::CliOnly`] of one its session
/// changes; every brand has its page here, so that is a model with controls too
/// (`tests/add.rs` opens a page of each brand).
#[must_use]
pub fn has_controls(support: Support) -> bool {
    match support {
        Support::InApp | Support::CliOnly => true,
        Support::NotPorted => false,
    }
}

/// Tag colours (mock `.tag`, `.tag.ok`, `.tag.warn`, `.tag.likely`, :367-374).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    /// `.tag`.
    Plain,
    /// `.tag.ok`.
    Ok,
    /// `.tag.warn`.
    Warn,
    /// `.tag.likely`.
    Likely,
}

/// The button of a scanned row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowButton {
    /// "Pair" (primary).
    Pair,
    /// "Pair as audio".
    PairAsAudio,
    /// "Pair", for a device that is not an audio device.
    PairOnly,
    /// "Open", for a device already paired and listed in the sidebar.
    Open,
    /// No button: the device is bonded with the OS but the manager does not list it (gap G74).
    None,
}

impl RowButton {
    /// The button's text.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Pair | Self::PairOnly => "Pair",
            Self::PairAsAudio => "Pair as audio",
            Self::Open => "Open",
            Self::None => "",
        }
    }
}

/// One row of the scan list (mock `addRow`, :1129-1133).
#[derive(Clone, PartialEq, Eq)]
pub struct RowView {
    /// The device.
    pub target: Target,
    /// The tag's text.
    pub tag: String,
    /// The tag's colour.
    pub tag_kind: TagKind,
    /// The line under the name.
    pub sub: String,
    /// The button.
    pub button: RowButton,
}

/// What the pairing page waits for (mock `stepRow("busy", ...)`, :1162).
#[derive(Clone, PartialEq, Eq)]
pub enum Waiting {
    /// The device and the system are pairing; no question is open.
    Pairing,
    /// The bond exists; the link and the model are being settled.
    Bonded,
    /// "Does this code match?" with this code.
    Compare(String),
    /// Type a code. `sony`: the device is a Sony, whose guide gives 0000 (ruling 7).
    Enter {
        /// Whether the hint says the device is a Sony.
        sony: bool,
    },
    /// Type this code on the device.
    Show(String),
}

impl fmt::Debug for Waiting {
    /// Rule D7: a code is never printed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pairing => f.write_str("Pairing"),
            Self::Bonded => f.write_str("Bonded"),
            Self::Compare(_) => f.write_str("Compare(***)"),
            Self::Enter { sony } => f.debug_struct("Enter").field("sony", sony).finish(),
            Self::Show(_) => f.write_str("Show(***)"),
        }
    }
}

/// Why a pairing failed (mock :1182-1185 and G63).
#[derive(Clone, PartialEq, Eq)]
pub enum FailWhy {
    /// The user said the codes did not match.
    CodesDidNotMatch,
    /// 60 seconds passed.
    TimedOut,
    /// The device or the system refused.
    Rejected,
    /// The device could not be reached.
    NotReached,
    /// Anything else, as the whole sentence (interim copy, G62 and G63).
    Other(String),
}

/// The page of the Add a device flow.
#[derive(Clone, PartialEq, Eq)]
pub enum AddView {
    /// "Bluetooth is off".
    BtOff,
    /// "No Bluetooth adapter found".
    NoAdapter,
    /// "The Bluetooth service of this computer is not running", with the line under it.
    BtUnavailable {
        /// `"Bluetooth error: <what>."`
        error: String,
        /// Discovery is stuck and the service is running: the page says to restart Device Center
        /// (G91).
        stuck: bool,
    },
    /// This build cannot scan or pair (G62).
    NotOnThisPlatform,
    /// The list of nearby devices.
    Scanning {
        /// The rows shown.
        rows: Vec<RowView>,
        /// Whether every device is shown, not only audio ones.
        all: bool,
        /// How many devices are only counted, as they have no name.
        nameless: usize,
        /// `"Pairing cancelled. <name> was not paired."` (the device's name).
        cancelled: Option<String>,
        /// The bold sentence of a refused `pair` call (ruling 20) and the rest.
        refused: Option<(String, String)>,
        /// "Try again" found the device gone from the scan (G90): the banner's bold line and
        /// the rest.
        not_seen: Option<(String, String)>,
        /// The scan ended: nothing is scanning, and "Scan again" starts a new one (G76).
        ended: bool,
    },
    /// Scanning, nothing to list yet.
    ScanEmpty,
    /// The confirmation dialog over the list.
    Confirm {
        /// The device.
        target: Target,
        /// Whether it pairs as a normal audio device.
        audio: bool,
    },
    /// Pairing; a question may be open.
    Pairing {
        /// The device.
        target: Target,
        /// What the page waits for.
        waiting: Waiting,
        /// Whether "Cancel" does something: not after the bond, nor while a cancel settles.
        cancellable: bool,
    },
    /// Paired and recognised.
    Success {
        /// The device.
        target: Target,
        /// The model's name.
        model: &'static str,
        /// The maker.
        brand: Brand,
        /// What the app can do with it.
        support: Support,
        /// Whether the manager lists it.
        listed: bool,
    },
    /// Paired; the link did not come up, so nothing was read (interim copy, G68).
    NotConnected {
        /// The device.
        target: Target,
        /// Whether the manager lists it.
        listed: bool,
    },
    /// Paired, the model not decided yet.
    Checking {
        /// The device.
        target: Target,
        /// Whether the manager lists it.
        listed: bool,
    },
    /// Paired, the device's model matches no supported model.
    NoMatch {
        /// The device.
        target: Target,
        /// Whether the manager lists it.
        listed: bool,
    },
    /// Paired, and the device did not report its model in time.
    NotReported {
        /// The device.
        target: Target,
        /// Whether the manager lists it.
        listed: bool,
    },
    /// Not paired.
    Failed {
        /// The device.
        target: Target,
        /// Why.
        why: FailWhy,
    },
}

/// The facts of the confirmation dialog (mock `addDialog`, :1192-1200, with G52).
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmFacts {
    /// `"Pair <name> with this computer?"`
    pub title: String,
    /// The paragraph.
    pub paragraph: &'static str,
    /// The Model fact.
    pub model: String,
    /// The Controls fact.
    pub controls: &'static str,
    /// The confirm button.
    pub button: &'static str,
}

/// The paragraph (mock :1198).
pub const CONFIRM_PARAGRAPH: &str = "Make sure it is in pairing mode and close to this computer.";
/// The Part fact: pairing acts on the whole device (mock :1200).
pub const PAIR_PART: &str = "Whole device";
/// Controls of a device whose model is not ported or not recognised (mock :1200).
pub const CONTROLS_NONE: &str = "None until it is recognised, normal audio device";
/// Controls of a device that is not an audio device (mock note "Add a device: all devices").
pub const CONTROLS_NOT_AUDIO: &str = "None. Device Center has no controls for it.";
/// Controls of an in-app model (mock :1200).
pub const CONTROLS_IN_APP: &str =
    "Only if it is confirmed as that model once paired. Untested on hardware.";

impl ConfirmFacts {
    /// The dialog's text for `target`.
    #[must_use]
    pub fn of(target: &Target) -> Self {
        let model = target.hinted_model().map_or_else(
            || "Not recognised".to_owned(),
            |m| format!("Likely {m} (from its name)"),
        );
        let controls = if target.not_audio() {
            CONTROLS_NOT_AUDIO
        } else if target.audio_only() {
            CONTROLS_NONE
        } else {
            CONTROLS_IN_APP
        };
        Self {
            title: format!("Pair {} with this computer?", target.name),
            paragraph: CONFIRM_PARAGRAPH,
            model,
            controls,
            button: if target.audio_only() && !target.not_audio() {
                "Pair as Audio"
            } else {
                "Pair"
            },
        }
    }
}

/// Spaces a six-digit code in the middle ("482 915", mock :1203).
#[must_use]
pub fn spaced(code: &str) -> String {
    if code.chars().count() == 6 && code.chars().all(|c| c.is_ascii_digit()) {
        let (a, b) = code.split_at(3);
        format!("{a} {b}")
    } else {
        code.to_owned()
    }
}

/// Adding devices is not available on this system (G62).
pub const NOT_ON_THIS_PLATFORM: &str = "Adding devices is not available on this system yet. Pair it in the system Bluetooth settings; it then appears in the sidebar.";

/// The sentence of a failure that is not one of the mock's four (G62, G63).
fn other_sentence(failure: &PairFailure, name: &str, listed: bool) -> String {
    match failure {
        PairFailure::Busy => "Another pairing is in progress. Nothing was paired.".to_owned(),
        // The OS says it is bonded; only the manager's list says it is in the sidebar (G74).
        PairFailure::AlreadyPaired if listed => {
            format!("{name} is already paired with this computer. It is in the sidebar.")
        }
        PairFailure::AlreadyPaired => {
            format!("{name} is already paired with this computer. It is not in the sidebar yet.")
        }
        PairFailure::NotOnThisPlatform => NOT_ON_THIS_PLATFORM.to_owned(),
        PairFailure::Bluetooth { error } => {
            format!("Bluetooth error: {error}. Nothing was paired.")
        }
        PairFailure::TimedOut
        | PairFailure::Rejected
        | PairFailure::NotReached
        | PairFailure::Cancelled { .. } => String::new(),
    }
}

/// The page of the flow right now.
#[must_use]
pub fn add_view(flow: &AddFlow) -> AddView {
    match flow.step() {
        FlowStep::List => list_view(flow),
        FlowStep::Confirm(row) => {
            let target = Target::of(&row);
            let audio = target.audio_only();
            AddView::Confirm { target, audio }
        }
        FlowStep::Pairing {
            row,
            view,
            cancelling,
            not_reported,
        } => {
            let listed = flow.is_listed(row.id);
            pairing_view(&row, &view, cancelling, not_reported, listed)
        }
    }
}

fn pairing_view(
    row: &NearbyRow,
    view: &PairView,
    cancelling: bool,
    not_reported: bool,
    listed: bool,
) -> AddView {
    let target = Target::of(row);
    let sony = row.hint.is_some_and(|h| h.brand == Brand::Sony);
    let pairing = |waiting, cancellable: bool| AddView::Pairing {
        target: target.clone(),
        waiting,
        cancellable: cancellable && !cancelling,
    };
    match view {
        PairView::Starting | PairView::Pairing => pairing(Waiting::Pairing, true),
        // The bond exists: an explicit cancel changes nothing from here.
        PairView::Bonded => pairing(Waiting::Bonded, false),
        PairView::Prompt(prompt) => {
            let waiting = match prompt {
                Prompt::ConfirmNumber { passkey } => {
                    Waiting::Compare(spaced(&format!("{passkey:06}")))
                }
                Prompt::EnterCode { .. } => Waiting::Enter { sony },
                Prompt::ShowCode { code, .. } => Waiting::Show(spaced(code)),
            };
            pairing(waiting, true)
        }
        PairView::Done(Ok(done)) => done_view(target, done, not_reported),
        PairView::Done(Err(failure)) => failed_view(target, failure, listed),
    }
}

fn done_view(target: Target, done: &PairDone, not_reported: bool) -> AddView {
    if !done.connected {
        return AddView::NotConnected {
            target,
            listed: done.listed,
        };
    }
    match done.recognised {
        Recognition::Model {
            name,
            brand,
            support,
        } => AddView::Success {
            target,
            model: name,
            brand,
            support,
            listed: done.listed,
        },
        Recognition::NoMatch => AddView::NoMatch {
            target,
            listed: done.listed,
        },
        Recognition::Checking if not_reported => AddView::NotReported {
            target,
            listed: done.listed,
        },
        Recognition::Checking => AddView::Checking {
            target,
            listed: done.listed,
        },
    }
}

fn failed_view(target: Target, failure: &PairFailure, listed: bool) -> AddView {
    let why = match failure {
        PairFailure::TimedOut => FailWhy::TimedOut,
        PairFailure::Rejected => FailWhy::Rejected,
        PairFailure::NotReached => FailWhy::NotReached,
        PairFailure::Cancelled {
            reason: CancelReason::CodesDidNotMatch,
        } => FailWhy::CodesDidNotMatch,
        // A cancel by the user goes back to the list before this is drawn; a page that still
        // sees one says so plainly.
        PairFailure::Cancelled {
            reason: CancelReason::ByUser,
        } => FailWhy::Other("Pairing was cancelled. Nothing was paired.".to_owned()),
        PairFailure::Busy
        | PairFailure::AlreadyPaired
        | PairFailure::NotOnThisPlatform
        | PairFailure::Bluetooth { .. } => {
            FailWhy::Other(other_sentence(failure, &target.name, listed))
        }
    };
    AddView::Failed { target, why }
}

/// The list page the confirmation dialog is drawn over (mock: the scan state, :1186).
#[must_use]
pub fn list_behind(flow: &AddFlow) -> AddView {
    list_view(flow)
}

fn list_view(flow: &AddFlow) -> AddView {
    let Some(scan) = flow.scan_view() else {
        return AddView::ScanEmpty;
    };
    match &scan.adapter {
        AdapterView::PoweredOff => return AddView::BtOff,
        AdapterView::NoAdapter => return AddView::NoAdapter,
        AdapterView::ServiceUnavailable { error } => {
            return AddView::BtUnavailable {
                error: format!("Bluetooth error: {error}."),
                stuck: error.as_str() == STUCK_DISCOVERY,
            };
        }
        AdapterView::NotOnThisPlatform => return AddView::NotOnThisPlatform,
        // `Unknown` has no state in the mock: the plain scan, with no adapter notice.
        AdapterView::Ready | AdapterView::Unknown => {}
    }
    let rows = rows_of(&scan, flow.all(), flow);
    let ended = flow.scan_ended();
    let (cancelled, refused, not_seen) = match flow.notice() {
        Some(Notice::Cancelled(name)) => (Some(name.clone()), None, None),
        Some(Notice::Refused(bold, rest)) => {
            (None, Some(((*bold).to_owned(), (*rest).to_owned())), None)
        }
        Some(Notice::NotSeen(name)) => {
            let rest = if ended {
                NOT_SEEN_NO_SCAN
            } else {
                NOT_SEEN_SCANNING
            };
            (
                None,
                None,
                Some((
                    format!("{name} is not seen nearby any more."),
                    rest.to_owned(),
                )),
            )
        }
        None => (None, None, None),
    };
    // "No devices found yet" is true only when the scan listed nothing. Devices the audio filter
    // hides are still found: the list stays, with its "Show all nearby" line (gap G72).
    if scan.rows.is_empty()
        && cancelled.is_none()
        && refused.is_none()
        && not_seen.is_none()
        && !ended
    {
        return AddView::ScanEmpty;
    }
    AddView::Scanning {
        rows,
        all: flow.all(),
        nameless: nameless(&scan, flow.all(), flow),
        cancelled,
        refused,
        not_seen,
        ended,
    }
}

/// The rows of the scan that Nearby is about: what the audio filter shows, less the paired devices
/// that have their own group.
fn nearby<'a>(
    scan: &'a ScanView,
    all: bool,
    flow: &'a AddFlow,
) -> impl Iterator<Item = &'a NearbyRow> {
    scan.rows
        .iter()
        .filter(move |r| (r.audio_looking || all) && !(r.paired && flow.is_listed(r.id)))
}

fn rows_of(scan: &ScanView, all: bool, flow: &AddFlow) -> Vec<RowView> {
    nearby(scan, all, flow)
        .filter(|r| !r.counted_only())
        .map(|r| row_view(r, flow.is_listed(r.id)))
        .collect()
}

/// How many devices Nearby only counts, as they have no name.
fn nameless(scan: &ScanView, all: bool, flow: &AddFlow) -> usize {
    nearby(scan, all, flow).filter(|r| r.counted_only()).count()
}

/// The line that stands for `count` nameless devices.
#[must_use]
pub fn nameless_line(count: usize) -> String {
    format!("{count} more without a name")
}

/// The line under an audio device that cannot be paired yet.
pub const LOW_ENERGY_AUDIO: &str = "Heard over Bluetooth Low Energy only, so its sound cannot be paired yet. Keep it in pairing mode: Pair appears when it also answers classic Bluetooth.";
/// The tag of such a device.
pub const LOW_ENERGY_TAG: &str = "Low Energy only";
/// The line under a device heard over Bluetooth LE that is not for audio.
pub const LOW_ENERGY_OTHER: &str =
    "Seen over Bluetooth Low Energy. Does not look like an audio device. Pairs without controls.";

fn row_view(row: &NearbyRow, listed: bool) -> RowView {
    let target = Target::of(row);
    let (tag, tag_kind, sub, button) = if row.paired {
        // The bond flag is the OS's. Only the manager's own list puts a device in the sidebar,
        // so only that list may say so, and only a listed device can be opened (gap G74).
        let (sub, button) = if listed {
            (
                "Already paired with this computer. It is in the sidebar.",
                RowButton::Open,
            )
        } else {
            (
                "Already paired with this computer. It is not in the sidebar yet.",
                RowButton::None,
            )
        };
        ("Paired".to_owned(), TagKind::Ok, sub.to_owned(), button)
    } else if !row.pairable() {
        (
            LOW_ENERGY_TAG.to_owned(),
            TagKind::Plain,
            LOW_ENERGY_AUDIO.to_owned(),
            RowButton::None,
        )
    } else if row.low_energy {
        (
            "Not an audio device".to_owned(),
            TagKind::Plain,
            LOW_ENERGY_OTHER.to_owned(),
            RowButton::PairOnly,
        )
    } else {
        match row.hint {
            Some(h) => match h.support {
                Support::InApp | Support::CliOnly => (
                    format!("Likely {}", h.model),
                    TagKind::Likely,
                    format!(
                        "From its name only. Confirmed as a {}, or not, once it is paired.",
                        brand_model_label(h.brand, h.model)
                    ),
                    RowButton::Pair,
                ),
                Support::NotPorted => (
                    format!("Likely {}", h.model),
                    TagKind::Warn,
                    "From its name only. Controls for this model are not supported yet. Pairs as a normal audio device."
                        .to_owned(),
                    RowButton::PairAsAudio,
                ),
            },
            None if row.audio_looking => (
                "Not recognised".to_owned(),
                TagKind::Plain,
                "Its name matches no model Device Center knows. Pairs as a normal audio device."
                    .to_owned(),
                RowButton::PairAsAudio,
            ),
            None => (
                "Not an audio device".to_owned(),
                TagKind::Plain,
                "Seen in this scan. Does not look like an audio device. Pairs without controls."
                    .to_owned(),
                RowButton::PairAsAudio,
            ),
        }
    };
    RowView {
        target,
        tag,
        tag_kind,
        sub,
        button,
    }
}

/// The title of the group of paired devices.
pub const PAIRED_TITLE: &str = "Already paired with this computer";
/// The line of a paired device Device Center knows no model of.
pub const PAIRED_NO_CONTROLS: &str = "Device Center has no controls for it.";
/// The line of a paired device whose model the system has not told yet.
pub const PAIRED_NOT_KNOWN: &str =
    "Model not known yet. Device Center asks it once it is connected.";

/// The button of a paired device's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairedButton {
    /// "Open": it is in the sidebar.
    Open,
    /// "Connect": it has no page, and it is not connected.
    Connect,
    /// No button.
    None,
}

/// One row of "Already paired with this computer".
#[derive(Clone, PartialEq, Eq)]
pub struct PairedRow {
    /// The device.
    pub id: DeviceId,
    /// Its name.
    pub name: String,
    /// Where it stands on the link.
    pub tag: &'static str,
    /// The tag's colour.
    pub tag_kind: TagKind,
    /// The line under the name.
    pub sub: String,
    /// The button.
    pub button: PairedButton,
}

/// Every device the system has paired, by name, each with its state. `request` gives the connect
/// request of a device that has no page of its own.
#[must_use]
pub fn paired_rows(
    devices: &[DeviceSnapshot],
    now: &Now,
    request: impl Fn(DeviceId) -> Option<LinkRequest>,
) -> Vec<PairedRow> {
    let mut rows: Vec<PairedRow> = devices
        .iter()
        .map(|d| paired_row(d, now, request(d.id)))
        .collect();
    rows.sort_by_cached_key(|r| (r.name.to_lowercase(), r.id));
    rows
}

fn paired_row(device: &DeviceSnapshot, now: &Now, request: Option<LinkRequest>) -> PairedRow {
    let standing = device_standing(device);
    let connecting = matches!(standing, Standing::Connecting | Standing::Reconnecting)
        || (request == Some(LinkRequest::Connecting) && !standing.is_up());
    let (tag, tag_kind) = if connecting && standing != Standing::Reconnecting {
        ("Connecting\u{2026}", TagKind::Plain)
    } else {
        match standing {
            Standing::Up => ("Connected", TagKind::Ok),
            Standing::NotResponding => ("Not responding", TagKind::Warn),
            Standing::Lost => ("Link lost", TagKind::Warn),
            Standing::Reconnecting => ("Reconnecting\u{2026}", TagKind::Plain),
            Standing::Connecting => ("Connecting\u{2026}", TagKind::Plain),
            Standing::NotConnected => ("Not connected", TagKind::Plain),
        }
    };
    let (sub, button) = if device.listed() {
        let about = model_label(device);
        (
            format!("{about}. It is in the sidebar."),
            PairedButton::Open,
        )
    } else {
        let button = if standing.is_up() || connecting {
            PairedButton::None
        } else {
            PairedButton::Connect
        };
        let about = if device.identified {
            PAIRED_NO_CONTROLS
        } else {
            PAIRED_NOT_KNOWN
        };
        // What became of a Connect pressed here, in the words of a device's page.
        let failed = request
            .filter(|r| *r != LinkRequest::Connecting)
            .and_then(|r| request_link_banner(device, now, Scope::Device, r));
        let sub = failed.map_or_else(|| about.to_owned(), |b| format!("{} {}", b.bold, b.rest));
        (sub, button)
    };
    let name = device.name.as_deref().map(str::trim);
    PairedRow {
        id: device.id,
        name: name.filter(|n| !n.is_empty()).unwrap_or(UNNAMED).to_owned(),
        tag,
        tag_kind,
        sub,
        button,
    }
}

/// The tip under a failure (mock `TIPS`, :1116-1122): its row's title, its text and its source.
#[must_use]
pub fn tip_text(tip: Tip) -> (&'static str, &'static str, Option<&'static str>) {
    match tip {
        Tip::Galaxy => (
            "Galaxy Buds Pro",
            "Put both earbuds in your ears. Touch and hold both touchpads for a few seconds until they enter pairing mode.",
            Some(
                "Samsung support, \"How to connect your Samsung Galaxy earbuds\": samsung.com/us/support/answer/ANS10001319 (read 30 Nov 2026).",
            ),
        ),
        Tip::Xm5 => (
            "Sony WH-1000XM5",
            "If the headset has no pairing information, turning it on starts pairing mode. Otherwise press and hold the power button for about 5 seconds, until the blue indicator flashes twice in a row, repeatedly, and a voice says \u{201c}Pairing\u{201d}. Pairing mode ends after 5 minutes.",
            Some(
                "Sony help guide, \"Pairing and connecting with a Bluetooth device\": helpguide.sony.net/mdr/wh1000xm5/v1/en/contents/TP1000534541.html (read 30 Nov 2026).",
            ),
        ),
        Tip::Other => (
            "This device",
            "Check the device's manual for how to start pairing mode, switch it on close to this computer, then try again.",
            None,
        ),
    }
}

/// The failure banner's bold part and the rest (mock :1182-1185).
#[must_use]
pub fn failure_banner(why: &FailWhy, name: &str) -> (String, String) {
    match why {
        FailWhy::CodesDidNotMatch => (
            "You said the codes did not match.".to_owned(),
            format!("Pairing with {name} was stopped on this computer. Nothing was paired."),
        ),
        FailWhy::TimedOut => (
            "Pairing timed out.".to_owned(),
            format!("{name} did not finish pairing within 60 seconds. Nothing was paired."),
        ),
        FailWhy::Rejected => (
            "Pairing was rejected.".to_owned(),
            format!(
                "{name} refused the pairing, or did not accept the code it was given. Nothing was paired."
            ),
        ),
        FailWhy::NotReached => (
            format!("Could not reach {name}."),
            "It may be switched off, out of range or not in pairing mode. Device Center cannot tell which. Nothing was paired."
                .to_owned(),
        ),
        FailWhy::Other(sentence) => (sentence.clone(), String::new()),
    }
}

/// Which mark a step has (mock `stepRow`, :1135).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// A green check.
    Done,
    /// The spinner.
    Busy,
    /// A red cross.
    Bad,
    /// A dot, the row at 55%.
    Todo,
}

/// One step of the progress group.
#[derive(Clone, PartialEq, Eq)]
pub struct StepView {
    /// Its mark.
    pub kind: StepKind,
    /// Its title.
    pub title: String,
    /// The line under it.
    pub sub: Option<String>,
}

/// The dot of the hero's capsule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapsuleKind {
    /// `.fresh.live`.
    Live,
    /// `.fresh`.
    Plain,
    /// `.fresh.stale`.
    Stale,
}

/// The hero of a flow page (mock `flowHero`, :1141).
#[derive(Clone, PartialEq, Eq)]
pub struct HeroView {
    /// The device's name.
    pub name: String,
    /// The line under it.
    pub model: String,
    /// The capsule's text.
    pub capsule: String,
    /// The capsule's dot.
    pub capsule_kind: CapsuleKind,
    /// The tone; `None` draws the hero off (`.hero.off`).
    pub tone: Option<ToneKind>,
    /// The drawing.
    pub art: ArtKind,
    /// The model is being checked: the line under the name is a block, not text (design/mock/
    /// index.html:1253, commit c447411). Ends when the model watch times out and the page says
    /// the model was not reported.
    pub model_pending: bool,
}

/// The tone of a note under the hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTone {
    /// `.banner.info`.
    Info,
    /// `.banner.err`.
    Err,
}

/// A banner under the hero: bold text, then the rest.
#[derive(Clone, PartialEq, Eq)]
pub struct NoteView {
    /// Its tone.
    pub tone: NoteTone,
    /// The bold part.
    pub bold: String,
    /// The rest.
    pub rest: String,
}

/// One button of `.flow-actions`.
#[derive(Clone, PartialEq, Eq)]
pub struct FlowButton {
    /// Its text.
    pub text: String,
    /// Whether it is the primary one.
    pub primary: bool,
    /// Whether it can be clicked.
    pub enabled: bool,
    /// What a click asks of the flow.
    pub intent: AddIntent,
}

/// A page that is not the list: the hero, a note, the steps, the buttons (mock `pageAdd`,
/// :1161-1185).
#[derive(Clone, PartialEq, Eq)]
pub struct FlowPage {
    /// The hero.
    pub hero: HeroView,
    /// The banner under the hero.
    pub note: Option<NoteView>,
    /// The progress group; empty on a failure page.
    pub steps: Vec<StepView>,
    /// The tip under a failure.
    pub tip: Option<Tip>,
    /// The buttons.
    pub buttons: Vec<FlowButton>,
    /// The centred footnote under the buttons.
    pub footnote: Option<&'static str>,
}

/// The footnote of the pairing page (mock :1166).
pub const CANCEL_FOOTNOTE: &str = "Cancelling stops the attempt and removes anything half-paired.";
/// The sub line of a device that is in the sidebar.
const IN_SIDEBAR: &str = "It is now in the sidebar";
/// The sub line of a device the manager does not list yet (G64).
const NOT_LISTED: &str = "Not in the sidebar yet. It appears when Bluetooth reports it.";
/// What dc-transport reports when BlueZ discovery stays busy after one recovery
/// (`crates/dc-transport/src/bluez_scan.rs`, `STUCK`). dc-api carries only the text, so the page
/// matches it exactly; any other text keeps the generic "service is not running" page (G91).
const STUCK_DISCOVERY: &str = "Bluetooth discovery is stuck; restart Device Center";
/// The rest of the "not seen nearby" line while a scan runs (G90).
const NOT_SEEN_SCANNING: &str = "Put it in pairing mode. It appears here when it is seen.";
/// The rest of the "not seen nearby" line when no scan runs (G90).
const NOT_SEEN_NO_SCAN: &str = "Put it in pairing mode and scan again.";
/// The sub line of a device that is paired but not connected (G68).
const NOT_CONNECTED: &str = "Not connected yet. Connect it from your system's Bluetooth settings.";
/// The last step while the app reads the device (mock :1167).
const CONNECTING: &str = "Connecting to read battery and settings";

fn step(kind: StepKind, title: &str, sub: Option<&str>) -> StepView {
    StepView {
        kind,
        title: title.to_owned(),
        sub: sub.map(str::to_owned),
    }
}

fn button(text: impl Into<String>, primary: bool, enabled: bool, intent: AddIntent) -> FlowButton {
    FlowButton {
        text: text.into(),
        primary,
        enabled,
        intent,
    }
}

fn hero_of(
    target: &Target,
    model: String,
    capsule: &str,
    capsule_kind: CapsuleKind,
    tone: bool,
) -> HeroView {
    HeroView {
        name: target.name.clone(),
        model,
        capsule: capsule.to_owned(),
        capsule_kind,
        tone: tone.then(|| target.tone()),
        art: target.art(),
        model_pending: false,
    }
}

/// The sub line of the "Recognised as" step (mock :1167, G51, G52).
fn recognised_sub(support: Support) -> &'static str {
    if has_controls(support) {
        "Matched by the model information it reported. Controls are untested on hardware."
    } else {
        "Controls for this model are not supported yet."
    }
}

fn paired_step(listed: bool, not_connected: bool) -> StepView {
    let sub = match (listed, not_connected) {
        (false, _) => NOT_LISTED,
        (true, true) => NOT_CONNECTED,
        (true, false) => IN_SIDEBAR,
    };
    step(StepKind::Done, "Paired with this computer", Some(sub))
}

/// The buttons of a finished pairing: "Add another device", and `"Open <name>"` when the device is
/// listed.
fn finished_buttons(target: &Target, listed: bool) -> Vec<FlowButton> {
    let mut buttons = vec![button(
        "Add another device",
        false,
        true,
        AddIntent::AddAnother,
    )];
    if listed {
        buttons.push(button(
            format!("Open {}", target.name),
            true,
            true,
            AddIntent::Open(target.id),
        ));
    }
    buttons
}

fn audio_only_page(
    target: &Target,
    listed: bool,
    model: &str,
    capsule: &str,
    note: Option<NoteView>,
    last: StepView,
) -> FlowPage {
    FlowPage {
        hero: hero_of(target, model.to_owned(), capsule, CapsuleKind::Plain, true),
        note,
        steps: vec![paired_step(listed, false), last],
        tip: None,
        buttons: vec![button(
            "Add another device",
            false,
            true,
            AddIntent::AddAnother,
        )],
        footnote: None,
    }
}

/// The banner's text after pairing: `audio`, unless the device is not an audio device.
fn no_controls(target: &Target, audio: &str) -> String {
    if target.not_audio() {
        "Device Center shows no controls for it.".to_owned()
    } else {
        audio.to_owned()
    }
}

/// The capsule of a paired device with no controls.
fn paired_capsule(target: &Target) -> &'static str {
    if target.not_audio() {
        "Paired"
    } else {
        "Paired \u{b7} audio only"
    }
}

/// The pairing page: found, the pairing step for `waiting`, then connecting.
fn pairing_page(target: &Target, waiting: &Waiting, cancellable: bool) -> FlowPage {
    let (second, third) = match waiting {
        Waiting::Pairing => (
            step(
                StepKind::Busy,
                "Pairing with this computer\u{2026}",
                Some("Stops by itself after 60 seconds"),
            ),
            step(StepKind::Todo, CONNECTING, None),
        ),
        Waiting::Bonded => (
            step(StepKind::Done, "Paired with this computer", None),
            step(
                StepKind::Busy,
                "Connecting to read battery and settings\u{2026}",
                None,
            ),
        ),
        Waiting::Compare(_) | Waiting::Enter { .. } | Waiting::Show(_) => {
            let sub = match waiting {
                Waiting::Compare(_) => "Confirm the code",
                Waiting::Enter { .. } => "Type the code",
                Waiting::Show(_) | Waiting::Pairing | Waiting::Bonded => {
                    "Type the code on the device"
                }
            };
            (
                step(StepKind::Busy, "Waiting for you\u{2026}", Some(sub)),
                step(StepKind::Todo, CONNECTING, None),
            )
        }
    };
    FlowPage {
        hero: hero_of(
            target,
            target.likely_line(),
            "Pairing\u{2026}",
            CapsuleKind::Plain,
            true,
        ),
        note: None,
        steps: vec![
            step(StepKind::Done, &format!("Found {}", target.name), None),
            second,
            third,
        ],
        tip: None,
        buttons: vec![button(
            "Cancel",
            false,
            cancellable,
            AddIntent::CancelPairing,
        )],
        footnote: (*waiting != Waiting::Bonded).then_some(CANCEL_FOOTNOTE),
    }
}

/// The success page: paired, recognised, and (for an in-app model) reading its settings.
fn success_page(
    target: &Target,
    model: &str,
    brand: Brand,
    support: Support,
    listed: bool,
) -> FlowPage {
    let label = brand_model_label(brand, model);
    let mut steps = vec![
        paired_step(listed, false),
        step(
            StepKind::Done,
            &format!("Recognised as {label}"),
            Some(recognised_sub(support)),
        ),
    ];
    // Only a model the app has screens for, and that the manager lists, is read in the app; a
    // device that is not listed is not being read, so no step claims it (G64).
    if has_controls(support) && listed {
        steps.push(step(
            StepKind::Busy,
            "Connecting to read battery and settings\u{2026}",
            None,
        ));
    }
    FlowPage {
        hero: hero_of(target, label, "Paired", CapsuleKind::Live, true),
        note: None,
        steps,
        tip: None,
        // G51: a model the app has no screens for yet has nothing to open.
        buttons: finished_buttons(target, listed && has_controls(support)),
        footnote: None,
    }
}

/// The page while the model is not known yet.
fn checking_page(target: &Target, listed: bool) -> FlowPage {
    FlowPage {
        hero: HeroView {
            model_pending: true,
            ..hero_of(
                target,
                "Checking the model\u{2026}".to_owned(),
                "Paired \u{b7} checking the model",
                CapsuleKind::Plain,
                true,
            )
        },
        note: None,
        steps: vec![
            paired_step(listed, false),
            step(
                StepKind::Busy,
                "Checking the model\u{2026}",
                Some(
                    "Waiting for the model information the device reports. Device Center shows no controls until it knows.",
                ),
            ),
        ],
        tip: None,
        buttons: vec![button(
            "Add another device",
            false,
            true,
            AddIntent::AddAnother,
        )],
        footnote: None,
    }
}

/// The page of a pairing that failed, with its banner and tip.
fn failed_page(target: &Target, why: &FailWhy) -> FlowPage {
    let (bold, rest) = failure_banner(why, &target.name);
    FlowPage {
        hero: hero_of(
            target,
            target.likely_line(),
            "Not paired",
            CapsuleKind::Stale,
            false,
        ),
        note: Some(NoteView {
            tone: NoteTone::Err,
            bold,
            rest,
        }),
        steps: Vec::new(),
        tip: Some(target.tip()),
        buttons: vec![
            button("Back to nearby devices", false, true, AddIntent::BackToList),
            button("Try again", true, true, AddIntent::TryAgain),
        ],
        footnote: None,
    }
}

/// The page of every view that is not the list, the empty states or the dialog: `None` for those.
#[must_use]
pub fn flow_page(view: &AddView) -> Option<FlowPage> {
    match view {
        AddView::Pairing {
            target,
            waiting,
            cancellable,
        } => Some(pairing_page(target, waiting, *cancellable)),
        AddView::Success {
            target,
            model,
            brand,
            support,
            listed,
        } => Some(success_page(target, model, *brand, *support, *listed)),
        AddView::NotConnected { target, listed } => Some(FlowPage {
            hero: hero_of(
                target,
                "Not connected yet".to_owned(),
                "Paired \u{b7} not connected",
                CapsuleKind::Plain,
                true,
            ),
            note: None,
            steps: vec![paired_step(*listed, true)],
            tip: None,
            buttons: finished_buttons(target, *listed),
            footnote: None,
        }),
        AddView::Checking { target, listed } => Some(checking_page(target, *listed)),
        AddView::NoMatch { target, listed } => Some(audio_only_page(
            target,
            *listed,
            "No supported model",
            paired_capsule(target),
            Some(NoteView {
                tone: NoteTone::Info,
                bold: format!(
                    "Paired. {} matches no model Device Center supports.",
                    target.name
                ),
                rest: no_controls(
                    target,
                    "It works as a normal audio device. Device Center shows no controls for it.",
                ),
            }),
            step(
                StepKind::Bad,
                "No supported model",
                Some("The model information it reported matches no supported model"),
            ),
        )),
        AddView::NotReported { target, listed } => Some(audio_only_page(
            target,
            *listed,
            "Model not reported",
            paired_capsule(target),
            Some(NoteView {
                tone: NoteTone::Info,
                bold: format!("Paired. {} did not report its model.", target.name),
                rest: no_controls(
                    target,
                    "Device Center cannot tell whether it is supported, so it shows no controls. It works as a normal audio device.",
                ),
            }),
            step(
                StepKind::Bad,
                "Model information not reported",
                Some("The device did not send it"),
            ),
        )),
        AddView::Failed { target, why } => Some(failed_page(target, why)),
        AddView::BtOff
        | AddView::NoAdapter
        | AddView::BtUnavailable { .. }
        | AddView::NotOnThisPlatform
        | AddView::Scanning { .. }
        | AddView::ScanEmpty
        | AddView::Confirm { .. } => None,
    }
}

// Device names and Bluetooth errors never reach a log in full (rule D7): these views print only
// their shape.
impl std::fmt::Debug for RowView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RowView").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for ConfirmFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmFacts").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for StepView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StepView").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for HeroView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeroView").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for NoteView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoteView").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for FlowButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlowButton").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for FlowPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlowPage").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for FailWhy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CodesDidNotMatch => "CodesDidNotMatch",
            Self::TimedOut => "TimedOut",
            Self::Rejected => "Rejected",
            Self::NotReached => "NotReached",
            Self::Other(_) => "Other(***)",
        })
    }
}
impl std::fmt::Debug for AddView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BtOff => "BtOff",
            Self::NoAdapter => "NoAdapter",
            Self::BtUnavailable { .. } => "BtUnavailable",
            Self::NotOnThisPlatform => "NotOnThisPlatform",
            Self::Scanning { .. } => "Scanning",
            Self::ScanEmpty => "ScanEmpty",
            Self::Confirm { .. } => "Confirm",
            Self::Pairing { .. } => "Pairing",
            Self::Success { .. } => "Success",
            Self::NotConnected { .. } => "NotConnected",
            Self::Checking { .. } => "Checking",
            Self::NoMatch { .. } => "NoMatch",
            Self::NotReported { .. } => "NotReported",
            Self::Failed { .. } => "Failed",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nothing_target(model: &'static str) -> Target {
        Target {
            id: dc_core::DeviceId::from_bytes([8; 16]),
            name: "Pocket Buds".to_owned(),
            hint: Some(Hint {
                model,
                brand: Brand::Nothing,
                support: Support::CliOnly,
            }),
            audio_looking: true,
            low_energy: false,
        }
    }

    // derived-doc: docs/sennheiser-id-audit.md, "Models": the Momentum Sport has a left and a right
    // earbud and a case, and its name does not say so.
    #[test]
    fn sennheiser_art_follows_the_model_table() {
        for (model, art) in [
            ("Momentum Sport", ArtKind::Earbuds),
            ("Momentum True Wireless 4", ArtKind::Earbuds),
            ("Momentum 4 Wireless", ArtKind::Headphones),
            ("HDB 630", ArtKind::Headphones),
        ] {
            let mut t = nothing_target(model);
            t.hint = Some(Hint {
                model,
                brand: Brand::Sennheiser,
                support: Support::CliOnly,
            });
            assert_eq!(t.art(), art, "{model}");
        }
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-nothing.md Task 1 (the over-ear models
    // say "Headphone" in their upstream names; the mock has no Nothing art or tone), 2026-11-30.
    #[test]
    fn nothing_headphone_art_is_headphones() {
        assert_eq!(
            nothing_target("Nothing Headphone (1)").art(),
            ArtKind::Headphones
        );
        assert_eq!(nothing_target("CMF Buds Pro 2").art(), ArtKind::Earbuds);
        assert_eq!(nothing_target("Neckband Pro").art(), ArtKind::Earbuds);
        assert_eq!(nothing_target("CMF Buds Pro 2").tone(), ToneKind::Neutral);
    }

    #[test]
    fn nothing_hint_label_is_not_doubled() {
        assert_eq!(
            nothing_target("Nothing Ear (a)").hinted_model().as_deref(),
            Some("Nothing Ear (a)")
        );
        assert_eq!(
            nothing_target("CMF Buds 2").likely_line(),
            "Likely Nothing CMF Buds 2"
        );
    }

    // derived-doc: docs/superpowers/plans/2026-11-30-brand-soundcore.md Task 1: the mock has no
    // Soundcore art or tone, so a Soundcore hint draws neutral earbuds.
    #[test]
    fn soundcore_hint_is_neutral_earbuds() {
        let target = Target {
            id: dc_core::DeviceId::from_bytes([7; 16]),
            name: "Trail Buds".to_owned(),
            hint: Some(Hint {
                model: "Liberty 4 NC",
                brand: Brand::Soundcore,
                support: Support::CliOnly,
            }),
            audio_looking: true,
            low_energy: false,
        };
        assert_eq!(target.art(), ArtKind::Earbuds);
        assert_eq!(target.tone(), ToneKind::Neutral);
    }

    // Every model that can be changed has its page, also one whose name two models share (the realme
    // Buds Wireless 3): the page is found by the product id once it is connected.
    #[test]
    fn a_model_dc_api_changes_has_controls_in_the_app() {
        let target = Target {
            id: dc_core::DeviceId::from_bytes([7; 16]),
            name: "Travel Buds".to_owned(),
            hint: Some(Hint {
                model: "Buds Wireless 3",
                brand: Brand::Realme,
                support: Support::CliOnly,
            }),
            audio_looking: true,
            low_energy: false,
        };
        assert!(!target.audio_only());
        assert_eq!(ConfirmFacts::of(&target).controls, CONTROLS_IN_APP);
        let page = flow_page(&AddView::Success {
            target,
            model: "Buds Wireless 3",
            brand: Brand::Realme,
            support: Support::CliOnly,
            listed: true,
        });
        let Some(page) = page else {
            panic!("a success has a page");
        };
        assert_eq!(
            page.steps[1].sub.as_deref(),
            Some(
                "Matched by the model information it reported. Controls are untested on hardware."
            )
        );
        assert!(page.steps.iter().any(|s| s.kind == StepKind::Busy));
    }

    #[test]
    fn what_is_not_supported_has_no_controls() {
        assert!(!has_controls(Support::NotPorted));
        assert!(has_controls(Support::InApp) && has_controls(Support::CliOnly));
    }

    #[test]
    fn six_digit_codes_are_spaced_in_the_middle() {
        assert_eq!(spaced("482915"), "482 915");
        assert_eq!(spaced("0000"), "0000");
        assert_eq!(spaced("12345a"), "12345a");
    }

    // Provenance: owner ruling 2026-11-30 (Pixel plan, "Owner rulings" 1): `Brand::Google` is an
    // earbuds brand with the neutral tone, since the mock has no Google tone (mock first).
    #[test]
    fn google_hint_art_and_tone() {
        let target = Target {
            id: dc_core::DeviceId::from_bytes([7; 16]),
            name: "Pocket Buds".to_owned(),
            hint: Some(Hint {
                model: "Pixel Buds",
                brand: Brand::Google,
                support: Support::InApp,
            }),
            audio_looking: true,
            low_energy: false,
        };
        assert_eq!(target.art(), ArtKind::Earbuds);
        assert_eq!(target.tone(), ToneKind::Neutral);
    }

    // Provenance: coordinator ruling (gap row for a pairing that ended not connected): step
    // "Paired with this computer", sub "Not connected yet. Connect it from your system's Bluetooth settings."
    #[test]
    fn a_pairing_that_ended_not_connected_says_so() {
        let target = Target {
            id: dc_core::DeviceId::from_bytes([7; 16]),
            name: "Galaxy Buds Pro".to_owned(),
            hint: None,
            audio_looking: true,
            low_energy: false,
        };
        let page = flow_page(&AddView::NotConnected {
            target,
            listed: true,
        });
        let Some(page) = page else {
            panic!("a not-connected pairing has a page");
        };
        assert_eq!(page.steps.len(), 1);
        assert_eq!(page.steps[0].title, "Paired with this computer");
        assert_eq!(
            page.steps[0].sub.as_deref(),
            Some("Not connected yet. Connect it from your system's Bluetooth settings.")
        );
    }

    // Provenance: G64 (brief copy table): a recognised, paired device the manager does not list
    // says "Not in the sidebar yet. It appears when Bluetooth reports it." and has no Open button.
    #[test]
    fn a_recognised_device_that_is_not_listed_has_no_open_button() {
        let target = Target {
            id: dc_core::DeviceId::from_bytes([7; 16]),
            name: "Galaxy Buds Pro".to_owned(),
            hint: None,
            audio_looking: true,
            low_energy: false,
        };
        let page = flow_page(&AddView::Success {
            target,
            model: "Galaxy Buds Pro",
            brand: Brand::Samsung,
            support: Support::InApp,
            listed: false,
        });
        let Some(page) = page else {
            panic!("a success has a page");
        };
        assert_eq!(
            page.steps[0].sub.as_deref(),
            Some("Not in the sidebar yet. It appears when Bluetooth reports it.")
        );
        let labels: Vec<&str> = page.buttons.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(labels, ["Add another device"]);
        // Nothing is reading a device the manager does not list, so no step claims it.
        assert!(
            page.steps.iter().all(|s| s.kind != StepKind::Busy),
            "an unlisted device shows an in-progress step"
        );
    }
}
