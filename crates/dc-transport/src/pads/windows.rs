//! Windows: what it lists of controllers, put together so that each is there once.
//!
//! One controller can be in three lists: the HID devices, the four places of `XInput`, and Bluetooth, with the level
//! that Windows keeps. In that order of trust: the level Windows keeps, then the controller's own report, then the
//! word of `XInput`.

use std::collections::BTreeSet;

use dc_protocol::controllers::models::{Model, Way, find};
use dc_protocol::controllers::{Told, from_system, from_xinput};
use dc_transport_windows::hid::HidIds;
use dc_transport_windows::pads::{PadLink, RawPad, Slot};

use super::Pad;

const MICROSOFT: u16 = 0x045E;

/// Whether a HID device is looked at at all; no other is opened, a keyboard on USB for one. On Bluetooth Windows itself may
/// have the level of any maker's controller. On USB only a model of the table can be listed.
fn is_looked_at(ids: HidIds) -> bool {
    ids.bluetooth || find(ids.vendor, ids.product).is_some()
}

/// The controllers in `raw` and `slots`, each once. `hear` listens to a controller, or asks its receiver, as the
/// model says; `None` when nothing came: then it is off, and not listed.
fn gather(
    raw: &[RawPad],
    slots: &[Slot],
    hear: &mut dyn FnMut(&RawPad, &'static Model) -> Option<Told>,
) -> Vec<Pad> {
    let mut found = Vec::new();
    // Makers of those already listed: their places in `XInput` are the same controllers.
    let mut listed: Vec<u16> = Vec::new();
    let mut seen = BTreeSet::new();
    for pad in raw.iter().filter(|p| p.connected != Some(false)) {
        let model = find(pad.ids.vendor, pad.ids.product);
        if !is_the_one(pad, model) || seen.contains(&pad.device) {
            continue;
        }
        let Some((told, may_be_off)) = battery_of(pad, model, hear) else {
            continue;
        };
        seen.insert(pad.device.clone());
        listed.push(pad.ids.vendor);
        found.push(Pad {
            identity: pad.device.clone(),
            address: pad.address,
            name: Some(name(model, pad.ids.vendor)),
            told,
            may_be_off,
        });
    }
    for slot in slots {
        let Some(told) = from_xinput(slot.ids, slot.kind, slot.level) else {
            continue;
        };
        let vendor = slot.ids.map_or(0, |(vendor, _)| vendor);
        if let Some(at) = listed.iter().position(|v| *v == vendor) {
            listed.swap_remove(at);
            continue;
        }
        found.push(Pad {
            identity: format!("xinput {} {:?}", slot.place, slot.ids),
            address: None,
            name: Some(name(None, vendor)),
            told,
            may_be_off: false,
        });
    }
    found
}

/// Whether `pad` is the collection to look at: what games use, or for a receiver that is asked, its control interface.
fn is_the_one(pad: &RawPad, model: Option<&Model>) -> bool {
    match model.map(|m| m.way) {
        Some(Way::Ask(question)) => {
            pad.link == PadLink::Usb
                && pad.caps.page == question.page()
                && pad.caps.takes_output(question.number())
        }
        Some(Way::Listen(_) | Way::Shared) | None => pad.is_for_games(),
    }
}

/// Its battery, and whether it may be from a controller that is off.
fn battery_of(
    pad: &RawPad,
    model: Option<&'static Model>,
    hear: &mut dyn FnMut(&RawPad, &'static Model) -> Option<Told>,
) -> Option<(Told, bool)> {
    if pad.link == PadLink::Bluetooth
        && let Some(told @ Told::Level { .. }) = pad.battery.map(from_system)
    {
        // Whether it is connected must be known: Windows keeps the last level of one that is off.
        return Some((told, pad.connected.is_none()));
    }
    let model = model?;
    match model.way {
        Way::Listen(_) => hear(pad, model).map(|told| (told, false)),
        Way::Ask(question) => hear(pad, model).map(|told| (told, question.may_be_old())),
        Way::Shared => {
            use dc_protocol::controllers::Why;
            Some((Told::NotKnown(Why::SharedId), false))
        }
    }
}

fn name(model: Option<&Model>, vendor: u16) -> String {
    let maker = match (model, vendor) {
        (Some(model), _) => return model.name.to_owned(),
        (None, MICROSOFT) => "Xbox",
        (None, 0x2DC8) => "8BitDo",
        (None, 0x3537) => "GameSir",
        (None, 0x37D7) => "Flydigi",
        (None, _) => return "Game controller".to_owned(),
    };
    format!("{maker} controller")
}

#[cfg(windows)]
pub use bus::WindowsPads;

#[cfg(windows)]
mod bus {
    use std::time::{Duration, Instant};

    use dc_protocol::controllers::Told;
    use dc_protocol::controllers::listen;
    use dc_protocol::controllers::models::{Model, Way};
    use dc_transport_windows::hid::HidCollection;
    use dc_transport_windows::pads::{PadLink, RawPad};
    use dc_transport_windows::{ReportLink, next_reports, pads, slots};

    use super::super::{NoList, Pad, Pads};
    use super::{gather, is_looked_at};

    /// A controller that is on sends many reports a second. A receiver answers within this, too.
    const LIMIT: Duration = Duration::from_millis(900);
    /// So many reports are looked at; a controller that sends only others tells nothing.
    const MOST: usize = 50;

    /// The controllers of a Windows system.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WindowsPads;

    impl Pads for WindowsPads {
        fn read(&mut self) -> Result<Vec<Pad>, NoList> {
            let raw = pads(&is_looked_at).map_err(|_| NoList)?;
            Ok(gather(&raw, &slots(), &mut hear))
        }
    }

    fn hear(pad: &RawPad, model: &'static Model) -> Option<Told> {
        let collection = HidCollection {
            path: pad.path.clone(),
            ids: pad.ids,
            usb: pad.device.clone(),
            caps: pad.caps.clone(),
        };
        match model.way {
            Way::Listen(reports) => {
                let link = [ReportLink::listen(&collection).ok()?];
                let bluetooth = pad.link == PadLink::Bluetooth;
                next(&link, &|bytes| listen::told(reports, bluetooth, bytes))
            }
            Way::Ask(question) => {
                let frame = question.frame().ok()?;
                let link = [ReportLink::open(&collection).ok()?];
                let [open] = &link;
                open.forget_old().ok()?;
                open.write(frame.bytes()).ok()?;
                next(&link, &|bytes| question.told(bytes))
            }
            Way::Shared => None,
        }
    }

    /// The first report that `told` reads. Each is overwritten at once: it also has what was pressed.
    fn next(link: &[ReportLink; 1], told: &dyn Fn(&[u8]) -> Option<Told>) -> Option<Told> {
        let until = Instant::now().checked_add(LIMIT)?;
        for _ in 0..MOST {
            let left = until.checked_duration_since(Instant::now())?;
            for mut report in next_reports(link, left).ok()? {
                let found = told(&report);
                report.fill(0);
                if found.is_some() {
                    return found;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dc_core::Percent;
    use dc_core::peripheral::{Charge, Level};
    use dc_protocol::controllers::Why;
    use dc_transport_windows::hid::HidCaps;

    const GAMEPAD: (u16, u16) = (0x01, 0x05);

    fn raw(ids: (u16, u16), link: PadLink, usage: (u16, u16), device: &str) -> RawPad {
        RawPad {
            path: format!("path of {device}"),
            ids: HidIds {
                vendor: ids.0,
                product: ids.1,
                interface: 0,
                bluetooth: link == PadLink::Bluetooth,
            },
            link,
            device: device.to_owned(),
            address: None,
            connected: (link == PadLink::Bluetooth).then_some(true),
            battery: None,
            caps: HidCaps {
                page: usage.0,
                usage: usage.1,
                input: 64,
                output: 64,
                output_numbers: vec![0, 3],
                ..HidCaps::default()
            },
        }
    }

    fn level(percent: u8, charging: Option<bool>) -> Told {
        Told::Level {
            charge: Charge::Percent(Percent::new(percent).unwrap()),
            charging,
        }
    }

    fn slot(place: u8, ids: (u16, u16), kind: u8, level: u8) -> Slot {
        Slot {
            place,
            ids: Some(ids),
            kind,
            level,
        }
    }

    /// Nothing may be opened.
    fn silent(pad: &RawPad, _: &'static Model) -> Option<Told> {
        panic!("{pad:?} was opened");
    }

    fn told(pads: &[Pad]) -> Vec<Told> {
        pads.iter().map(|p| p.told).collect()
    }

    #[test]
    fn an_xbox_controller_on_bluetooth_is_there_once_with_the_level_windows_keeps() {
        let mut pad = raw((0x045E, 0x0B13), PadLink::Bluetooth, GAMEPAD, "a");
        pad.battery = Some(64);
        let found = gather(&[pad], &[slot(0, (0x045E, 0x0B13), 2, 2)], &mut silent);
        assert_eq!(told(&found), [level(64, None)]);
        assert_eq!(found[0].name.as_deref(), Some("Xbox controller"));
        assert!(!found[0].may_be_off);
    }

    #[test]
    fn two_xbox_controllers_are_two() {
        let mut pad = raw((0x045E, 0x0B13), PadLink::Bluetooth, GAMEPAD, "a");
        pad.battery = Some(64);
        let slots = [
            slot(0, (0x045E, 0x0B13), 2, 2),
            slot(1, (0x045E, 0x0B12), 2, 1),
        ];
        let low = Told::Level {
            charge: Charge::Level(Level::Low),
            charging: None,
        };
        assert_eq!(
            told(&gather(&[pad], &slots, &mut silent)),
            [level(64, None), low]
        );
    }

    // Windows keeps the last level and the devices of a controller that is off.
    #[test]
    fn a_bluetooth_controller_that_is_off_is_not_there() {
        let mut pad = raw((0x045E, 0x0B13), PadLink::Bluetooth, GAMEPAD, "a");
        pad.battery = Some(64);
        pad.connected = Some(false);
        let mut sony = raw((0x054C, 0x0CE6), PadLink::Bluetooth, GAMEPAD, "b");
        sony.connected = Some(false);
        assert_eq!(gather(&[pad, sony], &[], &mut silent), []);
    }

    #[test]
    fn a_kept_level_of_a_controller_that_may_be_off_says_so() {
        let mut pad = raw((0x045E, 0x0B13), PadLink::Bluetooth, GAMEPAD, "a");
        pad.battery = Some(64);
        pad.connected = None;
        assert!(gather(&[pad], &[], &mut silent)[0].may_be_off);
    }

    #[test]
    fn a_playstation_controller_is_listened_to_and_only_its_game_collection() {
        let game = raw((0x054C, 0x0CE6), PadLink::Usb, GAMEPAD, "a");
        let other = raw((0x054C, 0x0CE6), PadLink::Usb, (0xFF00, 0x01), "a");
        let mut heard = 0;
        let found = gather(&[other, game.clone()], &[], &mut |pad, model| {
            heard += 1;
            assert_eq!((pad, model.name), (&game, "Sony DualSense"));
            Some(level(75, Some(true)))
        });
        assert_eq!(told(&found), [level(75, Some(true))]);
        assert_eq!(heard, 1);
    }

    #[test]
    fn one_that_says_nothing_is_not_there_and_one_that_cannot_tell_is() {
        let pad = raw((0x054C, 0x0CE6), PadLink::Bluetooth, GAMEPAD, "a");
        assert_eq!(
            gather(std::slice::from_ref(&pad), &[], &mut |_, _| None),
            []
        );
        let short = Told::NotKnown(Why::ShortReports);
        let found = gather(&[pad], &[], &mut |_, _| Some(short));
        assert_eq!(told(&found), [short]);
    }

    // derived-upstream: SDL d5392244, SDL_hidapi_switch.c L2714: an 8BitDo Pro 2 has Nintendo's ids.
    #[test]
    fn a_shared_id_is_not_opened() {
        let pad = raw((0x057E, 0x2009), PadLink::Bluetooth, GAMEPAD, "a");
        assert_eq!(
            told(&gather(&[pad], &[], &mut silent)),
            [Told::NotKnown(Why::SharedId)]
        );
    }

    #[test]
    fn a_receiver_is_asked_on_its_control_interface_only() {
        let ids = (0x37D7, 0x2501);
        let game = raw(ids, PadLink::Usb, GAMEPAD, "a");
        let mut other_page = raw(ids, PadLink::Usb, (0xFF00, 0x01), "a");
        let mut control = raw(ids, PadLink::Usb, (0xFFA0, 0x01), "a");
        let mut hear = |_: &RawPad, _: &'static Model| Some(level(40, Some(false)));
        let found = gather(
            &[game.clone(), other_page.clone(), control.clone()],
            &[],
            &mut hear,
        );
        assert_eq!(told(&found), [level(40, Some(false))]);
        assert!(found[0].may_be_off);
        // Without the report the question goes in, it is not asked.
        control.caps.output_numbers = vec![0];
        other_page.caps.page = 0xFF00;
        assert_eq!(gather(&[game, other_page, control], &[], &mut silent), []);
    }

    // A keyboard, a mouse and the GameSir Nova 2 on USB are not opened, not even without rights; and what is left out could
    // not have been listed.
    #[test]
    fn on_usb_only_the_models_of_the_table_are_looked_at() {
        let looked_at = |ids, link| is_looked_at(raw(ids, link, GAMEPAD, "a").ids);
        for ids in [
            (0x046D, 0xC31C),
            (0x045E, 0x0B12),
            (0x3537, 0x1098),
            (0x2DC8, 0x310A),
        ] {
            assert!(!looked_at(ids, PadLink::Usb), "{ids:04X?}");
            let pad = raw(ids, PadLink::Usb, GAMEPAD, "a");
            assert_eq!(gather(&[pad], &[], &mut silent), []);
        }
        assert!(looked_at((0x054C, 0x0CE6), PadLink::Usb));
        assert!(looked_at((0x37D7, 0x2401), PadLink::Usb));
        assert!(looked_at((0x045E, 0x0B13), PadLink::Bluetooth));
    }

    // The receiver of the 8BitDo Ultimate 2C says wired and full; another 8BitDo says "medium" for ever.
    #[test]
    fn what_xinput_says_of_other_makers_is_no_level() {
        let slots = [
            slot(0, (0x2DC8, 0x310A), 1, 3),
            slot(1, (0x2DC8, 0x3106), 2, 2),
        ];
        let found = gather(&[], &slots, &mut silent);
        assert_eq!(told(&found), [Told::NotKnown(Why::NotTrusted)]);
        assert_eq!(found[0].name.as_deref(), Some("8BitDo controller"));
    }

    #[test]
    fn a_controller_nothing_is_known_of_is_not_listed() {
        let wheel = raw((0x046D, 0xC24F), PadLink::Usb, (0x01, 0x04), "a");
        assert_eq!(gather(&[wheel], &[], &mut silent), []);
    }

    #[test]
    fn nothing_personal_is_in_debug_output() {
        let pad = raw((0x057E, 0x2009), PadLink::Bluetooth, GAMEPAD, "MADE-UP");
        let found = gather(&[pad], &[], &mut silent);
        assert!(!format!("{found:?}").contains("MADE-UP"));
    }
}
