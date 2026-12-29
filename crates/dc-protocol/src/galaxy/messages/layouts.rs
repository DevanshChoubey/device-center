// Ported from BudsLink (https://github.com/maniacx/BudsLink), galaxyBudsSocket.js
// (_parseStatusUpdate, _parseExtendedStatusUpdate, _processEar, _processAmbientMode,
// _processNCOnOff, _processNCModes, _recvNoiseControlCycle, _processEqPresets, lines 251-690) and
// galaxyBudsConfig.js (GalaxyBudsLegacyEarDetectionState, EqPresets), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. Every place was checked against PairFree
// `SamsungStatus.kt` / `SamsungSession.basicStatus` (commit 46e760b), which ports GalaxyBudsClient's
// `ExtendedStatusUpdateDecoder`; where the two sources disagree the field is left unread.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Where each model's status bytes are: the 0x61 (extended status) and 0x60 (battery and wear)
//! messages of every [`Layout`].
//!
//! A field is [`Field::NotInLayout`] when the model's status has no byte for it, when the model
//! lacks the feature, or when BudsLink and PairFree disagree on its place. The disagreements are
//! named where they are left unread:
//!
//! - the advanced touch lock byte (10) is never read, as before;
//! - the charging byte of the Buds3 and later (BudsLink byte 42, PairFree 43), except the Buds4
//!   Pro, whose recordings settle it (43);
//! - the noise cycle of the models whose bit order the two sources do not both give the same
//!   way (see [`old_cycle_order_agreed`]);
//! - the touch bytes of the 2019 Buds when the payload has 11 to 13 bytes (BudsLink reads the
//!   short form from 13 down, PairFree the long form from 11 up).
//!
//! The 2019 Buds cannot tell an earbud in the case from one out of it, so a side that is not
//! worn reads as [`NOT_WORN`] and never as "idle".

use crate::galaxy::frame::Frame;
use crate::galaxy::models::{GalaxyCaps, GalaxyModel, GalaxyModelId, Layout};

use super::{
    AmbientCustom, Charging, ConversationTimeout, CycleSet, ExtendedStatus, Field, GalaxyEq,
    MessageError, NoiseControl, NoiseCycle, STEREO_MAX, StatusUpdate, TONE_MAX, TouchAndHold, Wear,
    WearState, at_most, byte, nibbles, on_off, require, since, uses_advanced_touch, wear_pair,
};

#[cfg(test)]
mod tests;

/// What a legacy earbud that is not in the ear reads as: it may be in the case or out of it, and
/// the 2019 Buds do not say which. `Unknown(0)` is never produced by [`WearState::from_code`]
/// (0 is `Disconnected` there), so it cannot be mistaken for a code the earbuds sent.
// derived-upstream: galaxyBudsSocket.js _processEar :296-326 reads every other legacy byte as
// "idle", which says more than the byte does; c7d169b.
pub(super) const NOT_WORN: WearState = WearState::Unknown(0);

/// The field when the model has the feature, else [`Field::NotInLayout`].
fn has<T>(on: bool, field: Field<T>) -> Field<T> {
    if on { field } else { Field::NotInLayout }
}

/// A status with no field but the revision: each layout fills in what it has.
fn blank(revision: Field<u8>) -> ExtendedStatus {
    ExtendedStatus {
        revision,
        left: Field::NotInLayout,
        right: Field::NotInLayout,
        wear: Field::NotInLayout,
        case: Field::NotInLayout,
        eq: Field::NotInLayout,
        touch_lock: Field::NotInLayout,
        touch: Field::NotInLayout,
        noise_control: Field::NotInLayout,
        noise_cycle: Field::NotInLayout,
        ambient_level: Field::NotInLayout,
        anc_level: Field::NotInLayout,
        detect_conversations: Field::NotInLayout,
        conversation_timeout: Field::NotInLayout,
        stereo_balance: Field::NotInLayout,
        outside_double_tap: Field::NotInLayout,
        one_earbud: Field::NotInLayout,
        ambient_custom: Field::NotInLayout,
        sidetone: Field::NotInLayout,
        low_latency: Field::NotInLayout,
        charging: Field::NotInLayout,
        switches: super::more::Switches::NONE,
        kept: super::more::Kept::default(),
    }
}

/// The 0x61 payload `p` of `model`.
pub(super) fn extended_status(p: &[u8], model: &GalaxyModel) -> ExtendedStatus {
    let mut status = shared(p, model);
    if super::has_curve(model.id) && status.eq == Field::Present(GalaxyEq::Unknown(6)) {
        status.eq = Field::Present(GalaxyEq::Custom);
    }
    super::more::fill(&mut status, p, model);
    status
}

/// The fields `BudsLink` has, by layout.
fn shared(p: &[u8], model: &GalaxyModel) -> ExtendedStatus {
    let revision = byte(p, 0);
    let caps = &model.caps;
    // Every layout: revision, left and right battery (bytes 0, 2, 3).
    let base = ExtendedStatus {
        left: byte(p, 2),
        right: byte(p, 3),
        ..blank(revision)
    };
    match model.layout {
        Layout::Legacy => legacy(p, caps, base),
        Layout::Plus => plus(p, caps, base),
        Layout::Live => live(p, caps, base),
        Layout::Pro => modern(p, model, base, &PRO_TAIL, Field::NotInLayout, true),
        Layout::Buds2 => {
            // derived-upstream: :657-658 (`rev >= 10`, byte 36); PairFree SamsungStatus.kt
            // Buds2 branch `revision >= 10`, `charging(u8(36))`.
            let charging = has(caps.charging_state, since(revision, 10, charging_at(p, 36)));
            modern(p, model, base, &BUDS2_TAIL, charging, false)
        }
        Layout::Buds2Pro => {
            // derived-upstream: :664-665 (`rev >= 11`, byte 43). PairFree reads on in order from
            // byte 34, so for every revision from 11 the charging byte is the 43rd: 7 bytes from
            // revision 1, the auto adjust byte from 3, head tracking from 8.
            let charging = has(caps.charging_state, since(revision, 11, charging_at(p, 43)));
            modern(p, model, base, &LATER_TAIL, charging, true)
        }
        Layout::Fe => {
            // derived-upstream: :672-673 (byte 43); PairFree `readLater`, Buds FE, ends with
            // `charging(next())` at 43, and its Samsung app notes agree.
            let charging = has(caps.charging_state, charging_at(p, 43));
            modern(p, model, base, &LATER_TAIL, charging, true)
        }
        // The charging byte of the Buds3 and later is 43 in Samsung's own apps: Buds3, Buds3 Pro and Buds Core (Omega-Destroyer/
        // PairFree 67877f4, `docs/samsung/PROTOCOL.md` L412, L441, L456), Buds3 FE and Buds4 family (L443, L295); the Buds3 Pro
        // also in shu-vro/openbuds db6d2ca, `re/vendors/samsung/PROTOCOL.md` L142. BudsLink reads 42, which is head tracking.
        // observed: hmarquez-solutions/omarchy-buds 74fde21, tests/fixtures/buds4pro-capture-1.log and -3.log: byte 43 is 0x04
        // with the right earbud in the case and the next 0x60 says the same, 0 with both worn. matthewbpt/headphone-bridge
        // e0af0c8, real-nc-level-set.frames: byte 42 is 1 with both worn, which is not charging.
        Layout::Later => {
            let charging = has(caps.charging_state, charging_at(p, 43));
            modern(p, model, base, &LATER_TAIL, charging, true)
        }
    }
}

fn charging_at(p: &[u8], i: usize) -> Field<Charging> {
    byte(p, i).map(Charging::from_byte)
}

/// 0 is off, 1 is the model's one other mode, anything else is no reading.
fn two_state(b: u8, on: NoiseControl) -> Field<NoiseControl> {
    match b {
        0 => Field::Present(NoiseControl::Off),
        1 => Field::Present(on),
        raw => Field::OutOfRange { raw },
    }
}

/// The noise control reading of byte `at`, in the form the model has: the mode byte
/// (`noise_control`), ambient sound on or off (`_processAmbientMode`, Buds and Buds+), or noise
/// cancelling on or off (`_processNCOnOff`, Buds Live).
fn noise_control(p: &[u8], caps: &GalaxyCaps, at: usize) -> Field<NoiseControl> {
    let b = byte(p, at);
    if caps.noise_control {
        b.map(NoiseControl::from_code)
    } else if caps.ambient_sound {
        b.and_then(|v| two_state(v, NoiseControl::Ambient))
    } else if caps.noise_cancellation {
        b.and_then(|v| two_state(v, NoiseControl::NoiseReduction))
    } else {
        Field::NotInLayout
    }
}

fn ambient_level(p: &[u8], caps: &GalaxyCaps, at: usize) -> Field<u8> {
    has(
        caps.ambient_sound_volume,
        byte(p, at).and_then(|b| at_most(b, caps.ambient_volume_max)),
    )
}

/// The low latency switch at byte `at`: 10 on the Buds+, 8 on the Buds Live and later, on every
/// revision. BudsLink does not read it.
// derived-doc: GalaxyBudsClient ExtendedStatusUpdateDecoder.cs:299 (Buds+, `Payload[10] == 1`) and
// :340 (Buds Live and later, `Payload[8] == 1`), commit 9896f5e; PairFree
// docs/samsung/PROTOCOL.md:414 (read from Samsung's own apps: byte 10 on the Buds+, byte 8 on
// later models) and, for the Buds4 family, :278 (Samsung's plugin has bytes 0 to 39 in the
// same places), commit 0ebba78. Read 2026-12-21.
fn low_latency(p: &[u8], caps: &GalaxyCaps, at: usize) -> Field<bool> {
    has(caps.low_latency, byte(p, at).and_then(on_off))
}

// ---------------------------------------------------------------------------------------------
// Galaxy Buds (2019)
// ---------------------------------------------------------------------------------------------

/// A legacy wear byte: 0 neither, 1 right, 16 left, 17 both. Any other byte is no reading.
// derived-upstream: galaxyBudsConfig.js GalaxyBudsLegacyEarDetectionState :142-147 (R 1, L 16,
// Both 17), c7d169b; PairFree SamsungStatus.kt WEAR_RIGHT 1, WEAR_LEFT 16, WEAR_BOTH 17, 46e760b.
// The two agree on the sides. BudsLink reads any other byte as "idle"; we refuse it.
fn legacy_wear(b: u8) -> Option<Wear> {
    let (left, right) = match b {
        0 => (NOT_WORN, NOT_WORN),
        1 => (NOT_WORN, WearState::Wearing),
        16 => (WearState::Wearing, NOT_WORN),
        17 => (WearState::Wearing, WearState::Wearing),
        _ => return None,
    };
    Some(Wear { left, right })
}

/// The wear of the first Buds, with the two battery levels of the same message: an earbud at 0 is not
/// connected (BudsLink `_processBattery` :251-262, c7d169b), which the wear byte has no code for: its
/// bit is 0 as for one that is out of the ear. One that says it is worn stays worn.
fn legacy_wear_field(b: u8, left: Field<u8>, right: Field<u8>) -> Field<Wear> {
    let place = |level, wear| {
        if matches!(level, Field::Present(0)) && wear == NOT_WORN {
            WearState::Disconnected
        } else {
            wear
        }
    };
    legacy_wear(b).map_or(Field::OutOfRange { raw: b }, |wear| {
        Field::Present(Wear {
            left: place(left, wear.left),
            right: place(right, wear.right),
        })
    })
}

/// The legacy equalizer type byte. 0 to 4 are the presets (`EqPresets`, `:149-156`, which count
/// from 0 here, not from 1 as the later models' wire values do). BudsLink accepts up to 9 and
/// recorded earbuds send 7 (PairFree test vector SM-R170); the names of 5 to 9 are not known, so
/// they stay `Unknown(raw)`.
fn legacy_eq_type(t: u8) -> Field<GalaxyEq> {
    match t {
        0..=4 => Field::Present(GalaxyEq::from_wire(t.saturating_add(1))),
        5..=9 => Field::Present(GalaxyEq::Unknown(t)),
        raw => Field::OutOfRange { raw },
    }
}

/// Touch lock and options of the 2019 Buds, in the payload's two lengths.
///
/// The long form (touch byte 13) is certain from 14 bytes up: both sources read it. Up to 10
/// bytes both read the short form, which needs 13. From 11 to 13 bytes BudsLink reads the short
/// form (`payload.length > 13`) and PairFree the long one (`size + 3 > 13`), so neither is read.
fn legacy_touch(p: &[u8]) -> (Field<bool>, Field<TouchAndHold>) {
    match p.len() {
        0..=10 => (Field::Absent, Field::Absent),
        11..=13 => (Field::NotInLayout, Field::NotInLayout),
        _ => (byte(p, 12).and_then(on_off), byte(p, 13).map(nibbles)),
    }
}

// derived-upstream: galaxyBudsSocket.js :544-562; PairFree `device == "Buds"` branch, 46e760b.
fn legacy(p: &[u8], caps: &GalaxyCaps, base: ExtendedStatus) -> ExtendedStatus {
    let (touch_lock, touch) = legacy_touch(p);
    ExtendedStatus {
        wear: byte(p, 6).and_then(|b| legacy_wear_field(b, base.left, base.right)),
        noise_control: noise_control(p, caps, 7),
        ambient_level: ambient_level(p, caps, 9),
        eq: byte(p, 10).and_then(on_off).and_then(|enabled| {
            if enabled {
                byte(p, 11).and_then(legacy_eq_type)
            } else {
                Field::Present(GalaxyEq::Off)
            }
        }),
        touch_lock,
        touch,
        ..base
    }
}

// ---------------------------------------------------------------------------------------------
// Galaxy Buds+
// ---------------------------------------------------------------------------------------------

// derived-upstream: galaxyBudsSocket.js :564-580; PairFree `device == "BudsPlus"` branch, 46e760b.
fn plus(p: &[u8], caps: &GalaxyCaps, base: ExtendedStatus) -> ExtendedStatus {
    ExtendedStatus {
        wear: byte(p, 6).map(wear_pair),
        case: has(caps.case_battery, byte(p, 7)),
        noise_control: noise_control(p, caps, 8),
        ambient_level: ambient_level(p, caps, 9),
        eq: byte(p, 11).map(GalaxyEq::from_wire),
        touch_lock: byte(p, 12).and_then(on_off),
        touch: byte(p, 13).map(nibbles),
        outside_double_tap: has(caps.double_tap_volume, byte(p, 14).and_then(on_off)),
        sidetone: has(
            caps.ambient_sidetone,
            since(base.revision, 8, byte(p, 19).and_then(on_off)),
        ),
        low_latency: low_latency(p, caps, 10),
        ..base
    }
}

// ---------------------------------------------------------------------------------------------
// Galaxy Buds Live
// ---------------------------------------------------------------------------------------------

// derived-upstream: galaxyBudsSocket.js :582-614 (Live returns at :614-618 after the stereo
// balance, revision 7); PairFree `device == "BudsLive"`, 46e760b. Both read the noise cancelling
// byte at 12 and the balance at 22 (PairFree names that byte hearing_enhancements; see the
// Pro's byte 29).
fn live(p: &[u8], caps: &GalaxyCaps, base: ExtendedStatus) -> ExtendedStatus {
    ExtendedStatus {
        wear: byte(p, 6).map(wear_pair),
        case: has(caps.case_battery, byte(p, 7)),
        eq: byte(p, 9).map(GalaxyEq::from_wire),
        touch_lock: touch_lock(p, caps),
        touch: byte(p, 11).map(nibbles),
        noise_control: noise_control(p, caps, 12),
        stereo_balance: stereo_balance(p, caps, base.revision, 22, 7),
        low_latency: low_latency(p, caps, 8),
        ..base
    }
}

// ---------------------------------------------------------------------------------------------
// Buds Pro, Buds2, Buds2 Pro, Buds FE and later
// ---------------------------------------------------------------------------------------------

/// Where the last fields are, and from which revision: `(byte, first revision)`.
struct Tail {
    stereo: (usize, u8),
    one_earbud: (usize, u8),
    outside_double_tap: (usize, u8),
    sidetone: (usize, u8),
    /// Enabled, volumes (left high nibble, right low), tone.
    custom: [usize; 3],
    custom_from: u8,
}

/// The Buds Pro: `:626-642`; PairFree agrees on every place and revision.
const PRO_TAIL: Tail = Tail {
    stereo: (29, 5),
    one_earbud: (32, 8),
    outside_double_tap: (31, 7),
    sidetone: (36, 9),
    custom: [33, 34, 35],
    custom_from: 8,
};

/// The Buds2: `:644-657`; PairFree agrees (its Samsung app lists the one-earbud switch for
/// revisions 3 and 4 only; no such firmware is known, so the BudsLink gate stands).
const BUDS2_TAIL: Tail = Tail {
    stereo: (25, 0),
    one_earbud: (28, 3),
    outside_double_tap: (32, 5),
    sidetone: (33, 6),
    custom: [29, 30, 31],
    custom_from: 5,
};

/// The Buds2 Pro, Buds FE and later: `:659-684`, the common bytes 25 to 33.
const LATER_TAIL: Tail = Tail {
    stereo: (25, 0),
    one_earbud: (28, 0),
    outside_double_tap: (32, 0),
    sidetone: (33, 0),
    custom: [29, 30, 31],
    custom_from: 0,
};

fn stereo_balance(
    p: &[u8],
    caps: &GalaxyCaps,
    revision: Field<u8>,
    at: usize,
    from: u8,
) -> Field<u8> {
    has(
        caps.stereo_pan,
        since(
            revision,
            from,
            byte(p, at).and_then(|b| at_most(b, STEREO_MAX)),
        ),
    )
}

fn custom_at(p: &[u8], at: [usize; 3], max: u8) -> Field<AmbientCustom> {
    let [enabled_at, volume_at, tone_at] = at;
    byte(p, enabled_at).and_then(on_off).and_then(|enabled| {
        byte(p, volume_at).and_then(|vol| {
            at_most(vol >> 4, max).and_then(|left| {
                at_most(vol & 0x0F, max).and_then(|right| {
                    byte(p, tone_at)
                        .and_then(|tone| at_most(tone, TONE_MAX))
                        .map(|tone| AmbientCustom {
                            enabled,
                            left,
                            right,
                            tone,
                        })
                })
            })
        })
    })
}

/// The touch lock byte (10), read only on a model with the plain lock. The advanced lock packs
/// several settings into that byte; it stays unported.
fn touch_lock(p: &[u8], caps: &GalaxyCaps) -> Field<bool> {
    if uses_advanced_touch(caps) {
        Field::NotInLayout
    } else {
        byte(p, 10).and_then(on_off)
    }
}

fn cycle_from_byte(b: u8) -> NoiseCycle {
    NoiseCycle {
        left: CycleSet::from_bits((b >> 4) & 7),
        right: CycleSet::from_bits(b & 7),
    }
}

/// The newer order of the same byte: right in the low four bits, left in the high four, each a
/// [`CycleSet::from_new_bits`].
fn new_cycle_from_byte(b: u8) -> NoiseCycle {
    NoiseCycle {
        left: CycleSet::from_new_bits(b >> 4),
        right: CycleSet::from_new_bits(b & 0x0F),
    }
}

/// The noise cycle of byte 21, in the order that is settled for the model; else not read.
fn noise_cycle(p: &[u8], model: &GalaxyModel) -> Field<NoiseCycle> {
    if old_cycle_order_agreed(model) {
        byte(p, 21).map(cycle_from_byte)
    } else if new_cycle_order_settled(model.id) {
        byte(p, 21).map(new_cycle_from_byte)
    } else {
        Field::NotInLayout
    }
}

/// Whether byte 21 is in the newer order on this model, by a recording or by every source.
///
/// - Buds4 Pro: BudsLink, GalaxyBudsClient and PairFree agree, and GalaxyBudsClient's recorded
///   state holds 0x9a (`Buds4Pro_rev4.bin`, 9896f5e).
/// - Buds3 Pro: BudsLink and PairFree; two recorded states hold 0x99 and 0xbb (PairFree
///   `data/samsung/reports/SM-R630_*.txt`, 0ebba78), whose bits 3 and 7 the old order does not have.
///   GalaxyBudsClient still reads the old order for it (`ExtendedStatusUpdateDecoder.cs:468-493`).
/// - Buds4: the same three as the Buds4 Pro, PairFree's from Samsung's plugin; no recording.
///
/// Not the Buds3 (BudsLink and GalaxyBudsClient read the old order, PairFree the new) nor the
/// Buds3 FE (GalaxyBudsClient reads the old order, and there is no recording).
fn new_cycle_order_settled(id: GalaxyModelId) -> bool {
    match id {
        GalaxyModelId::Buds3Pro | GalaxyModelId::Buds4 | GalaxyModelId::Buds4Pro => true,
        GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::BudsCore
        // Samsung's app does not say whether the T1 has a cycle for each side.
        | GalaxyModelId::T1 => false,
    }
}

/// Whether the touch-and-hold noise cycle byte (21) is in the order `CycleSet` holds (bit 0 off,
/// 1 ambient, 2 anc; the left side four bits up), and both sources say so for this model.
///
/// BudsLink (`_recvNoiseControlCycle`, `:382-406`) reads the other order, with adaptive among the
/// modes, when the model has adaptive noise control; PairFree (`newCycleLayout`) when the model is
/// a Buds3 or newer by GalaxyBudsClient's order (Buds3 is 9, the Core 8). They agree on the Pro,
/// Buds2, Buds2 Pro and Buds Core (the old order) and on the Buds3 Pro, Buds3 FE, Buds4 and
/// Buds4 Pro (the new order, see [`new_cycle_order_settled`]). They disagree on the Buds3. The Buds FE's BudsLink config says it has the new touch-and-hold
/// (`GalaxyBudsFe.js:27`, with the comment "Is new? Delete this line") although its read code
/// takes the old order, so its own author doubts it (still there in a7fce99). Those are not read.
fn old_cycle_order_agreed(model: &GalaxyModel) -> bool {
    let caps = &model.caps;
    let budslink_old = !caps.adaptive_noise_control && !caps.noise_touch_and_hold_new_version;
    let pairfree_old = match model.id {
        GalaxyModelId::Buds
        | GalaxyModelId::BudsPlus
        | GalaxyModelId::BudsLive
        | GalaxyModelId::BudsPro
        | GalaxyModelId::Buds2
        | GalaxyModelId::Buds2Pro
        | GalaxyModelId::BudsFe
        | GalaxyModelId::BudsCore => true,
        GalaxyModelId::Buds3
        | GalaxyModelId::Buds3Pro
        | GalaxyModelId::Buds3Fe
        | GalaxyModelId::Buds4
        | GalaxyModelId::Buds4Pro
        | GalaxyModelId::T1 => false,
    };
    budslink_old && pairfree_old && caps.noise_control_dual_side
}

/// The layouts that share the middle bytes 6 to 27 (BudsLink `:582-624`), then differ in `tail`.
///
/// `reads_detect_conversations` is false on the Buds2 only (`:618-622`).
fn modern(
    p: &[u8],
    model: &GalaxyModel,
    base: ExtendedStatus,
    tail: &Tail,
    charging: Field<Charging>,
    reads_detect_conversations: bool,
) -> ExtendedStatus {
    let caps = &model.caps;
    let revision = base.revision;
    let detect = reads_detect_conversations && caps.detect_conversations;
    ExtendedStatus {
        wear: byte(p, 6).map(wear_pair),
        case: has(caps.case_battery, byte(p, 7)),
        eq: byte(p, 9).map(GalaxyEq::from_wire),
        touch_lock: touch_lock(p, caps),
        touch: byte(p, 11).map(nibbles),
        noise_control: noise_control(p, caps, 12),
        noise_cycle: noise_cycle(p, model),
        ambient_level: ambient_level(p, caps, 23),
        anc_level: has(
            caps.noise_reduction_adjustments,
            byte(p, 24).and_then(|b| at_most(b, caps.noise_reduction_levels)),
        ),
        detect_conversations: has(detect, byte(p, 26).and_then(on_off)),
        conversation_timeout: has(detect, byte(p, 27).map(ConversationTimeout::from_code)),
        // PairFree names this byte "hearing_enhancements" on the Pro (29), Buds2 and later (25);
        // every recorded earbud sends 16, the middle of 0 to 32, as BudsLink's stereo balance.
        stereo_balance: stereo_balance(p, caps, revision, tail.stereo.0, tail.stereo.1),
        outside_double_tap: has(
            caps.double_tap_volume,
            since(
                revision,
                tail.outside_double_tap.1,
                byte(p, tail.outside_double_tap.0).and_then(on_off),
            ),
        ),
        one_earbud: has(
            caps.noise_controls_with_one_earbud,
            since(
                revision,
                tail.one_earbud.1,
                byte(p, tail.one_earbud.0).and_then(on_off),
            ),
        ),
        ambient_custom: has(
            caps.ambient_customize,
            since(
                revision,
                tail.custom_from,
                custom_at(p, tail.custom, caps.ambient_customize_volume),
            ),
        ),
        sidetone: has(
            caps.ambient_sidetone,
            since(
                revision,
                tail.sidetone.1,
                byte(p, tail.sidetone.0).and_then(on_off),
            ),
        ),
        low_latency: low_latency(p, caps, 8),
        charging,
        ..base
    }
}

// ---------------------------------------------------------------------------------------------
// 0x60
// ---------------------------------------------------------------------------------------------

/// The 0x60 push of `model`: batteries (bytes 1, 2), wear (5), case battery (6, where the model
/// has one) and charging (7, where the model has `charging_state`).
///
/// # Errors
/// [`MessageError::TooShort`] when a byte the model has is missing. A legacy wear byte other than 0,
/// 1, 16 or 17 is no error: the wear is [`Field::OutOfRange`], so no older one stays in its place.
// derived-upstream: galaxyBudsSocket.js _parseStatusUpdate :492-510; PairFree `basicStatus`
// (SamsungSession.kt), 46e760b. PairFree does not read the legacy wear byte there; BudsLink does,
// with the same meaning as in 0x61.
pub(super) fn status_update(
    frame: &Frame,
    model: &GalaxyModel,
) -> Result<StatusUpdate, MessageError> {
    let caps = &model.caps;
    let left = require(frame, 1)?;
    let right = require(frame, 2)?;
    let wear_byte = require(frame, 5)?;
    let wear = match model.layout {
        Layout::Legacy => legacy_wear_field(wear_byte, Field::Present(left), Field::Present(right)),
        Layout::Plus
        | Layout::Live
        | Layout::Pro
        | Layout::Buds2
        | Layout::Buds2Pro
        | Layout::Fe
        | Layout::Later => Field::Present(wear_pair(wear_byte)),
    };
    let case = if caps.case_battery {
        Some(require(frame, 6)?)
    } else {
        None
    };
    let charging = if caps.charging_state {
        // A shorter push still has its batteries and wear: no charging byte is "not known".
        frame.payload.get(7).copied().map(Charging::from_byte)
    } else {
        None
    };
    Ok(StatusUpdate {
        left,
        right,
        wear,
        case,
        charging,
    })
}
