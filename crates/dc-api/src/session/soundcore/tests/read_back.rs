//! A state that still has the old value right after a change is asked for again, and only for a read.

use std::fmt::Write as _;

use dc_core::WriteState;
use dc_protocol::soundcore::eq::{EqPreset, EqState};
use dc_protocol::soundcore::models::{Flag, SoundcoreModelId, row as model_row};

use super::rows::capture_body;
use super::*;
use crate::soundcore::{SoundcoreReadings, SoundcoreSetting};

// observed: the owner's `soundcore R50i VI`, firmware 18.46, Linux, 2026-12-31 and 2027-01-01 (dc-protocol
// captures/a3969_18.46_equalizer.txt): the earbuds acknowledge `02 83` at once, and the state asked for 250 ms after it may still
// hold the old equalizer. The times of the replies are those of the reports; when the new value first shows is derived.
const STATE_BEFORE: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3969_18.46_one_earbud.txt");
const ACK: &str = "09 ff 00 00 01 02 83 0a 00 98";
/// The equalizer block of a state, at offset 32: the preset and ten bands.
const SIGNATURE: &str = "00 00 00 00 00 00 00 00 00 00 00 00";
const ACOUSTIC: &str = "01 00 a0 82 8c 8c a0 a0 a0 8c 78 00";
const PIANO: &str = "0e 00 78 96 96 8c a0 aa 96 a0 78 00";

fn state(equalizer: &str) -> String {
    let mut body = capture_body(STATE_BEFORE);
    let block = bytes_of(equalizer);
    body[32..][..block.len()].copy_from_slice(&block);
    frame_hex(0x0101, body)
}

/// The frame that sets a preset, as this app encodes it (the protocol crate's tests have its bytes).
fn set_frame(preset: EqPreset) -> String {
    let model = model_row(SoundcoreModelId::R50iVi, false).unwrap();
    let change = dc_protocol::soundcore::eq::EqChange::Preset(preset);
    let frame = dc_protocol::soundcore::messages::Request::SetEqualizerDrc(change)
        .frame(model)
        .unwrap();
    hex_of(&encode(Direction::HostToDevice, &frame).unwrap())
}

async fn started(exchange: &[(u64, &str, String)]) -> Harness {
    let mut text = format!(
        "# provenance: derived\n100 out {OUT_STATE}\n140 in {}\n",
        state(SIGNATURE)
    );
    for (at, direction, frame) in exchange {
        let _ = writeln!(text, "{at} {direction} {frame}");
    }
    let model = model_row(SoundcoreModelId::R50iVi, false).unwrap();
    let mut h = start_model(model, &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    h.at(1_000).await;
    h
}

fn ask(at: u64) -> (u64, &'static str, String) {
    (at, "out", OUT_STATE.to_owned())
}

fn equalizer(s: &DeviceSnapshot) -> WriteState<EqState> {
    let r: &SoundcoreReadings = s.soundcore.as_ref().unwrap();
    r.equalizer.value().expect("an equalizer").clone()
}

fn preset(preset: EqPreset) -> Setting {
    Setting::Soundcore(SoundcoreSetting::EqPreset(preset))
}

const OLD: EqState = EqState::Preset(EqPreset::SoundcoreSignature);
const WANTED: EqState = EqState::Preset(EqPreset::Acoustic);

#[tokio::test(start_paused = true)]
async fn an_old_value_is_asked_for_again_until_the_new_one_shows() {
    // the acknowledgement at once, and one that comes after the state was asked for, as one of the reports has it
    for ack_at in [1_028, 1_540] {
        let mut exchange = vec![(1_000, "out", set_frame(EqPreset::Acoustic))];
        if ack_at < 1_250 {
            exchange.push((ack_at, "in", ACK.to_owned()));
            exchange.push(ask(1_250));
        } else {
            exchange.push(ask(1_250));
            exchange.push((ack_at, "in", ACK.to_owned()));
        }
        exchange.extend([
            (1_600, "in", state(SIGNATURE)),
            ask(2_100),
            (2_160, "in", state(SIGNATURE)),
            ask(3_160),
            (3_220, "in", state(ACOUSTIC)),
        ]);
        let h = started(&exchange).await;
        let mut answer = h.set(preset(EqPreset::Acoustic)).await;
        h.at(2_500).await;
        assert!(
            answer.try_recv().is_err(),
            "concluded on the old value: {ack_at}"
        );
        let shown = equalizer(&h.state.borrow());
        assert!(matches!(shown, WriteState::Pending { .. }), "{shown:?}");
        assert_eq!(*shown.shown(), OLD);
        assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
        assert_eq!(equalizer(&h.state.borrow()), WriteState::Confirmed(WANTED));
        h.at(30_000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new(), "{ack_at}");
    }
}

// our rule A5: the read is repeated, never the change; after the last one it is not confirmed.
#[tokio::test(start_paused = true)]
async fn a_value_that_stays_old_is_not_confirmed_after_the_last_read() {
    let mut exchange = vec![(1_000, "out", set_frame(EqPreset::Acoustic))];
    exchange.push((1_028, "in", ACK.to_owned()));
    for at in [1_250, 1_810, 2_870, 4_930] {
        exchange.push(ask(at));
        exchange.push((at + 60, "in", state(SIGNATURE)));
    }
    let h = started(&exchange).await;
    let mut answer = h.set(preset(EqPreset::Acoustic)).await;
    h.at(4_900).await;
    assert!(answer.try_recv().is_err(), "concluded before the last read");
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    let not_confirmed = WriteState::NotConfirmed {
        requested: WANTED,
        last_confirmed: OLD,
    };
    assert_eq!(equalizer(&h.state.borrow()), not_confirmed);
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1: a third value is the device's answer.
#[tokio::test(start_paused = true)]
async fn a_third_value_is_not_asked_for_again() {
    let exchange = [
        (1_000, "out", set_frame(EqPreset::Acoustic)),
        ask(1_250),
        (1_330, "in", state(PIANO)),
    ];
    let h = started(&exchange).await;
    let answer = h.set(preset(EqPreset::Acoustic)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// our rule A1: the state that a read of the change before still owes decides nothing about the next one.
#[tokio::test(start_paused = true)]
async fn a_late_state_of_the_change_before_confirms_nothing() {
    let exchange = [
        (1_000, "out", set_frame(EqPreset::Acoustic)),
        ask(1_250),
        (1_330, "in", state(SIGNATURE)),
        ask(1_830),
        (10_000, "out", set_frame(EqPreset::Piano)),
        ask(10_250),
        (10_300, "in", state(PIANO)),
    ];
    let h = started(&exchange).await;
    let first = h.set(preset(EqPreset::Acoustic)).await;
    assert_eq!(first.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    h.at(10_000).await;
    let second = h.set(preset(EqPreset::Piano)).await;
    assert_eq!(second.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: the change to Soundcore Signature as the pair's report has it (dc-protocol captures/a3969_18.46_equalizer.txt): our
// bytes are those, and the state after it shows it. derived: that it still had Acoustic in the first answer.
#[tokio::test(start_paused = true)]
async fn the_recorded_change_of_the_equalizer_is_confirmed() {
    const EXCHANGE: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3969_18.46_equalizer.txt");
    let line = |start: &str| {
        bytes_of(
            EXCHANGE
                .lines()
                .find_map(|l| l.strip_prefix(start))
                .unwrap(),
        )
    };
    let set = Frame {
        command: 0x0283,
        body: line("> 0283 "),
    };
    assert_eq!(
        hex_of(&encode(Direction::HostToDevice, &set).unwrap()),
        set_frame(EqPreset::SoundcoreSignature)
    );
    let mut text = format!(
        "# provenance: derived\n100 out {OUT_STATE}\n140 in {}\n",
        state(ACOUSTIC)
    );
    let reply = frame_hex(0x0101, line("< 0101 "));
    let set = set_frame(EqPreset::SoundcoreSignature);
    let old = state(ACOUSTIC);
    let _ = writeln!(
        text,
        "1000 out {set}\n1028 in {ACK}\n1250 out {OUT_STATE}\n1330 in {old}"
    );
    let _ = writeln!(text, "1830 out {OUT_STATE}\n1851 in {reply}");
    let model = model_row(SoundcoreModelId::R50iVi, false).unwrap();
    let mut h = start_model(model, &text, None).await;
    h.until("the state", |s| s.firmware.value().is_some()).await;
    h.at(1_000).await;
    let answer = h.set(preset(EqPreset::SoundcoreSignature)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(equalizer(&h.state.borrow()), WriteState::Confirmed(OLD));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// observed: the same pair: `01 87` got no acknowledgement; the state after it is what counts.
#[tokio::test(start_paused = true)]
async fn a_change_without_an_acknowledgement_is_confirmed_by_the_state() {
    let mut body = capture_body(STATE_BEFORE);
    body[71] = 1;
    let exchange = [
        (1_000, "out", "08 ee 00 00 00 01 87 0b 00 01 8a".to_owned()),
        ask(1_250),
        (1_306, "in", frame_hex(0x0101, body)),
    ];
    let h = started(&exchange).await;
    let on = Setting::Soundcore(SoundcoreSetting::Flag(Flag::GamingMode, true));
    let answer = h.set(on).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
