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
