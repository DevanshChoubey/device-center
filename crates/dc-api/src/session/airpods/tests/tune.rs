//! The settings the earbuds report when the link opens, and how a change of one is confirmed.
//!
//! derived-doc: librepods-org/librepods `docs/control_commands.md` (commit 89356c0, L134-L148) and
//! steam3d/MagicPodsCore (commit 31714b4) give the packets; that the settings are reported when the
//! link opens, and are not always echoed after a change, is from mstroecker/LinuxPods
//! `docs/protocol/aap/settings.md` and zeffd/airpods `README.md`, both of real earbuds
//! (`docs/airpods-id-audit.md`). The times are ours.

use super::*;
use dc_protocol::airpods::send::{Cycle, OneWay};
use dc_protocol::airpods::tune::{PressSpeed, SwipeLength};

const PRO2: &str = "AirPods Pro 2nd Gen";
const PV_ON: &str = "in 04 00 04 00 09 00 26 01 00 00 00";
const PV_OFF: &str = "in 04 00 04 00 09 00 26 02 00 00 00";
const SWIPE_ON: &str = "in 04 00 04 00 09 00 25 01 00 00 00";
const LENGTH_DEFAULT: &str = "in 04 00 04 00 09 00 23 00 00 00 00";
const PV_TO_OFF: &str = "out 04 00 04 00 09 00 26 02 00 00 00";
const PV_TO_ON: &str = "out 04 00 04 00 09 00 26 01 00 00 00";

const ON: Tune = Tune::PersonalizedVolume(true);
const OFF: Tune = Tune::PersonalizedVolume(false);
const SET_PV_OFF: Setting = Setting::Airpods(AirpodsSetting::Tune(OFF));
const SET_PV_ON: Setting = Setting::Airpods(AirpodsSetting::Tune(ON));

/// The start of a Pro 2 link with the three settings in its reports.
fn start(volume: &'static str) -> Vec<(u32, &'static str)> {
    let mut lines = pro2_start();
    lines.extend([(260, volume), (260, SWIPE_ON), (260, LENGTH_DEFAULT)]);
    lines
}

fn dated(value: WriteState<Tune>, at: i64) -> Reading<WriteState<Tune>> {
    Reading::Value {
        value,
        freshness: Freshness::Snapshot {
            read_at: Timestamp::from_millis(at),
        },
    }
}

#[tokio::test(start_paused = true)]
async fn the_settings_of_the_start_are_read_and_dated() {
    let e = connect(PRO2, &start(PV_ON)).await;
    let r = e.readings();
    assert_eq!(r.personalized_volume, dated(WriteState::Confirmed(ON), 260));
    assert_eq!(
        r.volume_swipe,
        dated(WriteState::Confirmed(Tune::VolumeSwipe(true)), 260)
    );
    let length = Tune::VolumeSwipeLength(SwipeLength::Default);
    assert_eq!(
        r.volume_swipe_length,
        dated(WriteState::Confirmed(length), 260)
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_without_the_setting_ignores_its_report_and_refuses_it() {
    let lines = [
        (0, HANDSHAKE),
        (10, HANDSHAKE_ACK),
        (250, NOTIFY),
        (260, BATTERY_MAX),
        (260, PV_ON),
    ];
    let e = connect("AirPods Max", &lines).await;
    assert!(matches!(
        e.readings().personalized_volume,
        Reading::Unsupported { .. }
    ));
    assert_eq!(
        e.set(SET_PV_OFF).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "personalized volume",
            model: "AirPods Max"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_setting_the_earbuds_did_not_report_is_not_sent() {
    let e = connect(PRO2, &pro2_start()).await;
    assert_eq!(
        e.set(SET_PV_OFF).await,
        Err(ApiError::StateUnknown {
            feature: "personalized volume"
        })
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn an_answer_confirms_without_opening_the_link_again() {
    let mut lines = start(PV_ON);
    lines.extend([(400, PV_TO_OFF), (420, PV_OFF)]);
    let e = connect(PRO2, &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_PV_OFF).await, CONFIRMED);
    assert_eq!(e.reopened.load(Ordering::SeqCst), 0);
    assert_eq!(
        e.readings().personalized_volume.value(),
        Some(&WriteState::Confirmed(OFF))
    );
    e.check();
}

#[tokio::test(start_paused = true)]
async fn without_an_answer_the_new_link_says_what_the_setting_is() {
    for (second, outcome, state) in [
        (PV_OFF, CONFIRMED, WriteState::Confirmed(OFF)),
        (
            PV_ON,
            NOT_CONFIRMED,
            WriteState::NotConfirmed {
                requested: OFF,
                last_confirmed: ON,
            },
        ),
    ] {
        let mut lines = start(PV_ON);
        lines.push((400, PV_TO_OFF));
        let again = start(second);
        let e = connect_twice(PRO2, &lines, Some(&again)).await;
        sleep(Duration::from_millis(100)).await;
        assert_eq!(e.set(SET_PV_OFF).await, outcome, "{second}");
        assert_eq!(e.reopened.load(Ordering::SeqCst), 1);
        assert_eq!(e.readings().personalized_volume.value(), Some(&state));
        assert!(matches!(e.state.borrow().link, LinkState::Connected { .. }));
        e.check();
    }
}

#[tokio::test(start_paused = true)]
async fn a_new_link_that_does_not_report_the_setting_confirms_nothing() {
    let mut lines = start(PV_ON);
    lines.push((400, PV_TO_OFF));
    let e = connect_twice(PRO2, &lines, Some(&pro2_start())).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_PV_OFF).await, NOT_CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_link_that_does_not_open_again_ends_the_session() {
    let mut lines = start(PV_ON);
    lines.push((400, PV_TO_OFF));
    let e = connect_twice(PRO2, &lines, None).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_PV_OFF).await, NOT_CONFIRMED);
    assert!(matches!(e.state.borrow().link, LinkState::Lost { .. }));
    assert!(matches!(
        e.readings().personalized_volume,
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
    ));
}

#[tokio::test(start_paused = true)]
async fn the_value_reported_is_sent_again_because_it_may_have_changed_since() {
    let mut lines = start(PV_ON);
    lines.extend([(400, PV_TO_ON), (420, PV_ON)]);
    let e = connect(PRO2, &lines).await;
    sleep(Duration::from_millis(100)).await;
    assert_eq!(e.set(SET_PV_ON).await, CONFIRMED);
    e.check();
}

const CA_OFF: &str = "in 04 00 04 00 09 00 28 02 00 00 00";
const ONE_BUD_OFF: &str = "in 04 00 04 00 09 00 1b 02 00 00 00";
const SPEED_DEFAULT: &str = "in 04 00 04 00 09 00 17 00 00 00 00";
const CA_TO_OFF: &str = "out 04 00 04 00 09 00 28 02 00 00 00";

#[tokio::test(start_paused = true)]
async fn conversational_awareness_one_earbud_and_press_speed_are_read_at_connect() {
    let mut lines = pro2_start();
    lines.extend([(260, ONE_BUD_OFF), (260, SPEED_DEFAULT)]);
    let e = connect(PRO2, &lines).await;
    let r = e.readings();
    for (reading, value) in [
        (
            r.conversational_awareness,
            Tune::ConversationalAwareness(true),
        ),
        (
            r.one_bud_noise_cancelling,
            Tune::OneBudNoiseCancelling(false),
        ),
        (r.press_speed, Tune::PressSpeed(PressSpeed::Default)),
    ] {
        assert_eq!(reading, dated(WriteState::Confirmed(value), 260));
    }
    e.check();
}

#[tokio::test(start_paused = true)]
async fn conversational_awareness_is_read_back_over_a_new_link() {
    let mut lines = pro2_start();
    lines.push((400, CA_TO_OFF));
    let mut again = pro2_start();
    again.retain(|(_, packet)| *packet != CA_ON);
    again.push((260, CA_OFF));
    let e = connect_twice(PRO2, &lines, Some(&again)).await;
    sleep(Duration::from_millis(100)).await;
    let off = Tune::ConversationalAwareness(false);
    let outcome = e.set(Setting::Airpods(AirpodsSetting::Tune(off))).await;
    assert_eq!(outcome, CONFIRMED);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn a_model_not_named_for_a_setting_refuses_it() {
    let e = connect(
        "AirPods Max",
        &[
            (0, HANDSHAKE),
            (10, HANDSHAKE_ACK),
            (250, NOTIFY),
            (260, BATTERY_MAX),
        ],
    )
    .await;
    for (tune, feature) in [
        (
            Tune::ConversationalAwareness(true),
            "conversational awareness",
        ),
        (
            Tune::OneBudNoiseCancelling(true),
            "noise cancelling with one earbud",
        ),
    ] {
        assert_eq!(
            e.set(Setting::Airpods(AirpodsSetting::Tune(tune))).await,
            Err(ApiError::FeatureNotOnModel {
                feature,
                model: "AirPods Max"
            })
        );
    }
    assert_eq!(
        e.set(send(OneWay::EarDetection(false))).await,
        Err(ApiError::FeatureNotOnModel {
            feature: "automatic ear detection",
            model: "AirPods Max"
        })
    );
    e.check();
}

fn send(what: OneWay) -> Setting {
    Setting::Airpods(AirpodsSetting::Send(what))
}

fn cycle(modes: &[NoiseMode]) -> Setting {
    send(OneWay::PressAndHold(Cycle::of(modes)))
}

#[tokio::test(start_paused = true)]
async fn a_one_way_setting_goes_out_once_and_is_never_confirmed() {
    let mut lines = pro2_start();
    lines.extend([
        (400, "out 04 00 04 00 09 00 0a 02 00 00 00"),
        (500, "out 04 00 04 00 09 00 1a 0e 00 00 00"),
    ]);
    let e = connect(PRO2, &lines).await;
    sleep(Duration::from_millis(100)).await;
    let off = OneWay::EarDetection(false);
    assert_eq!(e.set(send(off)).await, NOT_CONFIRMED);
    sleep(Duration::from_millis(100)).await;
    use NoiseMode::{Adaptive, NoiseCancelling, Transparency};
    let modes = [NoiseCancelling, Transparency, Adaptive];
    assert_eq!(e.set(cycle(&modes)).await, NOT_CONFIRMED);
    let sent: Vec<OneWay> = e.readings().sent.iter().map(|s| s.what).collect();
    assert_eq!(sent, [off, OneWay::PressAndHold(Cycle::of(&modes))]);
    sleep(Duration::from_secs(20)).await;
    assert_eq!(e.reopened.load(Ordering::SeqCst), 0);
    e.check();
}

#[tokio::test(start_paused = true)]
async fn press_and_hold_takes_two_modes_the_model_has() {
    let e = connect(PRO2, &pro2_start()).await;
    use NoiseMode::{NoiseCancelling, Off, Transparency};
    for modes in [&[NoiseCancelling][..], &[Off, Transparency]] {
        assert_eq!(
            e.set(cycle(modes)).await,
            Err(ApiError::FeatureNotOnModel {
                feature: "press and hold with these modes",
                model: PRO2
            }),
            "{modes:?}"
        );
    }
    assert!(e.readings().sent.is_empty());
    e.check();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_sent_to_a_device_that_has_said_nothing() {
    let e = connect(PRO2, &[(0, HANDSHAKE), (10, HANDSHAKE_ACK), (250, NOTIFY)]).await;
    assert_eq!(
        e.set(send(OneWay::EarDetection(false))).await,
        Err(ApiError::StateUnknown {
            feature: "automatic ear detection"
        })
    );
    e.check();
}
