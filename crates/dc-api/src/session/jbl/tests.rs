//! JBL session tests, replayed in lockstep: a frame that is missing, repeated or not expected
//! closes the link and fails the test.
//!
//! derived-doc: `tests/fixtures/jbl_live_770nc_init_derived.txt` and
//! `jbl_tune_flex_2_init_derived.txt` name the sources of the frames at connect. The changes are
//! the frames of `docs/jbl-id-audit.md`, checked byte for byte in `dc_protocol::jbl::guard`; the
//! other answers are built from the layouts there with values of ours. The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;

use dc_core::{DeviceId, Timestamp, WriteState};
use dc_protocol::jbl::messages::{Equalizer, NoiseMode, PowerOff, SpatialSound};
use dc_protocol::jbl::models::{JBL_MODELS, NOTIFY, WRITE};
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::task::JoinHandle;
use tokio::time::sleep;

use super::*;
use crate::jbl::NOT_PROVEN;
use crate::session::COMMAND_CAPACITY;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);
const LIVE: &str = include_str!("../../../tests/fixtures/jbl_live_770nc_init_derived.txt");
const FLEX: &str = include_str!("../../../tests/fixtures/jbl_tune_flex_2_init_derived.txt");

const INFO_LIVE: &str = "in aa 12 25 4a 42 4c 20 4c 69 76 65 20 37 37 30 4e 43 2d 00 ce 20 00 ff \
                         01 00 00 00 00 02 04 09 00 ff ff 08 00 00 00 01 01";
const ASK_TOUCH: &str = "out aa 77 02 01 ff";
/// What a real Wave Buds 2 and a real TUNE BUDS answered (PairFree 67877f47 `data/jbl/reports/2100_2.9.0_0.24.2.txt`, `20B9_6.1.0.txt`):
/// noise control on the left, playback on the right.
const TOUCH: &str = "in aa 77 11 02 06 0d 07 04 08 00 0c a1 09 0a 0a 05 0b 06 0e a1";
const TO_AMBIENT: &str = "out aa 91 07 10 01 00 02 01 03 00";
const ASK_NOISE: &str = "out aa 91 01 11";
const NC: &str = "in aa 91 07 12 01 01 02 00 03 00";
const AMBIENT: &str = "in aa 91 07 12 01 00 02 01 03 00";
const TALK: &str = "in aa 91 07 12 01 00 02 00 03 01";
/// The device acknowledges a noise control frame.
const ACK_NOISE: &str = "in aa 00 02 91 00";
/// The device refuses a noise control frame.
const NO_NOISE: &str = "in aa ee 02 91 01";

const SET_AMBIENT: Setting = Setting::Jbl(JblSetting::NoiseControl(NoiseMode::AmbientAware));

/// A part, and its level and charging.
type PartLevel = (Part, Result<(u8, Option<bool>), ReadError>);
type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    opened: Instant,
    commands: mpsc::Sender<SessionCommand>,
    session: JoinHandle<SessionEnd>,
}

fn text_of(lines: &[(u32, &str)]) -> String {
    let mut text = "# provenance: derived-doc\n".to_owned();
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    text
}

/// `base` and then `lines`.
fn with(base: &str, lines: &[(u32, &str)]) -> String {
    let mut text = base.to_owned();
    for (at, frame) in lines {
        writeln!(text, "{at} {frame}").unwrap();
    }
    text
}

/// Connects to the device called `name` that says what `text` replays.
async fn connect(name: &str, text: &str) -> Device {
    let model = JBL_MODELS.iter().find(|m| m.name == name).unwrap();
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: Vec::new(),
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(text).unwrap());
    let profile = LinkProfile::GattNamed {
        suffix: model.peer_suffix(),
        notify: NOTIFY,
        write: WRITE,
        discover: true,
    };
    let opened = Instant::now();
    let link = transport.open(ADDR, profile).await.unwrap();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(opened.elapsed().as_millis()).unwrap())
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([7; 16]),
        None,
        Some(model.name),
        Some(model.class),
    );
    jbl_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    let session = tokio::spawn(run_jbl(link, model, ADDR.0, clock, state_tx, rx));
    Device {
        transport,
        state,
        opened,
        commands,
        session,
    }
}

/// A connected Live 770NC whose first reads are done, then `lines`.
async fn live(lines: &[(u32, &str)]) -> Device {
    let d = connect("JBL Live 770NC", &with(LIVE, lines)).await;
    d.at(5000).await;
    d
}

impl Device {
    /// Sleeps until `ms` after the link opened, the time base of the fixture's lines.
    async fn at(&self, ms: u64) {
        sleep_until(self.opened.checked_add(Duration::from_millis(ms)).unwrap()).await;
    }

    async fn set(&self, setting: Setting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn jbl(&self) -> JblReadings {
        *self.state.borrow().jbl.clone().unwrap()
    }

    fn noise(&self) -> Option<WriteState<NoiseMode>> {
        self.jbl().noise_control.value().cloned()
    }

    fn batteries(&self) -> Vec<PartLevel> {
        self.state
            .borrow()
            .battery
            .iter()
            .map(|p| match &p.reading {
                Reading::Value { value, .. } => (p.part, Ok((value.percent.get(), value.charging))),
                Reading::Error(e) => (p.part, Err(e.clone())),
                Reading::Unsupported { reason } => panic!("{reason}"),
            })
            .collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

fn read_at<T>(value: T, ms: i64) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(ms),
        },
    }
}

#[tokio::test(start_paused = true)]
async fn a_live_770nc_is_read_once_it_showed_whose_link_it_is() {
    let d = live(&[]).await;
    let s = d.state.borrow().clone();
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(s.firmware.value().map(String::as_str), Some("4.9.0"));
    assert_eq!(d.batteries(), [(Part::Single, Ok((90, Some(false))))]);
    let j = d.jbl();
    assert_eq!(j.noise_control, read_at(NoiseMode::NoiseCancelling, 600));
    assert_eq!(j.equalizer, read_at(Equalizer::Bass, 1050));
    assert_eq!(j.spatial_sound, read_at(SpatialSound::Music, 1500));
    assert_eq!(j.low_volume_equalizer, read_at(false, 1950));
    assert_eq!(j.voice_prompts, read_at(true, 2400));
    assert_eq!(j.voice_aware, read_at(VoiceAware::Off, 2850));
    assert_eq!(j.balance, read_at(0, 3300));
    assert_eq!(j.power_off, read_at(PowerOff::Never, 3750));
    assert_eq!(j.auto_play, read_at(true, 4200));
    assert!(matches!(
        j.noise_cancelling_level,
        Reading::Unsupported { .. }
    ));
    d.check();
}

#[tokio::test(start_paused = true)]
async fn a_tune_flex_2_is_read_part_by_part() {
    let d = connect("JBL Tune Flex 2", FLEX).await;
    d.at(5000).await;
    assert_eq!(
        d.batteries(),
        [
            (Part::Left, Ok((100, Some(false)))),
            (Part::Right, Ok((100, Some(false)))),
            (Part::Case, Ok((40, Some(false)))),
        ]
    );
    let j = d.jbl();
    assert_eq!(j.noise_control, read_at(NoiseMode::AmbientAware, 600));
    assert_eq!(j.noise_cancelling_level, read_at(6, 1050));
    assert_eq!(j.equalizer, read_at(Equalizer::Off, 1500));
    assert_eq!(j.spatial_sound, read_at(SpatialSound::Off, 1950));
    assert_eq!(j.voice_prompts, read_at(true, 2400));
    assert_eq!(j.balance, read_at(0, 2850));
    assert_eq!(j.power_off, read_at(PowerOff::After(30), 3300));
    // The real earbuds say the first of these with their level, and nothing of the second.
    assert_eq!(j.adaptive_noise_cancelling, read_at(true, 1050));
    assert_eq!(j.auto_compensation, Reading::Error(ReadError::NotReported));
    assert_eq!(j.left_touch, read_at(TouchSet::NoiseControl, 3750));
    assert_eq!(j.right_touch, read_at(TouchSet::Playback, 3750));
    d.check();
}

// rule H5: an answer has no number that says which question it is to. The question of a refresh gets none in time; it comes just after the change,
// with what the earbud did for a moment before.
#[tokio::test(start_paused = true)]
async fn a_late_answer_does_not_confirm_a_change() {
    let start = [
        (1000, "out aa 93 01 04"),
        (1050, "in aa 93 02 05 01"),
        (1450, "out aa a8 01 01"),
        (1500, "in aa a8 05 02 01 01 02 64"),
        (1900, ASK_TOUCH),
        (1950, TOUCH),
    ];
    let mut lines = start.to_vec();
    lines.extend([
        (3000, "out aa 25 01 00"),
        (3050, "in aa 25 0d 01 00 00 64 ff 00 64 f2 64 64 00 28 00"),
        (3450, ASK_NOISE),
        (3500, AMBIENT),
        (3900, "out aa 93 01 04"),
        (3950, "in aa 93 02 05 01"),
        (4350, "out aa a8 01 01"),
        (4400, "in aa a8 05 02 01 01 02 64"),
        (4800, ASK_TOUCH),
        // no answer for four seconds; the late one comes to the question before the change and does not count
        (9000, ASK_TOUCH),
        (
            9050,
            "in aa 77 11 02 06 05 07 02 08 00 0c a1 09 0a 0a 05 0b 06 0e a1",
        ),
        (9450, ASK_TOUCH),
        (9500, TOUCH),
        (9900, "out aa 77 09 00 06 01 07 02 08 00 0c a1"),
        (9950, TOUCH),
        (10350, ASK_TOUCH),
        (10400, TOUCH),
    ]);
    let d = connect_earbuds("JBL TUNE BUDS", "b9 20", &lines).await;
    d.at(3000).await;
    d.commands.send(SessionCommand::Refresh).await.unwrap();
    d.at(9000).await;
    let volume = Setting::Jbl(JblSetting::LeftTouch(TouchSet::Volume));
    assert_eq!(d.set(volume).await, NOT_CONFIRMED);
    assert_eq!(
        d.jbl().left_touch.value().map(|w| *w.shown()),
        Some(TouchSet::NoiseControl)
    );
}

// provenance: PairFree 67877f47 `docs/jbl/PROTOCOL.md` L272-L302 for the sets; the answers to the changes are synthetic.
#[tokio::test(start_paused = true)]
async fn the_touch_controls_of_one_earbud_are_changed_and_read_back() {
    let lines = [
        (5000, ASK_TOUCH),
        (5050, TOUCH),
        (5450, "out aa 77 09 00 06 01 07 02 08 00 0c a1"),
        (5500, "in aa 00 02 77 00"),
        (5900, ASK_TOUCH),
        (
            5950,
            "in aa 77 11 02 06 01 07 02 08 00 0c a1 09 0a 0a 05 0b 06 0e a1",
        ),
        // the modes that the tap went through at first are gone, so the page's own are sent
        (6350, ASK_TOUCH),
        (
            6400,
            "in aa 77 11 02 06 01 07 02 08 00 0c a1 09 0a 0a 05 0b 06 0e a1",
        ),
        (6800, "out aa 77 09 00 09 0b 0a 04 0b 00 0e a1"),
        (
            6850,
            "in aa 77 11 02 06 05 07 02 08 00 0c a1 09 0b 0a 04 0b 00 0e a1",
        ),
    ];
    let d = connect("JBL Tune Flex 2", &with(FLEX, &lines)).await;
    d.at(5000).await;
    let set = |setting| d.set(Setting::Jbl(setting));
    assert_eq!(
        set(JblSetting::LeftTouch(TouchSet::Volume)).await,
        CONFIRMED
    );
    assert_eq!(d.jbl().left_touch, read_at(TouchSet::Volume, 5950));
    assert_eq!(
        set(JblSetting::RightTouch(TouchSet::NoiseControl)).await,
        CONFIRMED
    );
    // The left one does something no set has now: it could not be put back.
    assert_eq!(
        set(JblSetting::LeftTouch(TouchSet::Playback)).await,
        Err(ApiError::Refused {
            reason: crate::jbl::TOUCH_KEPT
        })
    );
    assert!(matches!(
        set(JblSetting::RightTouch(TouchSet::Other)).await,
        Err(ApiError::InvalidValue { .. })
    ));
    d.check();
}

// rule H4: what the earbuds were read to do can be changed in JBL's app since. They are asked again, and what no set has is not replaced.
#[tokio::test(start_paused = true)]
async fn touch_controls_changed_elsewhere_are_not_replaced() {
    let volume = Setting::Jbl(JblSetting::LeftTouch(TouchSet::Volume));
    let refused = |reason| Err(ApiError::Refused { reason });
    // An earbud does something else by now.
    let lines = [
        (5000, ASK_TOUCH),
        (
            5050,
            "in aa 77 11 02 06 05 07 04 08 00 0c a1 09 0a 0a 05 0b 06 0e a1",
        ),
    ];
    let d = connect("JBL Tune Flex 2", &with(FLEX, &lines)).await;
    d.at(5000).await;
    assert_eq!(d.set(volume).await, refused(crate::jbl::TOUCH_KEPT));
    d.check();
    // Another assistant was chosen: only the playback set has it, so it is not put on the volume set.
    let lines = [
        (5000, ASK_TOUCH),
        (
            5050,
            "in aa 77 11 02 06 0d 07 04 08 00 0c 00 09 0a 0a 05 0b 06 0e a4",
        ),
        (5450, "out aa 77 09 00 06 01 07 02 08 00 0c 00"),
        (
            5500,
            "in aa 77 11 02 06 01 07 02 08 00 0c 00 09 0a 0a 05 0b 06 0e a4",
        ),
    ];
    let d = connect("JBL Tune Flex 2", &with(FLEX, &lines)).await;
    d.at(5000).await;
    assert_eq!(d.set(volume).await, CONFIRMED);
    d.check();
    // They say nothing, or refuse to say it.
    for answer in [None, Some((5050, "in aa ee 02 77 01"))] {
        let lines: Vec<_> = [(5000, ASK_TOUCH)].into_iter().chain(answer).collect();
        let d = connect("JBL Tune Flex 2", &with(FLEX, &lines)).await;
        d.at(5000).await;
        assert_eq!(d.set(volume).await, refused(crate::jbl::TOUCH_NOT_SAID));
        d.check();
    }
}

// jblcli waits for the information the device sends by itself before it asks
#[tokio::test(start_paused = true)]
async fn the_information_is_asked_for_when_it_does_not_come() {
    let d = connect(
        "JBL Live 770NC",
        &text_of(&[
            (2500, "out aa 11 00"),
            (2600, INFO_LIVE),
            (2950, "out aa 25 01 00"),
        ]),
    )
    .await;
    d.at(2400).await;
    assert_eq!(
        d.state.borrow().firmware,
        Reading::Error(ReadError::NotReadYet)
    );
    d.at(3000).await;
    assert_eq!(
        d.state.borrow().firmware.value().map(String::as_str),
        Some("4.9.0")
    );
    d.check();
}

/// Runs a link that is not this device's to its end: nothing but `sent` went out, and nothing it
/// said is shown.
async fn refused_link(lines: &[(u32, &str)], why: &str) {
    let d = connect("JBL Live 770NC", &text_of(lines)).await;
    // The link stays open; the session ends it.
    let state = d.state.clone();
    assert_eq!(d.transport.mismatches(), Vec::<String>::new());
    let end = d.session.await.unwrap();
    assert!(!end.initialised);
    let s = state.borrow().clone();
    assert_eq!(s.jbl.unwrap().link_refused.as_deref(), Some(why));
    assert!(s.firmware.value().is_none());
    assert!(s.battery.iter().all(|p| p.reading.value().is_none()));
    assert_eq!(d.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_link_of_another_device_is_left_without_reading_or_showing_anything() {
    let foreign = INFO_LIVE.replace("01 00 00 00 00 02 04", "09 00 00 00 00 02 04");
    let battery = "in aa 25 0d 01 00 00 5a 5a 00 00 00 00 00 00 00 00";
    refused_link(
        &[(50, battery), (100, &foreign), (120, battery)],
        OTHER_DEVICE,
    )
    .await;
    // another product id under the same name
    let other = INFO_LIVE.replace("ce 20", "cd 20");
    refused_link(&[(100, &other)], OTHER_PRODUCT).await;
    refused_link(
        &[(2500, "out aa 11 00"), (2600, NC), (9000, NC)],
        NO_IDENTITY,
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_link_that_drops_before_it_said_whose_it_is_is_not_used() {
    let d = connect("JBL Live 770NC", &text_of(&[(100, "out aa ff 00")])).await;
    // Our first request is not in the fixture, so the replay closes the link.
    let end = d.session.await.unwrap();
    assert!(!end.initialised);
    let refused = d.state.borrow().jbl.clone().unwrap().link_refused;
    assert_eq!(refused.as_deref(), Some(NOT_OPENED));
}

#[tokio::test(start_paused = true)]
async fn a_change_before_the_link_is_known_is_refused_and_not_sent() {
    let d = connect("JBL Live 770NC", LIVE).await;
    assert_eq!(
        d.set(SET_AMBIENT).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    d.at(3000).await;
    d.check();
}

// provenance: derived-doc, jbl-ctl jbl.py:199 (0927c9f): the answer to a change is `91 12` and the
// modes
#[tokio::test(start_paused = true)]
async fn a_report_of_the_new_mode_confirms_the_change() {
    let d = live(&[(5000, TO_AMBIENT), (5100, AMBIENT)]).await;
    assert_eq!(d.set(SET_AMBIENT).await, CONFIRMED);
    assert_eq!(
        d.jbl().noise_control,
        read_at(NoiseMode::AmbientAware, 5100)
    );
    sleep(Duration::from_secs(10)).await;
    d.check();
}

// rule H5: a device that only acknowledges
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_confirms_nothing_and_asks_for_the_mode() {
    let d = live(&[
        (5000, TO_AMBIENT),
        (5100, ACK_NOISE),
        // not within 450 ms of the change
        (5450, ASK_NOISE),
        (5500, AMBIENT),
    ])
    .await;
    assert_eq!(d.set(SET_AMBIENT).await, CONFIRMED);
    assert_eq!(d.opened.elapsed().as_millis(), 5500);
    d.check();

    let d = live(&[(5000, TO_AMBIENT), (5100, ACK_NOISE), (5450, ASK_NOISE)]).await;
    assert_eq!(d.set(SET_AMBIENT).await, NOT_CONFIRMED);
    assert_eq!(
        d.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::AmbientAware,
            last_confirmed: NoiseMode::NoiseCancelling,
        })
    );
    d.check();
}

// rule H5: a device that resends an old message, one that sends updates nobody asked for, and one
// that answers late
#[tokio::test(start_paused = true)]
async fn an_old_report_neither_confirms_nor_ends_the_change() {
    let d = live(&[
        (5000, TO_AMBIENT),
        (5050, NC),
        (5060, "in aa 25 0d 01 00 00 59 59 00 00 00 00 00 00 00 00"),
        (5450, ASK_NOISE),
        (5500, NC),
        (6000, AMBIENT),
    ])
    .await;
    assert_eq!(d.set(SET_AMBIENT).await, CONFIRMED);
    assert_eq!(d.opened.elapsed().as_millis(), 6000);
    assert_eq!(d.batteries(), [(Part::Single, Ok((89, Some(false))))]);
    d.check();

    let d = live(&[(5000, TO_AMBIENT), (6500, ASK_NOISE), (10_500, AMBIENT)]).await;
    assert_eq!(d.set(SET_AMBIENT).await, NOT_CONFIRMED);
    assert_eq!(d.opened.elapsed().as_millis(), 10_000);
    // The late report is what the device says now.
    d.at(10_600).await;
    assert_eq!(
        d.noise(),
        Some(WriteState::Confirmed(NoiseMode::AmbientAware))
    );
    d.check();
}

// jbl-control: with an earbud in the case the device answers a change with the mode it stays in
#[tokio::test(start_paused = true)]
async fn another_mode_reported_is_shown_and_the_change_is_not_confirmed() {
    let d = live(&[
        (5000, TO_AMBIENT),
        (5100, TALK),
        (5450, ASK_NOISE),
        (5500, TALK),
    ])
    .await;
    assert_eq!(d.set(SET_AMBIENT).await, NOT_CONFIRMED);
    assert_eq!(
        d.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::AmbientAware,
            last_confirmed: NoiseMode::TalkThru,
        })
    );
    d.check();
}

// provenance: derived-doc, jbl-ctl jbl.py:113 (0927c9f): `EE`, the length, the command refused
#[tokio::test(start_paused = true)]
async fn a_refused_change_says_so_and_keeps_the_value() {
    let d = live(&[(5000, TO_AMBIENT), (5100, NO_NOISE)]).await;
    assert_eq!(d.set(SET_AMBIENT).await, Err(CHANGE_REFUSED));
    assert_eq!(
        d.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::AmbientAware,
            last_confirmed: NoiseMode::NoiseCancelling,
        })
    );
    sleep(Duration::from_secs(10)).await;
    d.check();
}

#[tokio::test(start_paused = true)]
async fn a_read_that_is_refused_or_not_answered_says_so_and_the_next_goes_on() {
    let d = connect(
        "JBL Tune Flex 2",
        &text_of(&[
            (
                100,
                "in aa 12 1d 4a 42 4c 20 54 75 6e 65 20 46 6c 65 78 20 32 00 0e 21 00 64 01 00 00 \
                 00 00 02 03 05 00",
            ),
            (100, "out aa 25 01 00"),
            (4100, ASK_NOISE),
            (4200, NO_NOISE),
            (4550, "out aa 91 01 21"),
            (4600, "in aa 91 09 22 01 01 04 06 05 01 a1 06"),
            (5000, "out aa a2 02 01 ff"),
            (9000, "out aa 06 03 00 01 00 0c"),
            (9050, "in aa 06 06 00 02 00 0c 02 00 01"),
            (9450, "out aa 93 01 04"),
            (9500, "in aa 93 02 05 01"),
            (9900, "out aa a8 01 01"),
            (9950, "in aa a8 05 02 01 01 02 64"),
            (10350, "out aa 06 03 00 01 00 0b"),
            (10400, "in aa 06 07 00 02 00 0b 03 00 78 00"),
            (10800, ASK_TOUCH),
            (10850, TOUCH),
        ]),
    )
    .await;
    // rule A1: the last read is awaited until its own wait ends, long after the first 5 s
    d.at(8900).await;
    assert!(d.state.borrow().awaiting_first_read);
    assert_eq!(d.jbl().equalizer, Reading::Error(ReadError::NotReadYet));
    d.at(11_000).await;
    assert!(!d.state.borrow().awaiting_first_read);
    assert_eq!(d.batteries()[0], (Part::Left, Err(ReadError::NoReply)));
    let j = d.jbl();
    assert_eq!(
        j.noise_control,
        Reading::Unsupported {
            reason: REFUSED.to_owned()
        }
    );
    assert_eq!(j.noise_cancelling_level, read_at(6, 4600));
    assert_eq!(j.equalizer, Reading::Error(ReadError::NoReply));
    // rule H6: a quiet device stays connected
    assert!(matches!(d.state.borrow().link, LinkState::Connected { .. }));
    d.check();
}

#[tokio::test(start_paused = true)]
async fn every_setting_of_the_live_770nc_is_changed_and_read_back() {
    let club = "aa a2 74 00 03 06 00 00 00 00 30 00 00 00 00 00 00 00 00 0a 01 00 00 00 40 00 00 \
                00 42 0a 01 00 00 c0 3f 00 00 80 42 0a 01 00 00 80 3f 00 00 fa 42 0a 01 00 00 00 \
                00 00 00 7a 43 0a 01 00 00 00 00 00 00 fa 43 0a 01 00 00 00 00 00 00 7a 44 0a 01 \
                00 00 00 00 00 00 fa 44 0a 01 00 00 80 3f 00 00 7a 45 0a 01 00 00 80 3f 00 00 fa \
                45 0a 01 00 00 00 40 00 00 7a 46 0a";
    // The device answers with the same curve under sub-command 04.
    let out = format!("out {club}");
    let back = format!(
        "in {}",
        club.replacen("aa a2 74 00 03", "aa a2 74 00 04", 1)
    );
    let d = live(&[
        (5000, &out),
        (5100, &back),
        (5550, "out aa 9d 03 00 01 03"),
        (5600, "in aa 00 02 9d 00"),
        (6000, "out aa 9d 01 01"),
        (6050, "in aa 9d 03 02 01 03"),
        (6450, "out aa 9e 02 00 01"),
        (6500, "in aa 00 02 9e 00"),
        (6900, "out aa 9e 01 01"),
        (6950, "in aa 9e 02 02 01"),
    ])
    .await;
    for setting in [
        JblSetting::Equalizer(Equalizer::Club),
        JblSetting::SpatialSound(SpatialSound::Game),
        JblSetting::LowVolumeEqualizer(true),
    ] {
        assert_eq!(d.set(Setting::Jbl(setting)).await, CONFIRMED, "{setting:?}");
        // reported already: nothing is sent
        assert_eq!(d.set(Setting::Jbl(setting)).await, CONFIRMED, "{setting:?}");
    }
    let j = d.jbl();
    assert_eq!(j.equalizer, read_at(Equalizer::Club, 5100));
    assert_eq!(j.spatial_sound, read_at(SpatialSound::Game, 6050));
    assert_eq!(j.low_volume_equalizer, read_at(true, 6950));
    d.check();
}

// derived-doc: the frames of jbl-ctl (0927c9f) jbl.py:221-278, whose owner changed each on a Live 770NC and read it back. VoiceAware is turned off
// with the level the headphones reported (:222-224), here 2 and then 3.
#[tokio::test(start_paused = true)]
async fn the_balance_the_prompts_voice_aware_and_the_power_off_are_changed_and_read_back() {
    let d = live(&[
        (5000, "out aa a8 05 00 01 01 02 5f"),
        (5050, "in aa 00 02 a8 00"),
        (5450, "out aa a8 01 01"),
        (5500, "in aa a8 05 02 01 01 02 5f"),
        (5900, "out aa 93 02 03 00"),
        (5950, "in aa 93 02 05 00"),
        (6350, "out aa 98 03 00 03 01"),
        (6400, "in aa 00 02 98 00"),
        (6800, "out aa 98 01 01"),
        (6850, "in aa 98 03 02 03 01"),
        (7250, "out aa 98 03 00 03 00"),
        (7300, "in aa 98 03 02 03 00"),
        (7700, "out aa 33 03 01 3c 00"),
        (7750, "in aa 00 02 33 00"),
        (8150, "out aa 21 01 30"),
        (8200, "in aa 22 0d 30 00 00 bc 00 00 00 00 00 00 01 3c 00"),
        (8600, "out aa 33 03 00 78 00"),
        (8650, "in aa 00 02 33 00"),
        (9050, "out aa 21 01 30"),
        (9100, "in aa 22 0d 30 00 00 00 00 00 00 00 00 00 00 78 00"),
    ])
    .await;
    for setting in [
        JblSetting::Balance(-5),
        JblSetting::VoicePrompts(false),
        JblSetting::VoiceAware(VoiceAware::High),
        JblSetting::VoiceAware(VoiceAware::Off),
        JblSetting::PowerOff(PowerOff::After(60)),
        JblSetting::PowerOff(PowerOff::Never),
    ] {
        assert_eq!(d.set(Setting::Jbl(setting)).await, CONFIRMED, "{setting:?}");
    }
    let j = d.jbl();
    assert_eq!(j.balance, read_at(-5, 5500));
    assert_eq!(j.voice_prompts, read_at(false, 5950));
    assert_eq!(j.voice_aware, read_at(VoiceAware::Off, 7300));
    assert_eq!(j.power_off, read_at(PowerOff::Never, 9100));
    for (wrong, what) in [
        (JblSetting::Balance(16), "balance"),
        (
            JblSetting::PowerOff(PowerOff::After(15)),
            "automatic power off",
        ),
    ] {
        assert_eq!(
            d.set(Setting::Jbl(wrong)).await,
            Err(ApiError::InvalidValue { what })
        );
    }
    d.check();
}

/// The start of a link of earbuds, up to the report of their noise control. Synthetic, in the layouts of the frames above; no real address.
fn earbuds(name: &str, product: &str) -> Vec<(u32, String)> {
    let mut text: Vec<u8> = name.bytes().collect();
    text.resize(16, 0);
    let text: Vec<_> = text.iter().map(|b| format!("{b:02x}")).collect();
    let text = text.join(" ");
    vec![
        (
            100,
            format!("in aa 12 1d {text} {product} 00 64 01 00 00 00 00 02 06 01 00"),
        ),
        (100, "out aa 25 01 00".into()),
        (
            150,
            "in aa 25 0d 01 00 00 64 64 00 28 f8 10 64 00 28 00".into(),
        ),
        (550, ASK_NOISE.into()),
        (600, AMBIENT.into()),
    ]
}

async fn connect_earbuds(name: &str, product: &str, rest: &[(u32, &str)]) -> Device {
    let mut lines = earbuds(name, product);
    lines.extend(rest.iter().map(|(at, line)| (*at, (*line).to_owned())));
    let lines: Vec<_> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    connect(name, &text_of(&lines)).await
}

// provenance: derived-doc, read 2026-12-25: the commands of `u3.bes.TuneBudsControl` and the cards of `jbl_tune_buds.json` in the maker's app
// (`jbl::models::BASES`); the answers are synthetic. Until then every change of this model was refused.
#[tokio::test(start_paused = true)]
async fn the_tune_buds_take_the_modes_the_prompts_and_the_balance() {
    let d = connect_earbuds(
        "JBL TUNE BUDS",
        "b9 20",
        &[
            (1000, "out aa 93 01 04"),
            (1050, "in aa 93 02 05 01"),
            (1450, "out aa a8 01 01"),
            (1500, "in aa a8 05 02 01 01 02 64"),
            (1900, ASK_TOUCH),
            (1950, TOUCH),
            (2300, "out aa 91 01 13"),
            (2350, "in aa 91 07 12 01 00 02 00 03 00"),
            (2750, "out aa 93 02 03 00"),
            (2800, "in aa 93 02 05 00"),
            (3200, "out aa a8 05 00 01 01 02 67"),
            (3250, "in aa 00 02 a8 00"),
            (3650, "out aa a8 01 01"),
            (3700, "in aa a8 05 02 01 01 02 67"),
        ],
    )
    .await;
    d.at(2300).await;
    for setting in [
        JblSetting::NoiseControl(NoiseMode::Off),
        JblSetting::VoicePrompts(false),
        JblSetting::Balance(3),
    ] {
        assert_eq!(d.set(Setting::Jbl(setting)).await, CONFIRMED, "{setting:?}");
    }
    for setting in [
        JblSetting::NoiseCancellingLevel(3),
        JblSetting::Equalizer(Equalizer::Bass),
        JblSetting::VoiceAware(VoiceAware::Low),
        JblSetting::PowerOff(PowerOff::Never),
    ] {
        assert_eq!(
            d.set(Setting::Jbl(setting)).await,
            Err(ApiError::NotSupported { reason: NOT_PROVEN })
        );
    }
    d.check();
}

// provenance: as above, `u3.protocol3.TuneBuds2Control` and `jbl_tune_buds_2.json`. Earbuds that leave a question unanswered, or answer it in another
// form, show nothing there and take no change.
#[tokio::test(start_paused = true)]
async fn a_reading_that_does_not_come_as_expected_offers_no_change() {
    let d = connect_earbuds(
        "JBL Tune Buds 2",
        "0c 21",
        &[
            (1000, "out aa 91 01 21"),
            (1050, "in aa 91 07 22 01 01 04 05 a1 03"),
            (1450, "out aa a2 02 01 ff"),
            // the form with a finer width, which this app does not read, so it counts as no answer
            (1500, "in aa a2 03 00 02 ff 00"),
            (5450, "out aa 06 03 00 01 00 0c"),
            // another feature than the one asked for: its name, which is not read
            (5500, "in aa 06 06 00 02 00 01 02 41 42"),
            (9450, "out aa 93 01 04"),
            (9500, "in aa ee 02 93 01"),
            (9900, "out aa 98 01 01"),
            (9950, "in aa 98 03 02 02 00"),
            (10350, "out aa a8 01 01"),
            (10400, "in aa a8 05 02 01 01 02 64"),
            (10800, "out aa 06 03 00 01 00 0b"),
            (10850, "in aa 06 07 00 02 00 0b 03 00 78 00"),
            (11250, ASK_TOUCH),
            // the right earbud is not in it
            (11300, "in aa 77 09 02 06 0d 07 04 08 00 0c a1"),
            (11500, "out aa 91 03 20 04 02"),
            (11550, "in aa 91 03 22 04 02"),
        ],
    )
    .await;
    d.at(11_500).await;
    let j = d.jbl();
    assert_eq!(j.noise_cancelling_level, read_at(5, 1050));
    assert_eq!(j.balance, read_at(0, 10400));
    assert_eq!(j.auto_compensation, Reading::Error(ReadError::NotReported));
    for setting in [
        JblSetting::SpatialSound(SpatialSound::Music),
        JblSetting::AutoCompensation(true),
        JblSetting::Equalizer(Equalizer::Bass),
        JblSetting::VoicePrompts(true),
        JblSetting::RightTouch(TouchSet::Volume),
    ] {
        let answer = d.set(Setting::Jbl(setting)).await;
        assert!(
            matches!(answer, Err(ApiError::StateUnknown { .. })),
            "{setting:?}: {answer:?}"
        );
    }
    let level = Setting::Jbl(JblSetting::NoiseCancellingLevel(2));
    assert_eq!(d.set(level).await, CONFIRMED);
    d.check();
}

// our rule A1: a status that does not say the automatic power off is "not reported", not a value
#[tokio::test(start_paused = true)]
async fn a_status_without_the_power_off_says_so() {
    let base = LIVE.replace("00 00 78 00", "00 01 ff ff");
    let d = connect("JBL Live 770NC", &base).await;
    d.at(4500).await;
    assert_eq!(d.jbl().power_off, Reading::Error(ReadError::NotReported));
    assert!(!d.state.borrow().awaiting_first_read);
    d.check();
}

#[tokio::test(start_paused = true)]
async fn the_noise_cancelling_level_is_changed_and_read_back() {
    let lines = [
        (5000, "out aa 91 03 20 04 03"),
        (5100, "in aa 00 02 91 00"),
        (5450, "out aa 91 01 21"),
        (5500, "in aa 91 09 22 01 01 04 03 05 01 a1 06"),
        (5900, "out aa 91 03 20 01 00"),
        (5950, "in aa 91 09 22 01 00 04 03 05 01 a1 06"),
    ];
    let d = connect("JBL Tune Flex 2", &with(FLEX, &lines)).await;
    d.at(5000).await;
    let level = |n| Setting::Jbl(JblSetting::NoiseCancellingLevel(n));
    assert_eq!(d.set(level(3)).await, CONFIRMED);
    assert_eq!(d.jbl().noise_cancelling_level, read_at(3, 5500));
    let adaptive = Setting::Jbl(JblSetting::AdaptiveNoiseCancelling(false));
    assert_eq!(d.set(adaptive).await, CONFIRMED);
    for wrong in [0, 8] {
        assert_eq!(
            d.set(level(wrong)).await,
            Err(ApiError::InvalidValue {
                what: "noise cancelling level"
            })
        );
    }
    d.check();
}

#[tokio::test(start_paused = true)]
async fn what_the_model_is_not_proven_to_take_is_refused_and_not_sent() {
    let wave = "in aa 12 25 4a 42 4c 20 57 61 76 65 20 42 75 64 73 20 32 00 00 21 00 64 01 00 00 \
                00 00 02 02 07 00 64 f2 96 10 ff ff 02 00";
    let d = connect(
        "JBL Wave Buds 2",
        &text_of(&[
            (100, wave),
            (100, "out aa 25 01 00"),
            (150, "in aa 25 0d 01 00 00 64 ff 00 64 f2 64 64 00 28 00"),
            (550, ASK_NOISE),
            (600, AMBIENT),
            (1000, "out aa 93 01 04"),
            (1050, "in aa 93 02 05 01"),
            (1450, "out aa a8 01 01"),
            // refused, so there is no balance to change
            (1500, "in aa ee 02 a8 01"),
            (1900, "out aa 06 03 00 01 00 0b"),
            (1950, "in aa 06 07 00 02 00 0b 03 00 78 00"),
            (2350, ASK_TOUCH),
            (2400, TOUCH),
            (2850, "out aa 91 07 10 01 00 02 00 03 00"),
            (3460, "in aa 91 07 12 01 00 02 00 03 00"),
        ]),
    )
    .await;
    d.at(2850).await;
    assert_eq!(d.batteries()[1], (Part::Right, Err(ReadError::NotReported)));
    // provenance: observed (Wave Buds 2, 2026-09-17; ncr/omarchy-headphones a342576
    // docs/captures/jbl-wave-buds-2.txt:65-66): off, and the report of it 610 ms later. Until
    // 2026-12-22 this test wanted off refused, for want of a second source.
    assert_eq!(
        d.set(Setting::Jbl(JblSetting::NoiseControl(NoiseMode::Off)))
            .await,
        CONFIRMED
    );
    assert_eq!(d.noise(), Some(WriteState::Confirmed(NoiseMode::Off)));
    for (setting, reason) in [
        (JblSetting::NoiseCancellingLevel(3), NOT_PROVEN),
        (JblSetting::Equalizer(Equalizer::Bass), NOT_PROVEN),
        (JblSetting::SpatialSound(SpatialSound::Music), NOT_PROVEN),
        (JblSetting::LowVolumeEqualizer(true), NOT_PROVEN),
        (JblSetting::VoiceAware(VoiceAware::Low), NOT_PROVEN),
        (JblSetting::AutoPlay(true), NOT_PROVEN),
    ] {
        assert_eq!(
            d.set(Setting::Jbl(setting)).await,
            Err(ApiError::NotSupported { reason })
        );
    }
    let unknown = d.set(Setting::Jbl(JblSetting::Balance(1))).await;
    assert!(matches!(unknown, Err(ApiError::StateUnknown { .. })));
    assert_eq!(
        d.set(Setting::Dsee(true)).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sony headphone settings",
            model: "JBL Wave Buds 2"
        })
    );
    d.check();
}

#[tokio::test(start_paused = true)]
async fn a_preset_that_is_only_reported_is_refused() {
    let d = live(&[]).await;
    for preset in [Equalizer::Off, Equalizer::Custom] {
        assert_eq!(
            d.set(Setting::Jbl(JblSetting::Equalizer(preset))).await,
            Err(ApiError::InvalidValue { what: "equalizer" })
        );
    }
    d.check();
}

// rule A5: one change at a time, and no value moves before the device reports it
#[tokio::test(start_paused = true)]
async fn a_second_change_waits_for_the_first() {
    let d = live(&[(5000, TO_AMBIENT), (5400, AMBIENT)]).await;
    let first = async { d.set(SET_AMBIENT).await };
    let second = async {
        d.at(5200).await;
        assert!(matches!(d.noise(), Some(WriteState::Pending { .. })));
        assert_eq!(d.noise().unwrap().shown(), &NoiseMode::NoiseCancelling);
        d.set(Setting::Jbl(JblSetting::LowVolumeEqualizer(true)))
            .await
    };
    let (first, second) = tokio::join!(first, second);
    assert_eq!((first, second), (CONFIRMED, Err(ApiError::WritePending)));
    d.check();
}

// rule A5: a later read of the old value does not hide that the change failed
#[tokio::test(start_paused = true)]
async fn a_failed_change_stays_failed_until_the_device_reports_something_new() {
    let d = live(&[
        (5000, TO_AMBIENT),
        (6500, ASK_NOISE),
        (11_000, NC),
        (12_000, TALK),
    ])
    .await;
    assert_eq!(d.set(SET_AMBIENT).await, NOT_CONFIRMED);
    d.at(11_500).await;
    assert_eq!(
        d.noise(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::AmbientAware,
            last_confirmed: NoiseMode::NoiseCancelling,
        })
    );
    d.at(12_500).await;
    assert_eq!(d.noise(), Some(WriteState::Confirmed(NoiseMode::TalkThru)));
    d.check();
}

// A change that waits behind a read is not sent when the device reports its value meanwhile.
#[tokio::test(start_paused = true)]
async fn a_change_met_before_its_turn_is_not_sent() {
    let lines = [
        (5000, "out aa 25 01 00"),
        (5200, AMBIENT),
        (5300, "in aa 25 0d 01 00 00 5a 5a 00 00 00 00 00 00 00 00"),
        (5750, ASK_NOISE),
    ];
    let d = live(&lines).await;
    d.commands.send(SessionCommand::Refresh).await.unwrap();
    d.at(5100).await;
    assert_eq!(d.set(SET_AMBIENT).await, CONFIRMED);
    assert_eq!(d.opened.elapsed().as_millis(), 5200);
    d.at(5600).await;
    assert_eq!(
        d.noise(),
        Some(WriteState::Confirmed(NoiseMode::AmbientAware))
    );
    d.at(6000).await;
    d.check();
}

#[tokio::test(start_paused = true)]
async fn headphones_whose_two_sides_differ_have_no_level() {
    let d = connect(
        "JBL Live 770NC",
        &text_of(&[
            (100, INFO_LIVE),
            (100, "out aa 25 01 00"),
            (150, "in aa 25 0d 01 00 00 5a 50 00 00 00 00 00 00 00 00"),
        ]),
    )
    .await;
    d.at(300).await;
    assert!(matches!(
        d.batteries()[0],
        (Part::Single, Err(ReadError::InvalidValue { raw: 80, .. }))
    ));
}

#[tokio::test(start_paused = true)]
async fn closing_makes_every_value_stale_and_ends_a_waiting_change() {
    let d = live(&[(5000, TO_AMBIENT)]).await;
    let (tx, rx) = oneshot::channel();
    d.commands
        .send(SessionCommand::Set(SET_AMBIENT, tx))
        .await
        .unwrap();
    d.at(5100).await;
    d.commands.send(SessionCommand::Close).await.unwrap();
    assert_eq!(rx.await.unwrap(), NOT_CONFIRMED);
    assert!(d.session.await.unwrap().initialised);
    let s = d.state.borrow().clone();
    assert!(matches!(s.link, LinkState::NotConnected { .. }));
    let j = s.jbl.unwrap();
    assert_eq!(j.link_refused, None);
    assert!(matches!(
        j.noise_control,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
}

// ---- opened on 2026-12-29 -----------------------------------------------------------------------

/// The information of a Tune 780NC: product id, address and firmware. The address is ours.
const INFO_780: &str = "in 00 dd 01 00 01 00 19 00 00 00 04 00 02 00 5f 21 0a 00 06 00 02 00 00 00 00 01 0c 00 03 00 19 2b 0a";
const ACK_FOUR: &str = "in 00 dd 02 00 01 00 02 00 00 00";

/// The start of a link with a Tune 780NC, up to its last answer at 3630 ms.
fn start_780() -> Vec<(u32, &'static str)> {
    vec![
        // It says that the link is paired, which this app does not need.
        (30, "in 00 dd 03 00 01 00 07 00 00 00 2e 00 01 00 01"),
        (450, "out 00 dd 01 00 01 00 06 00 04 00 0a 00 0c 00"),
        (480, INFO_780),
        (900, "out 00 dd 01 00 01 00 02 00 0d 00"),
        (930, "in 00 dd 01 00 01 00 07 00 00 00 0d 00 01 00 30"),
        (1350, "out 00 dd 01 00 01 00 06 00 18 00 19 00 1a 00"),
        (
            1380,
            "in 00 dd 01 00 01 00 11 00 00 00 18 00 01 00 7f 19 00 01 00 7f 1a 00 01 00 7f",
        ),
        (1800, "out 00 dd 01 00 01 00 02 00 22 00"),
        (1830, "in 00 dd 01 00 01 00 07 00 00 00 22 00 01 00 02"),
        (2250, "out 00 dd 01 00 01 00 02 00 40 0c"),
        (2280, "in 00 dd 01 00 01 00 07 00 00 00 40 0c 01 00 00"),
        (2700, "out 00 dd 01 00 01 00 02 00 23 00"),
        (2730, "in 00 dd 01 00 01 00 07 00 00 00 23 00 01 00 02"),
        (3150, "out 00 dd 01 00 01 00 02 00 15 00"),
        (3180, "in 00 dd 01 00 01 00 07 00 00 00 15 00 01 00 32"),
        (3600, "out 00 dd 01 00 01 00 02 00 12 00"),
        (3630, "in 00 dd 01 00 01 00 08 00 00 00 12 00 02 00 08 07"),
    ]
}

// provenance: observed, NeoHBz/JBLProtocol4 e7a5a50: the values are those a real Tune 780NC gave (`proto/fixtures/gatt.public.tsv` t00043:
// firmware 19 2b 0a, battery 30, spatial 02, VoiceAware 02, balance 32, power off 0807), asked for one after the other as here
// (`notes/stage5-findings.md` L52-L56); the changes and their reports are the test vectors of `notes/protocol.md` L131-L152.
#[tokio::test(start_paused = true)]
async fn a_tune_780nc_is_read_and_changed_in_the_newest_frames() {
    let mut lines = start_780();
    lines.extend([
        (5000, "out 00 dd 02 00 01 00 05 00 18 00 01 00 ff"),
        (
            5030,
            "in 00 dd 03 00 01 00 11 00 00 00 18 00 01 00 ff 19 00 01 00 7f 1a 00 01 00 7f",
        ),
        (5031, ACK_FOUR),
        (5450, "out 00 dd 02 00 01 00 05 00 23 00 01 00 83"),
        (5480, "in 00 dd 03 00 01 00 07 00 00 00 23 00 01 00 83"),
        (5900, "out 00 dd 02 00 01 00 06 00 12 00 02 00 08 87"),
        (5930, "in 00 dd 03 00 01 00 08 00 00 00 12 00 02 00 08 87"),
        // The headphones keep "on" and not the level that was sent with it.
        (6350, "out 00 dd 02 00 01 00 05 00 40 0c 01 00 ff"),
        (6380, "in 00 dd 03 00 01 00 07 00 00 00 40 0c 01 00 80"),
    ]);
    let d = connect("JBL Tune 780NC", &text_of(&lines)).await;
    d.at(5000).await;
    assert_eq!(
        d.state.borrow().firmware.value().map(String::as_str),
        Some("25.43.10")
    );
    assert_eq!(d.batteries(), [(Part::Single, Ok((48, Some(false))))]);
    let j = d.jbl();
    assert_eq!(j.noise_control, read_at(NoiseMode::Off, 1380));
    assert_eq!(j.spatial_sound, read_at(SpatialSound::Off, 1830));
    assert_eq!(j.voice_prompts, read_at(false, 2280));
    assert_eq!(j.voice_aware, read_at(VoiceAware::Off, 2730));
    assert_eq!(j.balance, read_at(0, 3180));
    assert_eq!(j.power_off, read_at(PowerOff::Never, 3630));
    for setting in [
        JblSetting::NoiseControl(NoiseMode::NoiseCancelling),
        JblSetting::VoiceAware(VoiceAware::High),
        JblSetting::PowerOff(PowerOff::After(30)),
        JblSetting::VoicePrompts(true),
    ] {
        assert_eq!(d.set(Setting::Jbl(setting)).await, CONFIRMED, "{setting:?}");
    }
    let equalizer = Setting::Jbl(JblSetting::Equalizer(Equalizer::Bass));
    assert!(d.set(equalizer).await.is_err());
    d.check();
}

// The same check as on the older ones: the link of a neighbour's headphones is left, and nothing of it is shown. An address the other way round
// is the same one: no source says which way it comes.
#[tokio::test(start_paused = true)]
async fn the_newest_frames_say_whose_link_it_is_too() {
    let link = |info: &str| {
        let mut lines = start_780();
        lines.truncate(2);
        let mut text = text_of(&lines);
        writeln!(text, "480 {info}").unwrap();
        text
    };
    let foreign = INFO_780.replace("02 00 00 00 00 01", "02 00 00 00 00 09");
    let d = connect("JBL Tune 780NC", &link(&foreign)).await;
    let state = d.state.clone();
    assert!(!d.session.await.unwrap().initialised);
    let refused = state.borrow().jbl.clone().unwrap().link_refused;
    assert_eq!(refused.as_deref(), Some(OTHER_DEVICE));

    let turned = INFO_780.replace("02 00 00 00 00 01", "01 00 00 00 00 02");
    let d = connect("JBL Tune 780NC", &link(&turned)).await;
    d.at(800).await;
    assert!(d.state.borrow().firmware.value().is_some());

    // One that does not answer is told what kind of host this is, as the maker's app does first, and asked once more.
    let mut lines = start_780();
    lines.truncate(2);
    lines.extend([
        (2950, "out 00 dd 02 00 01 00 05 00 2f 00 01 00 01"),
        (2980, "in 00 dd 03 00 01 00 07 00 00 00 2f 00 01 00 01"),
        (2981, ACK_FOUR),
        (3400, "out 00 dd 01 00 01 00 06 00 04 00 0a 00 0c 00"),
        (3430, INFO_780),
        (3850, "out 00 dd 01 00 01 00 02 00 0d 00"),
    ]);
    let d = connect("JBL Tune 780NC", &text_of(&lines)).await;
    d.at(3860).await;
    assert!(d.state.borrow().firmware.value().is_some());
    d.check();
}

// provenance: derived-doc, earshot jbl.md L326-L334, L341 (2da98aa): headphones have their battery in the information; the frames are synthetic.
#[tokio::test(start_paused = true)]
async fn headphones_of_the_makers_list_have_their_battery_in_the_information() {
    let info = INFO_LIVE.replace("ce 20 00 ff", "b3 20 00 5a");
    let d = connect(
        "JBL Tune 520BT",
        &text_of(&[
            (100, &info),
            (100, "out aa 25 01 00"),
            // refused: the battery of the information stays
            (150, "in aa ee 02 25 01"),
            (550, "out aa 93 01 04"),
            (600, "in aa 93 02 05 01"),
            (1000, "out aa a8 01 01"),
            (1050, "in aa a8 05 02 01 01 02 64"),
            (1450, "out aa 21 01 30"),
            // a status without the minutes: this model may have the older form
            (1500, "in aa 22 0a 30 00 00 1e 00 00 00 00 00 00"),
            (3000, "out aa 11 00"),
            (3050, &info.replace(" 5a 01 00", " 59 01 00")),
            (3450, "out aa 25 01 00"),
            (3500, "in aa ee 02 25 01"),
            (3900, "out aa 93 01 04"),
            (3950, "in aa 93 02 05 01"),
        ]),
    )
    .await;
    d.at(2000).await;
    let percent = |d: &Device| d.batteries()[0].1.clone().map(|(percent, _)| percent);
    assert_eq!(percent(&d), Ok(90));
    let j = d.jbl();
    assert!(matches!(j.noise_control, Reading::Unsupported { .. }));
    assert_eq!(j.power_off, Reading::Error(ReadError::NotReported));
    d.at(3000).await;
    d.commands.send(SessionCommand::Refresh).await.unwrap();
    d.at(3100).await;
    assert_eq!(percent(&d), Ok(89));
    d.check();
}
