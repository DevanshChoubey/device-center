//! The settings the earbuds report when the link opens, and how a change of one is confirmed.
//!
//! derived-doc: librepods-org/librepods `docs/control_commands.md` (commit 89356c0, L134-L148) and
//! steam3d/MagicPodsCore (commit 31714b4) give the packets; that the settings are reported when the
//! link opens, and are not always echoed after a change, is from mstroecker/LinuxPods
//! `docs/protocol/aap/settings.md` and zeffd/airpods `README.md`, both of real earbuds
//! (`docs/airpods-id-audit.md`). The times are ours.

use super::*;
use dc_protocol::airpods::tune::SwipeLength;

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
