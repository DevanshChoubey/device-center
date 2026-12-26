//! What kind of source a link beside a command is.
//!
//! One official source is enough for a command and its values (the owner, 2026-12-25). Official is the maker's own app, its
//! data files, its documents, its published source code or its firmware, and a published reading of those that can be
//! followed: it names the app and the place in it. Every other project is an ordinary source, and then two are needed that did
//! not take it from each other. What was seen on a real device beats both: a command known to do harm, or not to work, is not sent.
//!
//! Only what is listed here counts as official. A project that says no more than "from the app" is not.

use crate::wire::{Basis, Source};

/// A published text that is official, and what it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Official {
    /// Every link that starts with this is into that text. It has the commit in it.
    pub starts: &'static str,
    /// What of the maker's it is, or is a reading of.
    pub app: &'static str,
    /// The place in it.
    pub place: &'static str,
}

/// The official ones that are used.
#[rustfmt::skip]
pub static OFFICIAL: &[Official] = &[
    Official {
        starts: "https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/",
        app: "the firmware of the Rival 3 Gen 2",
        place: "its command table, and the function of each command",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/rival-3-v2.ts",
        app: "SteelSeries GG 121.0.0",
        place: "apps/engine/install/deviceSpecifications/rival-3-v2.lisp",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/prime-mini.ts",
        app: "SteelSeries GG 121.0.0",
        place: "apps/engine/install/deviceSpecifications/prime_mini.lisp",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/aerox/",
        app: "the firmware 1.2.4 of the Aerox 9 Wireless and of its receiver",
        place: "the handler of each command",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/arctis/",
        app: "the firmware 1.1 of the transmitter of the Arctis 9",
        place: "the handler of each command",
    },
    // Its `firmware_checked` names the version that every command of a model was checked against (devices/README.md there). Only models
    // that have one are taken from here.
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/devices/families/mice.json",
        app: "the firmware of each mouse, as SteelSeries GG ships it",
        place: "the version in firmware_checked of the model",
    },
    // As above. Only the Nova 7 and 7P of the first firmware are taken from here (`headsets::unread`).
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/devices/families/headsets.json",
        app: "the firmware of each headset, as SteelSeries GG ships it",
        place: "the version in firmware_checked of the model",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_pro_wireless.yaml",
        app: "SteelSeries' own description of the device (docs/v3-backlog.md L303 there)",
        place: "base_arctis_nova_pro_wireless.device",
    },
    Official {
        starts: "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#",
        app: "Logitech's own papers on the features of HID++ 2.0",
        place: "the file named in the link",
    },
    Official {
        starts: "https://github.com/trulyliu/NeoBuds-Connect/blob/302ec8157adb94bc216b4658b6dc14e78fe4adae/MECHANICS.md",
        app: "Edifier's app 8.5.6",
        place: "the class and the address in classes4.dex that it names for each command",
    },
];

/// The day the sources of mice, keyboards and gaming headsets were last read.
const READ: &str = "2026-12-25";

/// What the maker's own thing is that `url` leads to; `None` for an ordinary source.
#[must_use]
pub fn official(url: &str) -> Option<&'static Official> {
    OFFICIAL.iter().find(|o| url.starts_with(o.starts))
}

/// What the command `id`, called `name`, rests on, by its two links: the official one when there is one.
#[must_use]
pub fn basis(id: u16, name: &'static str, urls: [&'static str; 2]) -> Basis {
    let source = |url| Source::Command {
        name,
        id,
        url,
        date: READ,
    };
    let found = urls.into_iter().find_map(|u| Some((u, official(u)?)));
    match found {
        Some((url, o)) => Basis::Official {
            app: o.app,
            place: o.place,
            read_in: source(url),
        },
        None => Basis::Separate(urls.map(source)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_official_source_names_the_place_and_is_pinned() {
        for o in OFFICIAL {
            assert_eq!(official(o.starts), Some(o));
            // The rest of a link: a file, or a line in the one that is named.
            let ordinary = "https://github.com/a/b/blob/0123456/c.md";
            let basis = basis(1, "a command", [ordinary, o.starts]);
            assert!(matches!(basis, Basis::Official { .. }), "{}", o.starts);
        }
        // It says "read from the product's own app" and names no place: an ordinary source.
        let rztray = "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md";
        assert_eq!(official(rztray), None);
        let alone = basis(1, "a command", [rztray, rztray]);
        assert_eq!(
            alone.lacks(1),
            Some("two sources that are not the same project")
        );
    }
}
