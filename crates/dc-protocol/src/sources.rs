//! What kind of source a link beside a command is.
//!
//! One official source is enough for a command and its values (the owner, 2026-12-25). Official is the maker's own app, its
//! data files, its documents, its published source code or its firmware, and a published reading of those that can be
//! followed: it names the app and the place in it. Every other project is an ordinary source, and then two are needed that did
//! not take it from each other. What was seen on a real device beats both: a command known to do harm, or not to work, is not sent.
//!
//! Only what is listed here counts as official. A project that says no more than "from the app" is not.

/// A published text that is official, and what it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Official {
    /// Every link that starts with this is into that text. It has the commit in it.
    pub starts: &'static str,
    /// What of the maker's it is, or is a reading of, and the place.
    pub names: &'static str,
}

/// The official ones that are used.
#[rustfmt::skip]
pub static OFFICIAL: &[Official] = &[
    Official {
        starts: "https://github.com/MrMati/rival_re/blob/4f5a3e125b6cbfebe4e9a0d9196e0a24dca0b9f5/",
        names: "the firmware of the Rival 3 Gen 2, its command table and each function with its address",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/rival-3-v2.ts",
        names: "SteelSeries GG 121.0.0, apps/engine/install/deviceSpecifications/rival-3-v2.lisp",
    },
    Official {
        starts: "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/src/steelseries/prime-mini.ts",
        names: "SteelSeries GG 121.0.0, apps/engine/install/deviceSpecifications/prime_mini.lisp",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/aerox/",
        names: "the firmware 1.2.4 of the Aerox 9 Wireless and of its receiver, the handler of each command",
    },
    Official {
        starts: "https://github.com/milescoviello/steelmc/blob/7f97b20bdce95308930b836028ea13f3077b7f46/arctis/",
        names: "the firmware 1.1 of the transmitter of the Arctis 9, the handler of each command",
    },
    Official {
        starts: "https://github.com/elegos/Linux-Arctis-Manager/blob/1ccd4e47c2f4daf714c0dde88287c2b8b352070b/daemon/device-configs/base_arctis_nova_pro_wireless.yaml",
        names: "SteelSeries' own base_arctis_nova_pro_wireless.device (docs/v3-backlog.md L303 there)",
    },
    Official {
        starts: "https://github.com/mevdschee/logirgb/blob/210216ec4097dd56aa88ed3858d6c562789af846/research/drive-download.zip#",
        names: "Logitech's own papers on the features of HID++ 2.0, one file each",
    },
];

/// What the maker's own thing is that `url` leads to; `None` for an ordinary source.
#[must_use]
pub fn official(url: &str) -> Option<&'static str> {
    let found = OFFICIAL.iter().find(|o| url.starts_with(o.starts));
    found.map(|o| o.names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_official_source_names_the_place_and_is_pinned() {
        for o in OFFICIAL {
            assert!(o.names.len() > 20, "{}", o.starts);
            let commit = o
                .starts
                .split('/')
                .any(|part| part.len() == 40 && part.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(commit, "{}", o.starts);
            assert_eq!(official(o.starts), Some(o.names));
        }
        // It says "read from the product's own app" and names no place: an ordinary source.
        let rztray = "https://github.com/Couiz/rztray/blob/6518c4db9ba1f962c842188df966b8b1fae3b4a8/docs/protocol.md";
        assert_eq!(official(rztray), None);
    }
}
