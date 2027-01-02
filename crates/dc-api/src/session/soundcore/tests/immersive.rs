//! The P40i's immersive experience: read from the state, changed, and read back.
//!
//! derived-doc: PairFree 67877f47 `docs/soundcore/PROTOCOL.md` L1051, a reading of Soundcore 5.0.35: `12 81` with 0 off, 1 game
//! mode, 2 movie mode (`CmmBtCmdService.Z`, `HomeImmersiveItemBinder.r`); the state byte after the auto power off bytes holds the
//! status in its high four bits and the last mode in its low four (`A3955AnalysisService`). The frames' sums are added by hand.

use dc_core::WriteState;
use dc_protocol::soundcore::messages::Immersive;

use super::*;
use crate::soundcore::SoundcoreSetting;

const P40I: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3955_01.61.txt");
/// `12 81` with the byte 1.
const SET_GAME: &str = "08 ee 00 00 00 12 81 0b 00 01 95";

/// The state of the capture with `byte` as its immersive byte, which is at 141.
fn state_with_byte(byte: u8) -> String {
    let line = P40I.lines().find_map(|l| l.strip_prefix("< 0101 "));
    let mut body = bytes_of(line.unwrap());
    body[141] = byte;
    frame_hex(0x0101, body)
}

async fn connected(byte: u8, rest: &str) -> Harness {
    let text = format!(
        "# provenance: derived-doc\n100 out {OUT_STATE}\n140 in {}\n{rest}",
        state_with_byte(byte)
    );
    let p40i = SOUNDCORE_MODELS
        .iter()
        .find(|m| m.code == [0x39, 0x55])
        .unwrap();
    let mut h = start_model(p40i, &text, None).await;
    h.until("the state", |s| {
        s.soundcore
            .as_ref()
            .is_some_and(|r| r.immersive.value().is_some())
    })
    .await;
    h
}

fn shown(h: &Harness) -> Option<WriteState<Immersive>> {
    let s = h.state.borrow();
    s.soundcore.as_ref().unwrap().immersive.value().cloned()
}

const GAME: Setting = Setting::Soundcore(SoundcoreSetting::Immersive(Immersive::Game));

#[tokio::test(start_paused = true)]
async fn it_is_read_from_the_high_half_of_the_byte_and_changed_once_the_state_says_so() {
    // The captured byte: off, and movie was the last one.
    for (byte, says) in [
        (0x02, Immersive::Off),
        (0x11, Immersive::Game),
        (0x22, Immersive::Movie),
        (0x32, Immersive::Unknown(3)),
    ] {
        let h = connected(byte, "").await;
        assert_eq!(shown(&h), Some(WriteState::Confirmed(says)), "{byte:02x}");
    }
    let rest = format!(
        "1000 out {SET_GAME}\n1250 out {OUT_STATE}\n1300 in {}\n",
        state_with_byte(0x11)
    );
    let mut h = connected(0x02, &rest).await;
    h.at(1_000).await;
    assert_eq!(
        h.set(GAME).await.await.unwrap(),
        Ok(WriteOutcome::Confirmed)
    );
    assert_eq!(shown(&h), Some(WriteState::Confirmed(Immersive::Game)));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
