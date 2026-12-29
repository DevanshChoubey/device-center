//! Jabra session tests, replayed in lockstep: a request that is missing, repeated or not expected
//! closes the link and fails the test.
//!
//! provenance: derived-doc, read 2026-12-21. The payloads are those of the tests of
//! `dc_protocol::jabra::messages`, which name the file each is from: real Elite 8 Active, Elite 10
//! and Elite Active 75t earbuds. [`Script`] puts the frame head around them by the layout in
//! Kindleshard/unofficial-jabra-elite-8-active `jabra-protocol-notes.md` (cb19218) and
//! pLum0/JabraLibre `README.md` L72-L88 (0abedd6). The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use dc_core::{DeviceId, Timestamp, WriteState};
use dc_protocol::jabra::messages::{EqPreset, Equalizer, HearThroughLevel, NoiseMode};
use dc_protocol::jabra::models::model_by_name;
use dc_protocol::model::SPP_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::jabra::{FAMILY_LABEL, JabraSetting};
use crate::session::COMMAND_CAPACITY;
use crate::snapshot::SettingsSupport;
use crate::{Setting, WriteOutcome};

mod gaia;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const ELITE_8: &str = "Jabra Elite 8 Active";
const ELITE_10: &str = "Jabra Elite 10";
const ELITE_75T: &str = "Jabra Elite Active 75t";

const PRODUCT: &str = "02 11";
const SUBSCRIBE: &str = "0d 4c 00 00 02 96";
const TOGETHER_LEFT: &str = "0d 4c 07 01 00";
const TOGETHER_RIGHT: &str = "0d 4c 07 01 01";
const RIGHT_ALONE: &str = "0d 4c 07 00 01";
const MODE_CHANGED: &str = "0d 4c 09 01 01";
const BATTERY: &str = "12 02";
/// The holder has 80, the other earbud 85, the case 90.
const LEVELS: &str = "12 02 80 50 00 00 02 15 00 5a 05 00 55";
const FIRMWARE: &str = "02 03";
const VERSION: &str = "02 03 05 34 2e 36 2e 30";
const MODE: &str = "13 be 01";
const MODE_OFF: &str = "13 be 01";
const MODE_ANC: &str = "13 be 04";
const TO_ANC: &str = "13 be 01 04";
const LEVEL: &str = "13 be 02";
/// The earbuds count from the most sound down, so 1 is our level 3.
const LEVEL_3: &str = "13 be 01";
const LEVEL_4: &str = "13 be 00";
const TO_LEVEL_4: &str = "13 be 02 00";
const CURVE: &str = "13 7d 00";
const NEUTRAL: &str = "13 7d 05 00 00 1e 00 b4 00 00 06 c2 18 02 ee 00 00 06 76 18 0b b8 00 00 06 \
                       29 18 2e e0 00 00 06 3d 28 59 10 00 00 08 28";
const BASS: &str = "13 7d 05 00 00 1e 00 b4 01 0e 06 c2 18 02 ee ff 8a 06 76 18 0b b8 00 00 06 29 \
                    18 2e e0 00 00 06 3d 28 59 10 00 00 08 28";
const EQ_ON: &str = "13 7e 01";
const TO_BASS: &str = "13 7d 05 00 00 00 00 b4 01 0e 06 c2 02 ee ff 8a 06 76 0b b8 00 00 06 29 2e \
                       e0 00 00 06 3d 59 10 00 00 08 28";

const SET_ANC: Setting = Setting::Jabra(JabraSetting::NoiseMode(NoiseMode::Anc));
const SET_BASS: Setting = Setting::Jabra(JabraSetting::Equalizer(EqPreset::BassBoost));

type Outcome = Result<WriteOutcome, ApiError>;
const CONFIRMED: Outcome = Ok(WriteOutcome::Confirmed);
const NOT_CONFIRMED: Outcome = Ok(WriteOutcome::NotConfirmed);

fn level(level: u8) -> HearThroughLevel {
    HearThroughLevel::new(level).unwrap()
}

/// What the device and the app say, in order. Requests are numbered from 1.
#[derive(Clone, Default)]
struct Script {
    lines: String,
    sequence: u8,
    /// The head of the last request, which an acknowledgement repeats.
    head: String,
}

impl Script {
    fn line(&mut self, at: u32, way: &str, route: &str, sequence: u8, kind: u8, body: &str) {
        let body = body.split_whitespace().collect::<Vec<_>>();
        let head = (kind << 6) | u8::try_from(body.len().checked_add(4).unwrap()).unwrap();
        let frame = format!("{route} {sequence:02x} {head:02x} {}", body.join(" "));
        if way == "out" {
            self.head = frame.split(' ').take(5).collect::<Vec<_>>().join(" ");
        }
        writeln!(self.lines, "{at} {way} {frame}").unwrap();
    }

    fn ask(mut self, at: u32, body: &str) -> Self {
        self.sequence = self.sequence.checked_add(1).unwrap();
        self.line(at, "out", "04 09", self.sequence, 1, body);
        self
    }

    fn change(mut self, at: u32, body: &str) -> Self {
        self.sequence = self.sequence.checked_add(1).unwrap();
        self.line(at, "out", "04 09", self.sequence, 2, body);
        self
    }

    fn answer(self, at: u32, body: &str) -> Self {
        let sequence = self.sequence;
        self.answer_to(at, sequence, body)
    }

    fn answer_to(mut self, at: u32, sequence: u8, body: &str) -> Self {
        self.line(at, "in", "09 04", sequence, 3, body);
        self
    }

    fn taken(self, at: u32) -> Self {
        let body = format!("ff {}", self.head);
        self.answer(at, &body)
    }

    fn refused(self, at: u32) -> Self {
        let body = format!("fe fd {}", self.head);
        self.answer(at, &body)
    }

    fn event(mut self, at: u32, body: &str) -> Self {
        self.line(at, "in", "09 04", 0, 0, body);
        self
    }

    /// The first 94 ms of an Elite 8 Active link: 22 requests, the noise mode off, the level 3, no
    /// equalizer gains, the on/off settings and those with a few values.
    fn elite_8() -> Self {
        Self::default()
            .ask(0, PRODUCT)
            .answer(10, "02 11 47 2e")
            .change(10, SUBSCRIBE)
            .taken(20)
            .event(22, TOGETHER_LEFT)
            .ask(20, BATTERY)
            .answer(30, LEVELS)
            .change(30, SUBSCRIBE)
            .taken(40)
            .event(42, TOGETHER_LEFT)
            .ask(40, FIRMWARE)
            .answer(50, VERSION)
            .ask(50, MODE)
            .answer(60, MODE_OFF)
            .ask(60, LEVEL)
            .answer(70, LEVEL_3)
            .ask(70, CURVE)
            .answer(80, NEUTRAL)
            .switches(80)
            .extras(83)
    }

    /// The settings with a few values, 1 ms each, as a scan of a real one found them.
    // provenance: observed, Kindleshard jabra-protocol-notes.md L407 (cb19218), firmware 4.6.0, read 2026-12-28.
    fn extras(self, at: u32) -> Self {
        (at..)
            .zip([
                ("13 76", "13 76 01"),
                ("13 f0", "13 f0 00"),
                ("13 bf", "13 bf 03 00 01 02"),
                ("13 7c", "13 7c 00 00"),
                ("13 15", "13 15 00"),
                ("13 f1", "13 f1 01"),
                ("13 91", "13 91 01 00"),
                ("13 8f", "13 8f 00 00"),
                ("13 1e", "13 1e 00"),
                ("13 90", "13 90 06"),
                ("13 3a", "13 3a 01"),
            ])
            .fold(self, |script, (at, (question, answer))| {
                script
                    .ask(at, question)
                    .answer(at.checked_add(1).unwrap(), answer)
            })
    }

    /// The settings that `name` has beside the noise mode and the equalizer, 1 ms each, in the order the session asks. The answers are
    /// made up from the values in PairFree docs/jabra/SETTINGS.md (67877f4).
    fn rest_of(self, name: &str, at: u32) -> Self {
        let model = model_by_name(name).unwrap();
        let switches = model.switches().iter().map(|switch| match switch {
            Switch::InEarDetection => ("13 92", "13 92 01"),
            Switch::AutoPause => ("13 8e", "13 8e 00 00"),
            Switch::ReduceWind => ("13 ef 00", "13 ef 00 01"),
        });
        let answers = [
            ("13 bf", "13 bf 03 00 01 02"),
            ("13 83", "13 83 01"),
            ("13 3a", "13 3a 01"),
            ("13 7c", "13 7c 00 00"),
            ("13 15", "13 15 00"),
            ("13 1e", "13 1e 00"),
            ("13 90", "13 90 06"),
            ("13 91", "13 91 01 00"),
            ("13 8f", "13 8f 00 00"),
            ("13 3f", "13 3f ff"),
            ("13 39", "13 39 01"),
            ("13 13", "13 13 00 01"),
            ("13 76", "13 76 01 01"),
            ("13 81", "13 81 02"),
            ("13 77", "13 77 00"),
        ];
        let extras = model.extras().iter().map(|extra| {
            let asked = extra.question();
            let asked: Vec<_> = asked.iter().map(|b| format!("13 {b:02x}")).collect();
            *answers.iter().find(|(q, _)| *q == asked[0]).unwrap()
        });
        (at..)
            .zip(switches.chain(extras))
            .fold(self, |script, (at, (question, answer))| {
                script
                    .ask(at, question)
                    .answer(at.checked_add(1).unwrap(), answer)
            })
    }

    /// The three on/off settings, asked in 3 ms: in-ear detection on, no pause, wind noise reduced.
    fn switches(self, at: u32) -> Self {
        let after = |ms: u32| at.checked_add(ms).unwrap();
        self.ask(at, "13 92")
            .answer(after(1), "13 92 01")
            .ask(after(1), "13 8e")
            .answer(after(2), "13 8e 00 00")
            .ask(after(2), "13 ef 00")
            .answer(after(3), "13 ef 00 01")
    }
}

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to `name`, which follows `script`; returns 100 ms after the link opened.
async fn connect(name: &str, script: Script) -> Device {
    let text = format!(
        "# provenance: derived-doc\n# model: {name}\n{}",
        script.lines
    );
    let device = PairedDevice {
        addr: ADDR,
        name: Some(name.to_owned()),
        modalias: None,
        uuids: vec![SPP_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let profile = LinkProfile::Rfcomm { service: SPP_UUID };
    let link = transport.open(ADDR, profile).await.unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap())
    }));
    let model = model_by_name(name).unwrap();
    let mut seed =
        DeviceSnapshot::not_connected(DeviceId::from_bytes([7; 16]), None, Some(model.name), None);
    jabra_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_jabra(link, clock, model, state_tx, rx));
    sleep(Duration::from_millis(100)).await;
    Device {
        transport,
        state,
        commands,
    }
}

impl Device {
    async fn set(&self, setting: Setting) -> Outcome {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn readings(&self) -> JabraReadings {
        self.state.borrow().jabra.clone().unwrap()
    }

    fn mode(&self) -> Option<WriteState<NoiseMode>> {
        self.readings().noise_mode.value().cloned()
    }

    /// Left, right, case.
    fn levels(&self) -> Vec<Option<u8>> {
        let state = self.state.borrow();
        let level =
            |p: &dc_core::PartReading<dc_core::Battery>| p.reading.value().map(|b| b.percent.get());
        state.battery.iter().map(level).collect()
    }

    /// Everything sent was expected, in this order.
    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

#[tokio::test(start_paused = true)]
async fn an_elite_8_active_is_read() {
    let e = connect(ELITE_8, Script::elite_8()).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.settings, SettingsSupport::CliOnly);
    assert_eq!(s.firmware.value().map(String::as_str), Some("4.6.0"));
    // The left earbud holds the link.
    assert_eq!(e.levels(), [Some(80), Some(85), Some(90)]);
    let r = e.readings();
    assert_eq!(
        r.noise_mode,
        Reading::Value {
            value: WriteState::Confirmed(NoiseMode::Off),
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(60)
            },
        }
    );
    assert_eq!(
        r.hear_through_level.value(),
        Some(&WriteState::Confirmed(level(3)))
    );
    assert_eq!(
        r.equalizer.value(),
        Some(&WriteState::Confirmed(Equalizer::Preset(EqPreset::Neutral)))
    );
    e.check();
}

// Kindleshard/unofficial-jabra-elite-8-active `jabra-protocol-notes.md` L255-L277 and L339-L346 (cb19218): what a real one answered, took and then
// answered again. `ef` has its slot byte in the question; the other two have none.
#[tokio::test(start_paused = true)]
async fn the_on_off_settings_of_an_elite_8_active_are_read_and_changed() {
    let script = Script::elite_8()
        .change(100, "13 8e 00 01")
        .taken(110)
        .ask(110, "13 8e")
        .answer(120, "13 8e 00 01")
        .change(120, "13 92 00")
        .taken(130)
        .ask(130, "13 92")
        .answer(140, "13 92 00")
        .change(140, "13 ef 00 00")
        .taken(150)
        .ask(150, "13 ef 00")
        .answer(160, "13 ef 00 00");
    let e = connect(ELITE_8, script).await;
    let on = |switch| e.readings().switch(switch).value().cloned();
    let shown = || Switch::ALL.map(on);
    let known = |values: [bool; 3]| values.map(|v| Some(WriteState::Confirmed(v)));
    assert_eq!(shown(), known([true, false, true]));
    let set = |switch, on| e.set(Setting::Jabra(JabraSetting::Switch(switch, on)));
    assert_eq!(set(Switch::AutoPause, true).await, CONFIRMED);
    assert_eq!(set(Switch::InEarDetection, false).await, CONFIRMED);
    assert_eq!(set(Switch::ReduceWind, false).await, CONFIRMED);
    assert_eq!(shown(), known([false, true, false]));
    e.check();
}

// provenance: observed, the vendor's app wrote each of these to a real one and it was read back: Kindleshard
// jabra-protocol-notes.md L274 and L347-L355 (cb19218). The order is ours.
#[tokio::test(start_paused = true)]
async fn the_settings_with_a_few_values_are_read_and_changed() {
    let script = Script::elite_8()
        .change(100, "13 7c 00 fd")
        .taken(110)
        .ask(110, "13 7c")
        .answer(120, "13 7c 00 fd")
        // Off keeps the level that was just reported.
        .change(120, "13 7c 01 fd")
        .taken(130)
        .ask(130, "13 7c")
        .answer(140, "13 7c 01 fd")
        .change(140, "13 90 0c")
        .taken(150)
        .ask(150, "13 90")
        .answer(160, "13 90 0c");
    let e = connect(ELITE_8, script).await;
    let shown = |extra| e.readings().extras[&extra].value().cloned();
    let known = |place| Some(WriteState::Confirmed(place));
    assert_eq!(
        model_by_name(ELITE_8)
            .unwrap()
            .extras()
            .iter()
            .map(|e| shown(*e))
            .collect::<Vec<_>>(),
        [0, 0, 0, 4, 0, 1, 0, 0, 0, 2, 0].map(known)
    );
    let set = |extra, place| e.set(Setting::Jabra(JabraSetting::Extra(extra, place)));
    assert_eq!(set(Extra::Sidetone, 3).await, CONFIRMED);
    assert_eq!(set(Extra::Sidetone, 0).await, CONFIRMED);
    assert_eq!(set(Extra::SleepTimer, 3).await, CONFIRMED);
    assert_eq!(shown(Extra::Sidetone), known(0));
    assert_eq!(
        set(Extra::SleepTimer, 5).await,
        Err(ApiError::InvalidValue { what: "setting" })
    );
    e.check();
}

const ELITE_85T: &str = "Jabra Elite 85t";
const EVOLVE2_55: &str = "Jabra Evolve2 55";

/// The questions to a model that is not asked for events, and its answers: no subscription, as the sources do not agree on one.
fn without_events(name: &str, product: &str, levels: &str) -> Script {
    Script::default()
        .ask(0, PRODUCT)
        .answer(10, product)
        .ask(10, BATTERY)
        .answer(20, levels)
        .ask(20, FIRMWARE)
        .answer(30, "02 03 05 32 2e 30 2e 30")
        .ask(30, MODE)
        .answer(40, MODE_OFF)
        .ask(40, CURVE)
        .answer(50, NEUTRAL)
        .rest_of(name, 50)
}

// provenance: derived-doc, read 2026-12-25. The mode bytes: JabraLibre README.md L93-L99 (0abedd6, a recording with a real Elite Active 75t) and hush
// docs/JABRA.md L32 (6c6eadd, a real Elite 85t), with BlueCaster jabra.rs L199-L209 (9907ae8) for both. The answers are synthetic: the 75t's battery
// record is the one of JabraLibre's README L119-L120, the other earbud's level is not shown, and no sides are known.
#[tokio::test(start_paused = true)]
async fn a_75t_and_an_85t_take_the_noise_mode() {
    for (name, product) in [(ELITE_75T, "02 11 cc 24"), (ELITE_85T, "02 11 cd 24")] {
        let script = without_events(name, product, "12 02 94 29 0e bf 01 15 00 64")
            .change(100, TO_ANC)
            .taken(110)
            .ask(110, MODE)
            .answer(120, MODE_ANC);
        let e = connect(name, script).await;
        assert_eq!(e.state.borrow().settings, SettingsSupport::CliOnly);
        assert_eq!(e.levels(), [None, None, Some(100)]);
        for side in &e.state.borrow().battery[..2] {
            assert!(matches!(side.reading, Reading::Unsupported { .. }));
        }
        assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Off)));
        let r = e.readings();
        assert!(matches!(r.hear_through_level, Reading::Unsupported { .. }));
        assert!(r.equalizer.value().is_some());
        assert_eq!(e.set(SET_ANC).await, CONFIRMED, "{name}");
        assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Anc)));
        e.check();
    }
}

// provenance: derived-doc, hush docs/JABRA.md L35-L36 and L48 (6c6eadd), read 2026-12-25: Jabra Sound+ 5.21.0, and a real Elite 85t, firmware 2.0.0, that
// took `7E` and its curve and gave them back. The answers are synthetic.
#[tokio::test(start_paused = true)]
async fn an_elite_85t_takes_a_preset() {
    let read = || without_events(ELITE_85T, "02 11 cd 24", "12 02 94 29 0e bf 01 15 00 64");
    let script = read()
        .change(100, EQ_ON)
        .taken(110)
        .change(110, TO_BASS)
        .taken(120)
        .ask(120, CURVE)
        .answer(130, BASS);
    let e = connect(ELITE_85T, script).await;
    assert_eq!(e.set(SET_BASS).await, CONFIRMED);
    e.check();
    let e = connect(ELITE_85T, read().change(100, EQ_ON).refused(110)).await;
    assert_eq!(e.set(SET_BASS).await, NOT_CONFIRMED);
    e.check();
}

// provenance: derived-doc, read 2026-12-25: Gadgetbridge JabraEvolve255Support.kt L147 (the battery: flags, level and two bytes) and L1033-L1041 (04 is on
// and 01 is off), a96c488, from recordings of the vendor's app with a real one. The answers are synthetic.
#[tokio::test(start_paused = true)]
async fn an_evolve2_55_switches_noise_cancelling_on_and_off() {
    let script = without_events(EVOLVE2_55, "02 11 f5 24", "12 02 04 4b 0e bf")
        .change(100, TO_ANC)
        .taken(110)
        .ask(110, MODE)
        .answer(120, MODE_ANC);
    let e = connect(EVOLVE2_55, script).await;
    assert_eq!(e.levels(), [Some(75)]);
    assert!(e.readings().equalizer.value().is_some());
    assert_eq!(e.set(SET_ANC).await, CONFIRMED);
    // its form has two modes
    let hear = Setting::Jabra(JabraSetting::NoiseMode(NoiseMode::HearThrough));
    assert!(matches!(
        e.set(hear).await,
        Err(ApiError::NotSupported { .. })
    ));
    e.check();
}

// provenance: derived-doc, hush docs/JABRA.md L33-L46 (6c6eadd), read 2026-12-25: a real Elite 10, firmware 4.6.0, whose level (0 to 4, 0 is the most) and
// pause (`8E`, a byte of 0, then the value) were set and read back. The answers are synthetic. Wind noise is in no form of this model.
#[tokio::test(start_paused = true)]
async fn an_elite_10_takes_the_level_and_the_pause() {
    let script = elite_10()
        .change(100, TO_LEVEL_4)
        .taken(110)
        .ask(110, LEVEL)
        .answer(120, LEVEL_4)
        .change(120, "13 8e 00 01")
        .taken(130)
        .ask(130, "13 8e")
        .answer(140, "13 8e 00 01");
    let e = connect(ELITE_10, script).await;
    // No link event came: the levels have no side.
    assert_eq!(e.levels(), [None, None, Some(90)]);
    assert_eq!(
        e.state.borrow().battery[0].reading,
        Reading::Error(ReadError::NotReported)
    );
    assert_eq!(
        e.readings().hear_through_level.value(),
        Some(&WriteState::Confirmed(level(3)))
    );
    let set = |switch, on| e.set(Setting::Jabra(JabraSetting::Switch(switch, on)));
    assert!(matches!(
        e.readings().reduce_wind,
        Reading::Unsupported { .. }
    ));
    assert!(matches!(
        set(Switch::ReduceWind, true).await,
        Err(ApiError::NotSupported { .. })
    ));
    let to_4 = Setting::Jabra(JabraSetting::HearThroughLevel(level(4)));
    assert_eq!(e.set(to_4).await, CONFIRMED);
    assert_eq!(set(Switch::AutoPause, true).await, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn another_product_is_asked_nothing_more() {
    let script = Script::default().ask(0, PRODUCT).answer(10, "02 11 46 2e");
    let e = connect(ELITE_8, script).await;
    sleep(Duration::from_secs(30)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.model, Some(FAMILY_LABEL));
    assert_eq!(s.settings, SettingsSupport::ReadingsOnly);
    assert!(
        matches!(&s.battery[0].reading, Reading::Unsupported { reason } if reason.contains("11846"))
    );
    assert!(matches!(s.link, LinkState::Connected { .. }));
    assert_eq!(
        e.set(SET_ANC).await,
        Err(ApiError::StateUnknown {
            feature: "noise control"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_product_id_ends_the_questions() {
    let e = connect(ELITE_8, Script::default().ask(0, PRODUCT).refused(10)).await;
    sleep(Duration::from_secs(30)).await;
    assert_eq!(e.state.borrow().model, Some(FAMILY_LABEL));
    e.check();
}

/// The system may open the earbuds' other serial port, where nothing answers this protocol.
#[tokio::test(start_paused = true)]
async fn a_silent_device_is_no_reply_and_stays_connected() {
    let e = connect(ELITE_8, Script::default().ask(0, PRODUCT)).await;
    sleep(Duration::from_secs(600)).await;
    let s = e.state.borrow().clone();
    assert_eq!(s.battery[0].reading, Reading::Error(ReadError::NoReply));
    assert_eq!(
        s.jabra.unwrap().noise_mode,
        Reading::Error(ReadError::NoReply)
    );
    assert!(matches!(s.link, LinkState::Connected { .. }));
    e.check();
}

/// `awaiting_first_read` holds while any first question is open, and again when a refresh gets the
/// answer that the start did not.
#[tokio::test(start_paused = true)]
async fn a_first_read_is_awaited_until_it_is_answered_or_given_up() {
    let awaiting = |e: &Device| e.state.borrow().awaiting_first_read;
    let e = connect(ELITE_8, Script::elite_8()).await;
    assert!(!awaiting(&e));
    e.check();

    let script = Script::default()
        .ask(0, PRODUCT)
        .ask(6000, PRODUCT)
        .answer(6010, "02 11 47 2e")
        .change(6010, SUBSCRIBE)
        .taken(6020)
        .ask(6020, BATTERY);
    let e = connect(ELITE_8, script).await;
    assert!(awaiting(&e));
    sleep(Duration::from_millis(5400)).await;
    assert!(!awaiting(&e));
    assert_eq!(e.readings().noise_mode, Reading::Error(ReadError::NoReply));
    sleep(Duration::from_millis(500)).await;
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(100)).await;
    assert!(awaiting(&e));
    assert_eq!(
        e.readings().noise_mode,
        Reading::Error(ReadError::NotReadYet)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_noise_mode_is_confirmed_by_reading_it_back() {
    let script = Script::elite_8()
        .change(100, TO_ANC)
        .taken(110)
        .ask(110, MODE)
        .answer(120, MODE_ANC);
    let e = connect(ELITE_8, script).await;
    assert_eq!(e.set(SET_ANC).await, CONFIRMED);
    assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Anc)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn the_hear_through_level_is_confirmed_by_reading_it_back() {
    let script = Script::elite_8()
        .change(100, TO_LEVEL_4)
        .taken(110)
        .ask(110, LEVEL)
        .answer(120, LEVEL_4);
    let e = connect(ELITE_8, script).await;
    let setting = Setting::Jabra(JabraSetting::HearThroughLevel(level(4)));
    assert_eq!(e.set(setting).await, CONFIRMED);
    assert_eq!(
        e.readings().hear_through_level.value(),
        Some(&WriteState::Confirmed(level(4)))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_preset_turns_the_equalizer_on_first() {
    let script = Script::elite_8()
        .change(100, EQ_ON)
        .taken(110)
        .change(110, TO_BASS)
        .taken(120)
        .ask(120, CURVE)
        .answer(130, BASS);
    let e = connect(ELITE_8, script).await;
    assert_eq!(e.set(SET_BASS).await, CONFIRMED);
    assert_eq!(
        e.readings().equalizer.value(),
        Some(&WriteState::Confirmed(Equalizer::Preset(
            EqPreset::BassBoost
        )))
    );
    e.check();
}

// synthetic: the captured write and answer of "Bass boost" with one more decibel in the last band
#[tokio::test(start_paused = true)]
async fn an_own_curve_is_written_whole_and_read_back() {
    let (to_own, own) = (
        TO_BASS.replace("59 10 00 00", "59 10 00 3c"),
        BASS.replace("59 10 00 00", "59 10 00 3c"),
    );
    let script = Script::elite_8()
        .change(100, EQ_ON)
        .taken(110)
        .change(110, &to_own)
        .taken(120)
        .ask(120, CURVE)
        .answer(130, &own);
    let e = connect(ELITE_8, script).await;
    let gains = [270, -118, 0, 0, 60];
    let curve = |gains| Setting::Jabra(JabraSetting::Curve(gains));
    assert_eq!(
        e.set(curve([0, 361, 0, 0, 0])).await,
        Err(ApiError::InvalidValue { what: "gain" })
    );
    assert_eq!(e.set(curve(gains)).await, CONFIRMED);
    assert_eq!(
        e.readings().equalizer.value(),
        Some(&WriteState::Confirmed(Equalizer::Custom(gains)))
    );
    e.check();
}

// derived-doc: PairFree 67877f4, docs/jabra/MODELS.md L63 (every product has the maker's own equalizer) and PROTOCOL.md L88-L97 (its setter
// keeps the bands and stays inside their highest gains, which this app compares before it shows a curve).
#[test]
fn every_model_with_a_session_takes_an_own_curve() {
    use crate::jabra::{JABRA_MODELS, JabraFeature, change_refused};
    for model in JABRA_MODELS {
        let takes = change_refused(model, JabraFeature::Curve).is_none();
        // The seven with Qualcomm's frames give their equalizer another way, which this app does not know well enough.
        assert_eq!(takes, !model.is_gaia(), "{}", model.name);
    }
}

// derived-doc: PairFree 67877f4, docs/jabra/SETTINGS.md L241-L256 (the form of the Elite 65t) and PROTOCOL.md L197-L199 (the codes it
// leaves blank). The answers are synthetic; nobody is known to have tried a change on one.
#[tokio::test(start_paused = true)]
async fn an_elite_65t_has_no_noise_mode_and_keeps_what_hear_through_does_with_the_music() {
    const NAME: &str = "Jabra Elite 65t";
    let script = Script::default()
        .ask(0, PRODUCT)
        .answer(10, "02 11 7e 24")
        .ask(10, BATTERY)
        .answer(20, "12 02 94 29 0e bf 01 15 00 64")
        .ask(20, FIRMWARE)
        .answer(30, "02 03 05 32 2e 30 2e 30")
        .ask(30, CURVE)
        // ours: other centres than the five bands we know
        .answer(
            40,
            "13 7d 05 00 00 1e 00 b5 00 00 06 c2 18 02 ee 00 00 06 76 18 0b b8 00 00 06 29 18 2e e0 00 00 06 3d 28 59 10 00 00 08 28",
        )
        .rest_of(NAME, 40)
        .change(100, "13 76 00 01")
        .taken(110)
        .ask(110, "13 76")
        .answer(120, "13 76 00 01")
        .change(120, "13 83 00")
        .taken(130)
        .ask(130, "13 83")
        .answer(140, "13 83 00");
    let e = connect(NAME, script).await;
    let r = e.readings();
    for unsupported in [
        matches!(r.noise_mode, Reading::Unsupported { .. }),
        matches!(r.equalizer, Reading::Unsupported { .. }),
    ] {
        assert!(unsupported);
    }
    for refused in [SET_ANC, SET_BASS] {
        assert!(e.set(refused).await.is_err());
    }
    let place = |extra| e.readings().extras[&extra].value().cloned();
    assert_eq!(
        place(Extra::OlderHearThrough),
        Some(WriteState::Confirmed(2))
    );
    assert_eq!(
        place(Extra::SixHearThroughLevels),
        Some(WriteState::Confirmed(4))
    );
    let set = |extra, place| e.set(Setting::Jabra(JabraSetting::Extra(extra, place)));
    assert_eq!(set(Extra::OlderHearThrough, 0).await, CONFIRMED);
    assert_eq!(set(Extra::PauseWhenApart, 1).await, CONFIRMED);
    // another list for the same byte is not this model's
    assert!(matches!(
        set(Extra::Sidetone, 1).await,
        Err(ApiError::NotSupported { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_first_step_stops_the_preset() {
    let script = Script::elite_8().change(100, EQ_ON).refused(110);
    let e = connect(ELITE_8, script).await;
    assert_eq!(e.set(SET_BASS).await, NOT_CONFIRMED);
    sleep(Duration::from_secs(30)).await;
    e.check();
}

/// The first 70 ms of an Elite 10 link, with no equalizer gains.
fn elite_10() -> Script {
    Script::default()
        .ask(0, PRODUCT)
        .answer(10, "02 11 46 2e")
        .change(10, SUBSCRIBE)
        .taken(20)
        .ask(20, BATTERY)
        .answer(30, LEVELS)
        .change(30, SUBSCRIBE)
        .taken(40)
        .ask(40, FIRMWARE)
        .answer(50, VERSION)
        .ask(50, MODE)
        .answer(60, MODE_OFF)
        .ask(60, LEVEL)
        .answer(65, LEVEL_3)
        .ask(65, CURVE)
        .answer(70, NEUTRAL)
        .rest_of(ELITE_10, 70)
}

// provenance: derived-doc, undone37/EarCtl src/jabra.rs (8ea6751), read 2026-12-22: a real Elite 10
// took the curve without `7E`. That it may refuse `7E` is our doubt, not something seen.
#[tokio::test(start_paused = true)]
async fn an_elite_10_that_refuses_the_equalizer_switch_is_still_sent_the_curve() {
    let sent = elite_10()
        .change(100, EQ_ON)
        .refused(110)
        .change(110, TO_BASS)
        .taken(120)
        .ask(120, CURVE);
    let e = connect(ELITE_10, sent.clone().answer(130, BASS)).await;
    assert_eq!(e.set(SET_BASS).await, CONFIRMED);
    e.check();

    // rule H5: the curve that is read back decides.
    let mut kept = sent.answer(130, NEUTRAL);
    for at in [1130, 2140, 3150, 4160] {
        kept = kept.ask(at, CURVE).answer(at + 10, NEUTRAL);
    }
    let e = connect(ELITE_10, kept).await;
    assert_eq!(e.set(SET_BASS).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_elite_10_that_refuses_the_curve_or_says_nothing_is_sent_nothing_more() {
    for script in [
        elite_10()
            .change(100, EQ_ON)
            .refused(110)
            .change(110, TO_BASS)
            .refused(120),
        elite_10().change(100, EQ_ON),
    ] {
        let e = connect(ELITE_10, script).await;
        assert_eq!(e.set(SET_BASS).await, NOT_CONFIRMED);
        sleep(Duration::from_secs(30)).await;
        e.check();
    }
}

// rule H5: a device that only acknowledges
#[tokio::test(start_paused = true)]
async fn an_acknowledgement_confirms_nothing() {
    let script = Script::elite_8()
        .change(100, TO_ANC)
        .taken(110)
        .ask(110, MODE);
    let e = connect(ELITE_8, script).await;
    assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
    // The change is not sent again.
    sleep(Duration::from_secs(30)).await;
    assert_eq!(
        e.mode(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Anc,
            last_confirmed: NoiseMode::Off
        })
    );
    e.check();
}

// rule H5: a device that answers late, and one that resends an old message
#[tokio::test(start_paused = true)]
async fn an_answer_to_an_earlier_question_confirms_nothing() {
    // The noise mode question of the start had number 6.
    let script = Script::elite_8()
        .change(100, TO_ANC)
        .taken(110)
        .ask(110, MODE)
        .answer_to(115, 6, MODE_ANC)
        .answer(400, MODE_ANC);
    let e = connect(ELITE_8, script).await;
    let (outcome, ()) = tokio::join!(e.set(SET_ANC), async {
        sleep(Duration::from_millis(100)).await;
        assert!(matches!(e.mode(), Some(WriteState::Pending { .. })));
    });
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

// rule H5: a device that sends updates nobody asked for. The event still carries the old mode
// (JabraLibre `README.md` L105-L107).
#[tokio::test(start_paused = true)]
async fn an_old_value_asks_again_and_an_event_confirms_nothing() {
    let script = Script::elite_8()
        .change(100, TO_ANC)
        .taken(110)
        .event(112, "0d 4c 09 01 04")
        .ask(110, MODE)
        .answer(120, MODE_OFF)
        .ask(1120, MODE)
        .answer(1130, MODE_ANC)
        // The event asks for every setting once the change is done.
        .ask(1312, MODE)
        .answer(1320, MODE_ANC)
        .ask(1320, LEVEL)
        .answer(1330, LEVEL_3)
        .ask(1330, CURVE)
        .answer(1340, NEUTRAL)
        .switches(1340)
        .extras(1343);
    let e = connect(ELITE_8, script).await;
    let (outcome, ()) = tokio::join!(e.set(SET_ANC), async {
        sleep(Duration::from_millis(500)).await;
        assert!(matches!(e.mode(), Some(WriteState::Pending { .. })));
    });
    assert_eq!(outcome, CONFIRMED);
    sleep(Duration::from_secs(5)).await;
    assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Anc)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_device_that_keeps_the_old_value_says_so() {
    let mut script = Script::elite_8().change(100, TO_ANC).taken(110);
    for i in 0..5 {
        script = script
            .ask(110 + i * 1010, MODE)
            .answer(120 + i * 1010, MODE_OFF);
    }
    let e = connect(ELITE_8, script).await;
    assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
    assert_eq!(
        e.mode(),
        Some(WriteState::NotConfirmed {
            requested: NoiseMode::Anc,
            last_confirmed: NoiseMode::Off
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_refused_or_unanswered_change_is_not_confirmed() {
    for script in [
        Script::elite_8().change(100, TO_ANC).refused(110),
        Script::elite_8().change(100, TO_ANC),
    ] {
        let e = connect(ELITE_8, script).await;
        assert_eq!(e.set(SET_ANC).await, NOT_CONFIRMED);
        sleep(Duration::from_secs(30)).await;
        assert!(matches!(e.mode(), Some(WriteState::NotConfirmed { .. })));
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn one_change_at_a_time_and_only_our_own() {
    let e = connect(ELITE_8, Script::elite_8().change(100, TO_ANC)).await;
    let (first, second) = tokio::join!(e.set(SET_ANC), async {
        sleep(Duration::from_millis(5)).await;
        e.set(SET_BASS).await
    });
    assert_eq!(
        (first, second),
        (NOT_CONFIRMED, Err(ApiError::WritePending))
    );
    assert_eq!(
        e.set(Setting::Dsee(true)).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "Sony headphone settings",
            model: ELITE_8,
        })
    );
    e.check();
}

// JabraLibre `README.md` L105-L107: the mode is asked for 600 ms after its event.
#[tokio::test(start_paused = true)]
async fn a_mode_changed_on_the_earbuds_is_read_a_moment_later() {
    let script = Script::elite_8()
        .event(200, MODE_CHANGED)
        .ask(800, MODE)
        .answer(810, MODE_ANC)
        .ask(810, LEVEL)
        .answer(820, LEVEL_3)
        .ask(820, CURVE)
        .answer(830, NEUTRAL)
        .switches(830)
        .extras(833);
    let e = connect(ELITE_8, script).await;
    sleep(Duration::from_millis(650)).await;
    assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Off)));
    sleep(Duration::from_millis(200)).await;
    assert_eq!(e.mode(), Some(WriteState::Confirmed(NoiseMode::Anc)));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_battery_event_is_live() {
    let report = "12 02 80 4b 00 00 02 15 00 5a 05 00 64";
    let script = Script::elite_8()
        .event(200, report)
        .change(200, SUBSCRIBE)
        .taken(210)
        .event(220, TOGETHER_LEFT)
        // The same report again asks nothing.
        .event(230, report);
    let e = connect(ELITE_8, script).await;
    // No link event followed yet.
    sleep(Duration::from_millis(115)).await;
    assert_eq!(e.levels(), [None, None, Some(90)]);
    sleep(Duration::from_millis(85)).await;
    assert_eq!(e.levels(), [Some(75), Some(100), Some(90)]);
    assert!(matches!(
        e.state.borrow().battery[0].reading,
        Reading::Value {
            freshness: Freshness::Live { .. },
            ..
        }
    ));
    e.check();
}

/// The first level is the holder's, so it changes sides with the link.
#[tokio::test(start_paused = true)]
async fn the_levels_follow_the_earbud_that_holds_the_link() {
    let script = Script::elite_8()
        .event(200, TOGETHER_RIGHT)
        .ask(200, BATTERY)
        .answer(300, LEVELS)
        .change(300, SUBSCRIBE)
        .taken(310)
        .event(312, TOGETHER_RIGHT)
        .event(400, RIGHT_ALONE)
        .ask(400, BATTERY)
        .answer(410, LEVELS)
        .change(410, SUBSCRIBE)
        .taken(420)
        .event(422, RIGHT_ALONE);
    let e = connect(ELITE_8, script).await;
    sleep(Duration::from_millis(150)).await;
    // The levels held belong to the old link; the case keeps its own.
    assert_eq!(e.levels(), [None, None, Some(90)]);
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.levels(), [Some(85), Some(80), Some(90)]);
    // The left earbud is away: its level is an old one.
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.levels(), [None, Some(80), Some(90)]);
    e.check();
}

/// Kindleshard `jabra-protocol-notes.md` L227: the report swaps when the other earbud takes the
/// link, so it can come before the event that says so.
#[tokio::test(start_paused = true)]
async fn a_report_before_its_link_event_is_never_on_the_wrong_side() {
    let swapped = "12 02 80 55 00 00 02 15 00 5a 05 00 50";
    let script = Script::elite_8()
        .event(200, swapped)
        .change(200, SUBSCRIBE)
        .taken(210)
        .event(220, TOGETHER_RIGHT)
        .ask(220, BATTERY)
        .answer(230, swapped)
        .change(230, SUBSCRIBE)
        .taken(240)
        .event(250, TOGETHER_RIGHT);
    let mut e = connect(ELITE_8, script).await;
    let right = [Some(80), Some(85), Some(90)];
    assert_eq!(e.levels(), right);
    e.state.mark_unchanged();
    let mut unknown = false;
    // Every state on the way has the right sides or none.
    while tokio::time::timeout(Duration::from_secs(1), e.state.changed())
        .await
        .is_ok()
    {
        let levels = e.levels();
        unknown |= levels == [None, None, Some(90)];
        assert!(
            levels == right || levels == [None, None, Some(90)],
            "{levels:?}"
        );
    }
    assert!(unknown);
    assert_eq!(e.levels(), right);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn when_the_link_ends_nothing_stays_current_or_waiting() {
    let mut e = connect(ELITE_8, Script::elite_8().change(100, TO_ANC)).await;
    let (outcome, ()) = tokio::join!(e.set(SET_ANC), async {
        sleep(Duration::from_millis(50)).await;
        e.transport.set_connected(false);
    });
    assert_eq!(outcome, NOT_CONFIRMED);
    let s = e
        .state
        .wait_for(|s| matches!(s.link, LinkState::Lost { .. }))
        .await
        .unwrap()
        .clone();
    let stale = |f: &Freshness| matches!(f, Freshness::Stale { .. });
    let mode = s.jabra.unwrap().noise_mode;
    assert!(matches!(&mode, Reading::Value { freshness, .. } if stale(freshness)));
    for part in &s.battery {
        assert!(matches!(&part.reading, Reading::Value { freshness, .. } if stale(freshness)));
    }
}

/// `dcx` reads the app's snapshots and sends it settings over the local connection, as JSON.
#[tokio::test(start_paused = true)]
async fn a_snapshot_and_its_settings_survive_json() {
    let e = connect(ELITE_8, Script::elite_8()).await;
    let s = e.state.borrow().clone();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<DeviceSnapshot>(&json).unwrap(), s);
    let level = Setting::Jabra(JabraSetting::HearThroughLevel(level(4)));
    for setting in [SET_ANC, SET_BASS, level] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(serde_json::from_str::<Setting>(&json).unwrap(), setting);
    }
    e.check();
}
