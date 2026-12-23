//! The parts of the rows that need no page.

#![allow(clippy::unwrap_used, reason = "test support")]

use dc_api::input_devices::{Dpi, DpiStages};

use super::{Resolutions, StagesRow, stage_words};
use crate::view::galaxy::WriteLine;

const RAZER: Resolutions = Resolutions {
    min: 100,
    max: 30_000,
    step: 1,
};

#[test]
fn the_buttons_go_in_fifties_and_stop_at_the_ends() {
    assert_eq!(
        (RAZER.less(1600), RAZER.more(1600)),
        (Some(1550), Some(1650))
    );
    assert_eq!(
        (RAZER.less(1610), RAZER.more(1610)),
        (Some(1600), Some(1650))
    );
    assert_eq!((RAZER.less(100), RAZER.more(100)), (None, Some(150)));
    assert_eq!(
        (RAZER.less(30_000), RAZER.more(30_000)),
        (Some(29_950), None)
    );
    // A mouse whose own steps are wider, and one whose grid does not start at a multiple of them.
    let wide = Resolutions {
        min: 200,
        max: 1000,
        step: 200,
    };
    assert_eq!((wide.less(400), wide.more(400)), (Some(200), Some(600)));
    let odd = Resolutions {
        min: 130,
        max: 1000,
        step: 100,
    };
    assert_eq!((odd.more(130), odd.more(930)), (Some(230), None));
}

#[test]
fn a_typed_value_is_taken_only_as_it_is() {
    assert_eq!(RAZER.typed(" 1234 "), Some(1234));
    for text in ["", "99", "30001", "-5", "1e3", "70000"] {
        assert_eq!(RAZER.typed(text), None, "{text}");
    }
    let fifties = Resolutions { step: 50, ..RAZER };
    assert_eq!(
        (fifties.typed("1650"), fifties.typed("1660")),
        (Some(1650), None)
    );
}

fn list(values: &[u16], active: u8) -> DpiStages {
    let stages = values.iter().map(|v| Dpi { x: *v, y: *v }).collect();
    DpiStages { stages, active }
}

#[test]
fn removing_a_stage_keeps_the_one_in_use() {
    let now = list(&[400, 800, 1600], 1);
    let row = StagesRow {
        now: now.clone(),
        waits: None,
        takes: RAZER,
        most: 5,
        enabled: true,
        line: WriteLine::None,
        retry: None,
    };
    assert_eq!(row.removed(&now, 0), Some(list(&[800, 1600], 0)));
    assert_eq!(row.removed(&now, 1), Some(list(&[400, 1600], 1)));
    assert_eq!(row.removed(&now, 2), Some(list(&[400, 800], 1)));
    assert_eq!(row.removed(&list(&[400, 800], 1), 1), Some(list(&[400], 0)));
    assert_eq!(row.removed(&list(&[400], 0), 0), None);
    assert_eq!(row.choose(1), None, "it is in use");
    assert_eq!(row.save(&now), None, "nothing is changed");
    let fast = list(&[20_000], 0);
    assert_eq!(row.added(&fast), Some(list(&[20_000, 30_000], 0)));
    assert_eq!(stage_words(&now), "stage 2 (800 DPI)");
}

#[test]
fn a_card_on_home_has_the_drawing_of_its_kind() {
    use std::sync::Arc;

    use dc_api::input_devices::InputDevices;
    use dc_api::peripherals::Kind;
    use dc_core::{Clock, Timestamp};
    use jiff::tz::TimeZone;

    use crate::paint::svg::Art;
    use crate::view::home::Via;
    use crate::view::time::Now;

    let at = Timestamp::from_millis(0);
    let mouse = "device 1532 00ab\n";
    let devices = InputDevices::replay(mouse, [0; 32], Clock::fixed(at), Arc::new(|| {})).unwrap();
    devices.listed().wait().unwrap();
    let mut s = devices.snapshots().pop().unwrap();
    let now = Now {
        at,
        tz: TimeZone::UTC,
    };
    for (kind, art) in [(Kind::Mouse, Art::Mouse), (Kind::Keyboard, Art::Keyboard)] {
        s.peripheral.kind = kind;
        let card = super::card(&super::Shown::read(s.clone()), None, 0, &now);
        assert_eq!(card.via, Via::Usb(art));
    }
}
