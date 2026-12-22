//! The settings read at init after the first release: voice notifications, DSEE, pause when taken
//! off, auto power off, speak-to-chat, its configuration and the paired hosts.
//!
//! The replies come from the init fixture (`xm4_init_derived.txt` ends with the settings reads) and
//! from two complete streams for the cases it cannot give. Every reply value below is
//! derived-upstream: it is decoded from bytes laid out as the upstream parse function reads them
//! (BudsLink c7d169b), with the parse function named at each assertion.

use dc_core::WriteState;
use dc_protocol::sony::scrub::{ScrubRules, Scrubber};
use dc_transport::{Dir, parse, render};

use super::*;
use crate::{
    AutoPowerOff, PairedHost, PowerOffTime, Speak2ChatSensitivity, Speak2ChatTimeout,
    SpeakToChatConfig,
};

const NO_DSEE_INIT: &str =
    include_str!("../../../../tests/fixtures/xm4_settings_no_dsee_derived.txt");
const HOSTS_INIT: &str = include_str!("../../../../tests/fixtures/xm4_settings_hosts_derived.txt");
const XM3_INIT: &str = include_str!("../../../../tests/fixtures/xm3_settings_init_derived.txt");

/// Addresses and names the paired-host reply in the XM4 tail carries (made up).
const HOST_ADDRESSES: [&str; 2] = ["02:00:00:aa:00:01", "02:00:00:aa:00:02"];
const HOST_NAMES: [&str; 2] = ["Test Laptop", "Test Phone"];

// derived-upstream: sonySocketV1.js:_parsePausewhenTakenOff notification layout F9 03 00 <v>
// (NTFY_SYSTEM_PARAM), c7d169b; device seq 1 (the 7th reply of the tail was seq 0), acknowledged
// with seq 0; frame computed by hand with a scratch script written from _encodeSonyMessage.
const NTFY_PAUSE_OFF: &str = "2000 in 3e 0c 01 00 00 00 04 f9 03 00 00 0d 3c\n\
2000 out 3e 01 00 00 00 00 00 01 3c\n";

fn xm4_xm3() -> &'static ModelEntry {
    SONY_MODELS.iter().find(|m| m.name == "WH-1000XM3").unwrap()
}

fn value<T>(value: T, read_at: i64) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: snapshot_at(read_at),
    }
}

async fn settings_done(h: &mut Harness) -> DeviceSnapshot {
    h.until("paired hosts", |s| {
        matches!(s.paired_hosts, Reading::Value { .. })
    })
    .await
}

#[test]
fn settings_streams_parse_and_render_canonically() {
    for text in [NO_DSEE_INIT, XM3_INIT, HOSTS_INIT] {
        let fixture = parse(text).unwrap();
        assert_eq!(render(&fixture), text);
        assert_eq!(fixture.header_value("provenance"), Some("derived-upstream"));
    }
}

#[test]
fn the_hosts_in_the_tail_use_made_up_addresses() {
    // The scrubber (dcx record) takes the host list as it does a real one: it masks both
    // addresses and both names and leaves nothing unmasked.
    let fixture = parse(HOSTS_INIT).unwrap();
    let reply = fixture
        .lines
        .iter()
        .find(|l| l.dir == Dir::In && l.bytes.get(7) == Some(&0x37))
        .unwrap();
    for address in HOST_ADDRESSES {
        assert!(address.starts_with("02:00:00:"));
        assert!(
            reply
                .bytes
                .windows(address.len())
                .any(|w| w == address.as_bytes())
        );
    }
    let mut scrubber = Scrubber::new(ScrubRules {
        address: [2, 0, 0, 0, 0, 1],
        names: Vec::new(),
    });
    let outcome = scrubber.push(&reply.bytes);
    assert_eq!(outcome.unmasked, 0);
    // The reply (37 01 02) holds two hosts, each one address and one name: 2 + 2 = 4.
    assert_eq!(outcome.masked, 4);
}

#[tokio::test(start_paused = true)]
async fn settings_read_at_init() {
    let mut h = start(INIT, xm4(), None).await;
    let s = settings_done(&mut h).await;
    // derived-upstream: sonySocketV1.js:_parseVoiceNotifications (47 01 01 01: value byte 01),
    // reply at fixture time 140, c7d169b
    assert_eq!(s.voice_notifications, value(true, 140));
    // derived-upstream: sonySocketV1.js:_parseAudioUpsampling (e7 02 00 00: value byte 00), at 160
    assert_eq!(s.dsee, value(false, 160));
    // derived-upstream: sonySocketV1.js:_parsePauseWhenTakenOff (f7 03 00 01), at 180
    assert_eq!(s.pause_when_taken_off, value(true, 180));
    // derived-upstream: sonySocketV1.js:_parseAutomaticPowerOff (f7 04 01 10 00: state 10 =
    // enabled, not by time on the XM4), at 200
    assert_eq!(s.auto_power_off, value(AutoPowerOff::WhenTakenOff, 200));
    // derived-upstream: sonySocketV1.js:_parseSpeakToChatEnable (f7 05 01 00), at 220
    assert_eq!(s.speak_to_chat, value(false, 220));
    // derived-upstream: sonySocketV1.js:_parseSpeakToChatConfig (fb 05 00 01 00 02: sensitivity
    // 01 = High, timeout 02 = Long), sonyConfig.js:Speak2ChatSensitivity/Speak2ChatTimeout, at 240
    assert_eq!(
        s.speak_to_chat_config,
        value(
            SpeakToChatConfig {
                sensitivity: Speak2ChatSensitivity::High,
                timeout: Speak2ChatTimeout::Long,
            },
            240
        )
    );
    // derived-upstream: sonySocketV1.js:_parseDeviceList (37 01 00 00: no hosts, play byte 00),
    // at 260; a list with hosts is read in `paired_hosts_expose_no_address`
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: Vec::new(),
            freshness: snapshot_at(260),
        }
    );
    // The existing readings are as before.
    assert_eq!(
        s.listening,
        Reading::Value {
            value: WriteState::Confirmed(nc_off_voice()),
            freshness: snapshot_at(120),
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn pushed_setting_is_live() {
    let mut h = start(&format!("{INIT}{NTFY_PAUSE_OFF}"), xm4(), None).await;
    let s = h
        .until("pushed pause", |s| {
            matches!(
                s.pause_when_taken_off,
                Reading::Value {
                    freshness: Freshness::Live { .. },
                    ..
                }
            )
        })
        .await;
    // derived-upstream: sonySocketV1.js:handleMessageType1 (0xf9 is a notification) and
    // _parsePauseWhenTakenOff (f9 03 00 00: off), delivered at 2000
    assert_eq!(
        s.pause_when_taken_off,
        Reading::Value {
            value: WriteState::Confirmed(false),
            freshness: Freshness::Live {
                received_at: ms(2000),
            },
        }
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn unanswered_new_read_is_no_reply_only() {
    let mut h = start(NO_DSEE_INIT, xm4(), None).await;
    let s = h
        .until("dsee no reply", |s| {
            s.dsee == Reading::Error(ReadError::NoReply)
        })
        .await;
    // our deviation (rule A5): a read unanswered 5 s after the last request is NoReply. The last
    // GET (paired hosts) went out at 220 (fixture time), so init ends at 5220, within 5 s of it.
    assert_eq!(h.now_ms(), 5220);
    // derived-upstream readings of the tail, all answered: voice at 140, pause at 170, auto power
    // off at 190, speak-to-chat at 210, config at 230, hosts at 250
    assert_eq!(s.voice_notifications, value(true, 140));
    assert_eq!(s.pause_when_taken_off, value(true, 170));
    assert_eq!(s.auto_power_off, value(AutoPowerOff::WhenTakenOff, 190));
    assert_eq!(s.speak_to_chat, value(false, 210));
    assert!(matches!(
        s.speak_to_chat_config,
        Reading::Value { freshness, .. } if freshness == snapshot_at(230)
    ));
    assert!(matches!(
        s.paired_hosts,
        Reading::Value { freshness, .. } if freshness == snapshot_at(250)
    ));
    assert!(matches!(s.listening, Reading::Value { .. }));
    assert!(matches!(s.equalizer, Reading::Value { .. }));
    assert!(matches!(s.firmware, Reading::Value { .. }));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn paired_hosts_expose_no_address() {
    let mut h = start(HOSTS_INIT, xm4(), None).await;
    let s = settings_done(&mut h).await;
    // derived-upstream: sonySocketV1.js:_parseDeviceList (37 01 02, two hosts; the first has conn
    // 01, the second conn 00, trailing play byte 01 names the last host with conn 01), at 260;
    // the playing rule is ours (a disconnected host is never playing)
    assert_eq!(
        s.paired_hosts,
        Reading::Value {
            value: vec![
                PairedHost {
                    name: "Test Laptop".to_owned(),
                    connected: true,
                    playing: true,
                },
                PairedHost {
                    name: "Test Phone".to_owned(),
                    connected: false,
                    playing: false,
                },
            ],
            freshness: snapshot_at(260),
        }
    );
    let shown = format!("{s:?}");
    for address in HOST_ADDRESSES {
        assert!(!shown.contains(address), "{shown}");
    }
    // Host names are personal too: they stay out of the Debug output.
    for name in HOST_NAMES {
        assert!(!shown.contains(name), "{shown}");
    }
    // `PairedHost` has no address field: constructing one needs exactly these three.
    let host = PairedHost {
        name: "Test Laptop".to_owned(),
        connected: true,
        playing: false,
    };
    assert!(!format!("{host:?}").contains("Test Laptop"));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn features_missing_on_model_are_unsupported() {
    // The real WH-1000XM3 caps (derived-upstream: deviceConfigs/WH-1000XM3.js, c7d169b): voice
    // notifications, DSEE and timed auto power off; no speak-to-chat, pause or multipoint.
    let mut h = start(XM3_INIT, xm4_xm3(), None).await;
    let s = h
        .until("auto power off", |s| {
            matches!(s.auto_power_off, Reading::Value { .. })
        })
        .await;
    for (reading, feature) in [
        (&s.speak_to_chat, "Speak-to-chat"),
        (&s.pause_when_taken_off, "Pause when taken off"),
    ] {
        assert_eq!(
            *reading,
            Reading::Unsupported {
                reason: format!("{feature} is not on WH-1000XM3"),
            }
        );
    }
    assert_eq!(
        s.speak_to_chat_config,
        Reading::Unsupported {
            reason: "The speak-to-chat configuration is not on WH-1000XM3".to_owned(),
        }
    );
    assert_eq!(
        s.paired_hosts,
        Reading::Unsupported {
            reason: "The paired-device list is not on WH-1000XM3".to_owned(),
        }
    );
    // derived-upstream: the supported ones read as in the tail: voice at 140, DSEE (e7 02 00 00)
    // at 160, timed auto power off (f7 04 01 02 02: state 02, time 02 = 1 hour) at 180
    assert_eq!(s.voice_notifications, value(true, 140));
    assert_eq!(s.dsee, value(false, 160));
    assert_eq!(
        s.auto_power_off,
        value(AutoPowerOff::After(PowerOffTime::Hour1), 180)
    );
    // Lockstep: a GET for a missing feature would be a write the fixture lacks.
    h.at(10_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn link_drop_makes_new_settings_stale() {
    let mut h = start(INIT, xm4(), Some(1500)).await;
    settings_done(&mut h).await;
    let (s, transport) = h.ended().await;
    // our deviation (rule A2): every value turns stale at the drop time (1500)
    let stale = Freshness::Stale { since: ms(1500) };
    assert_eq!(s.link, LinkState::Lost { at: ms(1500) });
    let stale_value = |freshness: &Freshness| *freshness == stale;
    assert!(
        matches!(&s.voice_notifications, Reading::Value { freshness, .. } if stale_value(freshness))
    );
    assert!(matches!(&s.dsee, Reading::Value { freshness, .. } if stale_value(freshness)));
    assert!(
        matches!(&s.pause_when_taken_off, Reading::Value { freshness, .. } if stale_value(freshness))
    );
    assert!(
        matches!(&s.auto_power_off, Reading::Value { freshness, .. } if stale_value(freshness))
    );
    assert!(matches!(&s.speak_to_chat, Reading::Value { freshness, .. } if stale_value(freshness)));
    assert!(
        matches!(&s.speak_to_chat_config, Reading::Value { freshness, .. } if stale_value(freshness))
    );
    assert!(matches!(&s.paired_hosts, Reading::Value { freshness, .. } if stale_value(freshness)));
    // the value is kept, only its freshness changed
    assert_eq!(
        s.voice_notifications,
        Reading::Value {
            value: WriteState::Confirmed(true),
            freshness: stale,
        }
    );
    assert_eq!(transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn undecodable_command_2_reply_is_that_readings_error() {
    // our deviation (rule A1, A9): a voice-notification value byte other than 00/01 is an error
    // on that reading (derived-upstream: _parseVoiceNotifications' booleanFromByte rejects it,
    // c7d169b); the checksum of `47 01 01 02` is 0e+00+00+00+00+04+47+01+01+02 = 0x5d. The session
    // goes on and every other reading is read.
    let text = INIT.replace("47 01 01 01 5c", "47 01 01 02 5d");
    assert_ne!(text, INIT);
    let mut h = start(&text, xm4(), None).await;
    let s = settings_done(&mut h).await;
    assert_eq!(
        s.voice_notifications,
        Reading::Error(ReadError::InvalidValue {
            what: "voice notifications",
            raw: 2,
        })
    );
    assert_eq!(s.dsee, value(false, 160));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn refresh_reads_the_settings_again() {
    let mut h = start(&format!("{INIT}{REFRESH}"), xm4(), None).await;
    settings_done(&mut h).await;
    h.at(3000).await;
    h.commands.send(SessionCommand::Refresh).await.unwrap();
    let s = h
        .until("refreshed hosts", |s| {
            matches!(s.paired_hosts, Reading::Value { freshness, .. } if freshness == snapshot_at(3200))
        })
        .await;
    // derived-upstream: the replies of the refresh exchange in `REFRESH` (the settings reads of
    // xm4_init_derived.txt, same values), read at 3080, 3100, 3120, 3140, 3160 and 3180
    assert_eq!(s.voice_notifications, value(true, 3080));
    assert_eq!(s.dsee, value(false, 3100));
    assert_eq!(s.pause_when_taken_off, value(true, 3120));
    assert_eq!(s.auto_power_off, value(AutoPowerOff::WhenTakenOff, 3140));
    assert_eq!(s.speak_to_chat, value(false, 3160));
    assert!(matches!(
        s.speak_to_chat_config,
        Reading::Value { freshness, .. } if freshness == snapshot_at(3180)
    ));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Frames of the writes below. derived-upstream: the SET payloads are laid out as the upstream
// functions build them (sonySocketV1.js:setPauseWhenTakenOff F8 03 00 <v>, setVoiceNotifications
// 48 01 01 <v> on Command 2, setAudioUpsampling E8 02 00 <v>, setAutomaticPowerOff F8 04 01 <state>
// <time>, setSpeakToChatConfig FC 05 00 <sens> 00 <timeout>), commit c7d169b; the read-back GETs
// are the ones the init reads send (F6 03, 46 01 01, E6 02, F6 04, FA 05) and the replies are laid
// out as the parse functions read them (F7 03, 47 01 01, E7 02, F7 04, FB 05). Every frame is
// computed by hand from the framing algorithm (sonySocketBase.js:_encodeSonyMessage: kind, seq,
// u32 length, payload, sum checksum, escaping of 3C/3D/3E) with a scratch script. Our seq after the
// init is 1 (the last init command was seq 0) and the device's next is 1; the ACKs carry 1 - seq
// (_encodeAck). The read-back step is our deviation (rule A5), not upstream.
// Pause on to off, then the reply says off.
const SET_PAUSE_OFF: &str = "1000 out 3e 0c 01 00 00 00 04 f8 03 00 00 0c 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 03 07 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_PAUSE_OFF: &str = "1030 in 3e 0c 01 00 00 00 04 f7 03 00 00 0b 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// Voice notifications on to off, Command 2 for the SET and the GET.
const SET_VOICE_OFF: &str = "1000 out 3e 0e 01 00 00 00 04 48 01 01 00 5d 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0e 00 00 00 00 03 46 01 01 59 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_VOICE_OFF: &str = "1030 in 3e 0e 01 00 00 00 04 47 01 01 00 5c 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// DSEE off to on, but the reply says off (E7 02 00 00).
const SET_DSEE_ON: &str = "1000 out 3e 0c 01 00 00 00 04 e8 02 00 01 fc 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 e6 02 f6 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_DSEE_OFF: &str = "1030 in 3e 0c 01 00 00 00 04 e7 02 00 00 fa 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// Auto power off when taken off (state 10, time 00, the XM4 shape), reply the same.
const SET_APO_TAKEN_OFF: &str = "1000 out 3e 0c 01 00 00 00 05 f8 04 01 10 00 1f 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 f6 04 08 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_APO_TAKEN_OFF: &str = "1030 in 3e 0c 01 00 00 00 05 f7 04 01 10 00 1e 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";
// Speak-to-chat configuration High (01), Long (02), reply the same.
const SET_CONFIG_HIGH_LONG: &str = "1000 out 3e 0c 01 00 00 00 06 fc 05 00 01 00 02 17 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 fa 05 0d 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_CONFIG_HIGH_LONG: &str = "1030 in 3e 0c 01 00 00 00 06 fb 05 00 01 00 02 16 3c\n\
1030 out 3e 01 00 00 00 00 00 01 3c\n";

#[tokio::test(start_paused = true)]
async fn pause_write_confirmed_by_read_back() {
    let mut h = start(
        &format!("{INIT}{SET_PAUSE_OFF}{RET_PAUSE_OFF}"),
        xm4(),
        None,
    )
    .await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let outcome = h.set(Setting::PauseWhenTakenOff(false)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // derived-upstream: sonySocketV1.js:_parsePauseWhenTakenOff of the reply at 1030 (F7 03 00 00)
    assert_eq!(h.state.borrow().pause_when_taken_off, value(false, 1030));
    // Exactly one SET went out: lockstep replay records a second one as a mismatch.
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn voice_notifications_write_on_command_2() {
    // The lockstep fixture holds the SET (48 01 01 00) and the GET (46 01 01) as Command 2 frames
    // (kind 0e); a Command 1 frame would be a mismatch.
    let mut h = start(
        &format!("{INIT}{SET_VOICE_OFF}{RET_VOICE_OFF}"),
        xm4(),
        None,
    )
    .await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let outcome = h.set(Setting::VoiceNotifications(false)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // derived-upstream: sonySocketV1.js:_parseVoiceNotifications of the reply at 1030 (47 01 01 00)
    assert_eq!(h.state.borrow().voice_notifications, value(false, 1030));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn dsee_write_not_confirmed_when_reply_differs() {
    let mut h = start(&format!("{INIT}{SET_DSEE_ON}{RET_DSEE_OFF}"), xm4(), None).await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let outcome = h.set(Setting::Dsee(true)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::NotConfirmed));
    // derived-upstream: sonySocketV1.js:_parseAudioUpsampling of the reply (E7 02 00 00): off.
    // our deviation (rule A5), not upstream: the reading shows what the device reported (off,
    // read at 1030), never the request; the outcome says the write was not applied
    assert_eq!(
        h.state.borrow().dsee,
        Reading::Value {
            value: WriteState::NotConfirmed {
                requested: true,
                last_confirmed: false,
            },
            freshness: snapshot_at(1030),
        }
    );
    // nothing is re-sent: one SET only
    h.at(30_000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn auto_power_off_write_on_xm4() {
    let mut h = start(
        &format!("{INIT}{SET_APO_TAKEN_OFF}{RET_APO_TAKEN_OFF}"),
        xm4(),
        None,
    )
    .await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let outcome = h
        .set(Setting::AutoPowerOff(AutoPowerOff::WhenTakenOff))
        .await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // derived-upstream: sonySocketV1.js:_parseAutomaticPowerOff of F7 04 01 10 00 (enabled, not
    // by time on the XM4)
    assert_eq!(
        h.state.borrow().auto_power_off,
        value(AutoPowerOff::WhenTakenOff, 1030)
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn speak_to_chat_config_write() {
    let mut h = start(
        &format!("{INIT}{SET_CONFIG_HIGH_LONG}{RET_CONFIG_HIGH_LONG}"),
        xm4(),
        None,
    )
    .await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let config = SpeakToChatConfig {
        sensitivity: Speak2ChatSensitivity::High,
        timeout: Speak2ChatTimeout::Long,
    };
    let outcome = h.set(Setting::SpeakToChatConfig(config)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // derived-upstream: sonySocketV1.js:_parseSpeakToChatConfig of FB 05 00 01 00 02
    assert_eq!(h.state.borrow().speak_to_chat_config, value(config, 1030));
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Voice focus on in a speak-to-chat configuration push (`FD 05 00 sens focus timeout`, focus 01):
// byte 4 per Gadgetbridge@a0948ee1 SonyProtocolImplV1.java:1216 and mos9527@6d6296ad
// ProtocolV1T1.hpp:2309-2324 (`voiceFocus` at 0x4, ON 01). High (01), Long (02). Device seq 1
// after the tail (as NTFY_PAUSE_OFF), acknowledged with seq 0; frames computed by hand from
// sonySocketBase.js `_encodeSonyMessage` (checksum = sum of type..payload mod 256).
const NTFY_CONFIG_FOCUS_ON: &str = "900 in 3e 0c 01 00 00 00 06 fd 05 00 01 01 02 19 3c\n\
900 out 3e 01 00 00 00 00 00 01 3c\n";
// The same push with focus byte 05, which no source names.
const NTFY_CONFIG_FOCUS_05: &str = "900 in 3e 0c 01 00 00 00 06 fd 05 00 01 05 02 1d 3c\n\
900 out 3e 01 00 00 00 00 00 01 3c\n";
// The write keeps focus on: `FC 05 00 01 01 02` (Gadgetbridge SonyProtocolImplV1.java:183-196,
// byte 4 `isFocusOnVoice() ? 1 : 0`), then the read-back GET, then the reply with device seq 0
// (the push was seq 1), acknowledged with seq 1.
const SET_CONFIG_FOCUS_ON: &str = "1000 out 3e 0c 01 00 00 00 06 fc 05 00 01 01 02 18 3c\n\
1010 in 3e 01 00 00 00 00 00 01 3c\n\
1010 out 3e 0c 00 00 00 00 02 fa 05 0d 3c\n\
1020 in 3e 01 01 00 00 00 00 02 3c\n";
const RET_CONFIG_FOCUS_ON: &str = "1030 in 3e 0c 00 00 00 00 06 fb 05 00 01 01 02 16 3c\n\
1030 out 3e 01 01 00 00 00 00 02 3c\n";

#[tokio::test(start_paused = true)]
async fn speak_to_chat_config_write_keeps_voice_focus() {
    let mut h = start(
        &format!("{INIT}{NTFY_CONFIG_FOCUS_ON}{SET_CONFIG_FOCUS_ON}{RET_CONFIG_FOCUS_ON}"),
        xm4(),
        None,
    )
    .await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let config = SpeakToChatConfig {
        sensitivity: Speak2ChatSensitivity::High,
        timeout: Speak2ChatTimeout::Long,
    };
    let outcome = h.set(Setting::SpeakToChatConfig(config)).await;
    assert_eq!(outcome.await.unwrap(), Ok(WriteOutcome::Confirmed));
    // The SET in the stream carries focus 01: a write with byte 4 = 00 would be a mismatch.
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn speak_to_chat_config_write_refused_when_voice_focus_unknown() {
    // No SET frame in the stream: any written frame is a mismatch.
    let mut h = start(&format!("{INIT}{NTFY_CONFIG_FOCUS_05}"), xm4(), None).await;
    settings_done(&mut h).await;
    h.at(1000).await;
    let config = SpeakToChatConfig {
        sensitivity: Speak2ChatSensitivity::High,
        timeout: Speak2ChatTimeout::Long,
    };
    let outcome = h.set(Setting::SpeakToChatConfig(config)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::StateUnknown {
            feature: "speak-to-chat voice focus"
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn set_refused_when_not_on_model() {
    // The XM3 has no speak-to-chat (sonyConfig / deviceConfigs/WH-1000XM3.js, c7d169b). The
    // stream holds no SET frame, so any written frame is a mismatch.
    let mut h = start(XM3_INIT, xm4_xm3(), None).await;
    // the XM3's last settings read is auto power off (no paired-host list on it)
    h.until("auto power off", |s| {
        matches!(s.auto_power_off, Reading::Value { .. })
    })
    .await;
    let outcome = h.set(Setting::SpeakToChat(true)).await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Speak-to-chat",
            model: "WH-1000XM3",
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Our rule (a session writes its own family's settings only): an OPPO-family setting is refused
// on a Sony session and nothing is sent.
#[tokio::test(start_paused = true)]
async fn sony_refuses_oppo_settings() {
    let mut h = start(INIT, xm4(), None).await;
    settings_done(&mut h).await;
    let outcome = h
        .set(Setting::Oppo(crate::oppo::OppoSetting::Switch(
            crate::oppo::Feature::GameMode,
            true,
        )))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "OPPO-family settings",
            model: "WH-1000XM4",
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_pixel_setting_is_refused() {
    // Pixel Buds settings belong to the Pixel session; no frame is sent for one.
    let mut h = start(XM3_INIT, xm4_xm3(), None).await;
    h.until("auto power off", |s| {
        matches!(s.auto_power_off, Reading::Value { .. })
    })
    .await;
    let outcome = h
        .set(Setting::Pixel(crate::pixel::PixelSetting::VolumeEq(true)))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Pixel Buds settings",
            model: "WH-1000XM3",
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn timed_power_off_refused_on_xm4() {
    // sonySocketV1.js sends the timed shape only to models with timed power off; the XM4 has
    // "when taken off" (deviceConfigs/WH-1000XM4.js, c7d169b). No SET frame in the stream.
    let mut h = start(INIT, xm4(), None).await;
    settings_done(&mut h).await;
    let outcome = h
        .set(Setting::AutoPowerOff(AutoPowerOff::After(
            PowerOffTime::Min30,
        )))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "timed auto power off",
            model: "WH-1000XM4",
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    // the reading is untouched: nothing was marked pending
    assert_eq!(
        h.state.borrow().auto_power_off,
        value(AutoPowerOff::WhenTakenOff, 200)
    );
}

// our rule A3: a Sony session has no Fast Pair settings; refused with nothing sent
#[tokio::test(start_paused = true)]
async fn gfps_setting_is_not_on_sony() {
    let mut h = start(INIT, xm4(), None).await;
    settings_done(&mut h).await;
    let outcome = h
        .set(Setting::Gfps(crate::GfpsSetting::NoiseControl(
            crate::AncState::Off,
        )))
        .await;
    assert_eq!(
        outcome.await.unwrap(),
        Err(ApiError::FeatureNotOnModel {
            feature: "Fast Pair settings",
            model: "WH-1000XM4",
        })
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// provenance: derived-doc, `f9 05 02 vv` is the preview mode, not on/off (mos9527@6d6296ad
// ProtocolV1T1.hpp:837-842; Gadgetbridge@a0948ee1 SonyProtocolImplV1.java
// `handleSpeakToChatEnabled`, which skips it). Framing computed by hand.
#[tokio::test(start_paused = true)]
async fn a_speak_to_chat_preview_push_leaves_the_state_alone() {
    let push =
        "1000 in 3e 0c 01 00 00 00 04 f9 05 02 01 12 3c\n1000 out 3e 01 00 00 00 00 00 01 3c\n";
    let mut h = start(&format!("{INIT}{push}"), xm4(), None).await;
    let before = settings_done(&mut h).await.speak_to_chat;
    assert_eq!(before.value(), Some(&WriteState::Confirmed(false)));
    h.at(2000).await;
    assert_eq!(h.state.borrow().speak_to_chat, before);
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
