//! How many owners said that a model works: `docs/confirmed.json`, and the words for it.
//!
//! The file holds only what people reported of real devices (rule E2), and is changed by hand
//! (`CONTRIBUTING.md`). Nothing is added to it here, and a recording never counts.

use std::sync::LazyLock;

use super::{Connection, full_model};
use crate::DeviceSnapshot;
use crate::input_devices::InputSnapshot;

const FILE: &str = include_str!("../../../../docs/confirmed.json");

/// The models of the file. That it can be read is a test's matter; if it could not, nothing would
/// be called confirmed.
static MODELS: LazyLock<Vec<Entry>> =
    LazyLock::new(|| serde_json::from_str::<File>(FILE).map_or_default(|file| file.models));

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    models: Vec<Entry>,
}

/// One model of the file.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the tests and people read the other fields")
)]
struct Entry {
    /// Brand and model, as the app shows them.
    model: String,
    /// The USB or product id, where the report names one.
    #[serde(default)]
    id: Option<String>,
    /// For a mouse or keyboard: the way it was plugged in. Without it, either.
    #[serde(default)]
    connection: Option<Plugged>,
    /// How many different people.
    count: u32,
    systems: Vec<String>,
    /// When only a part was tried: that part.
    #[serde(default)]
    only: Option<String>,
    issues: Vec<String>,
    /// How many of the people are recorded in `docs/devices.md` and have no issue.
    without_issue: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Plugged {
    Receiver,
    Cable,
}

/// What owners said of one model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Confirmed {
    count: u32,
    systems: &'static [String],
    only: Option<&'static str>,
}

/// What owners said of `device`; `None` while its model is not known.
#[must_use]
pub fn of_device(device: &DeviceSnapshot) -> Option<Confirmed> {
    Some(find(&full_model(device)?, Connection::Bluetooth))
}

/// What owners said of a mouse or keyboard on USB; `None` while its model is not known.
#[must_use]
pub fn of_input(device: &InputSnapshot) -> Option<Confirmed> {
    let connection = if device.by_cable {
        Connection::UsbCable
    } else {
        Connection::UsbReceiver
    };
    Some(find(super::model_of_input(device)?, connection))
}

pub(super) fn find(model: &str, connection: Connection) -> Confirmed {
    let same_way = |entry: &Entry| match (entry.connection, connection) {
        (None, _)
        | (Some(Plugged::Receiver), Connection::UsbReceiver)
        | (Some(Plugged::Cable), Connection::UsbCable) => true,
        (Some(Plugged::Receiver), Connection::Bluetooth | Connection::UsbCable)
        | (Some(Plugged::Cable), Connection::Bluetooth | Connection::UsbReceiver) => false,
    };
    MODELS
        .iter()
        .find(|entry| entry.model == model && same_way(entry))
        .map_or_default(|entry| Confirmed {
            count: entry.count,
            systems: &entry.systems,
            only: entry.only.as_deref(),
        })
}

impl Confirmed {
    /// How many owners: "Confirmed by 3 owners", "Nobody has confirmed this yet".
    #[must_use]
    pub fn title(&self) -> String {
        let owners = match self.count {
            0 => return "Nobody has confirmed this yet".to_owned(),
            1 => "1 owner".to_owned(),
            n => format!("{n} owners"),
        };
        match self.only {
            None => format!("Confirmed by {owners}"),
            Some(_) => format!("Partly confirmed by {owners}"),
        }
    }

    /// Where, and which part if it was only one; `None` when nobody has.
    #[must_use]
    pub fn detail(&self) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        let systems = match self.systems {
            [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
            [one] => one.clone(),
            [..] => "a system that was not named".to_owned(),
        };
        let only = self.only.map_or_default(|part| format!(", {part} only"));
        Some(format!("On {systems}{only}."))
    }

    /// The line under [`Confirmed::title`] that asks for one more.
    #[must_use]
    pub fn invitation(&self) -> String {
        match self.detail() {
            Some(detail) => format!("{detail} Does it work for you too? Tell us"),
            None => "Does it work for you? Tell us".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const DEVICES: &str = include_str!("../../../../docs/devices.md");
    const SYSTEMS: [&str; 3] = ["Linux", "Windows", "macOS"];

    fn file() -> File {
        serde_json::from_str(FILE).unwrap()
    }

    #[test]
    fn the_file_has_its_form() {
        let mut models = BTreeSet::new();
        for e in file().models {
            let m = &e.model;
            assert!(
                models.insert((m.clone(), format!("{:?}", e.connection))),
                "{m} twice"
            );
            assert!(e.count > 0, "{m}: a model nobody confirmed has no entry");
            // Nobody is estimated: each person has an issue, or a line in docs/devices.md.
            let issues = u32::try_from(e.issues.len()).unwrap();
            assert_eq!(e.count, issues + e.without_issue, "{m}");
            let known = SYSTEMS.iter().filter(|s| e.systems.iter().any(|x| x == *s));
            assert_eq!(
                known.collect::<Vec<_>>(),
                e.systems.iter().collect::<Vec<_>>(),
                "{m}"
            );
            assert!(!e.systems.is_empty(), "{m}");
            let links: BTreeSet<&String> = e.issues.iter().collect();
            assert_eq!(links.len(), e.issues.len(), "{m}: an issue twice");
            for link in links {
                let number = link.strip_prefix(&format!("{}/issues/", super::super::REPOSITORY));
                let number = number.unwrap_or_else(|| panic!("{m}: {link}"));
                assert!(number.parse::<u32>().is_ok_and(|n| n > 0), "{m}: {link}");
            }
            if let Some(only) = &e.only {
                assert!(
                    !only.trim().is_empty() && !only.ends_with('.'),
                    "{m}: {only}"
                );
            }
            if let Some(id) = &e.id {
                let (vendor, product) = id.split_once(':').unwrap();
                for part in [vendor, product] {
                    assert!(
                        part.len() == 4 && u16::from_str_radix(part, 16).is_ok(),
                        "{m}: {id}"
                    );
                }
            }
        }
    }

    /// The table of `docs/devices.md` and the file say the same: `✅` is a model somebody confirmed whole.
    #[test]
    fn the_file_and_the_table_of_devices_agree() {
        let mut verified = BTreeSet::new();
        for row in DEVICES.lines().filter(|l| l.starts_with('|')) {
            let cells: Vec<&str> = row.split('|').map(str::trim).collect();
            if cells.len() < 8 {
                continue;
            }
            let on = (0..3).filter(|i| cells[4 + i] == "✅").map(|i| SYSTEMS[i]);
            let on: Vec<String> = on.map(str::to_owned).collect();
            if !on.is_empty() {
                verified.insert((format!("{} {}", cells[2], cells[3]), on));
            }
        }
        let whole = file().models.into_iter();
        let whole: BTreeSet<_> = whole
            .filter(|e| e.connection.is_none() && e.only.is_none())
            .map(|e| (e.model, e.systems))
            .collect();
        assert_eq!(whole, verified);
        // The others are told of in its text.
        for e in file().models {
            let name = e.model.split_once(' ').unwrap().1;
            assert!(DEVICES.contains(name), "{name}");
        }
    }

    #[test]
    fn an_id_is_the_one_of_its_model() {
        for e in file().models {
            let Some(id) = &e.id else { continue };
            let (vendor, product) = id.split_once(':').unwrap();
            let number = |s| u16::from_str_radix(s, 16).unwrap();
            let model = dc_protocol::input::find(number(vendor), number(product)).unwrap();
            assert_eq!(format!("{} {}", model.maker, model.name), e.model);
            let cable = model.plug == dc_protocol::input::Plug::Cable;
            assert_eq!(cable, e.connection == Some(Plugged::Cable));
        }
    }

    fn said(count: u32, systems: &[&str], only: Option<&'static str>) -> Confirmed {
        let systems: Vec<String> = systems.iter().map(|s| (*s).to_owned()).collect();
        Confirmed {
            count,
            systems: systems.leak(),
            only,
        }
    }

    // derived-doc: the texts are design/mock/report.js's.
    #[test]
    fn the_words_are_the_mocks() {
        let mock = include_str!("../../../../design/mock/report.js");
        let all = [
            Confirmed::default(),
            said(1, &["Linux"], None),
            said(3, &["Linux", "Windows"], None),
            said(1, &["Linux"], Some("its lights")),
        ];
        for c in all {
            assert!(
                mock.contains(&format!("\"{}\"", c.title())),
                "{}",
                c.title()
            );
            let line = c.invitation();
            let line = line.strip_suffix("Tell us").unwrap();
            assert!(mock.contains(line), "{line}");
        }
        assert_eq!(
            said(4, &SYSTEMS, None).detail().unwrap(),
            "On Linux, Windows and macOS."
        );
    }

    #[test]
    fn only_what_was_plugged_in_the_same_way_counts() {
        let mouse = "Razer Basilisk V3 Pro";
        assert_eq!(find(mouse, Connection::UsbReceiver).count, 1);
        assert_eq!(find(mouse, Connection::UsbCable), Confirmed::default());
        assert_eq!(find("Sony WH-1000XM4C", Connection::Bluetooth).count, 0);
        assert_eq!(find("Sony WH-1000XM4", Connection::Bluetooth).count, 1);
    }
}
