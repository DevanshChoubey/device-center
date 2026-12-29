//! The headset guard: which reports this app may send, and which it must never send.
//!
//! [`encode`] is the only way to make a [`Frame`], and the access code writes nothing but a [`Frame`].
//! It refuses a request the model does not take, and checks the finished bytes against [`SENT`] and
//! [`NEVER_SENT`] again, so a wrong builder cannot get past the lists.

use thiserror::Error;

use super::arctis_nine::SIDETONES;
use super::centurion::BRIDGE;
use super::models::{Family, Model};

pub mod addressed;
pub mod astro;
pub mod inzone;
pub mod logitech;
pub mod maxwell;
pub mod nine;
pub mod nova;
pub mod pro_x_2;
pub mod razer;
pub mod razer_pa;
pub mod razer_x;

/// The software id in every HID++ request; the reply carries it back. Linux's own driver uses 1.
pub(crate) const SOFTWARE_ID: u8 = 0x0D;
/// HID++ feature: sidetone.
pub const FEATURE_SIDETONE: u16 = 0x8300;
/// HID++ feature: battery voltage and power-off timer.
pub const FEATURE_ADC: u16 = 0x1F20;

/// The same for the PRO X 2: the bridge in its dongle, behind which the headset has the others.
pub const FEATURE_BRIDGE: u16 = 0x0003;
/// Battery.
pub const FEATURE_BATTERY: u16 = 0x0104;
/// Power-off timer.
pub const FEATURE_TIMER: u16 = 0x0108;
/// Sidetone.
pub const FEATURE_VOICE: u16 = 0x0604;

/// What can be asked of a dongle. Nothing else can be put in a [`Frame`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Battery and connection; on the `SteelSeries` models the balance too.
    Status,
    /// Whether it is charging, where that is a question of its own.
    Charging,
    /// Whether the headset is connected, where that is a question of its own.
    Connection,
    /// What a receiver is asked first, so that it passes questions on: 0 and 1 (Corsair).
    Wake(u8),
    /// The current sidetone level.
    Sidetone,
    /// Change the sidetone level.
    SetSidetone(u8),
    /// The current power-off timer.
    PowerOff,
    /// Change the power-off timer, in minutes; 0 is never.
    SetPowerOff(u8),
    /// Keep the settings after the headset is switched off (`SteelSeries`).
    Save,
    /// HID++: at which index the headset has a feature. The other HID++ requests need it.
    FindFeature(u16),
}

/// A HID++ feature found on a headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feature {
    /// Which feature.
    pub id: u16,
    /// Its index on this headset, never 0.
    pub index: u8,
    /// Its version.
    pub version: u8,
}

/// A report that may be written. Only [`encode`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    bytes: Vec<u8>,
}

impl Frame {
    /// Only [`super::unread::encode`] calls this, with bytes that it checked.
    pub(super) fn unread(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// A report of the short visit that one Corsair headset is allowed: only [`crate::corsair_visit`] makes those.
    #[must_use]
    pub fn of_visit(frame: &crate::corsair_visit::Frame) -> Self {
        let mut bytes = frame.bytes().to_vec();
        // [`Self::padded`] fills it up again.
        bytes.truncate(
            bytes
                .iter()
                .rposition(|b| *b != 0)
                .map_or(0, |at| at.saturating_add(1)),
        );
        Self { bytes }
    }

    /// The report id (0 when the interface numbers none) and the bytes, zero-padded to `length`, the
    /// length the interface declares for this report. `None` if the bytes do not fit.
    #[must_use]
    pub fn padded(&self, length: usize) -> Option<Vec<u8>> {
        let whole = length.checked_add(1)?;
        if self.bytes.len() > whole {
            return None;
        }
        let mut out = self.bytes.clone();
        out.resize(whole, 0);
        Some(out)
    }

    /// The report id and the bytes, without padding.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The report id.
    #[must_use]
    pub fn report(&self) -> u8 {
        self.bytes.first().copied().unwrap_or(0)
    }
}

/// One independent source of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof {
    /// Project, file and line, with the commit.
    pub url: &'static str,
    /// Whether it was seen on a real headset (a capture, or a change read back or tried by its owner).
    pub real: bool,
}

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Which families take it.
    pub families: &'static [Family],
    /// The command: `SteelSeries` and `HyperX`, the command byte; Corsair, the first two bytes; HID++, the
    /// feature id with the function in the last two hex digits.
    pub command: u32,
    /// What it does.
    pub name: &'static str,
    /// Whether it changes the headset.
    pub changes: bool,
    /// The values its argument may have; `None` when it has none.
    pub values: Option<(u8, u8)>,
    /// Two independent sources. One of them is official ([`crate::sources`]), or at least one is from a real headset.
    pub proofs: [Proof; 2],
}

/// A command that must never be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// Which families have it.
    pub families: &'static [Family],
    /// The command: `SteelSeries` and `HyperX`, the command byte; Corsair, the first two bytes; HID++, the
    /// feature id with the function in the last two hex digits.
    pub command: u32,
    /// What it is called.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// A HID++ command: a feature and one of its functions.
const fn call(feature: u32, function: u32) -> u32 {
    (feature << 8) | function
}

const NOVA: &[Family] = &[Family::NovaPercent, Family::NovaSteps, Family::NovaFive];
const NOVA_PERCENT: &[Family] = &[Family::NovaPercent];
const NOVA_FIVE: &[Family] = &[Family::NovaFive];
const ARCTIS_ONE: &[Family] = &[Family::ArctisOne];
const ARCTIS_SEVEN: &[Family] = &[Family::ArctisSeven];
const OLDER_ARCTIS: &[Family] = &[Family::ArctisOne, Family::ArctisSeven];
const ARCTIS_PRO: &[Family] = &[Family::ArctisPro];
const ARCTIS_NINE: &[Family] = &[Family::ArctisNine];
const NOVA_PRO: &[Family] = &[Family::NovaPro];
const NOVA_ELITE: &[Family] = &[Family::NovaElite];
const GAME_BUDS: &[Family] = &[Family::GameBuds];
const LATEST: &[Family] = &[Family::NovaElite, Family::GameBuds];
const HIDPP: &[Family] = &[Family::HidPp];
const CENTURION: &[Family] = &[Family::Centurion];
const CENTURION_LATER: &[Family] = &[Family::CenturionLater];
const BOTH_CENTURIONS: &[Family] = &[Family::Centurion, Family::CenturionLater];
const VOID: &[Family] = &[Family::CorsairVoid];
const CORSAIR_NEW: &[Family] = &[Family::CorsairNew];
const CLOUD_TWO: &[Family] = &[Family::CloudTwo];
const CLOUD_THREE: &[Family] = &[Family::CloudThreeS];
const CLOUD_THREE_WIRELESS: &[Family] = &[Family::CloudThree];
const CLOUD_ALPHA: &[Family] = &[Family::CloudAlpha];

/// `Sapd/HeadsetControl`, daba7f2, GPL-3.0-or-later.
macro_rules! hc {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/daba7f23f2a831d7c12ed0607d55abdec5b1de40/lib/devices/",
            $at
        )
    };
}
/// `torvalds/linux`, c912c0c, GPL-2.0-or-later.
macro_rules! linux {
    ($at:literal) => {
        concat!(
            "https://github.com/torvalds/linux/blob/c912c0c963de8cfd561de2f7711a06eb3a623f6c/drivers/hid/",
            $at
        )
    };
}
/// `elegos/Linux-Arctis-Manager`, ce07325, GPL-3.0: `SteelSeries`' own device specification, retold.
macro_rules! lam {
    ($at:literal) => {
        concat!(
            "https://github.com/elegos/Linux-Arctis-Manager/blob/ce07325875830e0d00a07d228de6fb7636fe37ef/daemon/device-configs/",
            $at
        )
    };
}
/// `loteran/Arctis-Sound-Manager`, 4da851b, GPL-3.0-or-later: replies of real headsets.
macro_rules! asm {
    ($at:literal) => {
        concat!(
            "https://github.com/loteran/Arctis-Sound-Manager/blob/4da851bd52cad63db6ecb49f394b22004ebc422b/",
            $at
        )
    };
}
/// `ashkitten/g933-utils`, cb79d38, MIT: captures of a real G933.
macro_rules! g933 {
    ($at:literal) => {
        concat!(
            "https://github.com/ashkitten/g933-utils/blob/cb79d38eb1361edd4923c2d3145e388fa979d5d1/notes/",
            $at
        )
    };
}
/// `pwr-Solaar/Solaar`, e7304c4, GPL-2.0-or-later.
macro_rules! solaar {
    ($at:literal) => {
        concat!(
            "https://github.com/pwr-Solaar/Solaar/blob/e7304c4c451cc9bb4f206a914844525e67856a28/",
            $at
        )
    };
}
/// `csmarvz/g-lite`, 584433c, MIT: a real PRO X 2, read and set.
macro_rules! g_lite {
    ($at:literal) => {
        concat!(
            "https://github.com/csmarvz/g-lite/blob/584433cc5a4b3bc72065888f8abc67351ee5badd/docs/",
            $at
        )
    };
}
/// `LennardKittner/HyperHeadset`, 4575766, GPL-3.0-or-later.
macro_rules! hyper {
    ($at:literal) => {
        concat!(
            "https://github.com/LennardKittner/HyperHeadset/blob/45757661fdd7bfcd53601f4ca347c5cf7b505a9d/src/devices/",
            $at
        )
    };
}

/// `omarafifi-1/Ungenuity`, 6004b73, MIT: a real Cloud Alpha Wireless, firmware 41.8.
macro_rules! ungenuity {
    ($at:literal) => {
        concat!(
            "https://github.com/omarafifi-1/Ungenuity/blob/6004b736602303d88b7e2bdd06ceff3538e9633d/",
            $at
        )
    };
}

/// `Sapd/HeadsetControl` again, 17fc34f: its tests, with answers of real later Logitech headsets.
macro_rules! hc_test {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/tests/test_protocols.cpp#",
            $at
        )
    };
}
/// `Sapd/HeadsetControl` again, 580e62d, with the Arctis Nova 5 read-back.
macro_rules! hc_later {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/580e62d43a1f6bb9be0c2f90a589fc68a2ae6c25/lib/devices/",
            $at
        )
    };
}
/// `elegos/Linux-Arctis-Manager` again, 1ccd4e4.
macro_rules! lam_five {
    ($at:literal) => {
        concat!(
            "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_5.yaml#",
            $at
        )
    };
}
/// The same commit: the `SteelSeries` headsets from before the Nova.
macro_rules! lam_older {
    ($at:literal) => {
        concat!(
            "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/",
            $at
        )
    };
}
/// The same commit: the maker's own file for the Nova Pro Wireless. Official ([`crate::sources`]).
macro_rules! lam_pro {
    ($at:literal) => {
        concat!(
            "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_pro_wireless.yaml#",
            $at
        )
    };
}
/// `Sapd/HeadsetControl`, 17fc34f: headsets it did not have before.
macro_rules! hc_new {
    ($at:literal) => {
        concat!(
            "https://github.com/Sapd/HeadsetControl/blob/17fc34ffe23904e6396646e036d8133670608d3e/lib/devices/",
            $at
        )
    };
}
/// `loteran/Arctis-Sound-Manager`, cf5ece8: the same.
macro_rules! asm_new {
    ($at:literal) => {
        concat!(
            "https://github.com/loteran/Arctis-Sound-Manager/blob/cf5ece805f6ddc3077c94ff961bba224980d6bff/src/arctis_sound_manager/devices/",
            $at
        )
    };
}
/// `milescoviello/steelmc`, 7f97b20, MIT: the transmitter of a real Arctis 9, every setting changed, read back and put back
/// while the headset was off.
macro_rules! nine {
    ($at:literal) => {
        concat!(
            "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/arctis/",
            $at
        )
    };
}
/// `loteran/Arctis-Sound-Manager` again, 4a0f228: a real Arctis Nova 5.
const ASM_FIVE: &str = "https://github.com/loteran/Arctis-Sound-Manager/blob/4a0f228681ccad1114d36be61f41e3fc9160f5ba/tests/test_settings_readback.py#L183-L191";
/// `lbkeppler/lowerx`, a427271, no licence (facts only): a real Cloud Stinger 2 Wireless with the same commands.
const LOWERX: &str = "https://github.com/lbkeppler/lowerx/blob/a4272718c4ab5d7725d196cc0bdeb7f8f79fec9b/README.md?plain=1#L78";
/// `GabrielRoncari/Hyperx-LINUX`, a4800a8: tried on a real Cloud III S.
macro_rules! hyper_linux {
    ($at:literal) => {
        concat!(
            "https://github.com/GabrielRoncari/Hyperx-LINUX/blob/a4800a8553f8befe1f952e7b5874332439862e23/docs/devices/cloud3s.md?plain=1#",
            $at
        )
    };
}
/// `0zLloen/headset-firmware-re`, 2d30dba, MIT: a real Cloud III Wireless, set, read back and restored.
macro_rules! firmware_re {
    ($at:literal) => {
        concat!(
            "https://github.com/0zLloen/headset-firmware-re/blob/2d30dba166228c090fbf61e23398774ac8a63224/devices/hyperx-cloud-iii-wireless/usb-and-hid.md?plain=1#",
            $at
        )
    };
}
/// `davidsantanaalves/HyperBatteryMonitor`, 21083dc.
macro_rules! monitor {
    ($at:literal) => {
        concat!(
            "https://github.com/davidsantanaalves/HyperBatteryMonitor/blob/21083dce5a277889b51f21c8f0c14fee71ce4714/Devices/",
            $at
        )
    };
}
/// `FedeltaMedia/hyperx-cloud-alpha-battery`, 4ceafb2, MIT.
const FEDELTA: &str = "https://github.com/FedeltaMedia/hyperx-cloud-alpha-battery/blob/4ceafb2ea2aa6a6d7335ff07f3636e2e9011abca/index.js#L65-L69";

macro_rules! hs80 {
    ($at:literal) => {
        concat!(
            "https://github.com/ST1CKEL/HS80_Control/blob/7164ead8fee4175f911589d83920daec78eb1254/src/hs80_control/protocol.py#",
            $at
        )
    };
}
const HS80_LEVEL: &str = hs80!("L40-L40");
const HS80_CHARGING: &str = hs80!("L131-L141");
const HS80_ID: &str = hs80!("L45-L45");
const HS80_VERSION: &str = hs80!("L39-L39");

const fn real(url: &'static str) -> Proof {
    Proof { url, real: true }
}
const fn told(url: &'static str) -> Proof {
    Proof { url, real: false }
}
const fn read(
    families: &'static [Family],
    command: u32,
    name: &'static str,
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        families,
        command,
        name,
        changes: false,
        values: None,
        proofs,
    }
}
const fn change(
    families: &'static [Family],
    command: u32,
    name: &'static str,
    values: (u8, u8),
    proofs: [Proof; 2],
) -> Sent {
    Sent {
        families,
        command,
        name,
        changes: true,
        values: Some(values),
        proofs,
    }
}

/// The longest power-off timer we set, in minutes: the longest choice of any model.
pub const POWER_OFF_MAX: u8 = 90;

/// Every command we send.
pub static SENT: &[Sent] = &[
    read(
        NOVA,
        0xB0,
        "status",
        [
            real(linux!("hid-steelseries-arctis.c#L131-L133")),
            real(hc!("protocols/steelseries_protocol.hpp#L253-L268")),
        ],
    ),
    read(
        NOVA_PERCENT,
        0x20,
        "audio settings",
        [
            real(hc!("steelseries_arctis_nova_7.hpp#L207-L223")),
            told(lam!("base_arctis_nova_7_gen2.yaml#L88-L96")),
        ],
    ),
    read(
        NOVA_PERCENT,
        0xA0,
        "power settings",
        [
            real(asm!("tests/test_settings_readback.py#L191")),
            told(lam!("base_arctis_nova_7_gen2.yaml#L99-L107")),
        ],
    ),
    change(
        NOVA_PERCENT,
        0x39,
        "sidetone",
        (0, 3),
        [
            real(hc!("steelseries_arctis_nova_7.hpp#L179-L185")),
            told(lam!("base_arctis_nova_7_gen2.yaml#L39-L45")),
        ],
    ),
    change(
        NOVA_PERCENT,
        0xA3,
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(hc!("steelseries_arctis_nova_7.hpp#L240-L243")),
            told(lam!("base_arctis_nova_7_gen2.yaml#L57-L60")),
        ],
    ),
    Sent {
        families: NOVA_PERCENT,
        command: 0x09,
        name: "save",
        changes: true,
        values: None,
        proofs: [
            real(hc!("steelseries_arctis_nova_7.hpp#L189-L191")),
            told(lam!("base_arctis_nova_7_gen2.yaml#L77-L79")),
        ],
    },
    read(
        ARCTIS_ONE,
        0x12,
        "status",
        [
            real(hc_later!("steelseries_arctis_1.hpp#L59-L74")),
            told(lam_older!("base_arctis_1_wireless.yaml#L24-L33")),
        ],
    ),
    read(
        ARCTIS_SEVEN,
        0x14,
        "connection",
        [
            real(linux!("hid-steelseries-arctis.c#L105-L122")),
            told(lam_older!("base_arctis_7.yaml#L60-L67")),
        ],
    ),
    read(
        ARCTIS_SEVEN,
        0x18,
        "battery",
        [
            real(hc_later!("steelseries_arctis_7.hpp#L65-L80")),
            told(lam_older!("base_arctis_7.yaml#L69-L76")),
        ],
    ),
    read(
        ARCTIS_NINE,
        0x10,
        "firmware versions",
        [
            real(nine!("src/protocol.rs#L20")),
            real(nine!("README.md?plain=1#L42-L43")),
        ],
    ),
    read(
        ARCTIS_NINE,
        0x20,
        "status",
        [
            real(nine!("src/protocol.rs#L27")),
            told(hc_later!("steelseries_arctis_9.hpp#L63-L77")),
        ],
    ),
    read(
        ARCTIS_NINE,
        0x16,
        "sidetone",
        [
            real(nine!("src/protocol.rs#L24")),
            real(nine!("README.md?plain=1#L42-L43")),
        ],
    ),
    change(
        ARCTIS_NINE,
        0x06,
        "sidetone",
        (0, 3),
        [
            real(nine!("src/protocol.rs#L35-L41")),
            told(hc_later!("steelseries_arctis_9.hpp#L79-L105")),
        ],
    ),
    read(
        ARCTIS_NINE,
        0x14,
        "power-off timer",
        [
            real(nine!("src/protocol.rs#L22")),
            real(nine!("README.md?plain=1#L42-L43")),
        ],
    ),
    change(
        ARCTIS_NINE,
        0x04,
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(nine!("src/protocol.rs#L33-L50")),
            told(hc_later!("steelseries_arctis_9.hpp#L107-L121")),
        ],
    ),
    read(
        NOVA_PRO,
        0xB0,
        "wireless settings",
        [
            told(lam_pro!("L235-L255")),
            told(hc_later!(
                "steelseries_arctis_nova_pro_wireless.hpp#L81-L121"
            )),
        ],
    ),
    read(
        NOVA_PRO,
        0x20,
        "audio settings",
        [told(lam_pro!("L189-L219")), told(lam_pro!("L336-L337"))],
    ),
    change(
        NOVA_PRO,
        0x39,
        "sidetone",
        (0, 3),
        [
            told(lam_pro!("L90-L93")),
            told(hc_later!(
                "steelseries_arctis_nova_pro_wireless.hpp#L123-L154"
            )),
        ],
    ),
    change(
        NOVA_PRO,
        0xC1,
        "power-off timer",
        (0, 6),
        [
            told(lam_pro!("L179-L182")),
            told(hc_later!(
                "steelseries_arctis_nova_pro_wireless.hpp#L168-L197"
            )),
        ],
    ),
    Sent {
        families: NOVA_PRO,
        command: 0x09,
        name: "save",
        changes: true,
        values: None,
        proofs: [
            told(lam_pro!("L66-L68")),
            told(hc_later!(
                "steelseries_arctis_nova_pro_wireless.hpp#L74-L78"
            )),
        ],
    },
    read(
        NOVA_ELITE,
        0xB0,
        "wireless settings",
        [
            told(lam_older!("base_arctis_nova_elite.yaml#L206-L227")),
            real(hc_new!("steelseries_arctis_nova_pro_omni.hpp#L15-L37")),
        ],
    ),
    change(
        NOVA_ELITE,
        0xC1,
        "power-off timer",
        (0, 6),
        [
            told(lam_older!("base_arctis_nova_elite.yaml#L132-L135")),
            real(asm_new!("nova_pro_omni.yaml#L133")),
        ],
    ),
    Sent {
        families: NOVA_ELITE,
        command: 0x09,
        name: "save",
        changes: true,
        values: None,
        proofs: [
            told(lam_older!("base_arctis_nova_elite.yaml#L65-L73")),
            told(asm_new!("nova_pro_omni.yaml#L103-L107")),
        ],
    },
    read(
        GAME_BUDS,
        0xB0,
        "settings",
        [
            told(lam_older!("base_arctis_gamebuds_dongle.yaml#L164-L201")),
            real(hc_new!("steelseries_arctis_gamebuds.hpp#L15-L30")),
        ],
    ),
    change(
        GAME_BUDS,
        0xC1,
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            told(lam_older!("base_arctis_gamebuds_dongle.yaml#L97-L101")),
            told(asm_new!("gamebuds.yaml#L391-L406")),
        ],
    ),
    Sent {
        families: GAME_BUDS,
        command: 0x09,
        name: "save",
        changes: true,
        values: None,
        proofs: [
            told(lam_older!("base_arctis_gamebuds_dongle.yaml#L154-L156")),
            told(asm_new!("gamebuds.yaml#L188")),
        ],
    },
    read(
        ARCTIS_PRO,
        0x12,
        "settings",
        [
            told(lam_older!("base_arctis_pro_wireless.yaml#L139-L160")),
            real(lam_older!("arctis_pro_wireless.yaml#L21-L24")),
        ],
    ),
    change(
        ARCTIS_PRO,
        0x39,
        "sidetone",
        (0, 9),
        [
            told(lam_older!("base_arctis_pro_wireless.yaml#L17-L21")),
            real(hc_later!("steelseries_arctis_pro_wireless.hpp#L101-L120")),
        ],
    ),
    change(
        ARCTIS_PRO,
        0x3C,
        "power-off timer",
        (0, 12),
        [
            told(lam_older!("base_arctis_pro_wireless.yaml#L35-L39")),
            real(hc_later!("steelseries_arctis_pro_wireless.hpp#L122-L138")),
        ],
    ),
    read(
        HIDPP,
        call(0x0000, 0),
        "find a feature",
        [
            real(g933!("logitechgaming_startup.pcapng")),
            real(linux!("hid-logitech-hidpp.c#L960-L965")),
        ],
    ),
    read(
        HIDPP,
        call(0x8300, 0),
        "sidetone level",
        [
            real(solaar!(
                "lib/logitech_receiver/settings_templates.py#L1580-L1587"
            )),
            told(g933!("notes.txt#L61-L65")),
        ],
    ),
    change(
        HIDPP,
        call(0x8300, 1),
        "sidetone level",
        (0, 100),
        [
            real(g933!("logitechgaming_sidetone_up_down.pcapng")),
            real(hc!("logitech_g633_g933_935.hpp#L71-L77")),
        ],
    ),
    read(
        HIDPP,
        call(0x1F20, 0),
        "battery voltage",
        [
            real(g933!("battery_draining.pcapng")),
            real(linux!("hid-logitech-hidpp.c#L1945-L1966")),
        ],
    ),
    read(
        HIDPP,
        call(0x1F20, 1),
        "power-off timer",
        [
            real(solaar!(
                "docs/devices/Logitech%20G933%20Gaming%20Wireless%20Headset%200A5B.txt#L40"
            )),
            real(g933!("notes.txt#L206-L209")),
        ],
    ),
    change(
        HIDPP,
        call(0x1F20, 2),
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(solaar!(
                "lib/logitech_receiver/settings_templates.py#L1619-L1629"
            )),
            real(g933!("notes.txt#L211-L214")),
        ],
    ),
    read(
        ARCTIS_PRO,
        0x41,
        "connection",
        [
            real(linux!("hid-steelseries-arctis.c#L138-L158")),
            told(hc_later!("steelseries_arctis_pro_wireless.hpp#L64-L78")),
        ],
    ),
    read(
        ARCTIS_PRO,
        0x40,
        "battery",
        [
            real(lam_older!("arctis_pro_wireless.yaml#L21-L24")),
            told(hc_later!("steelseries_arctis_pro_wireless.hpp#L80-L98")),
        ],
    ),
    read(
        CENTURION_LATER,
        call(0x0000, 0),
        "find a feature",
        [
            real(hc_test!("L1784-L1791")),
            told(solaar!("lib/logitech_receiver/base.py#L95-L110")),
        ],
    ),
    read(
        CENTURION_LATER,
        call(0x0003, 0),
        "connection",
        [
            real(hc_test!("L2050-L2055")),
            told(solaar!("lib/logitech_receiver/centurion.py#L437-L470")),
        ],
    ),
    read(
        CENTURION_LATER,
        call(0x0104, 0),
        "battery",
        [
            real(hc_test!("L1985-L1996")),
            told(solaar!("lib/logitech_receiver/centurion.py#L212-L230")),
        ],
    ),
    read(
        CENTURION,
        call(0x0000, 0),
        "find a feature",
        [
            real(g_lite!("research/prox2.md?plain=1#L72")),
            told(hc_later!(
                "protocols/logitech_centurion_protocol.hpp#L411-L454"
            )),
        ],
    ),
    read(
        CENTURION,
        call(0x0003, 0),
        "connection",
        [
            real(g_lite!("reports/prox2-0af7-20261211-0039.txt#L43")),
            told(hc_later!(
                "protocols/logitech_centurion_protocol.hpp#L299-L308"
            )),
        ],
    ),
    read(
        CENTURION,
        call(0x0104, 0),
        "battery",
        [
            real(g_lite!("reports/prox2-0af7-20261211-0039.txt#L57")),
            told(solaar!("lib/logitech_receiver/centurion.py#L212-L230")),
        ],
    ),
    read(
        CENTURION,
        call(0x0604, 0),
        "sidetone level",
        [
            real(g_lite!("reports/prox2-0af7-20261211-0039.txt#L59")),
            told(solaar!(
                "lib/logitech_receiver/settings_templates.py#L1742-L1748"
            )),
        ],
    ),
    change(
        CENTURION,
        call(0x0604, 1),
        "sidetone level",
        (0, 100),
        [
            real(g_lite!("research/prox2.md?plain=1#L80")),
            told(hc_later!("logitech_gpro_x2_lightspeed.hpp#L147-L172")),
        ],
    ),
    read(
        CENTURION,
        call(0x0108, 0),
        "power-off timer",
        [
            real(g_lite!("reports/prox2-0af7-20261211-0039.txt#L58")),
            told(solaar!(
                "lib/logitech_receiver/settings_templates.py#L1842-L1845"
            )),
        ],
    ),
    change(
        CENTURION,
        call(0x0108, 1),
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(g_lite!("research/prox2.md?plain=1#L82")),
            told(hc_later!("logitech_gpro_x2_lightspeed.hpp#L245-L263")),
        ],
    ),
    read(
        VOID,
        0xC964,
        "status",
        [
            real(linux!("hid-corsair-void.c#L488-L503")),
            real(hc!("corsair_void_rich.hpp#L79-L97")),
        ],
    ),
    read(
        CORSAIR_NEW,
        0x0009_020F,
        "battery of a newer Corsair",
        [
            real(hc_new!("corsair_virtuoso_xt.hpp#L401-L408")),
            real(HS80_LEVEL),
        ],
    ),
    read(
        CORSAIR_NEW,
        0x0009_0210,
        "whether a newer Corsair charges",
        [
            real(hc_new!("corsair_void_v2w.hpp#L434-L436")),
            real(HS80_CHARGING),
        ],
    ),
    read(
        CORSAIR_NEW,
        0x0009_0212,
        "which Corsair headset is there",
        [
            real(hc_new!("corsair_void_v2w.hpp#L324-L343")),
            real(HS80_ID),
        ],
    ),
    read(
        CORSAIR_NEW,
        0x0008_0212,
        "which Corsair receiver it is",
        [
            real(hc_new!("corsair_void_v2w.hpp#L324-L329")),
            real(HS80_ID),
        ],
    ),
    read(
        CORSAIR_NEW,
        0x0008_0213,
        "the version of a Corsair receiver",
        [
            real(hc_new!("corsair_void_v2w.hpp#L316-L321")),
            real(HS80_VERSION),
        ],
    ),
    read(
        CLOUD_TWO,
        0x02,
        "battery",
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L70-L73")),
            real(hc!("hyperx_cloud_2_wireless.hpp#L106-L113")),
        ],
    ),
    read(
        CLOUD_TWO,
        0x03,
        "charging",
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L64-L67")),
            real(hc!("hyperx_cloud_2_wireless.hpp#L106-L113")),
        ],
    ),
    read(
        CLOUD_TWO,
        0x07,
        "power-off timer",
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L83-L86")),
            told(hc!("hyperx_cloud_2_wireless.hpp#L42-L43")),
        ],
    ),
    change(
        CLOUD_TWO,
        0x22,
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L76-L80")),
            real(hc!("hyperx_cloud_2_wireless.hpp#L126-L128")),
        ],
    ),
    read(
        CLOUD_THREE,
        0x02,
        "connection",
        [
            real(hc!("hyperx_cloud_3s_wireless.hpp#L125-L130")),
            real(hyper!("cloud_iii_s_wireless.rs#L229-L232")),
        ],
    ),
    read(
        CLOUD_THREE,
        0x06,
        "battery",
        [
            real(hc!("hyperx_cloud_3s_wireless.hpp#L133-L138")),
            real(hyper!("cloud_iii_s_wireless.rs#L139-L142")),
        ],
    ),
    read(
        CLOUD_THREE,
        0x48,
        "charging",
        [
            real(hc!("hyperx_cloud_3s_wireless.hpp#L143-L146")),
            real(hyper!("cloud_iii_s_wireless.rs#L133-L136")),
        ],
    ),
    change(
        CLOUD_THREE,
        0x0D,
        "sidetone",
        (0, 1),
        [
            real(hc!("hyperx_cloud_3s_wireless.hpp#L157-L160")),
            real(hyper!("cloud_iii_s_wireless.rs#L199-L204")),
        ],
    ),
    read(
        NOVA_FIVE,
        0x20,
        "audio settings",
        [
            real(ASM_FIVE),
            real(hc_later!("steelseries_arctis_nova_5.hpp#L250-L287")),
        ],
    ),
    read(
        NOVA_FIVE,
        0xA0,
        "power settings",
        [real(ASM_FIVE), told(lam_five!("L270-L279"))],
    ),
    change(
        NOVA_FIVE,
        0x39,
        "sidetone",
        (0, 10),
        [
            real(hc_later!("steelseries_arctis_nova_5.hpp#L228-L236")),
            told(lam_five!("L41-L44")),
        ],
    ),
    change(
        NOVA_FIVE,
        0xA3,
        "power-off timer",
        (0, POWER_OFF_MAX),
        [
            real(hc_later!("steelseries_arctis_nova_5.hpp#L285-L287")),
            told(lam_five!("L51-L54")),
        ],
    ),
    read(
        CLOUD_TWO,
        0x06,
        "sidetone",
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L130-L134")),
            real(LOWERX),
        ],
    ),
    change(
        CLOUD_TWO,
        0x21,
        "sidetone",
        (0, 1),
        [
            real(hyper!("cloud_ii_wireless_dts.rs#L136-L141")),
            real(LOWERX),
        ],
    ),
    read(
        CLOUD_THREE,
        0x16,
        "sidetone",
        [
            real(hyper_linux!("L39")),
            real(hyper!("cloud_iii_s_wireless.rs#L193-L197")),
        ],
    ),
    read(
        CLOUD_THREE,
        0x4B,
        "power-off timer",
        [
            real(hyper_linux!("L42")),
            real(hyper!("cloud_iii_s_wireless.rs#L151-L155")),
        ],
    ),
    // The values are minutes; two bytes with the seconds are sent.
    change(
        CLOUD_THREE,
        CLOUD_THREE_TIMER,
        "power-off timer",
        (10, 30),
        [
            real(hyper_linux!("L42")),
            real(hyper!("cloud_iii_s_wireless.rs#L60-L70")),
        ],
    ),
    read(
        CLOUD_THREE_WIRELESS,
        0x82,
        "connection",
        [
            real(firmware_re!("L126")),
            real(hyper!("cloud_iii_wireless.rs#L146-L150")),
        ],
    ),
    read(
        CLOUD_THREE_WIRELESS,
        0x89,
        "battery",
        [
            real(firmware_re!("L133")),
            real(hyper!("cloud_iii_wireless.rs#L58-L62")),
        ],
    ),
    read(
        CLOUD_THREE_WIRELESS,
        0x8A,
        "charging",
        [
            real(firmware_re!("L134")),
            real(hyper!("cloud_iii_wireless.rs#L52-L56")),
        ],
    ),
    read(
        CLOUD_THREE_WIRELESS,
        0x84,
        "sidetone",
        [
            real(firmware_re!("L128")),
            real(hyper!("cloud_iii_wireless.rs#L112-L116")),
        ],
    ),
    change(
        CLOUD_THREE_WIRELESS,
        0x01,
        "sidetone",
        (0, 1),
        [
            real(firmware_re!("L128")),
            real(hyper!("cloud_iii_wireless.rs#L118-L123")),
        ],
    ),
    read(
        CLOUD_THREE_WIRELESS,
        0x85,
        "power-off timer",
        [
            real(firmware_re!("L129")),
            real(monitor!("Cloud3WirelessDevice.cs#L118-L130")),
        ],
    ),
    change(
        CLOUD_THREE_WIRELESS,
        0x02,
        "power-off timer",
        (0, 30),
        [
            real(firmware_re!("L129")),
            real(monitor!("Cloud3WirelessDevice.cs#L83-L106")),
        ],
    ),
    read(
        CLOUD_ALPHA,
        0x03,
        "connection",
        [
            real(hc_later!("hyperx_cloud_alpha_wireless.hpp#L56-L73")),
            told(hyper!("cloud_alpha_wireless.rs#L163-L167")),
        ],
    ),
    read(
        CLOUD_ALPHA,
        0x0B,
        "battery",
        [
            real(FEDELTA),
            real(hc_later!("hyperx_cloud_alpha_wireless.hpp#L101-L118")),
        ],
    ),
    read(
        CLOUD_ALPHA,
        0x0C,
        "charging",
        [
            real(hc_later!("hyperx_cloud_alpha_wireless.hpp#L76-L98")),
            told(hyper!("cloud_alpha_wireless.rs#L60-L64")),
        ],
    ),
    read(
        CLOUD_ALPHA,
        0x07,
        "power-off timer",
        [
            real(monitor!("CloudAlphaWirelessDevice.cs#L43-L55")),
            told(hyper!("cloud_alpha_wireless.rs#L79-L83")),
        ],
    ),
    change(
        CLOUD_ALPHA,
        0x12,
        "power-off timer",
        (0, 30),
        [
            real(monitor!("CloudAlphaWirelessDevice.cs#L44-L45")),
            real(hc_later!("hyperx_cloud_alpha_wireless.hpp#L169-L180")),
        ],
    ),
    // The answer of a real one is in the first project's tests.
    read(
        CLOUD_ALPHA,
        0x09,
        "voice prompts",
        [
            real(ungenuity!(
                "tests/Ungenuity.Tests/CloudAlphaWirelessDriverTests.cs#L20-L20"
            )),
            told(hyper!("cloud_alpha_wireless.rs#L150-L154")),
        ],
    ),
    change(
        CLOUD_ALPHA,
        0x13,
        "voice prompts",
        (0, 1),
        [
            real(ungenuity!(
                "src/Ungenuity.Hardware.Hid/Protocols/CloudAlphaWirelessProtocol.cs#L94-L95"
            )),
            real(hc_later!("hyperx_cloud_alpha_wireless.hpp#L188-L201")),
        ],
    ),
];

/// The power-off timer of the Cloud III S, the one change whose value is two bytes.
const CLOUD_THREE_TIMER: u32 = 0x4A;

/// Commands we know and must never send.
pub static NEVER_SENT: &[NeverSent] = &[
    NeverSent {
        families: NOVA,
        command: 0xFD,
        name: "factory reset",
        why: "it wipes every setting",
    },
    NeverSent {
        families: NOVA,
        command: 0x03,
        name: "pairing mode",
        why: "it drops the headset's connection",
    },
    NeverSent {
        families: NOVA,
        command: 0x3A,
        name: "volume limiter",
        why: "it is a hearing protection setting",
    },
    NeverSent {
        families: NOVA_FIVE,
        command: 0x27,
        name: "volume limiter",
        why: "it is a hearing protection setting",
    },
    NeverSent {
        families: NOVA_FIVE,
        command: 0x35,
        name: "radio mode",
        why: "it changes how the headset and its dongle talk to each other",
    },
    NeverSent {
        families: ARCTIS_NINE,
        command: 0x01,
        name: "reset",
        why: "it resets the headset, and can wipe every setting",
    },
    NeverSent {
        families: ARCTIS_NINE,
        command: 0x02,
        name: "firmware update",
        why: "the transmitter stops being one",
    },
    NeverSent {
        families: ARCTIS_NINE,
        command: 0x0C,
        name: "device data",
        why: "it writes what the maker stored",
    },
    NeverSent {
        families: ARCTIS_NINE,
        command: 0x25,
        name: "device data",
        why: "it writes what the maker stored",
    },
    NeverSent {
        families: ARCTIS_NINE,
        command: 0xFF,
        name: "factory functions",
        why: "they are for the maker",
    },
    NeverSent {
        families: LATEST,
        command: 0xFD,
        name: "factory reset",
        why: "it wipes every setting",
    },
    NeverSent {
        families: LATEST,
        command: 0x27,
        name: "volume limiter",
        why: "it is a hearing protection setting",
    },
    NeverSent {
        families: NOVA_ELITE,
        command: 0xC3,
        name: "radio mode",
        why: "it changes how the headset and its base talk to each other",
    },
    NeverSent {
        families: ARCTIS_PRO,
        command: 0x27,
        name: "volume limiter",
        why: "it is a hearing protection setting",
    },
    NeverSent {
        families: NOVA_PRO,
        command: 0xFD,
        name: "factory reset",
        why: "it wipes every setting",
    },
    NeverSent {
        families: NOVA_PRO,
        command: 0x27,
        name: "high gain",
        why: "it makes everything much louder at once",
    },
    NeverSent {
        families: OLDER_ARCTIS,
        command: 0x01,
        name: "reset",
        why: "it resets the headset",
    },
    NeverSent {
        families: BOTH_CENTURIONS,
        command: call(0x010A, 0),
        name: "firmware update",
        why: "firmware is not changed here",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x00C0, 0),
        name: "firmware update control",
        why: "it can make the headset unusable",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x00C1, 0),
        name: "firmware update control, unsigned",
        why: "it can make the headset unusable",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x00C2, 0),
        name: "firmware update control, signed",
        why: "it can make the headset unusable",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x00C3, 0),
        name: "firmware update control, new",
        why: "it can make the headset unusable",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x00D0, 0),
        name: "firmware update",
        why: "it can make the headset unusable",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x1802, 0),
        name: "device reset",
        why: "it resets the headset",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x1805, 0),
        name: "out-of-box state",
        why: "it resets the headset to how it was sold",
    },
    NeverSent {
        families: HIDPP,
        command: call(0x1E00, 0),
        name: "hidden features",
        why: "it opens the maker's test commands",
    },
    // Only the Virtuoso XT (0A64) takes a change in a short visit, which is built and checked in `corsair_visit` and nowhere else: the owner's
    // words, 2026-12-29, "Allow for these two" (that headset and the mouse 1B4C). This guard still refuses it for every model.
    NeverSent {
        families: CORSAIR_NEW,
        command: 0x0009_0103,
        name: "software mode",
        why: "its own buttons stop working, and it makes a sound in the ear",
    },
    NeverSent {
        families: CORSAIR_NEW,
        command: 0x0008_0103,
        name: "software mode of the receiver",
        why: "the headset's own buttons stop working",
    },
    NeverSent {
        families: VOID,
        command: 0xCA02,
        name: "alert sound",
        why: "it plays a sound in the ear",
    },
    NeverSent {
        families: VOID,
        command: 0xC801,
        name: "software mode",
        why: "it switches off the mute button and the microphone light",
    },
    NeverSent {
        families: VOID,
        command: 0xCB01,
        name: "light driver registers",
        why: "it writes straight to a chip",
    },
    NeverSent {
        families: VOID,
        command: 0xFF0B,
        name: "sidetone",
        why: "the sources disagree on its bytes",
    },
    NeverSent {
        families: CLOUD_TWO,
        command: 0x01,
        name: "connection",
        why: "it resets the headset's state and can unmute the microphone",
    },
    NeverSent {
        families: CLOUD_TWO,
        command: 0x20,
        name: "microphone mute",
        why: "the headset's own button decides that",
    },
    NeverSent {
        families: CLOUD_THREE,
        command: 0x01,
        name: "microphone mute",
        why: "the headset's own button decides that",
    },
    NeverSent {
        families: CLOUD_THREE_WIRELESS,
        command: 0x1E,
        name: "reset the pairing key",
        why: "the headset would lose its dongle",
    },
    NeverSent {
        families: CLOUD_THREE_WIRELESS,
        command: 0x83,
        name: "pairing key",
        why: "it is a secret of the headset",
    },
    NeverSent {
        families: CLOUD_THREE_WIRELESS,
        command: 0x03,
        name: "microphone mute",
        why: "the headset's own button decides that",
    },
    NeverSent {
        families: CLOUD_ALPHA,
        command: 0x15,
        name: "microphone mute",
        why: "the headset's own button decides that",
    },
];

/// Why the guard refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Refusal {
    /// The command is on [`NEVER_SENT`].
    #[error("{0} is never sent")]
    NeverSent(&'static str),
    /// The model does not take the request here.
    #[error("{0}")]
    NotOnModel(&'static str),
    /// The command is not on [`SENT`] for this family.
    #[error("command {0:#x} is not one this app sends")]
    NotListed(u32),
    /// The value is outside the known range, or bytes follow that this app does not send.
    #[error("the value of command {0:#x} is not one this app sends")]
    Value(u32),
}

/// Why a setting is read on `model` and not changed; `None` for one that is changed, or that it does not have.
#[must_use]
pub fn only_shown(model: &Model, what: super::models::Extra) -> Option<&'static str> {
    if nova::is_only_shown(model, what) {
        Some("it is only shown on this headset, because one source alone says how it is changed")
    } else if what == super::models::Extra::FunctionKey && razer::is_key_only_shown(model) {
        Some(
            "it is only shown on this headset, because nobody is known to have changed it on this model",
        )
    } else {
        None
    }
}

const NO_QUESTION: &str = "this headset has no such question";

/// The report of a request, if this model may be sent it. `feature` is the HID++ feature the request
/// belongs to, as this headset answered for [`Request::FindFeature`].
///
/// # Errors
/// [`Refusal`] for anything that is not a request we send to this model.
pub fn encode(model: &Model, request: Request, feature: Option<Feature>) -> Result<Frame, Refusal> {
    use super::models::Offer;
    let offered = match request {
        // A Nova 7P has no sidetone, and its microphone level is in the same answer.
        Request::Sidetone if model.extra(super::models::Extra::MicrophoneLevel).is_some() => {
            Offer::Change
        }
        Request::Sidetone | Request::SetSidetone(_) => model.sidetone,
        Request::PowerOff | Request::SetPowerOff(_) => model.power_off,
        Request::Save if !model.sidetone.is_change() => model.power_off,
        Request::Save
        | Request::Status
        | Request::Charging
        | Request::Connection
        | Request::Wake(_)
        | Request::FindFeature(_) => Offer::Change,
    };
    if let Offer::No(why) = offered {
        return Err(Refusal::NotOnModel(why));
    }
    if let Request::SetSidetone(level) = request
        && level > model.sidetone_max
    {
        return Err(Refusal::Value(0));
    }
    if let Request::SetPowerOff(minutes) = request
        && !model.power_off_choices.contains(&minutes)
    {
        return Err(Refusal::Value(0));
    }
    let bytes = match model.family {
        Family::NovaFive if request == Request::Save => None,
        Family::NovaPercent | Family::NovaSteps | Family::NovaFive => nova(request),
        Family::ArctisOne => arctis_one(request),
        Family::ArctisSeven => arctis_seven(request),
        Family::ArctisPro => arctis_pro(request),
        Family::ArctisNine => arctis_nine(request),
        Family::NovaPro => nova_pro(6, request),
        Family::NovaElite => nova_pro(1, request).filter(|_| !sidetone_of(request)),
        Family::GameBuds => game_buds(request),
        Family::HidPp => hidpp(request, feature),
        Family::Centurion => centurion(&[0x51], request, feature),
        Family::CenturionLater => centurion(&addressed::START, request, feature),
        // Their own frames and lists: [`maxwell::encode`], [`inzone::encode`], [`razer::encode`],
        // [`razer_x::encode`], [`astro::encode`],
        // [`razer_pa::encode`].
        Family::AudezeMaxwell
        | Family::Inzone
        | Family::InzoneBuds
        | Family::Razer
        | Family::RazerListening
        | Family::RazerFeature
        | Family::AstroThree
        | Family::AstroFour
        | Family::AstroFive
        | Family::RazerRemote
        | Family::RazerTells => None,
        Family::CorsairNew => newer_corsair(request),
        Family::CorsairVoid => match request {
            Request::Status => Some(vec![0xC9, 0x64]),
            Request::Charging
            | Request::Wake(_)
            | Request::Connection
            | Request::Sidetone
            | Request::SetSidetone(_)
            | Request::PowerOff
            | Request::SetPowerOff(_)
            | Request::Save
            | Request::FindFeature(_) => None,
        },
        Family::CloudTwo => cloud_two(request),
        Family::CloudThreeS => cloud_three(request),
        Family::CloudThree => cloud_three_wireless(request),
        Family::CloudAlpha => cloud_alpha(request),
    }
    .ok_or(Refusal::NotOnModel(NO_QUESTION))?;
    check(model.family, &bytes, feature)?;
    Ok(Frame { bytes })
}

/// Asks a Cloud Alpha Wireless whether its voice prompts are on, or switches them.
///
/// # Errors
/// [`Refusal`] for every other model.
pub fn voice_prompts(model: &Model, on: Option<bool>) -> Result<Frame, Refusal> {
    if model.family != Family::CloudAlpha {
        return Err(Refusal::NotOnModel(NO_QUESTION));
    }
    let bytes = match on {
        None => vec![0x21, 0xBB, 0x09],
        Some(on) => vec![0x21, 0xBB, 0x13, u8::from(on)],
    };
    check(model.family, &bytes, None)?;
    Ok(Frame { bytes })
}

fn nova(request: Request) -> Option<Vec<u8>> {
    Some(match request {
        Request::Status => vec![0, 0xB0],
        Request::Sidetone => vec![0, 0x20],
        Request::SetSidetone(level) => vec![0, 0x39, level],
        Request::PowerOff => vec![0, 0xA0],
        Request::SetPowerOff(minutes) => vec![0, 0xA3, minutes],
        Request::Save => vec![0, 0x09],
        Request::Charging | Request::Connection | Request::Wake(_) | Request::FindFeature(_) => {
            return None;
        }
    })
}

fn arctis_one(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status => Some(vec![0x06, 0x12]),
        Request::Charging
        | Request::Connection
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::PowerOff
        | Request::SetPowerOff(_)
        | Request::Save
        | Request::Wake(_)
        | Request::FindFeature(_) => None,
    }
}

fn arctis_seven(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status => Some(vec![0x06, 0x18]),
        Request::Connection => Some(vec![0x06, 0x14]),
        Request::Charging
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::PowerOff
        | Request::SetPowerOff(_)
        | Request::Save
        | Request::Wake(_)
        | Request::FindFeature(_) => None,
    }
}

fn arctis_pro(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status => Some(vec![0, 0x40, 0xAA]),
        Request::Connection => Some(vec![0, 0x41, 0xAA]),
        // One answer has all its settings.
        Request::Sidetone | Request::PowerOff => Some(vec![0, 0x12, 0xAA]),
        Request::SetSidetone(level) => Some(vec![0, 0x39, 0xAA, level]),
        // In tens of minutes; every time that is offered is a full number of them.
        Request::SetPowerOff(minutes) => Some(vec![0, 0x3C, 0xAA, minutes.checked_div(10)?]),
        // The sources disagree on the command (`09` and `90`).
        Request::Charging | Request::Save | Request::Wake(_) | Request::FindFeature(_) => None,
    }
}

/// Its commands have a 0 before their value. Saving was tried by nobody, so it is not sent.
fn arctis_nine(request: Request) -> Option<Vec<u8>> {
    match request {
        // Its versions: only the firmware whose commands are known is asked for more.
        Request::Connection => Some(vec![0, 0x10]),
        Request::Status => Some(vec![0, 0x20]),
        Request::Sidetone => Some(vec![0, 0x16]),
        Request::SetSidetone(level) => {
            let level = SIDETONES.get(usize::from(level))?;
            Some(vec![0, 0x06, 0, *level])
        }
        Request::PowerOff => Some(vec![0, 0x14]),
        Request::SetPowerOff(minutes) => {
            let [high, low] = u16::from(minutes).checked_mul(60)?.to_be_bytes();
            Some(vec![0, 0x04, 0, high, low])
        }
        Request::Charging | Request::Save | Request::Wake(_) | Request::FindFeature(_) => None,
    }
}

const fn sidetone_of(request: Request) -> bool {
    matches!(request, Request::Sidetone | Request::SetSidetone(_))
}

fn game_buds(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status | Request::PowerOff => Some(vec![0, 0xB0]),
        Request::SetPowerOff(minutes) => Some(vec![0, 0xC1, minutes]),
        Request::Save => Some(vec![0, 0x09]),
        Request::Charging
        | Request::Connection
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::Wake(_)
        | Request::FindFeature(_) => None,
    }
}

/// `id` is the number of its report.
fn nova_pro(id: u8, request: Request) -> Option<Vec<u8>> {
    match request {
        // The timer is in the same answer.
        Request::Status | Request::PowerOff => Some(vec![id, 0xB0]),
        Request::Sidetone => Some(vec![id, 0x20]),
        Request::SetSidetone(level) => Some(vec![id, 0x39, level]),
        Request::SetPowerOff(minutes) => Some(vec![id, 0xC1, super::nova_pro::number(minutes)?]),
        Request::Save => Some(vec![id, 0x09]),
        Request::Charging | Request::Connection | Request::Wake(_) | Request::FindFeature(_) => {
            None
        }
    }
}

/// `start` is what comes before the length.
fn centurion(start: &[u8], request: Request, feature: Option<Feature>) -> Option<Vec<u8>> {
    // The length counts itself out and the byte after it in.
    let frame = |message: &[u8]| {
        let length = u8::try_from(message.len()).ok()?.checked_add(1)?;
        Some([start, &[length, 0], message].concat())
    };
    // Passed on to the headset: the bridge, its function 1, a length of 12 bits, and 0 for the headset.
    let behind = |index: u8, function: u8, arguments: &[u8]| {
        let asked = [&[0, index, (function << 4) | SOFTWARE_ID][..], arguments].concat();
        let length = u8::try_from(asked.len()).ok()?;
        frame(&[&[BRIDGE, 0x10 | SOFTWARE_ID, 0, length][..], &asked].concat())
    };
    let call = |id: u16, function: u8, arguments: &[u8]| {
        let found = feature.filter(|f| f.id == id && f.index != 0)?;
        behind(found.index, function, arguments)
    };
    match request {
        Request::Connection => frame(&[BRIDGE, SOFTWARE_ID]),
        Request::Status => call(FEATURE_BATTERY, 0, &[]),
        Request::Sidetone => call(FEATURE_VOICE, 0, &[]),
        // The first microphone.
        Request::SetSidetone(level) => call(FEATURE_VOICE, 1, &[1, level]),
        Request::PowerOff => call(FEATURE_TIMER, 0, &[]),
        Request::SetPowerOff(minutes) => call(FEATURE_TIMER, 1, &[minutes]),
        // The dongle's own list of features, or the headset's.
        Request::FindFeature(FEATURE_BRIDGE) => {
            let [high, low] = FEATURE_BRIDGE.to_be_bytes();
            frame(&[0, SOFTWARE_ID, high, low])
        }
        Request::FindFeature(id) => behind(0, 0, &id.to_be_bytes()),
        Request::Charging | Request::Save | Request::Wake(_) => None,
    }
}

fn hidpp(request: Request, feature: Option<Feature>) -> Option<Vec<u8>> {
    let call = |id: u16, function: u8, argument: Option<u8>| {
        let found = feature.filter(|f| f.id == id && f.index != 0)?;
        let mut bytes = vec![0x11, 0xFF, found.index, (function << 4) | SOFTWARE_ID];
        bytes.extend(argument);
        Some(bytes)
    };
    match request {
        Request::Status => call(FEATURE_ADC, 0, None),
        Request::PowerOff => call(FEATURE_ADC, 1, None),
        Request::SetPowerOff(minutes) => call(FEATURE_ADC, 2, Some(minutes)),
        Request::Sidetone => call(FEATURE_SIDETONE, 0, None),
        Request::SetSidetone(level) => call(FEATURE_SIDETONE, 1, Some(level)),
        Request::FindFeature(id) => {
            let [high, low] = id.to_be_bytes();
            Some(vec![0x11, 0xFF, 0, SOFTWARE_ID, high, low])
        }
        Request::Charging | Request::Connection | Request::Save | Request::Wake(_) => None,
    }
}

fn cloud_two(request: Request) -> Option<Vec<u8>> {
    let ask = |command| Some(vec![0x06, 0xFF, 0xBB, command]);
    match request {
        Request::Status => ask(0x02),
        Request::Charging => ask(0x03),
        Request::PowerOff => ask(0x07),
        Request::SetPowerOff(minutes) => Some(vec![0x06, 0xFF, 0xBB, 0x22, minutes]),
        Request::Sidetone => ask(0x06),
        Request::SetSidetone(on) => Some(vec![0x06, 0xFF, 0xBB, 0x21, on]),
        // Asking whether it is connected has a side effect ([`NEVER_SENT`]).
        Request::Connection | Request::Save | Request::Wake(_) | Request::FindFeature(_) => None,
    }
}

fn cloud_three(request: Request) -> Option<Vec<u8>> {
    let ask = |command| Some(vec![0x0C, 0x02, 0x03, 0x01, 0x00, command]);
    match request {
        Request::Status => ask(0x06),
        Request::Charging => ask(0x48),
        Request::Connection => ask(0x02),
        Request::SetSidetone(on) => Some(vec![0x0C, 0x02, 0x03, 0x00, 0x00, 0x0D, on]),
        Request::Sidetone => ask(0x16),
        Request::PowerOff => ask(0x4B),
        Request::SetPowerOff(minutes) => {
            let [high, low] = u16::from(minutes).checked_mul(60)?.to_be_bytes();
            Some(vec![0x0C, 0x02, 0x03, 0x00, 0x00, 0x4A, high, low])
        }
        Request::Save | Request::Wake(_) | Request::FindFeature(_) => None,
    }
}

fn newer_corsair(request: Request) -> Option<Vec<u8>> {
    let ask = |whom, number| Some(vec![0x02, whom, 0x02, number]);
    match request {
        Request::Status => ask(9, 0x0F),
        Request::Charging => ask(9, 0x10),
        Request::Connection => ask(9, 0x12),
        Request::Wake(0) => ask(8, 0x13),
        Request::Wake(1) => ask(8, 0x12),
        Request::Wake(_)
        | Request::Sidetone
        | Request::SetSidetone(_)
        | Request::PowerOff
        | Request::SetPowerOff(_)
        | Request::Save
        | Request::FindFeature(_) => None,
    }
}

fn cloud_three_wireless(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status => Some(vec![0x66, 0x89]),
        Request::Charging => Some(vec![0x66, 0x8A]),
        Request::Connection => Some(vec![0x66, 0x82]),
        Request::Sidetone => Some(vec![0x66, 0x84]),
        Request::SetSidetone(on) => Some(vec![0x66, 0x01, on]),
        Request::PowerOff => Some(vec![0x66, 0x85]),
        Request::SetPowerOff(minutes) => Some(vec![0x66, 0x02, minutes]),
        Request::Save | Request::Wake(_) | Request::FindFeature(_) => None,
    }
}

fn cloud_alpha(request: Request) -> Option<Vec<u8>> {
    match request {
        Request::Status => Some(vec![0x21, 0xBB, 0x0B]),
        Request::Charging => Some(vec![0x21, 0xBB, 0x0C]),
        Request::Connection => Some(vec![0x21, 0xBB, 0x03]),
        Request::PowerOff => Some(vec![0x21, 0xBB, 0x07]),
        Request::SetPowerOff(minutes) => Some(vec![0x21, 0xBB, 0x12, minutes]),
        Request::Sidetone
        | Request::SetSidetone(_)
        | Request::Save
        | Request::Wake(_)
        | Request::FindFeature(_) => None,
    }
}

/// The command in finished bytes, and the bytes after it. `SteelSeries` and `HyperX`: the command byte.
/// Corsair: the first two bytes, or who is asked, what is done and the number. HID++: the feature id and, in the last two hex digits, the function.
fn command_of(family: Family, bytes: &[u8], feature: Option<Feature>) -> Option<(u32, &[u8])> {
    match (family, bytes) {
        (
            Family::NovaPercent
            | Family::NovaSteps
            | Family::NovaFive
            | Family::ArctisNine
            | Family::GameBuds,
            [0, command, rest @ ..],
        )
        | (Family::NovaElite, [1, command, rest @ ..])
        | (Family::ArctisOne | Family::ArctisSeven | Family::NovaPro, [0x06, command, rest @ ..])
        | (Family::CloudThree, [0x66, command, rest @ ..])
        | (Family::CloudAlpha, [0x21, 0xBB, command, rest @ ..])
        | (Family::CloudTwo, [0x06, 0xFF, 0xBB, command, rest @ ..])
        | (Family::CloudThreeS, [0x0C, 0x02, 0x03, 0 | 1, 0, command, rest @ ..]) => {
            Some((u32::from(*command), rest))
        }
        (Family::ArctisPro, [0, command, 0xAA, rest @ ..]) => Some((u32::from(*command), rest)),
        (Family::Centurion, [0x51, length, 0, message @ ..])
        | (Family::CenturionLater, [0x50, 0x23, length, 0, message @ ..]) => {
            let whole = usize::from(*length) == message.len().saturating_add(1);
            centurion_command(message, feature).filter(|_| whole)
        }
        (Family::CorsairNew, [0x02, whom, what, number, rest @ ..]) => {
            Some((u32::from_be_bytes([0, *whom, *what, *number]), rest))
        }
        (Family::CorsairVoid, [first, second, rest @ ..]) => {
            Some((u32::from(u16::from_be_bytes([*first, *second])), rest))
        }
        (Family::HidPp, [0x11, 0xFF, 0, SOFTWARE_ID, rest @ ..]) => Some((0, rest)),
        (Family::HidPp, [0x11, 0xFF, index, function, rest @ ..]) => {
            let found = feature.filter(|f| f.index == *index)?;
            Some(((u32::from(found.id) << 8) | u32::from(function >> 4), rest))
        }
        _ => None,
    }
}

/// The same for the message of a PRO X 2.
fn centurion_command(message: &[u8], feature: Option<Feature>) -> Option<(u32, &[u8])> {
    const PASS_ON: u8 = 0x10 | SOFTWARE_ID;
    let bridge = FEATURE_BRIDGE.to_be_bytes();
    let (length, asked) = match message {
        // The dongle itself: only where its bridge is, and whether a headset is connected.
        [0, SOFTWARE_ID, id @ ..] => return (*id == bridge).then_some((0, id)),
        [BRIDGE, SOFTWARE_ID, rest @ ..] => {
            return Some((u32::from(FEATURE_BRIDGE) << 8, rest));
        }
        [BRIDGE, PASS_ON, 0, length, asked @ ..] => (*length, asked),
        _ => return None,
    };
    if usize::from(length) != asked.len() {
        return None;
    }
    match asked {
        [0, 0, SOFTWARE_ID, id @ ..] => (*id != bridge).then_some((0, id)),
        [0, index, function, rest @ ..] if function & 0x0F == SOFTWARE_ID => {
            let found = feature.filter(|f| f.index == *index)?;
            let command = (u32::from(found.id) << 8) | u32::from(function >> 4);
            // A level is that of the first microphone.
            let rest = match rest {
                [1, level @ ..] if command == call(0x0604, 1) => level,
                _ => rest,
            };
            Some((command, rest))
        }
        _ => None,
    }
}

/// The name of this command when it is never sent to the family.
pub(super) fn denied(family: Family, command: u32) -> Option<&'static str> {
    let mut never = NEVER_SENT.iter();
    never
        .find(|n| n.families.contains(&family) && n.command == command)
        .map(|n| n.name)
}

/// The last look at the finished bytes.
fn check(family: Family, bytes: &[u8], feature: Option<Feature>) -> Result<(), Refusal> {
    let (command, rest) = command_of(family, bytes, feature).ok_or(Refusal::NotListed(u32::MAX))?;
    // A question about a feature counts as the feature: not even its place is asked for.
    let by_feature = matches!(
        family,
        Family::HidPp | Family::Centurion | Family::CenturionLater
    );
    let asked = match (family, command, rest) {
        (Family::HidPp | Family::Centurion | Family::CenturionLater, 0, [high, low]) => {
            u32::from(u16::from_be_bytes([*high, *low])) << 8
        }
        _ => command,
    };
    let denied = |c: u32| {
        NEVER_SENT
            .iter()
            .find(|n| n.families.contains(&family) && n.command == c)
    };
    if let Some(never) = denied(command)
        .or_else(|| denied(asked))
        .or_else(|| by_feature.then(|| denied(asked & !0xFF)).flatten())
    {
        return Err(Refusal::NeverSent(never.name));
    }
    let sent = SENT
        .iter()
        .find(|s| s.families.contains(&family) && s.command == command)
        .ok_or(Refusal::NotListed(command))?;
    if by_feature && command == 0 {
        // Only the features we use may be looked for.
        return match (family, asked >> 8) {
            (Family::HidPp, 0x8300 | 0x1F20)
            | (Family::Centurion, 0x0003 | 0x0104 | 0x0108 | 0x0604)
            // The others are for [`addressed`].
            | (Family::CenturionLater, 0x0003 | 0x0104) => Ok(()),
            _ => Err(Refusal::NotListed(asked)),
        };
    }
    let fits = match (sent.values, rest) {
        (None, []) => true,
        (Some(_), [0, level]) if (family, command) == (Family::ArctisNine, 0x06) => {
            SIDETONES.contains(level)
        }
        (Some((low, high)), [0, first, second])
            if (family, command) == (Family::ArctisNine, 0x04) =>
        {
            let seconds = u16::from_be_bytes([*first, *second]);
            (low..=high).any(|m| u16::from(m).checked_mul(60) == Some(seconds))
        }
        (Some(_), _) if family == Family::ArctisNine => false,
        (Some((low, high)), [value]) if command != CLOUD_THREE_TIMER => {
            (low..=high).contains(value)
        }
        (Some((low, high)), [first, second]) if command == CLOUD_THREE_TIMER => {
            let seconds = u16::from_be_bytes([*first, *second]);
            (low..=high).any(|m| u16::from(m).checked_mul(60) == Some(seconds))
        }
        _ => false,
    };
    fits.then_some(()).ok_or(Refusal::Value(command))
}

#[cfg(test)]
mod tests;
