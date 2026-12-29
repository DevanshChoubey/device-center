//! What a scene or a game may do to a magnetic keyboard: never how deep its keys must go, rapid trigger or second jobs. The keyboard stores those.

use super::tests_depth::{WASD, rig};
use super::*;
use crate::scenes::{Item, places};

/// Whether an item of a scene says how a key reacts. A new kind of item must be looked at here before it builds.
fn is_how_keys_react(item: &Item) -> bool {
    match item {
        // A headset, or a setting of the whole device: no such setting is about how a key reacts.
        Item::Bluetooth(_) | Item::Headset(_) | Item::Input(_) => false,
        // What a key does. How it reacts is another request (`KeyRequest::Depth`, `Depths` and `Job`).
        Item::Key { does, .. } => match does {
            KeyChange::Key(_)
            | KeyChange::Mouse(_)
            | KeyChange::Media(_)
            | KeyChange::Function(_)
            | KeyChange::Off
            | KeyChange::Original => false,
        },
    }
}

#[test]
fn a_scene_finds_nothing_about_how_changed_keys_react() {
    let r = rig();
    let keys = KeySet::of(WASD).unwrap();
    let done = Ok(WriteOutcome::Confirmed);
    let to = DepthChange::To(PressDepth(80));
    assert_eq!(r.service.set_depths(r.id, keys, to).wait(), done);
    r.clock.advance(2_000);
    let on = DepthChange::Rapid(true);
    assert_eq!(r.service.set_depths(r.id, keys, on).wait(), done);
    r.clock.advance(2_000);
    let job = JobChange::Use(KeyJob::Stays { repeats: false });
    assert_eq!(r.service.set_job(r.id, WASD[0], job).wait(), done);
    let all = places(&[], &[], &r.service.snapshots());
    assert_eq!(all.len(), 1);
    let found = all.iter().flat_map(|p| p.found.iter().chain(&p.keys));
    let items: Vec<Item> = found.filter_map(|f| f.now.clone().ok()).collect();
    assert!(!items.iter().any(is_how_keys_react), "{items:?}");
    // The keys do what they did, so there is nothing to put in a set of keys either.
    assert_eq!(all[0].keys, []);
}

#[test]
fn a_file_with_how_a_key_reacts_is_no_scene() {
    use serde_json::{from_value, json};
    // This is what a key looks like that can be in a file, so that the others fail for the right reason.
    let key = |does| json!({ "key": { "position": 14, "does": does } });
    assert!(from_value::<Item>(key(json!("Off"))).is_ok());
    for does in [
        json!({ "Depth": { "To": 80 } }),
        json!({ "Rapid": true }),
        json!({ "Job": "Off" }),
        serde_json::to_value(DepthChange::Rapid(true)).unwrap(),
        serde_json::to_value(JobChange::Use(KeyJob::Stays { repeats: false })).unwrap(),
    ] {
        assert!(from_value::<Item>(key(does.clone())).is_err(), "{does}");
    }
    for item in ["depth", "depths", "rapid", "job"] {
        let item = json!({ item: { "position": 14, "to": 80 } });
        assert!(from_value::<Item>(item.clone()).is_err(), "{item}");
    }
}

#[test]
fn a_program_or_a_game_never_changes_what_a_key_does() {
    let item = Item::Key {
        position: WASD[0],
        does: KeyChange::Off,
    };
    for kept in [None, Some(false), Some(true)] {
        assert!(!item.memory(kept).by_program());
    }
}

// Synthetic scene, covering a device whose writes briefly interrupt mouse input.
#[test]
fn an_imported_scene_cannot_change_a_wired_ironclaw() {
    use crate::scenes::{By, Do, Part, Reach, Run, Scene};

    let r = rig();
    let mut mouse = r.service.snapshots().remove(0);
    mouse.ids = (0x1B1C, 0x1B4C);
    mouse.by_cable = true;
    mouse.state = InputState::On;
    let id = mouse.peripheral.id;
    let here = places(&[], &[], &[mouse]);
    let mut scene = Scene::new("Pointer".to_owned());
    scene.parts.push(Part {
        reach: Reach::Input,
        model: Some("Corsair Ironclaw RGB Wireless".to_owned()),
        id: Some(id),
        items: vec![
            Item::Input(InputSetting::DpiActive(2)),
            Item::Input(InputSetting::Brightness(LightZone::Whole, 40)),
        ],
    });
    for by in [By::Hand, By::Program, By::Game] {
        let mut run = Run::new(&scene, &here, by);
        for action in run.due(&here, &|_| false) {
            assert_eq!(action, Do::Read(id));
            run.was_read(id, &Ok(()));
        }
        assert_eq!(run.due(&here, &|_| false), []);
        assert!(run.done());
    }
}
