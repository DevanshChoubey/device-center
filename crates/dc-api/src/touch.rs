//! Which Sony touch controls a model has, from the model table, so a front end draws only the
//! groups and the chips the model has (gap G124) without reading a reason text.

use dc_protocol::model::TouchFunction;
use dc_protocol::sony::models::SONY_MODELS;

use crate::DeviceSnapshot;

/// The touch controls of a Sony model, as its table entry lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchControls {
    /// The functions an earbud's touch sensor can have, in the model's order (upstream
    /// `buttonModesLeftRight`); empty for a model without them.
    pub functions: &'static [TouchFunction],
    /// Whether the model's noise control steps through a chosen set of modes (upstream
    /// `ambientSoundControlButtonMode`).
    pub cycle: bool,
}

/// The touch controls of `model` (a [`DeviceSnapshot::model`](crate::DeviceSnapshot::model)):
/// `Some` for a Sony model, `None` for any other model, which this table does not know.
#[must_use]
pub fn touch_controls(model: &str) -> Option<TouchControls> {
    SONY_MODELS
        .iter()
        .find(|m| m.name == model)
        .map(|m| TouchControls {
            functions: m.caps.touch_functions,
            cycle: m.caps.nc_cycle,
        })
}

/// The touch controls of one device: its own list, or the model table until it has given one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceTouchControls {
    /// The functions the left earbud can have; empty without them.
    pub left: Vec<TouchFunction>,
    /// The functions the right earbud can have.
    pub right: Vec<TouchFunction>,
    /// Whether the noise control steps through a chosen set of modes.
    pub cycle: bool,
}

/// The touch controls of `s`: what the device listed ([`DeviceSnapshot::touch_choices`]) goes before [`touch_controls`].
/// `None` for a device that is not a Sony one.
#[must_use]
pub fn touch_controls_of(s: &DeviceSnapshot) -> Option<DeviceTouchControls> {
    let table = s.model.and_then(touch_controls)?;
    let (left, right) = match &s.touch_choices {
        Some(own) => (own.left.clone(), own.right.clone()),
        None => (table.functions.to_vec(), table.functions.to_vec()),
    };
    Some(DeviceTouchControls {
        left,
        right,
        cycle: table.cycle,
    })
}

/// Whether the device lets this app choose touch functions that nobody is on record to have chosen on this model.
pub(crate) fn touch_not_tried(s: &DeviceSnapshot) -> bool {
    let (Some(own), Some(model)) = (&s.touch_choices, s.model) else {
        return false;
    };
    let known = touch_controls(model).map_or(&[][..], |t| t.functions);
    !dc_protocol::sony::v2::touch_seen_on(model)
        && own
            .left
            .iter()
            .chain(&own.right)
            .any(|f| !known.contains(f))
}

/// Whether `reason`, the reason of an `Unsupported`
/// [`DeviceSnapshot::touch_functions`](crate::DeviceSnapshot::touch_functions) or
/// [`DeviceSnapshot::nc_cycle`](crate::DeviceSnapshot::nc_cycle), says the device did not report
/// the setting (its function list leaves it out). Any other reason means this app does not read
/// the setting on the model or on this link, for example a device that lists only a limited form
/// of the touch setting.
#[must_use]
pub fn not_reported_by_device(reason: &str) -> bool {
    crate::session::sony_v1::not_reported(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: cfg/WF-1000XM5.js buttonModesLeftRight ['ambqa', 'pb', 'na'], no
    // ambientSoundControlButtonMode; cfg/LinkBudsS.js ['amb', 'vol', 'pb', 'na'] with it;
    // cfg/WH-1000XM5.js has only ambientSoundControlButtonMode; WH-1000XM4 neither. BudsLink
    // commit c7d169b.
    #[test]
    fn the_model_table_says_which_touch_controls_a_model_has() {
        assert_eq!(
            touch_controls("WF-1000XM5"),
            Some(TouchControls {
                functions: &[
                    TouchFunction::NoiseControlQuickAccess,
                    TouchFunction::Playback,
                    TouchFunction::Nothing,
                ],
                cycle: false,
            })
        );
        assert_eq!(
            touch_controls("LinkBuds S"),
            Some(TouchControls {
                functions: &[
                    TouchFunction::NoiseControl,
                    TouchFunction::Volume,
                    TouchFunction::Playback,
                    TouchFunction::Nothing,
                ],
                cycle: true,
            })
        );
        assert_eq!(
            touch_controls("WH-1000XM5"),
            Some(TouchControls {
                functions: &[],
                cycle: true,
            })
        );
        assert_eq!(
            touch_controls("WH-1000XM4"),
            Some(TouchControls {
                functions: &[],
                cycle: false,
            })
        );
        assert_eq!(touch_controls("Galaxy Buds Pro"), None);
    }

    // synthetic: what a device lists goes before the table, and is said to be untried on a model without a record.
    #[test]
    fn the_devices_own_list_goes_before_the_table() {
        let mut s = DeviceSnapshot::not_connected(
            dc_core::DeviceId::from_bytes([7; 16]),
            None,
            Some("LinkBuds S"),
            Some(dc_core::DeviceClass::Earbuds),
        );
        let table = touch_controls_of(&s).unwrap();
        assert_eq!((table.left.len(), table.right.len()), (4, 4));
        assert!(!touch_not_tried(&s));
        s.touch_choices = Some(crate::TouchChoices {
            left: vec![TouchFunction::Playback, TouchFunction::Tracks],
            right: vec![TouchFunction::Nothing],
        });
        let own = touch_controls_of(&s).unwrap();
        assert_eq!(own.left, [TouchFunction::Playback, TouchFunction::Tracks]);
        assert_eq!(own.right, [TouchFunction::Nothing]);
        assert!(own.cycle && touch_not_tried(&s));
        assert!(s.settings_not_tried().unwrap().contains("touch controls"));
        s.model = Some("WF-1000XM5");
        assert!(!touch_not_tried(&s));
    }

    // The session's reasons (sony_v1/reads.rs): an empty list and a list leaving the setting out
    // are "not reported"; the limited form, protocol v1 and a model without it are not.
    #[test]
    fn only_a_list_that_leaves_the_setting_out_is_not_reported() {
        assert!(not_reported_by_device(
            "the device lists no touch sensor function"
        ));
        assert!(not_reported_by_device(
            "the device lists no noise control cycle"
        ));
        assert!(not_reported_by_device(
            "the device reported no supported functions"
        ));
        assert!(!not_reported_by_device(
            "the device lists only the limited touch sensor setting, which is not supported yet"
        ));
        assert!(!not_reported_by_device(
            "touch controls are read and set on protocol v2 only"
        ));
        assert!(!not_reported_by_device(
            "The touch sensor setting is not on WH-1000XM4"
        ));
    }
}
