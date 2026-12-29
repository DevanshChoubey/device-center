// The fictional mice, and what they answer.
use super::*;

/// The X1 Pro Max by its cable.
pub(super) const CABLE: (u16, u16) = (0x373B, 0x1017);
/// Its receiver, which many mice share.
pub(super) const RECEIVER: (u16, u16) = (0x373B, 0x101B);
/// The R1 NK by its cable, and the receiver it shares.
pub(super) const NK_CABLE: (u16, u16) = (0x373B, 0x124C);
pub(super) const NK_RECEIVER: (u16, u16) = (0x373B, 0x1216);

pub(super) fn listed(ids: (u16, u16)) -> &'static Model {
    find(ids.0, ids.1).expect("listed")
}

pub(super) fn hex(text: &str) -> Vec<u8> {
    let bytes = text.split_whitespace();
    bytes.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// A reply of the first protocol.
pub(super) fn v1(command: u8, address: u16, data: &[u8]) -> Vec<u8> {
    let [high, low] = address.to_be_bytes();
    let mut report = vec![8, command, 0, high, low, data.len() as u8];
    report.extend_from_slice(data);
    report.resize(16, 0);
    report.push(talk::check(&report));
    report
}

/// A reply of the second.
pub(super) fn v2(command: u8, length: u8, value: &[u8]) -> Vec<u8> {
    let mut report = vec![8, 0x72, 0, 0x3B, 0, command, length];
    report.extend_from_slice(value);
    report.resize(64, 0);
    report
}

/// The memory of an A9 Ultimate+ (1,53; PAW3955), as `qwerpik/gryzon` `6146f2fa` has it in `src/mouse.rs`, `LOW` and
/// `WIDE`: "Memory of a real A9 Ultimate +".
pub(super) const LOW: &str = "
    01 54 04 51 02 53 00 55 00 55 06 4f 07 07 00 47 0f 0f 00 37 1f 1f 00 17 3f 3f 00 d7 3f 3f 00 d7
    3f 3f 00 d7 3f 3f 00 d7 3f 3f 00 d7 ff 00 00 56 00 ff 00 56 00 00 ff 56 ff 00 ff 57 ff 00 ff 57
    ff 00 ff 57 ff 00 ff 57 ff 00 ff 57 02 53 80 d5 03 52 00 55 ff 00 ff 57 00 55 80 d5 03 52 00 55
    01 01 00 53 01 02 00 52 01 04 00 50 01 08 00 4c 01 10 00 44 02 01 00 52 09 00 00 4c 02 03 00 50
    07 00 00 4e 08 04 00 49 04 0a 03 44 00 00 00 55 00 00 00 55 00 00 00 55 00 00 00 55 00 00 00 55
    01 ff 00 ff 08 08 46 00 55 01 54 01 54 06 4f 00 55 00 55 00 55 00 55 06 4f 00 55 0a 4b 00 55 00
    55 00 55 00 00 80 3f 96";
pub(super) const WIDE: &str = "
    8f 01 8f 01 00 35 1f 03 1f 03 00 11 3f 06 3f 06 00 cb 7f 0c 7f 0c 00 3f 7f 0c 7f 0c 00 3f
    7f 0c 7f 0c 00 3f 7f 0c 7f 0c 00 3f 7f 0c 7f 0c 00 3f";

/// The rows of an R1 Pro (2,8; PAW3395) when the maker's app read them: `OpenMouse-Project/mouse-protocol` `da38edb5`,
/// `captures/vxe-r1-pro/receiver-atk-hub.txt`, from 60564 ms on.
pub(super) const R1_PRO: [(usize, &str); 9] = [
    (0x00, "01 54 04 51 03 52 00 55 00 55 01 54"),
    (0x0C, "07 07 00 47 0f 0f 00 37 3f 3f 00 d7 17 17 00 27"),
    (0x1C, "17 17 00 27 27 27 00 07 3f 3f 00 d7 3f 3f 00 d7"),
    (0x4C, "02 53 80 d5 05 50 00 55"),
    (0x60, "01 01 00 53 01 02 00 52 01 04 00 50 01 08 00 4c"),
    (0x70, "01 10 00 44 02 01 00 52"),
    (0xA9, "04 51 00 55 06 4f 00 55 00 55"),
    (0xB5, "00 55 06 4f 01 54"),
    (0x160, "02 82 92 01 42 92 01 69 00 00"),
];

/// The rows of an X1 Pro Max (2,39; PAW3950): the same repository, `captures/atk-x1-pro-max/receiver.json`. The buttons and
/// the light are not in it and are those of the R1 Pro.
pub(super) const X1_PRO_MAX: [(usize, &str); 6] = [
    (0x00, "40 15 02 53 01 54 00 55 00 55 02 53"),
    (0x0C, "0f 0f 00 37 17 17 00 27"),
    (0x4C, "02 53 80 d5 05 50 00 55"),
    (0x60, "01 01 00 53 01 02 00 52 01 04 00 50 01 08 00 4c"),
    (0x70, "01 10 00 44 02 01 00 52"),
    (0xA9, "00 55 01 54 06 4f 01 54 01 54"),
];

/// A mouse of the first protocol.
pub(super) struct First {
    pub(super) memory: Vec<u8>,
    pub(super) numbers: [u8; 2],
    pub(super) online: bool,
    pub(super) profile: u8,
    /// It answers and takes no change.
    pub(super) stubborn: bool,
    /// How many questions after a change it still answers with what it had before.
    pub(super) late: usize,
    pub(super) before: Vec<u8>,
    pub(super) written: Vec<(u16, Vec<u8>)>,
    /// The two bytes of its version; without them it does not answer for that.
    pub(super) firmware: Option<[u8; 2]>,
    /// The same for its long range.
    pub(super) range: Option<u8>,
    /// The profiles it was told to use.
    pub(super) turns: Vec<u8>,
}

impl First {
    pub(super) fn with(numbers: [u8; 2], rows: &[(usize, &str)]) -> Self {
        let mut memory = vec![0xFF; 0x1C00];
        for (at, row) in rows {
            let row = hex(row);
            memory[*at..*at + row.len()].copy_from_slice(&row);
        }
        Self {
            before: memory.clone(),
            memory,
            numbers,
            online: true,
            profile: 0,
            stubborn: false,
            late: 0,
            written: Vec::new(),
            firmware: None,
            range: None,
            turns: Vec::new(),
        }
    }

    pub(super) fn x1() -> Self {
        Self::with([2, 39], &X1_PRO_MAX)
    }

    pub(super) fn r1() -> Self {
        Self::with([2, 8], &R1_PRO)
    }

    pub(super) fn a9_plus() -> Self {
        Self::with([1, 53], &[(0, LOW), (0x1B00, WIDE)])
    }

    /// The report whose answer is asked for, and that answer.
    pub(super) fn reply(&mut self, frame: &[u8]) -> Vec<u8> {
        let address = u16::from_be_bytes([frame[3], frame[4]]);
        let at = usize::from(address);
        let length = usize::from(frame[5]);
        match frame[1] {
            ONLINE => v1(ONLINE, 0, &[u8::from(self.online), 0, 0, 0]),
            _ if !self.online => Vec::new(),
            HANDSHAKE => v1(
                HANDSHAKE,
                0,
                &[1, 2, 3, 4, self.numbers[0], self.numbers[1], 1, 0],
            ),
            IDENTITY_V1 => v1(IDENTITY_V1, 0, &[self.numbers[0], self.numbers[1], 0]),
            BATTERY_V1 => v1(BATTERY_V1, 0, &[20, 0, 0x0D, 0xF6]),
            PROFILE_V1 => v1(PROFILE_V1, 0, &[self.profile]),
            SET_PROFILE => {
                assert_eq!(frame[5], 1);
                self.turns.push(frame[6]);
                if !self.stubborn {
                    self.profile = frame[6];
                }
                frame.to_vec()
            }
            FIRMWARE_V1 => self
                .firmware
                .map_or_else(Vec::new, |v| v1(FIRMWARE_V1, 0, &v)),
            RANGE => self.range.map_or_else(Vec::new, |on| {
                v1(RANGE, 0, &[on, 0, 0, 0, 0, 0, 0, 0, 0, 0])
            }),
            SET_RANGE => {
                assert_eq!(frame[5], 10);
                self.range = Some(frame[6]);
                self.written.push((0, frame[6..16].to_vec()));
                frame.to_vec()
            }
            READ if self.late > 0 && !self.written.is_empty() => {
                self.late -= 1;
                v1(READ, address, &self.before[at..at + length])
            }
            READ => v1(READ, address, &self.memory[at..at + length]),
            WRITE => {
                let data = frame[6..6 + length].to_vec();
                if !self.stubborn {
                    self.memory[at..at + length].copy_from_slice(&data);
                }
                self.written.push((address, data));
                // Its echo, which nobody waits for.
                frame.to_vec()
            }
            other => panic!("{other:02x} is not sent"),
        }
    }
}

/// A mouse of the second protocol, by its cable or behind a receiver.
pub(super) struct Second {
    /// Its memory; the settings are in it too, where this mouse has them.
    pub(super) memory: Vec<u8>,
    pub(super) config: Vec<u8>,
    pub(super) numbers: (u8, u32),
    pub(super) online: bool,
    pub(super) asleep: bool,
    pub(super) written: Vec<Vec<u8>>,
}

impl Second {
    /// The R1 NK: `captures/vxe-r1-nk/receiver.json` of the same repository.
    pub(super) fn nk() -> Self {
        let mut memory = vec![0; 200];
        let table = hex("02 08 90 01 90 01 00 00 ff 00 20 03 20 03 00 ff 00 00 40 06
             40 06 ff 00 00 00 4e 0c 80 0c ff 00 ff 00");
        memory[1..=table.len()].copy_from_slice(&table);
        memory[82 + 25] = 0x0A;
        Self {
            memory,
            config: hex("00 00 01 00 00 01 01 00 00 2c 01 04 00 00 00 00 00"),
            numbers: (2, 8),
            online: true,
            asleep: false,
            written: Vec::new(),
        }
    }

    pub(super) fn reply(&mut self, frame: &[u8]) -> Vec<u8> {
        let data = &frame[8..];
        let (command, length) = (frame[6], frame[7]);
        match command {
            LINK => return v2(LINK, length, &[u8::from(self.online)]),
            // The receiver says it from what it saw last.
            BATTERY_V2 => return v2(BATTERY_V2, length, &[0x57, 0xED, 0x0F]),
            CHARGING => return v2(CHARGING, length, &[0, 0xED, 0x0F]),
            _ if self.asleep => return Vec::new(),
            IDENTITY_V2 => {
                let [a, b, c, d] = self.numbers.1.to_le_bytes();
                return v2(IDENTITY_V2, length, &[0, self.numbers.0, a, b, c, d]);
            }
            CONFIG => return v2(CONFIG, length, &self.config),
            MEMORY => {
                let at = usize::from(u16::from_le_bytes([data[0], data[1]]));
                let count = usize::from(data[2]);
                let value = [&data[..3], &self.memory[at..at + count]].concat();
                return v2(MEMORY, length, &value);
            }
            SET_RATE => self.config[2] = data[0],
            SET_LIFT => {
                self.config[3] = data[0];
                self.config[5] = data[1];
            }
            SET_MOTION => self.config[6] = data[0],
            SET_STRAIGHT => self.config[7] = data[0],
            SET_RIPPLE => self.config[8] = data[0],
            SET_SLEEP => self.config[9..11].copy_from_slice(&data[..2]),
            SET_DEBOUNCE => self.config[11] = data[0],
            SET_STAGE => {
                let at = 3 + 8 * usize::from(data[0]);
                self.memory[at..at + 8].copy_from_slice(&data[1..9]);
                if data[9] == 1 {
                    self.memory[1] = data[0];
                }
            }
            SET_BUTTON => {
                let at = 82 + 5 * usize::from(data[0]);
                let mut stored = match data[1] {
                    1 => [1, 0, data[3], 0, 0],
                    5 => [5, 0, data[2], data[3], data[4]],
                    kind => [kind, data[2], 0, data[3], data[4]],
                };
                // A mouse button of its own is 0 again.
                if stored == [1, 0, data[0], 0, 0] {
                    stored = [0; 5];
                }
                self.memory[at..at + 5].copy_from_slice(&stored);
            }
            other => panic!("{other:02x} is not sent"),
        }
        self.written.push(frame[6..18].to_vec());
        v2(command, length, data)
    }
}

pub(super) fn talk_with(
    talk: &mut dyn Dialog,
    mut reply: impl FnMut(&[u8]) -> Vec<u8>,
) -> Settings {
    let mut waiting = None;
    let mut exchanges = 0;
    while let Some(next) = talk.next() {
        exchanges += 1;
        assert!(exchanges < 200, "it never ends");
        if let Some(frame) = next.frame {
            assert!(guard::allowed(Family::Atk, frame.bytes()));
            // What came before the question is dropped, as the access code does.
            waiting = Some(reply(frame.bytes()));
        }
        if next.read {
            talk.answer(&waiting.take().unwrap_or_default());
        }
    }
    talk.settings()
}

pub(super) fn battery_of(ids: (u16, u16), mut reply: impl FnMut(&[u8]) -> Vec<u8>) -> Found {
    let mut talk = Battery::new(listed(ids));
    let mut waiting = Vec::new();
    let mut exchanges = 0;
    while let Some(next) = talk.next() {
        exchanges += 1;
        assert!(exchanges < 100);
        if let Some(frame) = next.frame {
            waiting = reply(frame.bytes());
        }
        talk.answer(&waiting);
    }
    talk.found().remove(0)
}

impl First {
    pub(super) fn read(&mut self, ids: (u16, u16)) -> Settings {
        let mut talk = settings::read(listed(ids), 0).expect("has settings");
        talk_with(talk.as_mut(), |f| self.reply(f))
    }

    pub(super) fn change(
        &mut self,
        ids: (u16, u16),
        known: &Settings,
        setting: &InputSetting,
    ) -> Settings {
        let mut talk = settings::change(listed(ids), 0, known, setting).expect("offered");
        talk_with(talk.as_mut(), |f| self.reply(f))
    }
}

impl Second {
    pub(super) fn read(&mut self, ids: (u16, u16)) -> Settings {
        let mut talk = settings::read(listed(ids), 0).expect("has settings");
        talk_with(talk.as_mut(), |f| self.reply(f))
    }

    pub(super) fn change(
        &mut self,
        ids: (u16, u16),
        known: &Settings,
        setting: &InputSetting,
    ) -> Settings {
        let mut talk = settings::change(listed(ids), 0, known, setting).expect("offered");
        talk_with(talk.as_mut(), |f| self.reply(f))
    }
}

pub(super) fn value(settings: &Settings, field: InputField) -> Option<InputSetting> {
    let mut all = settings.values.iter();
    all.find(|v| v.0 == field).and_then(|v| v.1.clone().ok())
}

pub(super) fn limits(settings: &Settings, field: InputField) -> Option<Limits> {
    let mut all = settings.offers.iter();
    all.find(|o| o.field == field).map(|o| o.limits.clone())
}

pub(super) fn stages(values: &[u16], active: u8) -> InputSetting {
    InputSetting::DpiStages(DpiStages {
        stages: values.iter().map(|v| Dpi { x: *v, y: *v }).collect(),
        active,
    })
}

pub(super) fn light(effect: LightEffect, speed: Option<u8>) -> InputSetting {
    InputSetting::Light(
        LightZone::Stages,
        Light {
            effect,
            colour: None,
            second: None,
            speed,
        },
    )
}
