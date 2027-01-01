//! What the service keeps about one interface, and how it takes in what was heard from it.

use std::collections::BTreeMap;
use std::time::Duration;

use dc_core::{
    Clock, DeviceId, Freshness, LinkState, Part, PartReading, Percent, ReadError, Reading,
    Timestamp, WriteState,
};
use dc_protocol::input::{self, Family, Found, Model, Plug, Presence, macros};
use dc_transport::input::{HidError, InputBus, SystemDevice};

use super::talk::Heard;
use super::{
    Behind, InputSetting, InputSnapshot, InputState, Known, POLL, POLL_NOT_OURS, POLL_OFF, RESCAN,
    SYSTEM_BATTERY, rule,
};
use crate::headsets::{SystemEntryIds, system_entry_ids};
use crate::peripherals::{Charge, Kind, Peripheral, PeripheralBattery, Source, peripheral_id};
use crate::session::reading::update;

/// The id of what is plugged in, by [`Interface::identity`].
pub(crate) fn plugged_id(key: &[u8; 32], identity: &[u8]) -> DeviceId {
    peripheral_id(key, Source::InputDevice, identity)
}

/// The id of the device in `slot` of what is plugged in.
pub(super) fn device_of(key: &[u8; 32], interface: &dc_transport::input::Interface, slot: u8) -> DeviceId {
    let mut identity = interface.identity.clone();
    identity.extend_from_slice(format!(" slot {slot}").as_bytes());
    peripheral_id(key, Source::InputDevice, &identity)
}

pub(crate) fn kind_of(kind: input::Kind) -> Kind {
    match kind {
        input::Kind::Mouse => Kind::Mouse,
        input::Kind::Keyboard => Kind::Keyboard,
        input::Kind::Other => Kind::Other,
    }
}

/// Whether macros may be asked for: of a mouse only, also where a receiver has keyboards too.
fn stores_macros(kind: Kind, model: &'static Model, slot: u8) -> bool {
    kind == Kind::Mouse && macros::read(model, slot, &[]).is_some()
}

impl InputSnapshot {
    fn is_a(&mut self, kind: Kind, model: &'static Model) {
        self.peripheral.kind = kind;
        self.stores_macros = stores_macros(kind, model, self.slot);
    }
}

impl Known {
    /// The snapshot of `slot`, made on first use.
    pub(super) fn slot(
        &mut self,
        slot: u8,
        kind: input::Kind,
        key: &[u8; 32],
    ) -> &mut InputSnapshot {
        let system_entries = self.entries_of(slot);
        let interface = &self.interface;
        let only_ours = interface.model.family == Family::Logitech && !self.system_battery;
        let snapshot = self.snapshots.entry(slot).or_insert_with(|| {
            InputSnapshot {
                plugged: plugged_id(key, &interface.identity),
                ids: interface.ids,
                peripheral: Peripheral {
                    presence: crate::peripherals::Presence::Told,
                    id: device_of(key, interface, slot),
                    name: Some(interface.name.clone().unwrap_or_else(|| {
                        format!("{} {}", interface.model.maker, interface.model.name)
                    })),
                    kind: kind_of(kind),
                    source: Source::InputDevice,
                    link: LinkState::NotConnected { last_seen: None },
                    batteries: if input::has_battery(interface.model) {
                        vec![PartReading {
                            part: Part::Single,
                            reading: Reading::Error(ReadError::NotReadYet),
                        }]
                    } else {
                        Vec::new()
                    },
                },
                slot,
                system_entries: None,
                state: InputState::NotReadYet,
                access: None,
                by_cable: interface.model.plug == Plug::Cable,
                by_bluetooth: interface.model.plug == Plug::Bluetooth,
                only_ours,
                battery_from_system: self.system_battery,
                known_lit: false,
                told_lights: if dc_protocol::input::unread::only_told(interface.model) {
                    super::ToldLights::NotLooked
                } else {
                    super::ToldLights::No
                },
                settings: None,
                keys: None,
                stores_macros: stores_macros(kind_of(kind), interface.model, slot),
                macros: None,
                macro_stage: None,
            }
        });
        // A driver of the system can begin to see to it after it was first asked.
        snapshot.only_ours = only_ours;
        snapshot.battery_from_system = self.system_battery;
        snapshot.system_entries = system_entries;
        snapshot
    }

    /// The system's entries for the battery of the device in `slot`; `None` when the system does not say which
    /// device is where.
    fn entries_of(&self, slot: u8) -> Option<Vec<SystemEntryIds>> {
        let here = self.behind.as_ref()?.iter();
        let here = here.filter(|b| b.slot.is_none_or(|s| s == slot));
        Some(here.flat_map(|b| b.entries.clone()).collect())
    }

    /// Looks which devices the system has here. That asks none of them anything. One that is new, or that is not
    /// there any more, has them all asked again now: what was heard may be of the one before.
    pub(super) fn see_behind(&mut self, bus: &dyn InputBus, key: &[u8; 32]) {
        let now = bus.system_devices(&self.interface).map(|all| {
            let ids = |device: SystemDevice| Behind {
                slot: device.slot,
                identity: plugged_id(key, &device.identity),
                entries: device
                    .batteries
                    .iter()
                    .map(|e| system_entry_ids(key, e))
                    .collect(),
            };
            all.into_iter().map(ids).collect::<Vec<Behind>>()
        });
        if self.behind == now {
            return;
        }
        let who = |all: &Option<Vec<Behind>>| -> BTreeMap<Option<u8>, DeviceId> {
            let all = all.iter().flatten();
            all.map(|b| (b.slot, b.identity)).collect()
        };
        let (before, after) = (who(&self.behind), who(&now));
        if before != after {
            self.next = None;
        }
        for (slot, old) in &before {
            if let Some(slot) = slot
                && after.get(&Some(*slot)).is_some_and(|new| new != old)
            {
                let other = self.snapshots.remove(slot);
                self.withdrawn.extend(other.map(|s| s.peripheral.id));
                self.read.remove(slot);
                self.keys_read.remove(slot);
                self.in_use.remove(slot);
            }
        }
        self.behind = now;
        let slots: Vec<u8> = self.snapshots.keys().copied().collect();
        for slot in slots {
            let entries = self.entries_of(slot);
            if let Some(snapshot) = self.snapshots.get_mut(&slot) {
                snapshot.system_entries = entries;
            }
        }
    }

    /// Whether it was only recognised by its descriptor, and has not shown yet that it is what that promised.
    pub(super) fn unproven(&self) -> bool {
        let by_descriptor = match self.interface.model.family {
            Family::Razer
            | Family::RongYuan
            | Family::Logitech
            | Family::SteelSeries
            | Family::Corsair
            | Family::CorsairNxp
            | Family::Atk
            | Family::Mchose
            | Family::Asus
            | Family::Lamzu
            | Family::Rapoo
            | Family::Ninjutso
            | Family::Glorious
            | Family::Aula
            | Family::Wooting
            | Family::MchoseHe => false,
            Family::Via => true,
        };
        // It may come back with other firmware.
        let mut entries = self.snapshots.values();
        by_descriptor
            && (self.stand_in.is_some() || entries.all(|s| s.state == InputState::Unplugged))
    }

    /// Takes in what was heard from one that is [`Self::unproven`]. `None` when that is to be shown; otherwise it is
    /// a device like any other, which is not listed here, and this says when to ask again.
    pub(super) fn not_ours(&mut self, heard: &Result<Heard, HidError>) -> Option<Duration> {
        let wait = match heard {
            Ok(heard) if heard.found.iter().any(|f| f.presence == Presence::On) => return None,
            Err(HidError::PermissionDenied) => return None,
            Ok(_) | Err(HidError::NotTheListedInterface | HidError::NotOnThisPlatform) => {
                POLL_NOT_OURS
            }
            Err(HidError::Unplugged | HidError::Os(_)) => POLL_OFF,
        };
        let entries = std::mem::take(&mut self.snapshots);
        self.withdrawn
            .extend(entries.into_values().map(|s| s.peripheral.id));
        self.stand_in = None;
        Some(wait)
    }

    /// Lists the interface itself while nothing was heard of what it carries.
    pub(super) fn stand_for(&mut self, kind: input::Kind, key: &[u8; 32]) {
        // Where the system reads the batteries, only a device that said its name is listed beside them. An ATK receiver has one
        // mouse, and its page says why it cannot be asked.
        let one = self.interface.model.family == Family::Atk;
        if self.snapshots.is_empty() && (one || !self.system_battery) {
            self.slot(0, kind, key);
            self.stand_in = Some(0);
        }
    }

    /// What was heard takes the place of the stand-in, which may have another slot. A receiver that says
    /// that it carries nothing takes it away.
    pub(super) fn drop_stand_in(&mut self, heard: &Heard) {
        let Heard { found, unheard } = heard;
        let silent = !found.is_empty() || !unheard.is_empty();
        if silent && found.iter().all(|f| f.presence == Presence::NoAnswer) {
            // Nothing was heard: what it lists now, if it had nothing yet, stands for it too.
            if self.snapshots.is_empty() {
                self.stand_in = found.first().map(|f| f.slot);
            }
            return;
        }
        if let Some(slot) = self.stand_in.take()
            && found.iter().all(|f| f.slot != slot)
        {
            let dropped = self.snapshots.remove(&slot);
            self.withdrawn.extend(dropped.map(|s| s.peripheral.id));
        }
    }

    /// Another Device Center talks with it, so nothing was asked. What is known of it stays, and it is asked soon.
    pub(super) fn not_asked(&mut self, why: &crate::ApiError, key: &[u8; 32], clock: &Clock) {
        if self.snapshots.is_empty() {
            self.stand_for(self.interface.model.kind, key);
            self.leave(&InputState::Failed(why.to_string()), clock);
        }
        self.next = std::time::Instant::now().checked_add(RESCAN);
    }

    /// Takes in what was heard, and says when to ask again.
    pub(super) fn take_in(
        &mut self,
        heard: Result<Heard, HidError>,
        key: &[u8; 32],
        clock: &Clock,
    ) -> Duration {
        if self.unproven()
            && let Some(wait) = self.not_ours(&heard)
        {
            return wait;
        }
        let (kind, now) = (self.interface.model.kind, clock.now());
        let no_battery = input::no_battery(self.interface.model);
        let heard = match heard {
            Ok(heard) => heard,
            Err(error) => {
                let (state, wait) = match error {
                    HidError::PermissionDenied => (InputState::NoAccess, RESCAN),
                    HidError::Unplugged => (InputState::Unplugged, POLL_OFF),
                    HidError::Os(_) => (InputState::Failed(error.to_string()), POLL_OFF),
                    HidError::NotTheListedInterface | HidError::NotOnThisPlatform => {
                        (InputState::Failed(error.to_string()), POLL)
                    }
                };
                self.stand_for(kind, key);
                self.leave(&state, clock);
                return wait;
            }
        };
        self.drop_stand_in(&heard);
        let Heard { found, unheard } = heard;
        // A receiver that answered nothing at all is still listed, so that its silence can be seen.
        if found.is_empty() && !unheard.is_empty() && self.snapshots.is_empty() {
            self.stand_for(kind, key);
            self.stand_in = Some(0);
        }
        // One that a receiver does not name any more is not there; if the receiver gave no usable answer, nothing
        // is known of it. Either way its last level is not current (rule A2).
        let unnamed = if found.iter().any(|f| f.presence == Presence::NoAnswer) {
            InputState::NoAnswer
        } else {
            InputState::Off
        };
        let mut away = false;
        for (slot, snapshot) in &mut self.snapshots {
            if found.iter().all(|f| f.slot != *slot) {
                // The stand-in is of whichever slot did not answer.
                if unheard.contains(slot) || (self.stand_in == Some(*slot) && !unheard.is_empty()) {
                    away = true;
                    snapshot.leave(&InputState::NoAnswer, now);
                } else {
                    snapshot.leave(&unnamed, now);
                }
            }
        }
        let mut renamed = Vec::new();
        for device in found {
            let unknown = !self.snapshots.contains_key(&device.slot);
            if self.system_battery && unknown && device.name.is_none() {
                continue;
            }
            let model = self.interface.model;
            let snapshot = self.slot(device.slot, device.kind, key);
            // The stand-in for the receiver may have been of the other kind. A device that did not say keeps
            // what it said before.
            if device.kind != input::Kind::Other {
                snapshot.is_a(kind_of(device.kind), model);
            }
            if let Some(name) = &device.name {
                if snapshot.peripheral.name.as_deref() != Some(name.as_ref()) {
                    // Another model than the one whose settings were read.
                    snapshot.settings = None;
                    snapshot.keys = None;
                    snapshot.macros = None;
                    renamed.push(device.slot);
                }
                snapshot.peripheral.name = Some(name.as_ref().to_owned());
            }
            match device.presence {
                Presence::On => snapshot.is_on(&device, no_battery, now),
                Presence::Off => {
                    away = true;
                    snapshot.leave(&InputState::Off, now);
                }
                Presence::NoAnswer => {
                    away = true;
                    snapshot.leave(&InputState::NoAnswer, now);
                }
            }
        }
        self.read.retain(|slot, _| !renamed.contains(slot));
        self.keys_read.retain(|slot, _| !renamed.contains(slot));
        if away { POLL_OFF } else { POLL }
    }

    pub(super) fn leave(&mut self, state: &InputState, clock: &Clock) {
        // When it answers again it can be another mouse.
        self.lose_touch();
        let access = (*state == InputState::NoAccess)
            .then(|| rule::here(&self.interface, self.twins))
            .flatten();
        for snapshot in self.snapshots.values_mut() {
            snapshot.access.clone_from(&access);
            snapshot.leave(state, clock.now());
        }
    }

    /// It is plugged in and must not be opened: nothing is known of its battery.
    pub(super) fn not_opened(&mut self, key: &[u8; 32], clock: &Clock) {
        if self.unproven() {
            return;
        }
        let kind = self.interface.model.kind;
        self.stand_for(kind, key);
        self.settings_are_old(clock.now());
        for snapshot in self.snapshots.values_mut() {
            snapshot.state = InputState::NotReadYet;
            if !matches!(snapshot.peripheral.link, LinkState::Connected { .. }) {
                snapshot.peripheral.link = LinkState::Connected { since: clock.now() };
            }
            snapshot.set_battery(Reading::Unsupported {
                reason: crate::json::APP_NOT_RUNNING.to_owned(),
            });
        }
    }
}

impl InputSnapshot {
    /// Whether both are connected in the same way: by cable, by receiver or by Bluetooth.
    #[must_use]
    pub fn connected_like(&self, other: &Self) -> bool {
        (self.by_cable, self.by_bluetooth) == (other.by_cable, other.by_bluetooth)
    }

    /// Its battery.
    #[must_use]
    pub fn battery(&self) -> Option<&Reading<PeripheralBattery>> {
        self.peripheral.batteries.first().map(|b| &b.reading)
    }

    pub(super) fn set_battery(&mut self, reading: Reading<PeripheralBattery>) {
        if let Some(battery) = self.peripheral.batteries.first_mut() {
            battery.reading = reading;
        }
    }

    pub(super) fn is_on(
        &mut self,
        device: &Found,
        no_battery: Option<&'static str>,
        now: dc_core::Timestamp,
    ) {
        self.state = InputState::On;
        if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral.link = LinkState::Connected { since: now };
        }
        if self.battery_from_system {
            self.set_battery(Reading::Unsupported {
                reason: SYSTEM_BATTERY.to_owned(),
            });
            return;
        }
        self.set_battery(match device.percent {
            None => no_battery.map_or(Reading::Error(ReadError::NotReported), |reason| {
                Reading::Unsupported {
                    reason: reason.to_owned(),
                }
            }),
            Some(raw) => Percent::new(raw).map_or(
                Reading::Error(ReadError::InvalidValue {
                    what: "battery level",
                    raw: u32::from(raw),
                }),
                |percent| Reading::Value {
                    value: PeripheralBattery {
                        charge: Charge::Percent(percent),
                        charging: device.charging,
                    },
                    freshness: Freshness::Snapshot { read_at: now },
                },
            ),
        });
    }

    /// It cannot be read as of `now`: what it said before is not current any more (rule A2).
    pub(super) fn leave(&mut self, state: &InputState, now: dc_core::Timestamp) {
        self.state = state.clone();
        self.said_is_old(now);
        if *state == InputState::NoAccess {
            // It is plugged in, and why it is not read matters more than what it said before.
            if !matches!(self.peripheral.link, LinkState::Connected { .. }) {
                self.peripheral.link = LinkState::Connected { since: now };
            }
            self.set_battery(Reading::Unsupported {
                reason: self.why_no_access().to_owned(),
            });
            return;
        }
        if matches!(self.peripheral.link, LinkState::Connected { .. }) {
            self.peripheral = self.peripheral.clone().gone(now);
        }
        let reading = match state {
            InputState::NoAnswer => Reading::Error(ReadError::NoReply),
            InputState::NotReadYet => Reading::Error(ReadError::NotReadYet),
            InputState::On
            | InputState::Off
            | InputState::NoAccess
            | InputState::Unplugged
            | InputState::Failed(_) => Reading::Error(ReadError::NotConnected),
        };
        // A level it said before stays, as an old one.
        if self.battery().is_none_or(|b| b.value().is_none()) {
            self.set_battery(reading);
        }
    }
}

/// The change to `setting` begins. Without a value the device gave there is nothing to show beside it.
pub(super) fn request(
    reading: &mut Reading<WriteState<InputSetting>>,
    setting: &InputSetting,
    now: Timestamp,
) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } => Reading::Value {
            // One change at a time reaches here, so no other one is pending.
            value: WriteState::Pending {
                requested: setting.clone(),
                last_confirmed: value.shown().clone(),
                since: now,
            },
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => old,
    });
}

/// The change was not sent after all: only what the device said counts.
pub(super) fn not_requested(reading: &mut Reading<WriteState<InputSetting>>) {
    update(reading, |old| match old {
        Reading::Value { value, freshness } => Reading::Value {
            value: WriteState::Confirmed(value.shown().clone()),
            freshness,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => old,
    });
}
