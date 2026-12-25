//! Noise control on a firmware that confirms changes it does not make (WF-C700N 2.0.5): read only,
//! and not offered before the version was read on this link.

use dc_protocol::sony::firmware::noise_control_fault;
use dc_protocol::sony::v1::Message;

use super::*;
use crate::session::sony_v1::{Protocol, Session};
use crate::sony::refuses_listening;

const MODEL: &str = "WF-C700N";

pub(super) fn session(model: &'static ModelEntry) -> (Session, watch::Receiver<DeviceSnapshot>) {
    let (_to_session, rx) = mpsc::channel(1);
    let (tx, _from_session) = mpsc::channel(1);
    let mut snapshot = DeviceSnapshot::not_connected(
        DeviceId::from_bytes(ID),
        None,
        Some(model.name),
        Some(model.class),
    );
    snapshot.brand = Some(dc_core::Brand::Sony);
    snapshot.settings = crate::SettingsSupport::CliOnly;
    let (state, watch) = watch::channel(snapshot);
    let (_commands, command_rx) = mpsc::channel(COMMAND_CAPACITY);
    let clock = Clock::from_source(Arc::new(|| Timestamp::from_millis(0)));
    let mut session = Session::new(
        dc_transport::Link { rx, tx },
        model,
        clock,
        state,
        command_rx,
    );
    session.protocol = Protocol::V2 { context: None };
    session.start();
    (session, watch)
}

fn ambient() -> Setting {
    Setting::Listening(NcAsmSetting {
        mode: ListeningMode::Ambient,
        focus_on_voice: false,
        ambient_level: 5,
    })
}

/// The function list, then the noise-control state. The WF-C700N's type is 17 (T1 id 6b).
// provenance: derived-upstream, mos9527 docs/device-support/WF-C700N.md, 6d6296a.
fn listed(session: &mut Session) {
    session.apply(Message::SupportFunctions(vec![0x29, 0x2A, 0x6B]));
    session.apply(Message::NcAsm {
        setting: NcAsmSetting {
            mode: ListeningMode::NoiseCancelling,
            focus_on_voice: false,
            ambient_level: 5,
        },
        pushed: false,
    });
}

fn firmware(session: &mut Session, version: &str) {
    session.apply(Message::Firmware(version.to_owned()));
}

fn refusal(version: Option<&str>) -> &'static str {
    noise_control_fault(MODEL)
        .unwrap()
        .refuses(version)
        .unwrap()
}

// provenance: derived-upstream, mos9527 docs/device-support/WF-C700N.md, 6d6296a: broken on 2.0.5,
// fixed in 2.0.7.
#[test]
fn the_affected_firmware_is_read_only() {
    let (mut session, watch) = session(model(MODEL));
    firmware(&mut session, "2.0.5");
    listed(&mut session);
    let s = watch.borrow().clone();
    // The device's own report stays, and nothing is offered.
    assert!(matches!(s.listening, Reading::Value { .. }));
    assert_eq!(s.listening_modes, []);
    assert_eq!(refuses_listening(&s), Some(refusal(Some("2.0.5"))));
    assert_eq!(
        session.prepare(ambient()).unwrap_err(),
        ApiError::NotSupported {
            reason: refusal(Some("2.0.5"))
        }
    );
}

#[test]
fn the_change_waits_for_the_version() {
    let (mut session, watch) = session(model(MODEL));
    listed(&mut session);
    let s = watch.borrow().clone();
    assert_eq!(s.listening_modes, []);
    assert_eq!(refuses_listening(&s), Some(refusal(None)));
    assert_eq!(
        session.prepare(ambient()).unwrap_err(),
        ApiError::NotSupported {
            reason: refusal(None)
        }
    );

    firmware(&mut session, "2.0.7");
    let s = watch.borrow().clone();
    assert_eq!(
        s.listening_modes,
        [
            ListeningMode::NoiseCancelling,
            ListeningMode::Ambient,
            ListeningMode::Off
        ]
    );
    assert_eq!(refuses_listening(&s), None);
    assert!(session.prepare(ambient()).is_ok());
}

// Rule A2: the version of the last link is not known to be this link's: it may have been
// updated in between.
#[test]
fn a_version_from_the_last_link_does_not_count() {
    let (mut session, _watch) = session(model(MODEL));
    firmware(&mut session, "2.0.7");
    listed(&mut session);
    session.state.send_modify(|s| s.make_stale(ms(1)));
    assert_eq!(
        session.prepare(ambient()).unwrap_err(),
        ApiError::NotSupported {
            reason: refusal(None)
        }
    );
}

#[test]
fn other_models_do_not_wait_for_a_version() {
    let (mut session, watch) = session(xm5());
    listed(&mut session);
    assert_ne!(watch.borrow().listening_modes, []);
    assert!(session.prepare(ambient()).is_ok());
}
