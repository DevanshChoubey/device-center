//! Edifier session tests for models with an entry of their own, replayed in lockstep: a request that
//! is missing, repeated or not expected closes the link and fails the test. Once the replay is
//! empty, any request at all does.
//!
//! derived-doc: the frames are those of real devices in mEDIFIER
//! `doc/KnownCommands/W820NB_Double_Gold.txt` (10056b5), edifier-fit900nb
//! `docs/fit900nb-protocol.md` (259d49b) and `HyperEars` `docs/edifier-bes-protocol.md` (4b5ab1a),
//! or have their layout with values of ours (their sums computed). The times are ours.

use std::fmt::Write as _;
use std::sync::Arc;

use dc_core::{DeviceId, Timestamp};
use dc_protocol::edifier::catalog::by_name;
use dc_protocol::edifier::messages::{EqPreset, NoiseMode, SoundMode};
use dc_protocol::edifier::models::EDIFIER_UUID;
use dc_transport::{BtAddr, LinkProfile, PairedDevice, RecordedTransport, Transport, parse};
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::*;
use crate::edifier::Ldac;
use crate::saved_curves::Curves;
use crate::session::COMMAND_CAPACITY;
use dc_protocol::edifier::touch;

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

const NOISE_OFF: Setting = Setting::Edifier(EdifierSetting::NoiseControl(NoiseMode::Off));
const AMBIENT: Setting = Setting::Edifier(EdifierSetting::NoiseControl(NoiseMode::Ambient));
const GAME: Setting = Setting::Edifier(EdifierSetting::SoundMode(SoundMode::Game));
const SPATIAL: Setting = Setting::Edifier(EdifierSetting::SoundMode(SoundMode::Spatial));
const ROCK: Setting = Setting::Edifier(EdifierSetting::Equalizer(EqPreset::Rock));

/// The W820NB Double Gold at connect: L172-L195 of the capture, 77%, firmware 3.0.2, ambient level
/// 0 with noise control off, the classic preset and LDAC up to 48 kHz.
const DOUBLE_GOLD: &[(u32, &str)] = &[
    (0, "out aa 01 c6 21 8a"),
    (50, "in bb 04 c6 03 00 02 21 a3"),
    (350, "out aa 01 d0 21 94"),
    (400, "in bb 02 d0 4d 21 f3"),
    (700, "out aa 01 cc 21 90"),
    (750, "in bb 03 cc 01 06 21 aa"),
    (1050, "out aa 01 08 20 cc"),
    (1100, "in bb 02 08 00 20 de"),
    (1400, "out aa 01 d5 21 99"),
    (1450, "in bb 02 d5 00 21 ab"),
    (1750, "out aa 01 48 21 0c"),
    (1800, "in bb 02 48 01 21 1f"),
];

/// The `Fit900NB` at connect: L219-L236 of the capture, and the equalizer question of `QuietFlow`
/// `docs/protocol-fit900nb.md` L54-L56 (f861e06), answered with classic.
const FIT900: &[(u32, &str)] = &[
    (0, "out aa ec c6 00 00 5c"),
    (50, "in bb ec c6 00 03 01 00 01 72"),
    (350, "out aa ec d0 00 00 66"),
    (400, "in bb ec d0 00 01 60 d8"),
    (700, "out aa ec cc 00 00 62"),
    (750, "in bb ec cc 00 03 10 01 06 8d"),
    (1050, "out aa ec 08 00 00 9e"),
    (1100, "in bb ec 08 00 02 00 06 b7"),
    (1400, "out aa ec d5 00 00 6b"),
    (1450, "in bb ec d5 00 01 00 7d"),
];

struct Device {
    transport: RecordedTransport,
    state: watch::Receiver<DeviceSnapshot>,
    commands: mpsc::Sender<SessionCommand>,
}

/// Connects to a `model` that says what `lines` replay, and waits 3 s: every question is asked.
async fn connect(model: &str, lines: &[&[(u32, &str)]]) -> Device {
    connect_keeping(model, lines, Curves::default()).await
}

/// [`connect`] with the folder where old actions are kept.
async fn connect_keeping(model: &str, lines: &[&[(u32, &str)]], kept: Curves) -> Device {
    connect_at(model, lines, kept, 7, 0).await
}

/// [`connect_keeping`] for the device with the id byte `id`, whose clock starts `from` milliseconds after 1970.
async fn connect_at(
    model: &str,
    lines: &[&[(u32, &str)]],
    kept: Curves,
    id: u8,
    from: i64,
) -> Device {
    let model = by_name(Some(model)).unwrap();
    let mut text = "# provenance: derived-doc\n".to_owned();
    for (at, frame) in lines.iter().copied().flatten() {
        writeln!(text, "{at} {frame}").unwrap();
    }
    let device = PairedDevice {
        addr: ADDR,
        name: Some(model.name.to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(&text).unwrap());
    let service = EDIFIER_UUID;
    let link = transport
        .open(ADDR, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    let start = Instant::now();
    let clock = Clock::from_source(Arc::new(move || {
        Timestamp::from_millis(
            from.saturating_add(i64::try_from(start.elapsed().as_millis()).unwrap()),
        )
    }));
    let mut seed = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([id; 16]),
        None,
        Some(model.name),
        model.class,
    );
    edifier_model_unreadable(&mut seed, model, &ReadError::NotConnected);
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_edifier_model(link, model, clock, state_tx, rx, kept));
    sleep(Duration::from_millis(3000)).await;
    Device {
        transport,
        state,
        commands,
    }
}

impl Device {
    async fn set(&self, setting: Setting) -> Result<WriteOutcome, ApiError> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(SessionCommand::Set(setting, tx))
            .await
            .unwrap();
        rx.await.unwrap()
    }

    fn readings(&self) -> EdifierReadings {
        self.state.borrow().edifier.clone().unwrap()
    }

    /// The one battery, in percent.
    fn percent(&self) -> Option<u8> {
        let state = self.state.borrow();
        assert_eq!(state.battery.len(), 1);
        assert_eq!(state.battery[0].part, Part::Single);
        state.battery[0].reading.value().map(|b| b.percent.get())
    }

    fn check(&self) {
        assert_eq!(self.transport.mismatches(), Vec::<String>::new());
    }
}

fn confirmed<T: Clone>(reading: &Reading<WriteState<T>>) -> Option<T> {
    match reading.value() {
        Some(WriteState::Confirmed(value)) => Some(value.clone()),
        Some(WriteState::Pending { .. } | WriteState::NotConfirmed { .. }) | None => None,
    }
}

#[tokio::test(start_paused = true)]
async fn version_1_headphones_are_read_and_every_setting_confirmed_by_reading_it_back() {
    // The changes and their answers: L7-L8, L102-L103 and L124-L127 of the capture.
    let e = connect(
        "W820NB Double Gold",
        &[
            DOUBLE_GOLD,
            &[
                (3000, "out aa 02 c1 03 21 89"),
                (3050, "in bb 03 c1 03 06 21 a1"),
                (3050, "out aa 01 cc 21 90"),
                (3100, "in bb 03 cc 03 06 21 ac"),
                (3100, "out aa 02 09 01 20 cf"),
                (3150, "in bb 02 09 01 20 e0"),
                (3150, "out aa 01 08 20 cc"),
                (3200, "in bb 02 08 01 20 df"),
                (3200, "out aa 02 c4 03 21 8c"),
                (3250, "in cc 02 c4 03 21 ae"),
                (3250, "out aa 01 d5 21 99"),
                (3300, "in bb 02 d5 03 21 ae"),
            ],
        ],
    )
    .await;
    assert_eq!(e.percent(), Some(77));
    assert_eq!(
        e.state.borrow().firmware.value().map(String::as_str),
        Some("3.0.2")
    );
    let r = e.readings();
    assert_eq!(confirmed(&r.noise_control), Some(NoiseMode::Off));
    assert_eq!(confirmed(&r.sound_mode), Some(SoundMode::Music));
    assert_eq!(confirmed(&r.equalizer), Some(EqPreset::Classic));
    assert_eq!(r.ldac.value(), Some(&Ldac::Khz48));

    for setting in [AMBIENT, GAME, ROCK] {
        assert_eq!(e.set(setting).await, Ok(WriteOutcome::Confirmed));
    }
    let r = e.readings();
    assert_eq!(confirmed(&r.noise_control), Some(NoiseMode::Ambient));
    assert_eq!(confirmed(&r.sound_mode), Some(SoundMode::Game));
    assert_eq!(confirmed(&r.equalizer), Some(EqPreset::Rock));
    e.check();
}

// The capture's L246-L250: the answer to the change, a report nobody asked for, then the read-back.
#[tokio::test(start_paused = true)]
async fn a_sound_mode_is_confirmed_by_the_read_back_and_not_by_the_answer() {
    let change = [
        (3000, "out aa ec 09 00 01 02 a2"),
        (3050, "in bb ec 09 00 01 02 b3"),
        (3050, "in cc ec c4 00 01 ff 7c"),
        (3050, "out aa ec 08 00 00 9e"),
    ];
    let taken: &[_] = &[(3100, "in bb ec 08 00 02 02 06 b9")];
    let refused: &[_] = &[(3100, "in bb ec 08 00 02 00 06 b7")];
    // The device's own mode is shown with the change that was not made (`WriteState::observe`).
    let kept = WriteState::NotConfirmed {
        requested: SoundMode::Spatial,
        last_confirmed: SoundMode::Music,
    };
    for (reply, outcome, state) in [
        (
            taken,
            WriteOutcome::Confirmed,
            WriteState::Confirmed(SoundMode::Spatial),
        ),
        (refused, WriteOutcome::NotConfirmed, kept),
    ] {
        let e = connect("Fit900NB", &[FIT900, &change, reply]).await;
        assert_eq!(e.percent(), Some(96));
        let r = e.readings();
        assert_eq!(confirmed(&r.noise_control), Some(NoiseMode::Deep));
        assert_eq!(confirmed(&r.sound_mode), Some(SoundMode::Music));
        assert_eq!(confirmed(&r.equalizer), Some(EqPreset::Classic));
        assert_eq!(e.set(SPATIAL).await, Ok(outcome));
        assert_eq!(e.readings().sound_mode.value(), Some(&state));
        e.check();
    }
}

// In game mode the Fit900NB says `FF` for the equalizer (QuietFlow L55): not one of its presets, so
// an error and never a preset.
#[tokio::test(start_paused = true)]
async fn an_equalizer_is_changed_and_read_back_and_no_preset_is_no_value() {
    let e = connect(
        "Fit900NB",
        &[
            FIT900,
            &[
                (3000, "out aa ec c4 00 01 03 5e"),
                (3050, "in bb ec c4 00 01 03 6f"),
                (3050, "out aa ec d5 00 00 6b"),
                (3100, "in bb ec d5 00 01 03 80"),
                (3200, "in bb ec d5 00 01 ff 7c"),
            ],
        ],
    )
    .await;
    assert_eq!(e.set(ROCK).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(confirmed(&e.readings().equalizer), Some(EqPreset::Rock));
    sleep(Duration::from_millis(500)).await;
    assert_eq!(confirmed(&e.readings().equalizer), None);
    e.check();
}

// The scenes of the W830NB (EncoDeck 8ee8018, EdifierSettings.cs L182-L186), scrambled with A5.
#[tokio::test(start_paused = true)]
async fn the_scene_of_a_w830nb_is_changed_and_read_back() {
    let e = connect(
        "W830NB",
        &[&[
            (0, "out aa ec d0 00 00 66"),
            (50, "in bb ec d0 00 01 f5 6d"),
            (350, "out aa ec cc 00 00 62"),
            (400, "in bb ec cc 00 03 be a3 a3 7a"),
            (700, "out aa ec 08 00 00 9e"),
            (750, "in bb ec 08 00 02 a5 a3 f9"),
            (3000, "out aa ec 09 00 01 a4 44"),
            (3050, "in bb ec 09 00 01 a4 55"),
            (3050, "out aa ec 08 00 00 9e"),
            (3100, "in bb ec 08 00 02 a4 a3 f8"),
        ]],
    )
    .await;
    assert_eq!(e.set(GAME).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(confirmed(&e.readings().sound_mode), Some(SoundMode::Game));
    e.check();
}

// The W830NB reports the ambient level too; what to send for ambient is not settled, so it is only
// read. Its firmware request is not known, so it is not asked.
#[tokio::test(start_paused = true)]
async fn a_mode_that_is_only_read_is_never_sent() {
    let e = connect(
        "W830NB",
        &[&[
            (0, "out aa ec d0 00 00 66"),
            (50, "in bb ec d0 00 01 f5 6d"),
            (350, "out aa ec cc 00 00 62"),
            (400, "in bb ec cc 00 03 be a3 a3 7a"),
            (700, "out aa ec 08 00 00 9e"),
            (750, "in bb ec 08 00 02 a5 a3 f9"),
        ]],
    )
    .await;
    assert_eq!(e.percent(), Some(80));
    assert_eq!(confirmed(&e.readings().noise_control), Some(NoiseMode::Off));
    assert!(matches!(
        e.state.borrow().firmware,
        Reading::Unsupported { .. }
    ));
    for (setting, feature) in [
        (AMBIENT, "changing noise control to this mode"),
        (ROCK, "equalizer"),
    ] {
        assert_eq!(
            e.set(setting).await,
            Err(ApiError::FeatureNotOnModel {
                feature,
                model: "W830NB"
            })
        );
    }
    e.check();
}

// `CC` makes a FitClip Ultra drop the link (EncoDeck EdifierProfiles.cs L86, 50f492e).
// derived-doc: the device state is HyperEars EdifierWireCodecTest.kt L74.
#[tokio::test(start_paused = true)]
async fn earbuds_without_noise_control_are_never_asked_about_it() {
    let e = connect(
        "FitClip Ultra",
        &[&[
            (0, "out aa ec f2 00 00 88"),
            (50, "in bb ec f2 00 06 a6 9c a3 e3 a4 b4 bf"),
            (350, "out aa ec 08 00 00 9e"),
            (400, "in bb ec 08 00 01 a4 54"),
        ]],
    )
    .await;
    let levels: Vec<_> = e
        .state
        .borrow()
        .battery
        .iter()
        .map(|p| p.reading.value().map(|b| b.percent.get()))
        .collect();
    assert_eq!(levels, [Some(57), Some(6), Some(70)]);
    let r = e.readings();
    assert!(matches!(r.noise_control, Reading::Unsupported { .. }));
    assert_eq!(confirmed(&r.sound_mode), Some(SoundMode::Game));
    assert_eq!(
        e.set(NOISE_OFF).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "noise control",
            model: "FitClip Ultra"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_unknown_byte_and_a_missing_answer_are_errors_not_values() {
    let mut lines = DOUBLE_GOLD.to_vec();
    lines.truncate(11);
    lines[7] = (1100, "in bb 02 08 02 20 e0"); // spatial sound is not known on this model
    let e = connect("W820NB Double Gold", &[&lines]).await;
    assert_eq!(
        e.readings().sound_mode,
        Reading::Error(ReadError::InvalidValue {
            what: "sound mode",
            raw: 2
        })
    );
    assert_eq!(e.readings().ldac, Reading::Error(ReadError::NotReadYet));
    // 5 s after the last of six questions.
    sleep(Duration::from_millis(4000)).await;
    assert_eq!(e.readings().ldac, Reading::Error(ReadError::NoReply));
    e.check();
}

// derived-doc: the layout is edifier-fit900nb L197, XOR-ed as an unknown model's is.
#[tokio::test(start_paused = true)]
async fn an_unknown_model_that_says_it_is_headphones_has_one_battery() {
    let text = "# provenance: derived-doc\n0 out aa ec c6 00 00 5c\n0 out aa ec f2 00 00 88\n\
                0 out aa ec cc 00 00 62\n50 in bb ec f2 00 06 a1 a5 a5 c5 a5 a5 99\n";
    let device = PairedDevice {
        addr: ADDR,
        name: Some("Pocket Phones".to_owned()),
        modalias: None,
        uuids: vec![EDIFIER_UUID],
        connected: true,
        identity_known: true,
    };
    let transport = RecordedTransport::new(device, parse(text).unwrap());
    let service = EDIFIER_UUID;
    let link = transport
        .open(ADDR, LinkProfile::Rfcomm { service })
        .await
        .unwrap();
    let seed = DeviceSnapshot::not_connected(DeviceId::from_bytes([7; 16]), None, None, None);
    let clock = Clock::from_source(Arc::new(|| Timestamp::from_millis(0)));
    let (state_tx, state) = watch::channel(seed);
    let (commands, rx) = mpsc::channel(COMMAND_CAPACITY);
    tokio::spawn(run_edifier(link, clock, state_tx, rx));
    sleep(Duration::from_millis(200)).await;
    let e = Device {
        transport,
        state,
        commands,
    };
    assert_eq!(e.percent(), Some(96));
    e.check();
}

// provenance: derived-doc: marcwgls/earbuds-tray-windows 858eefc docs/PROTOCOLS_EDIFIER.md: the batteries of
// real NeoBuds Pro 3 (L69-L77) and `CC 20 06` while Edifier's app showed off (L88), framed here as it says
// (XOR `A5`). Mode 1 is adaptive in Edifier's app (`guard::FROM_THE_APP`); that report is made here.
#[tokio::test(start_paused = true)]
async fn neobuds_pro_3_change_noise_control_in_their_own_group() {
    let start: &[_] = &[
        (0, "out aa ec f2 00 00 88"),
        (0, "out aa ec cc 00 00 62"),
        (50, "in bb ec f2 00 06 a6 eb f4 91 a7 b4 10"),
        (60, "in bb ec cc 00 02 85 a3 9d"),
        (3000, "out aa ec c1 00 02 85 a4 82"),
        (3050, "in bb ec cc 00 02 85 a4 9e"),
    ];
    let e = connect("NeoBuds Pro 3", &[start]).await;
    assert_eq!(confirmed(&e.readings().noise_control), Some(NoiseMode::Off));
    let to = |mode| Setting::Edifier(EdifierSetting::NoiseControl(mode));
    assert_eq!(
        e.set(to(NoiseMode::Adaptive)).await,
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(
        confirmed(&e.readings().noise_control),
        Some(NoiseMode::Adaptive)
    );
    assert!(e.set(to(NoiseMode::Light)).await.is_err());
    let note = e.state.borrow().settings_not_tried();
    assert!(note.is_some_and(|text| text.contains("noise control")));
    e.check();
}

// derived-doc: the frames have the layout of real devices' with values of ours; the groups are the app's
// (`dc_protocol::edifier::menus`).
#[tokio::test(start_paused = true)]
async fn a_listed_model_takes_the_modes_of_the_group_it_reports() {
    let e = connect(
        "X5 Lite",
        &[&[
            (0, "out aa ec c6 00 00 5c"),
            (50, "in bb ec c6 00 03 01 00 01 72"),
            (350, "out aa ec f2 00 00 88"),
            (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a"),
            (700, "out aa ec d8 00 00 6e"),
            (750, "in bb ec d8 00 01 05 85"),
            (1100, "out aa ec cc 00 00 62"),
            (1150, "in bb ec cc 00 02 05 02 7c"),
            (3000, "out aa ec c1 00 02 05 01 5f"),
            (3050, "in bb ec cc 00 02 05 01 7b"),
        ]],
    )
    .await;
    assert_eq!(
        confirmed(&e.readings().noise_control),
        Some(NoiseMode::Deep)
    );
    assert!(e.readings().noise_modes.contains(&NoiseMode::Off));
    assert_eq!(e.set(NOISE_OFF).await, Ok(WriteOutcome::Confirmed));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_group_the_app_has_no_menu_for_is_never_changed() {
    let e = connect(
        "X5 Lite",
        &[&[
            (0, "out aa ec c6 00 00 5c"),
            (50, "in bb ec c6 00 03 01 00 01 72"),
            (350, "out aa ec f2 00 00 88"),
            (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a"),
            (700, "out aa ec d8 00 00 6e"),
            (750, "in bb ec d8 00 01 05 85"),
            (1100, "out aa ec cc 00 00 62"),
            (1150, "in bb ec cc 00 02 63 01 d9"),
        ]],
    )
    .await;
    assert!(matches!(
        e.readings().noise_control,
        Reading::Unsupported { .. }
    ));
    assert!(e.set(NOISE_OFF).await.is_err());
    e.check();
}

// derived-doc: PairFree 67877f47 docs/edifier/PROTOCOL.md: the app asks `D8` on connect and takes the noise control group from
// the low four bits of its first byte. The frames are laid out as real devices' with values of ours.
#[tokio::test(start_paused = true)]
async fn a_listed_model_is_asked_about_noise_only_after_the_capability_answer_names_a_group() {
    let start = [
        (0, "out aa ec c6 00 00 5c"),
        (50, "in bb ec c6 00 03 01 00 01 72"),
        (350, "out aa ec f2 00 00 88"),
        (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a"),
        (700, "out aa ec d8 00 00 6e"),
    ];
    // No group: nothing about noise control is ever sent.
    let none = [(750, "in bb ec d8 00 01 00 80")];
    let e = connect("X5 Lite", &[&start, &none]).await;
    assert!(matches!(
        e.readings().noise_control,
        Reading::Unsupported { .. }
    ));
    assert!(e.set(NOISE_OFF).await.is_err());
    e.check();
    // No answer at all: the same.
    let e = connect("X5 Lite", &[&start]).await;
    assert!(e.set(NOISE_OFF).await.is_err());
    e.check();
}

/// A frame of a listed earbud, with the sum its bytes have.
fn made(way: &str, command: u8, payload: &[u8]) -> String {
    let head = if way == "out" { 0xAA } else { 0xBB };
    let len = u8::try_from(payload.len()).unwrap();
    let mut bytes = vec![head, 0xEC, command, 0, len];
    bytes.extend(payload);
    bytes.push(bytes.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b)));
    let mut line = way.to_owned();
    for byte in bytes {
        write!(line, " {byte:02x}").unwrap();
    }
    line
}

/// A listed model from its start until its taps and holds of `group` are read: `values` in the group's order.
fn touch_start(group: u8, values: &[u8]) -> Vec<(u32, String)> {
    let mut capability = [0_u8; 17];
    capability[16] = group;
    let mut lines = vec![
        (0, "out aa ec c6 00 00 5c".to_owned()),
        (50, "in bb ec c6 00 03 01 00 01 72".to_owned()),
        (350, "out aa ec f2 00 00 88".to_owned()),
        (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a".to_owned()),
        (700, "out aa ec d8 00 00 6e".to_owned()),
        (750, made("in", 0xD8, &capability)),
    ];
    let rows = touch::group(group).unwrap();
    for ((row, value), at) in rows.iter().zip(values).zip((1100_u32..).step_by(350)) {
        let gesture = row.gesture.wire();
        lines.push((at, made("out", 0xF0, &[gesture])));
        lines.push((at.wrapping_add(50), made("in", 0xF0, &[gesture, *value])));
    }
    lines
}

async fn touch_device(lines: &[(u32, String)]) -> Device {
    touch_keeping(lines, Curves::default()).await
}

/// [`touch_device`] with the folder where old actions are kept.
async fn touch_keeping(lines: &[(u32, String)], kept: Curves) -> Device {
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    connect_keeping("X5 Lite", &[&lines], kept).await
}

/// A folder for old actions, and the store that keeps them there.
fn store() -> (tempfile::TempDir, Curves) {
    let dir = tempfile::tempdir().unwrap();
    let kept = Curves::default();
    kept.keep_in(dir.path());
    (dir, kept)
}

/// The fresh read before a change: the gesture is asked, and says `value`.
fn fresh(at: u32, gesture: u8, value: u8) -> [(u32, String); 2] {
    [
        (at, made("out", 0xF0, &[gesture])),
        (at.wrapping_add(5), made("in", 0xF0, &[gesture, value])),
    ]
}

/// The change, its acknowledgement, and the read-back that says `value`.
fn change(at: u32, gesture: u8, action: u8, value: u8) -> [(u32, String); 4] {
    [
        (at, made("out", 0xF1, &[gesture, action])),
        (at.wrapping_add(10), made("in", 0xF1, &[gesture, action])),
        (at.wrapping_add(10), made("out", 0xF0, &[gesture])),
        (at.wrapping_add(60), made("in", 0xF0, &[gesture, value])),
    ]
}

fn before(e: &Device, gesture: Gesture) -> Option<TouchAction> {
    let readings = e.readings();
    readings.touch.iter().find(|t| t.gesture == gesture)?.before
}

fn taps(e: &Device, gesture: Gesture) -> Option<TouchAction> {
    let readings = e.readings();
    let one = readings.touch.iter().find(|t| t.gesture == gesture)?;
    confirmed(&one.reading)
}

const fn tap(gesture: Gesture, action: TouchAction) -> Setting {
    Setting::Edifier(EdifierSetting::Touch(gesture, action))
}

// derived-doc: PairFree 67877f47 docs/edifier/PROTOCOL.md L290 and `EdifierModeTables.TOUCH_CONTROL` group 1 (left double tap:
// 1 monitor, 2 play or pause, 3 previous, 4 volume up, 5 assistant). The frames are made in that layout; nobody is known to
// have tried them on a model.
#[tokio::test(start_paused = true)]
async fn a_tap_is_read_freshly_changed_read_back_and_can_be_put_back() {
    use Gesture::LeftDouble;
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    lines.extend(change(3010, 1, 3, 3));
    lines.extend(fresh(4000, 1, 3));
    lines.extend(change(4010, 1, 2, 2));
    let e = touch_keeping(&lines, kept).await;
    assert_eq!(taps(&e, LeftDouble), Some(TouchAction::PlayPause));
    assert_eq!(before(&e, LeftDouble), None);
    let to = tap(LeftDouble, TouchAction::PreviousTrack);
    assert_eq!(e.set(to).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(before(&e, LeftDouble), Some(TouchAction::PlayPause));
    sleep(Duration::from_millis(900)).await;
    let back = Setting::Edifier(EdifierSetting::PutBackTouch(LeftDouble));
    assert_eq!(e.set(back).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(taps(&e, LeftDouble), Some(TouchAction::PlayPause));
    // The earbuds show the old action again: nothing is left to put back.
    assert_eq!(before(&e, LeftDouble), None);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_when_the_old_action_cannot_be_kept() {
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    // A store without a folder keeps nothing.
    let e = touch_keeping(&lines, Curves::default()).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PreviousTrack);
    assert!(matches!(e.set(to).await, Err(ApiError::Refused { .. })));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_change_of_a_tap_that_is_only_acknowledged_or_says_the_old_action_is_not_confirmed() {
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    lines.extend(change(3010, 1, 3, 2));
    let e = touch_keeping(&lines, kept).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PreviousTrack);
    assert_eq!(e.set(to).await, Ok(WriteOutcome::NotConfirmed));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_fresh_read_that_differs_from_what_was_shown_decides() {
    // Already as asked: nothing is sent. Set to a list of its own meanwhile: nothing is sent either.
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 3));
    lines.extend(fresh(4000, 1, 9));
    let e = touch_keeping(&lines, kept).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PreviousTrack);
    assert_eq!(e.set(to).await, Ok(WriteOutcome::Confirmed));
    sleep(Duration::from_millis(900)).await;
    let again = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert!(matches!(e.set(again).await, Err(ApiError::Refused { .. })));
    assert!(matches!(
        e.readings().touch[0].reading,
        Reading::Error(ReadError::InvalidValue { raw: 9, .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_action_the_list_does_not_have_is_not_read_as_anything_and_not_replaced() {
    let e = touch_device(&touch_start(1, &[9, 3])).await;
    assert!(matches!(
        e.readings().touch[0].reading,
        Reading::Error(ReadError::InvalidValue { raw: 9, .. })
    ));
    let to = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert!(e.set(to).await.is_err());
    e.check();
}

// Review of 4171751, 2b: a read-back that cannot be read is shown as that, and the next change does not go over it.
#[tokio::test(start_paused = true)]
async fn an_unknown_read_back_ends_the_change_and_stops_the_next() {
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    lines.extend(change(3010, 1, 3, 9));
    let e = touch_keeping(&lines, kept).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PreviousTrack);
    assert_eq!(e.set(to).await, Ok(WriteOutcome::NotConfirmed));
    assert!(matches!(
        e.readings().touch[0].reading,
        Reading::Error(ReadError::InvalidValue { raw: 9, .. })
    ));
    let again = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert!(e.set(again).await.is_err());
    e.check();
}

// Review of 4171751, 3: an answer of another length is not the older value still.
#[tokio::test(start_paused = true)]
async fn an_answer_of_another_length_is_shown_as_unreadable() {
    for payload in [&[1][..], &[1, 3, 0, 0][..]] {
        let mut lines = touch_start(1, &[2, 3]);
        lines.push((2000, made("in", 0xF0, payload)));
        let e = touch_device(&lines).await;
        assert!(
            matches!(e.readings().touch[0].reading, Reading::Error(_)),
            "{payload:?}: {:?}",
            e.readings().touch[0].reading
        );
        e.check();
    }
}

// Group 8 can set a double tap of the left earbud to game mode (5), which the app fills from a list of its own: it is shown,
// and never replaced, as it could not be put back. Review of 4171751, 2a: also when a read-back is what said it.
#[tokio::test(start_paused = true)]
async fn an_action_with_a_list_of_its_own_is_shown_and_not_replaced() {
    let rows = touch::group(8).unwrap();
    let values: Vec<u8> = rows
        .iter()
        .map(|r| {
            if r.gesture == Gesture::LeftDouble {
                5
            } else {
                1
            }
        })
        .collect();
    let e = touch_device(&touch_start(8, &values)).await;
    assert_eq!(taps(&e, Gesture::LeftDouble), Some(TouchAction::GameMode));
    let to = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert!(matches!(e.set(to).await, Err(ApiError::Refused { .. })));
    e.check();
    // A read-back says game mode.
    let (_dir, kept) = store();
    let values: Vec<u8> = rows.iter().map(|_| 1).collect();
    let mut lines = touch_start(8, &values);
    lines.extend(fresh(3500, 1, 1));
    lines.extend(change(3510, 1, 2, 5));
    let e = touch_keeping(&lines, kept).await;
    sleep(Duration::from_millis(600)).await;
    let up = tap(Gesture::LeftDouble, TouchAction::VolumeUp);
    assert_eq!(e.set(up).await, Ok(WriteOutcome::NotConfirmed));
    let next = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert!(matches!(e.set(next).await, Err(ApiError::Refused { .. })));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_tap_told_on_its_own_or_late_as_before_is_taken_as_it_says() {
    // On its own: the change is confirmed without being asked for.
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    lines.extend([
        (3010, made("out", 0xF1, &[1, 3])),
        (3100, made("in", 0xF0, &[1, 3])),
    ]);
    let e = touch_keeping(&lines, kept).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PreviousTrack);
    assert_eq!(e.set(to).await, Ok(WriteOutcome::Confirmed));
    e.check();
    // An old answer after the change went out does not end the wait: the read-back does.
    let (_dir, kept) = store();
    let mut lines = touch_start(1, &[2, 3]);
    lines.extend(fresh(3000, 1, 2));
    lines.extend([
        (3010, made("out", 0xF1, &[1, 3])),
        (3015, made("in", 0xF0, &[1, 2])),
        (3020, made("in", 0xF1, &[1, 3])),
        (3020, made("out", 0xF0, &[1])),
        (3060, made("in", 0xF0, &[1, 3])),
    ]);
    let e = touch_keeping(&lines, kept).await;
    assert_eq!(e.set(to).await, Ok(WriteOutcome::Confirmed));
    e.check();
}

// Review of 4171751, 10: the third byte, a refresh, and what a lost link leaves.
#[tokio::test(start_paused = true)]
async fn the_entry_byte_a_refresh_and_a_lost_link() {
    let mut lines = touch_start(1, &[2, 3]);
    // An entry of a list on an action that is written: not read as that action.
    lines.push((2000, made("in", 0xF0, &[1, 3, 4])));
    // Refresh asks the batteries, the capabilities while no noise group was named, and then each tap again.
    let mut capability = [0_u8; 17];
    capability[16] = 1;
    lines.extend([
        (3000, "out aa ec f2 00 00 88".to_owned()),
        (3010, "in bb ec f2 00 06 03 39 39 46 00 00 5a".to_owned()),
        (3350, "out aa ec d8 00 00 6e".to_owned()),
        (3360, made("in", 0xD8, &capability)),
    ]);
    lines.extend(fresh(3700, 1, 2));
    lines.extend(fresh(4050, 2, 3));
    let e = touch_device(&lines).await;
    assert!(matches!(e.readings().touch[0].reading, Reading::Error(_)));
    e.commands.send(SessionCommand::Refresh).await.unwrap();
    sleep(Duration::from_millis(3000)).await;
    assert_eq!(taps(&e, Gesture::LeftDouble), Some(TouchAction::PlayPause));
    e.check();
    e.commands.send(SessionCommand::Close).await.unwrap();
    sleep(Duration::from_millis(100)).await;
    let readings = e.readings();
    assert!(matches!(
        readings.touch[0].reading,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
    let note = e.state.borrow().settings_not_tried();
    assert!(note.is_some_and(|text| text.contains("touch controls")));
}

// Review of 4171751, 6: a change asked before the earbuds said what they can do.
#[tokio::test(start_paused = true)]
async fn before_the_capability_answer_the_taps_are_not_known_yet() {
    let lines = [
        (0, "out aa ec c6 00 00 5c"),
        (50, "in bb ec c6 00 03 01 00 01 72"),
        (350, "out aa ec f2 00 00 88"),
        (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a"),
        (700, "out aa ec d8 00 00 6e"),
    ];
    let e = connect("X5 Lite", &[&lines]).await;
    let to = tap(Gesture::LeftDouble, TouchAction::PlayPause);
    assert_eq!(
        e.set(to).await,
        Err(ApiError::StateUnknown {
            feature: "touch controls"
        })
    );
    e.check();
}

// derived-upstream: PairFree 67877f47 `docs/edifier/PROTOCOL.md` L119-L134 and `EdifierSession.kt`: `D3` reads the power-off
// timer in minutes, two bytes high byte first, `D1` sets it, `D2` turns it off, and byte 9 of the `D8` answer names the menu.
// Opened by the owner on 2027-01-02. The frames are laid out as real devices' with values of ours.

/// A listed model that names the timer menu `group` and says `minutes`.
fn timer_start(group: u8, minutes: u16) -> Vec<(u32, String)> {
    let mut capability = [0_u8; 17];
    capability[9] = group;
    let mut lines = vec![
        (0, "out aa ec c6 00 00 5c".to_owned()),
        (50, "in bb ec c6 00 03 01 00 01 72".to_owned()),
        (350, "out aa ec f2 00 00 88".to_owned()),
        (400, "in bb ec f2 00 06 03 39 39 46 00 00 5a".to_owned()),
        (700, "out aa ec d8 00 00 6e".to_owned()),
        (750, made("in", 0xD8, &capability)),
    ];
    if group > 0 {
        lines.extend(timer_read(1100, minutes));
    }
    lines
}

/// The timer is asked, and says `minutes`.
fn timer_read(at: u32, minutes: u16) -> [(u32, String); 2] {
    [
        (at, made("out", 0xD3, &[])),
        (at.wrapping_add(5), made("in", 0xD3, &minutes.to_be_bytes())),
    ]
}

fn timer(minutes: u16) -> Setting {
    Setting::Edifier(EdifierSetting::PowerOffTimer(minutes))
}

const PUT_TIMER_BACK: Setting = Setting::Edifier(EdifierSetting::PutBackPowerOffTimer);

fn minutes(e: &Device) -> Option<u16> {
    confirmed(&e.readings().power_off)
}

#[tokio::test(start_paused = true)]
async fn the_power_off_timer_is_read_first_changed_read_back_and_put_back() {
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 60));
    // Off has a command of its own.
    lines.extend(timer_read(4000, 60));
    lines.push((4010, made("out", 0xD2, &[])));
    lines.extend(timer_read(4400, 0));
    // Put back: what it was before the first change.
    lines.extend(timer_read(5000, 0));
    lines.push((5010, made("out", 0xD1, &[0, 30])));
    lines.extend(timer_read(5400, 30));
    let e = touch_keeping(&lines, kept).await;
    assert_eq!(minutes(&e), Some(30));
    assert_eq!(e.readings().power_off_choices, [0, 10, 20, 30, 60, 90]);
    assert_eq!(e.readings().power_off_before, None);
    let note = e.state.borrow().settings_not_tried();
    assert!(note.is_some_and(|text| text.contains("power-off timer")));
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, Some(30));
    assert_eq!(e.set(timer(0)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, Some(30));
    assert_eq!(e.set(PUT_TIMER_BACK).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(minutes(&e), Some(30));
    assert_eq!(e.readings().power_off_before, None);
    e.check();
}

// The coordinator's doubt about `D3`: a recording shows no answer, so it may be the time left. A number that is not in the menu
// is shown as read, and it is never kept as the old value or written back.
#[tokio::test(start_paused = true)]
async fn a_number_outside_the_menu_is_shown_as_read_and_never_kept() {
    let (_dir, kept) = store();
    let e = touch_keeping(&timer_start(1, 45), kept).await;
    assert_eq!(minutes(&e), Some(45));
    assert_eq!(e.readings().power_off_before, None);
    e.check();
    // Nothing of ours explains it: it is not changed, and the message says what was read.
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 45);
    lines.extend(timer_read(3000, 44));
    let e = touch_keeping(&lines, kept).await;
    let refused = e.set(timer(60)).await;
    assert_eq!(refused, Err(ApiError::TimerNotOurs { minutes: 44 }));
    let said = refused.unwrap_err().to_string();
    assert!(said.contains("44 minutes") && said.contains("change it in Edifier's app"));
    assert_eq!(minutes(&e), Some(44));
    e.check();
}

// The coordinator's rule (review of 05a9ee06): a number that is not in the menu is written over only where our own countdown
// explains it, that is between the minutes we sent less the minutes since, less one, and the minutes we sent.

/// 2027-01-02, some time after noon.
const THEN: i64 = 1_798_900_000_000;
const MINUTE: i64 = 60_000;

/// A first change, from 30 to 60, at `THEN`, on the device with the id byte 7.
async fn sent_sixty(kept: &Curves) {
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 60));
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect_at("X5 Lite", &[&lines], kept.clone(), 7, THEN).await;
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::Confirmed));
    e.check();
}

/// A later session, `after` minutes on, whose earbuds say `says`, then asks for `wanted`. Returns the answer; `sends` is the
/// change that is expected to go out, if one is.
async fn later(
    kept: &Curves,
    id: u8,
    after: i64,
    says: u16,
    wanted: Setting,
    sends: Option<(u8, u16)>,
) -> Result<WriteOutcome, ApiError> {
    let mut lines = timer_start(1, says);
    lines.extend(timer_read(3000, says));
    if let Some((command, to)) = sends {
        let payload = if command == 0xD2 {
            Vec::new()
        } else {
            to.to_be_bytes().to_vec()
        };
        lines.push((3010, made("out", command, &payload)));
        lines.extend(timer_read(3400, to));
    }
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect_at(
        "X5 Lite",
        &[&lines],
        kept.clone(),
        id,
        THEN.saturating_add(after.saturating_mul(MINUTE)),
    )
    .await;
    let answer = e.set(wanted).await;
    e.check();
    answer
}

#[tokio::test(start_paused = true)]
async fn our_own_countdown_is_written_over_and_nothing_else_is() {
    // 30 minutes after 60 was sent, what is left of it lies between 29 and 60.
    for says in [29, 59] {
        for (wanted, sends) in [
            (timer(90), (0xD1, 90)),
            (timer(0), (0xD2, 0)),
            (PUT_TIMER_BACK, (0xD1, 30)),
        ] {
            let (_dir, kept) = store();
            sent_sixty(&kept).await;
            let answer = later(&kept, 7, 30, says, wanted, Some(sends)).await;
            assert_eq!(answer, Ok(WriteOutcome::Confirmed), "{says} {wanted:?}");
        }
    }
    for says in [28, 61, 65535] {
        for wanted in [timer(90), timer(0), PUT_TIMER_BACK] {
            let (_dir, kept) = store();
            sent_sixty(&kept).await;
            let answer = later(&kept, 7, 30, says, wanted, None).await;
            assert_eq!(
                answer,
                Err(ApiError::TimerNotOurs { minutes: says }),
                "{says} {wanted:?}"
            );
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_countdown_holds_after_a_restart_for_this_device_and_a_clock_that_went_on() {
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    // Another device of the same model: nothing was sent to it.
    let answer = later(&kept, 8, 10, 49, timer(90), None).await;
    assert_eq!(answer, Err(ApiError::TimerNotOurs { minutes: 49 }));
    // A clock that is earlier than the sending explains nothing.
    let answer = later(&kept, 7, -10, 59, timer(90), None).await;
    assert_eq!(answer, Err(ApiError::TimerNotOurs { minutes: 59 }));
    // Ten minutes on: 49 to 60.
    let answer = later(&kept, 7, 10, 48, timer(90), None).await;
    assert_eq!(answer, Err(ApiError::TimerNotOurs { minutes: 48 }));
    let answer = later(&kept, 7, 10, 49, timer(90), Some((0xD1, 90))).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
}

// The coordinator's end of that rule: once more than W + 1 minutes have passed, what we sent has run out and explains nothing,
// so that a time set elsewhere days later is not written over.
#[tokio::test(start_paused = true)]
async fn our_countdown_explains_nothing_once_it_has_run_out() {
    // 60 was sent: one minute before the end, 45 is still explained.
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    let answer = later(&kept, 7, 60, 45, timer(90), Some((0xD1, 90))).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    // After the end, and days later, it is not.
    for after in [62, 3 * 24 * 60] {
        for wanted in [timer(90), timer(0), PUT_TIMER_BACK] {
            let (_dir, kept) = store();
            sent_sixty(&kept).await;
            let answer = later(&kept, 7, after, 45, wanted, None).await;
            assert_eq!(
                answer,
                Err(ApiError::TimerNotOurs { minutes: 45 }),
                "{after} {wanted:?}"
            );
        }
    }
    // A number of the menu is changed as ever, and is then a value of its own: nothing counts it down.
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    let answer = later(&kept, 7, 3 * 24 * 60, 20, timer(90), Some((0xD1, 90))).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
}

/// A session `after` minutes after `THEN` over `lines`, on the device with the id byte 7.
async fn session_at(lines: &[(u32, String)], kept: &Curves, after: i64) -> Device {
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let from = THEN.saturating_add(after.saturating_mul(MINUTE));
    connect_at("X5 Lite", &[&lines], kept.clone(), 7, from).await
}

// The coordinator's review of d49a725c: 60 was sent, then "never", whose read-back was lost though the earbuds took it. Once
// "never" is read, whenever that is, nothing of ours counts down, and 45 set elsewhere is not ours.
#[tokio::test(start_paused = true)]
async fn a_reading_of_never_ends_every_countdown() {
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    let mut lines = timer_start(1, 50);
    lines.extend(timer_read(3000, 50));
    lines.push((3010, made("out", 0xD2, &[])));
    // Asked once more, and no answer.
    lines.push((3400, made("out", 0xD3, &[])));
    let e = session_at(&lines, &kept, 10).await;
    assert_eq!(e.set(timer(0)).await, Ok(WriteOutcome::NotConfirmed));
    e.check();
    let mut lines = timer_start(1, 0);
    lines.extend(timer_read(3000, 45));
    let e = session_at(&lines, &kept, 15).await;
    assert_eq!(
        e.set(timer(90)).await,
        Err(ApiError::TimerNotOurs { minutes: 45 })
    );
    // The value from before the first change stays.
    assert_eq!(e.readings().power_off_before, Some(30));
    e.check();
}

// A time that was read back replaces the one before it, and stays beside a later one that is not read back.
#[tokio::test(start_paused = true)]
async fn the_time_that_was_read_back_is_kept_as_such() {
    // 60 was read back; 10 is sent and its read-back is lost: 55 is still what is left of the 60.
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    let mut lines = timer_start(1, 60);
    lines.extend(timer_read(3000, 60));
    lines.push((3010, made("out", 0xD1, &[0, 10])));
    // Asked once more, and no answer.
    lines.push((3400, made("out", 0xD3, &[])));
    let e = session_at(&lines, &kept, 1).await;
    assert_eq!(e.set(timer(10)).await, Ok(WriteOutcome::NotConfirmed));
    e.check();
    let answer = later(&kept, 7, 5, 55, timer(90), Some((0xD1, 90))).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    // 20 is sent and read back: what is left of the 60 explains nothing any more.
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    let answer = later(&kept, 7, 1, 60, timer(20), Some((0xD1, 20))).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    let answer = later(&kept, 7, 2, 55, timer(90), None).await;
    assert_eq!(answer, Err(ApiError::TimerNotOurs { minutes: 55 }));
}

#[test]
fn a_countdown_ends_after_one_minute_more_than_sent_and_an_exact_time_comes_first() {
    let device = DeviceId::from_bytes([7; 16]);
    let (_dir, kept) = store();
    kept.sending_timer(device, 1, 60, 0).unwrap();
    let end = MINUTE.saturating_mul(61);
    for at in [MINUTE.saturating_mul(60).saturating_add(1), end] {
        assert_eq!(kept.sent_behind(device, 1, 1, at), Some(60), "{at}");
    }
    assert_eq!(kept.sent_behind(device, 1, 1, end.saturating_add(1)), None);
    // 30 was read back, and 90, sent 70 minutes before it, counts down past 30: the exact time is the answer.
    let (_dir, kept) = store();
    let at = MINUTE.saturating_mul(70);
    kept.sending_timer(device, 1, 30, at).unwrap();
    kept.took_timer(device, 1).unwrap();
    kept.sending_timer(device, 1, 90, 0).unwrap();
    assert_eq!(kept.sent_behind(device, 1, 30, at), Some(30));
}

// Of the last time read back and a later one that was not, either may explain a number, each within its own time.
#[test]
fn either_sent_time_explains_within_its_own_time() {
    let (_dir, kept) = store();
    let device = DeviceId::from_bytes([7; 16]);
    kept.sending_timer(device, 1, 180, 0).unwrap();
    kept.took_timer(device, 1).unwrap();
    // 10 was sent at minute 100 and not read back.
    kept.sending_timer(device, 1, 10, MINUTE.saturating_mul(100))
        .unwrap();
    let behind = |value, at: i64| kept.sent_behind(device, 1, value, at.saturating_mul(MINUTE));
    assert_eq!(behind(9, 101), Some(10));
    assert_eq!(behind(80, 101), Some(180), "the confirmed one");
    // The 10 has run out; the 180 has not.
    assert_eq!(behind(9, 112), None);
    assert_eq!(behind(69, 112), Some(180));
    // Both have run out.
    assert_eq!(behind(69, 182), None);
}

#[tokio::test(start_paused = true)]
async fn a_time_our_countdown_explains_is_never_taken_as_the_value_from_before() {
    let (_dir, kept) = store();
    sent_sixty(&kept).await;
    // 30 is in the menu, and it is also what is left of our 60: the old value stays 30, and the setting is taken for 60.
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 30])));
    lines.extend(timer_read(3400, 30));
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect_at(
        "X5 Lite",
        &[&lines],
        kept.clone(),
        7,
        THEN.saturating_add(30_i64.saturating_mul(MINUTE)),
    )
    .await;
    assert_eq!(e.readings().power_off_before, Some(30), "still offered");
    // The countdown reads 30 and the setting is 60: asking for 30 sends it.
    assert_eq!(e.set(timer(30)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, None);
    e.check();
    // Now nothing old is kept. 20 is in the menu and is what is left of the 30 we sent: 30 is kept, not 20.
    let mut lines = timer_start(1, 20);
    lines.extend(timer_read(3000, 20));
    lines.push((3010, made("out", 0xD1, &[0, 90])));
    lines.extend(timer_read(3400, 90));
    let lines: Vec<(u32, &str)> = lines.iter().map(|(at, l)| (*at, l.as_str())).collect();
    let e = connect_at(
        "X5 Lite",
        &[&lines],
        kept,
        7,
        THEN.saturating_add(40_i64.saturating_mul(MINUTE)),
    )
    .await;
    assert_eq!(e.set(timer(90)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, Some(30));
    e.check();
}

// The old test held that a kept old value lets any number be written over; the rule now allows only our own countdown.
#[tokio::test(start_paused = true)]
async fn time_left_read_back_is_not_confirmed_and_is_not_kept() {
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 59));
    // Seconds later 45 is not what is left of our 60: nothing goes out.
    lines.extend(timer_read(9000, 45));
    // 59 is.
    lines.extend(timer_read(10_000, 59));
    lines.push((10_010, made("out", 0xD1, &[0, 90])));
    lines.extend(timer_read(10_400, 90));
    let e = touch_keeping(&lines, kept).await;
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        e.readings().power_off.value(),
        Some(&WriteState::NotConfirmed {
            requested: 60,
            last_confirmed: 59
        })
    );
    assert_eq!(
        e.set(timer(90)).await,
        Err(ApiError::TimerNotOurs { minutes: 45 })
    );
    assert_eq!(e.set(timer(90)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, Some(30));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_put_back_the_earbuds_already_read_goes_from_the_row_and_the_disk() {
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 60));
    // Changed back elsewhere: the read before the put back says 30, which nothing of ours explains seconds after sending 60.
    lines.extend(timer_read(4000, 30));
    let e = connect_at(
        "X5 Lite",
        &[&lines
            .iter()
            .map(|(at, l)| (*at, l.as_str()))
            .collect::<Vec<_>>()],
        kept.clone(),
        7,
        THEN,
    )
    .await;
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.set(PUT_TIMER_BACK).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.readings().power_off_before, None);
    assert_eq!(kept.timer_before(DeviceId::from_bytes([7; 16]), 1), None);
    e.check();
}

// An answer from before the change may say the old value: it is not dropped while the change waits.
#[tokio::test(start_paused = true)]
async fn the_old_value_is_not_dropped_while_another_change_waits() {
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 60));
    lines.extend(timer_read(4000, 60));
    lines.push((4010, made("out", 0xD1, &[0, 90])));
    lines.extend(timer_read(4400, 30));
    let e = touch_keeping(&lines, kept.clone()).await;
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::Confirmed));
    assert_eq!(e.set(timer(90)).await, Ok(WriteOutcome::NotConfirmed));
    assert_eq!(
        kept.timer_before(DeviceId::from_bytes([7; 16]), 1),
        Some(30)
    );
    e.check();
}

/// A file of old values that cannot be read stops the change, and the message names it.
#[tokio::test(start_paused = true)]
async fn a_damaged_file_of_old_values_is_named() {
    let (dir, kept) = store();
    std::fs::write(dir.path().join("power-off-timers.json"), "not json").unwrap();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    let e = touch_keeping(&lines, kept).await;
    let Err(ApiError::Refused { reason }) = e.set(timer(60)).await else {
        panic!("not refused");
    };
    assert!(reason.contains("power-off-timers.json"), "{reason}");
    e.check();
    let (dir, kept) = store();
    std::fs::write(dir.path().join("edifier-taps.json"), "not json").unwrap();
    let mut lines = touch_start(1, &[2, 2]);
    lines.extend(fresh(3000, 1, 2));
    let e = touch_keeping(&lines, kept).await;
    let set = Setting::Edifier(EdifierSetting::Touch(
        Gesture::LeftDouble,
        TouchAction::PreviousTrack,
    ));
    let Err(ApiError::Refused { reason }) = e.set(set).await else {
        panic!("not refused");
    };
    assert!(reason.contains("edifier-taps.json"), "{reason}");
    // Nothing waits after a refusal: the tap shows what was read.
    assert_eq!(taps(&e, Gesture::LeftDouble), Some(TouchAction::PlayPause));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_timer_is_not_changed_unread_or_without_its_old_value_on_the_disk() {
    // The read before the change gets no answer.
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.push((3000, made("out", 0xD3, &[])));
    let e = touch_keeping(&lines, kept).await;
    assert!(matches!(
        e.set(timer(60)).await,
        Err(ApiError::StateUnknown { .. })
    ));
    e.check();
    // There is no folder to keep the old value in.
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    let e = touch_device(&lines).await;
    assert!(matches!(
        e.set(timer(60)).await,
        Err(ApiError::Refused { .. })
    ));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_timer_that_reads_back_as_before_is_not_confirmed() {
    let (_dir, kept) = store();
    let mut lines = timer_start(1, 30);
    lines.extend(timer_read(3000, 30));
    lines.push((3010, made("out", 0xD1, &[0, 60])));
    lines.extend(timer_read(3400, 30));
    let e = touch_keeping(&lines, kept).await;
    assert_eq!(e.set(timer(60)).await, Ok(WriteOutcome::NotConfirmed));
    e.check();
}

#[tokio::test(start_paused = true)]
async fn earbuds_that_name_no_timer_menu_are_not_asked_about_it() {
    // 4 is no menu of the app's.
    for group in [0, 4] {
        let mut lines = timer_start(group, 0);
        lines.truncate(6);
        let e = touch_device(&lines).await;
        assert!(matches!(
            e.readings().power_off,
            Reading::Unsupported { .. }
        ));
        assert!(e.readings().power_off_choices.is_empty(), "{group}");
        assert!(matches!(
            e.set(timer(30)).await,
            Err(ApiError::FeatureNotOnModel { .. })
        ));
        e.check();
    }
    // A duration of another menu is not one of these earbuds'.
    let (_dir, kept) = store();
    let e = touch_keeping(&timer_start(1, 30), kept).await;
    assert!(matches!(
        e.set(timer(180)).await,
        Err(ApiError::FeatureNotOnModel { .. })
    ));
    e.check();
}
