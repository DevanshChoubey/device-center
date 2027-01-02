//! Command-line arguments.

use crate::report;
use std::path::PathBuf;

use crate::action::ActionCommand;
use crate::args_airpods::AirpodsChange;
use crate::args_bose::BoseChange;
use crate::args_cambridge::CambridgeChange;
use crate::args_edifier::EdifierChange;
use crate::args_galaxy::GalaxyChange;
use crate::args_gfps::GfpsChange;
use crate::args_huawei::HuaweiChange;
use crate::args_jabra::JabraChange;
use crate::args_jbl::JblChange;
use crate::args_nothing::NothingChange;
use crate::args_pixel::PixelChange;
use crate::args_sennheiser::SennheiserChange;
use crate::args_soundcore::SoundcoreChange;
use crate::args_vivo::VivoChange;
use crate::args_xiaomi::XiaomiChange;
use crate::headset::HeadsetCommand;
use crate::input::InputCommand;
use crate::music::MusicCommand;
use crate::oppo::OppoChange;
use crate::scene::SceneCommand;
use crate::sound_preset::SoundPresetCommand;
use crate::soundfix::SoundfixCommand;
use clap::{Parser, Subcommand, ValueEnum};
use dc_api::{
    AutoPowerOff, EqPreset, ListeningMode, NcCycle, PowerOffTime, Speak2ChatSensitivity,
    Speak2ChatTimeout, TenBandPreset, TouchFunction,
};

/// dcx: your Bluetooth headphones from the command line (device-center).
///
/// Every value is shown with how fresh it is; a change counts only once the device confirms it.
#[derive(Debug, Parser)]
#[command(name = "dcx", version)]
pub(crate) struct Cli {
    /// Replay a recorded fixture instead of using Bluetooth (repeat for several devices).
    #[cfg(feature = "replay")]
    #[arg(long, global = true, value_name = "FIXTURE")]
    pub(crate) replay: Vec<PathBuf>,
    /// Print every frame to stderr, with known personal data masked. Check them before sharing.
    #[arg(long, global = true)]
    pub(crate) trace_frames: bool,
    /// Write diagnostics of device-center's own code to stderr at this level (off by default).
    /// Addresses and names are never logged; raw frames only with `--trace-frames`.
    #[arg(long, global = true, value_enum, value_name = "LEVEL")]
    pub(crate) log: Option<LogLevel>,
    /// Print JSON (`list`, `status`, `watch`, `batteries`, `input`, `action` and `update check` only). The format is in docs/json.md.
    #[arg(long, global = true)]
    pub(crate) json: bool,
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// How much `--log` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum LogLevel {
    /// Errors only.
    Error,
    /// Warnings and errors.
    Warn,
    /// Progress, warnings and errors.
    Info,
    /// Everything above plus per-device listing details.
    Debug,
}

/// What to do.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// One line per paired device: short id, name, model, link.
    List,
    /// Battery, noise control, equalizer, firmware and the other settings of one device, with their
    /// freshness.
    Status {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
    },
    /// Change a setting; waits for the device to confirm it.
    Set {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
        #[command(subcommand)]
        change: Change,
    },
    /// Try, on your own earbuds or headphones, a setting that only one source shows for the model. The old value is saved first and goes
    /// back unless you say that it worked. Without a command it lists what can be tried and what is open.
    Try {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
        #[command(subcommand)]
        command: Option<crate::buds_try::BudsTry>,
    },
    /// Connect a paired device to this computer.
    Connect {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
    },
    /// AirPods and Beats on a Mac: have Device Center open its own link to them beside the one of
    /// macOS, or stop. Nothing is opened before you choose `on`. It is new and was not tried on a
    /// Mac by us: if your AirPods act strangely, choose `off`.
    AirpodsLink {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
        /// On or off.
        value: OnOff,
    },
    /// Disconnect a device from this computer. It stays paired.
    Disconnect {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
    },
    /// Check which step between this computer and a device fails, and print a report to send to
    /// somebody who can help. It takes about 30 seconds at most, changes nothing on the device, and has no names,
    /// addresses or serial numbers in it. While Device Center runs, it checks on its connection.
    Check {
        /// Id prefix (at least 4 hex characters) or exact name: see `dcx list`, and for a mouse or
        /// keyboard on USB `dcx input list`.
        device: String,
    },
    /// Write what works and what does not on your device, as text, and a link that opens a form on GitHub with
    /// that text in it. Nothing is sent and no browser is opened: open the link, read the form and send it yourself.
    /// It checks the device first, as `dcx check` does. No names, addresses or serial numbers are in it.
    Report(report::ReportArgs),
    /// Print a line on every change until Ctrl-C.
    Watch {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
    },
    /// The battery of every wireless device: headphones and earbuds, some mice, keyboards and gaming
    /// headsets on USB, and on Linux also every other device the system knows.
    Batteries {
        /// Print a line on every change until Ctrl-C.
        #[arg(long)]
        watch: bool,
        /// Never open a device's control channel, for a widget that starts at login. While Device
        /// Center runs, its readings are shown; while it does not, only what the system knows.
        #[arg(long)]
        passive: bool,
    },
    /// List the Bluetooth devices nearby that can be paired, for `--seconds` or until Ctrl-C.
    Scan {
        /// How long to scan, in seconds.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=600))]
        seconds: u64,
        /// Also list devices that do not look like audio devices.
        #[arg(long)]
        all: bool,
    },
    /// Pair a nearby device with this computer, after you confirm what pairing does.
    Pair {
        /// Id prefix (at least 4 hex characters, see `dcx scan`) or exact name.
        device: String,
    },
    /// Do what one of the app's global shortcuts does, for a desktop that offers apps none: bind
    /// this command in its keyboard settings. The target is the headphones this computer plays to.
    /// Connect, when sound plays to none, uses the headphones Device Center used last while it is
    /// running.
    Shortcut {
        /// Which shortcut.
        action: ShortcutArg,
    },
    /// Gaming headsets with a USB dongle (`SteelSeries`, Logitech, Corsair, `HyperX`), on Linux and
    /// Windows.
    Headset {
        #[command(subcommand)]
        command: HeadsetCommand,
    },
    /// The settings of mice and keyboards on USB, by their receiver or cable: DPI, polling rate, sleep,
    /// lights and others, as far as the model has them.
    Input {
        #[command(subcommand)]
        command: InputCommand,
    },
    /// Sound presets kept in the headphones themselves, with the way back (Sony WH-1000XM4).
    SoundPreset {
        /// What to do.
        #[command(subcommand)]
        command: SoundPresetCommand,
    },
    /// Bad sound while an app uses the headset's microphone: whether it is so now, and Keep music
    /// quality.
    Music {
        /// What to do.
        #[command(subcommand)]
        command: MusicCommand,
    },
    /// Sound correction for the headphones from an AutoEq-style profile, done by this computer
    /// (Linux).
    Soundfix {
        /// What to do.
        #[command(subcommand)]
        command: SoundfixCommand,
    },
    /// Actions: what a mouse button or a key does while Device Center runs. They are made in the app.
    Action {
        /// What to do.
        #[command(subcommand)]
        command: ActionCommand,
    },
    /// Scenes: named sets of settings for one or more devices of any maker, made in the app.
    Scene {
        #[command(subcommand)]
        command: SceneCommand,
    },
    /// Ask whether there is a newer version of Device Center. `dcx` never checks by itself.
    Update {
        #[command(subcommand)]
        command: UpdateCommand,
    },
    /// Like watch, and write every frame in both directions to a fixture file.
    Record {
        /// Id prefix (at least 4 hex characters, see `dcx list`) or exact name.
        device: String,
        /// The fixture file to write (it is replaced).
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
    },
    /// For a status bar: read `dcx batteries --watch --passive --json` on stdin and print Waybar lines.
    Waybar {
        /// Plain text instead of Waybar's JSON, for Polybar and other bars.
        #[arg(long)]
        plain: bool,
    },
    /// For the KDE Plasma widget: wait for the next change of the batteries, print it and end.
    Widget {
        /// The `rev` printed last time; 0 prints what there is now.
        #[arg(long, value_name = "REV")]
        after: String,
    },
}

/// What to do about new versions.
#[derive(Debug, Clone, Copy, Subcommand)]
pub(crate) enum UpdateCommand {
    /// Ask GitHub once for the newest release and say whether it is newer. Nothing about you or
    /// your devices is sent.
    Check,
}

/// One of the app's global shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ShortcutArg {
    /// The next listening mode of the headphones.
    NextMode,
    /// Mute or unmute their microphone.
    Mute,
    /// Disconnect them, or connect the headphones Device Center used last.
    Connect,
}

impl ShortcutArg {
    /// The shortcut it stands for.
    pub(crate) fn action(self) -> dc_api::desktop::shortcuts::Action {
        use dc_api::desktop::shortcuts::Action;
        match self {
            Self::NextMode => Action::NextMode,
            Self::Mute => Action::Mute,
            Self::Connect => Action::Connect,
        }
    }
}

/// A setting to change.
#[derive(Debug, Subcommand)]
pub(crate) enum Change {
    /// Noise control. A level or voice setting not given keeps the device's current one.
    Mode {
        /// The listening mode.
        mode: ModeArg,
        /// Ambient sound level, 0 to 20.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=20))]
        level: Option<u8>,
        /// Focus on voice.
        #[arg(long)]
        voice: Option<OnOff>,
    },
    /// Select an equalizer preset.
    Eq {
        /// The preset.
        preset: PresetArg,
    },
    /// Set the six equalizer bands of the current preset, each -10 to 10.
    EqBands {
        /// Six gains, -10 to 10.
        #[arg(
            num_args = 6,
            required = true,
            allow_negative_numbers = true,
            value_parser = clap::value_parser!(i8).range(-10..=10)
        )]
        bands: Vec<i8>,
    },
    /// Select a preset of a ten-band equalizer (Sony WH-1000XM6, WF-1000XM6).
    EqTenPreset {
        /// The preset.
        preset: TenPresetArg,
    },
    /// Set the bands of a ten-band equalizer (Sony WH-1000XM6, WF-1000XM6, WH-1000XM4C), each -6 to 6, as your own preset.
    EqTenBands {
        /// Ten gains, -6 to 6, for 31, 63, 125, 250, 500 Hz and 1, 2, 4, 8, 16 kHz.
        #[arg(
            num_args = 10,
            required = true,
            allow_negative_numbers = true,
            value_parser = clap::value_parser!(i8).range(-6..=6)
        )]
        bands: Vec<i8>,
    },
    /// Speak-to-chat on or off.
    SpeakToChat {
        /// On or off.
        state: OnOff,
    },
    /// Speak-to-chat sensitivity and duration. A part not given keeps the device's current one.
    #[command(group = clap::ArgGroup::new("part").required(true).multiple(true))]
    SpeakToChatConfig {
        /// How easily your voice starts it.
        #[arg(long, group = "part")]
        sensitivity: Option<SensitivityArg>,
        /// How long it waits before ending.
        #[arg(long, group = "part")]
        duration: Option<DurationArg>,
    },
    /// DSEE (audio upsampling) on or off.
    Dsee {
        /// On or off.
        state: OnOff,
    },
    /// Pause playback when the headphones are taken off, on or off.
    PauseWhenTakenOff {
        /// On or off.
        state: OnOff,
    },
    /// Automatic power off: off, on (when taken off) or after 5m, 30m, 1h or 3h.
    AutoPowerOff {
        /// When to power off.
        when: PowerOffArg,
    },
    /// Voice notifications on or off.
    VoiceNotifications {
        /// On or off.
        state: OnOff,
    },
    /// What each earbud's touch sensor does (Sony). A side not given keeps the device's current
    /// one; the device sets both in one change.
    #[command(group = clap::ArgGroup::new("side").required(true).multiple(true))]
    TouchSensor {
        /// The left earbud's function.
        #[arg(long, group = "side")]
        left: Option<TouchArg>,
        /// The right earbud's function.
        #[arg(long, group = "side")]
        right: Option<TouchArg>,
    },
    /// The modes the noise control steps through (Sony).
    NoiseControlCycle {
        /// The modes in the cycle.
        cycle: CycleArg,
    },
    /// A setting that the headphones list themselves (Sony): head-gestures, touch-controls, adaptive-volume and others.
    /// `dcx status` shows which ones they have.
    Listed {
        /// The setting.
        #[arg(value_parser = crate::listed::setting)]
        setting: dc_api::Listed,
        /// The value: on or off; small, medium or large; low or high.
        value: String,
    },
    /// Galaxy Buds settings.
    #[command(flatten)]
    Galaxy(GalaxyChange),
    /// Pixel Buds settings: `dcx set <device> pixel <setting>`.
    Pixel {
        /// The setting.
        #[command(subcommand)]
        change: PixelChange,
    },
    /// Nothing and CMF settings, for example `dcx set <device> nothing noise anc`.
    Nothing {
        /// The setting.
        #[command(subcommand)]
        change: NothingChange,
    },
    /// Anker Soundcore settings: `dcx set <device> soundcore <setting>`.
    Soundcore {
        /// The setting.
        #[command(subcommand)]
        change: SoundcoreChange,
    },
    /// Bose settings.
    #[command(subcommand)]
    Bose(BoseChange),
    /// Google Fast Pair settings.
    FastPair {
        /// The setting to change.
        #[command(subcommand)]
        change: GfpsChange,
    },
    /// Settings of OPPO-family earbuds.
    #[command(about = "Settings of OnePlus and Realme earbuds")]
    Oppo {
        /// The setting to change.
        #[command(subcommand)]
        change: OppoChange,
    },
    /// Cambridge Audio settings.
    Cambridge {
        /// The setting to change.
        #[command(subcommand)]
        change: CambridgeChange,
    },
    /// Settings of Xiaomi and Redmi earbuds.
    #[command(about = "Settings of Xiaomi and Redmi earbuds (22 models; each takes some of them)")]
    Xiaomi {
        /// The setting to change.
        #[command(subcommand)]
        change: XiaomiChange,
    },
    /// Settings of Sennheiser headphones and earbuds.
    #[command(
        about = "Settings of Sennheiser headphones and earbuds (Momentum 4 and 5, True Wireless 3 and 4, Sport, Accentum, Accentum Plus and True Wireless, HDB 630)"
    )]
    Sennheiser {
        /// The setting to change.
        #[command(subcommand)]
        change: SennheiserChange,
    },
    /// Settings of AirPods and Beats.
    #[command(
        about = "Settings of AirPods and Beats (noise control, personalized volume, volume swipe)"
    )]
    Airpods {
        /// The setting to change.
        #[command(subcommand)]
        change: AirpodsChange,
    },
    /// Settings of Edifier earbuds.
    #[command(about = "Settings of Edifier earbuds (noise control)")]
    Edifier {
        /// The setting to change.
        #[command(subcommand)]
        change: EdifierChange,
    },
    /// Settings of the makers whose devices share one list.
    #[command(
        about = "Settings of SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, Shokz, Skullcandy, QCY and TOZO devices, such as `noise-control off` (each model takes some of them)"
    )]
    Earbuds {
        /// The setting, as `dcx status --json` names it but with dashes: `noise-control`, `game-mode`, `left-double`.
        setting: String,
        /// The value: `on`, `off`, `noise-cancelling`, `next`. A wrong one lists those there are. For `equalizer-curve`, the
        /// gain in dB for each slider, such as `2,0,-3`; `dcx status` says how many.
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Settings of vivo earbuds.
    #[command(
        about = "Settings of vivo earbuds (TWS Air3 Pro, 3e, 4, 5 and 5 Hi-Fi; each takes some of them)"
    )]
    Vivo {
        /// The setting to change.
        #[command(subcommand)]
        change: VivoChange,
    },
    /// Settings of JBL headphones and earbuds.
    #[command(about = "Settings of JBL headphones and earbuds (noise control, equalizer and more)")]
    Jbl {
        /// The setting to change.
        #[command(subcommand)]
        change: JblChange,
    },
    /// Settings of Huawei and Honor earbuds.
    #[command(
        about = "Settings of Huawei and Honor earbuds (FreeBuds 4 to 7i, SE to SE 5 MAX, Neo, Lipstick, Lipstick 2 and Pro 2 to Pro 5, FreeClip, FreeClip 2, FreeArc, FreeLace Pro 2, FreeBuds 3, FreeLace Pro, HONOR CHOICE Earbuds X5 Pro and X5s Pro, HONOR Earbuds 2 SE, 2 Lite, S2, 3 Pro, 4, X9 and X10 Pro)"
    )]
    Huawei {
        /// The setting to change.
        #[command(subcommand)]
        change: HuaweiChange,
    },
    /// Settings of Jabra earbuds and headphones.
    Jabra {
        /// The setting to change.
        #[command(subcommand)]
        change: JabraChange,
    },
}

/// A speak-to-chat sensitivity on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SensitivityArg {
    /// Automatic.
    Auto,
    /// High.
    High,
    /// Low.
    Low,
}

impl SensitivityArg {
    pub(crate) fn sensitivity(self) -> Speak2ChatSensitivity {
        match self {
            Self::Auto => Speak2ChatSensitivity::Auto,
            Self::High => Speak2ChatSensitivity::High,
            Self::Low => Speak2ChatSensitivity::Low,
        }
    }
}

/// A speak-to-chat duration on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum DurationArg {
    /// Short.
    Short,
    /// Standard.
    Standard,
    /// Long.
    Long,
    /// Never ends on its own.
    Off,
}

impl DurationArg {
    pub(crate) fn timeout(self) -> Speak2ChatTimeout {
        match self {
            Self::Short => Speak2ChatTimeout::Short,
            Self::Standard => Speak2ChatTimeout::Standard,
            Self::Long => Speak2ChatTimeout::Long,
            Self::Off => Speak2ChatTimeout::Off,
        }
    }
}

/// A Sony touch sensor function on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TouchArg {
    /// Noise control.
    NoiseControl,
    /// Noise control and Quick Access.
    NoiseControlQuickAccess,
    /// Volume.
    Volume,
    /// Playback.
    Playback,
    /// The next and the previous track.
    Tracks,
    /// Quick Access.
    QuickAccess,
    /// The listening mode and Quick Access.
    ListeningModeQuickAccess,
    /// Noise control and the listening mode.
    NoiseControlListeningMode,
    /// Nothing.
    Nothing,
}

impl TouchArg {
    pub(crate) fn function(self) -> TouchFunction {
        match self {
            Self::NoiseControl => TouchFunction::NoiseControl,
            Self::NoiseControlQuickAccess => TouchFunction::NoiseControlQuickAccess,
            Self::Volume => TouchFunction::Volume,
            Self::Playback => TouchFunction::Playback,
            Self::Tracks => TouchFunction::Tracks,
            Self::QuickAccess => TouchFunction::QuickAccess,
            Self::ListeningModeQuickAccess => TouchFunction::ListeningModeQuickAccess,
            Self::NoiseControlListeningMode => TouchFunction::NoiseControlListeningMode,
            Self::Nothing => TouchFunction::Nothing,
        }
    }
}

/// A Sony noise control cycle on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CycleArg {
    /// Noise cancelling, Ambient sound, Off.
    NcAmbientOff,
    /// Noise cancelling, Ambient sound.
    NcAmbient,
    /// Noise cancelling, Off.
    NcOff,
    /// Ambient sound, Off.
    AmbientOff,
}

impl CycleArg {
    pub(crate) fn cycle(self) -> NcCycle {
        match self {
            Self::NcAmbientOff => NcCycle::NcAmbientOff,
            Self::NcAmbient => NcCycle::NcAmbient,
            Self::NcOff => NcCycle::NcOff,
            Self::AmbientOff => NcCycle::AmbientOff,
        }
    }
}

/// An automatic power off setting on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PowerOffArg {
    /// Never powers off on its own.
    Off,
    /// Powers off when taken off.
    On,
    /// After 5 minutes.
    #[value(name = "5m")]
    Min5,
    /// After 30 minutes.
    #[value(name = "30m")]
    Min30,
    /// After 1 hour.
    #[value(name = "1h")]
    Hour1,
    /// After 3 hours.
    #[value(name = "3h")]
    Hour3,
}

impl PowerOffArg {
    pub(crate) fn setting(self) -> AutoPowerOff {
        match self {
            Self::Off => AutoPowerOff::Off,
            Self::On => AutoPowerOff::WhenTakenOff,
            Self::Min5 => AutoPowerOff::After(PowerOffTime::Min5),
            Self::Min30 => AutoPowerOff::After(PowerOffTime::Min30),
            Self::Hour1 => AutoPowerOff::After(PowerOffTime::Hour1),
            Self::Hour3 => AutoPowerOff::After(PowerOffTime::Hour3),
        }
    }
}

/// A listening mode on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModeArg {
    /// Noise cancelling.
    Nc,
    /// Ambient sound.
    Ambient,
    /// Wind-noise reduction.
    Wind,
    /// Noise control off.
    Off,
}

impl ModeArg {
    pub(crate) fn mode(self) -> ListeningMode {
        match self {
            Self::Nc => ListeningMode::NoiseCancelling,
            Self::Ambient => ListeningMode::Ambient,
            Self::Wind => ListeningMode::Wind,
            Self::Off => ListeningMode::Off,
        }
    }
}

/// On or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OnOff {
    /// On.
    On,
    /// Off.
    Off,
}

impl OnOff {
    pub(crate) fn is_on(self) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
        }
    }
}

/// A preset of a ten-band equalizer on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TenPresetArg {
    /// Flat.
    Off,
    /// Heavy.
    Heavy,
    /// Clear.
    Clear,
    /// Hard.
    Hard,
    /// Soft.
    Soft,
}

impl TenPresetArg {
    pub(crate) fn preset(self) -> TenBandPreset {
        match self {
            Self::Off => TenBandPreset::Off,
            Self::Heavy => TenBandPreset::Heavy,
            Self::Clear => TenBandPreset::Clear,
            Self::Hard => TenBandPreset::Hard,
            Self::Soft => TenBandPreset::Soft,
        }
    }
}

/// An equalizer preset on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "snake_case")]
pub(crate) enum PresetArg {
    /// Flat.
    Off,
    /// Bright.
    Bright,
    /// Excited.
    Excited,
    /// Mellow.
    Mellow,
    /// Relaxed.
    Relaxed,
    /// Vocal.
    Vocal,
    /// Treble boost.
    TrebleBoost,
    /// Bass boost.
    BassBoost,
    /// Speech.
    Speech,
    /// Manual bands.
    Manual,
    /// Custom slot 1.
    Custom1,
    /// Custom slot 2.
    Custom2,
}

impl PresetArg {
    pub(crate) fn preset(self) -> EqPreset {
        match self {
            Self::Off => EqPreset::Off,
            Self::Bright => EqPreset::Bright,
            Self::Excited => EqPreset::Excited,
            Self::Mellow => EqPreset::Mellow,
            Self::Relaxed => EqPreset::Relaxed,
            Self::Vocal => EqPreset::Vocal,
            Self::TrebleBoost => EqPreset::TrebleBoost,
            Self::BassBoost => EqPreset::BassBoost,
            Self::Speech => EqPreset::Speech,
            Self::Manual => EqPreset::Manual,
            Self::Custom1 => EqPreset::Custom1,
            Self::Custom2 => EqPreset::Custom2,
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use dc_api::Setting;
    use dc_api::oppo::{AncLevel, NoiseMode, OppoEqPreset, OppoSetting};

    use super::*;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn eq_preset_names_use_underscores() {
        let cli = Cli::try_parse_from(["dcx", "set", "x", "eq", "bass_boost"]).unwrap();
        let Command::Set {
            change: Change::Eq { preset },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(preset.preset(), EqPreset::BassBoost);
    }

    // provenance: derived-upstream, ten gains of -6 to 6 (BudsLink sonySocketV2.js L585-665).
    #[test]
    fn eq_ten_bands_take_ten_values_from_minus_6_to_6() {
        let parse = |values: &[&str]| {
            Cli::try_parse_from(["dcx", "set", "x", "eq-ten-bands"].iter().chain(values))
        };
        let cli = parse(&["-6", "0", "1", "2", "3", "4", "5", "6", "-1", "0"]).unwrap();
        let Command::Set {
            change: Change::EqTenBands { bands },
            ..
        } = cli.command
        else {
            panic!("not eq-ten-bands");
        };
        assert_eq!(bands, vec![-6, 0, 1, 2, 3, 4, 5, 6, -1, 0]);
        assert!(parse(&["0"; 9]).is_err());
        assert!(parse(&["0", "0", "0", "0", "0", "0", "0", "0", "0", "7"]).is_err());
    }

    #[test]
    fn eq_bands_take_six_values_from_minus_10_to_10() {
        let cli = Cli::try_parse_from([
            "dcx", "set", "x", "eq-bands", "-10", "0", "1", "2", "3", "10",
        ])
        .unwrap();
        let Command::Set {
            change: Change::EqBands { bands },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(bands, vec![-10, 0, 1, 2, 3, 10]);
        assert!(
            Cli::try_parse_from(["dcx", "set", "x", "eq-bands", "0", "0", "0", "0", "0"]).is_err()
        );
        assert!(
            Cli::try_parse_from(["dcx", "set", "x", "eq-bands", "0", "0", "0", "0", "0", "11"])
                .is_err()
        );
    }

    #[test]
    fn level_is_0_to_20() {
        assert!(
            Cli::try_parse_from(["dcx", "set", "x", "mode", "ambient", "--level", "20"]).is_ok()
        );
        assert!(
            Cli::try_parse_from(["dcx", "set", "x", "mode", "ambient", "--level", "21"]).is_err()
        );
    }

    fn change(args: &[&str]) -> Change {
        let mut all = vec!["dcx", "set", "x"];
        all.extend_from_slice(args);
        let Command::Set { change, .. } = Cli::try_parse_from(all).unwrap().command else {
            panic!("not a set command");
        };
        change
    }

    #[test]
    fn auto_power_off_words_map_to_settings() {
        for (word, want) in [
            ("off", AutoPowerOff::Off),
            ("on", AutoPowerOff::WhenTakenOff),
            ("5m", AutoPowerOff::After(PowerOffTime::Min5)),
            ("30m", AutoPowerOff::After(PowerOffTime::Min30)),
            ("1h", AutoPowerOff::After(PowerOffTime::Hour1)),
            ("3h", AutoPowerOff::After(PowerOffTime::Hour3)),
        ] {
            let Change::AutoPowerOff { when } = change(&["auto-power-off", word]) else {
                panic!("{word}");
            };
            assert_eq!(when.setting(), want, "{word}");
        }
        assert!(Cli::try_parse_from(["dcx", "set", "x", "auto-power-off", "2h"]).is_err());
    }

    #[test]
    fn speak_to_chat_config_needs_at_least_one_part() {
        assert!(Cli::try_parse_from(["dcx", "set", "x", "speak-to-chat-config"]).is_err());
        let Change::SpeakToChatConfig {
            sensitivity,
            duration,
        } = change(&["speak-to-chat-config", "--duration", "off"])
        else {
            panic!("not a config");
        };
        assert_eq!(sensitivity, None);
        assert_eq!(
            duration.map(DurationArg::timeout),
            Some(Speak2ChatTimeout::Off)
        );
    }

    #[test]
    fn touch_sensor_needs_a_side_and_keeps_the_other_unset() {
        assert!(Cli::try_parse_from(["dcx", "set", "x", "touch-sensor"]).is_err());
        assert!(Cli::try_parse_from(["dcx", "set", "x", "touch-sensor", "--left", "x"]).is_err());
        let Change::TouchSensor { left, right } = change(&["touch-sensor", "--left", "nothing"])
        else {
            panic!("not touch");
        };
        assert_eq!(left.map(TouchArg::function), Some(TouchFunction::Nothing));
        assert_eq!(right, None);
        let Change::NoiseControlCycle { cycle } = change(&["noise-control-cycle", "nc-off"]) else {
            panic!("not a cycle");
        };
        assert_eq!(cycle.cycle(), NcCycle::NcOff);
    }

    #[test]
    fn parses_oppo_noise_control() {
        let cli = Cli::try_parse_from(["dc", "set", "studio", "oppo", "noise-control", "anc-high"])
            .unwrap();
        let Command::Set {
            change: Change::Oppo { change },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(
            change.setting(),
            Ok(Setting::Oppo(OppoSetting::NoiseControl(
                NoiseMode::NoiseCancelling {
                    level: Some(AncLevel::High)
                }
            )))
        );
    }

    #[test]
    fn parses_negative_bass_level() {
        use dc_api::oppo::Tone;
        let cli = Cli::try_parse_from(["dc", "set", "studio", "oppo", "bass-level", "-3"]).unwrap();
        let Command::Set {
            change: Change::Oppo { change },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(
            change.setting(),
            Ok(Setting::Oppo(OppoSetting::BassLevel(-3)))
        );
        // A number no earbuds are known to take is refused before anything is sent; the earbuds' own range is checked with
        // what they report (`dc-api`).
        for (name, level) in [("bass-level", "11"), ("bass-level", "-11")] {
            assert!(Cli::try_parse_from(["dc", "set", "x", "oppo", name, level]).is_err());
        }
        assert!(Cli::try_parse_from(["dc", "set", "x", "oppo", "bass-tone", "low", "11"]).is_err());
        assert!(Cli::try_parse_from(["dc", "set", "x", "oppo", "bass-tone", "deep", "1"]).is_err());
        for (word, tone) in [
            ("low", Tone::Low),
            ("middle", Tone::Middle),
            ("high", Tone::High),
        ] {
            let cli =
                Cli::try_parse_from(["dc", "set", "x", "oppo", "bass-tone", word, "-2"]).unwrap();
            let Command::Set {
                change: Change::Oppo { change },
                ..
            } = cli.command
            else {
                panic!("{cli:?}");
            };
            assert_eq!(
                change.setting(),
                Ok(Setting::Oppo(OppoSetting::BassTone(tone, -2)))
            );
        }
    }

    #[test]
    fn parses_oppo_gesture() {
        use dc_api::oppo::{Gesture, GestureAction, Side};
        let cli = Cli::try_parse_from([
            "dc",
            "set",
            "studio",
            "oppo",
            "gesture",
            "right",
            "long-press",
            "noise-control-cycle",
        ])
        .unwrap();
        let Command::Set {
            change: Change::Oppo { change },
            ..
        } = cli.command
        else {
            panic!("{cli:?}");
        };
        assert_eq!(
            change.setting(),
            Ok(Setting::Oppo(OppoSetting::Gesture(
                Side::Right,
                Gesture::LongPress,
                GestureAction::NoiseControlCycle
            )))
        );
        // a word for a function this app has no name for is refused before anything is sent
        assert!(
            Cli::try_parse_from([
                "dc",
                "set",
                "x",
                "oppo",
                "gesture",
                "left",
                "double-tap",
                "4"
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "dc",
                "set",
                "x",
                "oppo",
                "gesture",
                "both",
                "double-tap",
                "none"
            ])
            .is_err()
        );
    }

    #[test]
    fn galaxy_and_oppo_do_not_collide() {
        // the same word under each brand parses to that brand's setting
        let galaxy = Cli::try_parse_from(["dc", "set", "x", "noise-control", "anc"]).unwrap();
        assert!(matches!(
            galaxy.command,
            Command::Set {
                change: Change::Galaxy(_),
                ..
            }
        ));
        let oppo =
            Cli::try_parse_from(["dc", "set", "x", "oppo", "eq-preset", "deep-bass"]).unwrap();
        let Command::Set {
            change: Change::Oppo { change },
            ..
        } = oppo.command
        else {
            panic!("{oppo:?}");
        };
        assert_eq!(
            change.setting(),
            Ok(Setting::Oppo(OppoSetting::EqPreset(OppoEqPreset::DeepBass)))
        );
    }

    fn oppo_change(args: &[&str]) -> Result<Setting, String> {
        let cli = Cli::try_parse_from(args).map_err(|e| e.to_string())?;
        let Command::Set {
            change: Change::Oppo { change },
            ..
        } = cli.command
        else {
            return Err(format!("{cli:?}"));
        };
        change.setting()
    }

    // A preset with no agreed name is chosen by its number, as `dcx status` shows it.
    #[test]
    fn an_oppo_preset_is_a_name_or_a_number() {
        let preset = |word| oppo_change(&["dc", "set", "x", "oppo", "eq-preset", word]);
        let chosen = |p| Ok(Setting::Oppo(OppoSetting::EqPreset(p)));
        assert_eq!(preset("4"), chosen(OppoEqPreset::Unknown(4)));
        assert_eq!(preset("clear-bass"), chosen(OppoEqPreset::ClearBass));
        for word in ["256", "-1", "loud", ""] {
            assert!(preset(word).is_err(), "{word}");
        }
    }

    #[test]
    fn parses_oppo_hearing_profile_and_custom_curve() {
        use dc_api::oppo::{CustomCurve, Feature};
        assert_eq!(
            oppo_change(&["dc", "set", "x", "oppo", "hearing-profile", "off"]),
            Ok(Setting::Oppo(OppoSetting::Switch(
                Feature::HearingProfile,
                false
            )))
        );
        let curve = CustomCurve::new(4, &[-6, 0, 2, 0, 0, 6]).unwrap();
        assert_eq!(
            oppo_change(&[
                "dc",
                "set",
                "x",
                "oppo",
                "eq-custom",
                "4",
                "-6",
                "0",
                "2",
                "0",
                "0",
                "6"
            ]),
            Ok(Setting::Oppo(OppoSetting::CustomEq(curve)))
        );
        let back = [
            "dc",
            "set",
            "x",
            "oppo",
            "eq-custom",
            "4",
            "-2",
            "1",
            "--back",
        ];
        let curve = CustomCurve::new(4, &[-2, 1]).unwrap().put_back();
        assert_eq!(
            oppo_change(&back),
            Ok(Setting::Oppo(OppoSetting::CustomEq(curve)))
        );
        // No gain, or more than ten, is refused before anything is sent.
        assert!(oppo_change(&["dc", "set", "x", "oppo", "eq-custom", "4"]).is_err());
        let eleven = ["0"; 11];
        let mut args = vec!["dc", "set", "x", "oppo", "eq-custom", "4"];
        args.extend(eleven);
        assert!(oppo_change(&args).is_err());
    }
}
