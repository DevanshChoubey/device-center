//! "Check my device": every way a device can fail ends in a report whose first line names the step.
//!
//! The devices are made up here and answer by rule, on tokio's paused clock. The layouts of the
//! OPPO-family answers are those of `session/oppo/tests` (derived-private: PN-OPPO-27 and
//! PN-OPPO-28); every name, address and value is fictional.

// clippy's test allowances cover `#[test]` functions only; the helpers here are test code too.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "integration-test helpers outside #[test] functions"
)]

mod privacy;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_api::check::Report;
use dc_api::{ApiError, DeviceManager, ManagerConfig, testing};
use dc_core::steps::{
    LinkEnd, LinkNotes, LinkStep, Permission, Radio, RadioHealth, RecordFrom, SystemCall,
    SystemCode,
};
use dc_core::{Clock, Timestamp};
use dc_protocol::model::{OPPO_UUID, Uuid128};
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, Listing, PairedDevice, Transport, TransportError,
    TransportEvent, Unread,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep, timeout};

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0x0A, 1]);
/// What a person called their earbuds.
const NAME: &str = "Mias Nord";

/// One answer of the device to an open.
#[derive(Clone)]
enum Open {
    /// It opens; the device answers by [`Buds`].
    Talks(Buds),
    /// It fails with these steps, after this long.
    Fails(Vec<LinkStep>, u64, TransportError),
}

/// How the made-up earbuds behave on a link.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Buds {
    Well,
    /// They take everything and say nothing.
    Silent,
    /// They answer all but the question for their model.
    Nameless,
    /// They name a model nobody has listed.
    Unlisted,
    /// They answer all but the questions for the battery and the noise control.
    Partly,
    /// They answer and drop the link two seconds later.
    Drops,
    /// They answer, and send every kind of message that carries something personal.
    Chatty,
    /// They report their noise control mode in a way this app does not know.
    OddNoise,
}

const FOUND: LinkStep = LinkStep::ServiceFound {
    channel: Some(15),
    from: RecordFrom::Cache,
};

struct Fake {
    device: Mutex<Option<PairedDevice>>,
    /// Other paired devices.
    others: Vec<PairedDevice>,
    unread: Vec<Unread>,
    listing: Option<TransportError>,
    health: RadioHealth,
    /// The answers to the opens, the last one again and again.
    opens: Mutex<VecDeque<Open>>,
    /// Every message sent to the device.
    sent: Arc<Mutex<Vec<Vec<u8>>>>,
    events: Mutex<Option<mpsc::Receiver<TransportEvent>>>,
    _keep: mpsc::Sender<TransportEvent>,
}

const HEALTHY: RadioHealth = RadioHealth {
    permission: Permission::Allowed,
    radio: Radio::On,
};

fn paired(connected: bool, uuids: Vec<Uuid128>) -> PairedDevice {
    PairedDevice {
        addr: ADDR,
        name: Some(NAME.to_owned()),
        modalias: None,
        uuids,
        connected,
        identity_known: true,
    }
}

impl Fake {
    fn new(opens: impl Into<VecDeque<Open>>) -> Self {
        let (keep, events) = mpsc::channel(4);
        Self {
            device: Mutex::new(Some(paired(true, vec![OPPO_UUID]))),
            others: Vec::new(),
            unread: Vec::new(),
            listing: None,
            health: HEALTHY,
            opens: Mutex::new(opens.into()),
            sent: Arc::default(),
            events: Mutex::new(Some(events)),
            _keep: keep,
        }
    }

    fn buds(buds: Buds) -> Self {
        Self::new([Open::Talks(buds)])
    }

    fn fails(steps: &[LinkStep], after_ms: u64, error: TransportError) -> Self {
        Self::new([Open::Fails(steps.to_vec(), after_ms, error)])
    }
}

impl Transport for Fake {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async { self.list().await?.complete() })
    }

    fn list(&self) -> BoxFuture<'_, Result<Listing, TransportError>> {
        Box::pin(async {
            if let Some(error) = &self.listing {
                return Err(error.clone());
            }
            let device = self.device.lock().unwrap().clone();
            Ok(Listing {
                devices: device.into_iter().chain(self.others.clone()).collect(),
                unread: self.unread.clone(),
            })
        })
    }

    fn health(&self) -> BoxFuture<'_, RadioHealth> {
        Box::pin(async { self.health })
    }

    fn open(
        &self,
        addr: BtAddr,
        profile: LinkProfile,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        self.open_noted(addr, profile, LinkNotes::none())
    }

    fn open_noted(
        &self,
        _: BtAddr,
        _: LinkProfile,
        notes: LinkNotes,
    ) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            let open = {
                let mut opens = self.opens.lock().unwrap();
                if opens.len() > 1 {
                    opens.pop_front().unwrap()
                } else {
                    opens[0].clone()
                }
            };
            notes.note(LinkStep::DeviceReady);
            match open {
                Open::Fails(steps, after, error) => {
                    for step in steps {
                        notes.note(step);
                    }
                    sleep(Duration::from_millis(after)).await;
                    Err(error)
                }
                Open::Talks(buds) => {
                    notes.note(FOUND);
                    notes.note(LinkStep::Opening);
                    sleep(Duration::from_millis(300)).await;
                    notes.note(LinkStep::Opened);
                    Ok(talk(buds, Arc::clone(&self.sent), notes))
                }
            }
        })
    }

    fn forget(&self, _: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async { Err(TransportError::NotOnThisPlatform) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        self.events.lock().unwrap().take().unwrap()
    }
}

/// `aa | length | 00 00 | command | number | payload length | payload`, low bytes first
/// (derived-upstream: opoBudsSocket.js `_encode` :150-176, c7d169b).
fn frame(command: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    let len = u8::try_from(payload.len()).unwrap();
    let [low, high] = command.to_le_bytes();
    let mut out = vec![0xAA, len + 7, 0, 0, low, high, seq, len, 0];
    out.extend_from_slice(payload);
    out
}

fn answer(buds: Buds, command: u16, asked: &[u8]) -> Option<Vec<u8>> {
    let nameless = matches!(buds, Buds::Nameless);
    let partly = matches!(buds, Buds::Partly);
    Some(match command {
        0x0103 if nameless => return None,
        0x0106 | 0x010C if partly => return None,
        0x0100 | 0x0205 => vec![0],
        0x0103 if buds == Buds::Unlisted => vec![0, 0x14, 0x99, 0x99],
        0x0103 => vec![0, 0x14, 0x70, 0x06],
        0x0105 if buds == Buds::Chatty => privacy::VERSION.to_vec(),
        0x0105 => b"\0\0BT,1.2.3.4\0".to_vec(),
        0x0112 if buds == Buds::Chatty => privacy::hosts(),
        0x0106 => vec![0, 3, 1, 0x50, 2, 0x4B, 3, 0x3C],
        // no mode of the model (docs/oppo-id-audit.md)
        0x010C if buds == Buds::OddNoise => vec![0, 1, 1, 1],
        0x010C => vec![0, 1, 1, 8],
        0x010D => {
            let mut out = vec![0, asked[0]];
            out.extend(asked[1..].iter().flat_map(|id| [*id, 1]));
            out
        }
        0x010F => vec![0, 1],
        0x0124 => vec![0, 0xFB, 5, 2],
        // left and right: tap, play or pause
        0x0108 => vec![0, 2, 1, 1, 1, 1, 2, 1, 1, 1],
        _ => return None,
    })
}

fn talk(buds: Buds, sent: Arc<Mutex<Vec<Vec<u8>>>>, notes: LinkNotes) -> Link {
    let (to_app, rx) = mpsc::channel(16);
    let (tx, mut from_app) = mpsc::channel::<Vec<u8>>(16);
    tokio::spawn(async move {
        let opened = Instant::now();
        let drop_at = Duration::from_secs(if buds == Buds::Drops { 2 } else { 1_000_000 });
        loop {
            let bytes = tokio::select! {
                bytes = from_app.recv() => bytes,
                () = tokio::time::sleep_until(opened + drop_at) => {
                    notes.failed(SystemCall::Read, 0xE000_02D7);
                    notes.note(LinkStep::Ended(LinkEnd::ReadFailed));
                    return;
                }
            };
            let Some(bytes) = bytes else { return };
            sent.lock().unwrap().push(bytes.clone());
            if buds == Buds::Silent {
                continue;
            }
            let command = u16::from_le_bytes([bytes[4], bytes[5]]);
            let Some(payload) = answer(buds, command, &bytes[9..]) else {
                continue;
            };
            sleep(Duration::from_millis(40)).await;
            let answer = frame(command | 0x8000, bytes[6], &payload);
            if to_app.send(answer).await.is_err() {
                return;
            }
            if buds == Buds::Chatty && command == 0x0106 {
                for chunk in privacy::chatter() {
                    if to_app.send(chunk).await.is_err() {
                        return;
                    }
                }
            }
        }
    });
    Link { rx, tx }
}

fn manager(transport: Fake) -> DeviceManager {
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let config = ManagerConfig::new([3; 32]);
    testing::start_on(
        &Handle::current(),
        Arc::new(transport),
        clock,
        Arc::new(|| {}),
        config,
    )
}

/// The report of a check made `after` the app started.
async fn check_after(transport: Fake, after: Duration) -> Report {
    let manager = manager(transport);
    sleep(after).await;
    let ours = |d: &dc_api::DeviceSnapshot| d.name.as_deref() == Some(NAME);
    let id = manager.devices().into_iter().find(ours).map_or_else(
        || dc_core::DeviceId::from_bytes([9; 16]),
        |device| device.id,
    );
    let began = Instant::now();
    let ticket = manager.check(&id);
    let report = timeout(Duration::from_secs(40), async {
        loop {
            if let Some(answer) = ticket.poll() {
                return answer.unwrap();
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        began.elapsed() <= Duration::from_secs(30),
        "{:?}",
        began.elapsed()
    );
    assert!(report.text.starts_with(&report.first_line));
    assert!(!report.text.contains(NAME), "{}", report.text);
    report
}

async fn check(transport: Fake) -> Report {
    check_after(transport, Duration::from_secs(20)).await
}

/// The step `number` of the newest connection.
fn step(report: &Report, number: u8) -> &str {
    let wanted = format!("{number}. ");
    let (_, steps) = report.text.split_once("STEPS\n").unwrap();
    steps.lines().find(|l| l.starts_with(&wanted)).unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_device_that_works_is_well() {
    let report = check(Fake::buds(Buds::Well)).await;
    println!("{}", report.text);
    assert!(report.well, "{}", report.text);
    assert!(report.first_line.starts_with("All is well:"));
    for number in 1..=9 {
        assert!(
            step(&report, number).contains(": ok"),
            "{}",
            step(&report, number)
        );
    }
    assert!(step(&report, 4).contains("channel 15"));
    assert!(step(&report, 4).contains("not asked fresh"));
    assert!(step(&report, 8).contains("Nord Buds 4"));
    assert!(report.text.contains("Firmware: 1.2.3.4"));
}

#[tokio::test(start_paused = true)]
async fn a_check_changes_nothing_and_opens_no_second_channel() {
    let fake = Fake::buds(Buds::Well);
    let sent = Arc::clone(&fake.sent);
    let report = check(fake).await;
    assert!(
        step(&report, 10).contains("tried: 1,"),
        "{}",
        step(&report, 10)
    );
    let sent = sent.lock().unwrap();
    // The commands from `0x0400` on change something (PN-OPPO-28 to PN-OPPO-30).
    let changes = |f: &&Vec<u8>| matches!(u16::from_le_bytes([f[4], f[5]]), 0x0400..=0x7FFF);
    assert_eq!(sent.iter().filter(changes).count(), 0);
    // The check asked again: the battery question went out at the start and once more.
    let battery = sent.iter().filter(|f| f[4..6] == [0x06, 0x01]).count();
    assert_eq!(battery, 2);
}

#[tokio::test(start_paused = true)]
async fn a_permission_that_is_denied_is_named() {
    let mut fake = Fake::buds(Buds::Well);
    fake.listing = Some(TransportError::PermissionDenied);
    fake.health = RadioHealth {
        permission: Permission::Denied,
        radio: Radio::NotKnown(None),
    };
    let report = check(fake).await;
    assert!(!report.well);
    assert!(report.first_line.contains("not allowed to use Bluetooth"));
    assert!(step(&report, 1).contains("FAILED"));
    assert!(step(&report, 2).contains("not reached"));
    assert!(step(&report, 3).contains("not reached"));
}

#[tokio::test(start_paused = true)]
async fn a_permission_nobody_answered_is_named() {
    let mut fake = Fake::buds(Buds::Well);
    fake.listing = Some(TransportError::Os("pending".to_owned()));
    fake.health.permission = Permission::NotAsked;
    let report = check(fake).await;
    assert!(
        report
            .first_line
            .contains("did not let this app see the paired devices")
    );
}

#[tokio::test(start_paused = true)]
async fn a_radio_that_is_off_or_missing_is_named() {
    for (radio, error, words) in [
        (Radio::Off, TransportError::AdapterOff, "switched off"),
        (
            Radio::Missing,
            TransportError::AdapterMissing,
            "no Bluetooth",
        ),
        (
            Radio::NoService,
            TransportError::ServiceGone,
            dc_api::SERVICE_GONE,
        ),
    ] {
        let mut fake = Fake::buds(Buds::Well);
        fake.listing = Some(error);
        fake.health.radio = radio;
        let report = check(fake).await;
        assert!(report.first_line.contains(words), "{}", report.first_line);
        assert!(step(&report, 1).contains(": ok"));
        assert!(step(&report, 2).contains("FAILED"));
    }
}

#[tokio::test(start_paused = true)]
async fn a_device_that_is_not_paired_or_not_connected_is_named() {
    let fake = Fake::buds(Buds::Well);
    *fake.device.lock().unwrap() = None;
    let report = check(fake).await;
    assert!(report.first_line.contains("not paired"));
    assert!(step(&report, 3).contains("FAILED"));

    let fake = Fake::buds(Buds::Well);
    *fake.device.lock().unwrap() = Some(paired(false, vec![OPPO_UUID]));
    let report = check(fake).await;
    assert!(report.first_line.contains("paired but not connected"));
    assert!(step(&report, 3).contains("FAILED"));
    assert!(report.text.contains("OnePlus, OPPO and realme"));
}

#[tokio::test(start_paused = true)]
async fn a_device_nobody_can_talk_to_is_named() {
    let fake = Fake::buds(Buds::Well);
    *fake.device.lock().unwrap() = Some(paired(true, vec![Uuid128([7; 16])]));
    let report = check(fake).await;
    assert!(
        report
            .first_line
            .contains("does not know how to talk to it")
    );

    let fake = Fake::buds(Buds::Well);
    let mut unread = paired(true, Vec::new());
    unread.identity_known = false;
    *fake.device.lock().unwrap() = Some(unread);
    let report = check(fake).await;
    assert!(
        report
            .first_line
            .contains("has not told this app what kind")
    );
}

#[tokio::test(start_paused = true)]
async fn a_missing_service_is_named() {
    // As macOS and Windows answer it: the steps say it, the error is only "the system's".
    let steps = [LinkStep::AskingDevice, LinkStep::ServiceMissing];
    let error = TransportError::Os("the device does not offer the service".to_owned());
    for fake in [
        Fake::fails(&steps, 5000, error),
        Fake::fails(&[], 900, TransportError::ServiceNotFound),
    ] {
        let report = check(fake).await;
        assert!(
            report.first_line.contains("does not offer the service"),
            "{}",
            report.first_line
        );
        assert!(step(&report, 3).contains(": ok"));
        assert!(step(&report, 4).contains("FAILED"));
        assert!(step(&report, 5).contains("not reached"));
    }
}

#[tokio::test(start_paused = true)]
async fn a_service_that_could_not_be_looked_up_is_named_with_the_code() {
    let code = LinkStep::Status {
        call: SystemCall::AskDevice,
        code: SystemCode::Hex(0xE000_02BC),
    };
    let error = TransportError::Os("macOS Bluetooth error 0xE00002BC".to_owned());
    let report = check(Fake::fails(&[LinkStep::AskingDevice, code], 100, error)).await;
    assert!(
        report
            .first_line
            .contains("could not find out which channel")
    );
    assert!(
        step(&report, 4).contains("0xE00002BC"),
        "{}",
        step(&report, 4)
    );
}

#[tokio::test(start_paused = true)]
async fn a_channel_that_never_opens_is_named_with_the_code() {
    let code = LinkStep::Status {
        call: SystemCall::Open,
        code: SystemCode::Hex(0xE000_02BC),
    };
    for (error, words) in [
        (TransportError::Timeout, "did not answer in time"),
        (TransportError::ConnectionRefused, "the device refused"),
        (TransportError::ProfileBusy, "another app"),
        (TransportError::HeldBySystem, "own Bluetooth service"),
        (
            TransportError::Os("x".to_owned()),
            "the system reported an error",
        ),
        (TransportError::PermissionDenied, "did not allow it"),
    ] {
        let steps = [FOUND, LinkStep::Opening, code];
        let report = check(Fake::fails(&steps, 10_000, error)).await;
        assert!(report.first_line.contains(words), "{}", report.first_line);
        assert!(step(&report, 4).contains(": ok"));
        assert!(step(&report, 5).contains("FAILED"));
        assert!(step(&report, 5).contains("0xE00002BC"));
        assert!(step(&report, 6).contains("not reached"));
    }
}

#[tokio::test(start_paused = true)]
async fn an_open_that_never_ends_is_named() {
    let steps = [FOUND, LinkStep::Opening];
    let fake = Fake::fails(&steps, 1_000_000, TransportError::Timeout);
    let report = check(fake).await;
    assert!(
        report.first_line.contains("channel did not open"),
        "{}",
        report.first_line
    );
    assert!(step(&report, 5).contains("still no answer"));
    assert!(!report.well);
}

#[tokio::test(start_paused = true)]
async fn a_silent_device_is_named() {
    let report = check(Fake::buds(Buds::Silent)).await;
    println!("{}", report.text);
    assert!(report.first_line.contains("never sent anything"));
    assert!(step(&report, 5).contains(": ok"));
    assert!(step(&report, 6).contains("FAILED"));
    assert!(report.text.contains("NO ANSWER"));
}

#[tokio::test(start_paused = true)]
async fn a_device_that_never_names_its_model_is_named() {
    let report = check(Fake::buds(Buds::Nameless)).await;
    println!("{}", report.text);
    assert!(
        report.first_line.contains("never said which model it is"),
        "{}",
        report.first_line
    );
    assert!(step(&report, 6).contains(": ok"));
    assert!(step(&report, 8).contains("FAILED"));
    assert!(report.text.contains("which model it is [0103]: NO ANSWER"));

    let report = check(Fake::buds(Buds::Unlisted)).await;
    assert!(report.first_line.contains("a model this app does not know"));
    // the number is what an app needs to add the model
    assert!(step(&report, 8).contains("999914"), "{}", step(&report, 8));
}

// What is needed to add a noise mode is in the text a person sends: every byte, and how many.
#[tokio::test(start_paused = true)]
async fn a_noise_report_that_cannot_be_read_is_in_the_report() {
    let report = check(Fake::buds(Buds::OddNoise)).await;
    let line = "The last noise control report, as the device sent it: 00 01 01 01";
    assert!(report.text.contains(line), "{}", report.text);
    let well = check(Fake::buds(Buds::Well)).await;
    assert!(!well.text.contains("The last noise control report"));
}

#[tokio::test(start_paused = true)]
async fn questions_without_an_answer_are_named_with_what_is_missing() {
    let report = check(Fake::buds(Buds::Partly)).await;
    assert!(
        report.first_line.contains("settings are missing"),
        "{}",
        report.first_line
    );
    assert!(report.text.contains("battery [0106]: NO ANSWER"));
    assert!(report.text.contains("noise control [010C]: NO ANSWER"));
    let (_, page) = report.text.split_once("WHAT THE PAGE SHOWS").unwrap();
    let missing = page.lines().find(|l| l.contains("did not reply")).unwrap();
    assert!(
        missing.contains("battery left") && missing.contains("noise control"),
        "{missing}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_that_keeps_ending_is_named_and_every_one_is_kept() {
    let report = check_after(Fake::buds(Buds::Drops), Duration::from_secs(9)).await;
    assert!(
        report.first_line.contains("worked and then ended"),
        "{}",
        report.first_line
    );
    assert!(step(&report, 9).contains("FAILED"));
    assert!(
        step(&report, 9).contains("0xE00002D7"),
        "{}",
        step(&report, 9)
    );
    for number in 1..=3 {
        assert!(
            report.text.contains(&format!("\nCONNECTION {number}, ")),
            "{number}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn what_failed_before_is_told_once_it_works() {
    let steps = vec![FOUND, LinkStep::Opening];
    let fake = Fake::new([
        Open::Fails(steps.clone(), 10_000, TransportError::Timeout),
        Open::Fails(steps, 10_000, TransportError::Timeout),
        Open::Talks(Buds::Well),
    ]);
    let report = check_after(fake, Duration::from_secs(60)).await;
    assert!(report.well);
    assert!(
        report.first_line.contains("2 connections did not work"),
        "{}",
        report.first_line
    );
    assert!(
        report.text.contains("CONNECTION 1, began 1 min"),
        "{}",
        report.text
    );
}

#[tokio::test(start_paused = true)]
async fn a_check_has_a_waiting_device_tried_at_once() {
    // The schedule's last wait is 30 s, longer than a check: without the push it would end with
    // nothing new to say.
    let steps = [FOUND, LinkStep::Opening];
    let fake = Fake::fails(&steps, 1000, TransportError::Timeout);
    let report = check_after(fake, Duration::from_secs(200)).await;
    assert!(report.text.contains("into the check"), "{}", report.text);
}

#[tokio::test(start_paused = true)]
async fn many_links_stay_bounded_and_the_first_ones_are_kept() {
    let steps = [FOUND, LinkStep::Opening];
    let fake = Fake::fails(&steps, 1000, TransportError::Timeout);
    let report = check_after(fake, Duration::from_secs(3600)).await;
    assert!(report.text.contains("\nCONNECTION 1, "));
    assert!(report.text.contains("in between are not kept"));
    assert!(report.text.len() < 48_000, "{}", report.text.len());
}

#[tokio::test(start_paused = true)]
async fn dropping_the_ticket_ends_the_check_and_closing_the_app_answers_it() {
    let manager = manager(Fake::buds(Buds::Silent));
    sleep(Duration::from_secs(5)).await;
    let id = manager.devices()[0].id;
    drop(manager.check(&id));
    let ticket = manager.check(&id);
    sleep(Duration::from_millis(500)).await;
    let _ = manager.shutdown();
    sleep(Duration::from_secs(1)).await;
    assert_eq!(ticket.poll(), Some(Err(ApiError::Shutdown)));
}

/// The report about the computer alone.
async fn check_computer(transport: Fake) -> Report {
    let manager = manager(transport);
    sleep(Duration::from_secs(20)).await;
    let ticket = manager.check_bluetooth();
    timeout(Duration::from_secs(10), async {
        loop {
            if let Some(answer) = ticket.poll() {
                return answer.unwrap();
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_computer_alone_is_checked_when_no_device_is_listed() {
    let report = check_computer(Fake::buds(Buds::Well)).await;
    assert!(report.well, "{}", report.text);
    assert_eq!(report.first_line, "Bluetooth works on this computer.");
    assert!(step(&report, 3).ends_with("Paired devices: 1, connected: 1"));
    assert!(!report.text.contains(NAME));

    let mut off = Fake::buds(Buds::Well);
    off.health.radio = Radio::Off;
    let report = check_computer(off).await;
    assert!(report.first_line.contains("switched off"));
    assert!(step(&report, 3).contains("not reached"));

    let mut denied = Fake::buds(Buds::Well);
    denied.health.permission = Permission::Denied;
    let report = check_computer(denied).await;
    assert!(report.first_line.contains("not allowed to use Bluetooth"));

    let mut hidden = Fake::buds(Buds::Well);
    hidden.listing = Some(TransportError::PermissionDenied);
    let report = check_computer(hidden).await;
    assert!(report.first_line.contains("did not let this app see"));
    assert!(!report.well);
    assert!(step(&report, 3).contains("FAILED"), "{}", report.text);
}

#[test]
fn an_app_without_bluetooth_has_a_report_too() {
    let denied = ApiError::Transport(dc_transport::PERMISSION_DENIED.to_owned());
    let report = dc_api::check::without_bluetooth(&denied.to_string());
    assert!(report.first_line.contains("not allowed to use Bluetooth"));
    let broken =
        ApiError::Transport("no bus at /run/user/1000/bus for 02:00:00:00:0A:01".to_owned());
    let report =
        dc_api::check::without_bluetooth(&format!("device-center could not start: {broken}"));
    assert!(
        report
            .first_line
            .contains("could not reach the computer's Bluetooth")
    );
    assert!(
        !report.text.contains("/run/user") && !report.text.contains("0A:01"),
        "{}",
        report.text
    );
}
