//! One scripted session per status layout: the first status, a push and a write with read-back,
//! for the models the Buds Pro session did not read before (the first Buds, Buds+, Buds Live,
//! Buds2, Buds2 Pro, Buds FE and the later models).
//!
//! The statuses are the recordings GalaxyBudsClient tests its parser with, as PairFree keeps them in
//! `data/samsung/test_vectors.json` (PairFree 46e760b, GalaxyBudsClient 754b6fd,
//! `<Model>/ExtendedStatusUpdateTests.cs`): the earbuds' own frames, with the values PairFree lists
//! for them. The pushes, acknowledgements and our requests are laid out per the upstream encoders
//! (BudsLink galaxyBudsSocket.js, c7d169b) and PairFree `data/samsung/messages.json`: 0x80 sets
//! ambient sound on or off (Buds, Buds+), 0x98 noise cancelling on or off (Buds Live), 129 and 155
//! (0x81, 0x9B) are the updates after a change by touch, 66 (0x42) the acknowledgement. Not
//! tested on hardware: no capture of any of these models exists in this project.
//!
//! Lockstep replay makes every request part of the expectation: anything sent that the script does
//! not list is a mismatch, and so is a request that is missing.

use dc_protocol::galaxy::messages::{GalaxyEq, NoiseControl, Request};

use super::*;

mod more;

// derived-doc: PairFree data/samsung/test_vectors.json (46e760b), `SM-R170`, revision 3.
// L70 R95, no case, ambient sound off.
const BUDS: &str = "fe0112610300465f0100000000020107002201a575ee";
// derived-doc: the same file, `SM-R175` (Buds+), revision 13. L87 R84, case 101 (no reading).
const PLUS: &str = "fd1b10610d00575401001165000000030022010401040100000003001e55dd";
// derived-doc: the same file, `SM-R180` (Buds Live), revision 9. L15 R97, case 100, noise
// cancelling on.
const LIVE: &str = "fd1c106109010f610100116400000022010017011701000003001000000281dd";
// derived-doc: the same file, `SM-R190` (Buds Pro), revision 10. L89 R94, case 100, noise control off.
const PRO: &str =
    "fd290c610a02595e010113640001002200002a012a0101000355000201000002001000010000220200009d24dd";
// derived-doc: the same file, `SM-R177` (Buds2), revision 10. L100 R100, case 51, noise cancelling,
// nothing charging.
const BUDS2: &str =
    "fd2810610a0364640101113300033f2201003c013c0102000366000100100000000011020101000000bea3dd";
// derived-doc: the same file, `SM-R510` (Buds2 Pro), revision 13. L100 R100, case 88, noise control
// off, nothing charging.
const BUDS2_PRO: &str = "fd3100610d046464010033580001bf220001460146010000033500030010010101013203010101000cae0100030001000101b637dd";
// derived-doc: the same file, `SM-R400N` (Buds FE), revision 2. L58 R89, case 0 (no reading), noise
// control off, nothing charging.
const FE: &str = "fd31106102063a590100110000008f3300004a014a01030004650001001000000101110300000000e80300009d0e1d005000c2cfdd";

fn model_of(id: GalaxyModelId) -> &'static GalaxyModel {
    GALAXY_MODELS.iter().find(|m| m.id == id).unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The payload of a recorded frame: what is between its id and its CRC, in either framing.
fn payload_of(frame_hex: &str) -> Vec<u8> {
    let bytes = unhex(frame_hex);
    bytes
        .get(4..bytes.len().saturating_sub(3))
        .unwrap()
        .to_vec()
}

/// A fixture frame of `model`'s framing.
fn wire(model: &GalaxyModel, id: u8, payload: &[u8]) -> String {
    let frame = Frame {
        id,
        payload: payload.to_vec(),
    };
    hex_of(&encode(Framing::of(&model.caps), &frame).unwrap())
}

/// The init exchange of `model`: our 0x61, its recorded status at 40 ms, our manager info and, for
/// a model whose reply is decoded, our 0x26 (not for the first Buds and the Buds3 and later, whose
/// reply is not decoded), our 0x69 for a model with an own equalizer curve, then `tail`.
fn script(model: &GalaxyModel, status: &str, tail: &str) -> String {
    let all_data = if Request::AllData.frame(model).is_ok() {
        format!("41 out {}\n", wire(model, 0x26, &[]))
    } else {
        String::new()
    };
    let curves = if Request::Curves.frame(model).is_ok() {
        format!("41 out {}\n", wire(model, 0x69, &[]))
    } else {
        String::new()
    };
    format!(
        "# provenance: derived-doc\n0 out {}\n40 in {}\n41 out {}\n{all_data}{curves}{tail}",
        wire(model, 0x61, &[]),
        hex_of(&unhex(status)),
        wire(model, 0x88, &[0x01, 0x01, 0x22]),
    )
}

async fn session(id: GalaxyModelId, status: &str, tail: &str) -> Harness {
    let model = model_of(id);
    start_model(&script(model, status, tail), model, None).await
}

fn has_left_battery(s: &DeviceSnapshot) -> bool {
    matches!(part_battery(s, Part::Left), Some(Reading::Value { .. }))
}

fn charged(percent: u8, charging: bool) -> Battery {
    Battery {
        percent: Percent::new(percent).unwrap(),
        charging: Some(charging),
    }
}

fn level(s: &DeviceSnapshot, part: Part) -> Option<Battery> {
    part_battery(s, part)?.value().copied()
}

fn mode(s: &DeviceSnapshot) -> Reading<WriteState<NoiseControl>> {
    s.galaxy.as_ref().unwrap().noise_control.clone()
}

fn nc(mode: NoiseControl) -> Setting {
    Setting::Galaxy(GalaxySetting::NoiseControl(mode))
}

async fn quiet(h: &Harness, at: u64) {
    h.at(at).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

fn no_reading() -> Reading<Battery> {
    Reading::Error(ReadError::NotReported)
}

// ---- the first status, per layout ----------------------------------------------------------

// Legacy layout: the first Buds have no case battery, so no case part, and no charging state.
#[tokio::test(start_paused = true)]
async fn the_first_buds_read_two_batteries_and_no_case() {
    let mut h = session(GalaxyModelId::Buds, BUDS, "").await;
    let s = h.until("the first status", has_left_battery).await;
    assert_eq!(s.parts, &[Part::Left, Part::Right]);
    assert_eq!(s.battery.len(), 2);
    assert_eq!(level(&s, Part::Left), Some(battery(70)));
    assert_eq!(level(&s, Part::Right), Some(battery(95)));
    assert_eq!(part_battery(&s, Part::Case), None);
    quiet(&h, 5_000).await;
}

// Find my earbuds on the first Buds, whose wear byte has no code for "not connected" and none for
// what it does not list. provenance: the ids 0xA0 and 0xA1 as in `find.rs`; a battery of 0 is an
// earbud that is not connected (derived-upstream, BudsLink `_processBattery` :251-262, c7d169b); the
// wear bytes 0, 1, 16 and 17 are BudsLink's and PairFree's (dc-protocol `legacy_wear`), 2 is nobody's.
#[tokio::test(start_paused = true)]
async fn the_first_buds_do_not_beep_when_an_earbud_may_be_worn() {
    use crate::galaxy_snapshot::{GALAXY_FIND_WEAR_NOT_KNOWN, WearState};
    use crate::oppo::FindAction;

    let model = model_of(GalaxyModelId::Buds);
    let push = |left, right, wear| wire(model, 0x60, &[0, left, right, 1, 0, wear]);
    let (start, stop) = (wire(model, 0xA0, &[]), wire(model, 0xA1, &[]));
    let set = |action| Setting::Galaxy(GalaxySetting::Find(action));
    let not_known = Err(ApiError::NotSupported {
        reason: GALAXY_FIND_WEAR_NOT_KNOWN,
    });
    for (left, right, wear) in [(0, 95, 0), (70, 0, 0), (70, 95, 2)] {
        // Both were out in a push before, so an old reading would allow it.
        let tail = format!(
            "500 in {}\n600 in {}\n",
            push(70, 95, 0),
            push(left, right, wear)
        );
        let h = session(GalaxyModelId::Buds, BUDS, &tail).await;
        h.at(1_000).await;
        let answer = h.set(set(FindAction::Start)).await.await.unwrap();
        assert_eq!(answer, not_known, "{left} {right} {wear}");
        quiet(&h, 10_000).await;
    }
    // While they beep, the byte nobody lists sends one stop; an earbud that goes away sends none.
    let tail = format!(
        "500 in {}\n1000 out {start}\n2000 in {}\n3000 in {}\n3000 out {stop}\n4000 in {}\n",
        push(70, 95, 0),
        push(0, 95, 0),
        push(70, 95, 2),
        push(70, 95, 2),
    );
    let h = session(GalaxyModelId::Buds, BUDS, &tail).await;
    h.at(1_000).await;
    let answer = h.set(set(FindAction::Start)).await.await.unwrap();
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    h.at(2_500).await;
    let wear = h.state.borrow().galaxy.clone().unwrap().wear;
    let left = wear.iter().find(|w| w.part == Part::Left).unwrap();
    assert_eq!(left.reading.value(), Some(&WearState::Disconnected));
    quiet(&h, 30_000).await;
    let find = h.state.borrow().galaxy.as_ref().unwrap().find;
    let sent_at = ms(1000);
    assert_eq!(find, crate::FindSound::StopNotConfirmed { sent_at });
}

// Plus layout: a case byte above 100 is no reading, never a percentage.
#[tokio::test(start_paused = true)]
async fn the_plus_case_above_100_is_not_reported() {
    let mut h = session(GalaxyModelId::BudsPlus, PLUS, "").await;
    let s = h.until("the first status", has_left_battery).await;
    assert_eq!(level(&s, Part::Left), Some(battery(87)));
    assert_eq!(level(&s, Part::Right), Some(battery(84)));
    assert_eq!(part_battery(&s, Part::Case), Some(&no_reading()));
    quiet(&h, 5_000).await;
}

// Live layout: three batteries, no charging state.
#[tokio::test(start_paused = true)]
async fn the_live_reads_three_batteries() {
    let mut h = session(GalaxyModelId::BudsLive, LIVE, "").await;
    let s = h.until("the first status", has_left_battery).await;
    assert_eq!(level(&s, Part::Left), Some(battery(15)));
    assert_eq!(level(&s, Part::Right), Some(battery(97)));
    assert_eq!(level(&s, Part::Case), Some(battery(100)));
    quiet(&h, 5_000).await;
}

// Pro layout, from the recording instead of our own frame: the mode byte and no charging.
#[tokio::test(start_paused = true)]
async fn the_pro_recording_reads_the_mode_and_no_charging() {
    let mut h = session(GalaxyModelId::BudsPro, PRO, "").await;
    let s = h.init_done().await;
    assert_eq!(level(&s, Part::Left), Some(battery(89)));
    assert_eq!(level(&s, Part::Right), Some(battery(94)));
    assert_eq!(level(&s, Part::Case), Some(battery(100)));
    assert_eq!(mode(&s), confirmed(NoiseControl::Off, snapshot_at(40)));
    quiet(&h, 5_000).await;
}

// Buds2 layout, revision 10: the charging byte is there and says nothing is charging.
#[tokio::test(start_paused = true)]
async fn the_buds2_status_says_what_is_charging() {
    let mut h = session(GalaxyModelId::Buds2, BUDS2, "").await;
    let s = h.init_done().await;
    assert_eq!(level(&s, Part::Left), Some(charged(100, false)));
    assert_eq!(level(&s, Part::Right), Some(charged(100, false)));
    assert_eq!(level(&s, Part::Case), Some(charged(51, false)));
    assert_eq!(
        mode(&s),
        confirmed(NoiseControl::NoiseReduction, snapshot_at(40))
    );
    quiet(&h, 5_000).await;
}

// Buds2 Pro layout, revision 13.
#[tokio::test(start_paused = true)]
async fn the_buds2_pro_status_says_what_is_charging() {
    let mut h = session(GalaxyModelId::Buds2Pro, BUDS2_PRO, "").await;
    let s = h.init_done().await;
    assert_eq!(level(&s, Part::Left), Some(charged(100, false)));
    assert_eq!(level(&s, Part::Right), Some(charged(100, false)));
    assert_eq!(level(&s, Part::Case), Some(charged(88, false)));
    assert_eq!(mode(&s), confirmed(NoiseControl::Off, snapshot_at(40)));
    quiet(&h, 5_000).await;
}

// Fe layout: a case at 0 is no case reading.
#[tokio::test(start_paused = true)]
async fn the_fe_case_at_0_is_not_reported() {
    let mut h = session(GalaxyModelId::BudsFe, FE, "").await;
    let s = h.init_done().await;
    assert_eq!(level(&s, Part::Left), Some(charged(58, false)));
    assert_eq!(level(&s, Part::Right), Some(charged(89, false)));
    assert_eq!(part_battery(&s, Part::Case), Some(&no_reading()));
    assert_eq!(mode(&s), confirmed(NoiseControl::Off, snapshot_at(40)));
    quiet(&h, 5_000).await;
}

// Later layout: the bytes of the Buds FE recording read as a Buds3's, not a Buds3 recording (none exists). The charging byte is 43 on
// both in Samsung's own apps (PairFree 67877f4, docs/samsung/PROTOCOL.md L412, L441), and the recording has 0 there. The Buds3,
// which does not answer 0x26, is not sent it (the script has no such line).
#[tokio::test(start_paused = true)]
async fn the_later_layout_has_batteries_and_charging() {
    let mut h = session(GalaxyModelId::Buds3, FE, "").await;
    let s = h.until("the first status", has_left_battery).await;
    assert_eq!(level(&s, Part::Left), Some(charged(58, false)));
    assert_eq!(level(&s, Part::Right), Some(charged(89, false)));
    assert_eq!(part_battery(&s, Part::Case), Some(&no_reading()));
    // the firmware is not read: no 0x26 is sent to a model that does not answer it
    assert_eq!(s.firmware, Reading::Error(ReadError::NotReported));
    quiet(&h, 5_000).await;
}

// ---- pushes ------------------------------------------------------------------------------------

// Buds2: a 0x60 push says what is charging; a later status of a revision that has no charging byte
// says nothing, and the answer is "unknown", not the old "charging" and not "not charging". The
// battery of a part is replaced as a whole with the time of its message (rule A2), so a flag from
// an earlier message is never shown beside a newer percentage.
#[tokio::test(start_paused = true)]
async fn a_status_without_charging_does_not_keep_or_invent_a_flag() {
    // byte 0 is the revision: 9 has no charging byte (BudsLink `rev >= 10`, c7d169b)
    let mut older = payload_of(BUDS2);
    older[0] = 9;
    let model = model_of(GalaxyModelId::Buds2);
    let tail = format!(
        "900 in {}\n2000 in {}\n",
        wire(model, 0x60, &[0, 50, 60, 0, 0, 0x11, 70, 0x14]),
        wire(model, 0x61, &older),
    );
    let mut h = session(GalaxyModelId::Buds2, BUDS2, &tail).await;
    h.init_done().await;
    let pushed = h
        .until("the battery push", |s| {
            level(s, Part::Left).is_some_and(|b| b.percent == Percent::new(50).unwrap())
        })
        .await;
    // derived-upstream: _processBattery :251-293 (bit 4 left, bit 2 right, bit 0 case), c7d169b
    assert_eq!(
        part_battery(&pushed, Part::Left),
        Some(&Reading::Value {
            value: charged(50, true),
            freshness: live_at(900),
        })
    );
    assert_eq!(level(&pushed, Part::Right), Some(charged(60, true)));
    assert_eq!(level(&pushed, Part::Case), Some(charged(70, false)));
    let later = h
        .until("the status", |s| {
            level(s, Part::Left).is_some_and(|b| b.percent == Percent::new(100).unwrap())
        })
        .await;
    assert_eq!(
        part_battery(&later, Part::Left),
        Some(&Reading::Value {
            value: battery(100),
            freshness: live_at(2000),
        })
    );
    assert_eq!(level(&later, Part::Right), Some(battery(100)));
    assert_eq!(level(&later, Part::Case), Some(battery(51)));
    quiet(&h, 5_000).await;
}

// Buds2: the 0x60 push has no revision of its own, and its charging byte means something only from
// revision 10. After a revision 9 status it is dropped and charging stays unknown.
#[tokio::test(start_paused = true)]
async fn a_charging_byte_is_ignored_when_the_last_status_was_an_older_revision() {
    let mut older = payload_of(BUDS2);
    older[0] = 9;
    let model = model_of(GalaxyModelId::Buds2);
    let tail = format!(
        "900 in {}\n",
        wire(model, 0x60, &[0, 50, 60, 0, 0, 0x11, 70, 0x14]),
    );
    let status = wire(model, 0x61, &older).replace(' ', "");
    let mut h = session(GalaxyModelId::Buds2, &status, &tail).await;
    h.init_done().await;
    let pushed = h
        .until("the battery push", |s| {
            level(s, Part::Left).is_some_and(|b| b.percent == Percent::new(50).unwrap())
        })
        .await;
    assert_eq!(level(&pushed, Part::Left), Some(battery(50)));
    assert_eq!(level(&pushed, Part::Case), Some(battery(70)));
    quiet(&h, 5_000).await;
}

// Buds: a model with no case battery never gets a case part, and an on/off push (0x81) is the mode.
#[tokio::test(start_paused = true)]
async fn the_first_buds_ambient_push_is_the_mode() {
    let model = model_of(GalaxyModelId::Buds);
    let tail = format!(
        "500 in {}\n600 in {}\n800 in {}\n",
        wire(model, 0x81, &[1]),
        // a 0x60 as the first Buds send it: left, right and the wear (17, both worn), no case
        wire(model, 0x60, &[0, 40, 50, 0, 0, 0x11, 0, 0]),
        // the 0x77 of the mode byte is not what this model sends: nothing is read from it
        wire(model, 0x77, &[1]),
    );
    let mut h = session(GalaxyModelId::Buds, BUDS, &tail).await;
    let s = h
        .until("the ambient push", |s| {
            mode(s) == confirmed(NoiseControl::Ambient, live_at(500))
        })
        .await;
    assert_eq!(part_battery(&s, Part::Case), None);
    let s = h
        .until("the battery push", |s| {
            level(s, Part::Left) == Some(battery(40))
        })
        .await;
    assert_eq!(level(&s, Part::Right), Some(battery(50)));
    assert_eq!(part_battery(&s, Part::Case), None);
    h.at(1_000).await;
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::Ambient, live_at(500))
    );
    quiet(&h, 5_000).await;
}

// Buds+: 0x81 off is the mode "off"; its 0x60 carries the case.
#[tokio::test(start_paused = true)]
async fn the_plus_ambient_push_is_the_mode_and_the_battery_push_has_a_case() {
    let model = model_of(GalaxyModelId::BudsPlus);
    let tail = format!(
        "500 in {}\n600 in {}\n",
        wire(model, 0x81, &[1]),
        wire(model, 0x60, &[0, 40, 50, 0, 0, 0x11, 60, 0]),
    );
    let mut h = session(GalaxyModelId::BudsPlus, PLUS, &tail).await;
    h.until("the ambient push", |s| {
        mode(s) == confirmed(NoiseControl::Ambient, live_at(500))
    })
    .await;
    let s = h
        .until("the battery push", |s| {
            level(s, Part::Case) == Some(battery(60))
        })
        .await;
    assert_eq!(level(&s, Part::Left), Some(battery(40)));
    assert_eq!(level(&s, Part::Right), Some(battery(50)));
    quiet(&h, 5_000).await;
}

// Live: 0x9B is noise cancelling on or off; 0x81 is not this model's and changes nothing.
#[tokio::test(start_paused = true)]
async fn the_live_noise_cancelling_push_is_the_mode() {
    let model = model_of(GalaxyModelId::BudsLive);
    let tail = format!(
        "500 in {}\n700 in {}\n900 in {}\n",
        wire(model, 0x9B, &[1]),
        wire(model, 0x81, &[1]),
        wire(model, 0x9B, &[0]),
    );
    let mut h = session(GalaxyModelId::BudsLive, LIVE, &tail).await;
    h.until("noise cancelling on", |s| {
        mode(s) == confirmed(NoiseControl::NoiseReduction, live_at(500))
    })
    .await;
    // the 0x81 at 700 is ignored: the mode is the one of 500 until the 0x9B of 900
    h.at(800).await;
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::NoiseReduction, live_at(500))
    );
    h.until("noise cancelling off", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(900))
    })
    .await;
    quiet(&h, 5_000).await;
}

// ---- writes with read-back -----------------------------------------------------------------

// Buds: ambient sound is set with 0x80. No source says what its acknowledgement holds, so an
// acknowledgement alone confirms nothing, so none is scripted; the 0x81 update does. The mode is
// first delivered by a push, so the write has a value to build on whatever the first status said
// of it.
#[tokio::test(start_paused = true)]
async fn the_first_buds_ambient_write_is_confirmed_by_the_update_not_the_acknowledgement() {
    let model = model_of(GalaxyModelId::Buds);
    let tail = format!(
        "500 in {}\n1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x81, &[0]),
        wire(model, 0x80, &[1]),
        wire(model, 0x61, &[]),
        wire(model, 0x81, &[1]),
    );
    let mut h = session(GalaxyModelId::Buds, BUDS, &tail).await;
    h.until("the ambient push", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(500))
    })
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::Ambient, live_at(1100))
    );
    quiet(&h, 8_000).await;
}

// Buds+: the same set, confirmed by the 0x81 update.
#[tokio::test(start_paused = true)]
async fn the_plus_ambient_write_is_confirmed_by_the_update() {
    let model = model_of(GalaxyModelId::BudsPlus);
    let tail = format!(
        "500 in {}\n1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x81, &[0]),
        wire(model, 0x80, &[1]),
        wire(model, 0x61, &[]),
        wire(model, 0x81, &[1]),
    );
    let mut h = session(GalaxyModelId::BudsPlus, PLUS, &tail).await;
    h.until("the ambient push", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(500))
    })
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::Ambient, live_at(1100))
    );
    quiet(&h, 8_000).await;
}

// Live: noise cancelling is set with 0x98 and confirmed by the 0x9B update.
#[tokio::test(start_paused = true)]
async fn the_live_noise_cancelling_write_is_confirmed_by_the_update() {
    let model = model_of(GalaxyModelId::BudsLive);
    let tail = format!(
        "500 in {}\n1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x9B, &[0]),
        wire(model, 0x98, &[1]),
        wire(model, 0x61, &[]),
        wire(model, 0x9B, &[1]),
    );
    let mut h = session(GalaxyModelId::BudsLive, LIVE, &tail).await;
    h.until("noise cancelling off", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(500))
    })
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::NoiseReduction, live_at(1100))
    );
    quiet(&h, 8_000).await;
}

// Live: an update that says the opposite of the request ends the write not confirmed, and the
// reading shows what the earbuds say.
#[tokio::test(start_paused = true)]
async fn a_live_update_that_differs_does_not_confirm() {
    let model = model_of(GalaxyModelId::BudsLive);
    let tail = format!(
        "500 in {}\n1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x9B, &[0]),
        wire(model, 0x98, &[1]),
        wire(model, 0x61, &[]),
        wire(model, 0x9B, &[0]),
    );
    let mut h = session(GalaxyModelId::BudsLive, LIVE, &tail).await;
    h.until("noise cancelling off", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(500))
    })
    .await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    quiet(&h, 8_000).await;
}

// Buds2: the mode byte (0x78) and its acknowledgement, as on the Pro.
#[tokio::test(start_paused = true)]
async fn the_buds2_mode_write_is_confirmed_by_its_acknowledgement() {
    let model = model_of(GalaxyModelId::Buds2);
    let tail = format!(
        "1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x78, &[2]),
        wire(model, 0x61, &[]),
        wire(model, 0x42, &[0x78, 2]),
    );
    let mut h = session(GalaxyModelId::Buds2, BUDS2, &tail).await;
    h.init_done().await;
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Ambient)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    assert_eq!(
        mode(&h.state.borrow()),
        confirmed(NoiseControl::Ambient, live_at(1100))
    );
    quiet(&h, 8_000).await;
}

// Buds3 (later layout): a mode it has is written with 0x78; one the sources disagree on (ambient sound) is
// refused before a byte is sent.
#[tokio::test(start_paused = true)]
async fn the_buds3_writes_a_mode_it_has_and_refuses_one_it_lacks() {
    let model = model_of(GalaxyModelId::Buds3);
    let tail = format!(
        "500 in {}\n1000 out {}\n1000 out {}\n1100 in {}\n",
        wire(model, 0x77, &[0]),
        wire(model, 0x78, &[1]),
        wire(model, 0x61, &[]),
        wire(model, 0x42, &[0x78, 1]),
    );
    let mut h = session(GalaxyModelId::Buds3, FE, &tail).await;
    h.until("the mode push", |s| {
        mode(s) == confirmed(NoiseControl::Off, live_at(500))
    })
    .await;
    h.at(900).await;
    let refused = h.set(nc(NoiseControl::Ambient)).await;
    let refused = refused.await.unwrap();
    // The sources disagree on the Buds3's ambient mode (send_gate.rs `Disputes::ambient_mode`:
    // BudsLink lacks it, GalaxyBudsClient lists it), so nothing is sent: not ported yet.
    assert!(
        matches!(refused, Err(ApiError::NotSupported { .. })),
        "ambient sound on the Buds3 is refused as disputed, got {refused:?}"
    );
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    quiet(&h, 8_000).await;
}

// A mode a model lacks is refused with nothing sent: the Buds have no noise cancelling.
#[tokio::test(start_paused = true)]
async fn the_first_buds_refuse_noise_cancelling() {
    let mut h = session(GalaxyModelId::Buds, BUDS, "").await;
    h.until("the first status", has_left_battery).await;
    let answer = h.set(nc(NoiseControl::NoiseReduction)).await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            model: "Galaxy Buds",
            ..
        })
    ));
    quiet(&h, 5_000).await;
}

// A write the protocol does not encode is an honest `NotSupported`, with nothing sent: only one source has the form of the Buds3's
// touch lock. (Moved from the Buds2, whose form a real pair has shown.)
#[tokio::test(start_paused = true)]
async fn a_write_the_protocol_refuses_is_not_supported() {
    let mut h = session(GalaxyModelId::Buds3, FE, "").await;
    h.until("the first status", has_left_battery).await;
    let lock = h.set(Setting::Galaxy(GalaxySetting::TouchLock(true))).await;
    assert_eq!(
        lock.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: "this model's form of this setting is not supported yet"
        })
    );
    quiet(&h, 5_000).await;
}

// The equalizer on a model without two sources: refused with its reason, nothing sent.
// (Moved from the Buds2 and then from the Buds Live, which take it now.)
#[tokio::test(start_paused = true)]
async fn the_first_buds_refuse_the_equalizer_and_nothing_is_sent() {
    let mut h = session(GalaxyModelId::Buds, BUDS, "").await;
    h.init_done().await;
    let answer = h.set(eq_setting(GalaxyEq::BassBoost)).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::NotSupported {
            reason: crate::GALAXY_EQ_OFF
        })
    );
    quiet(&h, 5_000).await;
}

// ---- the equalizer (0x86) --------------------------------------------------------------------

// observed: dc-protocol galaxy/captures/buds2_equalizer.txt, a real Galaxy Buds2: the write of bass
// boost and of treble boost, and the acknowledgement of each.
const SET_BASS: &str = "fd 04 00 86 01 1f a1 dd";
const ACK_BASS: &str = "fd 05 54 42 86 01 d2 d2 dd";
const ACK_TREBLE: &str = "fd 05 54 42 86 05 56 92 dd";

fn eq_setting(eq: GalaxyEq) -> Setting {
    Setting::Galaxy(GalaxySetting::Eq(eq))
}

fn eq(h: &Harness) -> Reading<WriteState<GalaxyEq>> {
    h.state.borrow().galaxy.as_ref().unwrap().eq.clone()
}

/// A Buds2 link on Dynamic (byte 9 of [`BUDS2`] is 3) that is asked for bass boost at 1 s and then
/// gets `replies`.
async fn bass_boost_on_a_buds2(replies: &str) -> (Harness, Result<WriteOutcome, ApiError>) {
    let model = model_of(GalaxyModelId::Buds2);
    let tail = format!(
        "1000 out {SET_BASS}\n1000 out {}\n{replies}",
        wire(model, 0x61, &[])
    );
    let mut h = session(GalaxyModelId::Buds2, BUDS2, &tail).await;
    h.init_done().await;
    assert_eq!(eq(&h), confirmed(GalaxyEq::Dynamic, snapshot_at(40)));
    h.at(1_000).await;
    let answer = h.set(eq_setting(GalaxyEq::BassBoost)).await;
    let answer = answer.await.unwrap();
    (h, answer)
}

// Rule H5: the acknowledgement that names 0x86 and the preset is what the earbuds are seen to send.
#[tokio::test(start_paused = true)]
async fn the_buds2_equalizer_write_is_confirmed_by_its_acknowledgement() {
    let (h, answer) = bass_boost_on_a_buds2(&format!("1100 in {ACK_BASS}\n")).await;
    assert_eq!(answer, Ok(WriteOutcome::Confirmed));
    assert_eq!(eq(&h), confirmed(GalaxyEq::BassBoost, live_at(1_100)));
    quiet(&h, 8_000).await;
}

// The acknowledgement of another preset, and one with no value, confirm nothing.
#[tokio::test(start_paused = true)]
async fn another_equalizer_acknowledgement_does_not_confirm() {
    let empty = wire(model_of(GalaxyModelId::Buds2), 0x42, &[0x86]);
    for reply in [ACK_TREBLE, empty.as_str()] {
        let (h, answer) = bass_boost_on_a_buds2(&format!("1100 in {reply}\n")).await;
        assert_eq!(answer, Ok(WriteOutcome::NotConfirmed), "{reply}");
        quiet(&h, 12_000).await;
    }
}

// Silence is not success, and the write is not sent again.
#[tokio::test(start_paused = true)]
async fn an_unanswered_equalizer_write_is_not_confirmed() {
    let (h, answer) = bass_boost_on_a_buds2("").await;
    assert_eq!(answer, Ok(WriteOutcome::NotConfirmed));
    quiet(&h, 12_000).await;
}

// A code we have no name for (6 is the custom curve on the Buds4 family) is refused, nothing sent.
#[tokio::test(start_paused = true)]
async fn an_unknown_equalizer_value_is_not_sent() {
    let mut h = session(GalaxyModelId::Buds2, BUDS2, "").await;
    h.init_done().await;
    let answer = h.set(eq_setting(GalaxyEq::Unknown(6))).await;
    assert_eq!(
        answer.await.unwrap(),
        Err(ApiError::InvalidValue { what: "equalizer" })
    );
    quiet(&h, 5_000).await;
}

// provenance: derived-upstream: GalaxyBudsClient (9896f5e), Buds4Pro_rev4.bin, the frame recorded from
// a Buds4 Pro: noise cancelling; cycle left noise cancelling and ambient, right noise cancelling and
// adaptive (Buds4Pro/ExtendedStatusUpdateTests.cs:175-191).
const BUDS4_PRO: &str = "fd411061040d4659010111000000ff220100670167010700049a00020410000000001102000000000000000000000000000000000101000000ff01010000000c00013825dd";

// Adaptive is mode 3 of 0x78 (BudsLink galaxyBudsConfig.js:127-132, a7fce99; GalaxyBudsClient
// Constants.cs:368-378, 9896f5e) and the acknowledgement carries the mode; the cycle is two bytes, left
// then right, and its acknowledgement echoes them (TouchAndHoldNoiseControlsAckParameter.cs:18-22).
#[tokio::test(start_paused = true)]
async fn the_buds4_pro_reads_and_writes_adaptive() {
    use dc_protocol::galaxy::messages::{CycleSet, NoiseCycle};

    let model = model_of(GalaxyModelId::Buds4Pro);
    let tail = format!(
        "1000 out {}\n1000 out {}\n1100 in {}\n9000 out {}\n9000 out {}\n9100 in {}\n",
        wire(model, 0x78, &[3]),
        wire(model, 0x61, &[]),
        wire(model, 0x42, &[0x78, 3]),
        wire(model, 0x79, &[10, 9]),
        wire(model, 0x61, &[]),
        wire(model, 0x42, &[0x79, 10, 9]),
    );
    let mut h = session(GalaxyModelId::Buds4Pro, BUDS4_PRO, &tail).await;
    let s = h.until("the first status", has_left_battery).await;
    let anc = |ambient, adaptive| CycleSet {
        off: false,
        ambient,
        anc: true,
        adaptive,
    };
    let (ambient, adaptive) = (anc(true, false), anc(false, true));
    assert_eq!(
        s.galaxy.as_ref().unwrap().noise_cycle,
        confirmed(
            NoiseCycle {
                left: ambient,
                right: adaptive,
            },
            snapshot_at(40)
        )
    );
    h.at(1_000).await;
    let answer = h.set(nc(NoiseControl::Adaptive)).await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    h.at(9_000).await;
    let swapped = NoiseCycle {
        left: adaptive,
        right: ambient,
    };
    let answer = h
        .set(Setting::Galaxy(GalaxySetting::NoiseCycle(swapped)))
        .await;
    assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
    quiet(&h, 16_000).await;
}

// send_gate.rs: adaptive on the Buds3 and Buds3 FE is refused with nothing sent (the Buds3 Pro takes
// it, see mode_tests.rs).
#[tokio::test(start_paused = true)]
async fn the_buds3_and_buds3_fe_refuse_adaptive() {
    for id in [GalaxyModelId::Buds3, GalaxyModelId::Buds3Fe] {
        let mut h = session(id, FE, "").await;
        h.until("the first status", has_left_battery).await;
        let answer = h.set(nc(NoiseControl::Adaptive)).await;
        assert!(
            matches!(answer.await.unwrap(), Err(ApiError::NotSupported { .. })),
            "{id:?}"
        );
        quiet(&h, 5_000).await;
    }
}

fn low_latency(s: &DeviceSnapshot) -> Reading<WriteState<bool>> {
    s.galaxy.as_ref().unwrap().low_latency.clone()
}

fn set_low_latency(on: bool) -> Setting {
    Setting::Galaxy(GalaxySetting::LowLatency(on))
}

// Low latency: one byte with 0x85, confirmed by the extended status alone (no acknowledgement here).
// derived-doc: GalaxyBudsClient SppMessageEnums.cs:163 and ExtendedStatusUpdateDecoder.cs:299 (Buds+,
// byte 10), :340 (later, byte 8), 9896f5e; PairFree docs/samsung/PROTOCOL.md:412-414, 0ebba78. The
// recordings hold 0 there, so the 1 is a change.
#[tokio::test(start_paused = true)]
async fn a_low_latency_write_is_confirmed_by_the_next_status() {
    for (id, status, at) in [
        (GalaxyModelId::BudsPlus, PLUS, 10),
        (GalaxyModelId::BudsLive, LIVE, 8),
        (GalaxyModelId::Buds2Pro, BUDS2_PRO, 8),
        // Samsung's app alone, since 2026-12-26 (send_gate.rs `LOW_LATENCY_BASIS`).
        (GalaxyModelId::BudsFe, FE, 8),
    ] {
        let model = model_of(id);
        let mut reply = payload_of(status);
        assert_eq!(reply[at], 0);
        reply[at] = 1;
        let tail = format!(
            "1000 out {}\n1000 out {}\n1100 in {}\n",
            wire(model, 0x85, &[1]),
            wire(model, 0x61, &[]),
            wire(model, 0x61, &reply),
        );
        let mut h = session(id, status, &tail).await;
        h.init_done().await;
        h.at(1_000).await;
        assert_eq!(
            low_latency(&h.state.borrow()),
            confirmed(false, snapshot_at(40))
        );
        let answer = h.set(set_low_latency(true)).await;
        assert_eq!(answer.await.unwrap(), Ok(WriteOutcome::Confirmed));
        assert_eq!(
            low_latency(&h.state.borrow()),
            confirmed(true, snapshot_at(1100))
        );
        quiet(&h, 8_000).await;
    }
}

// Only another client has the switch for the Buds4 (send_gate.rs `Disputes::low_latency`; the Buds FE stood here until 2026-12-26):
// the value is read, the write is refused and nothing is sent.
#[tokio::test(start_paused = true)]
async fn a_single_source_low_latency_write_is_refused_and_still_read() {
    for (id, status) in [(GalaxyModelId::Buds4, FE)] {
        let mut h = session(id, status, "").await;
        h.init_done().await;
        assert_eq!(
            low_latency(&h.state.borrow()),
            confirmed(false, snapshot_at(40))
        );
        let answer = h.set(set_low_latency(true)).await;
        assert_eq!(
            answer.await.unwrap(),
            Err(ApiError::NotSupported {
                reason: "this model's form of this setting is not supported yet"
            })
        );
        quiet(&h, 5_000).await;
    }
}

// 0x85 is the voice focus on the first Buds: no reading, no write, nothing sent.
#[tokio::test(start_paused = true)]
async fn the_first_buds_have_no_low_latency() {
    let mut h = session(GalaxyModelId::Buds, BUDS, "").await;
    let s = h.until("the first status", has_left_battery).await;
    assert!(matches!(low_latency(&s), Reading::Unsupported { .. }));
    let answer = h.set(set_low_latency(true)).await;
    assert!(matches!(
        answer.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            model: "Galaxy Buds",
            ..
        })
    ));
    quiet(&h, 5_000).await;
}
