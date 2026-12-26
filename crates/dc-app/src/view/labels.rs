//! Listening mode: labels, buttons, the status line and the ambient extra.

use dc_api::{ApiError, DeviceSnapshot, ListeningMode, NcAsmSetting};
use dc_core::{Freshness, Reading, Timestamp, WriteState};

use super::device::{LinkView, can_write, link_view};
use super::time::{Now, day_time};
use crate::route::SubPage;

/// The title of a sub page, as the mock writes it (`SUB_TITLE`, design/mock/index.html:740).
pub fn sub_title(page: SubPage) -> &'static str {
    match page {
        SubPage::Sound | SubPage::GalaxySound => "Sound",
        SubPage::Controls | SubPage::GalaxyControls => "Controls & Gestures",
        SubPage::Battery => "Battery",
        SubPage::About => "About",
        // derived-doc: design/mock/index.html:1060-1063, commit ad7aa27 (the More rows' titles).
        SubPage::GalaxyNoise => "Noise Control",
        SubPage::GalaxyAmbient => "Ambient Sound",
        // design/mock/index.html `SUB_TITLE` (ear), New features 3.
        SubPage::GalaxyEar => "Ear Detection",
        SubPage::Microphone => "Microphone",
        SubPage::SoundPresets => crate::view::sound_presets::TITLE,
        SubPage::SoundCorrection => crate::view::soundfix::TITLE,
        // design/mock/index.html `SUB_TITLE` (f-conn), New features 6.
        SubPage::Connection => crate::view::connection::ROW_TITLE,
        // design/mock/index.html `SUB_TITLE["s-touch"]`, G124.
        SubPage::SonyTouch => crate::view::sony_touch::TITLE,
        // design/mock/index.html `SUB_TITLE["o-touch"]`, G142.
        SubPage::OppoTouch => crate::view::oppo::touch::TITLE,
        SubPage::TryIt => crate::view::input::trial::TRY,
    }
}

/// A mode's name as the mock writes it (`MODE_LABEL`), with G2's Wind Noise Reduction.
pub fn mode_label(mode: ListeningMode) -> &'static str {
    match mode {
        ListeningMode::NoiseCancelling => "Noise Cancelling",
        ListeningMode::Ambient => "Ambient Sound",
        ListeningMode::Wind => "Wind Noise Reduction",
        ListeningMode::Off => "Off",
    }
}

/// Why the controls are off under a dated mode ([`ModeStatus::Earlier`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierWhy {
    /// The link was lost and nothing reconnects it.
    Disconnected,
    /// A reconnect or a connection attempt is running.
    Reconnecting,
    /// The link is up but the device stopped answering.
    NotResponding,
}

impl EarlierWhy {
    /// Why the controls are off, as the end of a dated line (design/mock/index.html:867, commit
    /// 49b3c2b; a Galaxy equalizer's line ends the same way).
    pub(crate) fn tail(self) -> &'static str {
        match self {
            EarlierWhy::Disconnected => "controls are off while disconnected",
            EarlierWhy::Reconnecting => "controls come back when it reconnects",
            EarlierWhy::NotResponding => "controls are off while it is not responding",
        }
    }
}

/// What the line under the mode buttons says. Chosen in this order: not live, waiting, failed,
/// refused, confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeStatus {
    /// The device is not live: the mode shown is the last known one and nothing can be changed
    /// (design/mock/index.html:867, the line when no link state names a time).
    LastKnown,
    /// The device is not live and the page knows when the mode shown is from: the line dates it
    /// and says why the controls are off (design/mock/index.html:867).
    Earlier {
        /// When the mode shown is from ("14:29", or with the day when it is not today).
        from: String,
        /// Why nothing can be changed.
        why: EarlierWhy,
    },
    /// A change was sent and the device has not confirmed it.
    Waiting {
        /// The mode asked for.
        mode: ListeningMode,
    },
    /// The device did not confirm a change.
    Failed {
        /// The mode asked for.
        requested: ListeningMode,
        /// The mode the device last confirmed.
        still: ListeningMode,
    },
    /// The device reported this mode.
    Confirmed {
        /// The confirmed mode.
        mode: ListeningMode,
    },
    /// The last request was refused before it reached the device (G8): the error's text.
    Refused(String),
    /// A note in place of the status: the mode is not one of the three the model has, or has no
    /// value (a Galaxy device, design/mock/index.html:974-975). Plain text, not an error.
    Note(String),
    /// A line the page words itself, for a family whose modes the lines above do not name (an
    /// OPPO-family device, design/mock/index.html `opNoise`). `failed` draws it as an error with
    /// "Try again", as [`ModeStatus::Failed`].
    Line {
        /// The line.
        text: String,
        /// The earbuds did not confirm a change.
        failed: bool,
    },
}

/// The ambient level slider and the Focus on voice switch, shown while Ambient Sound is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmbientView {
    /// The confirmed ambient level.
    pub level: u8,
    /// The confirmed Focus on voice setting.
    pub voice: bool,
    /// Whether the controls can be used.
    pub enabled: bool,
    /// Which change, if any, is waiting for the device.
    pub pending: AmbientPending,
}

/// Which part of the ambient extra has a write waiting for the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientPending {
    /// Nothing is waiting.
    Idle,
    /// The level.
    Level,
    /// The Focus on voice switch.
    Voice,
    /// Both the level and the switch.
    Both,
}

impl AmbientPending {
    /// Whether any write is waiting.
    pub fn any(self) -> bool {
        self != Self::Idle
    }

    /// Whether the Focus on voice write is waiting.
    pub fn voice(self) -> bool {
        matches!(self, Self::Voice | Self::Both)
    }
}

/// How a segment of the strip is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// As its listening mode: the mode's icon, and the strip's shorter label where it has one.
    Mode,
    /// With the mode's icon and the label as given, shortened only to its own
    /// [`ModeButton::short`] (an OPPO-family strip, whose "Transparency" is not Sony's "Ambient
    /// Sound").
    Kept,
    /// The Adaptive icon and the label as given: an OPPO-family Adaptive mode, which is none of
    /// the listening modes; `mode` only names the segment for the click.
    Adaptive,
}

/// One mode button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeButton {
    /// The mode it sets.
    pub mode: ListeningMode,
    /// Its label.
    pub label: &'static str,
    /// The label drawn from four segments on, where [`Self::label`] is too long for one. The
    /// tooltip, the accessible name and the status line keep the full name.
    pub short: Option<&'static str>,
    /// How it is drawn.
    pub face: Face,
    /// The device confirmed this mode.
    pub on: bool,
    /// A change to this mode is waiting for the device.
    pub pending: bool,
    /// Whether the strip can be used: not while it is locked, not connected, or a write waits. The
    /// segment that is on is drawn at full strength then, though a click on it sends nothing.
    pub enabled: bool,
}

/// The listening-mode control as the mock draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeBlock {
    /// One button per mode the model has, in the model's order (the snapshot's
    /// `listening_modes`).
    pub buttons: Vec<ModeButton>,
    /// The line under them.
    pub status: ModeStatus,
    /// Whether the status line's "Try again" (drawn for [`ModeStatus::Failed`]) can be clicked.
    /// It is drawn disabled, as the Galaxy write lines draw theirs, while the mode cannot be
    /// changed (another write waits on the page).
    pub retry_enabled: bool,
    /// The ambient level and voice controls, when Ambient Sound is the confirmed mode.
    pub ambient: Option<AmbientView>,
}

impl ModeBlock {
    /// The status line's text for the device called `name`.
    pub fn status_text(&self, name: &str) -> String {
        match &self.status {
            // design/mock/index.html:867 (commit 49b3c2b): the line a link without a time gets.
            ModeStatus::LastKnown => {
                "Last known mode \u{b7} controls are off while not connected".to_owned()
            }
            // design/mock/index.html:867 (commit 49b3c2b), one line per link state.
            ModeStatus::Earlier { from, why } => {
                format!("Mode from {from} \u{b7} {}", why.tail())
            }
            // design/mock/index.html:614
            ModeStatus::Waiting { mode } => {
                format!("Waiting for {name} to confirm {}…", mode_label(*mode))
            }
            // design/mock/index.html:615
            ModeStatus::Failed { requested, still } => format!(
                "{name} did not confirm {}. Still on {}.",
                mode_label(*requested),
                mode_label(*still)
            ),
            // design/mock/index.html:616
            ModeStatus::Confirmed { mode } => {
                format!("{} · confirmed by the device", mode_label(*mode))
            }
            ModeStatus::Refused(text) | ModeStatus::Note(text) | ModeStatus::Line { text, .. } => {
                text.clone()
            }
        }
    }

    /// Whether the status line is drawn as an error (`.mode-status.err`).
    pub fn status_is_error(&self) -> bool {
        match self.status {
            ModeStatus::Failed { .. } | ModeStatus::Refused(_) => true,
            ModeStatus::Line { failed, .. } => failed,
            ModeStatus::LastKnown
            | ModeStatus::Earlier { .. }
            | ModeStatus::Waiting { .. }
            | ModeStatus::Confirmed { .. }
            | ModeStatus::Note(_) => false,
        }
    }
}

/// What the listening-mode control shows for a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeView {
    /// The mode and its buttons.
    Block(ModeBlock),
    /// The model has no listening mode: draw nothing.
    Unsupported,
    /// The reading is an error (not read yet, no reply, busy, ...): draw "—" with this message
    /// (G8). No mode is guessed.
    Unavailable(String),
}

impl ModeView {
    /// The block, if there is one.
    pub fn into_block(self) -> Option<ModeBlock> {
        match self {
            ModeView::Block(block) => Some(block),
            ModeView::Unsupported | ModeView::Unavailable(_) => None,
        }
    }
}

/// The mode control for `snapshot`. `refusal` is the last write refused for this device.
///
/// A mode that cannot be changed is dated from the reading it comes from, never later than the
/// moment the link was last up, so it is never shown as current (`now` names the day).
pub fn mode_block(snapshot: &DeviceSnapshot, now: &Now, refusal: Option<&ApiError>) -> ModeView {
    match &snapshot.listening {
        Reading::Value { value, freshness } => {
            let can = can_write(snapshot, &snapshot.listening);
            let not_live = earlier_status(snapshot, freshness, now);
            ModeView::Block(build(
                value,
                snapshot.listening_modes,
                can,
                not_live,
                refusal,
            ))
        }
        Reading::Unsupported { .. } => ModeView::Unsupported,
        Reading::Error(error) => ModeView::Unavailable(error.to_string()),
    }
}

/// The line for a mode that cannot be changed, by the state of the link
/// (design/mock/index.html:867).
pub(crate) fn earlier_status(snapshot: &DeviceSnapshot, mode: &Freshness, now: &Now) -> ModeStatus {
    match earlier(snapshot, mode, now) {
        Some((from, why)) => ModeStatus::Earlier { from, why },
        None => ModeStatus::LastKnown,
    }
}

/// When a value that cannot be changed is from, never later than the moment the link was last up,
/// and why its controls are off; `None` where no link state names a time.
pub(crate) fn earlier(
    snapshot: &DeviceSnapshot,
    value: &Freshness,
    now: &Now,
) -> Option<(String, EarlierWhy)> {
    let own = match value {
        Freshness::Live { received_at } => *received_at,
        Freshness::Snapshot { read_at } => *read_at,
        Freshness::Stale { since } => *since,
    };
    let dated = |link_time: Timestamp, why| Some((day_time(own.min(link_time), now), why));
    match link_view(snapshot) {
        LinkView::Lost { at } => dated(at, EarlierWhy::Disconnected),
        LinkView::Reconnecting { values_from }
        | LinkView::Connecting {
            earlier: Some(values_from),
        } => dated(values_from, EarlierWhy::Reconnecting),
        LinkView::NotResponding { values_from } => dated(values_from, EarlierWhy::NotResponding),
        LinkView::Live { .. }
        | LinkView::Snapshot { .. }
        | LinkView::Earlier { .. }
        | LinkView::NoValues
        | LinkView::Busy
        | LinkView::Connecting { earlier: None }
        | LinkView::NotConnected { .. } => None,
    }
}

fn build(
    write: &WriteState<NcAsmSetting>,
    modes: &[ListeningMode],
    can: bool,
    not_live: ModeStatus,
    refusal: Option<&ApiError>,
) -> ModeBlock {
    // The mode shown is always the last one the device confirmed (rule A5).
    let shown = *write.shown();
    let requested = match write {
        WriteState::Pending { requested, .. } => Some(*requested),
        WriteState::Confirmed(_) | WriteState::NotConfirmed { .. } => None,
    };
    let buttons = modes
        .iter()
        .map(|&mode| ModeButton {
            mode,
            label: mode_label(mode),
            short: None,
            face: Face::Mode,
            on: shown.mode == mode,
            pending: requested.is_some_and(|r| r.mode == mode && r.mode != shown.mode),
            enabled: can,
        })
        .collect();
    ModeBlock {
        buttons,
        status: status(write, can, not_live, refusal),
        retry_enabled: can,
        ambient: ambient(shown, requested, can),
    }
}

/// design/mock/index.html:612-616, in the mock's order: not live, waiting, failed; the refusal
/// (G8) comes after failed and before confirmed.
fn status(
    write: &WriteState<NcAsmSetting>,
    can: bool,
    not_live: ModeStatus,
    refusal: Option<&ApiError>,
) -> ModeStatus {
    if !can {
        return not_live;
    }
    match write {
        WriteState::Pending { requested, .. } => ModeStatus::Waiting {
            mode: requested.mode,
        },
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => ModeStatus::Failed {
            requested: requested.mode,
            still: last_confirmed.mode,
        },
        WriteState::Confirmed(confirmed) => match refusal {
            Some(error) => ModeStatus::Refused(crate::view::kit::sentence(&error.to_string())),
            None => ModeStatus::Confirmed {
                mode: confirmed.mode,
            },
        },
    }
}

/// design/mock/index.html:618: the extra is drawn only while the confirmed mode is Ambient.
fn ambient(shown: NcAsmSetting, requested: Option<NcAsmSetting>, can: bool) -> Option<AmbientView> {
    match shown.mode {
        ListeningMode::Ambient => Some(AmbientView {
            level: shown.ambient_level,
            voice: shown.focus_on_voice,
            enabled: can,
            pending: requested.map_or(AmbientPending::Idle, |r| {
                if r.mode != ListeningMode::Ambient {
                    return AmbientPending::Idle;
                }
                match (
                    r.ambient_level != shown.ambient_level,
                    r.focus_on_voice != shown.focus_on_voice,
                ) {
                    (false, false) => AmbientPending::Idle,
                    (true, false) => AmbientPending::Level,
                    (false, true) => AmbientPending::Voice,
                    (true, true) => AmbientPending::Both,
                }
            }),
        }),
        ListeningMode::NoiseCancelling | ListeningMode::Wind | ListeningMode::Off => None,
    }
}

#[cfg(test)]
mod tests {
    use dc_api::{ApiError, ListeningMode, NcAsmSetting};
    use dc_core::{LinkState, ReadError, Reading, WriteState};

    use super::*;
    use crate::view::fixtures::{at, live_at, nc, now, setting, studio_cans};

    fn with(write: WriteState<NcAsmSetting>) -> DeviceSnapshot {
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: write,
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        s
    }

    fn pending(requested: ListeningMode, last: ListeningMode) -> WriteState<NcAsmSetting> {
        WriteState::Pending {
            requested: setting(requested),
            last_confirmed: setting(last),
            since: at("2026-11-25T14:32:00Z"),
        }
    }

    fn not_confirmed(requested: ListeningMode, last: ListeningMode) -> WriteState<NcAsmSetting> {
        WriteState::NotConfirmed {
            requested: setting(requested),
            last_confirmed: setting(last),
        }
    }

    fn block(s: &DeviceSnapshot) -> ModeBlock {
        mode_block(s, &now(), None).into_block().unwrap()
    }

    fn lost(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        s
    }

    // derived-doc: design/mock/index.html (:480 MODE_LABEL; modes nc, ambient, off), commit 2428585;
    // "Wind Noise Reduction" is G2 of docs/m2-mock-gaps.md.
    #[test]
    fn mode_labels() {
        assert_eq!(
            mode_label(ListeningMode::NoiseCancelling),
            "Noise Cancelling"
        );
        assert_eq!(mode_label(ListeningMode::Ambient), "Ambient Sound");
        assert_eq!(mode_label(ListeningMode::Off), "Off");
        assert_eq!(mode_label(ListeningMode::Wind), "Wind Noise Reduction");
    }

    // derived-doc: design/mock/index.html:614, commit 2428585 ("Waiting for ${d.name} to confirm
    // ${MODE_LABEL[p.value]}…"); the requested button is the pending one, the confirmed one
    // stays on.
    #[test]
    fn pending_marks_requested_keeps_on_confirmed() {
        let s = with(pending(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ));
        let b = block(&s);
        let state = |m| {
            let x = b.buttons.iter().find(|x| x.mode == m).unwrap();
            (x.on, x.pending)
        };
        assert_eq!(state(ListeningMode::NoiseCancelling), (true, false));
        assert_eq!(state(ListeningMode::Ambient), (false, true));
        assert_eq!(state(ListeningMode::Off), (false, false));
        assert_eq!(
            b.status,
            ModeStatus::Waiting {
                mode: ListeningMode::Ambient
            }
        );
        assert_eq!(
            b.status_text("Studio Cans"),
            "Waiting for Studio Cans to confirm Ambient Sound…"
        );
        assert!(!b.status_is_error());
    }

    // derived-doc: design/mock/index.html:615, commit 2428585.
    #[test]
    fn not_confirmed_copy() {
        let s = with(not_confirmed(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ));
        let b = block(&s);
        assert_eq!(
            b.status,
            ModeStatus::Failed {
                requested: ListeningMode::Ambient,
                still: ListeningMode::NoiseCancelling
            }
        );
        assert_eq!(
            b.status_text("Studio Cans"),
            "Studio Cans did not confirm Ambient Sound. Still on Noise Cancelling."
        );
        assert!(b.status_is_error());
        // The device's last confirmed mode stays on; the requested one is not drawn as applied.
        let on: Vec<_> = b.buttons.iter().filter(|x| x.on).map(|x| x.mode).collect();
        assert_eq!(on, [ListeningMode::NoiseCancelling]);
        assert!(b.buttons.iter().all(|x| !x.pending));
    }

    // derived-doc: design/mock/index.html:616, commit 2428585.
    #[test]
    fn confirmed_copy() {
        let b = block(&studio_cans(72));
        assert_eq!(
            b.status,
            ModeStatus::Confirmed {
                mode: ListeningMode::NoiseCancelling
            }
        );
        assert_eq!(
            b.status_text("Studio Cans"),
            "Noise Cancelling · confirmed by the device"
        );
        assert!(!b.status_is_error());
        assert!(b.buttons.iter().all(|x| x.enabled));
        let labels: Vec<_> = b.buttons.iter().map(|x| x.label).collect();
        // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (the XM4 has Wind too, G2).
        assert_eq!(
            labels,
            [
                "Noise Cancelling",
                "Wind Noise Reduction",
                "Ambient Sound",
                "Off"
            ]
        );
    }

    // derived-doc: design/mock/index.html:613-615, commit 2428585: `!can` is tested first, so a
    // device that is not live shows the last known mode whatever a write was doing. The words
    // are the mock's :867 (commit 49b3c2b, UX review P0-2): a lost link says "Mode from 14:29 ·
    // controls are off while disconnected", and the time is the mode's, never a current one.
    #[test]
    fn not_live_is_last_known() {
        let expect = |s: &DeviceSnapshot| {
            let b = block(s);
            assert_eq!(
                b.status,
                ModeStatus::Earlier {
                    from: "14:29".to_owned(),
                    why: EarlierWhy::Disconnected
                }
            );
            assert_eq!(
                b.status_text("Studio Cans"),
                "Mode from 14:29 \u{b7} controls are off while disconnected"
            );
            assert!(!b.status_is_error());
            assert!(b.buttons.iter().all(|x| !x.enabled));
            let on: Vec<_> = b.buttons.iter().filter(|x| x.on).map(|x| x.mode).collect();
            assert_eq!(on, [ListeningMode::NoiseCancelling], "the last known mode");
        };
        expect(&lost(studio_cans(72)));
        // Wins over Waiting and over Failed.
        expect(&lost(with(pending(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ))));
        expect(&lost(with(not_confirmed(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ))));
        // A value from an earlier link on a connected one has no link time to date it by: the
        // mock's line for that case (:867, the last branch).
        let mut s = studio_cans(72);
        s.listening = Reading::Value {
            value: WriteState::Confirmed(nc()),
            freshness: dc_core::Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        };
        let b = block(&s);
        assert_eq!(b.status, ModeStatus::LastKnown);
        assert_eq!(
            b.status_text("Studio Cans"),
            "Last known mode \u{b7} controls are off while not connected"
        );
        assert!(b.buttons.iter().all(|x| !x.enabled));
        let on: Vec<_> = b.buttons.iter().filter(|x| x.on).map(|x| x.mode).collect();
        assert_eq!(on, [ListeningMode::NoiseCancelling], "the last known mode");
        // A refusal does not outrank it either.
        let l = lost(studio_cans(72));
        let b = mode_block(&l, &now(), Some(&ApiError::NotConnected))
            .into_block()
            .unwrap();
        assert!(matches!(b.status, ModeStatus::Earlier { .. }));
    }

    // derived-doc: design/mock/index.html:867, commit 49b3c2b: one line per link state, each
    // dated from the mode's own reading (never later than the link's time).
    #[test]
    fn the_mode_line_names_the_link_state_and_dates_the_mode() {
        let text = |s: &DeviceSnapshot| block(s).status_text("Studio Cans");
        let mut s = studio_cans(72);
        s.link = LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            text(&s),
            "Mode from 14:29 \u{b7} controls come back when it reconnects"
        );
        // A connection attempt over the values kept from the link that dropped.
        s.link = LinkState::Connecting;
        s.listening = Reading::Value {
            value: WriteState::Confirmed(nc()),
            freshness: dc_core::Freshness::Stale {
                since: at("2026-11-25T14:20:00Z"),
            },
        };
        assert_eq!(
            text(&s),
            "Mode from 14:20 \u{b7} controls come back when it reconnects"
        );
        // A device that stopped answering on a live link.
        let mut s = studio_cans(72);
        s.link = LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:29:00Z"),
        };
        s.silence = dc_api::Silence::Silent {
            last_frame: at("2026-11-25T14:29:00Z"),
        };
        assert_eq!(
            text(&s),
            "Mode from 14:29 \u{b7} controls are off while it is not responding"
        );
        // Not connected: the last branch of the mock's line.
        let mut s = studio_cans(72);
        s.link = LinkState::NotConnected {
            last_seen: Some(at("2026-11-25T14:29:00Z")),
        };
        assert_eq!(
            text(&s),
            "Last known mode \u{b7} controls are off while not connected"
        );
        // The mode's own reading is older than the drop: the older time is the one said.
        let mut s = lost(studio_cans(72));
        s.listening = Reading::Value {
            value: WriteState::Confirmed(nc()),
            freshness: live_at("2026-11-25T14:10:00Z"),
        };
        assert_eq!(
            text(&s),
            "Mode from 14:10 \u{b7} controls are off while disconnected"
        );
    }

    // docs/m2-mock-gaps.md G8: a refused write is an error line with the ApiError text, after
    // Waiting and Failed in precedence.
    #[test]
    fn refusal_follows_failed_and_precedes_confirmed() {
        let refusal = ApiError::ControlChannelBusy;
        // design/mock/NOTES.md "Strips and reasons" item 9: the text as a sentence.
        let text = "Another app is using the device's control channel; close it and try again.";
        let b = mode_block(&studio_cans(72), &now(), Some(&refusal))
            .into_block()
            .unwrap();
        assert_eq!(b.status, ModeStatus::Refused(text.to_owned()));
        assert_eq!(b.status_text("Studio Cans"), text);
        assert!(b.status_is_error());
        let failed = with(not_confirmed(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ));
        assert!(matches!(
            mode_block(&failed, &now(), Some(&refusal))
                .into_block()
                .unwrap()
                .status,
            ModeStatus::Failed { .. }
        ));
        let waiting = with(pending(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ));
        assert!(matches!(
            mode_block(&waiting, &now(), Some(&refusal))
                .into_block()
                .unwrap()
                .status,
            ModeStatus::Waiting { .. }
        ));
    }

    // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (windNoiseReduction): the XM4 lists
    // Wind, so a reported Wind has its own segment on.
    #[test]
    fn wind_reported_turns_the_wind_segment_on() {
        let s = with(WriteState::Confirmed(setting(ListeningMode::Wind)));
        let b = block(&s);
        let on: Vec<_> = b.buttons.iter().filter(|x| x.on).map(|x| x.mode).collect();
        assert_eq!(on, [ListeningMode::Wind]);
        assert_eq!(
            b.status_text("Studio Cans"),
            "Wind Noise Reduction · confirmed by the device"
        );
        assert_eq!(b.ambient, None);
    }

    // The buttons are the snapshot's modes, in its order, not a fixed list.
    #[test]
    fn buttons_follow_the_snapshots_modes() {
        let modes: Vec<_> = block(&studio_cans(72))
            .buttons
            .iter()
            .map(|x| x.mode)
            .collect();
        assert_eq!(
            modes,
            [
                ListeningMode::NoiseCancelling,
                ListeningMode::Wind,
                ListeningMode::Ambient,
                ListeningMode::Off
            ]
        );
        // derived-upstream: deviceConfigs/WF-C510.js, c7d169b (no noise cancelling, no wind).
        let mut s = studio_cans(72);
        s.listening_modes = &[ListeningMode::Ambient, ListeningMode::Off];
        s.listening = Reading::Value {
            value: WriteState::Confirmed(setting(ListeningMode::Wind)),
            freshness: live_at("2026-11-25T14:32:00Z"),
        };
        let b = block(&s);
        let labels: Vec<_> = b.buttons.iter().map(|x| x.label).collect();
        assert_eq!(labels, ["Ambient Sound", "Off"]);
        // A mode the model does not list, reported anyway: no segment on, the status says so.
        assert!(b.buttons.iter().all(|x| !x.on));
        assert_eq!(
            b.status_text("Studio Cans"),
            "Wind Noise Reduction · confirmed by the device"
        );
    }

    // derived-doc: design/mock/index.html:618-619 (the extra is drawn only when the mode is
    // ambient), commit 2428585.
    #[test]
    fn ambient_extra_only_in_ambient() {
        assert_eq!(block(&studio_cans(72)).ambient, None);
        let off = with(WriteState::Confirmed(setting(ListeningMode::Off)));
        assert_eq!(block(&off).ambient, None);
        let mut a = setting(ListeningMode::Ambient);
        a.ambient_level = 7;
        a.focus_on_voice = true;
        let s = with(WriteState::Confirmed(a));
        assert_eq!(
            block(&s).ambient,
            Some(AmbientView {
                level: 7,
                voice: true,
                enabled: true,
                pending: AmbientPending::Idle
            })
        );
        // Not live: shown, disabled.
        let l = lost(with(WriteState::Confirmed(a)));
        let v = block(&l).ambient.unwrap();
        assert!(!v.enabled);
        assert_eq!((v.level, v.voice), (7, true));
        // The extra follows the confirmed mode, not the requested one.
        let going = with(pending(
            ListeningMode::Ambient,
            ListeningMode::NoiseCancelling,
        ));
        assert_eq!(block(&going).ambient, None);
    }

    // G8: a change to the level or the switch while Ambient stays on is pending on the extra,
    // not on a mode button.
    #[test]
    fn ambient_level_change_is_pending_on_the_extra() {
        let mut was = setting(ListeningMode::Ambient);
        was.ambient_level = 7;
        let mut want = was;
        want.ambient_level = 12;
        let s = with(WriteState::Pending {
            requested: want,
            last_confirmed: was,
            since: at("2026-11-25T14:32:00Z"),
        });
        let b = block(&s);
        let v = b.ambient.unwrap();
        assert_eq!(v.pending, AmbientPending::Level);
        assert_eq!(v.level, 7, "the confirmed level, not the requested one");
        assert!(b.buttons.iter().all(|x| !x.pending));
    }

    // The same for the switch alone and for both parts (mock :575-577 keys `pending` on the field).
    #[test]
    fn ambient_voice_and_both_changes_are_pending_on_their_parts() {
        for (level, voice, want) in [
            (7, true, AmbientPending::Voice),
            (12, true, AmbientPending::Both),
            (7, false, AmbientPending::Idle),
        ] {
            let mut was = setting(ListeningMode::Ambient);
            was.ambient_level = 7;
            was.focus_on_voice = false;
            let mut asked = was;
            asked.ambient_level = level;
            asked.focus_on_voice = voice;
            let s = with(WriteState::Pending {
                requested: asked,
                last_confirmed: was,
                since: at("2026-11-25T14:32:00Z"),
            });
            let v = block(&s).ambient.unwrap();
            assert_eq!(v.pending, want);
            assert_eq!(v.pending.voice(), voice);
            assert_eq!(v.pending.any(), want != AmbientPending::Idle);
        }
    }

    // derived-doc: docs/m2-mock-gaps.md G8 ("a reading in error: '—' with the ReadError message").
    // Unsupported (the model has no listening mode) draws nothing; an error or a mode not read
    // yet is a different thing and carries its reason. Never a guessed mode.
    #[test]
    fn unsupported_is_not_the_same_as_not_read_yet() {
        let mut s = studio_cans(72);
        s.listening = Reading::Unsupported {
            reason: "no noise control".to_owned(),
        };
        assert_eq!(mode_block(&s, &now(), None), ModeView::Unsupported);
        s.listening = Reading::Error(ReadError::NotReadYet);
        assert_eq!(
            mode_block(&s, &now(), None),
            ModeView::Unavailable("not read from the device yet".to_owned())
        );
        s.listening = Reading::Error(ReadError::NoReply);
        assert_eq!(
            mode_block(&s, &now(), None),
            ModeView::Unavailable("the device did not reply".to_owned())
        );
        assert!(mode_block(&s, &now(), None).into_block().is_none());
    }
}
