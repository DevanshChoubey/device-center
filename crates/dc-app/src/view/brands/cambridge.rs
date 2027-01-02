//! The settings of a Melomania A100 on its device page (gap G139): noise control and mono. Mock:
//! `design/mock/brands/cambridge.js`.
//!
//! The earbuds take a noise control change and confirm it, but never say which mode is on, and a
//! touch on an earbud changes it. So no segment is ever selected, not even the one just
//! confirmed, as `dcx` shows no mode; the status line says how the last change of this link
//! ended. Mono is read and confirmed like any other setting.

use dc_api::cambridge::{CambridgeSetting, NoiseControl};
use dc_api::{DeviceSnapshot, Setting, SettingsSupport, WriteOutcome};
use dc_core::{Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};

use crate::view::device::display_name;
use crate::view::kit::{Face, Kit, Page, Row, Segment, has};
use crate::view::labels::ModeStatus;
use crate::view::time::Now;
use crate::writes::Writes;

/// The strip's title and its group's.
const NOISE: &str = "Noise control";
/// The footnote while mono is current: the kit's own would claim it of noise control too.
const NOTE: &str = "Mono shows what the earbuds last confirmed.";

/// The segments, in the approved strip's order.
const SEGMENTS: [Segment<Shown>; 3] = [
    Segment::new(Face::Off, "Off", Shown::Mode(NoiseControl::Off)),
    Segment::new(
        Face::Transparency,
        "Transparency",
        Shown::Mode(NoiseControl::Transparency),
    ),
    Segment::new(
        Face::NoiseCancelling,
        "Noise Cancelling",
        Shown::Mode(NoiseControl::NoiseCancelling),
    ),
];

/// What the strip shows or is asked for. The strip's "current" value is only ever one of the first
/// two, which no segment stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The earbuds do not say which mode is on.
    Unsaid,
    /// They confirmed a change to this mode on this link; it may have changed since.
    Changed(NoiseControl),
    /// A mode to ask for.
    Mode(NoiseControl),
}

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let r = s.cambridge.as_ref()?;
    let mono = &r.mono;
    // Another Melomania: named, and nothing of it is read. The page's notice says so.
    if s.settings == SettingsSupport::NotSupported {
        return None;
    }
    if has(&r.ambient_mode) {
        return Some(connect_page(s, r, writes, now));
    }
    let mut k = Kit::new(s, writes, now);
    k.group(NOISE);
    k.modes(NOISE, &noise(s, mono, writes), &SEGMENTS, |v| words(*v), to);
    k.group("Sound");
    k.switch("Mono", mono, |on| {
        Setting::Cambridge(CambridgeSetting::Mono(on))
    })
    .sub("Plays both channels in both earbuds");
    k.footnote(NOTE);
    let mut page = k.finish();
    if let Some((mode, WriteOutcome::NotConfirmed)) = answer(s, writes) {
        say_not_confirmed(&mut page, &display_name(s), mode);
    }
    Some(page)
}

/// Controls reported by the five Melomania Connect models.
fn connect_page(
    s: &DeviceSnapshot,
    r: &dc_api::cambridge::CambridgeReadings,
    writes: &Writes,
    now: &Now,
) -> Page {
    let mut k = Kit::new(s, writes, now);
    k.group(NOISE);
    k.choice(
        NOISE,
        &r.ambient_mode,
        &[
            ("Off", 0),
            ("Noise cancelling: high", 1),
            ("Transparency: low", 2),
            ("Noise cancelling: medium", 3),
            ("Transparency: high", 4),
            ("Noise cancelling: low", 5),
            ("Transparency: voice focus", 6),
        ],
        |v| ambient_words(*v).to_owned(),
        |v| Setting::Cambridge(CambridgeSetting::AmbientMode(v)),
    );
    k.group("Sound");
    if has(&r.mono) {
        k.switch("Mono", &r.mono, |v| {
            Setting::Cambridge(CambridgeSetting::Mono(v))
        });
    }
    if has(&r.loudness) {
        k.switch("Dynamic equalizer", &r.loudness, |v| {
            Setting::Cambridge(CambridgeSetting::Loudness(v))
        });
    }
    if has(&r.side_tone) {
        k.switch("Hear your voice in calls", &r.side_tone, |v| {
            Setting::Cambridge(CambridgeSetting::SideTone(v))
        });
    }
    k.group("Controls");
    k.switch("Game mode", &r.game_mode, |v| {
        Setting::Cambridge(CambridgeSetting::GameMode(v))
    });
    k.switch("In-ear detection", &r.wear_detect, |v| {
        Setting::Cambridge(CambridgeSetting::WearDetect(v))
    });
    if has(&r.sleep_mode) {
        k.switch("Sleep mode", &r.sleep_mode, |v| {
            Setting::Cambridge(CambridgeSetting::SleepMode(v))
        });
    }
    k.choice(
        "Automatic power-off",
        &r.auto_power_off,
        &[("Never", 0), ("30 minutes", 1800), ("1 hour", 3600)],
        |v| power_words(*v),
        |v| Setting::Cambridge(CambridgeSetting::AutoPowerOff(v)),
    );
    k.footnote("Changes are confirmed by the device. These settings have not been tested outside Cambridge Audio's app.");
    k.finish()
}

fn ambient_words(v: u8) -> &'static str {
    match v {
        0 => "Off",
        1 => "Noise cancelling: high",
        2 => "Transparency: low",
        3 => "Noise cancelling: medium",
        4 => "Transparency: high",
        5 => "Noise cancelling: low",
        6 => "Transparency: voice focus",
        _ => "Unknown",
    }
}
fn power_words(v: u32) -> String {
    match v {
        0 => "Never".to_owned(),
        1800 => "30 minutes".to_owned(),
        3600 => "1 hour".to_owned(),
        _ => format!("{v} seconds"),
    }
}

fn to(shown: Shown) -> Setting {
    let mode = match shown {
        Shown::Mode(mode) | Shown::Changed(mode) => mode,
        // Not a target of the strip, and never asked for.
        Shown::Unsaid => NoiseControl::Off,
    };
    Setting::Cambridge(CambridgeSetting::NoiseControl(mode))
}

fn words(shown: Shown) -> String {
    match shown {
        Shown::Unsaid => "the earbuds do not say which mode is on".to_owned(),
        Shown::Changed(mode) => format!(
            "the earbuds confirmed {}, and a touch on an earbud can change it",
            mode_words(mode)
        ),
        Shown::Mode(mode) => mode_words(mode).to_owned(),
    }
}

fn mode_words(mode: NoiseControl) -> &'static str {
    match mode {
        NoiseControl::Off => "Off",
        NoiseControl::NoiseCancelling => "Noise cancelling",
        NoiseControl::Transparency => "Transparency",
    }
}

/// The mode `setting` asks for, if it is noise control.
fn asks(setting: &Setting) -> Option<NoiseControl> {
    if let Setting::Cambridge(CambridgeSetting::NoiseControl(mode)) = setting {
        Some(*mode)
    } else {
        None
    }
}

/// How the last noise control change of this link ended, if nothing was asked for since.
fn answer(s: &DeviceSnapshot, writes: &Writes) -> Option<(NoiseControl, WriteOutcome)> {
    let (setting, outcome) = writes.answer_of(s.id)?;
    Some((asks(setting)?, outcome))
}

/// The strip's state. dc-api has no reading of the mode, so what can be offered follows mono, the
/// setting read over the same link: offered while the link is up, also when only mono had no
/// answer (a change needs nothing read first); otherwise it has mono's reason for having nothing.
fn noise(
    s: &DeviceSnapshot,
    mono: &Reading<WriteState<bool>>,
    writes: &Writes,
) -> Reading<WriteState<Shown>> {
    let freshness = match mono {
        Reading::Value { freshness, .. } => *freshness,
        Reading::Unsupported { reason } => {
            return Reading::Unsupported {
                reason: reason.clone(),
            };
        }
        Reading::Error(error) => match (up_since(s), error) {
            (
                Some(since),
                ReadError::NoReply | ReadError::NotReported | ReadError::InvalidValue { .. },
            ) => Freshness::Live { received_at: since },
            (
                Some(_),
                ReadError::NotConnected
                | ReadError::NotReadYet
                | ReadError::ModelNotRecognised
                | ReadError::FeatureNotOnModel
                | ReadError::LinkDropped
                | ReadError::ControlChannelBusy
                | ReadError::HeldBySystem
                | ReadError::ConnectionRefused,
            )
            | (None, _) => return Reading::Error(error.clone()),
        },
    };
    let value = match (writes.outstanding(s.id).and_then(asks), answer(s, writes)) {
        (Some(mode), _) => WriteState::Pending {
            requested: Shown::Mode(mode),
            last_confirmed: Shown::Unsaid,
            since: match freshness {
                Freshness::Live { received_at } => received_at,
                Freshness::Snapshot { read_at } => read_at,
                Freshness::Stale { since } => since,
            },
        },
        (None, Some((mode, WriteOutcome::Confirmed))) => {
            WriteState::Confirmed(Shown::Changed(mode))
        }
        (None, Some((mode, WriteOutcome::NotStored | WriteOutcome::NotConfirmed))) => {
            WriteState::NotConfirmed {
                requested: Shown::Mode(mode),
                last_confirmed: Shown::Unsaid,
            }
        }
        (None, None) => WriteState::Confirmed(Shown::Unsaid),
    };
    Reading::Value { value, freshness }
}

/// Since when the link is up, if it is.
fn up_since(s: &DeviceSnapshot) -> Option<Timestamp> {
    match s.link {
        LinkState::Connected { since } => Some(since),
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => None,
    }
}

/// The kit's line ends with the mode the device is still on, which these earbuds do not say.
fn say_not_confirmed(page: &mut Page, name: &str, mode: NoiseControl) {
    let Page::Groups { groups, .. } = page else {
        return;
    };
    for row in groups.iter_mut().flat_map(|g| &mut g.rows) {
        if let Row::ModeStrip(strip) = row
            && let ModeStatus::Line { text, failed: true } = &mut strip.block.status
        {
            *text = format!(
                "{name} did not confirm {}. No option is selected.",
                mode_words(mode)
            );
        }
    }
}

#[cfg(test)]
mod tests;
