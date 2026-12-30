//! The headsets this app knows: USB ids, the one interface it talks to, and what each model has.
//!
//! `docs/headset-id-audit.md` has the sources of every row.

pub use super::extras::{Extra, ExtraOffer, Values};
use super::nova_offers::{
    ARCTIS_NINE, ARCTIS_PRO, G93X, G325, G522, G733, GAME_BUDS, NOVA_ELITE, NOVA_FIVE, NOVA_PRO,
    NOVA_SEVEN, NOVA_THREE, PRO_X_2, PRO_X_3,
};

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
    /// `SteelSeries` Arctis Nova Elite and Nova Pro Omni, to their base station: as a Nova Pro Wireless, but report 1, a percentage and
    /// noise control that can be changed.
    NovaElite,
    /// `SteelSeries` Arctis `GameBuds`: two earbuds, and all that can be read in one answer.
    GameBuds,
    /// Logitech's HID++ 2.0.
    HidPp,
    /// Logitech's newer protocol, through a bridge in the dongle.
    Centurion,
    /// The same with an address in each frame, and later layouts of the settings.
    CenturionLater,
    /// Corsair Void.
    CorsairVoid,
    /// The newer Corsair headsets, which are asked for one number at a time.
    CorsairNew,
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
/// A Nova 7P.
const DIAL_FOR_SIDETONE: &str = "it is set with the dial on the headset";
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
/// Of the third G733 the maker's app has a battery model (`battery-hub` b4062f7d, `src/main/hid/drivers/table.js` L133-L142: G HUB, `battery.xml` of `g733_0b1f`).
const G733_THIRD_CURVES: Curves = Curves {
    a: [3681, 3734, 3837],
    b: [3681, 3734, 3837],
};
/// `HeadsetControl` 17fc34f, `protocols/logitech_calibrations.hpp` L57-L59; `g933-utils` cb79d38, `libg933/src/maps/0A66/discharging.csv`, measured on a real one.
const G533_CURVES: Curves = Curves {
    a: [3703, 3770, 3920],
    b: [3590, 3680, 3768],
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
/// The times of an Arctis Pro Wireless, which counts in tens (Linux-Arctis-Manager 1ccd4e4, `base_arctis_pro_wireless.yaml` L35-L39).
const PRO_MINUTES: &[u8] = &[0, 10, 20, 30, 60, 90, 120];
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

/// A later Logitech headset. The number of its dongle, its settings and its frames: `HeadsetControl` 17fc34f, the file of each in
/// `lib/devices/`, with answers of a real one in `tests/test_protocols.cpp` L1700-L2520.
const fn later_logitech(
    products: &'static [u16],
    name: &'static str,
    extras: &'static [ExtraOffer],
) -> Model {
    let mut model = logitech(products, name, PRO_X_CURVES, (0xFFA0, 1), Offer::Change);
    model.family = Family::CenturionLater;
    model.curves = None;
    model.report = 0x50;
    model.sidetone_max = super::guard::addressed::SIDETONE_MAX;
    model.tried = Tried::ByOthers;
    // No source lists what else passes its interfaces.
    model.linux_rule = LinuxRule::Without;
    model.extras = extras;
    model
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

/// A `SteelSeries` headset with a base station of the later kind. Its sidetone and microphone level cannot be read.
const fn elite(products: &'static [u16], name: &'static str) -> Model {
    let mut model = steelseries(products, name, Family::NovaElite, Offer::Change);
    model.report = 1;
    model.sidetone = Offer::No(NO_READ_BACK);
    model.sidetone_max = 0;
    model.balance = false;
    model.power_off_choices = NOVA_PRO_MINUTES;
    model.extras = &NOVA_ELITE;
    model.linux_rule = LinuxRule::Interface(3);
    model.tried = Tried::ByNobody;
    model
}

/// `model`, on which nobody was seen to change a setting.
const fn untried(mut model: Model) -> Model {
    model.tried = Tried::ByNobody;
    model
}

/// Logitech's HID++ collection for long reports.
const HIDPP_LONG: (u16, u16) = (0xFF43, 0x0202);

/// Its settings are taken only in "software mode", which switches off what the headset does by itself.
const SOFTWARE_MODE: &str = "it takes changes only in a mode in which its own buttons stop working, so Device Center does not try";

/// A newer Corsair headset: its battery alone. Only the interface with the settings gets a rule, and only where a source says what is on it.
const fn newer_corsair(products: &'static [u16], name: &'static str, interface: u8) -> Model {
    Model {
        vendor: CORSAIR,
        products,
        maker: "Corsair",
        name,
        family: Family::CorsairNew,
        interface: Some(interface),
        usage: (0xFF42, 1),
        report: 0x02,
        sidetone: Offer::No(SOFTWARE_MODE),
        sidetone_max: 0,
        power_off: Offer::No(SOFTWARE_MODE),
        power_off_choices: &[],
        balance: false,
        curves: None,
        tried: Tried::Seen,
        linux_rule: if matches!(products, [0x2A02 | 0x0A97 | 0x2A1A]) {
            LinuxRule::Without
        } else {
            LinuxRule::Interface(interface)
        },
        limiter: false,
        extras: &[],
    }
}

/// An older wireless Void: the battery of the Void Elite's question. Its ids and names are those of torvalds/linux c912c0c,
/// `drivers/hid/hid-corsair-void.c` L791-L810, and each is also in Sapd/HeadsetControl 8607b29, `corsair_void_rich.hpp`
/// L31-L35, which opens interface 3 for the battery.
const fn older_void(products: &'static [u16], name: &'static str) -> Model {
    Model {
        vendor: CORSAIR,
        products,
        maker: "Corsair",
        name,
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
        linux_rule: LinuxRule::Interface(3),
        limiter: false,
        extras: &[],
    }
}

/// Every headset this app opens.
pub static MODELS: &[Model] = &[
    Model {
        extras: &NOVA_SEVEN,
        ..steelseries(
            &[0x227E],
            "Arctis Nova 7 Gen 2",
            Family::NovaPercent,
            Offer::Change,
        )
    },
    // The maker's own description gives all of these the protocol of the Gen 2, word for word
    // (Linux-Arctis-Manager 1ccd4e4, `nova_7_gen2.yaml` L1-L70), the updated WoW Edition, 22AB, too
    // (also Arctis-Sound-Manager 4a0f228, `tests/test_status_offsets_vs_spec.py` L111-L125).
    untried(Model {
        extras: &NOVA_SEVEN,
        ..steelseries(
            &[0x22A1, 0x22A5, 0x22A9, 0x22AB, 0x22AD, 0x229E],
            "Arctis Nova 7 or 7X (newer firmware)",
            Family::NovaPercent,
            Offer::Change,
        )
    }),
    Model {
        sidetone_max: 10,
        extras: &NOVA_FIVE,
        ..steelseries(
            // The white 5X, 2264: `nova_5.yaml` L18-L27 there, and Arctis-Sound-Manager cf5ece8, `devices/nova_5.yaml` L18.
            &[0x2232, 0x2253, 0x2264],
            "Arctis Nova 5 or 5X",
            Family::NovaFive,
            Offer::Change,
        )
    },
    // The same description names them, too (`nova_7_gen2.yaml` L67-L83). Its dial is for sidetone, which cannot be set, and the balance is
    // always 64: `HeadsetControl` 17fc34f, `steelseries_arctis_nova_7p.hpp` L10-L24.
    untried(Model {
        sidetone: Offer::No(DIAL_FOR_SIDETONE),
        sidetone_max: 0,
        balance: false,
        extras: &NOVA_SEVEN,
        ..steelseries(
            &[0x2298, 0x22A7],
            "Arctis Nova 7P (newer firmware)",
            Family::NovaPercent,
            Offer::Change,
        )
    }),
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
        extras: &NOVA_THREE,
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
    // `Linux-Arctis-Manager` 1ccd4e4, `arctis_1_wireless.yaml` L3-L36, which has the Cyberpunk 2077 edition, 12D0 and 12D2, from SteelSeries'
    // `arctis-1w-tx`.
    older_steelseries(
        &[0x12B3, 0x12B6, 0x12D0, 0x12D2],
        "Arctis 1 Wireless",
        Family::ArctisOne,
        3,
    ),
    // `HeadsetControl` 580e62d, `steelseries_arctis_1.hpp` L24-L29; Arctis-Sound-Manager cf5ece8, `devices/arctis_1_wireless.yaml` L10-L14.
    older_steelseries(
        &[0x12D5, 0x12D7],
        "Arctis 7P or 7X Wireless",
        Family::ArctisOne,
        3,
    ),
    // `HeadsetControl` 580e62d, `steelseries_arctis_7.hpp` L26-L28, L58; `Linux-Arctis-Manager` 1ccd4e4,
    // `arctis_7.yaml` L13-L29 (interface 5 also from an owner's log of a 12AD).
    older_steelseries(&[0x1260, 0x12AD], "Arctis 7", Family::ArctisSeven, 5),
    // The base station: `Linux-Arctis-Manager` 1ccd4e4, `arctis_pro_wireless.yaml` L8-L28, and torvalds/linux c912c0c,
    // `hid-steelseries-arctis.c` L350-L355 (interface 0).
    // What it says of its settings, and how they are changed: SteelSeries' `arctis-pro-wireless.device` in the same project,
    // `base_arctis_pro_wireless.yaml` L17-L160, with an owner's answer in `arctis_pro_wireless.yaml` L21-L22.
    untried(Model {
        usage: (0xFF00, 1),
        report: 0,
        sidetone: Offer::Change,
        sidetone_max: 9,
        power_off: Offer::Change,
        power_off_choices: PRO_MINUTES,
        extras: &ARCTIS_PRO,
        ..older_steelseries(&[0x1290], "Arctis Pro Wireless", Family::ArctisPro, 0)
    }),
    // steelmc 7f97b20b, `arctis/src/protocol.rs` L6-L14, `arctis/udev/70-arctis.rules` L2: a real transmitter, each setting
    // changed, read back and put back, but with the headset off (`README.md` L43), so nobody has heard a change yet. Interface 0 also in `HeadsetControl` and the Linux driver.
    untried(Model {
        interface: Some(0),
        balance: false,
        extras: &ARCTIS_NINE,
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
        extras: &NOVA_PRO,
        ..steelseries(
            &[0x12E0, 0x12E5, 0x225D],
            "Arctis Nova Pro Wireless",
            Family::NovaPro,
            Offer::Change,
        )
    }),
    // Official: SteelSeries' `base_arctis_nova_elite_tx.device`, which `arctis_nova_pro_omni_tx.device` includes, in the same project,
    // `base_arctis_nova_elite.yaml`, `nova_elite.yaml` L36-L58 and `nova_pro_omni.yaml` L190-L212 (the ids and the interface). A real Omni:
    // `HeadsetControl` 17fc34f, `steelseries_arctis_nova_pro_omni.hpp`; Arctis-Sound-Manager cf5ece8, `devices/nova_pro_omni.yaml` L1-L36.
    // Beside the listed interface each has only one with media keys (the same file, L21-L25; `devices/nova_elite.yaml` L255-L275).
    elite(&[0x2244, 0x2270], "Arctis Nova Elite"),
    // Only while the switch of its base is on USB-1.
    elite(&[0x2290], "Arctis Nova Pro Omni"),
    // Official: SteelSeries' `base_arctis_gamebuds_dongle.device` in the same project, `base_arctis_gamebuds_dongle.yaml`. The interface, on a
    // real one: `HeadsetControl` 17fc34f, `steelseries_arctis_gamebuds.hpp`; Arctis-Sound-Manager cf5ece8, `devices/gamebuds.yaml` L15-L32.
    untried(Model {
        sidetone: Offer::No(NO_READ_BACK),
        sidetone_max: 0,
        balance: false,
        extras: &GAME_BUDS,
        linux_rule: LinuxRule::Interface(3),
        ..steelseries(
            &[0x230A, 0x2317],
            "Arctis GameBuds",
            Family::GameBuds,
            Offer::Change,
        )
    }),
    // Official: SteelSeries' `base_arctis_nova_4_tx.device` in the same project, `base_arctis_nova_4.yaml`. Nobody has seen its interface, so
    // the collection alone tells it.
    Model {
        interface: None,
        linux_rule: LinuxRule::Without,
        ..steelseries(
            &[0x12F2, 0x12F6],
            "Arctis Nova 4 or 4X",
            Family::NovaSteps,
            Offer::No(NO_READ_BACK),
        )
    },
    Model {
        extras: &G733,
        ..logitech(
            &[0x0AB5, 0x0AFE],
            "G733",
            G733_CURVES,
            HIDPP_LONG,
            Offer::Change,
        )
    },
    // `HeadsetControl` 17fc34f, `logitech_g633_g933_935.hpp` L38; `OpenRGB` 04aeccb4, `LogitechControllerDetect.cpp` L105. Its timer: `g-lite` c73c2212,
    // `app/FoundDevice.cs` L145-L153.
    Model {
        // Nobody is on record who changed something on one.
        tried: Tried::ByNobody,
        extras: &G733,
        ..logitech(
            &[0x0B1F],
            "G733",
            G733_THIRD_CURVES,
            HIDPP_LONG,
            Offer::Change,
        )
    },
    Model {
        extras: &G93X,
        ..logitech(&[0x0A5B], "G933", G933_CURVES, HIDPP_LONG, Offer::Change)
    },
    Model {
        extras: &G93X,
        ..logitech(
            &[0x0A87],
            "G935",
            G933_CURVES,
            HIDPP_LONG,
            // Read and set on a real one: g935-linux d2ec7e7, `g935-control.py` L506-L507, L1139-L1155.
            Offer::Change,
        )
    },
    // Only its battery: `HeadsetControl` and `g933-utils` send different bytes for the sidetone, and the timer is the first one's alone.
    Model {
        sidetone: Offer::No(DISAGREE),
        sidetone_max: 0,
        ..logitech(
            &[0x0A66],
            "G533",
            G533_CURVES,
            HIDPP_LONG,
            Offer::No(ONE_SOURCE),
        )
    },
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
        extras: &PRO_X_2,
        report: 0x51,
        ..logitech(
            &[0x0AF7],
            "PRO X 2 LIGHTSPEED",
            PRO_X_CURVES,
            (0xFFA0, 1),
            Offer::Change,
        )
    },
    later_logitech(&[0x0B18], "G522 LIGHTSPEED", &G522),
    later_logitech(&[0x0B21], "G325 LIGHTSPEED", &G325),
    later_logitech(&[0x0B45], "PRO X 3 LIGHTSPEED", &PRO_X_3),
    // Only its battery: `HeadsetControl` 17fc34f, `logitech_astro_a20x.hpp`, answers of a real one on Windows.
    Model {
        maker: "Astro",
        interface: Some(5),
        sidetone: Offer::No(ONE_SOURCE),
        sidetone_max: 0,
        power_off: Offer::No(ONE_SOURCE),
        power_off_choices: &[],
        ..later_logitech(&[0x0B35], "A20 X", &[])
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
    // Which interface, and what is on it: `HeadsetControl` 17fc34f, `corsair_virtuoso_xt.hpp`; `HS80_Control` 7164ead8, `docs/PROTOCOL.md` L18-L25, where the keys
    // are on another one. 0A40: `battery-hub` b4062f7d, `src/main/hid/drivers/table.js` L1141-L1148 (a scan of a real one), and `OpenLinkHub` 4bf0a06, `devices.go` L938.
    newer_corsair(&[0x0A64], "Virtuoso RGB Wireless XT", 3),
    newer_corsair(&[0x0A3E, 0x0A40], "Virtuoso RGB Wireless SE", 3),
    newer_corsair(&[0x0A6B], "HS80 RGB Wireless", 3),
    // `corsair_void_v2w.hpp`; the usage: `table.js` L1077-L1093 (a real Void Wireless v2 on Windows).
    newer_corsair(&[0x2A08], "Void Wireless v2", 4),
    newer_corsair(&[0x2A02], "Virtuoso MAX Wireless", 4),
    newer_corsair(&[0x0A97], "HS80 MAX Wireless", 4),
    // Its second receiver, on another interface; read and charging seen on a real one: HeyOkay/HaloBattery ee15d11b,
    // `docs/protocols.md` L76; `OpenLinkHub` cad8201d, `hs80maxV2dongle`.
    newer_corsair(&[0x2A1A], "HS80 MAX Wireless v2", 3),
    older_void(&[0x0A2B, 0x1B23, 0x1B27], "Void Wireless"),
    older_void(&[0x0A14, 0x0A16, 0x0A1A], "Void Pro Wireless"),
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
    Model {
        extras: &[super::extras::offer_of(Extra::VoicePrompts, Values::Switch)],
        ..hyperx(
            &[0x098D],
            "Cloud Alpha Wireless",
            Family::CloudAlpha,
            ((0xFF43, 0x0202), 0x21),
            // `05` is the sidetone for HyperHeadset, and the muted microphone for Ungenuity.
            Offer::No(DISAGREE),
            HYPERX_LATER_MINUTES,
        )
    },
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
        matches!(
            self.family,
            // An Arctis 9: steelmc 7f97b20b, `arctis/README.md` L35.
            // An Arctis Pro Wireless: the sources disagree on how it keeps something (`09` or `90`), so it is not told to.
            Family::AstroThree | Family::AstroFour | Family::ArctisNine | Family::ArctisPro
        )
    }

    /// Which of its further settings nobody is known to have changed on this very model, although others of it were.
    #[must_use]
    pub fn not_tried(&self) -> Option<&'static str> {
        if self.products == [0x227E] {
            // The equalizer was, on its sister 2298 (loteran/Arctis-Sound-Manager cf5ece8, `CHANGELOG.md` L1656).
            Some("the microphone level, the light, Bluetooth and the equalizers")
        } else if self.products == [0x0A87] {
            Some("the equalizer")
        } else {
            None
        }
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
