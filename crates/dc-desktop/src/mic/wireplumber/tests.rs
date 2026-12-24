use serde_json::{Value, json};

use super::*;

const A2DP: &str = include_str!("../../../tests/fixtures/pw_dump_a2dp_observed.json");
const HEADSET: [u8; 6] = [0x02, 0, 0, 0, 0, 0x01];

/// Ids that copy the address into the id's first bytes, so a test can name the headset.
fn ids() -> DeviceIds {
    DeviceIds::new(|a| {
        let mut bytes = [0u8; 16];
        for (out, b) in bytes.iter_mut().zip(a) {
            *out = b;
        }
        DeviceId::from_bytes(bytes)
    })
}

fn headset() -> DeviceId {
    ids().of(HEADSET)
}

/// The observed dump, to change one thing in.
fn dump() -> Vec<Value> {
    let file: Value = serde_json::from_str(A2DP).unwrap();
    serde_json::from_value(file["dump"].clone()).unwrap()
}

fn parsed(dump: &[Value]) -> Result<(MicReading, BTreeMap<DeviceId, u64>), DesktopError> {
    parse(&serde_json::to_string(dump).unwrap(), &ids())
}

fn object(dump: &mut [Value], id: u64) -> &mut Value {
    dump.iter_mut().find(|o| o["id"] == json!(id)).unwrap()
}

// observed: tests/fixtures/pw_dump_a2dp_observed.json (its provenance line): the headset is
// listed for music, not muted, the switch to call quality is on (WirePlumber's default), and the
// computer has other microphones; the headset's microphone is node 132.
#[test]
fn the_observed_dump_reads_the_headset_for_music_and_unmuted() {
    let (reading, nodes) = parsed(&dump()).unwrap();
    assert_eq!(
        reading.headsets,
        BTreeMap::from([(
            headset(),
            Headset {
                muted: false,
                quality: Quality::Music
            }
        )])
    );
    assert_eq!(reading.keep, Keep::Off);
    assert!(reading.other_mic);
    assert_eq!(nodes, BTreeMap::from([(headset(), 132)]));
}

// observed: the same headset's `EnumProfile` (PipeWire 1.6.2, 2026-12-05) lists `off`,
// `a2dp-sink-sbc`, `a2dp-sink-sbc_xq`, `a2dp-sink`, `headset-head-unit-cvsd` and
// `headset-head-unit`: the last two are its call profiles.
#[test]
fn a_headset_in_its_call_profile_reads_call_quality() {
    let mut d = dump();
    object(&mut d, 134)["info"]["params"]["Profile"][0]["name"] = json!("headset-head-unit");
    let (reading, _) = parsed(&d).unwrap();
    assert_eq!(reading.headsets[&headset()].quality, Quality::Call);
    assert_eq!(quality_of("headset-head-unit-cvsd"), Quality::Call);
    assert_eq!(quality_of("a2dp-sink-sbc_xq"), Quality::Music);
    assert_eq!(quality_of("off"), Quality::Music);
    assert_eq!(quality_of("a2dp-sink-sbc"), Quality::Music);
}

#[test]
fn a_muted_source_reads_muted() {
    let mut d = dump();
    object(&mut d, 132)["info"]["params"]["Props"][0]["mute"] = json!(true);
    let (reading, _) = parsed(&d).unwrap();
    assert!(reading.headsets[&headset()].muted);
}

// derived-doc: `bluetooth.autoswitch-to-headset-profile`, WirePlumber 0.5 settings,
// https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html,
// read 2026-12-05: false keeps the headset out of its call profile.
#[test]
fn the_switch_to_call_quality_turned_off_reads_keep_on() {
    let mut d = dump();
    let settings = object(&mut d, 38);
    for m in settings["metadata"].as_array_mut().unwrap() {
        if m["key"] == json!(AUTOSWITCH) {
            m["value"] = json!(false);
        }
    }
    assert_eq!(parsed(&d).unwrap().0.keep, Keep::On);
}

#[test]
fn the_schema_default_is_used_while_no_value_is_set() {
    let mut d = dump();
    let settings = object(&mut d, 38);
    settings["metadata"]
        .as_array_mut()
        .unwrap()
        .retain(|m| m["key"] != json!(AUTOSWITCH));
    assert!(matches!(parsed(&d), Err(DesktopError::NoService)));
    d.push(json!({
        "id": 39,
        "type": "PipeWire:Interface:Metadata",
        "props": { "metadata.name": "schema-sm-settings" },
        "metadata": [{ "subject": 0, "key": AUTOSWITCH, "type": "Spa:String:JSON",
            "value": { "name": "Auto-switch to headset profile", "type": "bool", "default": true } }]
    }));
    assert_eq!(parsed(&d).unwrap().0.keep, Keep::Off);
}

// A session manager that is not WirePlumber 0.5 has no such setting: nothing can be changed, and
// the page says it needs WirePlumber.
#[test]
fn no_wireplumber_settings_is_no_service() {
    let mut d = dump();
    d.retain(|o| o["id"] != json!(38));
    assert!(matches!(parsed(&d), Err(DesktopError::NoService)));
}

#[test]
fn only_the_headset_microphone_means_no_other_microphone() {
    let mut d = dump();
    d.retain(|o| {
        !o["info"]["props"]["node.name"]
            .as_str()
            .is_some_and(|n| n.starts_with("alsa_input"))
    });
    let (reading, _) = parsed(&d).unwrap();
    assert!(!reading.other_mic);
    assert_eq!(reading.headsets.len(), 1);
}

// A source whose mute or headset cannot be read is left out, never shown with a guess.
#[test]
fn a_microphone_whose_mute_or_headset_is_unread_is_left_out() {
    let mut d = dump();
    object(&mut d, 132)["info"]["params"] = json!({});
    assert!(parsed(&d).unwrap().0.headsets.is_empty());
    let mut d = dump();
    object(&mut d, 134)["info"]["props"]["api.bluez5.address"] = json!("not an address");
    assert!(parsed(&d).unwrap().0.headsets.is_empty());
}

#[test]
fn an_answer_that_is_not_json_is_refused() {
    assert!(matches!(
        parse("not json", &ids()),
        Err(DesktopError::Refused(_))
    ));
}

// The runner, on harmless programs of the test machine (nothing of the sound system is run).
#[test]
fn a_program_that_is_not_installed_means_no_wireplumber() {
    let got = run("dc-test-no-such-program", &[], Duration::from_secs(1));
    assert_eq!(got, Err(DesktopError::NoService));
}

#[test]
fn a_program_that_fails_means_no_wireplumber_and_one_that_works_is_read() {
    assert_eq!(
        run("sh", &["-c", "exit 3"], Duration::from_secs(2)),
        Err(DesktopError::NoService)
    );
    assert_eq!(
        run("sh", &["-c", "printf ok"], Duration::from_secs(2)),
        Ok("ok".to_owned())
    );
}

#[test]
fn a_program_that_does_not_finish_in_time_is_stopped() {
    let started = Instant::now();
    let got = run("sleep", &["5"], Duration::from_millis(100));
    assert_eq!(
        got,
        Err(DesktopError::Refused(
            "sleep did not answer in time".to_owned()
        ))
    );
    assert!(started.elapsed() < Duration::from_secs(3));
}

/// WirePlumber while an app records from the headset (the fixture's provenance line).
const CALL: &str = include_str!("../../../tests/fixtures/pw_dump_call_simulated.json");

fn call() -> Vec<Value> {
    let file: Value = serde_json::from_str(CALL).unwrap();
    serde_json::from_value(file["dump"].clone()).unwrap()
}

fn put_back(dump: &[Value], seen: &BTreeMap<DeviceId, String>) -> Vec<(u64, i64)> {
    to_put_back(&serde_json::to_string(dump).unwrap(), &ids(), seen).unwrap()
}

#[test]
fn a_headset_an_app_records_from_reads_call_quality() {
    let (reading, _) = parsed(&call()).unwrap();
    assert_eq!(reading.headsets[&headset()].quality, Quality::Call);
    assert_eq!(reading.keep, Keep::Off);
    assert!(!reading.other_mic);
}

// simulated, 2026-12-24 (docs/music-quality.md): after `wpctl set-profile` the device's `Profile`
// still named the profile before, while the nodes were those of the new one.
#[test]
fn the_nodes_say_what_the_link_carries_when_the_profile_lags() {
    let mut d = call();
    object(&mut d, 46)["info"]["params"]["Profile"][0]["name"] = json!("a2dp-sink");
    assert_eq!(
        parsed(&d).unwrap().0.headsets[&headset()].quality,
        Quality::Call
    );
    let mut d = call();
    for o in &mut d {
        if o["info"]["props"]["api.bluez5.profile"] == json!("headset-head-unit") {
            o["info"]["props"]["api.bluez5.profile"] = json!("a2dp-sink");
        }
    }
    assert_eq!(
        parsed(&d).unwrap().0.headsets[&headset()].quality,
        Quality::Music
    );
}

// The bug: with the setting turned off during a call, WirePlumber leaves the headset in its call
// profile for good (simulated, 2026-12-24), so the music profile is put back by us.
#[test]
fn a_headset_in_call_quality_is_put_back_on_a_music_profile() {
    // Its indexes: 131073 `a2dp-sink`, 131074 `a2dp-sink-sbc_xq`.
    let mut d = call();
    d.retain(|o| o["props"]["metadata.name"] != json!("default-profile"));
    assert_eq!(put_back(&d, &BTreeMap::new()), [(46, 131_073)]);
    // The codec the person chose is not lost: the profile seen before the call, else the one
    // WirePlumber keeps.
    let seen = BTreeMap::from([(headset(), "a2dp-sink-sbc_xq".to_owned())]);
    assert_eq!(put_back(&d, &seen), [(46, 131_074)]);
    d.push(json!({
        "id": 90,
        "type": "PipeWire:Interface:Metadata",
        "props": { "metadata.name": "default-profile" },
        "metadata": [{ "subject": 0, "key": "bluez_card.02_00_00_00_00_01", "type": null,
            "value": "a2dp-sink-sbc_xq" }]
    }));
    assert_eq!(put_back(&d, &BTreeMap::new()), [(46, 131_074)]);
    // A call profile kept there is never put back.
    d.last_mut().unwrap()["metadata"][0]["value"] = json!("headset-head-unit");
    assert_eq!(put_back(&d, &BTreeMap::new()), [(46, 131_073)]);
}

#[test]
fn a_headset_in_music_quality_is_left_alone() {
    assert_eq!(put_back(&dump(), &BTreeMap::new()), []);
}

#[test]
fn the_music_profile_is_remembered_before_a_call() {
    let mut mics = WirePlumber::new(ids());
    let mut before = call();
    object(&mut before, 46)["info"]["params"]["Profile"][0]["name"] = json!("a2dp-sink-sbc_xq");
    before.retain(|o| {
        !o["info"]["props"]["api.bluez5.profile"]
            .as_str()
            .is_some_and(|p| p.starts_with("headset"))
    });
    mics.take(Ok(serde_json::to_string(&before).unwrap()))
        .unwrap();
    mics.take(Ok(serde_json::to_string(&call()).unwrap()))
        .unwrap();
    assert_eq!(
        mics.music.get(&headset()).map(String::as_str),
        Some("a2dp-sink-sbc_xq")
    );
}

// The page said "Needs WirePlumber. This computer uses PulseAudio." while WirePlumber restarted.
#[test]
fn a_restarting_sound_system_is_not_taken_for_one_without_wireplumber() {
    let mut mics = WirePlumber::new(ids());
    assert_eq!(
        mics.take(Err(DesktopError::NoService)).unwrap_err(),
        DesktopError::NoService
    );
    mics.take(Ok(serde_json::to_string(&dump()).unwrap()))
        .unwrap();
    let mut no_settings = dump();
    no_settings.retain(|o| o["id"] != json!(38));
    for gone in [
        Err(DesktopError::NoService),
        Ok(serde_json::to_string(&no_settings).unwrap()),
    ] {
        assert!(matches!(mics.take(gone), Err(DesktopError::Refused(_))));
    }
}

// The route's shape is the fixture's; `available` is "no", "yes" or "unknown" (PipeWire
// `spa/param/param.h`, `enum spa_param_availability`, 1.6.8, read 2026-12-24).
#[test]
fn an_empty_microphone_socket_is_not_another_microphone() {
    let with = |available: &str| {
        let mut d = call();
        d.push(
            json!({ "id": 70, "type": "PipeWire:Interface:Device", "info": {
            "props": { "device.api": "alsa", "device.name": "alsa_card.1" },
            "params": { "Route": [
                { "index": 1, "direction": "Output", "device": 3, "available": "yes" },
                { "index": 0, "direction": "Input", "device": 3, "available": available } ] } } }),
        );
        d.push(
            json!({ "id": 71, "type": "PipeWire:Interface:Node", "info": {
            "props": { "device.id": 70, "card.profile.device": 3, "media.class": "Audio/Source",
                "node.name": "alsa_input.1" },
            "params": { "Props": [{ "mute": false }] } } }),
        );
        parsed(&d).unwrap().0.other_mic
    };
    assert!(!with("no"));
    assert!(with("yes"));
    assert!(with("unknown"));
}
