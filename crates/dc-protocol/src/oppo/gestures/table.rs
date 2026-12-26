// Facts (each model's gesture menus) from a private source, cited by key as
// `derived-private: PN-OPPO-<n>`; no code copied.

//! Each model's gestures, as data (rule A10): the options masks of its single, double and triple
//! tap, and its hold, from the source's model list (PN-OPPO-250, PN-OPPO-251). A source entry of
//! gesture 16, 17 or 18 is the single, double or triple tap; 11, 20 or 27 a hold that cycles noise
//! control, or each bud's hold where the entry has a hold mask; 4 a hold with options, or the hold
//! for both buds where the entry says so. The slide, the long hold and the on-call rows are left
//! out, and so are the rows that list none of these (the Enco M33 and the `OnePlus`
//! `BulletsWireless` Z2 ANC list only gestures 25 and 26). One row is from public sources, named at
//! it.

use super::{GestureRow, Hold};

const fn row(product_id: u32, single: u32, double: u32, triple: u32, hold: Hold) -> GestureRow {
    GestureRow {
        product_id,
        single,
        double,
        triple,
        hold,
    }
}

/// Every model with gestures of ours, in product id order.
pub(super) static GESTURE_ROWS: [GestureRow; 105] = [
    // PN-OPPO-258: OnePlus Bullets Wireless Z3.
    row(0x05_1014, 4, 64, 32, Hold::Options(1)),
    // realme Buds T100. derived-upstream: `Omega-Destroyer/PairFree` 629c134 `data/oneplus/realme.json`
    // L11959-L12199 (`double` and `triple` 1 6 5 11 12 3 0, and one `hold` for both buds) and Gadgetbridge
    // (`guard::TWO_SOURCES`).
    row(0x06_0020, 0, 637, 637, Hold::BothBuds),
    // PN-OPPO-259: OPPO Enco Free.
    row(0x06_0410, 0, 7, 0, Hold::None),
    // PN-OPPO-260: OnePlus Buds.
    row(0x06_0414, 0, 101, 0, Hold::None),
    // PN-OPPO-261: OnePlus Buds Z.
    row(0x06_0814, 0, 101, 0, Hold::None),
    // PN-OPPO-262: OPPO Enco W51.
    row(0x06_0C10, 0, 743, 513, Hold::None),
    // PN-OPPO-263: OnePlus Buds Pro.
    row(0x06_0C14, 0, 0, 33, Hold::NoiseCycle),
    // PN-OPPO-264: realme Buds Air 3S.
    row(0x06_1012, 0, 637, 637, Hold::BothBuds),
    // PN-OPPO-265: OnePlus Buds Z2.
    row(0x06_1014, 612, 613, 613, Hold::NoiseCycle),
    // PN-OPPO-266: OPPO Enco X.
    row(0x06_1410, 0, 612, 515, Hold::NoiseCycle),
    // PN-OPPO-267: OnePlus Nord Buds.
    row(0x06_1414, 516, 613, 609, Hold::None),
    // PN-OPPO-268: OPPO Enco Air.
    row(0x06_1810, 0, 615, 8705, Hold::Options(536)),
    // PN-OPPO-269: OnePlus Buds N.
    row(0x06_1814, 516, 613, 609, Hold::None),
    // PN-OPPO-270: OPPO Enco Play.
    row(0x06_1C10, 0, 615, 8705, Hold::Options(536)),
    // PN-OPPO-271: realme Buds Air 5 Pro.
    row(0x06_1C12, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-272: OnePlus Nord Buds CE.
    row(0x06_1C14, 516, 8805, 8801, Hold::None),
    // PN-OPPO-273: OPPO Enco Free2.
    row(0x06_2010, 516, 612, 8707, Hold::NoiseCycle),
    // PN-OPPO-274: realme Buds Air 5.
    row(0x06_2012, 0, 581, 12921, Hold::PerBud(8833)),
    // PN-OPPO-275: OnePlus Buds Pro 2.
    row(0x06_2014, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-276: OPPO Enco Buds.
    row(0x06_2410, 516, 612, 8705, Hold::Options(536)),
    // PN-OPPO-277: realme Buds T300.
    row(0x06_2412, 0, 581, 12921, Hold::PerBud(8833)),
    // PN-OPPO-278: OnePlus Nord Buds 2.
    row(0x06_2414, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-279: OPPO Enco Air Lite.
    row(0x06_2810, 516, 612, 8705, Hold::Options(536)),
    // PN-OPPO-280: realme Buds T110.
    row(0x06_2812, 0, 637, 637, Hold::BothBuds),
    // PN-OPPO-281: OnePlus Buds Ace.
    row(0x06_2814, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-282: OnePlus Nord Buds 2r.
    row(0x06_2C14, 516, 8805, 8801, Hold::None),
    // PN-OPPO-283: OPPO Enco R.
    row(0x06_3010, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-284: realme Buds Air6 Pro.
    row(0x06_3012, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-285: OnePlus Buds Pro 2（轻享版）.
    row(0x06_3014, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-286: OPPO Enco Air2.
    row(0x06_3410, 0, 612, 8707, Hold::Options(536)),
    // PN-OPPO-287: realme Buds Air6.
    row(0x06_3412, 0, 581, 12921, Hold::PerBud(8833)),
    // PN-OPPO-288: OnePlus Buds Pro 2R.
    row(0x06_3414, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-289: OPPO Enco Air2 Pro.
    row(0x06_3810, 516, 33380, 41475, Hold::NoiseCycle),
    // PN-OPPO-290: realme Buds N1 Pro.
    row(0x06_3812, 0, 581, 12921, Hold::PerBud(8833)),
    // PN-OPPO-291: OPPO Enco X2.
    row(0x06_3C10, 612, 615, 615, Hold::NoiseCycle),
    // PN-OPPO-292: realme Buds T310.
    row(0x06_3C12, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-293: OnePlus Buds 3.
    row(0x06_3C14, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-294: OPPO Enco Free2i.
    row(0x06_4010, 516, 612, 8707, Hold::NoiseCycle),
    // PN-OPPO-295: realme Buds N1.
    row(0x06_4012, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-296: OnePlus Buds Pro 3.
    row(0x06_4014, 516, 8807, 3_220_067, Hold::NoiseCycle),
    // PN-OPPO-297: OPPO Enco Air2i.
    row(0x06_4410, 516, 8805, 8801, Hold::Options(536)),
    // PN-OPPO-298: realme Buds T01.
    row(0x06_4412, 0, 637, 637, Hold::BothBuds),
    // PN-OPPO-299: OnePlus Nord Buds 3 Pro.
    row(0x06_4414, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-300: OPPO Enco Buds2.
    row(0x06_4810, 516, 8805, 8801, Hold::Options(536)),
    // PN-OPPO-301: realme Buds Air7.
    row(0x06_4812, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-302: OnePlus Buds V.
    row(0x06_4814, 516, 8805, 8801, Hold::None),
    // PN-OPPO-303: OPPO Enco Air3.
    row(0x06_4C10, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-304: realme Buds Air7 Pro.
    row(0x06_4C12, 0, 581, 8801, Hold::PerBud(8833)),
    // PN-OPPO-305: OnePlus Buds Ace 2.
    row(0x06_4C14, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-306: OPPO Enco R Pro.
    row(0x06_5010, 516, 612, 8707, Hold::NoiseCycle),
    // PN-OPPO-307: OnePlus Nord Buds 3.
    row(0x06_5014, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-308: realme Buds T200 Lite.
    row(0x06_5052, 0, 637, 637, Hold::BothBuds),
    // PN-OPPO-309: OnePlus Buds 4.
    row(0x06_5414, 516, 8807, 3_154_531, Hold::NoiseCycle),
    // PN-OPPO-310: realme Buds T200.
    row(0x06_5452, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-311: OPPO Enco R2.
    row(0x06_5810, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-312: realme Buds T200x.
    row(0x06_5852, 0, 637, 8829, Hold::PerBud(8833)),
    // PN-OPPO-313: OnePlus Nord Buds 3r.
    row(0x06_5854, 516, 8805, 3_154_529, Hold::None),
    // PN-OPPO-314: OPPO Enco Air3 Pro.
    row(0x06_5C10, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-315: realme Buds Clip.
    row(0x06_5C12, 0, 581, 8825, Hold::None),
    // PN-OPPO-316: OnePlus Open Buds.
    row(0x06_5C14, 0, 8805, 3_154_553, Hold::Options(536)),
    // PN-OPPO-317: OPPO Enco Free3.
    row(0x06_6010, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-318: realme TechLife Buds.
    row(0x06_6012, 0, 581, 8825, Hold::None),
    // PN-OPPO-319: OnePlus Buds 3V.
    row(0x06_6054, 516, 8805, 3_154_529, Hold::None),
    // PN-OPPO-320: OnePlus Buds Ace 3.
    row(0x06_6414, 516, 8805, 3_154_529, Hold::PerBud(8833)),
    // PN-OPPO-321: realme Buds T500 Pro.
    row(0x06_6452, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-322: OPPO Enco X3i.
    row(0x06_6810, 516, 8805, 8801, Hold::NoiseCycle),
    // PN-OPPO-323: realme Buds Air8.
    row(0x06_6812, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-324: OnePlus Nord Buds 4 Pro.
    row(0x06_6814, 516, 8805, 3_154_529, Hold::PerBud(8833)),
    // PN-OPPO-325: OPPO Enco Air2（新声版）.
    row(0x06_6C10, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-326: realme Buds Air8 Pro.
    row(0x06_6C12, 0, 581, 8801, Hold::PerBud(8833)),
    // PN-OPPO-327: OPPO Enco Air3i.
    row(0x06_7010, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-328: OnePlus Nord Buds 4.
    row(0x06_7014, 516, 8805, 1_057_377, Hold::PerBud(8833)),
    // PN-OPPO-329: realme Buds T500.
    row(0x06_7052, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-330: OPPO Enco X3.
    row(0x06_7410, 516, 8807, 3_220_067, Hold::NoiseCycle),
    // PN-OPPO-331: OnePlus Flow Buds.
    row(0x06_7414, 516, 8807, 3_154_531, Hold::PerBud(8833)),
    // PN-OPPO-332: realme Buds T500 Pro Harry Potter Edition.
    row(0x06_7452, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-333: OPPO Enco Air3s.
    row(0x06_7810, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-334: OnePlus Buds Pro 4.
    row(
        0x06_7814,
        16_777_732,
        8_397_413,
        42_017_377,
        Hold::PerBud(8_397_441),
    ),
    // PN-OPPO-335: realme TechLife Buds T500 Pro.
    row(0x06_7852, 0, 581, 8825, Hold::PerBud(8833)),
    // PN-OPPO-336: OPPO Enco Air4 Pro.
    row(0x06_7C10, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-337: OPPO Enco Buds2 Pro.
    row(0x06_8010, 516, 8805, 8801, Hold::None),
    // PN-OPPO-338: OPPO Enco R3.
    row(0x06_8410, 516, 8807, 8803, Hold::Options(536)),
    // PN-OPPO-339: OPPO Enco Air 3i.
    row(0x06_8810, 516, 8805, 8801, Hold::Options(536)),
    // PN-OPPO-340: OPPO Enco Free4.
    row(0x06_8C10, 516, 8807, 3_154_531, Hold::NoiseCycle),
    // PN-OPPO-341: OPPO Enco Air4.
    row(0x06_9010, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-342: OPPO Enco Air4i.
    row(0x06_9850, 516, 8805, 8801, Hold::None),
    // PN-OPPO-343: OPPO Enco R3 Pro.
    row(0x06_9C10, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-344: OPPO Enco Buds3 Pro+.
    row(0x06_A010, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-345: OPPO Enco Buds3.
    row(0x06_A450, 516, 8805, 3_154_529, Hold::None),
    // PN-OPPO-346: OPPO Enco Buds3 Pro.
    row(0x06_A850, 516, 8805, 8801, Hold::None),
    // PN-OPPO-347: OPPO Enco R4.
    row(0x06_AC50, 516, 8805, 8801, Hold::None),
    // PN-OPPO-348: OPPO Enco Air4（新声版）.
    row(0x06_B050, 516, 8805, 3_154_529, Hold::None),
    // PN-OPPO-349: OPPO Enco R5.
    row(0x06_B450, 516, 8805, 3_154_529, Hold::None),
    // PN-OPPO-350: OPPO Enco Clip.
    row(0x06_B810, 0, 8807, 3_154_555, Hold::Options(536)),
    // PN-OPPO-351: OPPO Enco X3s.
    row(0x06_BC10, 516, 8807, 3_154_531, Hold::NoiseCycle),
    // PN-OPPO-352: OPPO Enco Free4 Dynaudio.
    row(0x06_C010, 516, 8807, 3_154_531, Hold::NoiseCycle),
    // PN-OPPO-353: OPPO Enco Air5 Pro.
    row(0x06_C410, 516, 8807, 3_154_531, Hold::PerBud(8833)),
    // PN-OPPO-354: OPPO Enco Air5s.
    row(0x06_C810, 516, 8807, 3_154_531, Hold::PerBud(8833)),
    // PN-OPPO-355: OPPO Enco Air5.
    row(0x06_D810, 516, 8807, 1_057_379, Hold::PerBud(8833)),
    // PN-OPPO-356: OPPO Enco Clip2.
    row(0x06_E010, 0, 8807, 1_057_403, Hold::None),
    // PN-OPPO-357: OnePlus Buds Clip.
    row(0x06_E410, 0, 8_397_413, 8_397_433, Hold::None),
    // PN-OPPO-358: OPPO Enco Air5s（星光版）.
    row(0x06_E810, 516, 8807, 3_154_531, Hold::PerBud(8833)),
    // PN-OPPO-359: OPPO Enco X4.
    row(
        0x06_EC10,
        16_777_732,
        8_397_413,
        42_017_377,
        Hold::PerBud(8_397_441),
    ),
    // PN-OPPO-360: OPPO Enco Air4s.
    row(0x06_F010, 516, 8807, 8803, Hold::NoiseCycle),
    // PN-OPPO-361: OPPO Enco Buds3s.
    row(0x06_F450, 516, 8805, 8801, Hold::None),
];
