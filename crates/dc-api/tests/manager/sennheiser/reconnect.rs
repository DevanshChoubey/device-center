//! Sennheiser reconnects through the device manager: link 1 is the Momentum Wireless 4 fixture;
//! link 2 is a script of its own (the helpers come from the parent module).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration-test helpers outside #[test] functions"
)]

use std::sync::atomic::{AtomicUsize, Ordering};

use dc_transport::{BoxFuture, Link, LinkProfile, Transport, TransportError, TransportEvent};
use tokio::sync::mpsc;

use super::*;

/// Opens `first` the first time and `later` every time after: two links of one device that go
/// differently. Events and the listing come from `first`.
struct TwoLinks {
    first: RecordedTransport,
    later: RecordedTransport,
    opens: AtomicUsize,
}

impl Transport for TwoLinks {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        self.first.paired_devices()
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        if self.opens.fetch_add(1, Ordering::SeqCst) == 0 {
            self.first.open(addr, profile)
        } else {
            self.later.open(addr, profile)
        }
    }

    fn forget(&self, addr: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        self.first.forget(addr)
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.first.events()
    }
}

/// The fixture's header lines and body lines.
fn split(text: &str) -> (String, Vec<String>) {
    let mut header = String::new();
    let mut body = Vec::new();
    for l in text.lines() {
        if l.starts_with('#') {
            header.push_str(l);
            header.push('\n');
        } else {
            body.push(l.to_owned());
        }
    }
    (header, body)
}

fn join(header: &str, body: &[String]) -> String {
    let mut text = header.to_owned();
    for l in body {
        text.push_str(l);
        text.push('\n');
    }
    text
}

/// Starts the manager on link 1 (the Momentum fixture, dropped at 1 s) with `later` as every
/// link after it, and returns the harness once link 1 has read everything.
async fn two_links(later: &str) -> (Harness, DeviceSnapshot, RecordedTransport) {
    let first = replay(MOMENTUM4).disconnect_at(1_000);
    let later = replay(later);
    let transport = TwoLinks {
        first,
        later: later.clone(),
        opens: AtomicUsize::new(0),
    };
    let mut h = start(Arc::new(transport));
    let s = h
        .first("the codec", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.codec.value().is_some())
        })
        .await;
    (h, s, later)
}

fn is_stale<T>(reading: &Reading<T>) -> bool {
    matches!(
        reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    )
}

/// Link 2's script when the model id is answered with an error, `after` being what follows the
/// first answer (the retry's lines).
fn model_id_error_then(after: &[&str]) -> String {
    let (header, body) = split(MOMENTUM4);
    let req = frame(0x1206, &[]);
    let mut lines = vec![
        body.first().cloned().unwrap(),
        format!("5 in {}", frame(0x1386, &[])),
        format!("6 out {req}"),
    ];
    lines.extend(after.iter().map(|l| (*l).to_owned()));
    join(&header, &lines)
}

#[tokio::test(start_paused = true)]
async fn a_stale_value_whose_reread_goes_unanswered_becomes_no_reply() {
    // Link 2 answers every read of the init except the noise-cancelling one. The value of link 1
    // is stale until link 2 reads it again; when that read is not answered within 5 s it says so,
    // it does not stay stale for the whole link.
    // derived-upstream: senhBudsSocket.js:57-111 (the reads and their replies), c7d169b; the
    // fixture is our own hand-written exchange, only its noise-cancelling reply is left out
    let (header, body) = split(MOMENTUM4);
    let without_anc: Vec<String> = body
        .into_iter()
        .filter(|l| !l.contains(" in ") || !l.ends_with("1b 05 01"))
        .collect();
    let (mut h, _, later) = two_links(&join(&header, &without_anc)).await;
    let s = h
        .first("stale", |s| {
            s.sennheiser.as_ref().is_some_and(|r| is_stale(&r.anc))
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    let s = h
        .first("no reply", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.anc == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert!(h.now_ms() < 20_000);
    // everything the device did answer was read again on link 2
    let r = s.sennheiser.unwrap();
    assert!(is_snapshot(&r.codec));
    assert_eq!(later.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_error_answer_to_the_model_id_on_a_later_link_is_asked_again_once() {
    // Link 1 named the model. Link 2's first model id answer is an error (the device was busy):
    // the model is asked for again once, the model of link 1 is not dropped, and the answer to
    // the second ask names it: the init runs and the values are read again.
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180),
    // c7d169b; the one retry is our rule (re-review of 2026-12-01, N2)
    let (_, body) = split(MOMENTUM4);
    let rest: Vec<&str> = body.get(1..).unwrap().iter().map(String::as_str).collect();
    let (mut h, _, later) = two_links(&model_id_error_then(&rest)).await;
    let s = h
        .first("read again on link 2", |s| {
            matches!(s.link, LinkState::Connected { since } if since > ms(1_000))
                && s.sennheiser.as_ref().is_some_and(|r| is_snapshot(&r.codec))
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    assert_eq!(later.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_second_error_answer_to_the_model_id_is_a_typed_reading_not_stale() {
    // Link 2 answers the model id with an error twice (the first answer and the retry).
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180),
    // c7d169b; the one retry is our rule (re-review of 2026-12-01, N2)
    let second = format!("10 in {}", frame(0x1386, &[]));
    let (mut h, _, later) = two_links(&model_id_error_then(&[second.as_str()])).await;
    let s = h
        .first("not recognised", |s| {
            s.firmware == Reading::Error(ReadError::ModelNotRecognised)
        })
        .await;
    assert!(h.now_ms() < 20_000);
    assert_eq!(s.model, None);
    let r = s.sennheiser.unwrap();
    assert!(!is_stale(&r.anc));
    assert_eq!(later.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_unanswered_second_model_id_ask_ends_in_no_reply_not_stale() {
    // derived-upstream: senhBudsSocket.js:86-111 (an error reply is the request | 0x0180),
    // c7d169b; the one retry and the 5 s wait are our rule (re-review of 2026-12-01, N2; A1)
    // The retry is not answered either: after its 5 s the values of link 1 say nobody answered;
    // the model of link 1 is kept as the device's identity, and no reading is live.
    let (mut h, _, later) = two_links(&model_id_error_then(&[])).await;
    let s = h
        .first("stale while the retry is out", |s| {
            matches!(s.link, LinkState::Connected { .. })
                && s.sennheiser.as_ref().is_some_and(|r| is_stale(&r.anc))
        })
        .await;
    assert_eq!(s.model, Some("Momentum Wireless 4"));
    let s = h
        .first("no reply", |s| {
            s.sennheiser
                .as_ref()
                .is_some_and(|r| r.anc == Reading::Error(ReadError::NoReply))
        })
        .await;
    assert!(h.now_ms() < 20_000);
    // every reading that is an error says nobody answered, and the value of link 1 is gone
    assert_eq!(s.firmware, Reading::Error(ReadError::NoReply));
    let r = s.sennheiser.unwrap();
    assert!(
        reading_errors(&r)
            .iter()
            .flatten()
            .all(|e| **e == ReadError::NoReply),
        "{r:?}"
    );
    assert!(!is_stale(&r.codec));
    assert_eq!(later.mismatches(), Vec::<String>::new());
}
