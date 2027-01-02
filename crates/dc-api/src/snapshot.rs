//! What a front end sees of a device: one snapshot with every reading and its freshness.

use std::collections::BTreeMap;
use std::fmt;

pub use crate::gfps_snapshot::{AncState, GfpsReadings, GfpsSetting};
use crate::pixel_snapshot::{PixelReadings, PixelSetting};
use dc_core::constants::Constants;
use serde::de::{Deserialize, Deserializer, Error as _};

use crate::session::galaxy::{Stale, StaleKeepingWrites, visit_galaxy};
use dc_core::{
    Battery, Brand, DeviceClass, DeviceId, LinkState, Part, PartReading, ReadError, Reading,
    Timestamp, WriteState,
};

use crate::bose_snapshot::{BoseReadings, BoseSetting};
pub use crate::galaxy_snapshot::{
    AmbientCustom, ConversationTimeout, CycleSet, GalaxyEq, GalaxyReadings, GalaxySetting,
    NoiseControl, NoiseCycle, TouchAction, TouchHold, WearState,
};
use dc_protocol::model::SonyCaps;
pub use dc_protocol::model::{NcCycle, TouchFunction};
pub use dc_protocol::sony::listed::Listed;
pub use dc_protocol::sony::v1::{
    AutoPowerOff, EqPreset, ListeningMode, NcAsmSetting, PowerOffTime, Speak2ChatSensitivity,
    Speak2ChatTimeout, SpeakToChatConfig,
};
pub use dc_protocol::sony::v2::TenBandPreset;
pub use dc_protocol::sony::v2::TouchChoices;

/// Equalizer state: the preset and its six band gains (each -10 to 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Equalizer {
    /// The selected preset.
    pub preset: EqPreset,
    /// Band gains, -10 to 10.
    pub bands: [i8; 6],
}

/// The state of a ten-band equalizer (Sony protocol v2): the preset and its ten band gains, each
/// -6 to 6, at 31, 63, 125, 250 and 500 Hz and 1, 2, 4, 8 and 16 kHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TenBandEqualizer {
    /// The selected preset.
    pub preset: TenBandPreset,
    /// Band gains, -6 to 6, lowest frequency first.
    pub bands: [i8; 10],
}

/// What each earbud's touch sensor does (Sony protocol v2). The device sets both in one message,
/// so they are read and written together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TouchFunctions {
    /// The left earbud's function.
    pub left: TouchFunction,
    /// The right earbud's function.
    pub right: TouchFunction,
}

/// One host (phone, laptop) the device is paired with, as the device lists it.
///
/// The Bluetooth address the device reports is deliberately not kept: it is not needed to show
/// the list and must not reach a log or a front end. The name is personal too, so [`fmt::Debug`]
/// prints only whether the host is connected and playing.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PairedHost {
    /// The name the device shows for the host.
    pub name: String,
    /// Whether the host is connected to the device now.
    pub connected: bool,
    /// Whether this host is the one playing audio to the device.
    pub playing: bool,
}

impl fmt::Debug for PairedHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairedHost")
            .field("name", &"<redacted>")
            .field("connected", &self.connected)
            .field("playing", &self.playing)
            .finish()
    }
}

/// What a front end can do with a device's settings through dc-api today. The device manager
/// sets it from the model's family; a front end draws a control only where the answer is
/// [`SettingsSupport::Full`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SettingsSupport {
    /// The settings can be read and written (Sony protocol v1), or the device has none to draw
    /// (a model that is not recognised).
    Full,
    /// A model with a session whose settings the `dcx` CLI reads, writes and confirms, and that the
    /// app's generic (Sony protocol v1) pages must not draw. Some of them have pages of their own in
    /// the app: every Galaxy Buds model, some OPPO-family models, and the touch controls of Sony
    /// protocol v2. For the rest a front end draws the readings and no control.
    CliOnly,
    /// A model whose session reads its battery and firmware and has no setting to change yet, in the
    /// app or the CLI (four of the Bose models, a Fast Pair device that has not reported noise
    /// control, and a Soundcore model with no confirmed set command).
    ReadingsOnly,
    /// A model that is recognised but has no session: nothing reads or sets it yet. No Galaxy
    /// model is this any more.
    NotSupported,
}

/// Whether a connected device has answered recently. The session sets it; see
/// `session::watchdog` for the timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Silence {
    /// The device sent a frame within the last 60 s, or has not been silent long enough to ask,
    /// or answered the one status request that followed the silence.
    Answering,
    /// The device sent nothing for 60 s, was asked its normal status once, and did not answer
    /// within 5 s. The link is still open, but nothing it showed is known to be current: front
    /// ends draw "Not responding…" over the readings (rules A1, A2). Any frame clears it.
    Silent {
        /// When the last frame arrived. The readings are no newer than this.
        last_frame: Timestamp,
    },
}

/// What puts a device in the lists of devices.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ListedBy {
    /// Its model, once it is recognised: an unrecognised device is in no list.
    #[default]
    Model,
    /// Its paired Bluetooth name is one this app tries a model by, so it is listed whether or not
    /// a state of its own has named the model. The name claims nothing else: no model, battery or
    /// setting (rule A1).
    Name,
}

/// Everything known about one device, as of the moment it was published.
///
/// Every reading carries its freshness or a typed reason it has none (rules A1, A2). A setting
/// that can be changed is a [`WriteState`]: the value shown is always the last one the device
/// confirmed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeviceSnapshot {
    /// Stable device id.
    pub id: DeviceId,
    /// The device's name, if the OS reports one.
    pub name: Option<String>,
    /// The matched model name, if recognised.
    #[serde(deserialize_with = "dc_core::constants::optional_text")]
    pub model: Option<dc_core::constants::Text>,
    /// Whether the OS has read the facts that identify the device. `false` means the model is
    /// unknown because it is unread, not because the device is unsupported: it is listed as "not
    /// identified yet" until the OS reads them (rule A1). Always `true` on a device whose model
    /// is recognised.
    pub identified: bool,
    /// What puts it in the lists of devices before a model is recognised.
    #[serde(default)]
    pub listed_by: ListedBy,
    /// Kind of device, if recognised.
    pub class: Option<DeviceClass>,
    /// The maker, if the model is recognised.
    pub brand: Option<Brand>,
    /// The listening modes the model has, in the model's order. Empty when the model is not
    /// recognised or its listening control is not ported. On Sony protocol v2 the device's own
    /// function list decides, so it is empty until that list was read, and stays empty for a type
    /// this app reads and does not write, or a firmware that does not carry a change out
    /// (`crate::sony::refuses_listening`). The mode last read is
    /// [`DeviceSnapshot::listening`]; this is the set a front end may offer.
    #[serde(deserialize_with = "listening_modes")]
    pub listening_modes: &'static [ListeningMode],
    /// Where the connection stands.
    pub link: LinkState,
    /// Whether the open link is answering. Always [`Silence::Answering`] unless `link` is
    /// connected. Front ends draw a silent link through [`DeviceSnapshot::shown`].
    pub silence: Silence,
    /// Whether the session on this link still waits for a first reading: a reading that is
    /// [`ReadError::NotReadYet`] may still come, however long the link has been up, so a front end
    /// must not say the device did not answer. The session sets it when the link comes up and
    /// clears it when its last first read was answered or given up. Always `false` with no session.
    pub awaiting_first_read: bool,
    /// The battery parts the model reports (left, right, case, or the single battery), in the
    /// model's order. Empty when the model is not recognised. A front end lists every one of
    /// them: a part missing from [`DeviceSnapshot::battery`] has not been read on this link yet.
    #[serde(deserialize_with = "parts")]
    pub parts: &'static [Part],
    /// Battery per part, in the model's part order. A part appears once it has been read.
    pub battery: Vec<PartReading<Battery>>,
    /// Noise control / ambient sound.
    pub listening: Reading<WriteState<NcAsmSetting>>,
    /// Equalizer.
    pub equalizer: Reading<WriteState<Equalizer>>,
    /// The ten-band equalizer of the Sony models that have one; `None` on every other device. On
    /// such a model [`DeviceSnapshot::equalizer`] is `Unsupported`.
    #[serde(default)]
    pub ten_band_equalizer: Option<Reading<WriteState<TenBandEqualizer>>>,
    /// Firmware version.
    pub firmware: Reading<String>,
    /// Speak-to-chat on or off.
    pub speak_to_chat: Reading<WriteState<bool>>,
    /// Speak-to-chat sensitivity and timeout.
    pub speak_to_chat_config: Reading<WriteState<SpeakToChatConfig>>,
    /// DSEE (audio upsampling) on or off.
    pub dsee: Reading<WriteState<bool>>,
    /// Pause playback when the device is taken off, on or off.
    pub pause_when_taken_off: Reading<WriteState<bool>>,
    /// Automatic power off.
    pub auto_power_off: Reading<WriteState<AutoPowerOff>>,
    /// Voice notifications on or off.
    pub voice_notifications: Reading<WriteState<bool>>,
    /// The hosts the device is paired with, in the order it lists them.
    pub paired_hosts: Reading<Vec<PairedHost>>,
    /// What each earbud's touch sensor does (Sony protocol v2). The functions a model offers are
    /// [`crate::touch_controls`].
    pub touch_functions: Reading<WriteState<TouchFunctions>>,
    /// Which functions each earbud can have, once a Sony protocol v2 device has listed them; else the model table decides.
    #[serde(default)]
    pub touch_choices: Option<TouchChoices>,
    /// The modes the noise control steps through (Sony protocol v2).
    pub nc_cycle: Reading<WriteState<NcCycle>>,
    /// The settings a Sony protocol v2 device lists itself, with their values as [`crate::sony::listed_choices`] names them.
    /// Empty on every other device, and until the device has said what it has.
    #[serde(default)]
    pub listed: BTreeMap<Listed, Reading<WriteState<u8>>>,
    /// The device has settings it has not named yet, so [`Self::listed`] may still get more.
    #[serde(default)]
    pub listed_unnamed: bool,
    /// The readings only Galaxy Buds have; `None` on every other device. On a Galaxy device the
    /// battery, parts and firmware are in the generic fields above and every Sony-only field is
    /// `Unsupported`.
    pub galaxy: Option<Box<GalaxyReadings>>,
    /// The readings only Pixel Buds have; `None` on every other device. On a Pixel device the
    /// battery, parts and firmware are in the generic fields above and every Sony-only field is
    /// `Unsupported`.
    pub pixel: Option<Box<PixelReadings>>,
    /// The readings only Nothing and CMF devices have; `None` on every other device. On such a
    /// device the battery, parts and firmware are in the generic fields above and every Sony-only
    /// field is `Unsupported`.
    pub nothing: Option<Box<crate::nothing::NothingReadings>>,
    /// The readings only Soundcore earbuds have; `None` on every other device. On a Soundcore
    /// device the battery, parts and firmware are in the generic fields above and every
    /// Sony-only field is `Unsupported`.
    pub soundcore: Option<Box<crate::soundcore::SoundcoreReadings>>,
    /// The readings only Bose devices have; `None` on every other device. On a Bose device the
    /// battery, parts and firmware are in the generic fields above and every Sony-only field is
    /// `Unsupported`.
    pub bose: Option<Box<BoseReadings>>,
    /// The readings only Google Fast Pair devices have; `None` on every other device. On a Fast
    /// Pair device the battery, parts, class and firmware are in the generic fields above and
    /// every Sony-only field is `Unsupported`.
    pub gfps: Option<GfpsReadings>,
    /// The readings only OPPO-family earbuds have (`OnePlus`, Realme); `None` on every other
    /// device. On such a device the battery, parts and firmware are in the generic fields above
    /// and every Sony-only field is `Unsupported`.
    pub oppo: Option<Box<crate::oppo::OppoReadings>>,
    /// The readings only Cambridge Audio earbuds have; `None` on every other device. On such a
    /// device the battery and parts are in the generic fields above, and the firmware and every
    /// Sony-only field are `Unsupported`.
    pub cambridge: Option<crate::cambridge::CambridgeReadings>,
    /// The readings only Xiaomi and Redmi earbuds have; `None` on every other device. On such a
    /// device the battery, parts and firmware are in the generic fields above and every Sony-only
    /// field is `Unsupported`.
    pub xiaomi: Option<crate::xiaomi::XiaomiReadings>,
    /// The readings only Sennheiser devices have; `None` on every other device. On such a device
    /// the battery and parts are in the generic fields above, and the firmware and every Sony-only
    /// field are `Unsupported`.
    pub sennheiser: Option<Box<crate::sennheiser::SennheiserReadings>>,
    /// The readings only AirPods and Beats have; `None` on every other device. On such a device
    /// the battery and parts are in the generic fields above, and the firmware and every Sony-only
    /// field are `Unsupported`.
    pub airpods: Option<crate::airpods::AirpodsReadings>,
    /// The readings only Edifier earbuds have; `None` on every other device. On such a device the
    /// batteries and firmware are in the generic fields above, and every Sony-only field is
    /// `Unsupported`.
    pub edifier: Option<crate::edifier::EdifierReadings>,
    /// The readings only vivo and iQOO earbuds have; `None` on every other device. On such a device
    /// the batteries and firmware are in the generic fields above, and every Sony-only field is
    /// `Unsupported`.
    pub vivo: Option<crate::vivo::VivoReadings>,
    /// The settings of the devices in `crate::earbuds`, as a list; `None` on every other device. On such a
    /// device the batteries and firmware are in the generic fields above, and every Sony-only field is `Unsupported`.
    pub earbuds: Option<crate::earbuds::EarbudsReadings>,
    /// The readings only JBL devices have; `None` on every other device. On such a device the
    /// batteries and firmware are in the generic fields above, and every Sony-only field is
    /// `Unsupported`. A JBL device whose own control link is not used is read over Fast Pair: then
    /// [`DeviceSnapshot::gfps`] is there too, and `link_refused` in here says why.
    pub jbl: Option<Box<crate::jbl::JblReadings>>,
    /// The readings only Huawei and Honor earbuds have; `None` on every other device. On such a
    /// device the batteries and firmware are in the generic fields above, and every Sony-only field
    /// is `Unsupported`.
    pub huawei: Option<Box<crate::huawei::HuaweiReadings>>,
    /// The readings only Jabra devices have; `None` on every other device. On such a device the
    /// batteries, parts and firmware are in the generic fields above, and every Sony-only field is
    /// `Unsupported`.
    pub jabra: Option<crate::jabra::JabraReadings>,
    /// What a front end can do with the device's settings; see [`SettingsSupport`].
    pub settings: SettingsSupport,
    /// Which stops of find my earbuds the Galaxy earbuds never answered. For the session only.
    #[serde(default)]
    pub find_answers: crate::FindAnswers,
}

/// Marks a reading stale as of `since`.
fn stale<T>(reading: &mut Reading<T>, since: Timestamp) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = old.make_stale(since);
}

/// A pending write ends with the link (rule A5): it is not confirmed, as for Galaxy.
fn stale_write<T>(reading: &mut Reading<WriteState<T>>, since: Timestamp, end: bool) {
    let old = std::mem::replace(reading, Reading::Error(ReadError::LinkDropped));
    *reading = if end {
        crate::session::reading::time_out(old)
    } else {
        old
    }
    .make_stale(since);
}

impl DeviceSnapshot {
    /// Every value in the snapshot turns stale as of `since`; a value that is already stale keeps
    /// its own time, and unsupported and error readings are left as they are. The link is not
    /// changed. Front ends call it when they must show a device whose manager has gone, and the
    /// sessions call it when a link drops, so both mark the same readings.
    pub fn make_stale(&mut self, since: Timestamp) {
        self.stale_all(since, true);
    }

    /// [`DeviceSnapshot::make_stale`]; with `end_writes` false a pending write stays pending
    /// (the link is up and its window is still open), only its freshness turns stale.
    fn stale_all(&mut self, since: Timestamp, end_writes: bool) {
        for part in &mut self.battery {
            stale(&mut part.reading, since);
        }
        stale(&mut self.firmware, since);
        stale(&mut self.paired_hosts, since);
        stale_write(&mut self.listening, since, end_writes);
        stale_write(&mut self.equalizer, since, end_writes);
        if let Some(reading) = self.ten_band_equalizer.as_mut() {
            stale_write(reading, since, end_writes);
        }
        stale_write(&mut self.speak_to_chat, since, end_writes);
        stale_write(&mut self.speak_to_chat_config, since, end_writes);
        stale_write(&mut self.dsee, since, end_writes);
        stale_write(&mut self.pause_when_taken_off, since, end_writes);
        stale_write(&mut self.auto_power_off, since, end_writes);
        stale_write(&mut self.voice_notifications, since, end_writes);
        stale_write(&mut self.touch_functions, since, end_writes);
        stale_write(&mut self.nc_cycle, since, end_writes);
        for reading in self.listed.values_mut() {
            stale_write(reading, since, end_writes);
        }
        self.stale_families(since, end_writes);
    }

    /// The part of [`DeviceSnapshot::stale_all`] that only one family of devices has.
    fn stale_families(&mut self, since: Timestamp, end_writes: bool) {
        if let Some(g) = self.galaxy.as_mut() {
            if end_writes {
                visit_galaxy(g, &mut Stale(since));
            } else {
                visit_galaxy(g, &mut StaleKeepingWrites(since));
            }
        }
        if let Some(p) = self.pixel.as_mut() {
            p.make_stale(since, end_writes);
        }
        if let Some(b) = self.bose.as_mut() {
            b.make_stale(since, end_writes);
        }
        if let Some(s) = self.soundcore.as_mut() {
            s.make_stale(since, end_writes);
        }
        if let Some(n) = self.nothing.as_mut() {
            n.make_stale(since, end_writes);
        }
        if let Some(g) = self.gfps.as_mut() {
            stale_write(&mut g.noise_control, since, end_writes);
            stale(&mut g.noise_modes, since);
            stale(&mut g.noise_modes_now, since);
            stale(&mut g.model_id, since);
        }
        if let Some(o) = self.oppo.as_mut() {
            o.make_stale(since, end_writes);
        }
        if let Some(c) = self.cambridge.as_mut() {
            c.make_stale(since, end_writes);
        }
        if let Some(x) = self.xiaomi.as_mut() {
            x.make_stale(since, end_writes);
        }
        if let Some(h) = self.sennheiser.as_mut() {
            h.make_stale(since, end_writes);
        }
        if let Some(a) = self.airpods.as_mut() {
            a.make_stale(since, end_writes);
        }
        if let Some(e) = self.edifier.as_mut() {
            e.make_stale(since, end_writes);
        }
        if let Some(v) = self.vivo.as_mut() {
            v.make_stale(since, end_writes);
        }
        if let Some(e) = self.earbuds.as_mut() {
            e.make_stale(since, end_writes);
        }
        if let Some(j) = self.jbl.as_mut() {
            j.make_stale(since, end_writes);
        }
        if let Some(h) = self.huawei.as_mut() {
            h.make_stale(since, end_writes);
        }
        if let Some(j) = self.jabra.as_mut() {
            j.make_stale(since, end_writes);
        }
    }

    /// The snapshot as a front end must draw it: while the link is [`Silence::Silent`] every
    /// reading is stale as of the last frame (so none shows as live or polled), and the link is
    /// left as it is. A write still pending stays pending: the link is up and its own window
    /// decides it. An answering device is returned unchanged.
    #[must_use]
    pub fn shown(&self) -> Self {
        let mut shown = self.clone();
        if let Silence::Silent { last_frame } = shown.silence {
            shown.stale_all(last_frame, false);
        }
        shown
    }

    /// Whether the lists of devices show it: its model is recognised, or it is tried by its name.
    /// One definition for the app, its tray and its Batteries page.
    #[must_use]
    pub fn listed(&self) -> bool {
        self.model.is_some() || self.listed_by == ListedBy::Name
    }

    /// A device that is not connected and has never been read: no model parts known
    /// ([`DeviceSnapshot::parts`] empty; the device manager fills them from the model), no
    /// battery parts read yet, no brand or listening modes (the device manager fills them from
    /// the model), every other reading [`ReadError::NotConnected`].
    pub fn not_connected(
        id: DeviceId,
        name: Option<String>,
        model: Option<&'static str>,
        class: Option<DeviceClass>,
    ) -> Self {
        Self {
            id,
            name,
            model,
            identified: true,
            listed_by: ListedBy::Model,
            class,
            brand: None,
            listening_modes: &[],
            link: LinkState::NotConnected { last_seen: None },
            silence: Silence::Answering,
            awaiting_first_read: false,
            parts: &[],
            battery: Vec::new(),
            listening: Reading::Error(ReadError::NotConnected),
            equalizer: Reading::Error(ReadError::NotConnected),
            ten_band_equalizer: None,
            firmware: Reading::Error(ReadError::NotConnected),
            speak_to_chat: Reading::Error(ReadError::NotConnected),
            speak_to_chat_config: Reading::Error(ReadError::NotConnected),
            dsee: Reading::Error(ReadError::NotConnected),
            pause_when_taken_off: Reading::Error(ReadError::NotConnected),
            auto_power_off: Reading::Error(ReadError::NotConnected),
            voice_notifications: Reading::Error(ReadError::NotConnected),
            paired_hosts: Reading::Error(ReadError::NotConnected),
            touch_functions: Reading::Error(ReadError::NotConnected),
            touch_choices: None,
            nc_cycle: Reading::Error(ReadError::NotConnected),
            listed: BTreeMap::new(),
            listed_unnamed: false,
            galaxy: None,
            pixel: None,
            nothing: None,
            soundcore: None,
            bose: None,
            gfps: None,
            oppo: None,
            cambridge: None,
            xiaomi: None,
            sennheiser: None,
            airpods: None,
            edifier: None,
            vivo: None,
            earbuds: None,
            jbl: None,
            huawei: None,
            jabra: None,
            settings: SettingsSupport::Full,
            find_answers: crate::FindAnswers::default(),
        }
    }
}

static MODES: Constants<[ListeningMode]> = Constants::new();
static PARTS: Constants<[Part]> = Constants::new();

fn listening_modes<'de, D: Deserializer<'de>>(d: D) -> Result<&'static [ListeningMode], D::Error> {
    MODES
        .keep(Deserialize::deserialize(d)?)
        .ok_or_else(|| D::Error::custom("too many different lists of modes"))
}

fn parts<'de, D: Deserializer<'de>>(d: D) -> Result<&'static [Part], D::Error> {
    PARTS
        .keep(Deserialize::deserialize(d)?)
        .ok_or_else(|| D::Error::custom("too many different lists of parts"))
}

/// One kept copy of `modes`, for a list a session learned from the device; empty when too many
/// different lists were asked for, so nothing is offered rather than a wrong list.
pub(crate) fn keep_modes(modes: Vec<ListeningMode>) -> &'static [ListeningMode] {
    MODES.keep(modes.into_boxed_slice()).unwrap_or(&[])
}

/// The listening modes a Sony model has, in the model's order (upstream `deviceConfigs`
/// capabilities): noise cancelling unless `noNoiseCancelling`, wind noise reduction if
/// `windNoiseReduction`, ambient sound, then off. A model without `ambientSoundControl` has no
/// listening control at all (its session reports `Unsupported`), so it has no modes.
pub(crate) fn listening_modes_of(caps: &SonyCaps) -> &'static [ListeningMode] {
    use ListeningMode::{Ambient, NoiseCancelling, Off, Wind};
    if !caps.ambient_sound_control {
        return &[];
    }
    match (!caps.no_noise_cancelling, caps.wind_noise_reduction) {
        (true, true) => &[NoiseCancelling, Wind, Ambient, Off],
        (true, false) => &[NoiseCancelling, Ambient, Off],
        (false, true) => &[Wind, Ambient, Off],
        (false, false) => &[Ambient, Off],
    }
}

/// A setting a front end can ask the device to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Setting {
    /// Noise control: mode, focus on voice and ambient level.
    Listening(NcAsmSetting),
    /// Select an equalizer preset.
    EqPreset(EqPreset),
    /// Set the six band gains of the current preset.
    EqBands([i8; 6]),
    /// Set the ten band gains (each -6 to 6) of a ten-band equalizer, as the user's own preset
    /// (Sony protocol v2; written whole).
    TenBandEqBands([i8; 10]),
    /// Select a preset of a ten-band equalizer (Sony protocol v2): one of
    /// [`dc_protocol::sony::v2::TEN_BAND_PRESETS`].
    TenBandEqPreset(TenBandPreset),
    /// Turn speak-to-chat on or off.
    SpeakToChat(bool),
    /// Set the speak-to-chat sensitivity and timeout together (written whole).
    SpeakToChatConfig(SpeakToChatConfig),
    /// Turn DSEE (audio upsampling) on or off.
    Dsee(bool),
    /// Turn pausing playback when the headphones are taken off on or off.
    PauseWhenTakenOff(bool),
    /// Set automatic power off; the variants a model accepts depend on the model.
    AutoPowerOff(AutoPowerOff),
    /// Turn voice notifications on or off.
    VoiceNotifications(bool),
    /// Set both earbuds' touch sensor functions (Sony protocol v2; written whole).
    TouchFunctions(TouchFunctions),
    /// Set the modes the noise control steps through (Sony protocol v2).
    NcCycle(NcCycle),
    /// Change a setting a Sony protocol v2 device lists itself to one of its values ([`crate::sony::listed_choices`]).
    Listed(Listed, u8),
    /// A Galaxy Buds setting; only a Galaxy Buds session accepts it.
    Galaxy(GalaxySetting),
    /// A Pixel Buds setting; only a Pixel Buds session accepts it.
    Pixel(PixelSetting),
    /// A Nothing or CMF setting; only a Nothing session accepts it.
    Nothing(crate::nothing::NothingSetting),
    /// A Soundcore setting; only a Soundcore session accepts it.
    Soundcore(crate::soundcore::SoundcoreSetting),
    /// A Bose setting; only a Bose session accepts it.
    Bose(BoseSetting),
    /// A Google Fast Pair setting; only a Fast Pair session accepts it.
    Gfps(GfpsSetting),
    /// An OPPO-family setting; only an OPPO-family session accepts it.
    Oppo(crate::oppo::OppoSetting),
    /// A Cambridge Audio setting; only a Cambridge Audio session accepts it.
    Cambridge(crate::cambridge::CambridgeSetting),
    /// A Xiaomi or Redmi setting; only a Xiaomi session accepts it.
    Xiaomi(crate::xiaomi::XiaomiSetting),
    /// A Sennheiser setting; only a Sennheiser session accepts it.
    Sennheiser(crate::sennheiser::SennheiserSetting),
    /// An AirPods or Beats setting; only an AirPods session accepts it.
    Airpods(crate::airpods::AirpodsSetting),
    /// An Edifier setting; only an Edifier session accepts it.
    Edifier(crate::edifier::EdifierSetting),
    /// A vivo or iQOO setting; only a vivo session accepts it.
    Vivo(crate::vivo::VivoSetting),
    /// A setting of `crate::earbuds`; only an earbuds session accepts it.
    Earbuds(crate::earbuds::EarbudsSetting),
    /// A JBL setting; only a JBL session accepts it.
    Jbl(crate::jbl::JblSetting),
    /// A Huawei or Honor setting; only a Huawei session accepts it.
    Huawei(crate::huawei::HuaweiSetting),
    /// A Jabra setting; only a Jabra session accepts it.
    Jabra(crate::jabra::JabraSetting),
}

/// How a write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WriteOutcome {
    /// The device reported exactly the requested value.
    Confirmed,
    /// The device does what was asked, and did not say that it stored it: it may be gone without power. It is not a success.
    NotStored,
    /// The device did not confirm in time, the link dropped, or it reported another value.
    NotConfirmed,
}

#[cfg(test)]
mod tests {
    use dc_core::{Freshness, Percent};
    use dc_protocol::sony::models::SONY_MODELS;

    use super::*;

    // Every session holds a snapshot, most of them several: the readings of the brands with many settings stand on the heap, so that a new
    // brand does not make every session bigger. It was 7624 bytes with all of them inside.
    #[test]
    fn a_snapshot_stays_small() {
        let size = size_of::<DeviceSnapshot>();
        assert!(
            size <= 3072,
            "{size} bytes: put the new readings in a `Box`"
        );
    }

    fn t(ms: i64) -> Timestamp {
        Timestamp::from_millis(ms)
    }

    #[test]
    fn make_stale_marks_values_and_leaves_the_rest() {
        let id = DeviceId::from_bytes([1; 16]);
        let mut s = DeviceSnapshot::not_connected(id, None, None, None);
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Value {
                value: Battery {
                    percent: Percent::new(72).unwrap(),
                    charging: None,
                },
                freshness: Freshness::Live { received_at: t(5) },
            },
        }];
        s.firmware = Reading::Value {
            value: "2.5.0".to_owned(),
            freshness: Freshness::Stale { since: t(1) },
        };
        s.make_stale(t(9));
        assert!(matches!(
            s.battery[0].reading,
            Reading::Value {
                freshness: Freshness::Stale { since },
                ..
            } if since == t(9)
        ));
        // Already stale: keeps its own time. Errors are unchanged.
        assert!(matches!(
            s.firmware,
            Reading::Value {
                freshness: Freshness::Stale { since },
                ..
            } if since == t(1)
        ));
        assert_eq!(s.dsee, Reading::Error(ReadError::NotConnected));
    }

    fn galaxy_with(f: impl FnOnce(&mut crate::GalaxyReadings)) -> DeviceSnapshot {
        use dc_protocol::galaxy::models::{GALAXY_MODELS, GalaxyModelId};
        let model = GALAXY_MODELS
            .iter()
            .find(|m| m.id == GalaxyModelId::BudsPro)
            .unwrap();
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([2; 16]),
            None,
            Some(model.name),
            Some(DeviceClass::Earbuds),
        );
        crate::galaxy_snapshot::galaxy_unreadable(&mut s, model, &ReadError::NotConnected);
        f(s.galaxy.as_mut().unwrap());
        s
    }

    #[test]
    fn make_stale_marks_galaxy_readings() {
        use crate::{NoiseControl, WearState};
        let live = Freshness::Live { received_at: t(5) };
        let mut s = galaxy_with(|g| {
            g.noise_control = Reading::Value {
                value: WriteState::Confirmed(NoiseControl::NoiseReduction),
                freshness: live,
            };
            g.wear[0].reading = Reading::Value {
                value: WearState::Wearing,
                freshness: live,
            };
            g.ambient_custom = Reading::Unsupported {
                reason: "not reported by this firmware".to_owned(),
            };
        });
        s.make_stale(t(9));
        let g = s.galaxy.unwrap();
        assert_eq!(
            g.noise_control,
            Reading::Value {
                value: WriteState::Confirmed(NoiseControl::NoiseReduction),
                freshness: Freshness::Stale { since: t(9) },
            }
        );
        assert_eq!(
            g.wear[0].reading,
            Reading::Value {
                value: WearState::Wearing,
                freshness: Freshness::Stale { since: t(9) },
            }
        );
        assert_eq!(
            g.ambient_custom,
            Reading::Unsupported {
                reason: "not reported by this firmware".to_owned(),
            }
        );
    }

    // Rule A5: a write is never shown as applied; a dropped link times a pending write out.
    #[test]
    fn make_stale_times_out_a_pending_galaxy_write() {
        use crate::GalaxyEq;
        let mut s = galaxy_with(|g| {
            g.eq = Reading::Value {
                value: WriteState::Pending {
                    requested: GalaxyEq::Clear,
                    last_confirmed: GalaxyEq::Dynamic,
                    since: t(4),
                },
                freshness: Freshness::Live { received_at: t(5) },
            };
        });
        s.make_stale(t(9));
        assert_eq!(
            s.galaxy.unwrap().eq,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: GalaxyEq::Clear,
                    last_confirmed: GalaxyEq::Dynamic,
                },
                freshness: Freshness::Stale { since: t(9) },
            }
        );
    }

    fn pixel_with(f: impl FnOnce(&mut crate::pixel::PixelReadings)) -> DeviceSnapshot {
        use dc_protocol::pixel::models::PIXEL_BUDS;
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([4; 16]),
            None,
            Some(PIXEL_BUDS.name),
            Some(DeviceClass::Earbuds),
        );
        crate::pixel_snapshot::pixel_unreadable(&mut s, &PIXEL_BUDS, &ReadError::NotConnected);
        f(s.pixel.as_mut().unwrap());
        s
    }

    // Rule A2: a dropped link turns every Pixel value stale and leaves the rest as they were.
    #[test]
    fn make_stale_marks_pixel_readings() {
        use crate::pixel::{AncState, EqBands, NoiseMode, PixelEqPreset};
        let live = Freshness::Live { received_at: t(5) };
        let mut s = pixel_with(|p| {
            p.noise_control = Reading::Value {
                value: WriteState::Confirmed(AncState::Known(NoiseMode::Off)),
                freshness: live,
            };
            p.noise_modes = Reading::Value {
                value: vec![NoiseMode::Off],
                freshness: live,
            };
            p.eq_preset = Reading::Value {
                value: PixelEqPreset::Default,
                freshness: live,
            };
            p.last_saved_eq = Reading::Value {
                value: EqBands::new([0; 5]).unwrap(),
                freshness: Freshness::Stale { since: t(1) },
            };
            p.volume_eq = Reading::Unsupported {
                reason: "the buds do not report volume EQ".to_owned(),
            };
        });
        s.make_stale(t(9));
        let p = s.pixel.unwrap();
        let stale = Freshness::Stale { since: t(9) };
        assert_eq!(
            p.noise_control,
            Reading::Value {
                value: WriteState::Confirmed(AncState::Known(NoiseMode::Off)),
                freshness: stale,
            }
        );
        assert_eq!(
            p.noise_modes,
            Reading::Value {
                value: vec![NoiseMode::Off],
                freshness: stale,
            }
        );
        assert_eq!(
            p.eq_preset,
            Reading::Value {
                value: PixelEqPreset::Default,
                freshness: stale,
            }
        );
        // Already stale: keeps its own time. Unsupported and errors are unchanged.
        assert_eq!(
            p.last_saved_eq,
            Reading::Value {
                value: EqBands::new([0; 5]).unwrap(),
                freshness: Freshness::Stale { since: t(1) },
            }
        );
        assert_eq!(
            p.volume_eq,
            Reading::Unsupported {
                reason: "the buds do not report volume EQ".to_owned(),
            }
        );
        assert_eq!(p.eq, Reading::Error(ReadError::NotConnected));
    }

    // Rule A5: a dropped link times a pending Pixel write out.
    #[test]
    fn make_stale_times_out_a_pending_pixel_write() {
        use crate::pixel::{AncState, NoiseMode};
        let mut s = pixel_with(|p| {
            p.noise_control = Reading::Value {
                value: WriteState::Pending {
                    requested: AncState::Known(NoiseMode::Transparency),
                    last_confirmed: AncState::Known(NoiseMode::Off),
                    since: t(4),
                },
                freshness: Freshness::Live { received_at: t(5) },
            };
        });
        s.make_stale(t(9));
        assert_eq!(
            s.pixel.unwrap().noise_control,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: AncState::Known(NoiseMode::Transparency),
                    last_confirmed: AncState::Known(NoiseMode::Off),
                },
                freshness: Freshness::Stale { since: t(9) },
            }
        );
    }

    // Rule A5: a Sony write is never shown as applied; a dropped link times a pending write out.
    #[test]
    fn make_stale_times_out_pending_sony_writes() {
        let mut s = DeviceSnapshot::not_connected(DeviceId::from_bytes([3; 16]), None, None, None);
        let live = Freshness::Live { received_at: t(5) };
        s.dsee = Reading::Value {
            value: WriteState::Pending {
                requested: true,
                last_confirmed: false,
                since: t(4),
            },
            freshness: live,
        };
        s.speak_to_chat = Reading::Value {
            value: WriteState::Pending {
                requested: false,
                last_confirmed: true,
                since: t(4),
            },
            freshness: live,
        };
        s.make_stale(t(9));
        assert_eq!(
            s.dsee,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: true,
                    last_confirmed: false,
                },
                freshness: Freshness::Stale { since: t(9) },
            }
        );
        assert!(matches!(
            s.speak_to_chat,
            Reading::Value {
                value: WriteState::NotConfirmed { .. },
                freshness: Freshness::Stale { .. },
            }
        ));
    }

    // Rule A5 and the reconnect check: a silent device's link is still up, so a write waiting on
    // its 5 s window is still pending while shown (stale, not "not confirmed" early). Only a
    // dropped link ends it (`make_stale`).
    #[test]
    fn shown_keeps_a_pending_write_pending_while_silent() {
        use crate::GalaxyEq;
        let pending = |requested| WriteState::Pending {
            requested,
            last_confirmed: false,
            since: t(4),
        };
        let mut s = galaxy_with(|g| {
            g.eq = Reading::Value {
                value: WriteState::Pending {
                    requested: GalaxyEq::Clear,
                    last_confirmed: GalaxyEq::Dynamic,
                    since: t(4),
                },
                freshness: Freshness::Live { received_at: t(5) },
            };
        });
        s.dsee = Reading::Value {
            value: pending(true),
            freshness: Freshness::Live { received_at: t(5) },
        };
        s.silence = Silence::Silent { last_frame: t(9) };
        let shown = s.shown();
        assert_eq!(
            shown.dsee,
            Reading::Value {
                value: pending(true),
                freshness: Freshness::Stale { since: t(9) },
            }
        );
        assert!(matches!(
            shown.galaxy.unwrap().eq,
            Reading::Value {
                value: WriteState::Pending { .. },
                freshness: Freshness::Stale { .. },
            }
        ));
    }

    fn modes_of(model: &str) -> &'static [ListeningMode] {
        let entry = SONY_MODELS.iter().find(|m| m.name == model).unwrap();
        listening_modes_of(&entry.caps)
    }

    // derived-upstream: deviceConfigs/WH-1000XM4.js, c7d169b (ambientSoundControl and
    // windNoiseReduction on, no noNoiseCancelling); the same flags are `SONY_MODELS`' XM4 entry.
    #[test]
    fn xm4_modes_are_nc_wind_ambient_off() {
        assert_eq!(
            modes_of("WH-1000XM4"),
            &[
                ListeningMode::NoiseCancelling,
                ListeningMode::Wind,
                ListeningMode::Ambient,
                ListeningMode::Off
            ]
        );
    }

    // derived-upstream: deviceConfigs/WF-C510.js, c7d169b (ambientSoundControl and
    // noNoiseCancelling on, no windNoiseReduction).
    #[test]
    fn a_model_without_noise_cancelling_has_ambient_and_off() {
        assert_eq!(
            modes_of("WF-C510"),
            &[ListeningMode::Ambient, ListeningMode::Off]
        );
    }

    // derived-upstream: deviceConfigs/WF-C500.js, c7d169b (no ambientSoundControl, so no listening
    // control at all; the `SONY_MODELS` entry has the same flags).
    #[test]
    fn a_model_without_a_listening_control_has_no_modes() {
        assert_eq!(modes_of("WF-C500"), &[]);
    }

    #[test]
    fn not_connected_has_no_brand_and_no_modes() {
        let s = DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), None, None, None);
        assert_eq!(s.brand, None);
        assert_eq!(s.listening_modes, []);
    }

    // our rule A2: a Fast Pair device's readings turn stale with its link (a pending noise
    // control write is covered by `make_stale_times_out_a_pending_gfps_write`)
    #[test]
    fn make_stale_stales_gfps() {
        let live = Freshness::Live { received_at: t(5) };
        let mut s = crate::gfps_snapshot::gfps_snapshot(DeviceId::from_bytes([4; 16]), None);
        let mut g = s.gfps.take().unwrap();
        g.noise_control = Reading::Value {
            value: WriteState::Confirmed(crate::AncState::Off),
            freshness: live,
        };
        g.noise_modes = Reading::Value {
            value: vec![crate::AncState::Off],
            freshness: live,
        };
        g.noise_modes_now = g.noise_modes.clone();
        g.model_id = Reading::Value {
            value: 7,
            freshness: live,
        };
        s.gfps = Some(g);
        s.make_stale(t(9));
        let g = s.gfps.unwrap();
        let stale = Freshness::Stale { since: t(9) };
        assert!(matches!(g.noise_control, Reading::Value { freshness, .. } if freshness == stale));
        assert!(matches!(g.noise_modes, Reading::Value { freshness, .. } if freshness == stale));
        assert!(
            matches!(g.noise_modes_now, Reading::Value { freshness, .. } if freshness == stale)
        );
        assert!(matches!(g.model_id, Reading::Value { freshness, .. } if freshness == stale));
    }

    // our rule A5: a pending Fast Pair noise control write is never left pending on a dropped
    // link; it ends as not confirmed (swapping `stale_write` for `stale` would leave it pending)
    #[test]
    fn make_stale_times_out_a_pending_gfps_write() {
        use crate::AncState;
        let mut s = crate::gfps_snapshot::gfps_snapshot(DeviceId::from_bytes([4; 16]), None);
        let mut g = s.gfps.take().unwrap();
        g.noise_control = Reading::Value {
            value: WriteState::Pending {
                requested: AncState::Transparency,
                last_confirmed: AncState::Off,
                since: t(4),
            },
            freshness: Freshness::Live { received_at: t(5) },
        };
        s.gfps = Some(g);
        s.make_stale(t(9));
        assert_eq!(
            s.gfps.unwrap().noise_control,
            Reading::Value {
                value: WriteState::NotConfirmed {
                    requested: AncState::Transparency,
                    last_confirmed: AncState::Off,
                },
                freshness: Freshness::Stale { since: t(9) },
            }
        );
    }
}
