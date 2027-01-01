//! What the bytes of a mouse mean, and the bytes of a change.

use super::{
    ANGLES, AT_ACTIVE, AT_COLOURS, AT_COUNT, AT_DEBOUNCE, AT_LIFT, AT_LIGHT, AT_MOTION,
    AT_PULSAR_SLEEP, AT_RADIO_SLEEP, AT_RATE, AT_RIPPLE, AT_ROTATION, AT_SENSOR_SLEEP, AT_SLEEP,
    AT_STRAIGHT, Ask, BTreeMap, Colour, Dpi, DpiStages, Identity, InputField, InputSetting,
    LiftOff, Light, LightEffect, LightZone, Limits, Model, More, Offer, Part, Plug, STAGES, Sensor,
    SensorMode, Series, V2, ceiling, check, dpi, identities, is_based, is_tried, pair, protocol,
    rotation_number, series, sums, unpair,
};

/// The rates, each with its code in the first and in the second protocol.
pub(super) const RATES: [(u16, u8, u8); 7] = [
    (125, 0x08, 3),
    (250, 0x04, 2),
    (500, 0x02, 1),
    (1000, 0x01, 0),
    (2000, 0x10, 6),
    (4000, 0x20, 5),
    (8000, 0x40, 4),
];
pub(super) const SLEEPS: [u16; 8] = [30, 60, 120, 180, 300, 600, 1200, 1800];
pub(super) const DEBOUNCES: [u16; 7] = [0, 1, 2, 4, 8, 15, 20];
/// And of the mice of Lamzu and Pulsar, which take up to 15, and every ten seconds from 10 to 600.
pub(super) const SERIES_DEBOUNCES: [u16; 7] = [0, 1, 2, 4, 8, 10, 15];
pub(super) const SERIES_SLEEPS: [u16; 7] = [10, 30, 60, 120, 180, 300, 600];
/// The brightness of the light in the app: low, medium and high, as the byte and in percent.
pub(super) const BRIGHTNESS: [(u8, u8); 3] = [(0x10, 6), (0x80, 50), (0xFF, 100)];
/// How fast it breathes, from slow to fast.
pub(super) const SPEEDS: [u8; 3] = [1, 3, 5];
/// The times the radio of an A9 Ultimate+ takes, in seconds: it has one byte for them.
pub(super) const RADIO_SLEEPS: [u16; 6] = [10, 30, 60, 120, 180, 240];
/// How many bytes two colours have, which are written together.
pub(super) const COLOURS: u8 = 8;
pub(super) const LIGHT: LightZone = LightZone::Stages;
/// How many profiles these mice have.
const PROFILES: u16 = 4;

/// A setting of these mice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    /// Which of its four profiles the mouse uses.
    Profile,
    Stages,
    Colours,
    Rate,
    LiftOff,
    Sleep,
    Debounce,
    Straight,
    Motion,
    Ripple,
    /// How hard the sensor works.
    SensorMode,
    /// How far it is turned.
    Rotation,
    /// Whether the radio reaches further.
    Range,
    /// What the light does, and how fast.
    Light,
    Brightness,
}

/// What is offered, in the order it is shown, and what it rests on.
pub(super) const ITEMS: [(InputField, Item, Part); 15] = [
    (InputField::Profile, Item::Profile, Part::Profile),
    (InputField::DpiStages, Item::Stages, Part::Stages),
    (InputField::StageColours, Item::Colours, Part::Colours),
    (InputField::PollingRate, Item::Rate, Part::Rate),
    (InputField::LiftOff, Item::LiftOff, Part::LiftOff),
    (InputField::SleepAfter, Item::Sleep, Part::Sleep),
    (InputField::Debounce, Item::Debounce, Part::Debounce),
    (InputField::StraightLines, Item::Straight, Part::Straight),
    (InputField::MotionSync, Item::Motion, Part::Motion),
    (InputField::RippleControl, Item::Ripple, Part::Ripple),
    (InputField::SensorMode, Item::SensorMode, Part::SensorMode),
    (InputField::Rotation, Item::Rotation, Part::Rotation),
    (InputField::More(More::LongRange), Item::Range, Part::Range),
    (InputField::Light(LIGHT), Item::Light, Part::Light),
    (InputField::Brightness(LIGHT), Item::Brightness, Part::Light),
];

/// The value of an [`Item`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    Profile(u8),
    Stages(DpiStages),
    Colours(Vec<Colour>),
    Rate(u16),
    LiftOff(LiftOff),
    Sleep(u16),
    Debounce(u8),
    Straight(bool),
    Motion(bool),
    Ripple(bool),
    SensorMode(SensorMode),
    /// In degrees.
    Rotation(i8),
    Range(bool),
    Light(Light),
    /// In percent.
    Brightness(u8),
}

impl Value {
    /// `None` for a setting that these mice do not have.
    pub(super) fn of(setting: &InputSetting) -> Option<Self> {
        let (_, item, _) = ITEMS.iter().find(|i| i.0 == setting.field())?;
        match (item, setting) {
            (Item::Profile, InputSetting::Profile(v @ 0..=3)) => Some(Self::Profile(*v)),
            (Item::Stages, InputSetting::DpiStages(v)) => Some(Self::Stages(v.clone())),
            (Item::Colours, InputSetting::StageColours(v)) => Some(Self::Colours(v.clone())),
            (Item::Rate, InputSetting::PollingRate(v)) => Some(Self::Rate(*v)),
            (Item::LiftOff, InputSetting::LiftOff(v)) => Some(Self::LiftOff(*v)),
            (Item::Sleep, InputSetting::SleepAfter(v)) => Some(Self::Sleep(*v)),
            (Item::Debounce, InputSetting::Debounce(v)) => Some(Self::Debounce(*v)),
            (Item::Straight, InputSetting::StraightLines(v)) => Some(Self::Straight(*v)),
            (Item::Motion, InputSetting::MotionSync(v)) => Some(Self::Motion(*v)),
            (Item::Ripple, InputSetting::RippleControl(v)) => Some(Self::Ripple(*v)),
            (Item::SensorMode, InputSetting::SensorMode(v)) => Some(Self::SensorMode(*v)),
            (Item::Rotation, InputSetting::Rotation(v)) => Some(Self::Rotation(*v)),
            (Item::Range, InputSetting::More(More::LongRange, v @ 0..=1)) => {
                Some(Self::Range(*v == 1))
            }
            (Item::Light, InputSetting::Light(_, v)) => Some(Self::Light(*v)),
            (Item::Brightness, InputSetting::Brightness(_, v)) => Some(Self::Brightness(*v)),
            _ => None,
        }
    }

    pub(super) fn setting(self) -> InputSetting {
        match self {
            Self::Profile(v) => InputSetting::Profile(v),
            Self::Stages(v) => InputSetting::DpiStages(v),
            Self::Colours(v) => InputSetting::StageColours(v),
            Self::Rate(v) => InputSetting::PollingRate(v),
            Self::LiftOff(v) => InputSetting::LiftOff(v),
            Self::Sleep(v) => InputSetting::SleepAfter(v),
            Self::Debounce(v) => InputSetting::Debounce(v),
            Self::Straight(v) => InputSetting::StraightLines(v),
            Self::Motion(v) => InputSetting::MotionSync(v),
            Self::Ripple(v) => InputSetting::RippleControl(v),
            Self::SensorMode(v) => InputSetting::SensorMode(v),
            Self::Rotation(v) => InputSetting::Rotation(v),
            Self::Range(v) => InputSetting::More(More::LongRange, v.into()),
            Self::Light(v) => InputSetting::Light(LIGHT, v),
            Self::Brightness(v) => InputSetting::Brightness(LIGHT, v),
        }
    }
}

/// One DPI stage as it was read: the resolution, and in the second protocol its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stage {
    pub(super) dpi: Dpi,
    pub(super) colour: [u8; 3],
}

/// The bytes the mouse gave in one round.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    /// Of the first protocol's memory, by address.
    pub(super) memory: BTreeMap<u16, Vec<u8>>,
    /// The settings and the stages of the second.
    pub(super) config: Vec<u8>,
    pub(super) table: Vec<u8>,
    /// The version of the mouse, where it was asked for.
    pub(super) firmware: Option<(u8, u8)>,
    /// Whether its radio reaches further, 0 or 1.
    pub(super) range: Option<u8>,
    /// The profile in use, from 0, where it was asked for.
    pub(super) profile: Option<u8>,
}

/// What they mean for the mouse they are of.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    pub(super) model: &'static Model,
    pub(super) identity: Identity,
    pub(super) held: &'a Held,
}

/// The heights of a sensor with a scale, in tenths of a millimetre, with their numbers.
const SCALE: [(LiftOff, u8); 11] = [
    (LiftOff::Height(7), 1),
    (LiftOff::Height(8), 2),
    (LiftOff::Height(9), 3),
    (LiftOff::Height(10), 4),
    (LiftOff::Height(11), 5),
    (LiftOff::Height(12), 6),
    (LiftOff::Height(13), 7),
    (LiftOff::Height(14), 8),
    (LiftOff::Height(15), 9),
    (LiftOff::Height(16), 10),
    (LiftOff::Height(17), 11),
];

/// Whether the heights of `sensor` are on the scale from 0.7 to 1.7 mm.
///
/// Sources: `OpenMouse` `da38edb5`, `src/drivers/atk/hid.ts`, `supportsLiftOffScale`, and `src/bitmouse/index.ts`, "Lift-off";
/// `gryzon` `6146f2fa`, `src/models.rs`, `lift_off`; `atkctl` `1755d851`, `docs/PROTOCOL.md`, "Lift-off level". `atk-control` has two
/// heights for them, and real mice settle it: an A9 Ultimate, an A9 Ultra Max 2.0, an A9 Ultimate+ and an A9 Plus 3.0 had number 6.
fn has_scale(sensor: Sensor) -> bool {
    matches!(sensor, Sensor::Ultra | Sensor::P3955)
}

/// The heights of `sensor`, from the lowest, with their numbers. Empty where the sources disagree: of the `PAW3395Ultra` one has
/// two and one has the scale, and of the PAW3950 in the second protocol too.
pub(super) fn heights(sensor: Sensor, second: bool) -> &'static [(LiftOff, u8)] {
    match sensor {
        Sensor::P3950 if !second => &[(LiftOff::Low, 3), (LiftOff::Medium, 1), (LiftOff::High, 2)],
        Sensor::P3395
        | Sensor::Om76
        | Sensor::Se
        | Sensor::Core26k
        | Sensor::P3311
        | Sensor::P3315 => &[(LiftOff::Low, 1), (LiftOff::High, 2)],
        Sensor::Ultra | Sensor::P3955 => &SCALE,
        Sensor::P3395Ultra | Sensor::P3950 | Sensor::Unknown => &[],
    }
}

impl<'a> View<'a> {
    pub(super) fn second(self) -> bool {
        protocol(self.model) == V2
    }

    /// Of which of the other makers' series it is.
    pub(super) fn series(self) -> Option<Series> {
        series::of(self.model)
    }

    /// Which list says what its settings rest on.
    fn bases(self) -> u8 {
        self.series().map_or(protocol(self.model), Series::bases)
    }

    pub(super) fn sensor(self) -> Sensor {
        self.identity.sensor(self.model)
    }

    /// The bytes that were read at `address`; none when the mouse did not give them.
    pub(super) fn at(self, address: u16) -> &'a [u8] {
        self.held.memory.get(&address).map_or(&[], Vec::as_slice)
    }

    pub(super) fn config(self, at: usize) -> Option<u8> {
        self.held.config.get(at).copied()
    }

    pub(super) fn rate(self) -> Option<u16> {
        let rate = if self.second() {
            RATES.iter().find(|r| Some(r.2) == self.config(2))
        } else {
            let code = unpair(self.at(AT_RATE), 0);
            RATES.iter().find(|r| Some(r.1) == code)
        };
        let hz = rate?.0;
        // The mouse keeps the rate it had behind its receiver, and by its cable runs at the highest one there is: so the
        // maker's program shows it, too (`OpenMouse` `ef29e64d`, `docs/lamzu-maya-testing.md`, "Polling rate on the cable").
        let cable = self.series().is_some() && self.model.plug == Plug::Cable;
        Some(if cable {
            hz.min(ceiling(self.model))
        } else {
            hz
        })
    }

    pub(super) fn debounce(self) -> Option<u8> {
        let ms = if self.second() {
            self.config(11)
        } else {
            unpair(self.at(AT_DEBOUNCE), 0)
        };
        ms.filter(|ms| *ms <= 20)
    }

    /// Whether its radio sleeps after a time of its own, which is then the one that counts. On an A9 Ultimate+ (1,53) the time that
    /// ATK HUB shows does nothing by itself: with a minute there the mouse was gone after 11 seconds, and with a minute
    /// here after 61. Source: `gryzon` `6146f2fa`, its commit message and `src/mouse.rs`, `Change::Sleep`; the same place
    /// has the seconds on a Zaopin Z1 PRO (`OpenMouse` `da38edb5`, `docs/zaopin-testing.md`).
    pub(super) fn has_radio_sleep(self) -> bool {
        !self.second() && self.numbers() == (1, 53)
    }

    pub(super) fn sleep(self) -> Option<u16> {
        // The other A9 Ultimate+: nobody looked which of the two times counts there.
        if !self.second() && self.numbers() == (1, 39) {
            return None;
        }
        let seconds = if self.has_radio_sleep() {
            unpair(self.at(AT_RADIO_SLEEP), 0).map(u16::from)
        } else if self.second() {
            let both = self.config(9).zip(self.config(10));
            both.map(|(low, high)| u16::from_le_bytes([low, high]))
        } else {
            // A Pulsar mouse has 6 there whatever its program shows, and the time in the other place (`pulsar-mouse-linux`
            // `7c7198d4`, `nordic.py`, `ADDR_AUTOSLEEP`, by recordings of that program).
            let tens = if self.series() == Some(Series::Pulsar) {
                unpair(self.at(AT_SENSOR_SLEEP), 2)
            } else {
                unpair(self.at(AT_DEBOUNCE), 4)
            };
            tens.map(|tens| u16::from(tens) * 10)
        };
        seconds.filter(|s| *s > 0)
    }

    pub(super) fn straight(self) -> Option<bool> {
        self.switch(7, (AT_DEBOUNCE, 6))
    }

    /// Whether the sensor sends a position with each report.
    fn motion(self) -> Option<bool> {
        self.switch(6, (AT_DEBOUNCE, 2))
    }

    /// Whether it smooths the path.
    fn ripple(self) -> Option<bool> {
        self.switch(8, (AT_RIPPLE, 0))
    }

    /// How hard the sensor works: behind the two about its sleep, which must be whole. 3 is a mode that only some mice have ("MAX 13K"), and is not shown.
    fn sensor_mode(self) -> Option<SensorMode> {
        let row = self.at(AT_SENSOR_SLEEP);
        let _own_sleep = unpair(row, 0).filter(|on| *on <= 1).zip(unpair(row, 2))?;
        let number = unpair(row, 4).filter(|_| self.series().is_none())?;
        SensorMode::OF_ATK.get(usize::from(number)).copied()
    }

    /// Whether the maker's app turns its sensor only from some firmware on.
    pub(super) fn turns_by_firmware(self) -> bool {
        let (cid, mid) = self.numbers();
        !self.second() && self.series().is_none() && identities::turns_since(cid, mid).is_some()
    }

    /// How far the sensor is turned, where this mouse with this firmware has that. An angle that is stored and off turns nothing.
    fn rotation(self) -> Option<i8> {
        let row = self.at(AT_ROTATION);
        let degrees = unpair(row, 0)?.cast_signed();
        let on = unpair(row, 2).filter(|on| *on <= 1)? == 1;
        let (cid, mid) = self.numbers();
        let since = identities::turns_since(cid, mid);
        let new = since.is_none_or(|since| self.held.firmware.is_some_and(|now| now >= since));
        let has =
            new && self.series().is_none() && !self.identity.lacks(self.model, identities::NO_TURN);
        let degrees = if on { degrees } else { 0 };
        (has && ANGLES.contains(&degrees)).then_some(degrees)
    }

    /// Whether the mouse is asked for its long range: only behind its receiver, as in the maker's app, and not where that says that it has none.
    pub(super) fn can_reach_further(self) -> bool {
        let ours = !self.second() && self.series().is_none();
        let behind = self.model.plug == Plug::Receiver;
        ours && behind && !self.identity.lacks(self.model, identities::NO_FAR)
    }

    /// A switch at `second` in the settings of the second protocol, or in a row of the first one's memory.
    fn switch(self, second: usize, (row, at): (u16, usize)) -> Option<bool> {
        let on = if self.second() {
            self.config(second)
        } else {
            unpair(self.at(row), at)
        };
        on.filter(|v| *v <= 1).map(|v| v == 1)
    }

    pub(super) fn lift_off(self) -> Option<LiftOff> {
        let number = if self.second() {
            self.config(5)?.checked_add(1)
        } else {
            unpair(self.at(AT_LIFT), 0)
        };
        let mut heights = heights(self.sensor(), self.second()).iter();
        heights.find(|h| Some(h.1) == number).map(|h| h.0)
    }

    /// Every stage in use; `None` when one of them could not be read.
    pub(super) fn stages(self) -> Option<Vec<Stage>> {
        if self.second() {
            return self.table();
        }
        let count = unpair(self.at(AT_COUNT_ROW), 2).filter(|n| (1..=STAGES).contains(n))?;
        let (start, length) = dpi::place(self.sensor())?;
        let stage = |n: u8| {
            let bytes = self.at(nth(start, length, n));
            let dpi = dpi::decode(self.sensor(), bytes)?;
            Some(Stage {
                dpi,
                colour: [0; 3],
            })
        };
        (0..count).map(stage).collect()
    }

    /// The stages of the second protocol: the first ones that are not 0.
    pub(super) fn table(self) -> Option<Vec<Stage>> {
        // Byte 1 is the number of places, always 8: anything else is another layout.
        let (_, slots) = self.held.table.split_at_checked(2)?;
        if self.held.table.get(1) != Some(&STAGES) {
            return None;
        }
        let stages = slots
            .as_chunks::<8>()
            .0
            .iter()
            .take(STAGES.into())
            .map(|[x0, x1, y0, y1, blue, green, red, _]| Stage {
                dpi: Dpi {
                    x: u16::from_le_bytes([*x0, *x1]),
                    y: u16::from_le_bytes([*y0, *y1]),
                },
                colour: [*blue, *green, *red],
            })
            .take_while(|s| s.dpi.x > 0);
        Some(stages.collect())
    }

    /// The colour the mouse keeps for a stage that is not in use.
    pub(super) fn colour(self, stage: u8) -> [u8; 3] {
        let slots = self.held.table.get(2..).unwrap_or(&[]);
        let slot = slots.as_chunks::<8>().0.get(usize::from(stage));
        slot.map_or([0; 3], |[_, _, _, _, blue, green, red, _]| {
            [*blue, *green, *red]
        })
    }

    pub(super) fn dpi_stages(self) -> Option<DpiStages> {
        let stages = self.stages()?;
        let active = if self.second() {
            self.held.table.first().copied()
        } else {
            unpair(self.at(AT_COUNT_ROW), 4)
        };
        let active = active.filter(|a| usize::from(*a) < stages.len())?;
        Some(DpiStages {
            stages: stages.iter().map(|s| s.dpi).collect(),
            active,
        })
    }

    /// The colours of the stages, by two as the mouse keeps them, with a check byte each. `None` when one is not whole.
    fn colour_rows(self) -> Option<Vec<[u8; 8]>> {
        let count = unpair(self.at(AT_COUNT_ROW), 2).filter(|n| (1..=STAGES).contains(n))?;
        let row = |n| {
            let row = <[u8; 8]>::try_from(self.at(nth(AT_COLOURS, COLOURS, n))).ok()?;
            row.chunks(4).all(sums).then_some(row)
        };
        self.has_light().then_some(())?;
        (0..count.div_ceil(2)).map(row).collect()
    }

    pub(super) fn colours(self) -> Option<Vec<Colour>> {
        let rows = self.colour_rows()?;
        let count = unpair(self.at(AT_COUNT_ROW), 2)?;
        let all = rows.as_flattened().as_chunks::<4>().0.iter();
        let all = all.map(|[r, g, b, _]| Colour {
            r: *r,
            g: *g,
            b: *b,
        });
        Some(all.take(count.into()).collect())
    }

    /// The rows that differ, with the colour beside one that changes as it was read.
    fn colour_writes(self, wanted: &[Colour]) -> Option<Vec<Ask>> {
        let now = self.colours()?;
        let mut writes = Vec::new();
        for (n, row) in (0_u8..).zip(self.colour_rows()?) {
            let mut data = row.to_vec();
            let first = usize::from(n).checked_mul(2)?;
            for (stage, place) in (first..).zip(data.chunks_mut(4)) {
                if let Some(Colour { r, g, b }) = wanted.get(stage) {
                    place.copy_from_slice(&[*r, *g, *b, check(&[*r, *g, *b])]);
                }
            }
            if data != row {
                let address = nth(AT_COLOURS, COLOURS, n);
                writes.push(Ask::Write { address, data });
            }
        }
        (now.len() == wanted.len()).then_some(writes)
    }

    /// Whether it has a light that shows the stage, and its colour.
    pub(super) fn has_light(self) -> bool {
        // The app hides it on the A9 Ultimate, whose owner saw it work. No mouse of the second protocol was seen to have one.
        let seen = is_tried(self.second(), self.numbers(), Part::Light);
        !self.second() && (seen || !self.identity.lacks(self.model, identities::NO_LIGHT))
    }

    /// What a change of `item` rests on, where that is not the same on every mouse.
    pub(super) fn rests_on(self, item: Item, part: Part) -> Part {
        match item {
            Item::LiftOff if has_scale(self.sensor()) => Part::Heights,
            Item::Sleep if self.has_radio_sleep() => Part::RadioSleep,
            Item::Profile
            | Item::Stages
            | Item::Colours
            | Item::Rate
            | Item::LiftOff
            | Item::Sleep
            | Item::Debounce
            | Item::Straight
            | Item::Motion
            | Item::Ripple
            | Item::SensorMode
            | Item::Rotation
            | Item::Range
            | Item::Light
            | Item::Brightness => part,
        }
    }

    /// Whether stages can be added and removed: for the second protocol that was seen on the R1 NK alone; and for the mice of
    /// other makers [`Series::takes_stage`].
    pub(super) fn counts(self) -> bool {
        let first = !self.second() && self.series().is_none_or(Series::takes_stage);
        first || (self.identity.cid, self.identity.mid) == (2, 8)
    }

    /// The light that shows the stage: its effect, its brightness in percent and its speed.
    ///
    /// The bytes are effect, brightness, speed, and whether it is on, each with its check byte.
    pub(super) fn light(self) -> Option<(Light, u8)> {
        if !self.has_light() {
            return None;
        }
        let row = self.at(AT_LIGHT);
        let effect = if row.starts_with(&[0, 0]) {
            0
        } else {
            unpair(row, 0)?
        };
        let brightness = unpair(row, 2);
        let percent = BRIGHTNESS.iter().find(|b| Some(b.0) == brightness);
        let speed = SPEEDS.iter().position(|s| Some(*s) == unpair(row, 4))?;
        let on = unpair(row, 6).filter(|on| *on <= 1)? == 1;
        // The R1 Pro Max can say "off" here for a light that breathes: then what it does is not known.
        let pro_max = matches!(self.numbers(), (2, 27 | 28 | 34));
        let light = |effect, speed| Light {
            effect,
            colour: None,
            second: None,
            speed,
        };
        let light = match (effect, on) {
            (2, false) if pro_max => return None,
            (0..=2, false) | (0, true) => light(LightEffect::Off, None),
            (1, true) => light(LightEffect::Static, None),
            (2, true) => light(LightEffect::Breathing, u8::try_from(speed).ok()),
            _ => return None,
        };
        // Switched off, it can have no brightness: the app then takes the middle one.
        let percent = match percent {
            Some(known) => known.1,
            None if light.effect == LightEffect::Off => 50,
            None => return None,
        };
        Some((light, percent))
    }

    pub(super) fn numbers(self) -> (u8, u32) {
        (self.identity.cid, self.identity.mid)
    }

    pub(super) fn value(self, item: Item) -> Option<Value> {
        match item {
            Item::Profile => self.held.profile.map(Value::Profile),
            Item::Stages => self.dpi_stages().map(Value::Stages),
            Item::Colours => self.colours().map(Value::Colours),
            Item::Rate => self.rate().map(Value::Rate),
            Item::LiftOff => self.lift_off().map(Value::LiftOff),
            Item::Sleep => self.sleep().map(Value::Sleep),
            Item::Debounce => self.debounce().map(Value::Debounce),
            Item::Straight => self.straight().map(Value::Straight),
            Item::Motion => self.motion().map(Value::Motion),
            Item::Ripple => self.ripple().map(Value::Ripple),
            Item::SensorMode => self.sensor_mode().map(Value::SensorMode),
            Item::Rotation => self.rotation().map(Value::Rotation),
            Item::Range => self.held.range.map(|on| Value::Range(on == 1)),
            Item::Light => self.light().map(|l| Value::Light(l.0)),
            Item::Brightness => self.light().map(|l| Value::Brightness(l.1)),
        }
    }

    /// The values `item` takes on this mouse, when it gave one now.
    pub(super) fn limits(self, item: Item) -> Option<Limits> {
        Some(match self.value(item)? {
            Value::Profile(_) => Limits::Choices((0..PROFILES).collect()),
            Value::Stages(now) => {
                let used = u8::try_from(now.stages.len()).ok()?;
                let number = if self.counts() {
                    (1, STAGES)
                } else {
                    (used, used)
                };
                return dpi::limits(self.sensor(), self.second(), &now.stages, number);
            }
            // Up to what the link is listed with, or what the mouse uses already.
            Value::Rate(now) => {
                let most = ceiling(self.model).max(now);
                let all = RATES.iter().map(|r| r.0).filter(|hz| *hz <= most);
                Limits::Choices(all.collect())
            }
            Value::Sleep(now) if self.has_radio_sleep() => with(&RADIO_SLEEPS, now),
            Value::Sleep(now) if self.series().is_some() => with(&SERIES_SLEEPS, now),
            Value::Sleep(now) => with(&SLEEPS, now),
            Value::Debounce(now) if self.series().is_some() => with(&SERIES_DEBOUNCES, now.into()),
            Value::Debounce(now) => {
                let no_zero = self.identity.lacks(self.model, identities::NO_ZERO);
                with(DEBOUNCES.get(usize::from(no_zero)..)?, now.into())
            }
            Value::LiftOff(_) if has_scale(self.sensor()) => Limits::Range {
                min: 7,
                max: 17,
                step: 1,
            },
            Value::LiftOff(_) => {
                let heights = heights(self.sensor(), self.second()).iter();
                Limits::Choices(heights.map(|h| h.0.number()).collect())
            }
            Value::Light(_) => Limits::Light {
                effects: vec![
                    LightEffect::Off,
                    LightEffect::Static,
                    LightEffect::Breathing,
                ],
                speeds: 2,
                timed: Vec::new(),
                colours: false,
            },
            Value::Brightness(_) => {
                Limits::Choices(BRIGHTNESS.iter().map(|b| b.1.into()).collect())
            }
            Value::SensorMode(now) => {
                // The maker's app shows the third one only on some mice, by lists that its readers do not agree on: so where somebody chose it, or it is on.
                let max = now == SensorMode::CompetitiveMax
                    || is_tried(self.second(), self.numbers(), Part::SensorMax);
                let all = SensorMode::OF_ATK.into_iter();
                let all = all.filter(|m| max || *m != SensorMode::CompetitiveMax);
                Limits::Choices(all.map(SensorMode::number).collect())
            }
            Value::Rotation(_) => Limits::Range {
                min: rotation_number(*ANGLES.start()),
                max: rotation_number(*ANGLES.end()),
                step: 1,
            },
            Value::Range(_) => Limits::Choices(vec![0, 1]),
            Value::Straight(_) | Value::Motion(_) | Value::Ripple(_) | Value::Colours(_) => {
                Limits::Fixed
            }
        })
    }

    /// Whether the person can choose the profile: the mice whose maker's program switches it, and the ATK mice on which somebody
    /// was seen to switch it and back.
    pub(super) fn switches_profiles(self) -> bool {
        match self.series() {
            Some(Series::Atlantis | Series::Pulsar) => true,
            Some(Series::M933) => false,
            None => super::super::keep::supported(self.model, self.identity),
        }
    }

    pub(super) fn offers(self) -> Vec<Offer> {
        let offer = |(field, item, part): &(InputField, Item, Part)| {
            let limits = self.limits(*item)?;
            let part = self.rests_on(*item, *part);
            let there = *item != Item::Profile || self.switches_profiles();
            (there && is_based(self.bases(), part)).then(|| Offer {
                field: *field,
                limits,
                read_only: None,
                // These first-protocol settings need a profile round trip to persist.
                kept: !super::super::keep::supported(self.model, self.identity)
                    && (self.second() || self.numbers() != (1, 3)),
            })
        };
        ITEMS.iter().filter_map(offer).collect()
    }

    /// Whether the mouse has `setting` now.
    pub(super) fn has(self, setting: &InputSetting) -> bool {
        let item = ITEMS.iter().find(|i| i.0 == setting.field()).map(|i| i.1);
        let now = item.and_then(|i| self.value(i));
        now.is_some_and(|v| v.setting() == *setting)
    }

    /// The writes that make `setting`, in order; none when it is already so. `None` when they cannot be made.
    pub(super) fn writes(self, setting: &InputSetting) -> Option<Vec<Ask>> {
        if self.has(setting) {
            return Some(Vec::new());
        }
        let wanted = Value::of(setting)?;
        if self.second() {
            self.second_writes(&wanted)
        } else {
            self.first_writes(&wanted)
        }
    }

    pub(super) fn first_writes(self, wanted: &Value) -> Option<Vec<Ask>> {
        let one = |address, value: u8| Ask::Write {
            address,
            data: pair(value).to_vec(),
        };
        Some(vec![match wanted {
            Value::Profile(profile) => Ask::SetProfile(*profile),
            Value::Stages(stages) => return self.stage_writes(stages),
            Value::Colours(colours) => return self.colour_writes(colours),
            Value::Rate(hz) => one(AT_RATE, RATES.iter().find(|r| r.0 == *hz)?.1),
            Value::Debounce(ms) => one(AT_DEBOUNCE, *ms),
            Value::Straight(on) => one(AT_STRAIGHT, u8::from(*on)),
            Value::Motion(on) => one(AT_MOTION, u8::from(*on)),
            Value::Ripple(on) => one(AT_RIPPLE, u8::from(*on)),
            // The whole row, as the app writes it, with the sleep of the sensor as it was read.
            Value::SensorMode(mode) => {
                let number = SensorMode::OF_ATK.iter().position(|m| m == mode)?;
                let sleep = self.at(AT_SENSOR_SLEEP).get(..4)?;
                Ask::Write {
                    address: AT_SENSOR_SLEEP,
                    data: [sleep, &pair(u8::try_from(number).ok()?)].concat(),
                }
            }
            Value::Rotation(degrees) => Ask::Write {
                address: AT_ROTATION,
                data: [pair(degrees.cast_unsigned()), pair(u8::from(*degrees != 0))].concat(),
            },
            Value::Range(on) => Ask::SetRange { on: *on },
            Value::LiftOff(height) => {
                let mut heights = heights(self.sensor(), false).iter();
                one(AT_LIFT, heights.find(|h| h.0 == *height)?.1)
            }
            // Only the time that counts: the one ATK HUB shows does nothing there, and an old value is not lost for nothing.
            Value::Sleep(seconds) if self.has_radio_sleep() => {
                one(AT_RADIO_SLEEP, u8::try_from(*seconds).ok()?)
            }
            Value::Sleep(seconds) => {
                let tens = u8::try_from(seconds / 10).ok()?;
                match self.series() {
                    Some(Series::Pulsar) => return Some(vec![one(AT_PULSAR_SLEEP, tens)]),
                    // What stands in the other place there is of a mode of its own.
                    Some(Series::Atlantis | Series::M933) => {
                        return Some(vec![one(AT_SLEEP, tens)]);
                    }
                    None => {}
                }
                let mut writes = vec![one(AT_SLEEP, tens)];
                // Where the sensor has a time of its own, the app gives it the same one; how it samples stays.
                let own = self.at(AT_SENSOR_SLEEP);
                if unpair(own, 0) == Some(1) && unpair(own, 2).is_some() {
                    writes.push(Ask::Write {
                        address: AT_SENSOR_SLEEP,
                        data: [pair(1), pair(tens)].concat(),
                    });
                }
                return Some(writes);
            }
            Value::Light(light) => self.light_write(Some(light), None)?,
            Value::Brightness(percent) => self.light_write(None, Some(*percent))?,
        }])
    }

    /// The whole row of the light, with what is not asked for as it was read.
    pub(super) fn light_write(self, wanted: Option<&Light>, percent: Option<u8>) -> Option<Ask> {
        let (now, now_percent) = self.light()?;
        let row = <[u8; 8]>::try_from(self.at(AT_LIGHT)).ok()?;
        let [_, _, b0, b1, s0, s1, _, _] = row;
        let light = wanted.unwrap_or(&now);
        if light.effect == LightEffect::Off {
            // As the app writes it: the brightness stays, or a dark light has none that could be set.
            let off = [0, 0, b0, b1, s0, s1, 0, 0x55];
            return percent.is_none().then(|| Ask::Write {
                address: AT_LIGHT,
                data: off.to_vec(),
            });
        }
        let effect = match light.effect {
            LightEffect::Static => 1,
            LightEffect::Breathing => 2,
            LightEffect::Off
            | LightEffect::Spectrum
            | LightEffect::Wave
            | LightEffect::Reactive
            | LightEffect::BreathingTwo
            | LightEffect::BreathingRandom
            | LightEffect::WaveBack
            | LightEffect::Starlight
            | LightEffect::Ripple
            | LightEffect::Other
            | LightEffect::Unknown(_) => return None,
        };
        let percent = percent.unwrap_or(now_percent);
        let brightness = BRIGHTNESS.iter().find(|b| b.1 == percent)?.0;
        let speed = match light.speed {
            Some(speed) => pair(*SPEEDS.get(usize::from(speed))?),
            None => [s0, s1],
        };
        Some(Ask::Write {
            address: AT_LIGHT,
            data: [pair(effect), pair(brightness), speed, pair(1)].concat(),
        })
    }

    /// Every stage that differs, then how many there are and which one is used.
    pub(super) fn stage_writes(self, wanted: &DpiStages) -> Option<Vec<Ask>> {
        let now = self.dpi_stages()?;
        let (start, length) = dpi::place(self.sensor())?;
        let mut writes = Vec::new();
        for (n, dpi) in (0_u8..).zip(&wanted.stages) {
            if now.stages.get(usize::from(n)) != Some(dpi) {
                writes.push(Ask::Write {
                    address: nth(start, length, n),
                    data: dpi::encode(self.sensor(), *dpi)?,
                });
            }
        }
        let count = u8::try_from(wanted.stages.len()).ok()?;
        if wanted.stages.len() != now.stages.len() {
            writes.push(Ask::Write {
                address: AT_COUNT,
                data: [pair(count), pair(wanted.active)].concat(),
            });
        } else if wanted.active != now.active {
            writes.push(Ask::Write {
                address: AT_ACTIVE,
                data: pair(wanted.active).to_vec(),
            });
        }
        Some(writes)
    }

    pub(super) fn second_writes(self, wanted: &Value) -> Option<Vec<Ask>> {
        let behind = self.model.plug == Plug::Receiver;
        Some(vec![match wanted {
            Value::Stages(stages) => return self.table_writes(stages),
            Value::Rate(hz) => Ask::SetRate {
                behind,
                code: RATES.iter().find(|r| r.0 == *hz)?.2,
            },
            Value::Debounce(ms) => Ask::SetDebounce { behind, ms: *ms },
            Value::Sleep(seconds) => Ask::SetSleep {
                behind,
                seconds: *seconds,
            },
            Value::Straight(on) => Ask::SetStraight { behind, on: *on },
            Value::Motion(on) => Ask::SetMotion { behind, on: *on },
            Value::Ripple(on) => Ask::SetRipple { behind, on: *on },
            Value::LiftOff(height) => {
                let mut heights = heights(self.sensor(), true).iter();
                let number = heights.find(|h| h.0 == *height)?.1;
                // What the first byte does nobody knows: it goes back as it was read.
                Ask::SetLift {
                    behind,
                    lift: [self.config(3)?, number.checked_sub(1)?],
                }
            }
            // No mouse of this protocol was seen to have one.
            Value::Light(_)
            | Value::Brightness(_)
            | Value::Colours(_)
            | Value::SensorMode(_)
            | Value::Rotation(_)
            | Value::Range(_)
            // Which command chooses a profile nobody saw.
            | Value::Profile(_) => return None,
        }])
    }

    /// The stages of the second protocol, each with its colour: those that differ, the one in use after them, and at
    /// the end those that go.
    pub(super) fn table_writes(self, wanted: &DpiStages) -> Option<Vec<Ask>> {
        let now = self.stages()?;
        let active = self.dpi_stages()?.active;
        if wanted.stages.len() != now.len() && !self.counts() {
            return None;
        }
        let behind = self.model.plug == Plug::Receiver;
        let mut writes = Vec::new();
        for (n, dpi) in (0_u8..).zip(&wanted.stages) {
            let used = n == wanted.active;
            let before = now.get(usize::from(n));
            if before.is_some_and(|b| b.dpi == *dpi) && !(used && active != n) {
                continue;
            }
            let [x0, x1] = dpi.x.to_le_bytes();
            let [y0, y1] = dpi.y.to_le_bytes();
            let [blue, green, red] = before.map_or_else(|| self.colour(n), |b| b.colour);
            let stage = [n, x0, x1, y0, y1, blue, green, red, 0, u8::from(used)];
            let at = if used { writes.len() } else { 0 };
            writes.insert(at, Ask::SetStage { behind, stage });
        }
        for n in (wanted.stages.len()..now.len()).rev() {
            let mut stage = [0; 10];
            stage[0] = u8::try_from(n).ok()?;
            writes.push(Ask::SetStage { behind, stage });
        }
        Some(writes)
    }
}

/// The row that has the rate, the number of stages and the one in use.
pub(super) const AT_COUNT_ROW: u16 = AT_RATE;

/// Where piece `n` is, of those that begin at `start` and have `length` bytes each.
pub(super) fn nth(start: u16, length: u8, n: u8) -> u16 {
    start.saturating_add(u16::from(length).saturating_mul(n.into()))
}

/// The listed values and the one in use, so that it can be put back.
pub(super) fn with(listed: &[u16], now: u16) -> Limits {
    let mut all = listed.to_vec();
    if !all.contains(&now) {
        all.push(now);
        all.sort_unstable();
    }
    Limits::Choices(all)
}
