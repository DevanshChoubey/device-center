//! The engine over a fake sound system. The fake's `pw-dump` answers have the shape of `PipeWire`
//! 1.0.5's (`id`, `type`, `info.props`, links with `output-node-id` / `input-node-id`); names and
//! addresses are made up (rule E8). WirePlumber 0.5's `sm-settings` metadata: see `mic`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::super::config::{config, controls, ramp};
use super::super::engine::{Engine, Host, Record, Status};
use super::super::profile::{Filter, FilterKind, Profile, ProfileError};
use super::super::response::peak;
use super::super::{SoundFixError, Store, name_from_file};
use crate::DesktopError;

#[expect(
    clippy::struct_excessive_bools,
    reason = "a fake: each switch is one fault"
)]
#[derive(Debug, Default)]
pub(super) struct World {
    smart: bool,
    easy_effects: bool,
    /// (node id, last address byte, name).
    pub(super) headphones: Vec<(u64, u8, &'static str)>,
    record: Option<Record>,
    pub(super) alive: bool,
    /// The process runs but `PipeWire` lists no filter of it (it restarted underneath).
    orphaned: bool,
    /// `pw-dump` cannot be run.
    pub(super) unreachable: bool,
    /// Whether the session manager links the filter.
    pub(super) links: bool,
    config: Option<String>,
    sent: Vec<String>,
}

#[derive(Clone)]
pub(super) struct Fake(pub(super) Arc<Mutex<World>>);

impl Host for Fake {
    fn dump(&mut self) -> Result<String, DesktopError> {
        let world = self.0.lock().unwrap();
        if world.unreachable {
            return Err(DesktopError::NoService);
        }
        let node = |id: u64, props: Value| json!({"id": id, "type": "PipeWire:Interface:Node", "info": {"props": props}});
        let mut objects = Vec::new();
        if world.smart {
            objects.push(json!({"id": 40, "type": "PipeWire:Interface:Metadata", "props": {"metadata.name": "sm-settings"}}));
        }
        if world.easy_effects {
            objects.push(node(
                41,
                json!({"node.name": "easyeffects_sink", "media.class": "Audio/Sink"}),
            ));
        }
        for (id, last, name) in &world.headphones {
            objects.push(node(*id, json!({"node.name": format!("bluez_output.{id}"), "media.class": "Audio/Sink",
                "node.description": name, "api.bluez5.address": format!("02:00:00:00:00:{last:02X}")})));
        }
        if world.alive && !world.orphaned {
            objects.push(node(
                90,
                json!({"node.name": "device-center.soundfix", "media.class": "Audio/Sink"}),
            ));
            objects.push(node(91, json!({"node.name": "device-center.soundfix.out"})));
            let target = world
                .record
                .as_ref()
                .and_then(|r| world.headphones.iter().find(|h| h.1 == r.address[5]));
            if let (true, Some((to, _, _))) = (world.links, target) {
                // PipeWire 1.0.5 lists one link per channel (seen here with a null sink).
                for id in [95, 96] {
                    objects.push(json!({"id": id, "type": "PipeWire:Interface:Link",
                        "info": {"output-node-id": 91, "input-node-id": to, "state": "paused"}}));
                }
            }
        }
        Ok(Value::Array(objects).to_string())
    }

    fn start(&mut self, config: &str, record: &Record) -> Result<(), DesktopError> {
        let mut world = self.0.lock().unwrap();
        world.config = Some(config.to_owned());
        world.record = Some(record.clone());
        world.alive = true;
        world.orphaned = false;
        Ok(())
    }

    fn record(&mut self) -> Option<Record> {
        self.0.lock().unwrap().record.clone()
    }

    fn alive(&mut self) -> bool {
        self.0.lock().unwrap().alive
    }

    fn set_controls(&mut self, node: u64, value: &str) -> Result<(), DesktopError> {
        assert_eq!(node, 90);
        self.0.lock().unwrap().sent.push(value.to_owned());
        Ok(())
    }

    fn stop(&mut self) -> Result<(), DesktopError> {
        let mut world = self.0.lock().unwrap();
        world.alive = false;
        world.record = None;
        Ok(())
    }

    fn wait(&mut self, _: Duration) {}
}

pub(super) fn world() -> Arc<Mutex<World>> {
    Arc::new(Mutex::new(World {
        smart: true,
        links: true,
        headphones: vec![(50, 1, "Test Buds")],
        ..World::default()
    }))
}

fn engine(world: &Arc<Mutex<World>>) -> Engine {
    Engine::new(Box::new(Fake(Arc::clone(world))))
}

fn profile() -> Profile {
    Profile {
        preamp: -6400,
        filters: vec![Filter {
            kind: FilterKind::Peaking,
            freq: 1_000_000,
            gain: 6000,
            q: 1000,
        }],
    }
}

#[test]
fn on_is_reported_once_pipewire_shows_the_filter_linked() {
    let w = world();
    let mut e = engine(&w);
    let on = e.turn_on("Made Up", &profile(), None).unwrap();
    assert_eq!(
        (on.headphones.name.as_str(), on.preamp),
        ("Test Buds", -6400)
    );
    assert!(matches!(
        e.status(),
        Ok(Status::On {
            preamp: -6400,
            easy_effects: false,
            ..
        })
    ));
    assert_eq!(
        e.turn_on("Made Up", &profile(), None),
        Err(SoundFixError::AlreadyOn)
    );
}

#[test]
fn a_filter_that_never_links_is_removed_and_not_called_on() {
    let w = world();
    w.lock().unwrap().links = false;
    let got = engine(&w).turn_on("Made Up", &profile(), None);
    assert_eq!(got, Err(SoundFixError::NotConfirmed));
    assert!(!w.lock().unwrap().alive);
}

#[test]
fn nothing_is_started_when_it_cannot_be_done_safely() {
    let refused = |change: fn(&mut World), wanted: Option<&str>| {
        let w = world();
        change(&mut w.lock().unwrap());
        let got = engine(&w)
            .turn_on("Made Up", &profile(), wanted)
            .unwrap_err();
        assert!(w.lock().unwrap().config.is_none(), "{got}");
        got
    };
    assert_eq!(
        refused(|w| w.smart = false, None),
        SoundFixError::NeedsWirePlumber
    );
    assert_eq!(
        refused(|w| w.easy_effects = true, None),
        SoundFixError::EasyEffects
    );
    assert_eq!(
        refused(|w| w.headphones.clear(), None),
        SoundFixError::NotConnected
    );
    assert_eq!(refused(|_| {}, Some("other")), SoundFixError::NotConnected);
    assert_eq!(
        refused(|w| w.headphones.push((51, 2, "Test Cans")), None),
        SoundFixError::Several(vec!["Test Buds".into(), "Test Cans".into()])
    );
}

#[test]
fn a_named_pair_is_the_only_one_it_applies_to() {
    let w = world();
    w.lock().unwrap().headphones.push((51, 2, "Test Cans"));
    engine(&w)
        .turn_on("Made Up", &profile(), Some("cans"))
        .unwrap();
    let w = w.lock().unwrap();
    let config = w.config.as_deref().unwrap();
    assert!(
        config.contains("filter.smart.target = { api.bluez5.address = \"02:00:00:00:00:02\" }")
    );
    assert!(!config.contains("02:00:00:00:00:01") && !config.contains("Test"));
}

#[test]
fn off_brings_the_level_back_in_steps_and_removes_the_filter() {
    let w = world();
    let mut e = engine(&w);
    e.turn_on("Made Up", &profile(), None).unwrap();
    assert_eq!(e.turn_off(), Ok(true));
    assert_eq!(e.status(), Ok(Status::Off));
    assert_eq!(e.turn_off(), Ok(false));
    let w = w.lock().unwrap();
    assert!(!w.alive);
    assert_eq!(w.sent.len(), 10);
    assert_eq!(
        w.sent[9],
        "{ params = [ \"preamp:Mult\" 1.000000 \"f1:Gain\" 0.000 ] }"
    );
}

#[test]
fn no_step_of_the_way_back_passes_0_db() {
    let mut p = profile();
    p.filters.push(Filter {
        freq: 1_200_000,
        ..p.filters[0]
    });
    p.preamp = -11_700;
    let steps = ramp(&p);
    let mut last = p.preamp;
    for step in &steps {
        assert!(step.preamp + peak(&step.filters) <= 0, "{step:?}");
        assert!(
            step.preamp >= last && step.preamp - last <= 1300,
            "{step:?}"
        );
        last = step.preamp;
    }
    assert_eq!(last, 0);
}

#[test]
fn headphones_that_leave_leave_it_waiting_and_a_dead_process_is_tidied() {
    let w = world();
    let mut e = engine(&w);
    e.turn_on("Made Up", &profile(), None).unwrap();
    w.lock().unwrap().headphones.clear();
    assert_eq!(
        e.status(),
        Ok(Status::Waiting {
            profile: "Made Up".into()
        })
    );
    w.lock().unwrap().headphones.push((50, 1, "Test Buds"));
    w.lock().unwrap().links = false;
    assert_eq!(
        e.status(),
        Ok(Status::NotRunning {
            profile: "Made Up".into()
        })
    );
    w.lock().unwrap().alive = false;
    assert_eq!(e.status(), Ok(Status::Stopped));
    assert_eq!(e.status(), Ok(Status::Off));
}

// provenance: observed on Ubuntu 26.10, PipeWire 1.6.8, 2026-12-22 (headless, null sinks): after
// PipeWire restarts, the `pipewire -c` process stays running with no filter in the new graph.
#[test]
fn a_process_whose_filter_is_gone_is_stopped_and_can_be_started_again() {
    let w = world();
    let mut e = engine(&w);
    e.turn_on("Made Up", &profile(), None).unwrap();
    w.lock().unwrap().orphaned = true;
    assert_eq!(e.status(), Ok(Status::Stopped));
    assert!(!w.lock().unwrap().alive);
    e.turn_on("Made Up", &profile(), None).unwrap();
    w.lock().unwrap().orphaned = true;
    e.turn_on("Made Up", &profile(), None).unwrap();
    assert!(!w.lock().unwrap().orphaned);
}

#[test]
fn a_sound_system_that_cannot_be_reached_is_named_as_the_reason() {
    let w = world();
    w.lock().unwrap().unreachable = true;
    let got = engine(&w).turn_on("Made Up", &profile(), None);
    assert_eq!(got, Err(SoundFixError::NeedsWirePlumber));
}

#[test]
fn the_filter_text_holds_the_safe_preamp_and_only_numbers() {
    let text = config(&profile(), [2, 0, 0, 0, 0, 1]);
    // 10^(-6.4/20) = 0.478630…, computed with Python's math module.
    assert!(text.contains("label = linear control = { \"Mult\" = 0.478630 \"Add\" = 0.0 }"));
    assert!(text.contains("name = f1 label = bq_peaking control = { \"Freq\" = 1000.000 \"Q\" = 1.000 \"Gain\" = 6.000 }"));
    assert!(text.contains("{ output = \"preamp:Out\" input = \"f1:In\" }"));
    for line in [
        "filter.smart = true",
        "node.dont-fallback = true",
        "node.linger = true",
        "node.dont-move = true",
    ] {
        assert!(text.contains(line), "{line}");
    }
    assert!(controls(&profile()).starts_with("{ params = [ \"preamp:Mult\" 0.478630 "));
}

#[test]
fn only_a_safe_rewrite_of_the_file_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("Made Up ParametricEQ.txt");
    std::fs::write(
        &file,
        "# keep out\nPreamp: -6 dB\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\n",
    )
    .unwrap();
    let store = Store::new(tmp.path().join("store"));
    assert_eq!(store.names(), Ok(vec![]));
    let name = name_from_file(&file);
    assert_eq!(name, "Made Up");
    let kept = store.import(&file, &name).unwrap();
    assert_eq!(store.load(&name), Ok(kept.clone()));
    assert_eq!(store.names(), Ok(vec!["Made Up".into()]));
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("store/Made Up.txt")).unwrap(),
        kept.text()
    );
    for bad in ["", "..", "../x", "a/b", ".hidden"] {
        assert_eq!(store.load(bad), Err(SoundFixError::BadName), "{bad}");
    }
    assert_eq!(store.load("none"), Err(SoundFixError::NoProfile));
    std::fs::write(&file, "GraphicEQ: 20 -1; 30 -1\n").unwrap();
    assert_eq!(
        store.import(&file, "g"),
        Err(ProfileError::GraphicEq.into())
    );
    assert_eq!(
        store.import(tmp.path(), "d"),
        Err(ProfileError::NotText.into())
    );
    assert_eq!(store.names(), Ok(vec!["Made Up".into()]));
}
