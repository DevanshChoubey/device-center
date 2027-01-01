//! `FakeRadio`: the scripted radio behind the `fake` feature. All tests run on the paused tokio
//! clock.
//!
//! Provenance: the script values are made up for each test (no device is involved). The expected
//! behaviour is the Galaxy Task 9 brief's `FakeRadio` rules, which restate the pairing track's
//! shared interface block (derived from the approved Galaxy GUI and pairing design, spec §5).
#![cfg(feature = "fake")]
#![expect(clippy::unwrap_used, reason = "tests assert by unwrapping")]

use std::time::Duration;

use dc_protocol::model::Uuid128;
use dc_transport::{
    ADAPTER_POLL, AdapterState, Answer, BOND_WATCH, BtAddr, CancelReason, CodeKind, Expect,
    FakeRadio, Nearby, PAIR_ANSWERS, PairError, PairEvent, PairScript, PairSession, PairStep,
    Paired, Prompt, RadioScript, ScanEvent, Transport, TransportError, TransportEvent,
};
use tokio::sync::mpsc;
use tokio::time::{Instant, advance, sleep, timeout};

const BUDS: BtAddr = BtAddr([0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);

fn nearby(paired: bool) -> Nearby {
    Nearby {
        addr: BUDS,
        name: Some("Test Buds".into()),
        class: Some(0x0024_0404),
        uuids: Vec::new(),
        modalias: None,
        appearance: None,
        paired,
    }
}

fn pair_script(steps: Vec<(u64, PairStep)>) -> RadioScript {
    RadioScript {
        pairs: vec![(BUDS, PairScript { steps })],
        ..RadioScript::default()
    }
}

fn confirm_prompt() -> PairStep {
    PairStep::Prompt {
        prompt: Prompt::ConfirmNumber { passkey: 482_915 },
        expect: Expect::Yes,
    }
}

async fn next<T>(rx: &mut mpsc::Receiver<T>) -> Option<T> {
    timeout(Duration::from_secs(60), rx.recv()).await.unwrap()
}

async fn drain(session: &mut PairSession) -> Vec<PairEvent> {
    let mut out = Vec::new();
    while let Some(e) = next(&mut session.events).await {
        out.push(e);
    }
    out
}

#[tokio::test(start_paused = true)]
async fn fake_radio_runs_its_script_on_the_paused_clock() {
    let radio = FakeRadio::new(RadioScript {
        adapter: vec![(0, AdapterState::Ready)],
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (200, ScanEvent::Gone(BUDS)),
            (50, ScanEvent::Stopped),
        ],
        ..pair_script(vec![
            (100, confirm_prompt()),
            (200, PairStep::Bond),
            (0, PairStep::Trust(true)),
            (300, PairStep::Connect(Some(400))),
            (50, PairStep::ServicesResolved),
        ])
    });
    let t0 = Instant::now();
    let mut scan = radio.scan().await;
    assert!(radio.scanning());
    let mut seen = Vec::new();
    while let Some(e) = next(&mut scan.events).await {
        seen.push((t0.elapsed(), e));
    }
    assert_eq!(
        seen,
        vec![
            (Duration::ZERO, ScanEvent::Adapter(AdapterState::Ready)),
            (Duration::from_millis(100), ScanEvent::Found(nearby(false))),
            (Duration::from_millis(300), ScanEvent::Gone(BUDS)),
            (Duration::from_millis(350), ScanEvent::Stopped),
        ]
    );

    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(radio.pair_calls(), 1);
    let t1 = Instant::now();
    assert_eq!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(Prompt::ConfirmNumber {
            passkey: 482_915
        }))
    );
    assert_eq!(t1.elapsed(), Duration::from_millis(100));
    pair.answer(Answer::Yes);
    let t2 = Instant::now();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    assert_eq!(t2.elapsed(), Duration::from_millis(200));
    assert_eq!(
        next(&mut pair.events).await,
        Some(PairEvent::Done(Ok(Paired {
            trusted: true,
            connected: true
        })))
    );
    assert_eq!(t2.elapsed(), Duration::from_millis(900));
    assert_eq!(
        next(&mut pair.events).await,
        Some(PairEvent::ServicesResolved)
    );
    assert_eq!(t2.elapsed(), Duration::from_millis(950));
    assert_eq!(next(&mut pair.events).await, None);
}

#[tokio::test(start_paused = true)]
async fn fake_radio_no_to_compare_is_codes_did_not_match() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.answer(Answer::No);
    let rest = drain(&mut pair).await;
    assert_eq!(
        rest.last(),
        Some(&PairEvent::Done(Err(PairError::Cancelled {
            reason: CancelReason::CodesDidNotMatch
        })))
    );
    assert!(!rest.contains(&PairEvent::Bonded));
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn fake_radio_wrong_answer_is_rejected() {
    let radio = FakeRadio::new(pair_script(vec![
        (
            0,
            PairStep::Prompt {
                prompt: Prompt::EnterCode {
                    kind: CodeKind::Passkey,
                },
                expect: Expect::Code("123456".into()),
            },
        ),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.answer(Answer::Code("654321".into()));
    let rest = drain(&mut pair).await;
    assert_eq!(rest, vec![PairEvent::Done(Err(PairError::Rejected))]);

    // A `No` to anything but a number comparison is a plain rejection too.
    let mut again = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut again.events).await,
        Some(PairEvent::Prompt(_))
    ));
    again.answer(Answer::No);
    assert_eq!(
        drain(&mut again).await,
        vec![PairEvent::Done(Err(PairError::Rejected))]
    );
}

#[tokio::test(start_paused = true)]
async fn fake_radio_right_code_continues() {
    let radio = FakeRadio::new(pair_script(vec![
        (
            0,
            PairStep::Prompt {
                prompt: Prompt::EnterCode {
                    kind: CodeKind::Pin,
                },
                expect: Expect::Code("0000".into()),
            },
        ),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.answer(Answer::Code("0000".into()));
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
}

#[tokio::test(start_paused = true)]
async fn fake_radio_show_code_continues_without_an_answer() {
    let radio = FakeRadio::new(pair_script(vec![
        (
            10,
            PairStep::Prompt {
                prompt: Prompt::ShowCode {
                    code: "519047".into(),
                    entered: None,
                },
                expect: Expect::Nothing,
            },
        ),
        (100, PairStep::PromptEnded),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    let t = Instant::now();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(Prompt::ShowCode { .. }))
    ));
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::PromptEnded));
    assert_eq!(t.elapsed(), Duration::from_millis(110));
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
}

#[tokio::test(start_paused = true)]
async fn fake_radio_lists_after_bond() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::Uuids(vec![Uuid128([7; 16])])),
        (0, PairStep::Modalias("usb:v04E8p1234d0001".into())),
        (10, PairStep::Bond),
    ]));
    let mut events = radio.events();
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    assert_eq!(next(&mut events).await, Some(TransportEvent::Changed(BUDS)));
    let listed = radio.paired_devices().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].addr, BUDS);
    assert_eq!(listed[0].uuids, vec![Uuid128([7; 16])]);
    assert_eq!(listed[0].modalias.as_deref(), Some("usb:v04E8p1234d0001"));
}

#[tokio::test(start_paused = true)]
async fn fake_radio_uuids_and_modalias_after_bond_update_the_device() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::Bond),
        (10, PairStep::Uuids(vec![Uuid128([9; 16])])),
        (10, PairStep::Modalias("usb:v04E8p0001d0002".into())),
    ]));
    let mut events = radio.events();
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    for _ in 0..3 {
        assert_eq!(next(&mut events).await, Some(TransportEvent::Changed(BUDS)));
    }
    let listed = radio.paired_devices().await.unwrap();
    assert_eq!(listed[0].uuids, vec![Uuid128([9; 16])]);
    assert_eq!(listed[0].modalias.as_deref(), Some("usb:v04E8p0001d0002"));
}

#[tokio::test(start_paused = true)]
async fn fake_radio_connect_none_never_finishes() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(None)),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    advance(Duration::from_secs(3600)).await;
    assert!(
        pair.events
            .try_recv()
            .is_err_and(|e| e == mpsc::error::TryRecvError::Empty)
    );
}

#[tokio::test(start_paused = true)]
async fn fake_radio_fail_ends_with_done_err() {
    let radio = FakeRadio::new(pair_script(vec![(
        5,
        PairStep::Fail(PairError::NotReached),
    )]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(
        drain(&mut pair).await,
        vec![PairEvent::Done(Err(PairError::NotReached))]
    );
}

#[tokio::test(start_paused = true)]
async fn fake_radio_paired_elsewhere_lists_before_pair() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::PairedElsewhere),
        (0, PairStep::Bond),
    ]));
    let listed = radio.paired_devices().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].addr, BUDS);
    assert_eq!(radio.pair_calls(), 0);
    // BlueZ answers a pair of a bonded device with AlreadyExists.
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(
        drain(&mut pair).await,
        vec![PairEvent::Done(Err(PairError::AlreadyPaired))]
    );
    assert_eq!(radio.pair_calls(), 1);
}

#[tokio::test(start_paused = true)]
async fn dropping_the_scan_stops_it() {
    let radio = FakeRadio::new(RadioScript {
        adapter: vec![(0, AdapterState::Ready)],
        scan: vec![(60_000, ScanEvent::Stopped)],
        ..RadioScript::default()
    });
    let scan = radio.scan().await;
    assert!(radio.scanning());
    drop(scan);
    sleep(ADAPTER_POLL).await;
    assert!(!radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn set_discovering_false_pauses_and_true_resumes() {
    let radio = FakeRadio::new(RadioScript {
        scan: vec![(60_000, ScanEvent::Changed(nearby(false)))],
        ..RadioScript::default()
    });
    let scan = radio.scan().await;
    assert!(radio.scanning());
    scan.set_discovering(false);
    sleep(Duration::from_millis(1)).await;
    assert!(!radio.scanning());
    scan.set_discovering(true);
    sleep(Duration::from_millis(1)).await;
    assert!(radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn cancel_before_bond_cancels_and_ends() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.cancel();
    let rest = drain(&mut pair).await;
    assert_eq!(rest, vec![PairEvent::PromptEnded]);
    assert_eq!(radio.cancels(), 1);
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn dropping_the_pair_session_before_bond_cancels() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
    ]));
    let pair = radio.pair(BUDS).await.unwrap();
    drop(pair);
    sleep(Duration::from_secs(1)).await;
    assert_eq!(radio.cancels(), 1);
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn cancel_after_bond_is_ignored_and_the_done_still_arrives() {
    // Controller ruling (review I2): the bond exists, so an explicit cancel after Bonded does not
    // abandon trust and connect; the attempt reports its outcome.
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::Bond),
        (100, PairStep::Trust(true)),
        (100, PairStep::Connect(Some(0))),
        (10, PairStep::ServicesResolved),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    pair.cancel();
    assert_eq!(
        drain(&mut pair).await,
        vec![
            PairEvent::Done(Ok(Paired {
                trusted: true,
                connected: true
            })),
            PairEvent::ServicesResolved
        ]
    );
    assert_eq!(radio.cancels(), 0);
    assert_eq!(radio.paired_devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn dropping_the_handle_after_bond_stops_silently() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, PairStep::Bond),
        (100, PairStep::Trust(true)),
        (100, PairStep::Connect(None)),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert_eq!(next(&mut pair.events).await, Some(PairEvent::Bonded));
    drop(pair);
    sleep(Duration::from_secs(1)).await;
    assert_eq!(radio.cancels(), 0);
    assert_eq!(radio.paired_devices().await.unwrap().len(), 1);
    // The run ended, so the radio is free for the next pairing.
    assert!(radio.pair(BUDS).await.is_ok());
}

async fn collect(scan: &mut dc_transport::ScanSession, until: Duration) -> Vec<ScanEvent> {
    let mut out = Vec::new();
    let end = Instant::now().checked_add(until).unwrap();
    while let Ok(Some(e)) = tokio::time::timeout_at(end, scan.events.recv()).await {
        out.push(e);
    }
    out
}

#[tokio::test(start_paused = true)]
async fn no_device_events_while_discovery_is_paused() {
    // Review I1: BlueZ sends no device events while discovery is off.
    let radio = FakeRadio::new(RadioScript {
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (100, ScanEvent::Changed(nearby(false))),
            (100, ScanEvent::Gone(BUDS)),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    scan.set_discovering(false);
    let early = collect(&mut scan, Duration::from_millis(150)).await;
    assert_eq!(early, Vec::new());
    assert!(!radio.scanning());
    scan.set_discovering(true);
    sleep(Duration::from_millis(1)).await;
    assert!(radio.scanning());
    let late = collect(&mut scan, Duration::from_secs(1)).await;
    // Found(100) happened during the pause, so the consumer is told of it on resume; a bare
    // Changed would be for a device it never saw.
    assert_eq!(
        late,
        vec![
            ScanEvent::Found(nearby(false)),
            ScanEvent::Changed(nearby(false)),
            ScanEvent::Gone(BUDS)
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn no_device_events_while_the_adapter_is_not_ready() {
    let radio = FakeRadio::new(RadioScript {
        adapter: vec![(0, AdapterState::PoweredOff), (250, AdapterState::Ready)],
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (200, ScanEvent::Changed(nearby(false))),
            (60_000, ScanEvent::Gone(BtAddr([1; 6]))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    assert!(!radio.scanning(), "off from the first instant");
    let first = collect(&mut scan, Duration::from_millis(200)).await;
    assert_eq!(first, vec![ScanEvent::Adapter(AdapterState::PoweredOff)]);
    assert!(!radio.scanning());
    let rest = collect(&mut scan, Duration::from_secs(1)).await;
    assert_eq!(
        rest,
        vec![
            ScanEvent::Adapter(AdapterState::Ready),
            // Found(100) came while the adapter was off; it is told of when discovery restarts.
            ScanEvent::Found(nearby(false)),
            ScanEvent::Changed(nearby(false))
        ]
    );
    assert!(radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn stopped_ends_discovery_until_the_adapter_is_ready_again() {
    let radio = FakeRadio::new(RadioScript {
        adapter: vec![(300, AdapterState::Ready)],
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (50, ScanEvent::Stopped),
            (25, ScanEvent::Changed(nearby(false))),
            (225, ScanEvent::Gone(BUDS)),
            (60_000, ScanEvent::Gone(BtAddr([1; 6]))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    let first = collect(&mut scan, Duration::from_millis(200)).await;
    assert_eq!(
        first,
        vec![ScanEvent::Found(nearby(false)), ScanEvent::Stopped]
    );
    assert!(!radio.scanning());
    let rest = collect(&mut scan, Duration::from_secs(1)).await;
    assert_eq!(
        rest,
        vec![
            ScanEvent::Adapter(AdapterState::Ready),
            ScanEvent::Gone(BUDS)
        ]
    );
    assert!(radio.scanning());
}

#[tokio::test(start_paused = true)]
async fn bond_on_cancel_still_bonds_and_reports_it() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::BondOnCancel),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.cancel();
    assert_eq!(
        drain(&mut pair).await,
        vec![PairEvent::PromptEnded, PairEvent::BondedAfterCancel]
    );
    assert_eq!(radio.cancels(), 1);
    assert_eq!(radio.paired_devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn bond_on_cancel_later_than_the_watch_is_not_reported() {
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (
            u64::try_from(BOND_WATCH.as_millis()).unwrap() + 1000,
            PairStep::BondOnCancel,
        ),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.cancel();
    assert_eq!(drain(&mut pair).await, vec![PairEvent::PromptEnded]);
}

#[tokio::test(start_paused = true)]
async fn a_cancel_after_a_flood_of_answers_is_never_lost() {
    // More answers than the answer queue holds, then the cancel, without yielding: the cancel is a
    // latch, so it cannot be dropped the way a full queue drops an answer.
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    for _ in 0..(PAIR_ANSWERS * 3) {
        pair.answer(Answer::Yes);
    }
    pair.cancel();
    let rest = drain(&mut pair).await;
    assert!(!rest.contains(&PairEvent::Bonded), "{rest:?}");
    assert_eq!(radio.cancels(), 1);
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn a_cancel_after_a_queued_answer_wins() {
    // The prompt is open and the right answer is waiting in the queue when the cancel comes
    // after it: the attempt ends cancelled, not bonded.
    let radio = FakeRadio::new(pair_script(vec![
        (0, confirm_prompt()),
        (0, PairStep::Bond),
        (0, PairStep::Trust(true)),
        (0, PairStep::Connect(Some(0))),
    ]));
    let mut pair = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        next(&mut pair.events).await,
        Some(PairEvent::Prompt(_))
    ));
    pair.answer(Answer::Yes);
    pair.cancel();
    let rest = drain(&mut pair).await;
    assert_eq!(rest, vec![PairEvent::PromptEnded]);
    assert_eq!(radio.cancels(), 1);
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn a_second_pair_while_one_runs_is_busy() {
    let radio = FakeRadio::new(pair_script(vec![(0, confirm_prompt())]));
    let first = radio.pair(BUDS).await.unwrap();
    assert!(matches!(
        radio.pair(BUDS).await.err(),
        Some(PairError::Busy)
    ));
    drop(first);
    sleep(Duration::from_millis(1)).await;
    assert!(radio.pair(BUDS).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn an_unscripted_device_is_not_reached() {
    let radio = FakeRadio::new(RadioScript::default());
    assert_eq!(radio.pair(BUDS).await.err(), Some(PairError::NotReached));
    assert_eq!(radio.pair_calls(), 1);
}

#[tokio::test(start_paused = true)]
async fn forget_unpairs_and_counts() {
    let radio = FakeRadio::new(pair_script(vec![(0, PairStep::PairedElsewhere)]));
    let mut events = radio.events();
    assert_eq!(radio.forget(BUDS).await, Ok(()));
    assert_eq!(next(&mut events).await, Some(TransportEvent::Changed(BUDS)));
    assert_eq!(radio.paired_devices().await.unwrap(), Vec::new());
    assert_eq!(radio.forget(BUDS).await, Err(TransportError::NotPaired));
    assert_eq!(radio.forget_calls(), 2);
}

#[tokio::test(start_paused = true)]
async fn open_is_not_connected() {
    let radio = FakeRadio::new(RadioScript::default());
    let r = radio
        .open(
            BUDS,
            dc_transport::LinkProfile::Rfcomm {
                service: Uuid128([1; 16]),
            },
        )
        .await;
    assert_eq!(r.err(), Some(TransportError::NotConnected));
}

#[test]
fn debug_never_prints_a_code() {
    let step = PairStep::Prompt {
        prompt: Prompt::EnterCode {
            kind: CodeKind::Pin,
        },
        expect: Expect::Code("424242".into()),
    };
    assert!(!format!("{step:?}").contains("424242"));
}

#[tokio::test(start_paused = true)]
async fn a_gone_during_the_pause_is_told_on_resume() {
    let radio = FakeRadio::new(RadioScript {
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (100, ScanEvent::Gone(BUDS)),
            (60_000, ScanEvent::Gone(BtAddr([1; 6]))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    assert_eq!(
        collect(&mut scan, Duration::from_millis(150)).await,
        vec![ScanEvent::Found(nearby(false))]
    );
    scan.set_discovering(false);
    assert_eq!(
        collect(&mut scan, Duration::from_millis(100)).await,
        Vec::new()
    );
    scan.set_discovering(true);
    assert_eq!(
        collect(&mut scan, Duration::from_secs(1)).await,
        vec![ScanEvent::Gone(BUDS)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_found_then_changed_during_the_pause_is_found_with_the_latest_values() {
    let mut renamed = nearby(false);
    renamed.name = Some("Renamed Buds".into());
    let radio = FakeRadio::new(RadioScript {
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (50, ScanEvent::Changed(renamed.clone())),
            (60_000, ScanEvent::Gone(BtAddr([1; 6]))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    scan.set_discovering(false);
    assert_eq!(
        collect(&mut scan, Duration::from_millis(200)).await,
        Vec::new()
    );
    scan.set_discovering(true);
    assert_eq!(
        collect(&mut scan, Duration::from_secs(1)).await,
        vec![ScanEvent::Found(renamed)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_changed_for_a_told_device_during_the_pause_is_changed_on_resume() {
    let mut renamed = nearby(false);
    renamed.name = Some("Renamed Buds".into());
    let radio = FakeRadio::new(RadioScript {
        scan: vec![
            (100, ScanEvent::Found(nearby(false))),
            (100, ScanEvent::Changed(renamed.clone())),
            (60_000, ScanEvent::Gone(BtAddr([1; 6]))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    assert_eq!(
        collect(&mut scan, Duration::from_millis(150)).await,
        vec![ScanEvent::Found(nearby(false))]
    );
    scan.set_discovering(false);
    assert_eq!(
        collect(&mut scan, Duration::from_millis(100)).await,
        Vec::new()
    );
    scan.set_discovering(true);
    assert_eq!(
        collect(&mut scan, Duration::from_secs(1)).await,
        vec![ScanEvent::Changed(renamed)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_gone_for_a_device_never_told_of_is_dropped() {
    let radio = FakeRadio::new(RadioScript {
        scan: vec![
            (100, ScanEvent::Gone(BUDS)),
            (100, ScanEvent::Changed(nearby(false))),
        ],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    // The untold Gone is dropped; the untold Changed goes out as Found.
    assert_eq!(
        collect(&mut scan, Duration::from_secs(1)).await,
        vec![ScanEvent::Found(nearby(false))]
    );
}

#[tokio::test(start_paused = true)]
async fn scanning_is_false_once_the_script_has_ended() {
    let radio = FakeRadio::new(RadioScript {
        scan: vec![(100, ScanEvent::Found(nearby(false)))],
        ..RadioScript::default()
    });
    let mut scan = radio.scan().await;
    assert!(radio.scanning());
    assert_eq!(
        next(&mut scan.events).await,
        Some(ScanEvent::Found(nearby(false)))
    );
    assert_eq!(next(&mut scan.events).await, None);
    assert!(!radio.scanning());
}
