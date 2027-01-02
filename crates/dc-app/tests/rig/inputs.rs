//! Made-up mice and keyboards on USB, and a service that keeps what it was asked (`input_page.rs`, `input_keys.rs`).

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test support: a scene that cannot be built must stop the test"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::buttons::{ButtonPressed, ButtonsState, Wanted};
use dc_api::input_devices::picture::{Picture, PictureError};
use dc_api::input_devices::{
    Colour, DepthLimits, Dpi, DpiStages, Extras, InputDevices, InputField, InputKeys, InputSetting,
    InputSettings, InputSnapshot, InputState, KeyAction, KeyBinding, KeyColours, KeyCopyChoice,
    KeyDepth, KeyEnds, KeyJob, KeyJobs, KeyLayers, KeyMap, KeyMemory, KeyOffer, KeyPosition,
    KeyRequest, KeyStroke, KeyWrite, LayerKey, LiftOff, Light, LightEffect, LightTraits, LightZone,
    Limits, Macro, MacroEnd, MacroId, MediaKey, MoreKeys, MouseButton, MouseFunction, NO_ACCESS,
    Offer, OlderCopy, OtherAction, Painted, PairRoom, PressDepth, RapidMove, RapidMoves, Sending,
    SentNote, TrialView, Trials, Unstored, WheelMode, layer_action,
};
use dc_api::peripherals::{Charge, Kind, Peripheral, PeripheralBattery};
use dc_api::testing::ReplayOptions;
use dc_api::{ApiError, WriteOutcome};
use dc_app::input_devices::{Answer, InputHub, InputService, ScreenTask, TrialAsk};
use dc_app::route::Route;
use dc_app::view::input::extras::ExtraAsk;
use dc_app::view::input::key_colours::PaintAsk;
use dc_core::input::SleepTimer;
use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Percent, ReadError, Reading, Timestamp, WriteState,
};

use super::{Rig, Screen, ThemeMode};

pub const MOUSE: &str = "Razer Basilisk V3 Pro";
pub const KEYBOARD: &str = "MonsGeek M1 V5 HE";

pub fn at(time: &str) -> Timestamp {
    let t: jiff::Timestamp = format!("2026-11-25T{time}:00Z").parse().unwrap();
    Timestamp::from_millis(t.as_millisecond())
}

pub fn read<T>(value: T) -> Reading<T> {
    let read_at = at("14:32");
    Reading::Value {
        value,
        freshness: Freshness::Snapshot { read_at },
    }
}

pub fn can(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

pub fn settings(all: &[(Offer, InputSetting)]) -> InputSettings {
    let values = all.iter().map(|(offer, value)| {
        assert_eq!(offer.field, value.field());
        (offer.field, read(WriteState::Confirmed(value.clone())))
    });
    InputSettings {
        values: values.collect(),
        offers: all.iter().map(|(offer, _)| offer.clone()).collect(),
        profile_lights: std::collections::BTreeMap::new(),
        not_tried: Vec::new(),
        new_effects: Vec::new(),
        // In these tests: what an offer says is lost, the device is known not to store.
        unstored: all
            .iter()
            .filter(|(offer, _)| !offer.kept)
            .map(|(offer, _)| (offer.field, Unstored::Any))
            .collect(),
        unstored_tried: Vec::new(),
        light_traits: LightTraits::default(),
        left_out: None,
        stage_unknown: false,
        by_hand_only: false,
        kept_copy: None,
    }
}

pub fn device(id: u8, name: &str, kind: Kind, by_cable: bool) -> InputSnapshot {
    // A device as the service makes it, then given a name and an id of its own.
    let clock = Clock::fixed(at("14:32"));
    let real = InputDevices::replay("device 1532 00ab\n", [0; 32], clock, Arc::new(|| {})).unwrap();
    real.listed().wait().unwrap();
    let mut s = real.snapshots().remove(0);
    s.peripheral.id = DeviceId::from_bytes([id; 16]);
    s.peripheral.name = Some(name.to_owned());
    s.peripheral.kind = kind;
    s.peripheral.link = LinkState::Connected { since: at("14:00") };
    s.state = InputState::On;
    s.by_cable = by_cable;
    // Those that store macros are in `input_macros.rs`.
    s.stores_macros = false;
    s
}

pub fn charged(mut s: InputSnapshot, percent: u8) -> InputSnapshot {
    s.peripheral.batteries[0].reading = read(PeripheralBattery {
        charge: Charge::Percent(Percent::new(percent).unwrap()),
        charging: Some(false),
    });
    s
}

pub const GREEN: Colour = Colour {
    r: 0x34,
    g: 0xD0,
    b: 0x58,
};
pub const BLUE: Colour = Colour {
    r: 0x2F,
    g: 0x6B,
    b: 0xFF,
};

pub fn light(effect: LightEffect, colour: Option<Colour>, speed: Option<u8>) -> Light {
    Light {
        effect,
        colour,
        second: None,
        speed,
    }
}

pub fn stages(list: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: list.iter().map(|v| Dpi { x: *v, y: *v }).collect(),
        active,
    })
}

pub fn percent_offer(zone: LightZone, step: u16) -> Offer {
    let limits = Limits::Range {
        min: 0,
        max: 100,
        step,
    };
    can(InputField::Brightness(zone), limits)
}

pub fn mouse() -> InputSnapshot {
    let mut s = charged(device(1, MOUSE, Kind::Mouse, false), 56);
    let dpi = |stages| Limits::Dpi {
        fewest: 1,
        min: 100,
        max: 30_000,
        step: 1,
        stages,
    };
    let lights = |zone| {
        use LightEffect::{Breathing, Off, Reactive, Spectrum, Static};
        let effects = vec![Off, Static, Breathing, Spectrum, Reactive];
        can(
            InputField::Light(zone),
            Limits::Light {
                effects,
                speeds: 4,
                timed: Vec::new(),
                colours: true,
            },
        )
    };
    let (logo, wheel, strip) = (LightZone::Logo, LightZone::Wheel, LightZone::Strip);
    s.settings = Some(settings(&[
        (
            can(InputField::Dpi, dpi(1)),
            InputSetting::Dpi(Dpi { x: 1600, y: 1600 }),
        ),
        (
            can(InputField::DpiStages, dpi(5)),
            stages(&[400, 800, 1600, 3200], 2),
        ),
        (
            can(
                InputField::PollingRate,
                Limits::Choices(vec![125, 500, 1000]),
            ),
            InputSetting::PollingRate(1000),
        ),
        (
            can(
                InputField::SleepAfter,
                Limits::Range {
                    min: 60,
                    max: 900,
                    step: 60,
                },
            ),
            InputSetting::SleepAfter(300),
        ),
        (
            can(InputField::Wheel, Limits::Fixed),
            InputSetting::Wheel(WheelMode::Steps),
        ),
        (
            can(InputField::WheelAcceleration, Limits::Fixed),
            InputSetting::WheelAcceleration(false),
        ),
        (
            can(InputField::SmartReel, Limits::Fixed),
            InputSetting::SmartReel(true),
        ),
        (
            lights(logo),
            InputSetting::Light(logo, light(LightEffect::Static, Some(GREEN), None)),
        ),
        (
            lights(wheel),
            InputSetting::Light(wheel, light(LightEffect::Spectrum, None, Some(2))),
        ),
        (
            lights(strip),
            InputSetting::Light(strip, light(LightEffect::Reactive, Some(BLUE), Some(2))),
        ),
        (percent_offer(logo, 1), InputSetting::Brightness(logo, 80)),
        (percent_offer(wheel, 1), InputSetting::Brightness(wheel, 60)),
        (percent_offer(strip, 1), InputSetting::Brightness(strip, 80)),
    ]));
    s
}

/// The mouse with three profiles set up, using the one with this number, counted from 1.
pub fn mouse_on(profile: u8) -> InputSnapshot {
    let mut s = mouse();
    let all = s.settings.as_mut().unwrap();
    let offer = can(InputField::Profile, Limits::Choices(vec![0, 1, 2]));
    all.offers.insert(0, offer);
    all.profile_lights = [(0, "white"), (1, "red"), (2, "green")].into();
    let used = WriteState::Confirmed(InputSetting::Profile(profile - 1));
    all.values.insert(InputField::Profile, read(used));
    if profile == 1 {
        return s;
    }
    let dpi = InputSetting::Dpi(Dpi { x: 1200, y: 1200 });
    let s = with(s, InputField::Dpi, read(WriteState::Confirmed(dpi)));
    let five = stages(&[800, 1200, 1600, 2400, 3200], 1);
    with(s, InputField::DpiStages, read(WriteState::Confirmed(five)))
}

/// It uses profile 2, and nothing else is read since.
pub fn mouse_on_unread_profile() -> InputSnapshot {
    let mut s = mouse_on(2);
    for (field, value) in &mut s.settings.as_mut().unwrap().values {
        if *field != InputField::Profile {
            *value = Reading::Error(ReadError::NotReadYet);
        }
    }
    s
}

/// Its profile can only be read, for this reason. `known` are the profiles it named, counted from 0.
pub fn mouse_with_one_profile(why: &str, known: &[u16]) -> InputSnapshot {
    let mut s = mouse_on(1);
    let all = s.settings.as_mut().unwrap();
    all.offers[0].limits = Limits::Choices(known.to_vec());
    all.offers[0].read_only = Some(why.to_owned());
    // Only the lights of the profiles it named.
    all.profile_lights
        .retain(|n, _| known.contains(&u16::from(*n)));
    s
}

pub fn keyboard() -> InputSnapshot {
    use LightEffect::{Breathing, Reactive, Spectrum, Static, Wave};
    let mut s = device(2, KEYBOARD, Kind::Keyboard, true);
    s.peripheral.batteries[0].reading = Reading::Unsupported {
        reason: "not by cable".to_owned(),
    };
    let keys = LightZone::Keys;
    let effects = vec![Static, Breathing, Spectrum, Wave, Reactive];
    let timer = |timer, times: &[u16], now| {
        (
            can(InputField::Sleep(timer), Limits::Choices(times.to_vec())),
            InputSetting::Sleep(timer, now),
        )
    };
    let shown = |field, why: &str| Offer {
        field,
        limits: Limits::Choices(Vec::new()),
        read_only: Some(why.to_owned()),
        kept: true,
    };
    s.settings = Some(settings(&[
        (
            can(
                InputField::Light(keys),
                Limits::Light {
                    effects,
                    speeds: 4,
                    timed: Vec::new(),
                    colours: true,
                },
            ),
            InputSetting::Light(keys, light(Breathing, Some(GREEN), Some(2))),
        ),
        (percent_offer(keys, 25), InputSetting::Brightness(keys, 75)),
        (
            can(InputField::Profile, Limits::Choices(vec![0, 1, 2, 3])),
            InputSetting::Profile(0),
        ),
        timer(SleepTimer::LightsReceiver, &[120, 180, 600], 120),
        timer(SleepTimer::DeepReceiver, &[600, 1200, 1680, 1800], 1680),
        (
            shown(InputField::Debounce, "which values are safe is not known"),
            InputSetting::Debounce(5),
        ),
        (
            can(InputField::ArrowSwap, Limits::Fixed),
            InputSetting::ArrowSwap(false),
        ),
        (
            shown(
                InputField::PollingRate,
                "This is the rate stored in the keyboard. Some keyboards do not use it",
            ),
            InputSetting::PollingRate(1000),
        ),
    ]));
    s
}

/// With another reading of one setting.
pub fn with(
    mut s: InputSnapshot,
    field: InputField,
    r: Reading<WriteState<InputSetting>>,
) -> InputSnapshot {
    s.settings.as_mut().unwrap().values.insert(field, r);
    s
}

pub fn now_of(s: &InputSnapshot, field: InputField) -> InputSetting {
    let value = s.settings.as_ref().unwrap().values[&field].value();
    value.unwrap().shown().clone()
}

pub fn pending(s: InputSnapshot, requested: InputSetting) -> InputSnapshot {
    let field = requested.field();
    let last_confirmed = now_of(&s, field);
    let since = at("14:32");
    with(
        s,
        field,
        read(WriteState::Pending {
            requested,
            last_confirmed,
            since,
        }),
    )
}

pub fn failed(s: InputSnapshot, requested: InputSetting) -> InputSnapshot {
    let field = requested.field();
    let last_confirmed = now_of(&s, field);
    with(
        s,
        field,
        read(WriteState::NotConfirmed {
            requested,
            last_confirmed,
        }),
    )
}

/// Away since 14:29, with what was read before.
pub fn away(mut s: InputSnapshot, state: InputState) -> InputSnapshot {
    let since = at("14:29");
    s.state = state;
    s.peripheral = s.peripheral.gone(since);
    let values = std::mem::take(&mut s.settings.as_mut().unwrap().values);
    let old = values.into_iter().map(|(f, r)| (f, r.make_stale(since)));
    s.settings.as_mut().unwrap().values = old.collect::<BTreeMap<_, _>>();
    if let Some(keys) = &mut s.keys {
        keys.map = keys.map.clone().make_stale(since);
    }
    s
}

/// Never read, because of `state`.
pub fn unread(mut s: InputSnapshot, state: InputState) -> InputSnapshot {
    s.peripheral.link = LinkState::NotConnected { last_seen: None };
    s.peripheral.batteries[0].reading = match state {
        InputState::NoAccess => Reading::Unsupported {
            reason: NO_ACCESS.to_owned(),
        },
        InputState::NotReadYet => Reading::Error(ReadError::NotReadYet),
        InputState::NoAnswer => Reading::Error(ReadError::NoReply),
        InputState::On | InputState::Off | InputState::Unplugged | InputState::Failed(_) => {
            Reading::Error(ReadError::NotConnected)
        }
    };
    s.state = state;
    s.settings = None;
    s.keys = None;
    s
}

#[derive(Default)]
pub struct State {
    pub list: Vec<InputSnapshot>,
    pub connected: Vec<ConnectedInput>,
    pub reads: Vec<DeviceId>,
    pub read_ends: Option<Result<(), ApiError>>,
    pub sets: Vec<InputSetting>,
    /// Those of them that the device must not store.
    pub for_now: Vec<InputSetting>,
    /// How often the settings from before were asked back.
    pub put_backs: usize,
    /// How often what the mouse holds was asked to be kept.
    pub keeps: usize,
    /// Whether a change is in the list at once, as the device says it afterwards.
    pub applies: bool,
    pub set_ends: Option<Result<WriteOutcome, ApiError>>,
    pub check_ends: Option<Result<dc_api::check::Report, ApiError>>,
    pub key_reads: usize,
    pub key_read_ends: Option<Result<(), ApiError>>,
    pub key_sets: Vec<KeyRequest>,
    pub copies: Vec<KeyCopyChoice>,
    pub copy_ends: Option<Result<(), ApiError>>,
    pub macro_reads: usize,
    pub macro_read_ends: Option<Result<(), ApiError>>,
    pub macro_asks: Vec<AskedMacro>,
    pub macro_ends: Option<Result<MacroEnd, ApiError>>,
    pub trials: Trials,
    pub last_sent: Option<SentNote>,
    pub extras: Option<Extras>,
    pub extra_asks: Vec<ExtraAsk>,
    pub extra_ends: Option<Result<WriteOutcome, ApiError>>,
    /// The places the device was sent to, and how that ends.
    pub left_to: Vec<u8>,
    pub left_ends: Option<Result<(), ApiError>>,
    pub can_keep: bool,
    pub picture_paths: Vec<PathBuf>,
    pub picture: Option<Result<Picture, PictureError>>,
    pub pictures: Vec<(DeviceId, Picture)>,
    pub picture_sent: Option<Result<Timestamp, ApiError>>,
    pub picture_stop: usize,
    pub releases: Vec<DeviceId>,
    pub picture_released: Option<Result<(), ApiError>>,
    pub sent: Vec<Sending>,
    pub send_ends: Option<Result<SentNote, ApiError>>,
    /// What a keyboard says of the colours of its keys, how often it was asked, and what it was asked for.
    pub colours: Option<KeyColours>,
    pub colour_reads: usize,
    pub paints: Vec<PaintAsk>,
    pub paint_ends: Option<Result<Painted, ApiError>>,
    pub trial: Option<TrialView>,
    pub trial_asks: Vec<TrialAsk>,
    pub trial_ends: Option<Result<(), ApiError>>,
    /// What the mice said of their buttons, what was last asked of them and the presses not taken yet.
    pub button_states: std::collections::BTreeMap<DeviceId, ButtonsState>,
    pub wanted_buttons: Wanted,
    pub button_presses: Vec<ButtonPressed>,
}

/// What the app asked of the macros of a mouse.
#[derive(Debug, Clone, PartialEq)]
pub enum AskedMacro {
    Store(KeyPosition, String, Macro),
    Give(KeyPosition, MacroId),
    Delete(MacroId),
    Hide(MacroId),
}

/// A service that keeps what it was asked and answers when the test says so.
#[derive(Clone, Default)]
pub struct Fake(pub Arc<Mutex<State>>);

impl InputService for Fake {
    fn watch_buttons(&self, wanted: Wanted) {
        self.0.lock().unwrap().wanted_buttons = wanted;
    }

    fn button_states(&self) -> std::collections::BTreeMap<DeviceId, ButtonsState> {
        self.0.lock().unwrap().button_states.clone()
    }

    fn button_presses(&self) -> Vec<ButtonPressed> {
        std::mem::take(&mut self.0.lock().unwrap().button_presses)
    }

    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.0.lock().unwrap().list.clone()
    }

    fn connected(&self, _system: &[Peripheral]) -> Vec<ConnectedInput> {
        self.0.lock().unwrap().connected.clone()
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().reads.push(id);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().read_ends.clone())
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        let mut now = self.0.lock().unwrap();
        if now.applies {
            let field = setting.field();
            for s in now.list.iter_mut().filter(|s| s.peripheral.id == id) {
                let said = read(WriteState::Confirmed(setting.clone()));
                *s = with(s.clone(), field, said);
            }
        }
        now.sets.push(setting);
        drop(now);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }

    fn put_settings_back(&self, _id: DeviceId) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().put_backs += 1;
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }

    fn keep_settings(&self, _id: DeviceId) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().keeps += 1;
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }

    fn set_for_now(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().for_now.push(setting.clone());
        self.set(id, setting)
    }

    fn read_keys(&self, _id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().key_reads += 1;
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().key_read_ends.clone())
    }

    fn set_keys(&self, _id: DeviceId, requested: KeyRequest) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().key_sets.push(requested);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().set_ends.clone())
    }

    fn read_macros(&self, _id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().macro_reads += 1;
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().macro_read_ends.clone())
    }

    fn store_macro(
        &self,
        _: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd> {
        self.ask_macro(AskedMacro::Store(to, name.to_owned(), new))
    }

    fn give_macro(&self, _: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd> {
        self.ask_macro(AskedMacro::Give(to, given))
    }

    fn delete_macro(&self, _: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        self.ask_macro(AskedMacro::Delete(which))
    }

    fn hide_macro(&self, _: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        self.ask_macro(AskedMacro::Hide(which))
    }

    fn choose_copy(&self, _id: DeviceId, choice: KeyCopyChoice) -> Answer<()> {
        self.0.lock().unwrap().copies.push(choice);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().copy_ends.clone())
    }

    fn check(&self, _id: DeviceId) -> Answer<dc_api::check::Report> {
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().check_ends.clone())
    }

    fn trials(&self, _id: DeviceId) -> Trials {
        self.0.lock().unwrap().trials.clone()
    }

    fn extras(&self, _id: DeviceId) -> Option<Extras> {
        self.0.lock().unwrap().extras.clone()
    }

    fn read_extras(&self, _id: DeviceId) -> Answer<()> {
        Box::new(|| Some(Ok(())))
    }

    fn ask_extra(&self, _id: DeviceId, ask: ExtraAsk) -> Answer<WriteOutcome> {
        self.0.lock().unwrap().extra_asks.push(ask);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().extra_ends.clone())
    }

    fn send_to_computer(&self, _id: DeviceId, to: u8) -> Answer<()> {
        self.0.lock().unwrap().left_to.push(to);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().left_ends.clone())
    }

    fn last_sent(&self, _id: DeviceId) -> Option<SentNote> {
        self.0.lock().unwrap().last_sent
    }

    fn can_keep(&self, _id: DeviceId) -> bool {
        self.0.lock().unwrap().can_keep
    }

    fn send_unread(&self, _id: DeviceId, what: Sending) -> Answer<SentNote> {
        self.0.lock().unwrap().sent.push(what);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().send_ends.clone())
    }

    fn load_picture(
        &self,
        _: &dc_api::input_devices::picture::Loader,
        path: PathBuf,
        _: dc_api::Repaint,
    ) -> Answer<Result<Picture, PictureError>> {
        self.0.lock().unwrap().picture_paths.push(path);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().picture.clone().map(Ok))
    }

    fn send_picture(&self, id: DeviceId, picture: Picture) -> Option<ScreenTask> {
        self.0.lock().unwrap().pictures.push((id, picture));
        let sent = Arc::clone(&self.0);
        let release = Arc::clone(&self.0);
        let stop = Arc::clone(&self.0);
        Some(ScreenTask {
            sent: Box::new(move || sent.lock().unwrap().picture_sent.clone()),
            release: Box::new(move || release.lock().unwrap().picture_released.clone()),
            stop: Box::new(move || stop.lock().unwrap().picture_stop += 1),
        })
    }

    fn release_screen(&self, id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().releases.push(id);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().picture_released.clone())
    }

    fn key_colours(&self, _id: DeviceId) -> Option<KeyColours> {
        self.0.lock().unwrap().colours.clone()
    }

    fn read_key_colours(&self, _id: DeviceId) -> Answer<()> {
        self.0.lock().unwrap().colour_reads += 1;
        Box::new(|| Some(Ok(())))
    }

    fn paint(&self, _id: DeviceId, ask: PaintAsk) -> Answer<Painted> {
        self.0.lock().unwrap().paints.push(ask);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().paint_ends.clone())
    }

    fn trial(&self) -> Option<TrialView> {
        self.0.lock().unwrap().trial.clone()
    }

    fn ask_trial(&self, asked: TrialAsk) -> Answer<()> {
        self.0.lock().unwrap().trial_asks.push(asked);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().trial_ends.clone())
    }
}

impl Fake {
    fn ask_macro(&self, asked: AskedMacro) -> Answer<MacroEnd> {
        self.0.lock().unwrap().macro_asks.push(asked);
        let state = Arc::clone(&self.0);
        Box::new(move || state.lock().unwrap().macro_ends.clone())
    }

    pub fn key_sets(&self) -> Vec<KeyRequest> {
        self.0.lock().unwrap().key_sets.clone()
    }

    pub fn with(list: Vec<InputSnapshot>) -> Self {
        let fake = Self::default();
        let mut state = fake.0.lock().unwrap();
        // Its keys are not known, unless the scene has some.
        let known = |s: &InputSnapshot| s.keys.is_some();
        let reason = "not known";
        state.key_read_ends =
            (!list.iter().any(known)).then_some(Err(ApiError::NotSupported { reason }));
        state.list = list;
        drop(state);
        fake
    }

    pub fn sets(&self) -> Vec<InputSetting> {
        self.0.lock().unwrap().sets.clone()
    }
}

/// The app at 14:32 on Home with these devices.
pub fn home(fake: &Fake, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new("xm4_mock_base_derived.txt", ReplayOptions::default(), theme);
    rig.at("14:32:00");
    rig.use_inputs(InputHub::on(fake.clone()));
    rig.advance_ms(100);
    rig.show(Screen::Home);
    rig
}

/// The app with the page of the first device open, in a window tall enough for all of it.
pub fn page_in(fake: &Fake, theme: ThemeMode) -> Rig {
    let mut rig = home(fake, theme);
    rig.resize(1140.0, 1800.0, 1.0);
    let id = fake.0.lock().unwrap().list[0].peripheral.id;
    rig.go(Route::Device(id));
    rig.advance_ms(100);
    rig
}

pub fn page(s: InputSnapshot) -> (Rig, Fake) {
    let fake = Fake::with(vec![s]);
    (page_in(&fake, ThemeMode::Dark), fake)
}

impl Rig {
    pub fn paste_path(&mut self, path: &str) {
        self.harness
            .input_mut()
            .events
            .push(egui::Event::Paste(path.to_owned()));
        self.harness.step();
        self.settle_spinning();
    }

    pub fn drop_file(&mut self, path: &str) {
        #[derive(Debug)]
        struct DropPath(PathBuf);
        impl egui::DroppedFile for DropPath {
            fn path(&self) -> &Path {
                &self.0
            }

            fn bytes(&self) -> Result<Vec<u8>, String> {
                Err("The UI must never read the file itself".to_owned())
            }
        }
        self.harness
            .input_mut()
            .dropped_files
            .push(Arc::new(DropPath(path.into())));
        self.harness.step();
        self.settle_spinning();
    }
}

pub fn painted(rig: &Rig) -> Vec<String> {
    rig.painted_texts().into_iter().map(|t| t.0).collect()
}

pub fn shows(name: &str, rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(
            shown.iter().any(|t| t == text),
            "{name}: {text}: {shown:#?}"
        );
    }
}

pub fn hides(name: &str, rig: &Rig, texts: &[&str]) {
    let shown = painted(rig);
    for text in texts {
        assert!(!shown.iter().any(|t| t == text), "{name}: {text}");
    }
}

// ---- Keys. The names, places and reasons are those of the service (crates/dc-protocol/src/input/razer/buttons
// and rongyuan/keymap/boards.rs); what the keys do is made up.

pub fn offer(position: u8, name: &str, read_only: Option<&str>) -> KeyOffer {
    KeyOffer {
        position: KeyPosition::from(position),
        name: name.to_owned(),
        read_only: read_only.map(str::to_owned),
    }
}

pub fn stroke(modifiers: u8, usage: u8) -> KeyAction {
    KeyAction::Key(KeyStroke::new(modifiers, usage).unwrap())
}

/// The keys, what they do, and those that were changed here with what they did before.
pub fn keys(all: Vec<(KeyOffer, KeyAction)>, changed: &[(u8, KeyAction)]) -> InputKeys {
    let binding = |position, action| KeyBinding { position, action };
    let map = KeyMap {
        profile: 1,
        keys: all.iter().map(|(o, a)| binding(o.position, *a)).collect(),
    };
    InputKeys {
        offers: all.into_iter().map(|(offer, _)| offer).collect(),
        map: read(map),
        depths: Vec::new(),
        limits: None,
        profile_depth: None,
        original_profile_depth: None,
        profile_keys: Vec::new(),
        memory: KeyMemory::Stored,
        not_tried: false,
        layer_not_tried: false,
        layer_unsure: false,
        fixed: None,
        rapid_needs_one: false,
        farthest_move: None,
        one_move: false,
        more: MoreKeys::default(),
        media_not_tried: false,
        other_keys: None,
        functions: Vec::new(),
        depths_not_tried: false,
        rapid_not_tried: false,
        letter_jobs: Vec::new(),
        jobs: dc_api::input_devices::KeyJobs::default(),
        changed_jobs: Vec::new(),
        deeper: None,
        deeper_before: None,
        older: Vec::new(),
        changed_depths: Vec::new(),
        changed_rapid: Vec::new(),
        changed_moves: Vec::new(),
        changed_bottoms: Vec::new(),
        let_go: false,
        changed_let_go: Vec::new(),
        top: false,
        changed_tops: Vec::new(),
        changed_settings: Vec::new(),
        to_keep: None,
        kept_here: false,
        cut_off: false,
        ready: None,
        read_by_another: None,
        no_original: Vec::new(),
        not_possible: Vec::new(),
        own: Vec::new(),
        has_backup: !changed.is_empty(),
        changed: changed
            .iter()
            .map(|(p, a)| binding(KeyPosition::from(*p), *a))
            .collect(),
        change: None,
    }
}

pub const TILT_LEFT: KeyPosition = KeyPosition(0x34);

/// The Basilisk V3 Pro with its wheel's tilt changed to the volume.
pub fn mouse_with_keys() -> InputSnapshot {
    const MAIN: Option<&str> = Some("the main buttons and the wheel stay as they are");
    const UNSETTLED: Option<&str> = Some("the sources do not agree on what this button is");
    let click = KeyAction::Mouse;
    let other = KeyAction::Other;
    let mut s = mouse();
    s.keys = Some(keys(
        vec![
            (offer(0x01, "Left button", MAIN), click(MouseButton::Left)),
            (offer(0x02, "Right button", MAIN), click(MouseButton::Right)),
            (offer(0x03, "Wheel click", None), click(MouseButton::Middle)),
            (offer(0x04, "Back button", None), click(MouseButton::Back)),
            (
                offer(0x05, "Forward button", None),
                click(MouseButton::Forward),
            ),
            (offer(0x0F, "Thumb button", None), other(OtherAction::Dpi)),
            (
                offer(0x34, "Wheel tilt left", None),
                KeyAction::Media(MediaKey::VolumeDown),
            ),
            (
                offer(0x35, "Wheel tilt right", None),
                KeyAction::Media(MediaKey::VolumeUp),
            ),
            (offer(0x60, "DPI button", None), other(OtherAction::Dpi)),
            (offer(0x09, "Wheel up", MAIN), click(MouseButton::WheelUp)),
            (
                offer(0x0A, "Wheel down", MAIN),
                click(MouseButton::WheelDown),
            ),
            (
                offer(0x6A, "Wheel mode button", UNSETTLED),
                other(OtherAction::WheelMode),
            ),
            (
                offer(0x0E, "Profile button", UNSETTLED),
                other(OtherAction::Profile),
            ),
        ],
        &[
            (0x34, other(OtherAction::Repeat)),
            (0x35, other(OtherAction::Repeat)),
        ],
    ));
    s
}

/// A G502 X LIGHTSPEED that keeps its settings and its buttons in one stored profile. Its names and reasons are those
/// of crates/dc-protocol/src/input/logitech; one button, the DPI and the rate were changed here.
pub fn g502x() -> InputSnapshot {
    const MAIN: Option<&str> = Some("the main buttons stay as they are");
    let mut s = charged(
        device(9, "Logitech G502 X LIGHTSPEED", Kind::Mouse, false),
        78,
    );
    let dpi = |stages| Limits::Dpi {
        fewest: 1,
        min: 100,
        max: 25600,
        step: 50,
        stages,
    };
    let mut all = settings(&[
        (
            can(InputField::Profile, Limits::Choices(vec![0, 1])),
            InputSetting::Profile(0),
        ),
        (
            can(InputField::Dpi, dpi(1)),
            InputSetting::Dpi(Dpi { x: 2400, y: 2400 }),
        ),
        (
            can(InputField::DpiStages, dpi(5)),
            stages(&[800, 1200, 1600, 2400, 3200], 3),
        ),
        (
            can(
                InputField::PollingRate,
                Limits::Choices(vec![125, 250, 500, 1000]),
            ),
            InputSetting::PollingRate(500),
        ),
    ]);
    all.not_tried = vec![InputField::PollingRate];
    s.settings = Some(all);
    let click = KeyAction::Mouse;
    let other = KeyAction::Other;
    let mut buttons = keys(
        vec![
            (offer(1, "Left button", MAIN), click(MouseButton::Left)),
            (offer(2, "Right button", MAIN), click(MouseButton::Right)),
            (offer(3, "Wheel click", None), click(MouseButton::Middle)),
            (offer(4, "Back button", None), click(MouseButton::Back)),
            (
                offer(5, "DPI shift button", None),
                KeyAction::Media(MediaKey::Mute),
            ),
            (
                offer(6, "Forward button", None),
                click(MouseButton::Forward),
            ),
            (offer(7, "Wheel tilt left", None), other(OtherAction::Tilt)),
            (offer(8, "Wheel tilt right", None), other(OtherAction::Tilt)),
            (
                offer(9, "Profile button", None),
                other(OtherAction::Profile),
            ),
            (offer(10, "DPI up button", None), other(OtherAction::Dpi)),
            (offer(11, "DPI down button", None), other(OtherAction::Dpi)),
        ],
        &[(5, other(OtherAction::Dpi))],
    );
    buttons.changed_settings = vec![InputField::DpiStages, InputField::PollingRate];
    s.keys = Some(buttons);
    s
}

const FUNCTIONS: [MouseFunction; 8] = [
    MouseFunction::DpiUp,
    MouseFunction::DpiDown,
    MouseFunction::DpiNext,
    MouseFunction::DpiShift,
    MouseFunction::ProfileNext,
    MouseFunction::ScrollLeft,
    MouseFunction::ScrollRight,
    MouseFunction::LayerHeld,
];

fn map_of(reading: &mut Reading<KeyMap>) -> &mut KeyMap {
    let map = match reading {
        Reading::Value { value, .. } => Some(value),
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    };
    map.unwrap()
}

/// `s` with the same buttons in the second layer, where they do nothing, and the functions of a Logitech mouse.
fn with_second_layer(s: &mut InputSnapshot) {
    let buttons = s.keys.as_mut().unwrap();
    buttons.functions = FUNCTIONS.to_vec();
    let second: Vec<KeyOffer> = buttons
        .offers
        .iter()
        .map(|o| KeyOffer {
            position: KeyPosition(o.position.0 + 0x100),
            name: format!("Layer 2, {}", o.name),
            read_only: o.read_only.clone(),
        })
        .collect();
    let map = map_of(&mut buttons.map);
    map.keys.extend(second.iter().map(|o| KeyBinding {
        position: o.position,
        action: KeyAction::Off,
    }));
    buttons.offers.extend(second);
}

/// A G502 HERO on its cable (design/mock/popular-mice.js `popg502`): two lights and the DPI steps in its stored profile, a
/// button for the second layer, and two buttons of it changed here.
pub fn g502_hero() -> InputSnapshot {
    let mut s = g502x();
    s.peripheral = device(10, "Logitech G502 HERO", Kind::Mouse, true).peripheral;
    s.by_cable = true;
    // It has only a cable.
    s.peripheral.batteries.clear();
    let all = s.settings.as_mut().unwrap();
    all.not_tried.clear();
    let steps = || Limits::Choices((0..5).collect());
    let lights = || Limits::Light {
        effects: vec![
            LightEffect::Off,
            LightEffect::Static,
            LightEffect::Breathing,
            LightEffect::Spectrum,
        ],
        speeds: 0,
        timed: Vec::new(),
        colours: true,
    };
    let blue = Colour {
        r: 0x2F,
        g: 0x6B,
        b: 0xFF,
    };
    let of = |zone, effect| {
        let field = InputField::Light(zone);
        let light = light(effect, Some(blue), None);
        (can(field, lights()), InputSetting::Light(zone, light))
    };
    let more = settings(&[
        (
            can(InputField::DpiShift, steps()),
            InputSetting::DpiShift(0),
        ),
        (
            can(InputField::DpiStart, steps()),
            InputSetting::DpiStart(2),
        ),
        of(LightZone::Logo, LightEffect::Static),
        of(LightZone::Stages, LightEffect::Breathing),
    ]);
    all.offers.extend(more.offers);
    all.values.extend(more.values);
    with_second_layer(&mut s);
    let buttons = s.keys.as_mut().unwrap();
    buttons.changed_settings = vec![InputField::DpiShift, InputField::Light(LightZone::Logo)];
    let map = map_of(&mut buttons.map);
    for (place, action) in [
        (5, KeyAction::Function(MouseFunction::LayerHeld)),
        (0x104, KeyAction::Media(MediaKey::VolumeDown)),
        (0x106, KeyAction::Media(MediaKey::VolumeUp)),
    ] {
        let key = map.keys.iter_mut().find(|k| k.position.0 == place);
        key.unwrap().action = action;
    }
    buttons.changed = [
        (5, KeyAction::Function(MouseFunction::DpiShift)),
        (0x104, KeyAction::Off),
        (0x106, KeyAction::Off),
    ]
    .map(|(place, action)| KeyBinding {
        position: KeyPosition(place),
        action,
    })
    .to_vec();
    s
}

/// A PRO X SUPERLIGHT 2 (`popx2`): the lift-off distance, and no button for its second layer.
pub fn superlight_2() -> InputSnapshot {
    let mut s = g502x();
    s.peripheral.name = Some("Logitech PRO X 2".to_owned());
    let all = s.settings.as_mut().unwrap();
    let height = can(InputField::LiftOff, Limits::Fixed);
    let more = settings(&[(height, InputSetting::LiftOff(LiftOff::Medium))]);
    all.offers.extend(more.offers);
    all.values.extend(more.values);
    all.not_tried = vec![InputField::LiftOff];
    with_second_layer(&mut s);
    let buttons = s.keys.as_mut().unwrap();
    buttons.changed.clear();
    buttons.changed_settings.clear();
    buttons.has_backup = false;
    buttons.layer_not_tried = true;
    s
}

/// The same mouse without a profile of its own; `on`: those of its factory decide.
pub fn g502x_blank(on: bool) -> InputSnapshot {
    let why = "the mouse has no stored profiles of its own yet and uses the ones of its factory, which can't be changed. \
               Save a profile once with the maker's program";
    let mut s = g502x();
    s.keys = None;
    let mut all = s.settings.take().unwrap();
    all.offers
        .retain(|o| matches!(o.field, InputField::Dpi | InputField::PollingRate));
    for offer in &mut all.offers {
        offer.read_only = on.then(|| why.to_owned());
    }
    let mode = settings(&[(
        can(InputField::OnboardProfiles, Limits::Fixed),
        InputSetting::OnboardProfiles(on),
    )]);
    all.offers.extend(mode.offers);
    all.values.extend(mode.values);
    all.values
        .retain(|f, _| !matches!(f, InputField::Profile | InputField::DpiStages));
    all.not_tried = vec![InputField::OnboardProfiles];
    s.settings = Some(all);
    s
}

/// The places that are the same on every keyboard here, with the number of the key that is printed on them.
const LETTERS: [(u8, &str, u8); 53] = [
    (7, "1", 0x1E),
    (13, "2", 0x1F),
    (19, "3", 0x20),
    (25, "4", 0x21),
    (31, "5", 0x22),
    (37, "6", 0x23),
    (43, "7", 0x24),
    (49, "8", 0x25),
    (55, "9", 0x26),
    (61, "0", 0x27),
    (67, "-", 0x2D),
    (73, "=", 0x2E),
    (79, "Backspace", 0x2A),
    (2, "Tab", 0x2B),
    (8, "Q", 0x14),
    (14, "W", 0x1A),
    (20, "E", 0x08),
    (26, "R", 0x15),
    (32, "T", 0x17),
    (38, "Y", 0x1C),
    (44, "U", 0x18),
    (50, "I", 0x0C),
    (56, "O", 0x12),
    (62, "P", 0x13),
    (68, "[", 0x2F),
    (74, "]", 0x30),
    (80, "\\", 0x31),
    (3, "Caps Lock", 0x39),
    (9, "A", 0x04),
    (15, "S", 0x16),
    (21, "D", 0x07),
    (27, "F", 0x09),
    (33, "G", 0x0A),
    (39, "H", 0x0B),
    (45, "J", 0x0D),
    (51, "K", 0x0E),
    (57, "L", 0x0F),
    (63, ";", 0x33),
    (69, "'", 0x34),
    (81, "Enter", 0x28),
    (4, "Left Shift", 0xE1),
    (16, "Z", 0x1D),
    (22, "X", 0x1B),
    (28, "C", 0x06),
    (34, "V", 0x19),
    (40, "B", 0x05),
    (46, "N", 0x11),
    (52, "M", 0x10),
    (58, ",", 0x36),
    (64, ".", 0x37),
    (70, "/", 0x38),
    (76, "Right Shift", 0xE5),
    (41, "Space", 0x2C),
];

pub type Place = (u8, &'static str, u8);

/// Every key does what is printed on it.
pub fn printed(places: &[&[Place]], why: Option<&str>) -> Vec<(KeyOffer, KeyAction)> {
    let action = |usage: u8| match usage {
        0 => KeyAction::Other(OtherAction::Layer),
        0xE0..=0xE7 => stroke(1 << (usage - 0xE0), 0),
        usage => stroke(0, usage),
    };
    let all = places.iter().copied().flatten();
    all.map(|(place, name, usage)| {
        let why = if *name == "Fn" {
            Some("the Fn key always stays the Fn key")
        } else {
            why
        };
        (offer(*place, name, why), action(*usage))
    })
    .collect()
}

pub const CAPS: KeyPosition = KeyPosition(3);

/// The FUN60 Ultra with two keys changed, and W, A, S and D set to 0.4 mm.
pub fn fun60() -> InputSnapshot {
    let mut s = keyboard();
    s.peripheral.id = DeviceId::from_bytes([6; 16]);
    s.peripheral.name = Some("MonsGeek FUN60 Ultra".to_owned());
    let own: &[Place] = &[
        (5, "Left Ctrl", 0xE0),
        (17, "Left Win", 0xE3),
        (23, "Left Alt", 0xE2),
        (59, "Right Alt", 0xE6),
        (71, "Menu", 0x65),
        (77, "Right Ctrl", 0xE4),
        (65, "Fn", 0),
    ];
    let mut all = printed(&[&[(1, "Esc", 0x29)], &LETTERS, own], None);
    let depths = all.iter().map(|(offer, _)| {
        let shallow = ["W", "A", "S", "D"].contains(&offer.name.as_str());
        KeyDepth {
            position: offer.position,
            press: PressDepth(if shallow { 40 } else { 200 }),
            rapid: shallow,
            moves: Some(moves(50)),
            job: None,
            ends: None,
        }
    });
    let depths = depths.collect();
    let set = |all: &mut Vec<(KeyOffer, KeyAction)>, place: u8, action| {
        let key = all
            .iter_mut()
            .find(|(o, _)| o.position == KeyPosition::from(place))
            .unwrap();
        std::mem::replace(&mut key.1, action)
    };
    let caps = set(&mut all, 3, stroke(1, 0));
    let ctrl = set(&mut all, 77, KeyAction::Media(MediaKey::Mute));
    let mut keys = keys(all, &[(3, caps), (77, ctrl)]);
    keys.depths = depths;
    let shallow = [14, 9, 15, 21].map(|p| (KeyPosition(p), Some(PressDepth(200))));
    keys.changed_depths = shallow.to_vec();
    keys.limits = Some(DepthLimits {
        min: PressDepth(10),
        max: PressDepth(340),
    });
    s.keys = Some(keys);
    s
}

/// The M1 V5 TMR, whose keys can only be read.
pub fn m1v5() -> InputSnapshot {
    let mut s = keyboard();
    let own: &[Place] = &[
        (0, "Esc", 0x29),
        (6, "F1", 0x3A),
        (12, "F2", 0x3B),
        (18, "F3", 0x3C),
        (24, "F4", 0x3D),
        (30, "F5", 0x3E),
        (36, "F6", 0x3F),
        (42, "F7", 0x40),
        (48, "F8", 0x41),
        (54, "F9", 0x42),
        (60, "F10", 0x43),
        (66, "F11", 0x44),
        (72, "F12", 0x45),
        (1, "`", 0x35),
        (5, "Left Ctrl", 0xE0),
        (11, "Left Win", 0xE3),
        (17, "Left Alt", 0xE2),
        (59, "Right Alt", 0xE6),
        (71, "Right Ctrl", 0xE4),
        (78, "Delete", 0x4C),
        (85, "Home", 0x4A),
        (86, "Page Up", 0x4B),
        (87, "Page Down", 0x4E),
        (88, "End", 0x4D),
        (82, "Up", 0x52),
        (77, "Left", 0x50),
        (83, "Down", 0x51),
        (89, "Right", 0x4F),
        (65, "Fn", 0),
    ];
    let why = Some("no second source changed the keys of this keyboard");
    s.keys = Some(keys(printed(&[own, &LETTERS], why), &[]));
    s
}

/// The M1 V5 TMR ISO, with a tall Enter and its two keys more: all of them can be changed.
pub fn m1v5_iso() -> InputSnapshot {
    let mut s = m1v5();
    s.peripheral.name = Some("MonsGeek M1 V5 TMR ISO".to_owned());
    let keys = s.keys.as_mut().unwrap();
    let mut map = keys.map.value().unwrap().clone();
    // The two keys a flat Enter has not, in place of the one it has.
    keys.offers.retain(|o| o.name != "\\");
    map.keys.retain(|b| b.position != KeyPosition(80));
    for (place, name, usage) in [(75, "Key left of Enter", 0x32), (10, "Key left of Z", 0x64)] {
        keys.offers.push(offer(place, name, None));
        let (position, action) = (KeyPosition::from(place), stroke(0, usage));
        map.keys.push(KeyBinding { position, action });
    }
    for o in keys.offers.iter_mut().filter(|o| o.name != "Fn") {
        o.read_only = None;
    }
    keys.map = read(map);
    s
}

/// A keyboard whose places are another maker's: where its keys are is not known here.
pub fn other_places() -> InputSnapshot {
    let mut s = m1v5_iso();
    s.peripheral.name = Some("Razer Huntsman V2".to_owned());
    let keys = s.keys.as_mut().unwrap();
    let mut map = keys.map.value().unwrap().clone();
    for o in &mut keys.offers {
        o.position.0 += 100;
    }
    for b in &mut map.keys {
        b.position.0 += 100;
    }
    keys.map = read(map);
    s
}

/// The lights of a Razer Huntsman V2 (`inhuntsv2`), which now show `now`.
pub fn many_effects(now: Light) -> InputSnapshot {
    use LightEffect::{
        Breathing, BreathingRandom, BreathingTwo, Off, Reactive, Spectrum, Starlight, Static, Wave,
        WaveBack,
    };
    let mut s = keyboard();
    s.peripheral.name = Some("Razer Huntsman V2".to_owned());
    let keys = LightZone::Keys;
    let limits = Limits::Light {
        effects: vec![
            Off,
            Static,
            Breathing,
            Spectrum,
            Wave,
            Reactive,
            BreathingTwo,
            BreathingRandom,
            WaveBack,
            Starlight,
        ],
        speeds: 2,
        timed: vec![Wave, WaveBack, Starlight],
        colours: true,
    };
    s.settings = Some(settings(&[
        (
            can(InputField::Light(keys), limits),
            InputSetting::Light(keys, now),
        ),
        (percent_offer(keys, 1), InputSetting::Brightness(keys, 75)),
    ]));
    s
}

/// A Razer keyboard with what its keys do while Fn is held: there D turns the volume down, and was changed here to do so.
pub fn with_fn_layer() -> InputSnapshot {
    let mut s = other_places();
    let keys = s.keys.as_mut().unwrap();
    let mut second = keys.offers.clone();
    let map = map_of(&mut keys.map);
    let mut does = map.keys.clone();
    for binding in &mut does {
        binding.position.0 += 0x100;
    }
    for offer in &mut second {
        offer.position.0 += 0x100;
        if offer.name == "D" {
            let key = does.iter_mut().find(|k| k.position == offer.position);
            key.unwrap().action = KeyAction::Media(MediaKey::VolumeDown);
            let action = KeyAction::Off;
            let position = offer.position;
            keys.changed = vec![KeyBinding { position, action }];
        }
        offer.name = format!("Layer 2, {}", offer.name);
    }
    map.keys.extend(does);
    keys.offers.extend(second);
    // What was changed is only known from the copy.
    keys.has_backup = true;
    keys.layer_not_tried = true;
    s
}

/// The same distance for rapid trigger down and up, in hundredths of a millimetre.
pub fn moves(count: u16) -> RapidMoves {
    let one = RapidMove { count, per_mm: 100 };
    RapidMoves {
        press: one,
        release: one,
    }
}

/// The FUN60 Ultra with what it says of the bottom of each key: 2.8 mm for letting go and a dead zone of 0.3 mm.
pub fn fun60_ends() -> InputSnapshot {
    let mut s = fun60();
    let of = |count| RapidMove { count, per_mm: 100 };
    for depth in &mut s.keys.as_mut().unwrap().depths {
        depth.ends = Some(KeyEnds {
            release: Some(of(280)),
            bottom: of(30),
            top: None,
            farthest: PressDepth(100),
        });
    }
    s
}

/// The M1 V5 HE, whose depths can only be read.
pub fn depths_only_read() -> InputSnapshot {
    let mut s = m1v5();
    let keys = s.keys.as_mut().unwrap();
    let depth = |position| KeyDepth {
        position,
        press: PressDepth(200),
        rapid: false,
        moves: Some(moves(50)),
        job: None,
        ends: None,
    };
    keys.depths = keys.offers.iter().map(|o| depth(o.position)).collect();
    s
}

/// The FUN60 Ultra at another port: copies of its keys are there under another name, and nothing was chosen.
pub fn older_copies() -> InputSnapshot {
    let mut s = fun60();
    let keys = s.keys.as_mut().unwrap();
    (keys.has_backup, keys.changed) = (false, Vec::new());
    keys.changed_depths.clear();
    let copy = |id: u8, made, differing: &[u8]| OlderCopy {
        id: DeviceId::from_bytes([id; 16]),
        made,
        differing: differing.iter().map(|p| KeyPosition((*p).into())).collect(),
    };
    let day = 24 * 3_600_000;
    let before = Timestamp::from_millis(at("14:29").as_millis() - 3 * day);
    keys.older = vec![copy(21, Some(before), &[3, 77]), copy(22, None, &[3])];
    s
}

/// A keyboard that speaks VIA: its places are rows and columns, and it has two layers.
pub fn layers() -> InputSnapshot {
    let mut s = keyboard();
    s.peripheral.name = Some("Hobby Board".to_owned());
    let mut all = Vec::new();
    for layer in 0..2_u8 {
        for (i, letter) in ('A'..='Z').enumerate() {
            let i = u8::try_from(i).unwrap();
            let place = format!(
                "Layer {}, row {}, column {}: {letter}",
                layer + 1,
                i / 13 + 1,
                i % 13 + 1
            );
            let action = if layer == 0 {
                stroke(0, 4 + i)
            } else {
                KeyAction::Off
            };
            all.push((offer(layer * 26 + i, &place, None), action));
        }
    }
    s.keys = Some(keys(all, &[(27, stroke(0, 5))]));
    s
}

/// One that speaks a newer version, with four layers: those above the first are the same as below, but for these keys, by layer from 1 and by
/// letter.
pub fn four_layers(own: &[(u8, char, KeyAction)]) -> InputSnapshot {
    let mut s = keyboard();
    s.peripheral.name = Some("Keychron V3 Max".to_owned());
    let mut all = Vec::new();
    for layer in 1..=4_u8 {
        for (i, letter) in (0..).zip('A'..='Z') {
            let place = format!(
                "Layer {layer}, row {}, column {}: {letter}",
                i / 13 + 1,
                i % 13 + 1
            );
            let first = if layer == 1 {
                stroke(0, 4 + i)
            } else {
                layer_action(LayerKey::Below)
            };
            let mut own = own.iter().filter(|o| (o.0, o.1) == (layer, letter));
            let action = own.next().map_or(first, |o| o.2);
            all.push((offer((layer - 1) * 26 + i, &place, None), action));
        }
    }
    let mut keys = keys(all, &[]);
    keys.more = MoreKeys {
        layers: Some(KeyLayers {
            count: 4,
            places: 26,
        }),
        not_tried: true,
        ..MoreKeys::default()
    };
    s.keys = Some(keys);
    s
}

/// The same with ordinary switches and pairs that count by letter: these keys have one.
pub fn by_letter(jobs: &[(KeyPosition, KeyJob)], free: u8) -> InputSnapshot {
    let mut s = four_layers(&[]);
    let keys = s.keys.as_mut().unwrap();
    keys.jobs = KeyJobs {
        last_wins: true,
        one_of: Some(dc_api::input_devices::PairWays::Known),
        by_letter: Some(PairRoom { all: 20, free }),
        not_tried: true,
        ..KeyJobs::default()
    };
    keys.letter_jobs = jobs.to_vec();
    keys.changed_jobs = jobs.iter().map(|j| (j.0, KeyJob::None)).collect();
    keys.has_backup = true;
    s
}

/// With the last change of its keys as `change`.
pub fn told(mut s: InputSnapshot, change: KeyWrite) -> InputSnapshot {
    s.keys.as_mut().unwrap().change = Some(change);
    s
}

/// A Keychron Q2 HE, as far as a row and a half of it: magnetic keys, whose places are rows and columns, in two layers. Only the first has depths.
pub fn q2he() -> InputSnapshot {
    let mut s = keyboard();
    s.peripheral.name = Some("Keychron Q2 HE".to_owned());
    let rows = ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];
    let mut all = Vec::new();
    for layer in 1..=2 {
        for (row, letters) in (0..).zip(rows) {
            for (col, letter) in (0..).zip(letters.chars()) {
                let name = format!(
                    "Layer {layer}, row {}, column {}: {letter}",
                    row + 1,
                    col + 1
                );
                let usage = u8::try_from(letter).unwrap() - b'A' + 4;
                let action = if layer == 1 {
                    stroke(0, usage)
                } else {
                    layer_action(LayerKey::Below)
                };
                all.push((
                    offer((layer - 1) * 30 + row * 10 + col, &name, None),
                    action,
                ));
            }
        }
    }
    let first = all.iter().take(26);
    let depths = first.map(|(offer, _)| KeyDepth {
        position: offer.position,
        press: PressDepth(200),
        rapid: false,
        moves: Some(RapidMoves {
            press: RapidMove {
                count: 4,
                per_mm: 10,
            },
            release: RapidMove {
                count: 4,
                per_mm: 10,
            },
        }),
        job: Some(KeyJob::None),
        ends: None,
    });
    let depths = depths.collect();
    let mut keys = keys(all, &[]);
    keys.depths = depths;
    keys.limits = Some(DepthLimits {
        min: PressDepth(20),
        max: PressDepth(380),
    });
    keys.jobs = KeyJobs {
        last_wins: true,
        one_of: Some(dc_api::input_devices::PairWays::Known),
        stays: true,
        not_tried: true,
        ..KeyJobs::default()
    };
    (keys.depths_not_tried, keys.rapid_not_tried) = (true, true);
    s.keys = Some(keys);
    s
}

/// A Wooting 60HE v2, as far as its letters: how the keys react is changed in its profile, and what they do only shown. It has no settings here.
pub fn wooting() -> InputSnapshot {
    let mut s = huntsman();
    s.peripheral.name = Some("Wooting 60HE v2".to_owned());
    (s.ids, s.settings) = ((0x31E3, 0x1340), None);
    let keys = s.keys.as_mut().unwrap();
    (keys.depths_not_tried, keys.rapid_not_tried) = (true, true);
    keys.jobs = KeyJobs {
        last_wins: true,
        one_of: Some(dc_api::input_devices::PairWays::WhileHeld),
        stays: true,
        lets_go: true,
        not_tried: true,
        ..KeyJobs::default()
    };
    keys.fixed = Some(
        "on this keyboard only how deep a key must go and how it reacts are changed from here, not what it does",
    );
    keys.rapid_needs_one = false;
    keys.farthest_move = None;
    keys.memory = KeyMemory::Stored;
    s
}

/// The wired 60HE+ uses a matrix of 21 columns, with W at row 3, column 3.
pub fn wooting_plus() -> InputSnapshot {
    let mut s = wooting();
    s.ids = (0x31E3, 0x1320);
    s.peripheral.name = Some("Wooting 60HE+".to_owned());
    let own: &[Place] = &[
        (1, "Esc", 0x29),
        (5, "Left Ctrl", 0xE0),
        (17, "Left Win", 0xE3),
        (23, "Left Alt", 0xE2),
        (59, "Right Alt", 0xE6),
        (65, "Right Win", 0xE7),
        (71, "Fn", 0),
        (77, "Right Ctrl", 0xE4),
    ];
    let mut all = printed(&[&LETTERS, own], None);
    for (offer, _) in &mut all {
        let place = offer.position.0;
        let (row, col) = (place % 6, place / 6);
        offer.position = KeyPosition(row * 21 + col);
        offer.name = format!(
            "Layer 1, row {}, column {}: {}",
            row + 1,
            col + 1,
            offer.name
        );
    }
    all.sort_by_key(|(offer, _)| offer.position.0);
    let board = keys(all, &[]);
    let keys = s.keys.as_mut().unwrap();
    (keys.offers, keys.map) = (board.offers, board.map);
    keys.depths = keys
        .offers
        .iter()
        .map(|o| KeyDepth {
            position: o.position,
            press: PressDepth(160),
            rapid: false,
            moves: None,
            job: Some(KeyJob::None),
            ends: None,
        })
        .collect();
    (keys.depths_not_tried, keys.rapid_not_tried) = (false, false);
    keys.jobs.by_depth = Some(dc_api::input_devices::DepthJobs {
        points: None,
        besides: 4,
        second_may_be: None,
        by_state: false,
        at_once: true,
        up_first_only_after_second: false,
    });
    s
}

/// A Razer Huntsman V2 Analog, as far as its letters: only how deep a key must go is changed. It has no rapid trigger of its own.
pub fn huntsman_v2() -> InputSnapshot {
    let mut s = huntsman();
    s.peripheral.name = Some("Razer Huntsman V2 Analog".to_owned());
    let keys = s.keys.as_mut().unwrap();
    keys.limits = Some(DepthLimits {
        min: PressDepth(160),
        max: PressDepth(350),
    });
    for depth in &mut keys.depths {
        (depth.press, depth.rapid, depth.moves, depth.job) = (PressDepth(162), false, None, None);
    }
    keys.jobs = KeyJobs::default();
    keys.rapid_needs_one = false;
    keys.farthest_move = Some(PressDepth(0));
    s
}

/// A `SteelSeries` Apex Pro Gen 3, as far as its letters: what they do and how they react is changed until it is unplugged, and one distance is for both ways.
pub fn apex_pro() -> InputSnapshot {
    let mut s = huntsman();
    s.peripheral.name = Some("SteelSeries Apex Pro Gen 3".to_owned());
    (s.ids, s.settings) = ((0x1038, 0x1640), None);
    let keys = s.keys.as_mut().unwrap();
    keys.fixed = None;
    keys.jobs = KeyJobs::default();
    keys.rapid_needs_one = false;
    keys.farthest_move = None;
    keys.one_move = true;
    s
}

/// A Razer Huntsman V3 Pro Mini, as far as its letters: how the keys react is changed until it is unplugged, and what they do only shown.
pub fn huntsman() -> InputSnapshot {
    let mut s = q2he();
    s.peripheral.name = Some("Razer Huntsman V3 Pro Mini".to_owned());
    s.peripheral.batteries.clear();
    let keys = s.keys.as_mut().unwrap();
    keys.offers.truncate(26);
    for offer in &mut keys.offers {
        let (_, letter) = offer.name.split_once(": ").unwrap();
        offer.name = letter.to_owned();
    }
    keys.limits = Some(DepthLimits {
        min: PressDepth(10),
        max: PressDepth(400),
    });
    keys.jobs = KeyJobs {
        last_wins: true,
        ..KeyJobs::default()
    };
    (keys.depths_not_tried, keys.rapid_not_tried) = (false, false);
    keys.fixed = Some("on this keyboard only how the keys react is changed from here");
    keys.rapid_needs_one = true;
    keys.farthest_move = Some(PressDepth(100));
    keys.memory = KeyMemory::Working;
    s
}

/// A Keychron Q1 with a colour for each key, as far as its letters.
pub fn coloured() -> InputSnapshot {
    let mut s = q2he();
    s.peripheral.name = Some("Keychron Q1".to_owned());
    s.ids = (0x3434, 0x0107);
    let keys = s.keys.as_mut().unwrap();
    (keys.depths, keys.limits, keys.jobs) = (Vec::new(), None, KeyJobs::default());
    (keys.depths_not_tried, keys.rapid_not_tried) = (false, false);
    s
}
