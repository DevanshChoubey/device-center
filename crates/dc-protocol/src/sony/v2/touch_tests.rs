// Expected values: derived-upstream, BudsLink src/lib/devices/sony/sonySocketV2.js and
// sonyConfig.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5, cross-checked against
// mos9527/SonyHeadphonesClient libmdr/include/mdr/Generated/ProtocolV2T1.hpp, commit
// 40f6d291f6c746e25096fd2a8fbd03302966ac1c, where noted. No v2 device was captured.

//! The touch sensor functions (system parameter 03) and the noise control cycle (noise-control
//! parameter 0x30) on protocol v2.

use super::super::frame::MessageType;
use super::super::v1::{Message, MessageError, Request};
use super::{Context, TouchListing, build_unguarded, decode, message_type, payload};
use crate::model::{NcCycle, SonyCaps, TouchFunction};

fn cmd1(bytes: &[u8]) -> Result<Message, MessageError> {
    decode(MessageType::Command1, bytes, &Context::default())
}

/// A device whose T1 list names both settings: `ASSIGNABLE_SETTING` (0xF3) and
/// `AMBIENT_SOUND_CONTROL_MODE_SELECT` (0x69), sonyConfig.js :496, :445.
fn listed() -> Context {
    Context::from_support(&[0x21, 0xF3, 0x69])
}

fn caps_both() -> SonyCaps {
    SonyCaps {
        touch_functions: &[
            TouchFunction::NoiseControl,
            TouchFunction::Volume,
            TouchFunction::Playback,
            TouchFunction::Nothing,
        ],
        nc_cycle: true,
        ..SonyCaps::NONE
    }
}

// derived-upstream: `ButtonModes` sonyConfig.js :175-182 (00, 10, 20, 22, 35, FF); mos9527
// `Preset` ProtocolV2T1.hpp L1359-1387 agrees on 00, 10, 20, 35 and FF. 0x22 is not one of the
// functions any model lists (`buttonModesLeftRight`), so it is kept as unknown.
#[test]
fn touch_function_bytes() {
    for (code, function) in [
        (0x00, TouchFunction::NoiseControl),
        (0x10, TouchFunction::Volume),
        (0x20, TouchFunction::Playback),
        (0x35, TouchFunction::NoiseControlQuickAccess),
        (0xFF, TouchFunction::Nothing),
    ] {
        assert_eq!(TouchFunction::from_code(code), function);
        assert_eq!(function.code(), Some(code));
    }
    assert_eq!(TouchFunction::from_code(0x22), TouchFunction::Unknown(0x22));
    assert_eq!(TouchFunction::Unknown(0x47).code(), None);
}

// derived-upstream: `AmbientButtonMode` sonyConfig.js :184-189; mos9527 `Function`
// ProtocolV2T1.hpp L890-896 (NC_ASM_OFF 01, NC_ASM 02, NC_OFF 03, ASM_OFF 04).
#[test]
fn nc_cycle_bytes() {
    for (code, cycle) in [
        (0x01, NcCycle::NcAmbientOff),
        (0x02, NcCycle::NcAmbient),
        (0x03, NcCycle::NcOff),
        (0x04, NcCycle::AmbientOff),
    ] {
        assert_eq!(NcCycle::from_code(code), cycle);
        assert_eq!(cycle.code(), Some(code));
    }
    assert_eq!(NcCycle::from_code(0x00), NcCycle::Unknown(0x00));
    assert_eq!(NcCycle::Unknown(7).code(), None);
}

// derived-upstream: `_getButtonModesLeftRight` :689-697 sends `[SYSTEM_GET_PARAM (F6), 03]`;
// `setButtonModesLeftRight` :715-724 sends `[SYSTEM_SET_PARAM (F8), 03, 02, left, right]`.
// mos9527 `SystemInquiredType::ASSIGNABLE_SETTINGS = 0x03` (L1591) and
// `SystemSetParamAssignableSettings` (L9771-9780: type, then a counted preset list).
#[test]
fn touch_functions_are_asked_and_set_on_both_earbuds_at_once() {
    let caps = caps_both();
    let ctx = listed();
    assert_eq!(
        payload(&Request::TouchFunctions, &caps, &ctx),
        Ok(vec![0xF6, 0x03])
    );
    assert_eq!(
        payload(
            &Request::SetTouchFunctions {
                left: TouchFunction::NoiseControl,
                right: TouchFunction::Playback,
            },
            &caps,
            &ctx
        ),
        Ok(vec![0xF8, 0x03, 0x02, 0x00, 0x20])
    );
    assert_eq!(
        message_type(&Request::TouchFunctions),
        MessageType::Command1
    );
    assert_eq!(
        message_type(&Request::SetTouchFunctions {
            left: TouchFunction::Nothing,
            right: TouchFunction::Nothing,
        }),
        MessageType::Command1
    );
}

// derived-upstream: `_getAmbientSoundButton` :726-733 sends `[NCASM_GET_PARAM (66), 30]`;
// `setAmbientSoundButton` :762-786 sends `[NCASM_SET_PARAM (68), 30, mode]`. mos9527
// `NcAsmInquiredType::NC_AMB_TOGGLE = 0x30` (L1145).
#[test]
fn the_nc_cycle_is_asked_and_set() {
    let caps = caps_both();
    let ctx = listed();
    assert_eq!(
        payload(&Request::NcCycle, &caps, &ctx),
        Ok(vec![0x66, 0x30])
    );
    assert_eq!(
        payload(&Request::SetNcCycle(NcCycle::NcOff), &caps, &ctx),
        Ok(vec![0x68, 0x30, 0x03])
    );
}

// Our rule (A1, A5): a model without the feature never gets the command, and an unknown value is
// never sent. Upstream gates on the model flags (sonyDevice.js :152-153) and returns without
// sending for a value outside its table (`setAmbientSoundButton` :779).
#[test]
fn a_model_without_them_or_an_unknown_value_sends_nothing() {
    let ctx = listed();
    for request in [
        Request::TouchFunctions,
        Request::SetTouchFunctions {
            left: TouchFunction::Volume,
            right: TouchFunction::Volume,
        },
        Request::NcCycle,
        Request::SetNcCycle(NcCycle::NcAmbient),
    ] {
        assert!(
            matches!(
                payload(&request, &SonyCaps::NONE, &ctx),
                Err(MessageError::NotOnModel { .. })
            ),
            "{request:?}"
        );
    }
    let caps = caps_both();
    assert!(matches!(
        build_unguarded(
            &Request::SetTouchFunctions {
                left: TouchFunction::Unknown(0x47),
                right: TouchFunction::Playback,
            },
            &caps,
            &ctx
        ),
        Err(MessageError::OutOfRange { raw: 0x47, .. })
    ));
    assert!(matches!(
        build_unguarded(&Request::SetNcCycle(NcCycle::Unknown(9)), &caps, &ctx),
        Err(MessageError::OutOfRange { raw: 9, .. })
    ));
    // A function the model does not list is not sent either (`buttonModesLeftRight` is the
    // model's list; configureWindow.js :319 offers only those).
    assert!(matches!(
        build_unguarded(
            &Request::SetTouchFunctions {
                left: TouchFunction::NoiseControlQuickAccess,
                right: TouchFunction::Playback,
            },
            &caps,
            &ctx
        ),
        Err(MessageError::NotOnModel { .. })
    ));
}

// derived-upstream: `handleMessageType1` :1181-1187 sends F7/F9 sub 03 to
// `_parseButtonModesLeftRight` :699-713, which reads payload[3] (left) and payload[4] (right)
// after the count byte payload[2] == 02.
#[test]
fn touch_functions_are_read_and_pushed() {
    assert_eq!(
        cmd1(&[0xF7, 0x03, 0x02, 0x00, 0x20]),
        Ok(Message::TouchFunctions {
            left: TouchFunction::NoiseControl,
            right: TouchFunction::Playback,
            pushed: false,
        })
    );
    assert_eq!(
        cmd1(&[0xF9, 0x03, 0x02, 0x10, 0xFF]),
        Ok(Message::TouchFunctions {
            left: TouchFunction::Volume,
            right: TouchFunction::Nothing,
            pushed: true,
        })
    );
}

// Upstream drops a byte outside `ButtonModes` (:708-710); we keep it as unknown so the page can
// say "unrecognised value" (rule A9), and we return errors for a count other than 2 and for a
// length other than 5, where upstream returns without a value (rule A8).
#[test]
fn an_unknown_function_is_kept_and_a_bad_shape_is_an_error() {
    assert_eq!(
        cmd1(&[0xF7, 0x03, 0x02, 0x00, 0x47]),
        Ok(Message::TouchFunctions {
            left: TouchFunction::NoiseControl,
            right: TouchFunction::Unknown(0x47),
            pushed: false,
        })
    );
    assert!(matches!(
        cmd1(&[0xF7, 0x03, 0x01, 0x02]),
        Err(MessageError::OutOfRange {
            what: "touch sensor count",
            raw: 0x01
        })
    ));
    assert!(matches!(
        cmd1(&[0xF7, 0x03, 0x02, 0x00]),
        Err(MessageError::TooShort { .. })
    ));
    assert!(matches!(
        cmd1(&[0xF7, 0x03, 0x02, 0x00, 0x20, 0x00]),
        Err(MessageError::TooShort { .. })
    ));
}

// derived-upstream: `handleMessageType1` :1168-1176 sends 67/69 with payload[1] == 30 to
// `_parseAmbientSoundButton` :735-760, which reads payload[2]. mos9527
// `NcAsmNtfyParamNcAmbToggle` (L5350-5363) is three bytes: command, type, function. We read it
// even when the device listed no ambient-sound type: the cycle is a model flag, not that type.
#[test]
fn the_nc_cycle_is_read_and_pushed() {
    assert_eq!(
        cmd1(&[0x67, 0x30, 0x02]),
        Ok(Message::NcCycle {
            cycle: NcCycle::NcAmbient,
            pushed: false,
        })
    );
    assert_eq!(
        cmd1(&[0x69, 0x30, 0x04]),
        Ok(Message::NcCycle {
            cycle: NcCycle::AmbientOff,
            pushed: true,
        })
    );
    assert_eq!(
        cmd1(&[0x67, 0x30, 0x09]),
        Ok(Message::NcCycle {
            cycle: NcCycle::Unknown(0x09),
            pushed: false,
        })
    );
    assert!(matches!(
        cmd1(&[0x67, 0x30, 0x01, 0x01, 0x00, 0x00]),
        Err(MessageError::TooShort { .. })
    ));
    assert!(matches!(
        cmd1(&[0x67, 0x30]),
        Err(MessageError::TooShort { .. })
    ));
}

// derived-upstream: sonyConfig.js `FunctionTypeV2T1` ASSIGNABLE_SETTING 0xF3 (:496),
// ASSIGNABLE_SETTING_WITH_LIMITATION 0xFE (:507), AMBIENT_SOUND_CONTROL_MODE_SELECT 0x69 (:445);
// mos9527 Headphones.cpp L484-488 enables assignable controls for 0xF3 or 0xFE and the noise
// control button for 0x69. Our deviation: BudsLink reads both on the model flags alone
// (sonySocketV2.js :1442, :1448), we read them only when the device lists them, and we do not
// read the limited form (mos9527 asks it with inquiry type 0x0E, HeadphonesV2.cpp L842).
#[test]
fn the_support_list_decides_whether_they_are_read() {
    let both = listed();
    assert_eq!(both.touch, TouchListing::Listed);
    assert!(both.nc_cycle);
    let limited = Context::from_support(&[0x21, 0xFE]);
    assert_eq!(limited.touch, TouchListing::LimitedOnly);
    assert!(!limited.nc_cycle);
    // Both listed: the full setting is read.
    assert_eq!(
        Context::from_support(&[0xFE, 0xF3]).touch,
        TouchListing::Listed
    );
    let none = Context::from_support(&[0x28, 0x50, 0x6B]);
    assert_eq!(none.touch, TouchListing::NotListed);
    assert!(!none.nc_cycle);
    assert_eq!(Context::default().touch, TouchListing::NotListed);
    assert!(!Context::default().nc_cycle);
}

// Our rule (A1): a setting the device did not list (or listed only in the limited form) is never
// asked or set.
#[test]
fn a_device_that_does_not_list_them_gets_nothing() {
    let caps = caps_both();
    for ctx in [
        Context::from_support(&[0x21, 0xFE]),
        Context::from_support(&[0x28, 0x50, 0x6B]),
    ] {
        for request in [
            Request::TouchFunctions,
            Request::SetTouchFunctions {
                left: TouchFunction::Volume,
                right: TouchFunction::Volume,
            },
            Request::NcCycle,
            Request::SetNcCycle(NcCycle::NcAmbient),
        ] {
            assert!(
                matches!(
                    payload(&request, &caps, &ctx),
                    Err(MessageError::NotListed { .. })
                ),
                "{request:?} {ctx:?}"
            );
        }
    }
}

// provenance: observed, a real LinkBuds Clip has a function on the left earbud that no source names (`f7 03 02 46 20`,
// mos9527 04fedec tests/WF-LC900-2.0.3), so a change of both sides would replace it. It has no other function to choose.
#[test]
fn a_model_with_one_known_function_is_not_changed() {
    let clip = crate::sony::models::SONY_MODELS
        .iter()
        .find(|m| m.name == "LinkBuds Clip")
        .unwrap();
    let both = Request::SetTouchFunctions {
        left: TouchFunction::Playback,
        right: TouchFunction::Playback,
    };
    assert!(matches!(
        payload(&both, &clip.caps, &listed()),
        Err(MessageError::NotPorted { .. })
    ));
    assert!(payload(&Request::TouchFunctions, &clip.caps, &listed()).is_ok());
}
