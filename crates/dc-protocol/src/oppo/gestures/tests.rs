//! Tests of the OPPO-family gesture data and table reading.

use super::*;
use crate::oppo::models::{all_models, model_by_product_id};

/// Each model's `gestures` entry as the source writes it, typed out (one key each): `code:options`,
/// or a code alone where the entry has no options; then the entry's hold mask, `bothHold` and
/// `oldTrackBytes` flags. The rows are derived from these by the rule in `table.rs`, worked here
/// independently.
const SOURCE: [(u32, &str, &str); 104] = [
    // PN-OPPO-258
    (0x05_1014, "1:4 2:64 3:32 4:1", ""),
    // PN-OPPO-259
    (0x06_0410, "2:7 7 8", ""),
    // PN-OPPO-260
    (0x06_0414, "2:101", "oldTrackBytes"),
    // PN-OPPO-261
    (0x06_0814, "2:101", "oldTrackBytes"),
    // PN-OPPO-262
    (0x06_0C10, "2:743 3:513", ""),
    // PN-OPPO-263
    (0x06_0C14, "3:33 11:128 14 15", ""),
    // PN-OPPO-264
    (0x06_1012, "2:637 3:637 4:637", "bothHold"),
    // PN-OPPO-265
    (0x06_1014, "1:612 2:613 3:613 11:128 6:4608", ""),
    // PN-OPPO-266
    (0x06_1410, "2:612 3:515 5:3584 11:128 6:4608", ""),
    // PN-OPPO-267
    (0x06_1414, "1:516 2:613 3:609 6:4608", ""),
    // PN-OPPO-268
    (0x06_1810, "2:615 3:8705 4:536 13", ""),
    // PN-OPPO-269
    (0x06_1814, "1:516 2:613 3:609 6:4608", ""),
    // PN-OPPO-270
    (0x06_1C10, "2:615 3:8705 4:536 13", ""),
    // PN-OPPO-271
    (0x06_1C12, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-272
    (0x06_1C14, "1:516 2:8805 3:8801", ""),
    // PN-OPPO-273
    (0x06_2010, "1:516 2:612 3:8707 11 5:3584", ""),
    // PN-OPPO-274
    (0x06_2012, "2:581 3:12921 11", "holdMask 8833"),
    // PN-OPPO-275
    (0x06_2014, "16:516 17:8805 18:8801 20", ""),
    // PN-OPPO-276
    (0x06_2410, "1:516 2:612 3:8705 4:536 12", ""),
    // PN-OPPO-277
    (0x06_2412, "2:581 3:12921 11", "holdMask 8833"),
    // PN-OPPO-278
    (0x06_2414, "1:516 2:8805 3:8801 11 6:4608", ""),
    // PN-OPPO-279
    (0x06_2810, "1:516 2:612 3:8705 4:536 12", ""),
    // PN-OPPO-280
    (0x06_2812, "2:637 3:637 4:637", "bothHold"),
    // PN-OPPO-281
    (0x06_2814, "1:516 2:8805 3:8801 11 6:4608", ""),
    // PN-OPPO-282
    (0x06_2C14, "1:516 2:8805 3:8801 6:4608", ""),
    // PN-OPPO-283
    (0x06_3010, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-284
    (0x06_3012, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-285
    (0x06_3014, "16:516 17:8805 18:8801 20", ""),
    // PN-OPPO-286
    (0x06_3410, "2:612 3:8707 4:536", ""),
    // PN-OPPO-287
    (0x06_3412, "2:581 3:12921 11", "holdMask 8833"),
    // PN-OPPO-288
    (0x06_3414, "16:516 17:8805 18:8801 20", ""),
    // PN-OPPO-289
    (0x06_3810, "1:516 2:33380 3:41475 6:4632 11", ""),
    // PN-OPPO-290
    (0x06_3812, "2:581 3:12921 11", "holdMask 8833"),
    // PN-OPPO-291
    (0x06_3C10, "16:612 17:615 18:615 5:3584 20", ""),
    // PN-OPPO-292
    (0x06_3C12, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-293
    (0x06_3C14, "1:516 2:8805 3:8801 27 5:3584", ""),
    // PN-OPPO-294
    (0x06_4010, "1:516 2:612 3:8707 11 5:3584", ""),
    // PN-OPPO-295
    (0x06_4012, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-296
    (0x06_4014, "16:516 17:8807 18:3220067 5:3584 20", ""),
    // PN-OPPO-297
    (0x06_4410, "1:516 2:8805 3:8801 4:536", ""),
    // PN-OPPO-298
    (0x06_4412, "2:637 3:637 4:637", "bothHold"),
    // PN-OPPO-299
    (0x06_4414, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-300
    (0x06_4810, "1:516 2:8805 3:8801 4:536", ""),
    // PN-OPPO-301
    (0x06_4812, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-302
    (0x06_4814, "1:516 2:8805 3:8801 6:4608", ""),
    // PN-OPPO-303
    (0x06_4C10, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-304
    (0x06_4C12, "2:581 3:8801 11", "holdMask 8833"),
    // PN-OPPO-305
    (0x06_4C14, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-306
    (0x06_5010, "1:516 2:612 3:8707 6:4632 11", ""),
    // PN-OPPO-307
    (0x06_5014, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-308
    (0x06_5052, "2:637 3:637 4:637", "bothHold"),
    // PN-OPPO-309
    (0x06_5414, "1:516 2:8807 3:3154531 27 5:3584", ""),
    // PN-OPPO-310
    (0x06_5452, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-311
    (0x06_5810, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-312
    (0x06_5852, "2:637 3:8829 11", "holdMask 8833 bothHold"),
    // PN-OPPO-313
    (0x06_5854, "1:516 2:8805 3:3154529 6:536", ""),
    // PN-OPPO-314
    (0x06_5C10, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-315
    (0x06_5C12, "2:581 3:8825", ""),
    // PN-OPPO-316
    (0x06_5C14, "2:8805 3:3154553 4:536", ""),
    // PN-OPPO-317
    (0x06_6010, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-318
    (0x06_6012, "2:581 3:8825", ""),
    // PN-OPPO-319
    (0x06_6054, "1:516 2:8805 3:3154529 6:536", ""),
    // PN-OPPO-320
    (
        0x06_6414,
        "1:516 2:8805 3:3154529 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-321
    (0x06_6452, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-322
    (0x06_6810, "1:516 2:8805 3:8801 27 5:3584", ""),
    // PN-OPPO-323
    (0x06_6812, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-324
    (
        0x06_6814,
        "1:516 2:8805 3:3154529 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-325
    (0x06_6C10, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-326
    (0x06_6C12, "2:581 3:8801 11", "holdMask 8833"),
    // PN-OPPO-327
    (0x06_7010, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-328
    (
        0x06_7014,
        "1:516 2:8805 3:1057377 6:536 11",
        "holdMask 8833",
    ),
    // PN-OPPO-329
    (0x06_7052, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-330
    (0x06_7410, "16:516 17:8807 18:3220067 5:3584 20", ""),
    // PN-OPPO-331
    (
        0x06_7414,
        "1:516 2:8807 3:3154531 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-332
    (0x06_7452, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-333
    (0x06_7810, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-334
    (
        0x06_7814,
        "16:16777732 17:8397413 18:42017377 5:3584 20",
        "holdMask 8397441",
    ),
    // PN-OPPO-335
    (0x06_7852, "2:581 3:8825 11", "holdMask 8833"),
    // PN-OPPO-336
    (0x06_7C10, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-337
    (0x06_8010, "1:516 2:8805 3:8801 6:4608", ""),
    // PN-OPPO-338
    (0x06_8410, "1:516 2:8807 3:8803 4:536", ""),
    // PN-OPPO-339
    (0x06_8810, "1:516 2:8805 3:8801 4:536", ""),
    // PN-OPPO-340
    (0x06_8C10, "1:516 2:8807 3:3154531 27 5:3584", ""),
    // PN-OPPO-341
    (0x06_9010, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-342
    (0x06_9850, "1:516 2:8805 3:8801 6:536", ""),
    // PN-OPPO-343
    (0x06_9C10, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-344
    (0x06_A010, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-345
    (0x06_A450, "1:516 2:8805 3:3154529 6:536", ""),
    // PN-OPPO-346
    (0x06_A850, "1:516 2:8805 3:8801 6:536", ""),
    // PN-OPPO-347
    (0x06_AC50, "1:516 2:8805 3:8801 6:536", ""),
    // PN-OPPO-348
    (0x06_B050, "1:516 2:8805 3:3154529 6:536", ""),
    // PN-OPPO-349
    (0x06_B450, "1:516 2:8805 3:3154529 6:536", ""),
    // PN-OPPO-350
    (0x06_B810, "2:8807 3:3154555 4:536", ""),
    // PN-OPPO-351
    (0x06_BC10, "1:516 2:8807 3:3154531 27 5:3584", ""),
    // PN-OPPO-352
    (0x06_C010, "1:516 2:8807 3:3154531 27 5:3584", ""),
    // PN-OPPO-353
    (
        0x06_C410,
        "1:516 2:8807 3:3154531 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-354
    (
        0x06_C810,
        "1:516 2:8807 3:3154531 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-355
    (
        0x06_D810,
        "1:516 2:8807 3:1057379 6:536 11",
        "holdMask 8833",
    ),
    // PN-OPPO-356
    (0x06_E010, "2:8807 3:1057403 5:1536", ""),
    // PN-OPPO-357
    (0x06_E410, "2:8397413 3:8397433 5:1536", ""),
    // PN-OPPO-358
    (
        0x06_E810,
        "1:516 2:8807 3:3154531 5:3584 11",
        "holdMask 8833",
    ),
    // PN-OPPO-359
    (
        0x06_EC10,
        "16:16777732 17:8397413 18:42017377 5:3584 20",
        "holdMask 8397441",
    ),
    // PN-OPPO-360
    (0x06_F010, "1:516 2:8807 3:8803 6:536 11", ""),
    // PN-OPPO-361
    (0x06_F450, "1:516 2:8805 3:8801 6:536", ""),
];

/// The row the rule of `table.rs` makes of a source entry.
fn row_of(product_id: u32, entry: &str, flags: &str) -> GestureRow {
    let mut codes: Vec<(u32, u32)> = Vec::new();
    for token in entry.split(' ') {
        let mut parts = token.split(':');
        let code: u32 = parts.next().unwrap().parse().unwrap();
        let options: u32 = parts.next().map_or(0, |o| o.parse().unwrap());
        codes.push((code, options));
    }
    let mask = |a: u32, b: u32| {
        codes
            .iter()
            .find(|(c, _)| *c == a || *c == b)
            .map_or(0, |(_, o)| *o)
    };
    let hold_mask: u32 = flags
        .split(' ')
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[0] == "holdMask")
        .map_or(0, |w| w[1].parse().unwrap());
    let cycle = codes.iter().any(|(c, _)| [11, 20, 27].contains(c));
    let four = codes.iter().find(|(c, _)| *c == 4).map(|(_, o)| *o);
    let hold = match (cycle, hold_mask, four, flags.contains("bothHold")) {
        (true, m, _, _) if m != 0 => Hold::PerBud(m),
        (_, _, Some(_), true) => Hold::BothBuds,
        (_, _, Some(o), false) => Hold::Options(o),
        (true, _, None, _) => Hold::NoiseCycle,
        _ => Hold::None,
    };
    GestureRow {
        product_id,
        single: mask(1, 16),
        double: mask(2, 17),
        triple: mask(3, 18),
        hold,
    }
}

#[test]
fn rows_match_the_source() {
    // One row is from public sources (`the_t100s_row_is_from_public_sources`).
    let from_source = || table::GESTURE_ROWS.iter().filter(|r| r.product_id != T100);
    assert_eq!(from_source().count(), SOURCE.len());
    for (row, (id, entry, flags)) in from_source().zip(SOURCE) {
        assert_eq!(*row, row_of(id, entry, flags), "{id:06x}");
        let model = model_by_product_id(id).unwrap();
        assert_eq!(model.gestures(), Some(row));
        assert!(!model.gestures_not_ported());
        assert_eq!(model.old_track_bytes(), flags.contains("oldTrackBytes"));
    }
    let mut ids: Vec<u32> = table::GESTURE_ROWS.iter().map(|r| r.product_id).collect();
    ids.dedup();
    assert_eq!(ids.len(), SOURCE.len() + 1);
}

/// The realme Buds T100 (its second id, `061412`, is the row's).
const T100: u32 = 0x06_0020;

// derived-upstream: Omega-Destroyer/PairFree 629c134, `data/oneplus/realme.json` L11959-L12199: `double`
// and `triple` of each bud play/pause, next, previous, volume up, volume down, assistant and none, and one
// `hold` for both buds. Gadgetbridge's `RealmeBudsT100Coordinator` (Galaxy1108/gadgetbridge-webhook
// 05de261, L49-L72) lists the same seven for the two taps.
#[test]
fn the_t100s_row_is_from_public_sources() {
    let row = model_by_product_id(0x06_1412).unwrap().gestures().unwrap();
    assert_eq!(row.product_id, T100);
    for gesture in [Gesture::DoubleTap, Gesture::TripleTap] {
        let mut offered: Vec<u8> = row
            .offered(gesture)
            .into_iter()
            .map(|a| a.byte(false))
            .collect();
        offered.sort_unstable();
        assert_eq!(offered, [0, 1, 3, 5, 6, 11, 12]);
    }
    assert!(!row.has(Gesture::SingleTap) && !row.has(Gesture::LongPress));
}

// derived-private: PN-OPPO-248, PN-OPPO-251, PN-OPPO-362 to PN-OPPO-367: the one-button neckbands and the Buds Air
// Pro are models of the table with no gesture row.
#[test]
fn rows_not_ported_are_models_without_a_row() {
    for id in NOT_PORTED {
        let model = model_by_product_id(id).unwrap();
        assert!(model.gestures_not_ported() && model.gestures().is_none());
    }
    let without = all_models().filter(|m| m.gestures().is_none()).count();
    assert_eq!(without, all_models().count() - SOURCE.len() - 1);
}

// derived-private: PN-OPPO-250 (the mask bits and their order), PN-OPPO-293 (OnePlus Buds 3: single
// 516, double 8805, triple 8801, hold 27).
#[test]
fn a_tap_offers_the_functions_of_its_mask_in_order() {
    let buds3 = model_by_product_id(0x06_3C14).unwrap().gestures().unwrap();
    assert_eq!(
        buds3.offered(Gesture::SingleTap),
        [GestureAction::None, GestureAction::PlayPause]
    );
    assert_eq!(
        buds3.offered(Gesture::DoubleTap),
        [
            GestureAction::None,
            GestureAction::PlayPause,
            GestureAction::PreviousTrack,
            GestureAction::NextTrack,
            GestureAction::VoiceAssistant,
            GestureAction::GameMode,
        ]
    );
    // 8801 = 8192 + 512 + 64 + 32 + 1: no play/pause.
    assert_eq!(
        buds3.offered(Gesture::TripleTap),
        [
            GestureAction::None,
            GestureAction::PreviousTrack,
            GestureAction::NextTrack,
            GestureAction::VoiceAssistant,
            GestureAction::GameMode,
        ]
    );
    // Hold 27 cycles noise control: shown, nothing to pick.
    assert!(buds3.has(Gesture::LongPress) && buds3.offered(Gesture::LongPress).is_empty());
}

// derived-private: PN-OPPO-251 (a per-bud hold's choices 512, 128, 1, 8192), the realme Buds Air7
// Pro row (PN-OPPO-304: hold mask 8833 = 8192 + 512 + 128 + 1), the Buds T110 (PN-OPPO-280:
// `bothHold`, one hold for both buds, not one of ours) and the Enco Buds2 (PN-OPPO-300).
#[test]
fn holds_follow_their_kind() {
    let row = |id| model_by_product_id(id).unwrap().gestures().unwrap();
    assert_eq!(row(0x06_4C12).hold, Hold::PerBud(8833));
    assert_eq!(
        row(0x06_4C12).offered(Gesture::LongPress),
        [
            GestureAction::None,
            GestureAction::NoiseControlCycle,
            GestureAction::VoiceAssistant,
            GestureAction::GameMode,
        ]
    );
    let t110 = row(0x06_2812);
    assert_eq!(t110.hold, Hold::BothBuds);
    assert!(!t110.has(Gesture::LongPress) && t110.offered(Gesture::LongPress).is_empty());
    assert!(!t110.has(Gesture::SingleTap) && t110.has(Gesture::DoubleTap));
    // OPPO Enco Buds2: hold 4 with options 536 = 512 + 16 + 8.
    assert_eq!(
        row(0x06_4810).offered(Gesture::LongPress),
        [
            GestureAction::None,
            GestureAction::VolumeUp,
            GestureAction::VolumeDown
        ]
    );
}

// derived-private: PN-OPPO-249 (the function bytes; the OnePlus Buds and Buds Z's previous and next
// are `04` and `05`; elsewhere `04` has no known name).
#[test]
fn function_bytes_both_ways() {
    let named = [
        (GestureAction::None, 0x00),
        (GestureAction::PlayPause, 0x01),
        (GestureAction::VoiceAssistant, 0x03),
        (GestureAction::PreviousTrack, 0x05),
        (GestureAction::NextTrack, 0x06),
        (GestureAction::NoiseControlCycle, 0x08),
        (GestureAction::VolumeUp, 0x0B),
        (GestureAction::VolumeDown, 0x0C),
        (GestureAction::GameMode, 0x11),
    ];
    for (action, byte) in named {
        assert_eq!(action.byte(false), byte);
        assert_eq!(GestureAction::from_byte(byte, false), action);
    }
    assert_eq!(
        GestureAction::from_byte(0x04, false),
        GestureAction::Unknown(0x04)
    );
    // `0D` is disputed (BudsLink gives switch device as `0A`; hakimifr/realme-buds
    // docs/PROTOCOL.md:186, b8122f9, marks `0D` "guess"), so it has no name and shows its byte.
    assert_eq!(
        GestureAction::from_byte(0x0D, false),
        GestureAction::Unknown(0x0D)
    );
    assert_eq!(GestureAction::Unknown(0x0D).name(), "function 0x0d");
    assert_eq!(
        GestureAction::from_byte(0x19, false),
        GestureAction::Unknown(0x19)
    );
    assert_eq!(GestureAction::Unknown(0x19).byte(false), 0x19);
    assert_eq!(GestureAction::PreviousTrack.byte(true), 0x04);
    assert_eq!(GestureAction::NextTrack.byte(true), 0x05);
    assert_eq!(
        GestureAction::from_byte(0x05, true),
        GestureAction::NextTrack
    );
    assert_eq!(
        GestureAction::from_byte(0x06, true),
        GestureAction::Unknown(0x06)
    );
    let buds = model_by_product_id(0x06_0414).unwrap();
    assert!(buds.old_track_bytes() && model_by_product_id(0x06_0814).unwrap().old_track_bytes());
}

fn entries(bytes: &[u8]) -> Vec<GestureEntry> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[dev, button, act, function]| GestureEntry {
            dev: *dev,
            button: *button,
            act: *act,
            function: *function,
        })
        .collect()
}

// derived-private: PN-OPPO-248: the captured Buds 4 table, left button `01` `01:00 02:11 03:00 04:08
// 06:00 05:07`, left on-call `06` `02:00 03:00 06:00`, right `01` `01:00 02:00 03:00 04:08 06:00
// 05:07`.
const BUDS4_TABLE: [u8; 60] = [
    0x01, 0x01, 0x01, 0x00, 0x01, 0x01, 0x02, 0x11, 0x01, 0x01, 0x03, 0x00, 0x01, 0x01, 0x04, 0x08,
    0x01, 0x01, 0x06, 0x00, 0x01, 0x01, 0x05, 0x07, 0x01, 0x06, 0x02, 0x00, 0x01, 0x06, 0x03, 0x00,
    0x01, 0x06, 0x06, 0x00, 0x02, 0x01, 0x01, 0x00, 0x02, 0x01, 0x02, 0x00, 0x02, 0x01, 0x03, 0x00,
    0x02, 0x01, 0x04, 0x08, 0x02, 0x01, 0x06, 0x00, 0x02, 0x01, 0x05, 0x07,
];

#[test]
fn a_gesture_is_what_its_entries_say() {
    let table = entries(&BUDS4_TABLE);
    assert_eq!(
        value_in(&table, Side::Left, Gesture::DoubleTap),
        TableValue::One(0x11)
    );
    assert_eq!(
        value_in(&table, Side::Right, Gesture::LongPress),
        TableValue::One(0x08)
    );
    // The on-call group's double tap (`06`) is not the gesture's.
    assert_eq!(
        value_in(&table, Side::Right, Gesture::DoubleTap),
        TableValue::One(0x00)
    );
    assert_eq!(
        buttons_of(&table, Side::Left, Gesture::DoubleTap),
        Some(0b10)
    );
    // Local design: entries of one gesture on two buttons that disagree are no value; one missing
    // is not reported; a button outside 1 to 5 is not written.
    let split = entries(&[0x02, 0x02, 0x02, 0x05, 0x02, 0x03, 0x02, 0x00]);
    assert_eq!(
        value_in(&split, Side::Right, Gesture::DoubleTap),
        TableValue::Disagree
    );
    assert_eq!(
        buttons_of(&split, Side::Right, Gesture::DoubleTap),
        Some(0b1100)
    );
    assert_eq!(
        value_in(&split, Side::Left, Gesture::DoubleTap),
        TableValue::Missing
    );
    assert_eq!(buttons_of(&split, Side::Left, Gesture::DoubleTap), None);
    let odd = entries(&[0x01, 0x07, 0x02, 0x00]);
    assert_eq!(buttons_of(&odd, Side::Left, Gesture::DoubleTap), None);
}
