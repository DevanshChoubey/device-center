//! The memory of two real mice with a cable: the settings are read from it, and a change touches nothing else.
//!
//! Observed: captured read-only by OpenMouse-Project from a real G102 LIGHTSYNC (046D:C092) and a real G502 (046D:C332); system and firmware are not
//! named there. `mouse-protocol` ef29e64d, `src/drivers/logitech/onboard-profiles.test.ts` L160-L226 and L277-L305, read 2026-12-28.

use super::*;

/// The bytes of these hex digits, `FF` up to `length`, and the two of the checksum.
fn memory(digits: &str, length: usize, checksum: [u8; 2]) -> Vec<u8> {
    let byte = |b: &str| u8::from_str_radix(b, 16).unwrap();
    let mut all: Vec<u8> = digits.split_whitespace().map(byte).collect();
    all.resize(length.checked_sub(2).unwrap(), 0xFF);
    all.extend(checksum);
    all
}

const NAME: &str = "50 00 52 00 4f 00 46 00 49 00 4c 00 45 00 5f 00 4e 00 41 00 4d 00 45 00 5f 00 44 00 45 00 46 00 \
                    41 00 55 00 4c 00 54 00 00 00 00 00 00 00 00 00 ";

fn g102() -> Mouse {
    let blank = "ff ".repeat(16);
    let buttons = "80 01 00 01 80 01 00 02 80 01 00 04 80 01 00 08 80 01 00 10 90 05 ff 00 ff ff ff ff ff ff ff ff ";
    let digits = [
        "01 01 01 32 00 d0 07 40 06 00 00 00 00 ff ff ff ",
        &blank,
        buttons,
        &blank.repeat(6),
        NAME,
        &"00 ".repeat(44),
    ]
    .concat();
    let mut mouse = Mouse {
        name: "G102 LIGHTSYNC Gaming Mouse",
        says: [1, 4, 1, 1, 1, 6, 0x10, 0, 0xFF, 0x0A, 1],
        step: 1,
        ..Mouse::default()
    };
    mouse.memory = vec![
        memory("00 01 01 00 ff ff 00 00", 255, [0x58, 0x7C]),
        memory(&digits, 255, [0x68, 0x27]),
    ];
    mouse
}

fn g502() -> Mouse {
    let buttons = "80 01 00 01 80 01 00 02 80 01 00 04 90 00 00 00 90 00 00 00 90 00 00 00 80 02 00 09 80 02 00 0b \
                   90 00 00 00 90 02 00 00 80 02 00 20 ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ff ";
    let digits = [
        "01 00 00 a4 06 00 00 00 00 00 00 00 00 ff ff ff ff 00 08 00 ff ff ff ff ff ff ff ff ff ff ff ff ",
        buttons,
        buttons,
        NAME,
        "03 00 00 00 00 00 1f 40 64 00 00 03 00 00 00 00 00 1f 40 64 00 00 ",
    ]
    .concat();
    let mut mouse = Mouse {
        name: "G502 Proteus Spectrum",
        says: [1, 2, 1, 3, 3, 0x0B, 0x10, 1, 0, 0x0A, 1],
        step: 0,
        ..Mouse::default()
    };
    let list = "00 01 01 00 00 02 00 00 00 03 00 00 ff ff 00 00";
    let first = memory(&digits, 256, [0x40, 0xF7]);
    mouse.memory = vec![
        memory(list, 256, [0x03, 0xBC]),
        first.clone(),
        first.clone(),
        first,
    ];
    mouse
}

#[test]
fn the_memory_of_a_real_g102_and_a_real_g502_is_whole_and_read() {
    for (mut mouse, steps, buttons) in [
        (g102(), vec![50, 2000, 1600], 6_u16),
        (g502(), vec![1700], 11),
    ] {
        assert!(
            mouse.memory.iter().all(|s| sector::is_whole(s)),
            "a digit is wrong"
        );
        let settings = settings_of(&mut mouse);
        let InputSetting::DpiStages(stages) = value(&settings, InputField::DpiStages) else {
            panic!("no stages");
        };
        let found: Vec<u16> = stages.stages.iter().map(|d| d.x).collect();
        assert_eq!(found, steps);
        let rate = value(&settings, InputField::PollingRate);
        assert_eq!(rate, InputSetting::PollingRate(1000));
        let reading = read_of(&mut mouse);
        assert_eq!(reading.map.keys.len(), usize::from(buttons) * 2);
        // Nobody is known to have changed anything on them.
        assert!(reading.not_tried);
        assert!(settings.not_tried.contains(&InputField::DpiStages));
        assert_eq!(mouse.sent, Vec::<Vec<u8>>::new());
    }
}

#[test]
fn a_change_on_them_leaves_every_other_byte_and_goes_back() {
    for (mut mouse, own) in [(g102(), 3..13), (g502(), 3..13)] {
        let before = mouse.memory.clone();
        let mut copy = copy_of(&mut mouse);
        let stages = InputSetting::DpiStages(DpiStages {
            stages: vec![dpi(400), dpi(800), dpi(3200)],
            active: 0,
        });
        set(&mut mouse, &mut copy, &stages);
        let last = before[1].len() - 2;
        let pairs = before[1].iter().zip(mouse.profile()).enumerate();
        let other: Vec<usize> = pairs
            .filter(|(at, (a, b))| a != b && *at < last)
            .map(|(at, _)| at)
            .collect();
        assert!(
            !other.is_empty() && other.iter().all(|at| own.contains(at)),
            "{other:?}"
        );
        let end = change(&mut mouse, &mut copy, 4, key_a());
        assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
        let end = restore(&mut mouse, &mut copy);
        assert!(matches!(end, KeyOutcome::Confirmed(_)), "{end:?}");
        assert_eq!(mouse.memory, before);
    }
}
