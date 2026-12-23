//! Which mice and keyboards are listed, beside the other devices of the system.

use dc_core::{DeviceId, Reading};

use super::{InputSnapshot, InputState};
use crate::peripherals::{Kind, Peripheral, Source};

/// The mice and keyboards and the other devices (`others`), each device once.
///
/// The system's list does not say which USB device an entry is, so an entry is taken for one of ours only
/// by its kind and name, and only when there is exactly one of each. Otherwise both are listed: one device
/// twice is better than another device left out.
///
/// One that is known both by its cable and by its receiver is listed once, by the one that reaches it.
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
    let inputs: Vec<InputSnapshot> = inputs.iter().filter(with_battery).cloned().collect();
    let inputs = once_each(&inputs);
    let mut ours = Vec::new();
    for input in &inputs {
        if input.battery_from_system {
            let twin = only_twin(&inputs, input, &others).map(|at| others.remove(at));
            ours.push(with_system_battery(input, twin));
            continue;
        }
        match only_twin(&inputs, input, &others) {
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

/// The devices once each: without those that are the same model by its other way, cable or receiver, when that one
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

/// Whether `other` is the same model by its other way, cable or receiver, and says more than `input`: a mouse that
/// charges on its cable is away for its receiver, and a cable that was pulled out leaves the receiver.
fn other_way(input: &InputSnapshot, other: &InputSnapshot) -> bool {
    let gone = |i: &InputSnapshot| i.state == InputState::Unplugged;
    input.by_cable != other.by_cable
        && same_device(&input.peripheral, &other.peripheral)
        && ((input.state != InputState::On && other.state == InputState::On)
            || (gone(input) && !gone(other))
            || (gone(input) && gone(other) && input.by_cable))
}

/// Where in `others` the system's entry for `input` is, when that is certain enough ([`beside`]).
fn only_twin(
    inputs: &[InputSnapshot],
    input: &InputSnapshot,
    others: &[Peripheral],
) -> Option<usize> {
    if input.only_ours {
        return None;
    }
    let ours = &input.peripheral;
    let plugged = |i: &InputSnapshot| i.state != InputState::Unplugged;
    // One that was unplugged claims nothing while another of its name is there.
    let rivals = inputs.iter().filter(|i| {
        i.peripheral.id != ours.id
            && same_device(&i.peripheral, ours)
            && (plugged(i) || !plugged(input))
    });
    if rivals.count() > 0 {
        return None;
    }
    let mut twins = others
        .iter()
        .enumerate()
        .filter(|(_, o)| o.source == Source::System && same_device(o, ours));
    match (twins.next(), twins.next()) {
        (Some((at, _)), None) => Some(at),
        (Some(_) | None, _) => None,
    }
}

/// Whether two entries have one name and can be of one kind.
fn same_device(a: &Peripheral, b: &Peripheral) -> bool {
    // The kernel joins the maker and the product of a USB device, which often starts with the maker again.
    let words = |name: &str| {
        let mut words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
        words.dedup();
        words
    };
    let kind = a.kind == b.kind || a.kind == Kind::Other || b.kind == Kind::Other;
    kind && matches!((&a.name, &b.name), (Some(a), Some(b)) if words(a) == words(b))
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
