//! Earbuds on Bluetooth LE through the manager: how the link is opened, and what is left when there is none.
//!
//! The devices are made up (derived-doc): the tests are about what the manager opens, not about frames.

use std::sync::Arc;

use dc_core::{LinkState, Reading};
use dc_protocol::address::AddressClaim;
use dc_protocol::model::{GFPS_UUID, Uuid128};
use dc_transport::{
    BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, TransportError, parse,
};

use crate::helpers::*;

fn earbuds(name: &str, uuids: Vec<Uuid128>, error: TransportError) -> Arc<Scripted> {
    let device = PairedDevice {
        addr: BtAddr([2, 0, 0, 0, 0, 1]),
        name: Some(name.to_owned()),
        modalias: None,
        uuids,
        connected: true,
        identity_known: true,
    };
    let recorded = RecordedTransport::new(device, parse("# provenance: derived-doc\n").unwrap());
    let scripted = Arc::new(Scripted::new(recorded, 0));
    *scripted.modalias.lock().unwrap() = None;
    *scripted.open_error.lock().unwrap() = Some(error);
    scripted
}

fn reason<T>(reading: &Reading<T>) -> Option<&str> {
    match reading {
        Reading::Unsupported { reason } => Some(reason),
        Reading::Value { .. } | Reading::Error(_) => None,
    }
}

/// Only an address whose advert names the paired one in the maker's way is asked for, and looked for once.
#[tokio::test(start_paused = true)]
async fn the_link_goes_to_the_address_that_the_makers_advert_ties_to_the_device() {
    for (name, ours) in [
        ("QCY H3 Pro", AddressClaim::Qcy),
        ("QCY MeloBuds Pro", AddressClaim::Qcy),
        ("TOZO NC9", AddressClaim::Tozo),
    ] {
        let scripted = earbuds(name, Vec::new(), TransportError::ServiceNotFound);
        let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
        let s = h
            .first("no channel", |s| reason(&s.battery[0].reading).is_some())
            .await;
        assert!(matches!(s.link, LinkState::Connected { .. }));
        assert!(reason(&s.battery[0].reading).unwrap().contains("reconnect"));
        h.at(300_000).await;
        let opened = scripted.profiles();
        let [
            LinkProfile::Gatt {
                claim, discover, ..
            },
        ] = opened.as_slice()
        else {
            panic!("{opened:?}");
        };
        assert_eq!((*claim, *discover), (ours, true), "{name}");
    }
}

/// Windows and macOS refuse Bluetooth LE links; what Fast Pair told there before this app knew the model it still tells.
#[tokio::test(start_paused = true)]
async fn fast_pair_is_read_where_no_low_energy_link_is_opened() {
    const REASON: &str = "Bluetooth LE (GATT) devices are not supported on Windows yet";
    for error in [
        TransportError::Unsupported { reason: REASON },
        TransportError::ServiceNotFound,
        TransportError::Timeout,
    ] {
        let scripted = earbuds("QCY H3 Pro", vec![GFPS_UUID], error);
        let mut h = start(Arc::clone(&scripted) as Arc<dyn Transport>);
        let s = h.first("over Fast Pair", |s| s.gfps.is_some()).await;
        assert_eq!(s.model, Some("QCY H3 Pro"));
        let noise = &s.earbuds.as_ref().unwrap().settings[0].reading;
        assert!(reason(noise).is_some(), "{noise:?}");
        h.at(20_000).await;
        let opened = scripted.profiles();
        assert!(matches!(opened[0], LinkProfile::Gatt { .. }), "{opened:?}");
        assert!(
            opened[1..]
                .iter()
                .all(|p| *p == LinkProfile::Rfcomm { service: GFPS_UUID }),
            "{opened:?}"
        );
        assert!(opened.len() > 1);
    }
}
