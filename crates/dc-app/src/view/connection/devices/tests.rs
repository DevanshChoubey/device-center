//! Expected values: derived-doc, design/mock/index.html `pageFConn` and `PL_LINE` ("Connected
//! devices" and "Address", New features 6, approved 2026-12-05) and the G123 scenes (`devices`,
//! `devices-reading` … `devices-earlier`, `devices-nc`, `devices-model`, `address-shown`),
//! approved by the coordinator 2026-12-06, with the coordinator's ruling of 2026-12-06 on a Sony
//! model that has no list. Studio Cans is the mock's XM4.

use dc_api::PairedHost;
use dc_core::{DeviceClass, DeviceId, Freshness, LinkState, ReadError, Reading};

use super::*;
use crate::view::fixtures::{at, live_at, now, studio_cans};

fn host(name: &str, connected: bool, playing: bool) -> PairedHost {
    PairedHost {
        name: name.to_owned(),
        connected,
        playing,
    }
}

/// The mock's three hosts (`pageFConn`, G123 (b)).
fn mock_hosts() -> Vec<PairedHost> {
    vec![
        host("Laptop", true, true),
        host("Work phone", true, false),
        host("Old tablet", false, false),
    ]
}

fn with(reading: Reading<Vec<PairedHost>>) -> DeviceSnapshot {
    let mut s = studio_cans(72);
    s.paired_hosts = reading;
    s
}

fn dash(group: &DevicesGroup) -> &str {
    match group {
        DevicesGroup::Dash(line) | DevicesGroup::NotOnModel(line) => line,
        DevicesGroup::Reading | DevicesGroup::List(_) => "",
    }
}

#[test]
fn devices_lists_the_hosts_by_the_names_the_device_reports() {
    let s = with(Reading::Value {
        value: mock_hosts(),
        freshness: live_at("2026-11-25T14:32:00Z"),
    });
    let DevicesGroup::List(rows) = devices_group(&s, &now()) else {
        panic!("a list");
    };
    let shown: Vec<(&str, &str, TagKind)> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.tag, r.kind))
        .collect();
    assert_eq!(
        shown,
        [
            ("Laptop", PLAYING, TagKind::Ok),
            ("Work phone", CONNECTED, TagKind::Ok),
            ("Old tablet", HOST_NOT_CONNECTED, TagKind::Plain),
        ]
    );
    // G123 (b): no host is ever "This computer".
    assert!(rows.iter().all(|r| !r.name.contains("This computer")));
}

#[test]
fn devices_unnamed_lists_an_empty_name_as_unnamed_device() {
    let s = with(Reading::Value {
        value: vec![host("", true, false), host("  ", false, false)],
        freshness: live_at("2026-11-25T14:32:00Z"),
    });
    let DevicesGroup::List(rows) = devices_group(&s, &now()) else {
        panic!("a list");
    };
    assert!(rows.iter().all(|r| r.name == UNNAMED), "{rows:?}");
}

#[test]
fn devices_empty_says_the_list_is_empty() {
    let s = with(Reading::Value {
        value: Vec::new(),
        freshness: live_at("2026-11-25T14:32:00Z"),
    });
    assert_eq!(
        dash(&devices_group(&s, &now())),
        "Studio Cans reported an empty list."
    );
}

#[test]
fn each_read_error_has_its_scene() {
    let cases = [
        (ReadError::NoReply, "Studio Cans did not answer."),
        (ReadError::LinkDropped, "Studio Cans did not answer."),
        (ReadError::ControlChannelBusy, BUSY),
        (
            ReadError::InvalidValue {
                what: "host name text",
                raw: 0xff,
            },
            "Studio Cans sent a list Device Center could not read.",
        ),
        (
            ReadError::NotReported,
            "Studio Cans sent a list Device Center could not read.",
        ),
        (ReadError::FeatureNotOnModel, NOT_ON_MODEL),
        (ReadError::ModelNotRecognised, NOT_ON_MODEL),
        (ReadError::NotConnected, NOT_CONNECTED),
    ];
    for (error, line) in cases {
        let s = with(Reading::Error(error.clone()));
        assert_eq!(dash(&devices_group(&s, &now())), line, "{error:?}");
    }
}

// derived-doc: `devices-reading` and design/mock/NOTES.md "Skeleton loading": a skeleton only
// while the read is in flight (a link younger than the reply wait); later the device has not
// answered.
#[test]
fn devices_reading_is_a_skeleton_only_while_the_read_is_in_flight() {
    let mut s = with(Reading::Error(ReadError::NotReadYet));
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:31:58Z"),
    };
    assert_eq!(devices_group(&s, &now()), DevicesGroup::Reading);
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:31:00Z"),
    };
    assert_eq!(
        dash(&devices_group(&s, &now())),
        "Studio Cans did not answer."
    );
}

fn devices_group_of(s: &DeviceSnapshot) -> DevicesGroup {
    devices_group(s, &now())
}

fn unsupported(model: &'static str) -> DeviceSnapshot {
    let mut s = with(Reading::Unsupported {
        reason: "any reason; the page never reads it".to_owned(),
    });
    s.model = Some(model);
    s
}

// The ruling of 2026-12-06: the model table, never the reason text. derived-upstream:
// deviceConfigs/WH-1000XM3.js has no dualConnection, WH-1000XM4.js has it (BudsLink c7d169b).
#[test]
fn unsupported_is_not_on_this_model_only_where_the_model_table_says_so() {
    assert_eq!(
        dash(&devices_group_of(&unsupported("WH-1000XM3"))),
        NOT_ON_MODEL
    );
    assert_eq!(
        dash(&devices_group_of(&unsupported("WH-1000XM4"))),
        "Studio Cans did not report this list."
    );
    // A model the table does not know is never guessed to lack the list.
    assert_eq!(
        dash(&devices_group_of(&unsupported("Not A Real Model"))),
        "Studio Cans did not report this list."
    );
}

#[test]
fn devices_nc_says_the_list_is_not_known_whatever_was_read() {
    for link in [
        LinkState::NotConnected { last_seen: None },
        LinkState::Connecting,
        LinkState::Reconnecting {
            lost_at: at("2026-11-25T14:29:00Z"),
        },
        LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        },
    ] {
        let mut s = with(Reading::Value {
            value: mock_hosts(),
            freshness: Freshness::Stale {
                since: at("2026-11-25T14:29:00Z"),
            },
        });
        s.link = link;
        assert_eq!(dash(&devices_group(&s, &now())), NOT_CONNECTED, "{link:?}");
    }
}

#[test]
fn devices_model_on_a_galaxy_device_names_the_model() {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        Some("Galaxy Buds Pro".to_owned()),
        Some("Galaxy Buds Pro"),
        Some(DeviceClass::Earbuds),
    );
    s.brand = Some(dc_core::Brand::Samsung);
    s.paired_hosts = Reading::Unsupported {
        reason: "paired hosts is not on Galaxy Buds Pro".to_owned(),
    };
    for link in [
        LinkState::NotConnected { last_seen: None },
        LinkState::Connected {
            since: at("2026-11-25T14:00:00Z"),
        },
    ] {
        s.link = link;
        assert_eq!(
            devices_group(&s, &now()),
            DevicesGroup::NotOnModel(
                "Device Center cannot change this on Samsung Galaxy Buds Pro.".to_owned()
            )
        );
    }
}

// G123 (c): the address is in the page only once asked for, and never in its Debug output.
// 02:00:00:00:00:01 is the fictional address of the XM4 fixtures (rule E8).
#[test]
fn the_address_is_hidden_until_asked_and_never_in_debug() {
    let s = studio_cans(72);
    assert_eq!(devices_page(&s, &now(), None).address, AddressRow::Hidden);
    let shown = dc_api::testing::address([2, 0, 0, 0, 0, 1]);
    let page = devices_page(&s, &now(), Some(shown));
    let AddressRow::Shown(address) = page.address else {
        panic!("shown");
    };
    assert_eq!(address.text(), "02:00:00:00:00:01");
    let debug = format!("{page:?}");
    assert!(!debug.contains("02:00:00:00:00:01"), "{debug}");
    assert!(!debug.contains("00:01"), "{debug}");
}
