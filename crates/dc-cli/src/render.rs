//! What `dcx` prints: every value with its freshness, or a dash and the reason it has none
//! (rules A1, A2). Times are local wall-clock `HH:MM:SS`.

use dc_api::{
    AutoPowerOff, DeviceSnapshot, EqPreset, Equalizer, ListeningMode, NcAsmSetting, NcCycle,
    PairedHost, PowerOffTime, Silence, Speak2ChatSensitivity, Speak2ChatTimeout, SpeakToChatConfig,
    TenBandEqualizer, TenBandPreset, TouchFunction, TouchFunctions,
};
use dc_core::{
    Battery, Brand, Freshness, LinkState, Part, PartReading, ReadError, Reading, Timestamp,
    WriteState,
};
use jiff::tz::TimeZone;

/// Local wall-clock time of `t`, `HH:MM:SS`.
pub(crate) fn clock_time(t: Timestamp) -> String {
    match jiff::Timestamp::from_millisecond(t.as_millis()) {
        Ok(at) => at
            .to_zoned(TimeZone::system())
            .strftime("%H:%M:%S")
            .to_string(),
        Err(_) => format!("(time {} ms out of range)", t.as_millis()),
    }
}

/// A day and time, for something that can be long ago.
pub(crate) fn day_time(t: Timestamp) -> String {
    match jiff::Timestamp::from_millisecond(t.as_millis()) {
        Ok(at) => at
            .to_zoned(TimeZone::system())
            .strftime("%Y-%m-%d %H:%M")
            .to_string(),
        Err(_) => format!("(time {} ms out of range)", t.as_millis()),
    }
}

pub(crate) fn freshness(f: Freshness) -> String {
    match f {
        Freshness::Live { received_at } => format!("live, {}", clock_time(received_at)),
        Freshness::Snapshot { read_at } => format!("read {}", clock_time(read_at)),
        Freshness::Stale { since } => format!("stale since {}", clock_time(since)),
    }
}

pub(crate) fn link(l: LinkState) -> String {
    match l {
        LinkState::Connecting => "connecting".to_owned(),
        LinkState::Connected { since } => format!("connected since {}", clock_time(since)),
        LinkState::Reconnecting { lost_at } => {
            format!("reconnecting (link lost at {})", clock_time(lost_at))
        }
        LinkState::Lost { at } => format!("link lost at {}", clock_time(at)),
        LinkState::NotConnected { last_seen: None } => "not connected".to_owned(),
        LinkState::NotConnected { last_seen: Some(t) } => {
            format!("not connected (last seen {})", clock_time(t))
        }
    }
}

/// The device's link line. A connected device that has stopped answering (60 s of silence and
/// no reply to the one status request that followed) reads "not responding", with the time of its
/// last frame; its readings are already stale as of then ([`DeviceSnapshot::shown`]).
pub(crate) fn link_of(s: &DeviceSnapshot) -> String {
    match (s.silence, s.link) {
        (Silence::Silent { last_frame }, LinkState::Connected { .. }) => {
            format!("not responding (no reply since {})", clock_time(last_frame))
        }
        (
            Silence::Answering | Silence::Silent { .. },
            LinkState::Connecting
            | LinkState::Connected { .. }
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. },
        ) => link(s.link),
    }
}

pub(crate) fn mode(m: ListeningMode) -> &'static str {
    match m {
        ListeningMode::NoiseCancelling => "Noise Cancelling",
        ListeningMode::Ambient => "Ambient Sound",
        ListeningMode::Wind => "Wind Noise Reduction",
        ListeningMode::Off => "Off",
    }
}

pub(crate) fn preset(p: EqPreset) -> String {
    match p {
        EqPreset::Off => "Off (flat)".to_owned(),
        EqPreset::Bright => "Bright".to_owned(),
        EqPreset::Excited => "Excited".to_owned(),
        EqPreset::Mellow => "Mellow".to_owned(),
        EqPreset::Relaxed => "Relaxed".to_owned(),
        EqPreset::Vocal => "Vocal".to_owned(),
        EqPreset::TrebleBoost => "Treble Boost".to_owned(),
        EqPreset::BassBoost => "Bass Boost".to_owned(),
        EqPreset::Speech => "Speech".to_owned(),
        EqPreset::Manual => "Manual".to_owned(),
        EqPreset::Custom1 => "Custom 1".to_owned(),
        EqPreset::Custom2 => "Custom 2".to_owned(),
        EqPreset::Unknown(raw) => format!("unknown preset 0x{raw:02x}"),
    }
}

/// A noise-control setting in one phrase ("Noise Cancelling", "Ambient Sound, level 12, focus
/// on voice off").
pub(crate) fn listening(s: NcAsmSetting) -> String {
    match s.mode {
        ListeningMode::Ambient => format!(
            "{}, level {}, focus on voice {}",
            mode(s.mode),
            s.ambient_level,
            on_off(s.focus_on_voice)
        ),
        ListeningMode::NoiseCancelling | ListeningMode::Wind | ListeningMode::Off => {
            mode(s.mode).to_owned()
        }
    }
}

pub(crate) fn equalizer(e: Equalizer) -> String {
    format!("{}, bands {}", preset(e.preset), signed(&e.bands))
}

pub(crate) fn ten_band_equalizer(e: TenBandEqualizer) -> String {
    format!("{}, bands {}", ten_band_preset(e.preset), signed(&e.bands))
}

fn ten_band_preset(p: TenBandPreset) -> String {
    match p {
        TenBandPreset::Off => "Off",
        TenBandPreset::Heavy => "Heavy",
        TenBandPreset::Clear => "Clear",
        TenBandPreset::Hard => "Hard",
        TenBandPreset::Soft => "Soft",
        TenBandPreset::Custom => "Custom",
        TenBandPreset::User1 => "User 1",
        TenBandPreset::User2 => "User 2",
        TenBandPreset::Unknown(raw) => return format!("unknown preset 0x{raw:02x}"),
    }
    .to_owned()
}

/// The gains with their sign: "+3 0 -2".
fn signed(bands: &[i8]) -> String {
    let bands: Vec<String> = bands
        .iter()
        .map(|b| {
            if *b > 0 {
                format!("+{b}")
            } else {
                b.to_string()
            }
        })
        .collect();
    bands.join(" ")
}

/// A code this version does not know, as an error rather than a guess.
pub(crate) fn unrecognised(raw: u8) -> String {
    format!("unrecognised value 0x{raw:02x}")
}

/// `On` or `Off`, for the settings that are a switch.
pub(crate) fn switch(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

pub(crate) fn sensitivity(s: Speak2ChatSensitivity) -> String {
    match s {
        Speak2ChatSensitivity::Auto => "Auto".to_owned(),
        Speak2ChatSensitivity::High => "High".to_owned(),
        Speak2ChatSensitivity::Low => "Low".to_owned(),
        Speak2ChatSensitivity::Unknown(raw) => unrecognised(raw),
    }
}

pub(crate) fn duration(t: Speak2ChatTimeout) -> String {
    match t {
        Speak2ChatTimeout::Short => "Short".to_owned(),
        Speak2ChatTimeout::Standard => "Standard".to_owned(),
        Speak2ChatTimeout::Long => "Long".to_owned(),
        Speak2ChatTimeout::Off => "Off".to_owned(),
        Speak2ChatTimeout::Unknown(raw) => unrecognised(raw),
    }
}

/// What a Sony earbud's touch sensor does, as the app names it.
pub(crate) fn touch_function(f: TouchFunction) -> String {
    match f {
        TouchFunction::NoiseControl => "Noise control".to_owned(),
        TouchFunction::NoiseControlQuickAccess => "Noise control and Quick Access".to_owned(),
        TouchFunction::Volume => "Volume".to_owned(),
        TouchFunction::Playback => "Playback".to_owned(),
        TouchFunction::Tracks => "Next and previous track".to_owned(),
        TouchFunction::QuickAccess => "Quick Access".to_owned(),
        TouchFunction::ListeningModeQuickAccess => "Listening mode and Quick Access".to_owned(),
        TouchFunction::NoiseControlListeningMode => "Noise control and listening mode".to_owned(),
        TouchFunction::Nothing => "Nothing".to_owned(),
        TouchFunction::Unknown(raw) => unrecognised(raw),
    }
}

/// Both earbuds' touch functions in one phrase ("Left Playback, right Volume").
pub(crate) fn touch_functions(t: TouchFunctions) -> String {
    format!(
        "Left {}, right {}",
        touch_function(t.left),
        touch_function(t.right)
    )
}

/// The modes a noise control cycle steps through, as the app names them.
pub(crate) fn nc_cycle(c: NcCycle) -> String {
    match c {
        NcCycle::NcAmbientOff => "Noise cancelling, Ambient sound, Off".to_owned(),
        NcCycle::NcAmbient => "Noise cancelling, Ambient sound".to_owned(),
        NcCycle::NcOff => "Noise cancelling, Off".to_owned(),
        NcCycle::AmbientOff => "Ambient sound, Off".to_owned(),
        NcCycle::Unknown(raw) => unrecognised(raw),
    }
}

/// A speak-to-chat configuration in one phrase ("High sensitivity, Long duration").
pub(crate) fn speak_to_chat_config(c: SpeakToChatConfig) -> String {
    format!(
        "{} sensitivity, {} duration",
        sensitivity(c.sensitivity),
        duration(c.timeout)
    )
}

pub(crate) fn auto_power_off(a: AutoPowerOff) -> String {
    match a {
        AutoPowerOff::Off => "Off".to_owned(),
        AutoPowerOff::WhenTakenOff => "When taken off".to_owned(),
        AutoPowerOff::After(time) => match time {
            PowerOffTime::Min5 => "After 5 minutes".to_owned(),
            PowerOffTime::Min30 => "After 30 minutes".to_owned(),
            PowerOffTime::Hour1 => "After 1 hour".to_owned(),
            PowerOffTime::Hour3 => "After 3 hours".to_owned(),
            PowerOffTime::Min15 => "After 15 minutes".to_owned(),
            PowerOffTime::Unknown(raw) => unrecognised(raw),
        },
    }
}

/// The hosts connected to the device, the one playing marked: "Desk Laptop (playing), Pocket
/// Phone". Hosts that are paired but not connected are not listed.
pub(crate) fn paired_hosts(hosts: &[PairedHost]) -> String {
    let connected: Vec<String> = hosts
        .iter()
        .filter(|h| h.connected)
        .map(|h| {
            if h.playing {
                format!("{} (playing)", printable(&h.name))
            } else {
                printable(&h.name)
            }
        })
        .collect();
    if connected.is_empty() {
        "none connected".to_owned()
    } else {
        connected.join(", ")
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn battery(b: Battery) -> String {
    match b.charging {
        Some(true) => format!("{}% (charging)", b.percent.get()),
        Some(false) | None => format!("{}%", b.percent.get()),
    }
}

pub(crate) fn part(p: Part) -> &'static str {
    match p {
        Part::Single => "Battery",
        Part::Left => "Battery, left",
        Part::Right => "Battery, right",
        Part::Case => "Battery, case",
        Part::FirstEarbud => "Battery, earbud 1",
        Part::SecondEarbud => "Battery, earbud 2",
    }
}

/// `value  freshness`, or `—  reason`.
pub(crate) fn reading<T>(r: &Reading<T>, show: impl Fn(&T) -> String) -> String {
    match r {
        Reading::Value {
            value,
            freshness: f,
        } => format!("{}  {}", show(value), freshness(*f)),
        Reading::Unsupported { reason } => format!("—  {reason}"),
        Reading::Error(e) => format!("—  {}", read_error(e)),
    }
}

/// Why a reading has no value, in the words `dcx` prints. Every error says what it is; one that
/// only means "not answered on this link yet" says so shortly.
fn read_error(e: &ReadError) -> String {
    match e {
        ReadError::NotReadYet => NOT_READ_YET.to_owned(),
        ReadError::NotConnected
        | ReadError::ModelNotRecognised
        | ReadError::FeatureNotOnModel
        | ReadError::NoReply
        | ReadError::LinkDropped
        | ReadError::ControlChannelBusy
        | ReadError::HeldBySystem
        | ReadError::ConnectionRefused
        | ReadError::NotReported
        | ReadError::InvalidValue { .. } => e.to_string(),
    }
}

/// The copy for a reading the device has not answered on this link yet.
const NOT_READ_YET: &str = "not read yet";
/// What a connected device whose identity the OS has not read shows instead of a model (M3 review
/// I3, rule A1: unread is not "not recognised").
const NOT_IDENTIFIED_YET: &str = "not identified yet";

/// The model column: the model, or why there is none.
fn model_text(s: &DeviceSnapshot, unknown: &'static str) -> &'static str {
    match (s.model, s.identified) {
        (Some(model), _) => model,
        (None, false) => NOT_IDENTIFIED_YET,
        (None, true) => unknown,
    }
}

/// The value shown for a setting: the last one the device confirmed, and what is in flight.
pub(crate) fn write_state<T>(w: &WriteState<T>, show: impl Fn(&T) -> String) -> String {
    match w {
        WriteState::Confirmed(v) => show(v),
        WriteState::Pending {
            requested,
            last_confirmed,
            ..
        } => format!(
            "{} (change to {} waiting for the device)",
            show(last_confirmed),
            show(requested)
        ),
        WriteState::NotConfirmed {
            requested,
            last_confirmed,
        } => format!(
            "{} (change to {} not confirmed)",
            show(last_confirmed),
            show(requested)
        ),
    }
}

/// The lines of the settings read after the battery, noise control, equalizer and firmware.
/// The Sony touch control lines, only for a device that has them (its own list, or dc-api's model table).
fn touch_lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let touch = dc_api::touch_controls_of(s);
    if touch
        .as_ref()
        .is_some_and(|t| !t.left.is_empty() || !t.right.is_empty())
    {
        lines.push((
            "Touch sensor".to_owned(),
            reading(&s.touch_functions, |w| {
                write_state(w, |v| touch_functions(*v))
            }),
        ));
    }
    if touch.is_some_and(|t| t.cycle) {
        lines.push((
            "Noise control cycle".to_owned(),
            reading(&s.nc_cycle, |w| write_state(w, |v| nc_cycle(*v))),
        ));
    }
    lines
}

fn settings_lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    if let Some(galaxy) = &s.galaxy {
        return crate::render_galaxy::lines(galaxy);
    }
    if let Some(pixel) = &s.pixel {
        return crate::render_pixel::lines(pixel);
    }
    if let Some(gfps) = &s.gfps {
        let mut lines = crate::render_gfps::lines(gfps);
        lines.extend(crate::render_jbl::over_fast_pair(s));
        return lines;
    }
    if let Some(bose) = &s.bose {
        return crate::render_bose::lines(bose, s.model);
    }
    if let Some(nothing) = &s.nothing {
        return crate::render_nothing::lines(nothing);
    }
    if let Some(soundcore) = &s.soundcore {
        return soundcore_lines(s, soundcore);
    }
    if let Some(oppo) = &s.oppo {
        if s.settings == dc_api::SettingsSupport::NotSupported {
            // A realme speaker: named, and nothing of it is read.
            let why = reading(&oppo.noise_control, |_| String::new());
            return vec![("Settings".to_owned(), why)];
        }
        let mut lines = crate::render_oppo::by_name(s);
        lines.extend(crate::render_oppo::lines(oppo));
        lines.extend(crate::render_oppo::not_tried(s));
        return lines;
    }
    if let Some(cambridge) = &s.cambridge {
        if s.settings == dc_api::SettingsSupport::NotSupported {
            // Another Melomania: named, and nothing of it is read.
            let why = reading(&cambridge.noise_control, |_| String::new());
            return vec![("Settings".to_owned(), why)];
        }
        return crate::render_cambridge::lines(cambridge);
    }
    if let Some(xiaomi) = &s.xiaomi {
        let mut lines = crate::render_xiaomi::lines(xiaomi);
        let not_tried = dc_api::xiaomi::model_of(s).and_then(dc_api::xiaomi::settings_not_tried);
        lines.extend(not_tried.map(|text| ("Changes".to_owned(), text)));
        return lines;
    }
    if let Some(sennheiser) = &s.sennheiser {
        return crate::render_sennheiser::lines(s, sennheiser);
    }
    if let Some(airpods) = &s.airpods {
        return crate::render_airpods::lines(airpods);
    }
    if let Some(edifier) = &s.edifier {
        return crate::render_edifier::lines(edifier);
    }
    if let Some(huawei) = &s.huawei {
        if s.settings == dc_api::SettingsSupport::NotSupported {
            // Known by name only: one line, not a list of guesses.
            let why = reading(&huawei.noise_control, |_| String::new());
            return vec![("Settings".to_owned(), why)];
        }
        let mut lines = crate::render_huawei::lines(huawei);
        let not_tried = dc_api::huawei::model_of(s).and_then(dc_api::huawei::settings_not_tried);
        lines.extend(not_tried.map(|text| ("Changes".to_owned(), text)));
        return lines;
    }
    if let Some(jabra) = &s.jabra {
        return crate::render_jabra::lines(s, jabra);
    }
    if let Some(vivo) = &s.vivo {
        return crate::render_vivo::lines(s, vivo);
    }
    if let Some(earbuds) = &s.earbuds {
        return crate::render_earbuds::lines(s, earbuds);
    }
    if let Some(jbl) = &s.jbl {
        let mut lines = crate::render_jbl::lines(jbl);
        lines.extend(dc_api::jbl::not_tried(s).map(|text| ("Note".to_owned(), text)));
        return lines;
    }
    sony_lines(s)
}

/// The settings of a Soundcore device.
fn soundcore_lines(
    s: &DeviceSnapshot,
    soundcore: &dc_api::soundcore::SoundcoreReadings,
) -> Vec<(String, String)> {
    if s.settings == dc_api::SettingsSupport::NotSupported {
        // Nothing is known of this model's settings: one line, not a list of guesses.
        let why = reading(&soundcore.ambient, |_| String::new());
        return vec![("Settings".to_owned(), why)];
    }
    let mut lines = crate::render_soundcore::lines(soundcore);
    let untried = dc_api::soundcore::SoundcoreOffer::of(s).and_then(|o| o.not_tried());
    lines.extend(untried.map(|text| ("Note".to_owned(), text)));
    lines
}

/// The settings of a Sony device, after its noise control and equalizer.
fn sony_lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let setting = |r: &Reading<WriteState<bool>>| reading(r, |w| write_state(w, |v| switch(*v)));
    lines.push(("Speak-to-chat".to_owned(), setting(&s.speak_to_chat)));
    let config = |show: fn(&SpeakToChatConfig) -> String| {
        reading(&s.speak_to_chat_config, |w| write_state(w, show))
    };
    lines.push((
        "Speak-to-chat sensitivity".to_owned(),
        config(|c| sensitivity(c.sensitivity)),
    ));
    lines.push((
        "Speak-to-chat duration".to_owned(),
        config(|c| duration(c.timeout)),
    ));
    lines.push(("DSEE".to_owned(), setting(&s.dsee)));
    lines.push((
        "Pause when taken off".to_owned(),
        setting(&s.pause_when_taken_off),
    ));
    lines.push((
        "Auto power off".to_owned(),
        reading(&s.auto_power_off, |w| {
            write_state(w, |v| auto_power_off(*v))
        }),
    ));
    lines.push((
        "Voice notifications".to_owned(),
        setting(&s.voice_notifications),
    ));
    lines.push((
        "Paired devices".to_owned(),
        reading(&s.paired_hosts, |h| paired_hosts(h)),
    ));
    lines.extend(touch_lines(s));
    lines.extend(crate::listed::lines(s));
    lines
}

/// The status block's value lines, as (label, text). The labels are stable, so `watch` can
/// print only the lines that changed.
pub(crate) fn status_lines(s: &DeviceSnapshot) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    // Why a part has no reading in the snapshot.
    let not_read = || match s.link {
        LinkState::Connected { .. } => NOT_READ_YET.to_owned(),
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => ReadError::NotConnected.to_string(),
    };
    if s.parts.is_empty() && s.battery.is_empty() {
        let why = match s.link {
            LinkState::Connected { .. } if !s.identified => NOT_IDENTIFIED_YET.to_owned(),
            // OPPO-family earbuds name their model themselves: until they do, it is not known.
            LinkState::Connected { .. } => match s.oppo.as_ref().map(|o| &o.noise_control) {
                Some(Reading::Error(why)) => why.to_string(),
                // Recognised, and nothing of it is read (a realme speaker).
                Some(Reading::Unsupported { reason })
                    if s.settings == dc_api::SettingsSupport::NotSupported =>
                {
                    reason.clone()
                }
                None if s.model.is_some() => not_read(),
                Some(Reading::Value { .. } | Reading::Unsupported { .. }) | None => {
                    ReadError::ModelNotRecognised.to_string()
                }
            },
            LinkState::Connecting
            | LinkState::Reconnecting { .. }
            | LinkState::Lost { .. }
            | LinkState::NotConnected { .. } => not_read(),
        };
        lines.push(("Battery".to_owned(), format!("—  {why}")));
    }
    // Every part of the model, in the model's order, then any other part read.
    for p in s.parts {
        let text = match s.battery.iter().find(|b| b.part == *p) {
            Some(b) => reading(&b.reading, |v| battery(*v)),
            None => format!("—  {}", not_read()),
        };
        lines.push((part(*p).to_owned(), text));
    }
    for PartReading {
        part: p,
        reading: r,
    } in s.battery.iter().filter(|b| !s.parts.contains(&b.part))
    {
        lines.push((part(*p).to_owned(), reading(r, |b| battery(*b))));
    }
    if sony_only(s) {
        let nc =
            |show: fn(&NcAsmSetting) -> String| reading(&s.listening, |w| write_state(w, show));
        lines.push(("Listening mode".to_owned(), nc(|v| mode(v.mode).to_owned())));
        lines.push((
            "Ambient level".to_owned(),
            nc(|v| format!("{} of 20", v.ambient_level)),
        ));
        lines.push((
            "Focus on voice".to_owned(),
            nc(|v| on_off(v.focus_on_voice).to_owned()),
        ));
        lines.push((
            "Equalizer".to_owned(),
            match &s.ten_band_equalizer {
                Some(ten) => reading(ten, |w| write_state(w, |e| ten_band_equalizer(*e))),
                None => reading(&s.equalizer, |w| write_state(w, |e| equalizer(*e))),
            },
        ));
    }
    lines.push((
        "Firmware".to_owned(),
        reading(&s.firmware, |f| printable(f)),
    ));
    lines.extend(settings_lines(s));
    lines
}

/// Whether the device has the Sony noise control and equalizer lines: every other family has lines
/// of its own, which come with `settings_lines`.
fn sony_only(s: &DeviceSnapshot) -> bool {
    s.galaxy.is_none()
        && s.nothing.is_none()
        && s.soundcore.is_none()
        && s.bose.is_none()
        && s.gfps.is_none()
        && s.pixel.is_none()
        && s.oppo.is_none()
        && s.cambridge.is_none()
        && s.xiaomi.is_none()
        && s.sennheiser.is_none()
        && s.airpods.is_none()
        && s.edifier.is_none()
        && s.vivo.is_none()
        && s.earbuds.is_none()
        && s.huawei.is_none()
        && s.jbl.is_none()
        && s.jabra.is_none()
}

/// `  Label                      text`
pub(crate) fn value_line(label: &str, text: &str) -> String {
    format!("  {label:<26} {text}")
}

/// `text` with every control character replaced, for a name that came from the air (rule D5):
/// a line break or an escape sequence in a name cannot start a line of its own or draw over one.
pub(crate) fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}

/// The device as messages name it: its name, or its short id.
pub(crate) fn name(s: &DeviceSnapshot) -> String {
    s.name
        .as_deref()
        .map_or_else(|| format!("device {}", s.id.short()), printable)
}

/// The device and its model, as messages name them: "Studio Cans (WH-1000XM4)".
pub(crate) fn device(s: &DeviceSnapshot) -> String {
    format!("{} ({})", name(s), model(s))
}

/// The model as messages name it. An OPPO-family table name carries no brand, so the brand the
/// earbuds were recognised as goes in front ("Realme Buds Air 7").
pub(crate) fn model(s: &DeviceSnapshot) -> String {
    let model = model_text(s, "model not recognised");
    if s.oppo.is_none() {
        return model.to_owned();
    }
    match s.brand {
        Some(Brand::OnePlus) => format!("OnePlus {model}"),
        Some(Brand::Realme) => format!("Realme {model}"),
        Some(Brand::Oppo) => format!("OPPO {model}"),
        Some(Brand::Dizo) => format!("DIZO {model}"),
        Some(
            Brand::Sony
            | Brand::Samsung
            | Brand::Google
            | Brand::Nothing
            | Brand::Soundcore
            | Brand::Bose
            | Brand::CambridgeAudio
            | Brand::Xiaomi
            | Brand::Sennheiser
            | Brand::Apple
            | Brand::Edifier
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
            | Brand::Jabra,
        )
        | None => model.to_owned(),
    }
}

pub(crate) fn header(s: &DeviceSnapshot) -> String {
    format!("{}, id {}: {}", device(s), s.id.short(), link_of(s))
}

/// `dcx list`: short id, name, model, link.
pub(crate) fn list_line(s: &DeviceSnapshot) -> String {
    format!(
        "{}  {:<20}  {:<16}  {}",
        s.id.short(),
        s.name
            .as_deref()
            .map_or_else(|| "(no name)".to_owned(), printable),
        s.model
            .map_or_else(|| model_text(s, "not recognised").to_owned(), |_| model(s)),
        link_of(s)
    )
}

/// What to do about a device that refuses the connection (design/mock/NOTES.md "Why a connected
/// device cannot be read", approved 2026-12-21). A command ends here, so it promises no retry.
pub(crate) fn refused(s: &DeviceSnapshot) -> String {
    format!(
        "{} refused the connection. Another phone or computer may be using its controls. If so, \
         close the headphone app there, or disconnect the device from it, and try again.",
        device(s)
    )
}

/// What to do about a busy control channel. A Galaxy or Pixel session has its own copy
/// (provenance: owner-approved copy, 2026-11-30, applied to Pixel by plan call 12): it must not
/// tell the user to stop `sonyd`.
pub(crate) fn busy(s: &DeviceSnapshot) -> String {
    let earbuds = s
        .galaxy
        .as_ref()
        .map(drop)
        .or(s.soundcore.as_ref().map(drop))
        .or(s.pixel.as_ref().map(drop))
        .or(s.oppo.as_ref().map(drop))
        .or(s.cambridge.as_ref().map(drop))
        .or(s.xiaomi.as_ref().map(drop))
        .or(s.sennheiser.as_ref().map(drop))
        .or(s.airpods.as_ref().map(drop))
        .or(s.edifier.as_ref().map(drop))
        .or(s.vivo.as_ref().map(drop))
        .or(s.earbuds.as_ref().map(drop))
        .or(s.huawei.as_ref().map(drop))
        .or(s.jbl.as_ref().filter(|_| s.gfps.is_none()).map(drop))
        .or(s.jabra.as_ref().map(drop));
    match (earbuds, &s.nothing) {
        (Some(()), _) => {
            let what = match s.class {
                Some(dc_core::DeviceClass::Headphones) => "headphones'",
                Some(dc_core::DeviceClass::Other) => "device's",
                Some(_) | None => "earbuds'",
            };
            format!("Another app is using the {what} control channel; close it and try again")
        }
        (None, Some(_)) => format!(
            "Another app is using the control channel of {}. Close it and try again.",
            device(s)
        ),
        // provenance: plan wording for Fast Pair (same shape as Galaxy's, no `sonyd`)
        (None, None) if s.gfps.is_some() => {
            "Another app is using the device's control channel; close it and try again".to_owned()
        }
        (None, None) => format!(
            "Another app is using the control channel of {}. Close it (for example: systemctl \
             --user stop sonyd) and try again.",
            device(s)
        ),
    }
}

#[cfg(test)]
mod tests {
    use dc_core::{DeviceClass, DeviceId, Percent};

    use super::*;

    fn snapshot() -> DeviceSnapshot {
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes([0xab; 16]),
            Some("Studio Cans".to_owned()),
            Some("WH-1000XM4"),
            Some(DeviceClass::Headphones),
        )
    }

    fn unread_soundcore() -> dc_api::soundcore::SoundcoreReadings {
        fn unread<T>() -> Reading<T> {
            Reading::Error(dc_core::ReadError::ControlChannelBusy)
        }
        dc_api::soundcore::SoundcoreReadings {
            ambient: unread(),
            nc_mode: unread(),
            manual_level: unread(),
            manual_level_max: None,
            adaptive_level: unread(),
            transparency: unread(),
            transport: unread(),
            wind_noise: unread(),
            environment_detection: unread(),
            equalizer: unread(),
            gestures: vec![],
            cycle: unread(),
            flags: vec![],
            auto_power_off: unread(),
            immersive: unread(),
            volume_limit: unread(),
            ldac: unread(),
            multipoint: unread(),
            hosts: unread(),
            reported_off: dc_api::soundcore::ReportedOff::default(),
        }
    }

    // our rule A2, and the words of `dc-api`: said for a model whose changes nobody was seen to try, and for no other
    #[test]
    fn a_change_that_nobody_tried_has_a_note() {
        let note = |s: &DeviceSnapshot| {
            let lines = settings_lines(s);
            lines.into_iter().find(|(label, _)| label == "Note")
        };
        for (model, untried) in [
            ("Liberty 3 Pro", true),
            ("V20i", true),
            ("Liberty 5", false),
        ] {
            let mut s = snapshot();
            s.brand = Some(dc_core::Brand::Soundcore);
            s.model = Some(model);
            s.settings = dc_api::SettingsSupport::CliOnly;
            s.soundcore = Some(Box::new(unread_soundcore()));
            let told = note(&s).map(|(_, text)| text);
            assert_eq!(told.is_some(), untried, "{model}");
            assert!(told.is_none_or(|t| t.contains("nobody has tried")));
        }
    }

    // derived-doc: the review of the Soundcore headphones (M2, 2026-12-18): headphones are not earbuds.
    #[test]
    fn a_busy_soundcore_device_is_called_what_it_is() {
        let mut s = snapshot();
        s.soundcore = Some(Box::new(unread_soundcore()));
        for (class, what) in [
            (DeviceClass::Headphones, "headphones"),
            (DeviceClass::Earbuds, "earbuds"),
        ] {
            s.class = Some(class);
            assert_eq!(
                busy(&s),
                format!("Another app is using the {what}' control channel; close it and try again")
            );
        }
    }

    // provenance: derived-doc docs/xiaomi-id-audit.md "Opened since 2026-12-25": nobody is known to have
    // tried touch and hold on the Redmi Buds 8, and somebody to have tried everything on the Buds 8 Active.
    #[test]
    fn xiaomi_earbuds_say_what_nobody_tried() {
        let said = |model| {
            let mut s = snapshot();
            s.model = Some(model);
            s.xiaomi = Some(dc_api::xiaomi::XiaomiReadings {
                noise_control: Reading::Error(dc_core::ReadError::NoReply),
                noise_level: Reading::Error(dc_core::ReadError::NoReply),
                auto_noise: Reading::Error(dc_core::ReadError::NoReply),
                auto_answer: Reading::Error(dc_core::ReadError::NoReply),
                eq_preset: Reading::Error(dc_core::ReadError::NoReply),
                low_latency: Reading::Error(dc_core::ReadError::NoReply),
                gestures: Reading::Error(dc_core::ReadError::NoReply),
            });
            settings_lines(&s)
                .into_iter()
                .find(|(label, _)| label == "Changes")
                .map(|(_, text)| text)
        };
        assert_eq!(
            said("Redmi Buds 8").as_deref(),
            Some(
                "As far as we know, nobody has tried these changes on this model yet: touch and \
                 hold, auto answer, noise cancelling level. They come from Xiaomi's own list for this model. A change counts only when the \
                 earbuds confirm it."
            )
        );
        assert_eq!(said("Redmi Buds 8 Active"), None);
    }

    // A connected device that stopped answering reads "not responding" with its last frame time,
    // and its battery reads stale (rules A1, A2); an answering one reads as connected.
    // derived-doc: the owner's brief for the reconnect check (60 s silence, 5 s reply wait) and his
    // 2026-12-01 "Yes, change it" (design/mock/NOTES.md): "not responding", not "reconnecting".
    #[test]
    fn a_silent_device_reads_not_responding_and_its_values_stale() {
        let at = Timestamp::from_millis(1_000);
        let mut s = snapshot();
        s.link = LinkState::Connected { since: at };
        s.battery = vec![PartReading {
            part: Part::Left,
            reading: Reading::Value {
                value: Battery {
                    percent: Percent::new(40).unwrap(),
                    charging: Some(true),
                },
                freshness: Freshness::Live { received_at: at },
            },
        }];
        assert!(
            link_of(&s).starts_with("connected since"),
            "{}",
            link_of(&s)
        );
        s.silence = Silence::Silent { last_frame: at };
        let shown = s.shown();
        assert_eq!(
            link_of(&shown),
            format!("not responding (no reply since {})", clock_time(at))
        );
        assert!(header(&shown).contains("not responding (no reply since"));
        assert!(list_line(&shown).contains("not responding (no reply since"));
        let lines = status_lines(&shown);
        let battery = lines.iter().find(|(l, _)| l == "Battery, left");
        let text = battery.map_or_default(|(_, t)| t.as_str());
        assert!(text.contains("stale since"), "{lines:?}");
        assert!(!text.contains("live"), "{lines:?}");
    }

    // The touch controls are listed only for a model that has them (dc-api's table, from
    // BudsLink cfg/WF-1000XM5.js and cfg/WH-1000XM5.js, c7d169b); the values are synthetic.
    #[test]
    fn touch_controls_are_listed_only_for_a_model_with_them() {
        let label = |lines: &[(String, String)], l: &str| {
            lines.iter().find(|(x, _)| x == l).map(|(_, t)| t.clone())
        };
        let lines = status_lines(&connected(snapshot()));
        assert_eq!(label(&lines, "Touch sensor"), None);
        assert_eq!(label(&lines, "Noise control cycle"), None);
        let mut wf = connected(snapshot());
        wf.model = Some("WF-1000XM5");
        wf.touch_functions = Reading::Value {
            value: WriteState::Confirmed(TouchFunctions {
                left: TouchFunction::NoiseControlQuickAccess,
                right: TouchFunction::Unknown(0x45),
            }),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(0),
            },
        };
        let lines = status_lines(&wf);
        let text = label(&lines, "Touch sensor").unwrap_or_default();
        assert!(
            text.starts_with("Left Noise control and Quick Access, right unrecognised value 0x45"),
            "{text}"
        );
        assert_eq!(label(&lines, "Noise control cycle"), None);
        let mut xm5 = connected(snapshot());
        xm5.model = Some("WH-1000XM5");
        xm5.nc_cycle = Reading::Unsupported {
            reason: "the device lists no noise control cycle".to_owned(),
        };
        let lines = status_lines(&xm5);
        assert_eq!(label(&lines, "Touch sensor"), None);
        let text = label(&lines, "Noise control cycle").unwrap_or_default();
        assert!(
            text.contains("the device lists no noise control cycle"),
            "{text}"
        );
    }

    #[test]
    fn unknown_battery_is_a_dash_never_zero() {
        let lines = status_lines(&snapshot());
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  the device is not connected".to_owned()
            ))
        );
        assert!(lines.iter().all(|(_, t)| !t.contains('%')), "{lines:?}");
    }

    #[test]
    fn stale_values_say_stale() {
        let mut s = snapshot();
        s.battery = vec![PartReading {
            part: Part::Left,
            reading: Reading::Value {
                value: Battery {
                    percent: Percent::new(40).unwrap(),
                    charging: Some(true),
                },
                freshness: Freshness::Stale {
                    since: Timestamp::from_millis(0),
                },
            },
        }];
        let lines = status_lines(&s);
        let (label, text) = lines.first().unwrap();
        assert_eq!(label, "Battery, left");
        assert!(text.starts_with("40% (charging)  stale since "), "{text}");
    }

    #[test]
    fn pending_and_not_confirmed_show_the_confirmed_value_first() {
        let nc = NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            focus_on_voice: false,
            ambient_level: 0,
        };
        let ambient = NcAsmSetting {
            mode: ListeningMode::Ambient,
            focus_on_voice: true,
            ambient_level: 12,
        };
        let pending = WriteState::Pending {
            requested: ambient,
            last_confirmed: nc,
            since: Timestamp::from_millis(0),
        };
        assert_eq!(
            write_state(&pending, |v| listening(*v)),
            "Noise Cancelling (change to Ambient Sound, level 12, focus on voice on waiting for the device)"
        );
        let not = WriteState::NotConfirmed {
            requested: ambient,
            last_confirmed: nc,
        };
        assert!(write_state(&not, |v| listening(*v)).starts_with("Noise Cancelling (change to"));
    }

    #[test]
    fn equalizer_bands_are_signed() {
        let e = Equalizer {
            preset: EqPreset::Unknown(0x33),
            bands: [0, 2, -3, 10, -10, 1],
        };
        assert_eq!(
            equalizer(e),
            "unknown preset 0x33, bands 0 +2 -3 +10 -10 +1"
        );
    }

    // provenance: observed, the Soft preset of a LinkBuds Clip (mos9527
    // tests/WF-LC900-2.0.3-equalizer, 6d6296ad); the wording is ours.
    #[test]
    fn ten_band_equalizer_names_its_preset_and_signs_its_bands() {
        let e = TenBandEqualizer {
            preset: TenBandPreset::Soft,
            bands: [-3, -2, -1, 1, 1, 1, 0, 0, -2, -3],
        };
        assert_eq!(
            ten_band_equalizer(e),
            "Soft, bands -3 -2 -1 +1 +1 +1 0 0 -2 -3"
        );
    }

    fn connected(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(0),
        };
        s
    }

    // our rule A1 (specified behaviour, not an upstream value): every part of the model has a
    // line, a part not read yet says so, and a part the device did not report says that
    #[test]
    fn every_model_part_is_listed_even_before_it_is_read() {
        let mut s = connected(snapshot());
        s.parts = &[Part::Left, Part::Right, Part::Case];
        s.battery = vec![
            PartReading {
                part: Part::Left,
                reading: Reading::Error(ReadError::NotReported),
            },
            PartReading {
                part: Part::Right,
                reading: Reading::Value {
                    value: Battery {
                        percent: Percent::new(70).unwrap(),
                        charging: Some(false),
                    },
                    freshness: Freshness::Snapshot {
                        read_at: Timestamp::from_millis(0),
                    },
                },
            },
        ];
        let lines = status_lines(&s);
        let battery: Vec<(&str, &str)> = lines
            .iter()
            .take(3)
            .map(|(l, t)| (l.as_str(), t.as_str()))
            .collect();
        assert_eq!(
            battery[0],
            ("Battery, left", "—  the device did not report this part")
        );
        assert_eq!(battery[1].0, "Battery, right");
        assert!(battery[1].1.starts_with("70%  read "), "{}", battery[1].1);
        assert_eq!(battery[2], ("Battery, case", "—  not read yet"));
        assert_eq!(
            lines
                .iter()
                .filter(|(l, _)| l.starts_with("Battery"))
                .count(),
            3
        );
    }

    // our rule A1 (specified behaviour): a connected device of an unknown model has no battery
    // to read, and says why, not "not read yet"
    #[test]
    fn a_connected_unrecognised_device_says_its_model_is_not_recognised() {
        let mut s = connected(snapshot());
        s.model = None;
        let lines = status_lines(&s);
        assert_eq!(
            lines.first(),
            Some(&(
                "Battery".to_owned(),
                "—  this device's model is not recognised".to_owned()
            ))
        );
    }

    // our rule A1 (specified behaviour), M3 review I3: a device the OS has not identified yet says
    // so, in every place a recognised model would be, and is not called "not recognised"
    #[test]
    fn a_device_not_identified_yet_says_so() {
        let mut s = connected(snapshot());
        s.model = None;
        s.identified = false;
        assert_eq!(device(&s), "Studio Cans (not identified yet)");
        assert!(list_line(&s).contains("not identified yet"));
        assert!(!list_line(&s).contains("not recognised"));
        assert_eq!(
            status_lines(&s).first(),
            Some(&("Battery".to_owned(), "—  not identified yet".to_owned()))
        );
    }

    #[test]
    fn a_device_without_name_or_model_is_named_by_id() {
        let mut s = snapshot();
        s.name = None;
        s.model = None;
        assert_eq!(device(&s), "device abababab (model not recognised)");
    }

    // our rule A1 (specified behaviour): a code the device sent that this version does not know
    // is shown as such, never as a nearby value
    #[test]
    fn unknown_codes_are_unrecognised_values() {
        assert_eq!(
            sensitivity(Speak2ChatSensitivity::Unknown(0x07)),
            "unrecognised value 0x07"
        );
        assert_eq!(
            duration(Speak2ChatTimeout::Unknown(0xa0)),
            "unrecognised value 0xa0"
        );
        assert_eq!(
            auto_power_off(AutoPowerOff::After(PowerOffTime::Unknown(0x0c))),
            "unrecognised value 0x0c"
        );
    }

    #[test]
    fn setting_values_read_as_the_brief_words_them() {
        assert_eq!(switch(true), "On");
        assert_eq!(auto_power_off(AutoPowerOff::Off), "Off");
        assert_eq!(auto_power_off(AutoPowerOff::WhenTakenOff), "When taken off");
        assert_eq!(
            auto_power_off(AutoPowerOff::After(PowerOffTime::Hour1)),
            "After 1 hour"
        );
        assert_eq!(
            auto_power_off(AutoPowerOff::After(PowerOffTime::Hour3)),
            "After 3 hours"
        );
        assert_eq!(duration(Speak2ChatTimeout::Off), "Off");
    }

    #[test]
    fn only_connected_hosts_are_listed_and_the_playing_one_is_marked() {
        let host = |name: &str, connected, playing| PairedHost {
            name: name.to_owned(),
            connected,
            playing,
        };
        assert_eq!(paired_hosts(&[]), "none connected");
        assert_eq!(
            paired_hosts(&[host("Desk Laptop", false, false)]),
            "none connected"
        );
        assert_eq!(
            paired_hosts(&[
                host("Desk Laptop", true, true),
                host("Old Tablet", false, false),
                host("Pocket Phone", true, false),
            ]),
            "Desk Laptop (playing), Pocket Phone"
        );
    }

    // Rule D5: text from a device is untrusted. The input is made up, with an escape sequence and a
    // line break; U+FFFD is `printable`'s own replacement (its doc comment).
    #[test]
    fn text_from_a_device_cannot_control_the_terminal() {
        let evil = "Desk\u{1b}[2J\nLaptop";
        let shown = "Desk\u{fffd}[2J\u{fffd}Laptop";
        let host = |playing| PairedHost {
            name: evil.to_owned(),
            connected: true,
            playing,
        };
        assert_eq!(paired_hosts(&[host(false)]), shown);
        assert_eq!(paired_hosts(&[host(true)]), format!("{shown} (playing)"));

        let mut s = snapshot();
        s.name = Some(evil.to_owned());
        s.firmware = Reading::Value {
            value: evil.to_owned(),
            freshness: Freshness::Live {
                received_at: dc_core::Timestamp::from_millis(1),
            },
        };
        assert!(list_line(&s).contains(shown));
        let lines = status_lines(&s);
        assert!(
            lines
                .iter()
                .any(|(l, t)| l == "Firmware" && t.contains(shown))
        );
        assert!(lines.iter().all(|(_, t)| !t.contains(char::is_control)));
    }

    #[test]
    fn a_disconnected_device_shows_no_setting_as_a_value() {
        let lines = status_lines(&snapshot());
        for label in ["Speak-to-chat", "DSEE", "Auto power off", "Paired devices"] {
            let (_, text) = lines.iter().find(|(l, _)| l == label).unwrap();
            assert_eq!(text, "—  the device is not connected", "{label}");
        }
    }

    #[test]
    fn family_label_shows_before_connect() {
        let mut s = snapshot();
        s.model = Some(dc_api::oppo::FAMILY_LABEL);
        assert_eq!(
            device(&s),
            "Studio Cans (OPPO, OnePlus, Realme or DIZO earbuds)"
        );
    }
}
