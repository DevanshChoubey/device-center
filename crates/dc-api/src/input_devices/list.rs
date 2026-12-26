//! Which mice and keyboards are listed, beside the other devices of the system.

use std::collections::BTreeMap;

use dc_core::{DeviceId, LinkState, Reading};

use super::{InputSnapshot, InputState};
use crate::peripherals::{Kind, Peripheral, Source};

/// The mice and keyboards and the other devices (`others`), each device once.
///
/// Where the system says which device is in which slot of a receiver, or on which cable, that alone tells which entry
/// is one of ours ([`InputSnapshot::system_entries`]), whatever the system calls it. Elsewhere an entry is taken for
/// one of ours only by its kind and name, and only when there is exactly one of each. When it is not certain, both
/// are listed: one device twice is better than another device left out.
///
/// One that is known in two ways (its cable, its receiver, Bluetooth) is listed once, by the one that reaches it.
///
/// A Logitech entry whose battery is asked here is never paired: the kernel does not read it, so a system entry of
/// the same name is another device, or another way to it such as Bluetooth. One whose battery the kernel reads is
/// listed once, with the system's battery.
///
/// Of a pair, ours is listed. The system's is listed instead when ours has no current level, the system has
/// one, and ours does not say that the device is off: a level the system kept from before is then not shown.
#[must_use]
pub fn beside(inputs: &[InputSnapshot], mut others: Vec<Peripheral>) -> Vec<Peripheral> {
    // One without a battery has no place in a list of batteries.
    let with_battery = |i: &&InputSnapshot| !i.peripheral.batteries.is_empty();
    let all: Vec<InputSnapshot> = inputs.iter().filter(with_battery).cloned().collect();
    let inputs = once_each(&all);
    let claims = claims(&all, &others);
    // One that is listed by its other way has no entry of its own.
    let hidden = |id: &DeviceId| inputs.iter().all(|i| i.peripheral.id != *id);
    others.retain(|o| {
        !claims
            .iter()
            .any(|(ours, system)| *system == o.id && hidden(ours))
    });
    let mut ours = Vec::new();
    for input in &inputs {
        if input.battery_from_system {
            let twin = twin(&inputs, input, &others, &claims).map(|at| others.remove(at));
            ours.push(with_system_battery(input, twin));
            continue;
        }
        match twin(&inputs, input, &others, &claims) {
            Some(at) if others.get(at).is_some_and(|o| system_knows_more(input, o)) => continue,
            Some(at) => {
                others.remove(at);
            }
            None => {}
        }
        ours.push(input.peripheral.clone());
    }
    others.extend(ours);
    others.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
    others
}

/// The devices in `inputs`, each with its battery from the system's list (`others`) where the system reads it.
#[must_use]
pub fn with_system_batteries(
    inputs: &[InputSnapshot],
    others: &[Peripheral],
) -> Vec<InputSnapshot> {
    let joined = beside(inputs, others.to_vec());
    let mut inputs = inputs.to_vec();
    for input in inputs.iter_mut().filter(|i| i.battery_from_system) {
        let id = input.peripheral.id;
        if let Some(with) = joined.iter().find(|p| p.id == id) {
            input.peripheral = with.clone();
        }
    }
    inputs
}

/// Ours, with what the system says of its battery. One that is off or gone shows none.
fn with_system_battery(input: &InputSnapshot, system: Option<Peripheral>) -> Peripheral {
    let mut shown = input.peripheral.clone();
    let there = match input.state {
        InputState::Off | InputState::Unplugged => false,
        InputState::NotReadYet
        | InputState::On
        | InputState::NoAnswer
        | InputState::NoAccess
        | InputState::Failed(_) => true,
    };
    if let Some(system) = system.filter(|_| there) {
        shown.link = system.link;
        shown.batteries = system.batteries;
    }
    shown
}

/// The list `shown` ([`beside`]) for the low-battery warnings.
#[must_use]
pub fn for_alerts(inputs: &[InputSnapshot], mut shown: Vec<Peripheral>) -> Vec<Peripheral> {
    // One that is not shown while its cable is in must not be a new device, warned about again, when it is back.
    let hidden: Vec<Peripheral> = inputs
        .iter()
        .map(|i| &i.peripheral)
        .filter(|p| {
            !p.batteries.is_empty() && !p.has_current_value() && shown.iter().all(|s| s.id != p.id)
        })
        .cloned()
        .collect();
    shown.extend(hidden);
    // On its cable it most likely charges, even when it cannot say so.
    let silent_cable = |i: &InputSnapshot| {
        i.by_cable
            && i.battery()
                .and_then(Reading::value)
                .is_some_and(|b| b.charging.is_none())
    };
    shown.retain(|p| {
        !inputs
            .iter()
            .any(|i| i.peripheral.id == p.id && silent_cable(i))
    });
    shown
}

/// The devices once each: without those that are the same model by another way (cable, receiver, Bluetooth), when that one
/// says more. An entry stands for one other at most: a second mouse of the same model is not hidden.
#[must_use]
pub fn once_each(inputs: &[InputSnapshot]) -> Vec<InputSnapshot> {
    let mut stands: Vec<DeviceId> = Vec::new();
    let mut shown = Vec::new();
    for input in inputs {
        let other = inputs
            .iter()
            .find(|o| !stands.contains(&o.peripheral.id) && other_way(input, o));
        match other {
            Some(other) => stands.push(other.peripheral.id),
            None => shown.push(input.clone()),
        }
    }
    shown
}

/// Whether `other` is the same model by another way (cable, receiver, Bluetooth), and says more than `input`: a mouse
/// that charges on its cable, or that is connected by Bluetooth, is away for its receiver, and a cable that was pulled
/// out leaves the receiver.
fn other_way(input: &InputSnapshot, other: &InputSnapshot) -> bool {
    let gone = |i: &InputSnapshot| i.state == InputState::Unplugged;
    // Of two that are gone, the receiver's is kept, then the one by Bluetooth.
    let rank = |i: &InputSnapshot| (i.by_cable, i.by_bluetooth);
    !input.connected_like(other)
        && same_entry(&input.peripheral, &other.peripheral)
        && ((input.state != InputState::On && other.state == InputState::On)
            || (gone(input) && !gone(other))
            || (gone(input) && gone(other) && rank(input) > rank(other)))
}

/// The entries of the system that are certainly one of `inputs`, by the id of ours: the system says that it is the
/// battery of the device in that place, and of no other one's.
fn claims(inputs: &[InputSnapshot], others: &[Peripheral]) -> BTreeMap<DeviceId, DeviceId> {
    let plugged = |i: &InputSnapshot| i.state != InputState::Unplugged;
    let found = |input: &InputSnapshot| {
        let ids = input.system_entries.iter().flatten().flat_map(|e| &e.0);
        let entries: Vec<&Peripheral> = ids
            .filter_map(|id| {
                let is = |o: &&Peripheral| o.source == Source::System && o.id == *id;
                others.iter().find(is)
            })
            .collect();
        let there = |p: &&&Peripheral| matches!(p.link, LinkState::Connected { .. });
        let entry = entries.iter().find(there).or(entries.first())?;
        // Where one was that was unplugged says nothing of where its battery is read now.
        (plugged(input) || !entry.has_current_value()).then_some(entry.id)
    };
    let all: Vec<(&InputSnapshot, DeviceId)> =
        inputs.iter().filter_map(|i| Some((i, found(i)?))).collect();
    let rival = |input: &InputSnapshot, id: DeviceId| {
        all.iter().any(|(other, theirs)| {
            *theirs == id
                && other.peripheral.id != input.peripheral.id
                && (plugged(other) || !plugged(input))
        })
    };
    all.iter()
        .filter(|(input, id)| !rival(input, *id))
        .map(|(input, id)| (input.peripheral.id, *id))
        .collect()
}

/// Where in `others` the system's entry for `input` is, when that is certain enough ([`beside`]).
fn twin(
    inputs: &[InputSnapshot],
    input: &InputSnapshot,
    others: &[Peripheral],
    claims: &BTreeMap<DeviceId, DeviceId>,
) -> Option<usize> {
    if input.system_entries.is_some() {
        let id = claims.get(&input.peripheral.id)?;
        return others.iter().position(|o| o.id == *id);
    }
    if input.only_ours {
        return None;
    }
    let ours = &input.peripheral;
    let plugged = |i: &InputSnapshot| i.state != InputState::Unplugged;
    // One that was unplugged claims nothing while another of its name is there.
    let rivals = inputs.iter().filter(|i| {
        i.peripheral.id != ours.id
            && same_entry(&i.peripheral, ours)
            && (plugged(i) || !plugged(input))
    });
    if rivals.count() > 0 {
        return None;
    }
    let mut twins = others
        .iter()
        .enumerate()
        .filter(|(_, o)| o.source == Source::System && same_entry(o, ours))
        .filter(|(_, o)| claims.values().all(|id| *id != o.id));
    match (twins.next(), twins.next()) {
        (Some((at, _)), None) => Some(at),
        (Some(_) | None, _) => None,
    }
}

/// Whether two entries have one name and can be of one kind.
fn same_entry(a: &Peripheral, b: &Peripheral) -> bool {
    matches!((&a.name, &b.name), (Some(x), Some(y)) if same_device((a.kind, x), (b.kind, y)))
}

/// The same by kind and name.
pub(crate) fn same_device(a: (Kind, &str), b: (Kind, &str)) -> bool {
    // The kernel joins the maker and the product of a USB device, which often starts with the maker again.
    let words = |name: &str| {
        let mut words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
        words.dedup();
        words
    };
    let kind = a.0 == b.0 || a.0 == Kind::Other || b.0 == Kind::Other;
    kind && words(a.1) == words(b.1)
}

fn system_knows_more(input: &InputSnapshot, system: &Peripheral) -> bool {
    let may_ask = match input.state {
        InputState::Off => false,
        InputState::NotReadYet
        | InputState::On
        | InputState::NoAnswer
        | InputState::NoAccess
        | InputState::Unplugged
        | InputState::Failed(_) => true,
    };
    may_ask && !input.peripheral.has_current_value() && system.has_current_value()
}

/// Whether two lists show the same, but for when a value that did not change was read.
#[must_use]
pub fn shows_the_same(a: &[InputSnapshot], b: &[InputSnapshot]) -> bool {
    let undated = |list: &[InputSnapshot]| -> Vec<(InputState, Peripheral)> {
        list.iter()
            .map(|i| (i.state.clone(), i.peripheral.clone().undated()))
            .collect()
    };
    undated(a) == undated(b)
}
