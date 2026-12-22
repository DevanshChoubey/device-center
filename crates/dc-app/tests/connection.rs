//! The Connection page's "Sound codec" group and the Connection row (feature 5;
//! design/mock/index.html `pageFConn`, `codecSub` and the Codec scenes, New features 6,
//! approved 2026-12-05; G121 `codec-reading`, `codec-noanswer`, `codec-notlisted` and
//! `codec-best` approved by the coordinator 2026-12-06).
//!
//! The headset is the XM4 replay (`xm4_mock_base_derived.txt`) and the desktop is a fake
//! (`dc_api::desktop::fake`): no sound system of this machine is read or changed. The test plays
//! the sound system: it answers the app's reads and switches with readings.

mod rig;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use dc_api::PairedHost;
use dc_api::desktop::DesktopError;
use dc_api::desktop::codec::{Codec, CodecReading, HeadsetCodec, Link, Offer};
use dc_api::desktop::fake::Remote;
use dc_api::desktop::service::{CodecCommand, Command, Event};
use dc_app::route::{Route, SubPage};
use dc_app::view::connection::devices;
use dc_app::view::connection::{
    CHOOSE, CODEC, IN_CALL, NO_ANSWER, NOT_LISTED, NOT_ON_THIS_SYSTEM, NOTE, READING, ROW_TITLE,
};
use dc_core::{DeviceId, LinkState, ReadError, Reading};
use rig::{Rig, Screen, ThemeMode, mixed_drops};

fn theme_id(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

/// The XM4 connected, over a fake desktop, on its Connection page. The read the page asked for
/// is taken and not answered.
fn on_page(mode: ThemeMode) -> (Rig, Remote) {
    let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Connection));
    let asked = remote.commands();
    assert!(
        asked.contains(&Command::Codec(CodecCommand::Read)),
        "{asked:?}"
    );
    (rig, remote)
}

/// The mock's XM4 (`pageFConn`): LDAC, AAC and SBC offered.
fn xm4(device: DeviceId, link: Link) -> CodecReading {
    reading(
        device,
        link,
        vec![
            Offer::Named(Codec::Ldac),
            Offer::Named(Codec::Aac),
            Offer::Named(Codec::Sbc),
        ],
    )
}

fn reading(device: DeviceId, link: Link, offered: Vec<Offer>) -> CodecReading {
    CodecReading {
        headsets: BTreeMap::from([(device, HeadsetCodec { link, offered })]),
    }
}

fn read(rig: &mut Rig, remote: &Remote, result: Result<CodecReading, DesktopError>) {
    rig.desktop_says(
        remote,
        Event::Codec {
            request: None,
            result,
        },
    );
}

/// The switches the app sent since the last look.
fn switches(remote: &Remote) -> Vec<(u64, DeviceId, Offer)> {
    remote
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            Command::Codec(CodecCommand::Switch {
                request,
                device,
                to,
            }) => Some((request, device, to)),
            Command::Codec(CodecCommand::Read)
            | Command::Mic(_)
            | Command::Notify(_)
            | Command::ShowTray(_)
            | Command::HideTray
            | Command::SetLogin(_)
            | Command::Players(_)
            | Command::Shortcuts(_)
            | Command::Output { .. }
            | Command::SoundFix(_) => None,
        })
        .collect()
}

// derived-doc: scene `codec`.
#[test]
fn codec_reads_the_sound_system_and_shows_its_chips() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert!(rig.has("Sound codec"));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(CHOOSE));
    assert_eq!(rig.selected("LDAC"), Some(true));
    assert_eq!(rig.selected("AAC"), Some(false));
    assert_eq!(rig.selected("SBC"), Some(false));
    assert!(rig.has(NOTE));
}

// derived-doc: scenes `codec-wait` and `codec-done`: the chips keep the codec in use until the
// sound system reads the switch back (rule A5).
#[test]
fn a_switch_waits_for_the_sound_system_then_shows_it() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    rig.click("AAC");
    let sent = switches(&remote);
    assert_eq!(sent, [(sent[0].0, id, Offer::Named(Codec::Aac))]);
    assert_eq!(
        rig.selected("LDAC"),
        Some(true),
        "not before the sound system says so"
    );
    assert_eq!(rig.selected("AAC"), Some(false));
    assert!(rig.has("Waiting for the sound system to switch to AAC\u{2026}"));
    rig.click("SBC");
    assert_eq!(switches(&remote), [], "one switch at a time");
    rig.desktop_says(
        &remote,
        Event::Codec {
            request: Some(sent[0].0),
            result: Ok(xm4(id, Link::Music(Codec::Aac))),
        },
    );
    assert_eq!(rig.selected("AAC"), Some(true));
    assert!(!rig.has("Waiting for the sound system to switch to AAC\u{2026}"));
}

// derived-doc: scene `codec-refused`: the codec read after the failure stays, the line says so,
// and "Try again" asks for the same codec again.
#[test]
fn a_switch_not_confirmed_says_so_and_try_again_asks_again() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    rig.click("AAC");
    let first = switches(&remote)[0].0;
    rig.desktop_says(
        &remote,
        Event::Codec {
            request: Some(first),
            result: Err(DesktopError::Refused(
                "the codec did not read back".to_owned(),
            )),
        },
    );
    // Nothing is said to be in use until the reading the desktop takes after a failure.
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(READING));
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert_eq!(rig.selected("LDAC"), Some(true));
    assert!(rig.has("The sound system did not switch. Still on LDAC."));
    rig.click("Try again");
    assert_eq!(
        switches(&remote),
        [(first.wrapping_add(1), id, Offer::Named(Codec::Aac))]
    );
}

// derived-doc: scene `codec-call`.
#[test]
fn during_a_call_the_codec_is_shown_and_cannot_be_changed() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Call(Codec::Msbc))));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(IN_CALL));
    assert!(rig.has("mSBC"));
    assert!(!rig.has("AAC"), "no chips");
}

// derived-doc: scene `codec-os`: a run with no desktop (a replay), as on Windows and macOS.
#[test]
fn with_no_desktop_the_codec_is_not_available() {
    let mut rig = Rig::state("headphones.dark");
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NOT_ON_THIS_SYSTEM));
    assert!(!rig.has(NOTE));
}

// derived-doc: G121 `codec-reading`, `codec-noanswer`, `codec-notlisted`.
#[test]
fn reading_no_answer_and_not_listed_are_said() {
    let (mut rig, remote) = on_page(ThemeMode::Dark);
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(READING));
    read(
        &mut rig,
        &remote,
        Err(DesktopError::Refused(
            "pw-dump did not answer in time".into(),
        )),
    );
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NO_ANSWER));
    read(&mut rig, &remote, Ok(CodecReading::default()));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some(NOT_LISTED));
}

// derived-doc: the XM4 page's "Connection" row (`codecSub`): the codec in use.
#[test]
fn the_device_page_row_says_the_codec_and_opens_the_page() {
    let mut rig = Rig::state("headphones.dark");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Device);
    rig.scroll(2000.0);
    assert!(
        remote
            .commands()
            .contains(&Command::Codec(CodecCommand::Read)),
        "the device page shows the codec, so it is read"
    );
    assert_eq!(rig.description_of(ROW_TITLE).as_deref(), Some(READING));
    let id = rig.device().id;
    read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
    assert_eq!(rig.description_of(ROW_TITLE).as_deref(), Some("LDAC"));
    rig.click(ROW_TITLE);
    assert_eq!(rig.route(), Route::Sub(id, SubPage::Connection));
}

// derived-doc: `pageFConn` and `codecSub` while not connected: a dash, and nothing is read.
#[test]
fn not_connected_is_a_dash_and_nothing_is_read() {
    let mut rig = Rig::state("headphones.dark.reconnecting");
    let remote = rig.use_desktop(Vec::new(), true);
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(rig.sub_of(CODEC).as_deref(), Some("Not connected"));
    assert!(
        !remote
            .commands()
            .contains(&Command::Codec(CodecCommand::Read)),
        "nothing is read for a device that is not connected"
    );
}

// ---- Connected devices and Address (feature 6, G123) ----

/// The address of the XM4 fixtures (`xm4_mock_base_derived.txt` header `address`, fictional,
/// rule E8): the one "Show" must draw.
const XM4_ADDRESS: &str = "02:00:00:00:00:01";

// derived-doc: scene `devices` with G123 (b): the hosts the headphones report, by their names,
// none tagged "This computer". The replay reports two connected hosts (fixture header `values`).
#[test]
fn devices_lists_the_hosts_the_headphones_report() {
    let (rig, _remote) = on_page(ThemeMode::Dark);
    assert!(rig.has(devices::GROUP));
    let hosts = rig.device().paired_hosts.value().cloned().unwrap();
    assert_eq!(hosts.len(), 2);
    for h in &hosts {
        assert!(rig.has(&h.name), "{h:?} is listed by its name");
    }
    assert!(rig.has(devices::NOTE));
    assert!(!rig.has("This computer"));
}

// derived-doc: scene `devices-nc`.
#[test]
fn devices_nc_while_not_connected() {
    let mut rig = Rig::state("headphones.dark.reconnecting");
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(rig.subs_of(devices::GROUP), [devices::NOT_CONNECTED]);
    // G123 (c): the address can be shown whatever the link.
    assert_eq!(
        rig.sub_of(devices::ADDRESS).as_deref(),
        Some(devices::HIDDEN_SUB)
    );
    rig.click(devices::SHOW_NAME);
    assert!(rig.has(XM4_ADDRESS));
}

// derived-doc: scene `devices-model` (a Galaxy device: Device Center reads no list there).
#[test]
fn devices_model_on_a_galaxy_device() {
    let mut rig = Rig::state("galaxy-device.dark");
    rig.show(Screen::Sub(SubPage::Connection));
    assert_eq!(
        rig.sub_of(devices::TWO_DEVICES).as_deref(),
        Some("Device Center cannot change this on Samsung Galaxy Buds Pro.")
    );
    assert!(rig.has(devices::ADDRESS));
}

// derived-doc: G123 (c) and scene `address-shown`: hidden by default, shown at once on "Show"
// (nothing to confirm), hidden on "Hide", and hidden again once the page is left.
#[test]
fn the_address_is_shown_on_request_and_hidden_when_the_page_is_left() {
    let (mut rig, _remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    assert_eq!(
        rig.sub_of(devices::ADDRESS).as_deref(),
        Some(devices::HIDDEN_SUB)
    );
    assert!(rig.has(devices::HIDDEN));
    assert!(!rig.has(XM4_ADDRESS));
    rig.click(devices::SHOW_NAME);
    assert!(rig.has(XM4_ADDRESS));
    assert_eq!(
        rig.sub_of(devices::ADDRESS).as_deref(),
        Some(devices::SHOWN_SUB)
    );
    rig.click(devices::HIDE);
    assert!(!rig.has(XM4_ADDRESS));
    rig.click(devices::SHOW_NAME);
    assert!(rig.has(XM4_ADDRESS));
    rig.go(Route::Device(id));
    rig.go(Route::Sub(id, SubPage::Connection));
    assert!(!rig.has(XM4_ADDRESS), "hidden again once the page was left");
    assert!(rig.has(devices::HIDDEN));
}

// derived-doc: G123 (c) "Hidden again when you leave this page", with the coordinator's ruling of
// 2026-12-06: closing the window to the tray leaves the page. The window reopens on Connection
// with the address hidden.
#[test]
fn closing_to_the_tray_hides_the_address() {
    use dc_api::desktop::tray::TrayEvent;
    let mut rig = Rig::state("headphones.dark");
    let remote = rig.mock_desktop();
    rig.show(Screen::Sub(SubPage::Connection));
    let id = rig.device().id;
    rig.click(devices::SHOW_NAME);
    assert!(rig.has(XM4_ADDRESS));
    rig.set_close_mode(dc_app::CloseMode::Hide, false);
    rig.close_window();
    assert!(rig.is_hidden());
    rig.step();
    assert!(remote.emit(Event::TrayEvent(TrayEvent::Activate)));
    rig.step_commands();
    rig.step();
    assert!(!rig.is_hidden());
    assert_eq!(rig.route(), Route::Sub(id, SubPage::Connection));
    assert!(
        !rig.has(XM4_ADDRESS),
        "hidden once the window went to the tray"
    );
    assert_eq!(
        rig.sub_of(devices::ADDRESS).as_deref(),
        Some(devices::HIDDEN_SUB)
    );
}

/// A log sink for the test: everything every `tracing` event writes.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Log {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}

// derived-doc: G123 (c) and rule D7: a shown address is never in the page state's Debug output
// and never in the log. The rig runs the manager on this thread, so a thread's subscriber at
// TRACE sees every event of the app and the manager; the capture is checked to hold events, so
// an empty capture cannot pass.
#[test]
fn a_shown_address_is_never_in_debug_output_or_the_log() {
    let log = Log::default();
    let sink = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || sink.clone())
        .finish();
    // Whether a log line is on is decided once for the process, by the thread that reaches it first.
    // While `tracing` knows a single subscriber it asks that thread's own, and the threads of the
    // other tests in this process have none, so they would turn the line off for this thread too.
    // With a second one alive it asks all it knows, whatever the thread.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::info!(target: "dc_app_test", "capture on");
    // Lines another thread was deciding on just before are decided again.
    tracing::callsite::rebuild_interest_cache();
    let (mut rig, _remote) = on_page(ThemeMode::Dark);
    let id = rig.device().id;
    rig.click(devices::SHOW_NAME);
    assert!(rig.has(XM4_ADDRESS), "the address is on screen");
    let page = rig.core().devices_page(rig.device());
    let debug = format!("{page:?} {:?}", rig.device());
    assert!(!debug.contains(XM4_ADDRESS), "{debug}");
    rig.advance_ms(2000);
    rig.click(devices::HIDE);
    rig.click(devices::SHOW_NAME);
    rig.go(Route::Device(id));
    let text = log.text();
    assert!(text.contains("capture on"), "the capture works: {text}");
    assert!(
        text.contains(" dc_api::session::sony_v1") && text.contains(" dc_api::manager"),
        "the manager and the session log on this thread, so the capture holds them: {text}"
    );
    assert!(!text.contains(XM4_ADDRESS), "{text}");
    assert!(!text.to_ascii_lowercase().contains("02:00:00:00:00:01"));
}

/// The mock's three hosts (`pageFConn`, G123 (b)): Laptop playing, Work phone connected, Old
/// tablet not connected.
fn mock_hosts() -> Vec<PairedHost> {
    let host = |name: &str, connected, playing| PairedHost {
        name: name.to_owned(),
        connected,
        playing,
    };
    vec![
        host("Laptop", true, true),
        host("Work phone", true, false),
        host("Old tablet", false, false),
    ]
}

// derived-doc: scene `devices-reading` and design/mock/NOTES.md "Skeleton loading": the list's
// row is a skeleton only while its read is in flight (a link younger than the reply wait); past
// it the row keeps words, so no placeholder shimmers on.
#[test]
fn devices_reading_shimmers_only_while_the_read_is_in_flight() {
    let rig = Rig::state("headphones.dark");
    let now = rig.core().now().0;
    let since = |ms: i64| LinkState::Connected {
        since: dc_core::Timestamp::from_millis(now.as_millis().saturating_sub(ms)),
    };
    let mut device = rig.device().clone();
    device.paired_hosts = Reading::Error(ReadError::NotReadYet);
    device.link = since(2000);
    let young = rig.painted_page(&device, SubPage::Connection);
    assert_eq!(young.skeletons, 1, "{:?}", young.texts);
    device.link = since(6000);
    let late = rig.painted_page(&device, SubPage::Connection);
    assert_eq!(late.skeletons, 0);
    assert!(late.has("Studio Cans did not answer."), "{:?}", late.texts);
}

// derived-doc: design/mock/index.html:1634 (`devices-earlier`), the mock's one drawing of G40
// (h)'s banner: `<span class="grow">Connected · values from 14:29</span>`, no `<b>` lead, so the
// whole line is the banner's regular text (`.banner`, 13 px, weight 400), unlike banners whose
// lead the mock bolds. Ruling of the coordinator 2026-12-06: one shared banner, the mock wins.
#[test]
fn the_values_from_banner_is_regular_weight_as_the_mock_draws_it() {
    let rig = Rig::state("headphones.dark.stale");
    let now = rig.core().now().0;
    let mut device = rig.device().clone();
    device.make_stale(dc_core::Timestamp::from_millis(
        now.as_millis().saturating_sub(180_000),
    ));
    device.link = LinkState::Connected { since: now };
    for page in [SubPage::Connection, SubPage::About] {
        let painted = rig.painted_page(&device, page);
        let regular = dc_app::theme::text::format(dc_app::theme::text::BANNER, painted.pal.text);
        let line = "Connected \u{b7} values from 14:29";
        assert_eq!(
            painted.fonts_of(line),
            Some(std::slice::from_ref(&regular)),
            "{page:?}: {:?}",
            painted.texts
        );
    }
}

// derived-doc: scene `devices-earlier` and G40 (h): on a live link, a list kept from an earlier
// link is drawn under the warning banner "Connected · values from 14:29", never as current.
// `mixed_drops` makes every value stale, the list's at 14:29.
#[test]
fn devices_earlier_dates_the_list_by_its_link() {
    let rig = Rig::state("headphones.dark.stale");
    let now = rig.core().now().0;
    let mut device = mixed_drops(rig.device(), now);
    if let Reading::Value { value, .. } = &mut device.paired_hosts {
        *value = mock_hosts();
    }
    device.link = LinkState::Connected { since: now };
    let painted = rig.painted_page(&device, SubPage::Connection);
    assert!(
        painted.has("Connected \u{b7} values from 14:29"),
        "{:?}",
        painted.texts
    );
    assert!(painted.has_warn_banner());
    assert!(painted.has("Old tablet"));
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    /// The page in both themes after `steps`, against `tests/snapshots/<name>_<theme>.png`.
    fn pair(name: &str, steps: impl Fn(&mut Rig, &Remote)) {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let (mut rig, remote) = on_page(mode);
            steps(&mut rig, &remote);
            rig.snapshot(&format!("{name}_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    fn shows(link: Link) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, link.clone())));
        }
    }

    /// Reads LDAC, clicks AAC, and answers the switch with `after` (`None`: left waiting).
    fn switch(after: Option<Result<Link, DesktopError>>) -> impl Fn(&mut Rig, &Remote) {
        move |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
            rig.click("AAC");
            let sent = switches(remote).first().map_or(0, |s| s.0);
            if let Some(after) = after.clone() {
                rig.desktop_says(
                    remote,
                    Event::Codec {
                        request: Some(sent),
                        result: after.map(|link| xm4(id, link)),
                    },
                );
            }
            // The page's reading again, just before the picture, so it is current however slow
            // the machine is (a reading is drawn for 6 s); it leaves the switch as it is.
            if !matches!(after, Some(Ok(_))) {
                read(rig, remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
            }
        }
    }

    #[test]
    fn codec() {
        pair("codec", shows(Link::Music(Codec::Ldac)));
    }

    #[test]
    fn codec_wait() {
        pair("codec_wait", switch(None));
    }

    #[test]
    fn codec_done() {
        pair("codec_done", switch(Some(Ok(Link::Music(Codec::Aac)))));
    }

    #[test]
    fn codec_refused() {
        pair(
            "codec_refused",
            switch(Some(Err(DesktopError::Refused("did not read back".into())))),
        );
    }

    #[test]
    fn codec_call() {
        pair("codec_call", shows(Link::Call(Codec::Msbc)));
    }

    #[test]
    fn codec_os() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Connection));
            rig.snapshot(&format!("codec_os_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    #[test]
    fn codec_reading() {
        pair("codec_reading", |_, _| {});
    }

    #[test]
    fn codec_noanswer() {
        pair("codec_noanswer", |rig, remote| {
            read(
                rig,
                remote,
                Err(DesktopError::Refused(
                    "pw-dump did not answer in time".into(),
                )),
            );
        });
    }

    #[test]
    fn codec_notlisted() {
        pair("codec_notlisted", |rig, remote| {
            read(rig, remote, Ok(CodecReading::default()));
        });
    }

    #[test]
    fn codec_best() {
        pair("codec_best", |rig, remote| {
            let id = rig.device().id;
            let r = reading(
                id,
                Link::Music(Codec::Aac),
                vec![
                    Offer::Best,
                    Offer::Named(Codec::Aac),
                    Offer::Named(Codec::Sbc),
                ],
            );
            read(rig, remote, Ok(r));
        });
    }

    // G121 (d) `codec-off`: the sound system's profile Off, no chip ticked.
    #[test]
    fn codec_profile_off() {
        pair("codec_profile_off", shows(Link::Off));
    }

    // G121 (d) `codec-off-refused`.
    #[test]
    fn codec_profile_off_refused() {
        pair("codec_profile_off_refused", |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, Link::Off)));
            rig.click("AAC");
            let sent = switches(remote).first().map_or(0, |s| s.0);
            rig.desktop_says(
                remote,
                Event::Codec {
                    request: Some(sent),
                    result: Err(DesktopError::Refused("did not read back".into())),
                },
            );
            read(rig, remote, Ok(xm4(id, Link::Off)));
        });
    }

    #[test]
    fn codec_off() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("headphones.{}.reconnecting", theme_id(mode)));
            rig.show(Screen::Sub(SubPage::Connection));
            rig.snapshot(&format!("codec_off_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    // ---- Connected devices and Address (G123) ----

    use dc_api::DeviceSnapshot;

    /// The rig's XM4 with its list as `hosts`, read live now.
    fn with_hosts(rig: &Rig, hosts: Reading<Vec<PairedHost>>) -> DeviceSnapshot {
        let mut device = rig.device().clone();
        device.paired_hosts = hosts;
        device
    }

    // Scene `devices`: the hosts the replayed XM4 reports, and the codec read.
    #[test]
    fn devices() {
        pair("devices", shows(Link::Music(Codec::Ldac)));
    }

    // Scene `address-shown`.
    #[test]
    fn address_shown() {
        pair("address_shown", |rig, remote| {
            let id = rig.device().id;
            read(rig, remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
            rig.click(devices::SHOW_NAME);
        });
    }

    // Scene `devices-model`: a Galaxy device, with the mock's AAC and SBC read for it.
    #[test]
    fn devices_model() {
        let mut results = egui_kittest::SnapshotResults::new();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut rig = Rig::state(&format!("galaxy-device.{}", theme_id(mode)));
            let remote = rig.use_desktop(Vec::new(), true);
            rig.show(Screen::Sub(SubPage::Connection));
            let id = rig.device().id;
            let offered = vec![Offer::Named(Codec::Aac), Offer::Named(Codec::Sbc)];
            read(
                &mut rig,
                &remote,
                Ok(reading(id, Link::Music(Codec::Aac), offered)),
            );
            rig.snapshot(&format!("devices_model_{}", theme_id(mode)));
            results.extend(rig.take_snapshot_results());
        }
    }

    /// The Connection page of the rig's XM4 changed by `change`, on a bare context with the
    /// codec read (LDAC), as the mock draws the G123 scenes.
    fn scene(name: &str, change: impl Fn(&Rig, &mut DeviceSnapshot)) {
        let (mut rig, remote) = on_page(ThemeMode::Dark);
        let id = rig.device().id;
        read(&mut rig, &remote, Ok(xm4(id, Link::Music(Codec::Ldac))));
        let mut device = with_hosts(
            &rig,
            Reading::Value {
                value: mock_hosts(),
                freshness: dc_core::Freshness::Live {
                    received_at: rig.core().now().0,
                },
            },
        );
        change(&rig, &mut device);
        rig::snapshot_screen(name, 1000.0, |ui, svgs, pal| {
            dc_app::testing::freeze_skeleton(ui.ctx(), rig::SNAPSHOT_SKELETON_SECONDS);
            dc_app::screens::sub::show(ui, rig.core(), &device, SubPage::Connection, svgs, pal);
        });
    }

    fn error(error: ReadError) -> impl Fn(&Rig, &mut DeviceSnapshot) {
        move |_, d| d.paired_hosts = Reading::Error(error.clone())
    }

    // Scene `devices` with the mock's three hosts.
    #[test]
    fn devices_mock_hosts() {
        scene("devices_mock_hosts", |_, _| {});
    }

    // Scene `devices-reading`: a link up 2 s, the list not read yet.
    #[test]
    fn devices_reading() {
        scene("devices_reading", |rig, d| {
            let now = rig.core().now().0;
            d.link = LinkState::Connected {
                since: dc_core::Timestamp::from_millis(now.as_millis().saturating_sub(2000)),
            };
            d.paired_hosts = Reading::Error(ReadError::NotReadYet);
        });
    }

    // Scene `devices-nc`: not connected (the user disconnected it), so no list and no codec.
    #[test]
    fn devices_nc() {
        scene("devices_nc", |rig, d| {
            let now = rig.core().now().0;
            d.make_stale(now);
            d.link = LinkState::NotConnected {
                last_seen: Some(now),
            };
        });
    }

    #[test]
    fn devices_noanswer() {
        scene("devices_noanswer", error(ReadError::NoReply));
    }

    #[test]
    fn devices_busy() {
        scene("devices_busy", error(ReadError::ControlChannelBusy));
    }

    #[test]
    fn devices_bad() {
        scene("devices_bad", error(ReadError::NotReported));
    }

    // Scene `devices-notlisted`: the XM4 has the list in its model table, so an Unsupported
    // list is one the device did not report.
    #[test]
    fn devices_notlisted() {
        scene("devices_notlisted", |_, d| {
            d.paired_hosts = Reading::Unsupported {
                reason: "the device did not list it".to_owned(),
            };
        });
    }

    #[test]
    fn devices_sony_model() {
        scene("devices_sony_model", error(ReadError::FeatureNotOnModel));
    }

    #[test]
    fn devices_empty() {
        scene("devices_empty", |_, d| {
            if let Reading::Value { value, .. } = &mut d.paired_hosts {
                value.clear();
            }
        });
    }

    #[test]
    fn devices_unnamed() {
        scene("devices_unnamed", |_, d| {
            if let Reading::Value { value, .. } = &mut d.paired_hosts
                && let Some(second) = value.get_mut(1)
            {
                second.name = String::new();
            }
        });
    }

    // Scene `devices-earlier`: every value, the list included, from the link that dropped at
    // 14:29, on a link that is up again.
    #[test]
    fn devices_earlier() {
        scene("devices_earlier", |rig, d| {
            let now = rig.core().now().0;
            let dropped = dc_core::Timestamp::from_millis(now.as_millis().saturating_sub(180_000));
            d.make_stale(dropped);
            d.link = LinkState::Connected { since: now };
        });
    }
}
