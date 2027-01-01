//! "Report that it works": what an owner tells of their device, as text and as a link that opens GitHub's form
//! with that text in its fields; and what owners told before ([`confirmed`]).
//!
//! Nothing is sent from here, and nothing here opens a browser. A report holds no name a person gave, no
//! address, no serial number and no name of the computer or its user (rule D7): its facts come from our own
//! tables, or go through `check::personal`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use dc_core::{Brand, Freshness, Reading};

use crate::DeviceSnapshot;
use crate::check::System;
use crate::check::personal::Personal;
use crate::check::words;
use crate::input_devices::InputSnapshot;

pub mod confirmed;
mod groups;
#[cfg(test)]
mod tests;

pub use confirmed::Confirmed;
pub use groups::Group;
pub(crate) use groups::of_device as groups_of;

/// Where the project is.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// The longest link that is made. GitHub's server answers a link that is too long for it with an error page and
/// does not say in numbers what that is; this is the owner's limit.
pub const LONGEST_LINK: usize = 6000;
/// The most characters of a value that is not made of our own words.
const LONGEST_VALUE: usize = 80;

/// How the device is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Connection {
    /// Bluetooth.
    Bluetooth,
    /// Its own receiver on USB.
    UsbReceiver,
    /// Its cable.
    UsbCable,
}

impl Connection {
    fn words(self) -> &'static str {
        match self {
            Self::Bluetooth => "Bluetooth",
            Self::UsbReceiver => "USB receiver",
            Self::UsbCable => "USB cable",
        }
    }
}

/// What a person says of a group of settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Answer {
    /// It works.
    Works,
    /// It does not work.
    DoesNotWork,
    /// They did not try it: so it is until they say something else.
    #[default]
    NotTried,
}

impl Answer {
    /// The answers in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Works, Self::DoesNotWork, Self::NotTried];

    /// The label of its button.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Works => "Works",
            Self::DoesNotWork => "Does not work",
            Self::NotTried => "Not tried",
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::Works => "works",
            Self::DoesNotWork => "does not work",
            Self::NotTried => "not tried",
        }
    }
}

/// The device and the computer a report is about, without what the person says of them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Subject {
    /// Brand and model; `None` when the device did not say.
    model: Option<String>,
    /// The maker's number and the product's, or the product id its own protocol has.
    product: Option<String>,
    firmware: Option<String>,
    /// The version of the app that made it.
    app: String,
    system: String,
    connection: Connection,
    groups: Vec<Group>,
}

/// One field of the form.
struct Field {
    /// Its `id` in `.github/ISSUE_TEMPLATE/device.yml`.
    id: &'static str,
    /// Its `label` there.
    label: &'static str,
    /// `None` when it is not known: the form's field is then empty.
    value: Option<String>,
}

const NOT_KNOWN: &str = "not known";
const NO_MODEL: &str = "not known, please write it in the form";

/// `text` on one line and not longer than a report may have it.
fn short(text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = line.trim();
    if line.chars().count() <= LONGEST_VALUE {
        return line.to_owned();
    }
    let cut = line.chars().take(LONGEST_VALUE.saturating_sub(1));
    cut.chain(['\u{2026}']).collect()
}

impl Subject {
    pub(crate) fn new(
        model: Option<String>,
        system: &System,
        connection: Connection,
        groups: Vec<Group>,
    ) -> Self {
        Self {
            model: model.map(|m| short(&m)),
            product: None,
            firmware: None,
            app: env!("CARGO_PKG_VERSION").to_owned(),
            system: short(&format!("{} ({})", system.name, system.processor)),
            connection,
            groups,
        }
    }

    /// The subject of a device on Bluetooth. `ids` are the numbers of its maker and its product, if the system has them.
    pub(crate) fn of_device(
        device: &DeviceSnapshot,
        ids: Option<(u16, u16)>,
        system: &System,
        personal: &Personal,
    ) -> Self {
        let firmware = match &device.firmware {
            Reading::Value { value, freshness } => match freshness {
                Freshness::Live { .. } | Freshness::Snapshot { .. } => {
                    Some(short(&personal.clean_version(value)))
                }
                // Of an earlier connection: it can have changed since.
                Freshness::Stale { .. } => None,
            },
            Reading::Unsupported { .. } | Reading::Error(_) => None,
        };
        let own = || {
            let oppo = device.oppo.as_ref().and_then(|o| o.product_id);
            let fast_pair = device.gfps.as_ref().and_then(|g| g.model_id.value());
            oppo.or(fast_pair.copied()).map(|id| format!("{id:06X}"))
        };
        Self {
            product: ids.map(usb).or_else(own),
            firmware,
            ..Self::new(
                full_model(device),
                system,
                Connection::Bluetooth,
                groups_of(device),
            )
        }
    }

    pub(crate) fn with_ids(self, ids: (u16, u16)) -> Self {
        Self {
            product: Some(usb(ids)),
            ..self
        }
    }

    /// The groups of settings the device has, to be answered for.
    #[must_use]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// What owners said of this model before; `None` when the model is not known.
    #[must_use]
    pub fn confirmed(&self) -> Option<Confirmed> {
        let model = self.model.as_deref()?;
        Some(confirmed::find(model, self.connection))
    }
}

fn usb((vendor, product): (u16, u16)) -> String {
    format!("{vendor:04X}:{product:04X}")
}

/// What a person tells of their device. Every group is "not tried" until they say something else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    subject: Subject,
    answers: BTreeMap<Group, Answer>,
}

impl Told {
    /// Nothing said yet.
    #[must_use]
    pub fn about(subject: Subject) -> Self {
        Self {
            subject,
            answers: BTreeMap::new(),
        }
    }

    /// The device and the computer.
    #[must_use]
    pub fn subject(&self) -> &Subject {
        &self.subject
    }

    /// Takes in what the person says of `group`. A group the device does not have is not taken in.
    pub fn say(&mut self, group: Group, answer: Answer) {
        if self.subject.groups.contains(&group) {
            self.answers.insert(group, answer);
        }
    }

    /// What the person said of `group`.
    #[must_use]
    pub fn answer(&self, group: Group) -> Answer {
        self.answers.get(&group).copied().unwrap_or_default()
    }

    /// Whether there is anything to tell: something was tried.
    #[must_use]
    pub fn says_something(&self) -> bool {
        self.answers.values().any(|a| match a {
            Answer::Works | Answer::DoesNotWork => true,
            Answer::NotTried => false,
        })
    }

    fn fields(&self) -> [Field; 7] {
        let s = &self.subject;
        let known = |value: &str| Some(value.to_owned());
        let field = |id, label, value| Field { id, label, value };
        let tried: Vec<String> = s
            .groups
            .iter()
            .map(|g| format!("- {}: {}", g.label(), self.answer(*g).words()))
            .collect();
        [
            field("model", "Brand and model", s.model.clone()),
            field("product", "Product id", s.product.clone()),
            field("firmware", "Firmware", s.firmware.clone()),
            field("app", "Device Center", known(&s.app)),
            field("platform", "System", known(&s.system)),
            field("connection", "Connection", known(s.connection.words())),
            field("checked", "What was tried", Some(tried.join("\n"))),
        ]
    }

    /// The report: what [`Told::link`] puts into the form, line by line.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for Field { id, label, value } in self.fields() {
            let none = if id == "model" { NO_MODEL } else { NOT_KNOWN };
            let sign = if id == "checked" { '\n' } else { ' ' };
            let value = value.as_deref().unwrap_or(none);
            let _ = writeln!(out, "{label}:{sign}{value}");
        }
        out
    }

    /// The address of the form on GitHub with [`Told::text`] in its fields. Opening it sends nothing: the person
    /// reads the form and sends it. It is never longer than [`LONGEST_LINK`], as every value has its limit.
    #[must_use]
    pub fn link(&self) -> String {
        let model = self.subject.model.as_deref().unwrap_or_default();
        let mut out = format!("{REPOSITORY}/issues/new?template=device.yml&title=");
        encode(&mut out, &format!("[device] {model}"));
        for Field { id, value, .. } in self.fields() {
            if let Some(value) = value {
                let _ = write!(out, "&{id}=");
                encode(&mut out, &value);
            }
        }
        out
    }
}

/// Appends `text` with everything but unreserved characters escaped.
// derived-doc: RFC 3986, sections 2.1 and 2.3 (rfc-editor.org/rfc/rfc3986): `ALPHA / DIGIT / "-" / "." / "_" / "~"`
// stand for themselves, every other byte of the UTF-8 text is `%` and two hexadecimal digits in capitals.
fn encode(out: &mut String, text: &str) {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// Brand and model of `device`, as every page and report has them; `None` while only its family is known, and for a
/// name that stands for many models: what one owner says of theirs is not true of the others.
#[must_use]
pub fn full_model(device: &DeviceSnapshot) -> Option<String> {
    let many = [
        dc_protocol::gfps::recognise::MODEL_LABEL,
        dc_protocol::pixel::models::PIXEL_BUDS.name,
    ];
    let model = words::named_model(device).filter(|m| !many.contains(m))?;
    Some(
        device
            .brand
            .map_or_else(|| model.to_owned(), |brand| brand_model_label(brand, model)),
    )
}

/// The model of a mouse or keyboard by the name it is listed under; `None` while that says only what it is, such
/// as "Logitech Lightspeed receiver" before the mouse behind it was heard.
pub(crate) fn model_of_input(device: &InputSnapshot) -> Option<&str> {
    let name = device.peripheral.name.as_deref()?;
    let kind = name.rsplit(' ').next()?.to_lowercase();
    let only_a_kind = ["receiver", "device", "keyboard", "mouse"].contains(&kind.as_str());
    (!only_a_kind).then_some(name)
}

/// The brand's name as the mock writes it (`brand: "Sony"`, design/mock/index.html:500; Samsung, :516, commit ad7aa27).
#[must_use]
pub fn brand_label(brand: Brand) -> &'static str {
    match brand {
        Brand::Sony => "Sony",
        Brand::Samsung => "Samsung",
        // A factual compatibility label (rule F5; design/mock/brands/pixel.js, G134).
        Brand::Google => "Google",
        Brand::OnePlus => "OnePlus",
        Brand::Realme => "Realme",
        Brand::CambridgeAudio => "Cambridge Audio",
        Brand::Xiaomi => "Xiaomi",
        Brand::Sennheiser => "Sennheiser",
        Brand::Apple => "Apple",
        Brand::Edifier => "Edifier",
        Brand::Oppo => "OPPO",
        Brand::Dizo => "DIZO",
        Brand::Vivo => "vivo",
        Brand::Iqoo => "iQOO",
        Brand::Jbl => "JBL",
        Brand::Huawei => "Huawei",
        Brand::Honor => "Honor",
        Brand::Jabra => "Jabra",
        Brand::Soundpeats => "SOUNDPEATS",
        Brand::Truefree => "TRUEFREE",
        Brand::Earfun => "EarFun",
        Brand::OneMore => "1MORE",
        Brand::Technics => "Technics",
        Brand::Moondrop => "Moondrop",
        Brand::Motorola => "Motorola",
        Brand::Baseus => "Baseus",
        Brand::Haylou => "Haylou",
        Brand::Qcy => "QCY",
        Brand::Tozo => "TOZO",
        Brand::Shokz => "Shokz",
        Brand::Skullcandy => "Skullcandy",
        Brand::Bose => "Bose",
        Brand::Soundcore => "Soundcore",
        Brand::Nothing => "Nothing",
    }
}

/// `"{brand} {model}"`, or the model alone when it already starts with the brand label and a
/// space (case-insensitive), so a Nothing model named "Nothing Ear (a)" is not shown as "Nothing
/// Nothing Ear (a)". CMF models do not start with the label and keep it ("Nothing CMF Buds 2").
#[must_use]
pub fn brand_model_label(brand: Brand, model: &str) -> String {
    let label = brand_label(brand);
    let starts = model
        .get(..label.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(label))
        && model
            .get(label.len()..)
            .is_some_and(|rest| rest.starts_with(' '));
    if starts {
        model.to_owned()
    } else {
        format!("{label} {model}")
    }
}
