//! The headsets this app knows: USB ids, the one interface it talks to, and what each model has.
//!
//! `docs/headset-id-audit.md` has the sources of every row.

/// How a headset's dongle is talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// `SteelSeries` Arctis Nova 7 with the newer firmware, and Gen 2: the battery is a percentage.
    NovaPercent,
    /// `SteelSeries` Arctis Nova 7 with the first firmware, and Arctis 7+: the battery has five steps.
    NovaSteps,
    /// `SteelSeries` Arctis Nova 5: a percentage, and its answers have another layout.
    NovaFive,
    /// `SteelSeries` Arctis 1 Wireless: one question for the connection and the battery.
    ArctisOne,
    /// `SteelSeries` Arctis 7 of 2018 and 2019: the connection and the battery are two questions.
    ArctisSeven,
    /// `SteelSeries` Arctis Pro Wireless: the same two questions, to its base station.
    ArctisPro,
    /// `SteelSeries` Arctis 9: an answer does not name its question, and its battery is a voltage.
    ArctisNine,
    /// `SteelSeries` Arctis Nova Pro Wireless, to its base station: report 6, the battery in nine steps.
    NovaPro,
    /// Logitech's HID++ 2.0.
    HidPp,
    /// Logitech's newer protocol, through a bridge in the dongle.
    Centurion,
    /// Corsair Void.
    CorsairVoid,
    /// `HyperX` Cloud II Wireless sold under HP's vendor id.
    CloudTwo,
    /// `HyperX` Cloud III S Wireless.
    CloudThreeS,
    /// `HyperX` Cloud III Wireless.
    CloudThree,
    /// `HyperX` Cloud Alpha Wireless.
    CloudAlpha,
    /// Audeze Maxwell: Airoha's RACE in HID reports, its replies asked for.
    AudezeMaxwell,
    /// Sony INZONE over HID: packets with a number each.
    Inzone,
    /// Sony INZONE Buds: the same, with three batteries and one byte for the timer.
    InzoneBuds,
    /// Razer's newer frame, on usage page FF14.
    Razer,
    /// The same on a `BlackShark` V3: asked once, and then it is listened to, because asking for its battery often breaks its
    /// radio link.
    RazerListening,
    /// Razer `BlackShark` V3 X: a frame of its own, in a feature report.
    RazerFeature,
    /// Razer Barracuda and `BlackShark` V2 Pro (2023): the receiver passes questions on only in "remote mode".
    RazerRemote,
    /// Razer `BlackShark` V2 Pro for `PlayStation`: it is only listened to, and asked whether it is linked.
    RazerTells,
    /// Astro A50 of generation 3, over its base: the preset, the balance and the battery in one answer.
    AstroThree,
    /// Astro A50 of generation 4: the same frame with other commands.
    AstroFour,
    /// Astro A50 of generation 5, and A50 X: another frame.
    AstroFive,
}

/// Whether a model has a setting here, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// It can be read and changed.
    Change,
    /// It cannot be used here; the sentence fragment says why.
    No(&'static str),
}

impl Offer {
    /// Whether the setting can be changed.
    #[must_use]
    pub const fn is_change(self) -> bool {
        matches!(self, Offer::Change)
    }
}

/// A setting beside those every headset can have. What each model has and takes is in its [`Model::extras`].
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Extra {
    /// How much of the sounds around you the microphone leaves out.
    NoiseFilter,
    /// Noise cancelling, ambient sound or neither.
    NoiseControl,
    /// How much ambient sound comes through.
    AmbientLevel,
    /// Voices come through more than other ambient sound.
    VoiceFocus,
    /// The balance of game and chat, where the headset takes a change.
    Balance,
    /// Noise control when the headset is switched on.
    StartNoise,
    /// Bluetooth when the headset is switched on.
    StartBluetooth,
    /// Spoken messages of the headset.
    VoicePrompts,
    /// The sound preset, of a headset that has its own numbers for them.
    Preset,
    /// Calls over Bluetooth are kept out.
    BlockCalls,
    /// What the light of the dongle shows.
    DongleLight,
    /// How strong noise cancelling or ambient sound is, of a headset with one level for both.
    NoiseLevel,
    /// What the game does while a call over Bluetooth is on.
    CallSound,
    /// What the function key does.
    FunctionKey,
    /// It saves power when it is not used.
    PowerSaving,
    /// How loud the microphone is.
    MicrophoneLevel,
    /// From which loudness on the microphone sends.
    NoiseGate,
    /// How loud the microphone is on the stream port of a base.
    StreamMicrophone,
    /// The same of the chat.
    StreamChat,
    /// The same of the game.
    StreamGame,
    /// The same of what is plugged into its aux input.
    StreamAux,
}

impl Extra {
    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::NoiseFilter => "Noise filter",
            Self::NoiseControl => "Noise control",
            Self::AmbientLevel => "Ambient sound level",
            Self::VoiceFocus => "Focus on voices",
            Self::Balance => "Balance",
            Self::StartNoise => "Noise control when switched on",
            Self::StartBluetooth => "Bluetooth when switched on",
            Self::VoicePrompts => "Voice prompts",
            Self::Preset => "Equalizer",
            Self::BlockCalls => "Block Bluetooth calls",
            Self::DongleLight => "Light on the dongle",
            Self::NoiseLevel => "Noise control level",
            Self::CallSound => "Game sound during a call",
            Self::FunctionKey => "Function key",
            Self::PowerSaving => "Power saving",
            Self::MicrophoneLevel => "Microphone level",
            Self::NoiseGate => "Noise gate",
            Self::StreamMicrophone => "Stream, microphone",
            Self::StreamChat => "Stream, chat",
            Self::StreamGame => "Stream, game",
            Self::StreamAux => "Stream, aux",
        }
    }
}

/// The values an [`Extra`] takes on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Values {
    /// These, each with its name.
    Named(&'static [(u8, &'static str)]),
    /// 0 is off and 1 is on.
    Switch,
    /// Every level of a range.
    Level {
        /// The lowest.
        min: u8,
        /// The highest.
        max: u8,
    },
    /// 0 is all game and `max` all chat, in steps.
    Balance {
        /// All chat; half of it is even.
        max: u8,
        /// One step.
        step: u8,
    },
}

/// An [`Extra`] of a model, and the values it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraOffer {
    /// Which one.
    pub what: Extra,
    /// Its values.
    pub values: Values,
}

impl ExtraOffer {
    /// Whether it takes a value.
    #[must_use]
    pub fn takes(&self, value: u8) -> bool {
        match self.values {
            Values::Named(all) => all.iter().any(|(v, _)| *v == value),
            Values::Switch => value <= 1,
            Values::Level { min, max } => (min..=max).contains(&value),
            Values::Balance { max, step } => value <= max && value.checked_rem(step) == Some(0),
        }
    }

    /// Every value it takes, in order.
    #[must_use]
    pub fn all(&self) -> Vec<u8> {
        (0..=u8::MAX).filter(|v| self.takes(*v)).collect()
    }

    /// A value in words, also one that it does not take but the headset has.
    #[must_use]
    pub fn words(&self, value: u8) -> String {
        match self.values {
            Values::Named(all) => all.iter().find(|(v, _)| *v == value).map_or_else(
                || {
                    if self.what == Extra::Preset && super::razer_pa::ESPORTS.contains(&value) {
                        "Esports preset".to_owned()
                    } else {
                        format!("Value {value}")
                    }
                },
                |(_, name)| (*name).to_owned(),
            ),
            Values::Switch if value == 0 => "Off".to_owned(),
            Values::Switch => "On".to_owned(),
            Values::Level { max, .. } => format!("{value} of {max}"),
            Values::Balance { max, step } => {
                let even = max.checked_div(2).unwrap_or(0);
                let steps = value.abs_diff(even).checked_div(step).unwrap_or(0);
                match value.cmp(&even) {
                    std::cmp::Ordering::Equal => "Even".to_owned(),
                    std::cmp::Ordering::Less => format!("Game +{steps}"),
                    std::cmp::Ordering::Greater => format!("Chat +{steps}"),
                }
            }
        }
    }
}

/// How a battery voltage is put in words: below each of these (in mV) by two sources' curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Curves {
    /// Source A: below this 10 %, 25 % and 60 % are left.
    pub a: [u16; 3],
    /// The same by source B.
    pub b: [u16; 3],
}

/// Who changed the settings of a model on a real one. None of it was us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tried {
    /// A source did, and the page says nothing about it.
    Seen,
    /// A source did, and the page says that nobody has yet with this app: the models added since 2026-12-26.
    ByOthers,
    /// Nobody was seen to on this very model: the sources only say how.
    ByNobody,
}

/// What the udev rule file gives access to: only an interface of which a source shows that nothing typed passes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxRule {
    /// Every HID interface of the dongle.
    Whole,
    /// Only the interface with this number. Another one can be there while the headset is off, and stays closed.
    Interface(u8),
    /// Nothing.
    Without,
}

/// One headset.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// USB vendor id.
    pub vendor: u16,
    /// USB product ids of its dongle.
    pub products: &'static [u16],
    /// The maker.
    pub maker: &'static str,
    /// The model name.
    pub name: &'static str,
    /// How it is talked to.
    pub family: Family,
    /// The USB interface that is opened. No other is. `None` where its number changes: then the collection and the
    /// report alone tell it.
    pub interface: Option<u8>,
    /// The usage page and usage a top-level collection of that interface must have; usage 0 is any of the page.
    pub usage: (u16, u16),
    /// The output report that interface must take.
    pub report: u8,
    /// Hearing your own voice (sidetone).
    pub sidetone: Offer,
    /// Highest sidetone level; the lowest is 0, which is off.
    pub sidetone_max: u8,
    /// Switching off by itself after some minutes.
    pub power_off: Offer,
    /// The timers that may be set, in minutes; 0 is never. Empty when it cannot be changed.
    pub power_off_choices: &'static [u8],
    /// Whether it reports the position of its game and chat dial.
    pub balance: bool,
    /// For a headset that reports its battery as a voltage.
    pub curves: Option<Curves>,
    /// Who changed its settings on a real one.
    pub tried: Tried,
    /// What the udev rule file gives access to on Linux.
    pub linux_rule: LinuxRule,
    /// Whether it says if its volume limiter is on. It is never changed.
    pub limiter: bool,
    /// Its further settings.
    pub extras: &'static [ExtraOffer],
}

impl Model {
    /// What it takes for a further setting; `None` when it has none here.
    #[must_use]
    pub fn extra(&self, what: Extra) -> Option<&'static ExtraOffer> {
        self.extras.iter().find(|e| e.what == what)
    }
}

const STEELSERIES: u16 = 0x1038;
const LOGITECH: u16 = 0x046D;
const CORSAIR: u16 = 0x1B1C;
const HP: u16 = 0x03F0;

/// `SteelSeries` settings that cannot be read back.
pub(super) const NO_READ_BACK: &str = "this headset does not say what it is set to, so a change could not be \
                            checked";
/// Only one independent source for a command.
pub(super) const ONE_SOURCE: &str = "how to change it on this model is not confirmed yet";
/// No source has a command for it.
pub(super) const NOT_KNOWN: &str = "how to change it on this model is not known";
/// The sources contradict each other.
pub(super) const DISAGREE: &str = "what is known about changing it on this model is contradictory, so Device Center \
                        does not try";

/// 10, 25 and 60 % of the curves, in mV. `docs/headset-id-audit.md`, "Battery words".
const G933_CURVES: Curves = Curves {
    a: [3546, 3592, 3640],
    b: [3570, 3595, 3701],
};
const G733_CURVES: Curves = Curves {
    a: [3500, 3675, 3850],
    b: [3671, 3734, 3859],
};
const G535_CURVES: Curves = Curves {
    a: [3686, 3748, 3889],
    b: [3671, 3734, 3859],
};
const PRO_X_CURVES: Curves = Curves {
    a: [3693, 3760, 3894],
    b: [3671, 3734, 3859],
};

/// The choices of the maker's own app (Linux-Arctis-Manager ce07325,
/// `src/linux_arctis_manager/devices/nova_7_wireless_perc_battery.yaml`, `pm_shutdown`).
const NOVA_MINUTES: &[u8] = &[0, 1, 5, 10, 15, 30, 45, 60, 75, 90];
/// The times of a Nova Pro Wireless, by the number it has for each ([`crate::headsets::nova_pro`]).
const NOVA_PRO_MINUTES: &[u8] = &[0, 1, 5, 10, 15, 30, 60];
/// The values a Logitech headset was seen to accept (`HeadsetControl` daba7f2, `logitech_g535.hpp`,
/// `validateInactiveTime`; `g933-utils` cb79d38, `notes/notes.txt`).
const LOGITECH_MINUTES: &[u8] = &[0, 1, 2, 5, 10, 15, 30];
/// `HyperHeadset` 4575766, `old_cloud_2_doc/Headset_protocol.md`, "Set Auto Power Off".
const HYPERX_MINUTES: &[u8] = &[0, 5, 10, 15, 20, 30];
/// The choices of the maker's app for the later headsets (`HyperBatteryMonitor` 21083dc,
/// `Cloud3WirelessDevice.cs` L85; `cloud3s-web-control` 033125c, `docs/PROTOCOL.md` L91).
const HYPERX_LATER_MINUTES: &[u8] = &[0, 10, 20, 30];
/// The same without "never": the sources send two different values for it to a Cloud III S.
const CLOUD_THREE_S_MINUTES: &[u8] = &[10, 20, 30];

/// The choices, unless the timer cannot be changed.
const fn minutes(offer: Offer, choices: &'static [u8]) -> &'static [u8] {
    match offer {
        Offer::Change => choices,
        Offer::No(_) => &[],
    }
}

const fn logitech(
    products: &'static [u16],
    name: &'static str,
    curves: Curves,
    usage: (u16, u16),
    power_off: Offer,
) -> Model {
    Model {
        vendor: LOGITECH,
        products,
        maker: "Logitech",
        name,
        family: Family::HidPp,
        interface: Some(3),
        usage,
        report: 0x11,
        sidetone: Offer::Change,
        sidetone_max: 100,
        power_off,
        power_off_choices: minutes(power_off, LOGITECH_MINUTES),
        balance: false,
        curves: Some(curves),
        tried: Tried::Seen,
        linux_rule: LinuxRule::Whole,
        limiter: false,
        extras: &[],
    }
}

const fn steelseries(
    products: &'static [u16],
    name: &'static str,
    family: Family,
    settings: Offer,
) -> Model {
    Model {
        vendor: STEELSERIES,
        products,
        maker: "SteelSeries",
        name,
        family,
        interface: Some(3),
        usage: (0xFFC0, 1),
        report: 0,
        sidetone: settings,
        sidetone_max: 3,
        power_off: settings,
        power_off_choices: minutes(settings, NOVA_MINUTES),
        balance: true,
        curves: None,
        tried: Tried::Seen,
        linux_rule: LinuxRule::Whole,
        limiter: false,
        extras: &[],
    }
}

/// A `SteelSeries` headset from before the Nova: only its battery is read.
const fn older_steelseries(
    products: &'static [u16],
    name: &'static str,
    family: Family,
    interface: u8,
) -> Model {
    let mut model = steelseries(products, name, family, Offer::No(NO_READ_BACK));
    model.interface = Some(interface);
    model.usage = (0xFF43, 0x0202);
    model.report = 6;
    model.sidetone_max = 0;
    model.balance = false;
    model
}

const fn hyperx(
    products: &'static [u16],
    name: &'static str,
    family: Family,
    (usage, report): ((u16, u16), u8),
    sidetone: Offer,
    power_off_choices: &'static [u8],
) -> Model {
    Model {
        vendor: HP,
        products,
        maker: "HyperX",
        name,
        family,
        // `HeadsetControl` has 0 for the Cloud II, which in its lists means "the first one found"
        // (`lib/device.hpp` L96, 580e62d). Real ones answer on 3: hex-dump/perihub issue 478 (018B),
        // wushuai0802/myfinder-device-battery issue 4035 (0696).
        interface: Some(3),
        usage,
        report,
        sidetone,
        sidetone_max: if sidetone.is_change() { 1 } else { 0 },
        power_off: Offer::Change,
        power_off_choices,
        balance: false,
        curves: None,
        tried: Tried::Seen,
        linux_rule: LinuxRule::Whole,
        limiter: false,
        extras: &[],
    }
}

/// `model`, on which nobody was seen to change a setting.
const fn untried(mut model: Model) -> Model {
    model.tried = Tried::ByNobody;
    model
}

/// Logitech's HID++ collection for long reports.
const HIDPP_LONG: (u16, u16) = (0xFF43, 0x0202);

/// Every headset this app opens.
pub static MODELS: &[Model] = &[
    steelseries(
        &[0x227E],
        "Arctis Nova 7 Gen 2",
        Family::NovaPercent,
        Offer::Change,
    ),
    // The maker's own description gives all of these the protocol of the Gen 2, word for word
    // (Linux-Arctis-Manager 1ccd4e4, `nova_7_gen2.yaml` L1-L70), the updated WoW Edition, 22AB, too
    // (also Arctis-Sound-Manager 4a0f228, `tests/test_status_offsets_vs_spec.py` L111-L125).
    untried(steelseries(
        &[0x22A1, 0x22A5, 0x22A9, 0x22AB, 0x22AD, 0x229E],
        "Arctis Nova 7 or 7X (newer firmware)",
        Family::NovaPercent,
        Offer::Change,
    )),
    Model {
        sidetone_max: 10,
        ..steelseries(
            &[0x2232, 0x2253],
            "Arctis Nova 5 or 5X",
            Family::NovaFive,
            Offer::Change,
        )
    },
    steelseries(
        &[0x2202, 0x2206, 0x223A, 0x227A],
        "Arctis Nova 7 or 7X",
        Family::NovaSteps,
        Offer::No(NO_READ_BACK),
    ),
    steelseries(
        &[0x220E, 0x2236],
        "Arctis 7+",
        Family::NovaSteps,
        Offer::No(NO_READ_BACK),
    ),
    // Official: SteelSeries' `base_arctis_nova_3_wireless_tx.device` in Linux-Arctis-Manager 1ccd4e4,
    // `base_arctis_nova_3_wireless.yaml` L78-L330: answers and changes as on the Nova 5; that `A3` changes the timer is
    // in `HeadsetControl`, `steelseries_arctis_nova_3p_wireless.hpp` L246. The interface and the ids also in
    // `HeadsetControl` 580e62d, `steelseries_arctis_nova_3p_wireless.hpp`.
    untried(Model {
        sidetone_max: 10,
        balance: false,
        ..steelseries(
            &[0x2269, 0x226D],
            "Arctis Nova 3P or 3X Wireless",
            Family::NovaFive,
            Offer::Change,
        )
    }),
    // The same commit, `arctis_7p_plus.yaml` L9-L22 (with an owner's answer) and `arctis_7x_plus.yaml`; `HeadsetControl` 580e62d,
    // `steelseries_arctis_7_plus.hpp` L28-L31. They have no dial.
    Model {
        balance: false,
        ..steelseries(
            &[0x2212, 0x2216],
            "Arctis 7P+ or 7X+",
            Family::NovaSteps,
            Offer::No(NO_READ_BACK),
        )
    },
    // The same, `nova_7p.yaml` L8-L76; `HeadsetControl`, `steelseries_arctis_nova_7p.hpp` L22. Its dial is for sidetone: a real one
    // always says 64 for the balance (the same file, L11-L12).
    Model {
        balance: false,
        ..steelseries(
            &[0x220A],
            "Arctis Nova 7P",
            Family::NovaSteps,
            Offer::No(NO_READ_BACK),
        )
    },
    // The ids and the interface: `HeadsetControl` 580e62d, `steelseries_arctis_1.hpp` L24-L27, L52, and
    // `Linux-Arctis-Manager` 1ccd4e4, `arctis_1_wireless.yaml` L16-L36. Its other ids have one source each.
    older_steelseries(&[0x12B3, 0x12B6], "Arctis 1 Wireless", Family::ArctisOne, 3),
    // `HeadsetControl` 580e62d, `steelseries_arctis_7.hpp` L26-L28, L58; `Linux-Arctis-Manager` 1ccd4e4,
    // `arctis_7.yaml` L13-L29 (interface 5 also from an owner's log of a 12AD).
    older_steelseries(&[0x1260, 0x12AD], "Arctis 7", Family::ArctisSeven, 5),
    // The base station: `Linux-Arctis-Manager` 1ccd4e4, `arctis_pro_wireless.yaml` L8-L28, and torvalds/linux c912c0c,
    // `hid-steelseries-arctis.c` L350-L355 (interface 0).
    Model {
        usage: (0xFF00, 1),
        report: 0,
        ..older_steelseries(&[0x1290], "Arctis Pro Wireless", Family::ArctisPro, 0)
    },
    // steelmc 7f97b20b, `arctis/src/protocol.rs` L6-L14, `arctis/udev/70-arctis.rules` L2: a real transmitter, each setting
    // changed, read back and put back, but with the headset off (`README.md` L43), so nobody has heard a change yet. Interface 0 also in `HeadsetControl` and the Linux driver.
    untried(Model {
        interface: Some(0),
        balance: false,
        ..steelseries(&[0x12C2], "Arctis 9", Family::ArctisNine, Offer::Change)
    }),
    // Official: SteelSeries' `base_arctis_nova_pro_wireless.device` in Linux-Arctis-Manager 1ccd4e4, with
    // `nova_pro_wireless.yaml` L1-L20 (the ids and the interface). Also `HeadsetControl` 580e62d. The usage:
    // late-autumn-gif/mousedock, `HeadsetExpansion.SteelSeries.cs` L67-L69; ushineko/sanshoku, `driver.go` L48, L161 (a real 12E5).
    untried(Model {
        interface: Some(4),
        report: 6,
        balance: false,
        power_off_choices: NOVA_PRO_MINUTES,
        ..steelseries(
            &[0x12E0, 0x12E5, 0x225D],
            "Arctis Nova Pro Wireless",
            Family::NovaPro,
            Offer::Change,
        )
    }),
    logitech(
        &[0x0AB5, 0x0AFE],
        "G733",
        G733_CURVES,
        HIDPP_LONG,
        Offer::Change,
    ),
    logitech(&[0x0A5B], "G933", G933_CURVES, HIDPP_LONG, Offer::Change),
    logitech(
        &[0x0A87],
        "G935",
        G933_CURVES,
        HIDPP_LONG,
        // Read and set on a real one: g935-linux d2ec7e7, `g935-control.py` L506-L507, L1139-L1155.
        Offer::Change,
    ),
    logitech(
        &[0x0AC4],
        "G535",
        G535_CURVES,
        (0x000C, 1),
        // Its owner's work: `HeadsetControl` 580e62d, `logitech_g535.hpp` L84-L110.
        Offer::Change,
    ),
    logitech(
        &[0x0ABA],
        "PRO X Wireless",
        PRO_X_CURVES,
        HIDPP_LONG,
        // Set and read back on a real one, whose feature is at index 6, not the 7 `HeadsetControl` has:
        // famulus 049be0b, `crates/drivers/tests/recordings/logitech-headset.jsonl` L24-L25, L50-L57.
        Offer::Change,
    ),
    // Read and set on a real one: g-lite 584433c, `docs/research/prox2.md` L68-L82, and its report
    // `prox2-0af7-20261211-0039.txt` (interface 3, FFA0:0001, report 51).
    Model {
        family: Family::Centurion,
        curves: None,
        report: 0x51,
        ..logitech(
            &[0x0AF7],
            "PRO X 2 LIGHTSPEED",
            PRO_X_CURVES,
            (0xFFA0, 1),
            Offer::Change,
        )
    },
    Model {
        vendor: CORSAIR,
        products: &[0x0A51, 0x0A55, 0x0A75],
        maker: "Corsair",
        name: "Void Elite Wireless",
        family: Family::CorsairVoid,
        interface: Some(3),
        usage: (0xFFC5, 1),
        report: 0xC9,
        sidetone: Offer::No(DISAGREE),
        sidetone_max: 0,
        power_off: Offer::No(NOT_KNOWN),
        power_off_choices: &[],
        balance: false,
        curves: None,
        tried: Tried::Seen,
        linux_rule: LinuxRule::Whole,
        limiter: false,
        extras: &[],
    },
    hyperx(
        &[0x018B, 0x0696],
        "Cloud II Wireless",
        Family::CloudTwo,
        ((0xFF90, 0x0303), 0x06),
        Offer::Change,
        HYPERX_MINUTES,
    ),
    // 06BE is the first revision of the same dongle (`cloud3s-web-control` 033125c, `docs/PROTOCOL.md`
    // L22-L23; `HyperHeadset` 4575766, `cloud_iii_s_wireless.rs` L9).
    hyperx(
        &[0x02CC, 0x06BE],
        "Cloud III S Wireless",
        Family::CloudThreeS,
        ((0x01C0, 1), 0x0C),
        Offer::Change,
        CLOUD_THREE_S_MINUTES,
    ),
    hyperx(
        &[0x05B7],
        "Cloud III Wireless",
        Family::CloudThree,
        ((0xFF13, 1), 0x66),
        Offer::Change,
        HYPERX_LATER_MINUTES,
    ),
    // A later dongle of the same headset (`HyperHeadset` 4575766, `cloud_iii_wireless.rs` L9;
    // `headset-firmware-re` 2d30dba, `usb-and-hid.md`, 4.5).
    untried(hyperx(
        &[0x0C9D],
        "Cloud III Wireless",
        Family::CloudThree,
        ((0xFF13, 1), 0x66),
        Offer::Change,
        HYPERX_LATER_MINUTES,
    )),
    // Real ones: s0ng1v/Octans issues 51 and 52 (interface 3, FF43:0202, 31 bytes each way).
    hyperx(
        &[0x098D],
        "Cloud Alpha Wireless",
        Family::CloudAlpha,
        ((0xFF43, 0x0202), 0x21),
        Offer::No(ONE_SOURCE),
        HYPERX_LATER_MINUTES,
    ),
    super::maxwell::PS_DONGLE,
    super::maxwell::XBOX_DONGLE,
    super::maxwell::SECOND_XBOX_DONGLE,
    super::maxwell::SECOND_PS_DONGLE,
    super::inzone::H9_II,
    super::inzone::BUDS,
    super::inzone::H5,
    super::razer::HYPERSPEED,
    super::razer::CHROMA,
    super::razer::KRAKEN,
    super::razer::V3_PRO,
    super::razer::V3,
    super::razer::V3_X,
    super::razer_pa::X,
    super::razer_pa::X_OTHER,
    super::razer_pa::BARRACUDA,
    super::razer_pa::BARRACUDA_NEWER,
    super::razer_pa::PRO,
    super::razer_pa::V2_PRO,
    super::razer_pa::V2_PRO_OTHERS,
    super::razer_pa::V2_PRO_PS,
    super::astro::FOUR,
    super::astro::THREE,
    super::astro::FIVE,
    super::astro::X,
];

impl Model {
    /// Whether [`Self::report`] is a feature report, not an output report.
    #[must_use]
    pub const fn asks_in_a_feature(&self) -> bool {
        matches!(self.family, Family::RazerFeature)
    }

    /// Whether it is an Astro A50.
    #[must_use]
    pub const fn is_astro(&self) -> bool {
        matches!(
            self.family,
            Family::AstroThree | Family::AstroFour | Family::AstroFive
        )
    }

    /// Whether it says that the headset is off. The base of some answers the same when it is.
    #[must_use]
    pub const fn tells_when_off(&self) -> bool {
        !matches!(self.family, Family::AstroThree | Family::AstroFive)
    }

    /// Whether a change is lost when the base loses power. Saving is a command of its own that saves everything, also what
    /// other programs changed, so it is not sent.
    #[must_use]
    pub const fn forgets(&self) -> bool {
        matches!(self.family, Family::AstroThree | Family::AstroFour)
    }

    /// Whether a collection with this page and usage is the listed one.
    #[must_use]
    pub const fn is_on(&self, page: u16, usage: u16) -> bool {
        self.usage.0 == page && (self.usage.1 == 0 || self.usage.1 == usage)
    }
}

/// The model of a dongle.
#[must_use]
pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.vendor == vendor && m.products.contains(&product))
}
