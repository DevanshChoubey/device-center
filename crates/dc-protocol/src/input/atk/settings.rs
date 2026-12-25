//! Reading and changing the DPI stages, polling rate, sleep time and debounce time of a mouse the maker's app lists.
//!
//! Nothing is offered for a mouse whose two numbers that list does not have. A change reads everything first, writes
//! only what differs, and reads everything again.

use dc_core::input::{Dpi, DpiStages, InputField, InputSetting, Limits, Offer};

use super::battery::{first_identity, second_identity};
use super::talk::{Ask, Heard, Pending, pair, sums};
use super::{
    AT_ACTIVE, AT_DEBOUNCE, AT_RATE, AT_SLEEP, AT_STAGES, Identity, STAGES, Sensor, V1,
    V2_TABLE_LENGTH, ceiling, dpi, protocol,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Model, Plug};

/// The rates, each with its code in the first and in the second protocol.
const RATES: [(u16, u8, u8); 7] = [
    (125, 0x08, 3),
    (250, 0x04, 2),
    (500, 0x02, 1),
    (1000, 0x01, 0),
    (2000, 0x10, 6),
    (4000, 0x20, 5),
    (8000, 0x40, 4),
];
const SLEEPS: [u16; 8] = [30, 60, 120, 180, 300, 600, 1200, 1800];
const DEBOUNCES: [u16; 7] = [0, 1, 2, 4, 8, 15, 20];

/// Mice somebody is known to have changed settings of: vendor, second protocol, CID, MID, and whether only the
/// polling rate (or polling rate and DPI) was. Sources: `docs/input-id-audit.md`, "ATK, VXE and VGN".
const TRIED: [(u16, bool, u8, u32, Tried); 11] = [
    (0x3554, false, 2, 8, Tried::All),
    (0x3554, false, 2, 32, Tried::RateAndDpi),
    (0x373B, false, 1, 3, Tried::Rate),
    (0x373B, false, 1, 37, Tried::All),
    (0x373B, false, 2, 31, Tried::RateAndDpi),
    (0x373B, false, 2, 39, Tried::All),
    (0x373B, false, 2, 54, Tried::All),
    (0x373B, false, 2, 67, Tried::All),
    (0x373B, true, 2, 8, Tried::All),
    (0x373B, true, 2, 22, Tried::All),
    (0x373B, true, 2, 34, Tried::All),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tried {
    All,
    RateAndDpi,
    Rate,
}

/// One DPI stage as it was read: the resolution and the bytes it was in.
#[derive(Debug, Clone, Copy)]
struct Stage {
    dpi: Dpi,
    raw: [u8; 8],
}

/// What the mouse said.
#[derive(Debug, Clone, Default)]
struct State {
    rate: Option<u16>,
    count: u8,
    active: Option<u8>,
    stages: Vec<Stage>,
    debounce: Option<u16>,
    sleep: Option<u16>,
    table: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// The first reading, before a change.
    Before,
    /// The reading whose values count.
    Last,
}

/// The conversation about the settings of one mouse.
struct Talk {
    model: &'static Model,
    change: Option<InputSetting>,
    identity: Option<Identity>,
    state: State,
    turn: Turn,
    writes: Vec<Ask>,
    pending: Option<Pending>,
}

/// Reads them all.
pub(crate) fn read(model: &'static Model) -> Box<dyn Dialog> {
    Box::new(Talk::new(model, None))
}

/// Changes one.
pub(crate) fn change(model: &'static Model, setting: &InputSetting) -> Box<dyn Dialog> {
    Box::new(Talk::new(model, Some(setting.clone())))
}

impl Talk {
    fn new(model: &'static Model, change: Option<InputSetting>) -> Self {
        let first = match (protocol(model), model.plug) {
            (V1, Plug::Receiver) => Ask::Online,
            (V1, _) => Ask::Identity,
            (_, Plug::Receiver) => Ask::Link,
            _ => Ask::IdentityAt { behind: false },
        };
        Self {
            model,
            turn: if change.is_some() {
                Turn::Before
            } else {
                Turn::Last
            },
            change,
            identity: None,
            state: State::default(),
            writes: Vec::new(),
            pending: Some(Pending::new(first)),
        }
    }

    fn behind(&self) -> bool {
        self.model.plug == Plug::Receiver
    }

    fn sensor(&self) -> Sensor {
        let identity = self.identity;
        identity.map_or(Sensor::Unknown, |i| i.sensor(self.model))
    }

    /// The first question about the settings.
    fn first_read(&self) -> Ask {
        match protocol(self.model) {
            V1 => Ask::Read {
                address: AT_RATE,
                length: 6,
            },
            _ => Ask::Config {
                behind: self.behind(),
            },
        }
    }

    /// Takes the value of `asked` and says what comes next.
    fn take(&mut self, asked: &Ask, value: &[u8]) -> Option<Ask> {
        let behind = self.behind();
        match asked {
            Ask::Online | Ask::Link if value.first() != Some(&1) => None,
            Ask::Online => Some(Ask::Identity),
            Ask::Link => Some(Ask::IdentityAt { behind }),
            Ask::Identity | Ask::IdentityAt { .. } => {
                let read = if *asked == Ask::Identity {
                    first_identity
                } else {
                    second_identity
                };
                // Only a mouse the maker's app lists has settings here.
                self.identity = read(value).filter(|i| i.row(self.model).is_some());
                self.identity.map(|_| self.first_read())
            }
            Ask::Read { address, .. } => self.take_memory(*address, value),
            Ask::Config { .. } => {
                self.take_config(value);
                Some(Ask::Table { behind, offset: 0 })
            }
            Ask::Table { offset, .. } => {
                self.state.table.extend_from_slice(value);
                let next = offset + 10;
                if next < V2_TABLE_LENGTH {
                    return Some(Ask::Table {
                        behind,
                        offset: next,
                    });
                }
                self.take_table();
                self.finish_reading()
            }
            _ => None,
        }
    }

    fn take_memory(&mut self, address: u16, value: &[u8]) -> Option<Ask> {
        let paired = |at: usize| {
            let both = value.get(at..at + 2)?;
            sums(both).then(|| both.first().copied()).flatten()
        };
        let stage_at = |i: u8| Ask::Read {
            address: AT_STAGES + 4 * u16::from(i),
            length: 4,
        };
        let debounce = Ask::Read {
            address: AT_DEBOUNCE,
            length: 2,
        };
        match address {
            AT_RATE => {
                let code = paired(0);
                let rate = RATES.iter().find(|r| Some(r.1) == code);
                self.state.rate = rate.map(|r| r.0);
                self.state.count = paired(2).filter(|n| (1..=STAGES).contains(n)).unwrap_or(0);
                self.state.active = paired(4).filter(|a| *a < self.state.count);
                let decodable = dpi::highest(self.sensor()).is_some();
                Some(if decodable && self.state.count > 0 {
                    stage_at(0)
                } else {
                    debounce
                })
            }
            AT_DEBOUNCE => {
                self.state.debounce = paired(0).map(u16::from);
                Some(Ask::Read {
                    address: AT_SLEEP,
                    length: 2,
                })
            }
            AT_SLEEP => {
                self.state.sleep = paired(0).map(|s| u16::from(s) * 10);
                self.finish_reading()
            }
            _ => {
                let number = u8::try_from((address - AT_STAGES) / 4).ok()?;
                let four: [u8; 4] = value.get(..4)?.try_into().ok()?;
                let mut raw = [0; 8];
                raw.iter_mut().zip(four).for_each(|(to, from)| *to = from);
                if let Some(dpi) = dpi::decode(self.sensor(), four) {
                    self.state.stages.push(Stage { dpi, raw });
                }
                let next = number + 1;
                Some(if next < self.state.count {
                    stage_at(next)
                } else {
                    debounce
                })
            }
        }
    }

    fn take_config(&mut self, value: &[u8]) {
        let at = |i: usize| value.get(i).copied();
        let rate = RATES.iter().find(|r| Some(r.2) == at(2));
        self.state.rate = rate.map(|r| r.0);
        self.state.sleep = at(9).zip(at(10)).map(|(l, h)| u16::from_le_bytes([l, h]));
        self.state.debounce = at(11).map(u16::from);
    }

    /// The stages of the second protocol's table: its first ones that are not 0.
    fn take_table(&mut self) {
        let Some((head, slots)) = self.state.table.split_at_checked(2) else {
            return;
        };
        let used = slots
            .chunks_exact(8)
            .take(usize::from(STAGES))
            .filter_map(|slot| <[u8; 8]>::try_from(slot).ok())
            .map(|raw| Stage {
                dpi: Dpi {
                    x: u16::from_le_bytes([raw[0], raw[1]]),
                    y: u16::from_le_bytes([raw[2], raw[3]]),
                },
                raw,
            });
        let stages: Vec<Stage> = used.take_while(|s| s.dpi.x > 0).collect();
        // Byte 1 is the number of slots, always 8: anything else is another layout.
        if head.get(1) == Some(&STAGES) && dpi::highest(self.sensor()).is_some() {
            self.state.count = u8::try_from(stages.len()).unwrap_or(0);
            self.state.active = head.first().copied().filter(|a| *a < self.state.count);
            self.state.stages = stages;
        }
    }

    /// After a reading: the writes, when one is due, and then the reading again.
    fn finish_reading(&mut self) -> Option<Ask> {
        if self.turn == Turn::Before {
            let change = self.change.clone()?;
            let offered = offers(self.model, &self.state, self.sensor());
            if !offered.iter().any(|o| o.takes(&change)) {
                return None;
            }
            self.writes = self.writes_for(&change)?;
            self.writes.reverse();
            self.turn = Turn::Last;
            self.state = State::default();
        } else {
            return None;
        }
        // Nothing may differ: then it is only read again.
        Some(self.writes.pop().unwrap_or_else(|| self.first_read()))
    }

    /// The writes that make `change`, in order; none when it is already so.
    fn writes_for(&self, change: &InputSetting) -> Option<Vec<Ask>> {
        let first = protocol(self.model) == V1;
        let behind = self.behind();
        let memory = |address, value: u8| Ask::Write {
            address,
            data: pair(value).to_vec(),
        };
        let one = match change {
            InputSetting::PollingRate(hz) => {
                let rate = RATES.iter().find(|r| r.0 == *hz)?;
                if first {
                    memory(AT_RATE, rate.1)
                } else {
                    Ask::SetRate {
                        behind,
                        code: rate.2,
                    }
                }
            }
            InputSetting::SleepAfter(seconds) if first => {
                memory(AT_SLEEP, u8::try_from(seconds / 10).ok()?)
            }
            InputSetting::SleepAfter(seconds) => Ask::SetSleep {
                behind,
                seconds: *seconds,
            },
            InputSetting::Debounce(ms) if first => memory(AT_DEBOUNCE, *ms),
            InputSetting::Debounce(ms) => Ask::SetDebounce { behind, ms: *ms },
            InputSetting::DpiStages(stages) => return self.stage_writes(stages),
            _ => return None,
        };
        Some(vec![one])
    }

    /// One write for every stage that differs, and one for the stage in use. How many there are is not changed.
    fn stage_writes(&self, wanted: &DpiStages) -> Option<Vec<Ask>> {
        let now = &self.state.stages;
        if wanted.stages.len() != now.len() {
            return None;
        }
        let moved = self.state.active != Some(wanted.active);
        let mut writes = Vec::new();
        for (i, (stage, dpi)) in now.iter().zip(&wanted.stages).enumerate() {
            let number = u8::try_from(i).ok()?;
            let selected = number == wanted.active;
            if protocol(self.model) == V1 {
                if stage.dpi == *dpi {
                    continue;
                }
                let old: [u8; 4] = stage.raw.get(..4)?.try_into().ok()?;
                writes.push(Ask::Write {
                    address: AT_STAGES + 4 * u16::from(number),
                    data: dpi::encode(self.sensor(), *dpi, old)?.to_vec(),
                });
            } else if stage.dpi != *dpi || (moved && selected) {
                let [x0, x1] = dpi.x.to_le_bytes();
                let [y0, y1] = dpi.y.to_le_bytes();
                let [.., blue, green, red, _] = stage.raw;
                let write = Ask::SetStage {
                    behind: self.behind(),
                    stage: [
                        number,
                        x0,
                        x1,
                        y0,
                        y1,
                        blue,
                        green,
                        red,
                        0,
                        u8::from(selected),
                    ],
                };
                // The stage that is to be used goes last.
                let at = if selected { writes.len() } else { 0 };
                writes.insert(at, write);
            }
        }
        if protocol(self.model) == V1 && moved {
            writes.push(Ask::Write {
                address: AT_ACTIVE,
                data: pair(wanted.active).to_vec(),
            });
        }
        Some(writes)
    }
}

/// The rates up to what the link is listed with, or the mouse uses already.
fn rates(model: &Model, now: u16) -> Vec<u16> {
    let most = ceiling(model).max(now);
    let all = RATES.iter().map(|r| r.0);
    all.filter(|hz| *hz <= most).collect()
}

/// The listed values and the one in use, so that it can be put back.
fn with(listed: &[u16], now: u16) -> Vec<u16> {
    let mut all = listed.to_vec();
    if !all.contains(&now) {
        all.push(now);
        all.sort_unstable();
    }
    all
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

/// The settings `state` shows the mouse to have.
fn offers(model: &Model, state: &State, sensor: Sensor) -> Vec<Offer> {
    let mut all = Vec::new();
    let whole = state.count > 0 && state.stages.len() == usize::from(state.count);
    if let (Some(max), Some(_), true) = (dpi::highest(sensor), state.active, whole) {
        let limits = Limits::Dpi {
            min: dpi::STEP,
            max,
            step: dpi::STEP,
            stages: state.count,
        };
        all.push(offer(InputField::DpiStages, limits));
    }
    if let Some(rate) = state.rate {
        let limits = Limits::Choices(rates(model, rate));
        all.push(offer(InputField::PollingRate, limits));
    }
    if let Some(sleep) = state.sleep {
        let limits = Limits::Choices(with(&SLEEPS, sleep));
        all.push(offer(InputField::SleepAfter, limits));
    }
    if let Some(ms) = state.debounce {
        let limits = Limits::Choices(with(&DEBOUNCES, ms));
        all.push(offer(InputField::Debounce, limits));
    }
    all
}

fn value(state: &State, field: InputField) -> Option<InputSetting> {
    match field {
        InputField::DpiStages => state.active.map(|active| {
            InputSetting::DpiStages(DpiStages {
                stages: state.stages.iter().map(|s| s.dpi).collect(),
                active,
            })
        }),
        InputField::PollingRate => state.rate.map(InputSetting::PollingRate),
        InputField::SleepAfter => state.sleep.map(InputSetting::SleepAfter),
        InputField::Debounce => {
            let ms = state.debounce.and_then(|ms| u8::try_from(ms).ok());
            ms.map(InputSetting::Debounce)
        }
        _ => None,
    }
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        let next = self.pending.as_mut()?.next();
        // A change gets no answer, so the one after it follows.
        if self.pending.as_ref().is_some_and(|p| p.ask().is_change()) {
            let after = self.writes.pop().unwrap_or_else(|| self.first_read());
            self.pending = Some(Pending::new(after));
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        self.pending = match pending.answer(report) {
            Heard::NotYet => Some(pending),
            Heard::Value(value) => self.take(pending.ask(), &value).map(Pending::new),
            Heard::Silence => None,
        };
    }

    fn settings(&self) -> Settings {
        if self.turn != Turn::Last || self.pending.is_some() {
            return Settings::default();
        }
        let offers = offers(self.model, &self.state, self.sensor());
        let fields = offers.iter().map(|o| o.field);
        let changed = self.change.as_ref().map(InputSetting::field);
        let values = fields
            .filter(|f| changed.is_none_or(|c| c == *f))
            .filter_map(|f| value(&self.state, f).map(|v| (f, Ok(v))))
            .collect();
        let tried = self.identity.and_then(|i| {
            let key = (self.model.vendor, protocol(self.model) != V1, i.cid, i.mid);
            let mut all = TRIED.iter();
            all.find(|t| (t.0, t.1, t.2, t.3) == key).map(|t| t.4)
        });
        let not_tried = offers
            .iter()
            .map(|o| o.field)
            .filter(|field| match tried {
                Some(Tried::All) => false,
                Some(Tried::RateAndDpi) => {
                    !matches!(field, InputField::PollingRate | InputField::DpiStages)
                }
                Some(Tried::Rate) => *field != InputField::PollingRate,
                None => true,
            })
            .collect();
        Settings {
            offers,
            values,
            not_tried: if changed.is_some() {
                Vec::new()
            } else {
                not_tried
            },
            stored: None,
        }
    }
}
