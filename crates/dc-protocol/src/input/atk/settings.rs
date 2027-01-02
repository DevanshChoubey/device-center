//! Reading and changing the settings of a mouse the maker's app lists. For any other, none is offered.
//!
//! A change reads everything first, writes only what differs, and reads everything again. A mouse can still say the old
//! value for a moment, so it is asked up to `ROUNDS` times; the change itself is never sent twice.

use std::collections::{BTreeMap, VecDeque};

use dc_core::ReadError;
use dc_core::input::{
    Colour, Dpi, DpiStages, InputField, InputSetting, LiftOff, Light, LightEffect, LightZone,
    Limits, Offer, SensorMode, rotation_number,
};
use dc_core::more::More;

use super::basis::{Part, is_based, is_tried};
use super::battery::{first_identity, first_question, second_identity, who};
use super::series::{self, Series};
use super::talk::{ANGLES, Ask, Heard, Pending, SETTLE, check, pair, sums, unpair};
use super::{
    AT_ACTIVE, AT_COLOURS, AT_COUNT, AT_DEBOUNCE, AT_LIFT, AT_LIGHT, AT_MOTION, AT_PULSAR_SLEEP,
    AT_RADIO_SLEEP, AT_RATE, AT_RIPPLE, AT_ROTATION, AT_SENSOR_SLEEP, AT_SLEEP, AT_STRAIGHT,
    Identity, STAGES, Sensor, V1, V2, V2_PIECE, V2_TABLE, V2_TABLE_LENGTH, ceiling, dpi,
    identities, protocol,
};
use crate::input::settings::{Dialog, Settings};
use crate::input::{Exchange, Model, Plug};

mod view;

use view::{AT_COUNT_ROW, COLOURS, Held, ITEMS, LIGHT, View, nth};

/// How often everything is read after a change, until the mouse says the new value.
const ROUNDS: u8 = 3;

/// How a conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// Everything was read.
    Read,
    /// The mouse is not one the maker's app lists.
    NotListed,
    /// Nothing more was sent: the settings are not those the change was made for.
    Moved,
    /// It said nothing, or its receiver does not reach it.
    Away(ReadError),
}

/// The conversation about the settings of one mouse.
struct Talk {
    model: &'static Model,
    /// The setting to change, and what it was offered with.
    change: Option<(InputSetting, Offer)>,
    identity: Option<Identity>,
    held: Held,
    /// What is still to be read in this round.
    reads: VecDeque<Ask>,
    /// What is still to be written.
    writes: VecDeque<Ask>,
    /// How often everything was read since the change; 0 before it.
    rounds: u8,
    /// Whether to wait a moment before the next question.
    rest: bool,
    pending: Option<Pending>,
    end: Option<End>,
}

/// Reads them all.
pub(crate) fn read(model: &'static Model) -> Box<dyn Dialog> {
    Box::new(Talk::new(model, None))
}

/// Changes one, which `known` offers. `None` when it does not.
pub(crate) fn change(
    model: &'static Model,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    let offer = known.offers.iter().find(|o| o.takes(setting))?;
    let change = (setting.clone(), offer.clone());
    Some(Box::new(Talk::new(model, Some(change))))
}

impl Talk {
    fn new(model: &'static Model, change: Option<(InputSetting, Offer)>) -> Self {
        Self {
            model,
            change,
            identity: None,
            held: Held::default(),
            reads: VecDeque::new(),
            writes: VecDeque::new(),
            rounds: 0,
            rest: false,
            pending: Some(Pending::new(first_question(model))),
            end: None,
        }
    }

    fn behind(&self) -> bool {
        self.model.plug == Plug::Receiver
    }

    fn view(&self) -> Option<View<'_>> {
        self.identity.map(|identity| View {
            model: self.model,
            identity,
            held: &self.held,
        })
    }

    /// Everything that is read in one round. The stages of the first protocol follow once their number is known.
    fn begin_round(&mut self) {
        self.held = Held::default();
        let behind = self.behind();
        self.reads = if protocol(self.model) == V1 {
            // The other makers' mice have something else in these places, or nobody looked.
            let ours = self.view().is_some_and(|v| v.series().is_none());
            let rows = [
                (AT_COUNT_ROW, 6),
                (AT_LIFT, 2),
                (AT_DEBOUNCE, 8),
                (AT_SENSOR_SLEEP, if ours { 6 } else { 4 }),
                (AT_LIGHT, 8),
                (AT_RIPPLE, 2),
            ];
            let radio = self.view().is_some_and(View::has_radio_sleep);
            let radio = radio.then_some((AT_RADIO_SLEEP, 2));
            let angle = ours.then_some((AT_ROTATION, 4));
            let rows = rows.into_iter().chain(radio).chain(angle);
            let rows = rows.map(|(address, length)| Ask::Read { address, length });
            let view = self.view();
            let firmware = view.is_some_and(View::turns_by_firmware);
            let range = view.is_some_and(View::can_reach_further);
            let profile = view.is_some_and(View::switches_profiles);
            let more = [
                profile.then_some(Ask::Profile),
                firmware.then_some(Ask::Firmware),
                range.then_some(Ask::Range),
            ];
            rows.chain(more.into_iter().flatten()).collect()
        } else {
            let places = (V2_TABLE..=V2_TABLE_LENGTH).step_by(V2_PIECE.into());
            let table = places.map(|address| Ask::Memory { behind, address });
            std::iter::once(Ask::Config { behind })
                .chain(table)
                .collect()
        };
        self.go_on();
    }

    /// The next question of this round, or what follows from it.
    fn go_on(&mut self) {
        match self.reads.pop_front() {
            Some(ask) => self.pending = Some(Pending::new(ask)),
            None => self.finish_round(),
        }
    }

    fn stop(&mut self, end: End) {
        self.pending = None;
        self.end = Some(end);
    }

    /// Everything is read: the writes, when a change is due, and after it whether it is there.
    fn finish_round(&mut self) {
        let Some((setting, offer)) = &self.change else {
            return self.stop(End::Read);
        };
        let Some(view) = self.view() else {
            return self.stop(End::Moved);
        };
        if self.rounds == 0 {
            // Another mouse behind the same receiver, or other settings than the person saw: nothing is written.
            let same = view.offers().contains(offer);
            let Some(writes) = view.writes(setting).filter(|_| same) else {
                return self.stop(End::Moved);
            };
            if writes.is_empty() {
                return self.stop(End::Read);
            }
            self.writes = writes.into();
            self.rounds = 1;
            return self.write_next();
        }
        let there = view.has(setting) || self.taken_as().is_some();
        if there || self.rounds >= ROUNDS {
            return self.stop(End::Read);
        }
        self.rounds = self.rounds.saturating_add(1);
        self.rest = true;
        self.begin_round();
    }

    fn write_next(&mut self) {
        match self.writes.pop_front() {
            Some(write) => self.pending = Some(Pending::new(write)),
            None => self.begin_round(),
        }
    }

    /// Takes the value of `asked`.
    fn take(&mut self, asked: &Ask, value: Vec<u8>) {
        match asked {
            Ask::Online | Ask::Link => match value.first() {
                Some(1) if *asked == Ask::Online => {
                    self.pending = Some(Pending::new(who(self.model)));
                }
                Some(1) => {
                    let behind = self.behind();
                    self.pending = Some(Pending::new(Ask::IdentityAt { behind }));
                }
                Some(0) => self.stop(End::Away(ReadError::NotConnected)),
                _ => self.stop(End::Away(ReadError::NoReply)),
            },
            Ask::Identity | Ask::Handshake | Ask::IdentityAt { .. } => {
                let identity = if *asked == Ask::Identity {
                    first_identity(&value)
                } else if *asked == Ask::Handshake {
                    series::identity(&value)
                } else {
                    second_identity(&value)
                };
                match identity {
                    None => self.stop(End::Away(ReadError::NoReply)),
                    Some(i) if i.row(self.model).is_none() => self.stop(End::NotListed),
                    known => {
                        self.identity = known;
                        self.begin_round();
                    }
                }
            }
            Ask::Read { address, .. } => {
                self.held.memory.insert(*address, value);
                if *address == AT_COUNT_ROW {
                    self.ask_for_stages();
                }
                self.go_on();
            }
            Ask::Firmware => {
                self.held.firmware = firmware(&value);
                self.go_on();
            }
            Ask::Range => {
                self.held.range = value.first().copied().filter(|on| *on <= 1);
                self.go_on();
            }
            Ask::Profile => {
                self.held.profile = value.first().copied().filter(|p| *p < 4);
                self.go_on();
            }
            Ask::Config { .. } => {
                self.held.config = value;
                self.go_on();
            }
            Ask::Memory { .. } => {
                self.held.table.extend(value);
                self.go_on();
            }
            Ask::Battery
            | Ask::SetProfile(_)
            | Ask::Write { .. }
            | Ask::SetRange { .. }
            | Ask::BatteryAt { .. }
            | Ask::Charging { .. }
            | Ask::SetRate { .. }
            | Ask::SetStage { .. }
            | Ask::SetLift { .. }
            | Ask::SetStraight { .. }
            | Ask::SetMotion { .. }
            | Ask::SetRipple { .. }
            | Ask::SetSleep { .. }
            | Ask::SetDebounce { .. }
            | Ask::SetButton { .. } => self.go_on(),
        }
    }

    fn ask_for_stages(&mut self) {
        let Some(view) = self.view() else { return };
        let count = unpair(view.at(AT_COUNT_ROW), 2).filter(|n| *n <= STAGES);
        let Some(count) = count else { return };
        let places = |start, length, n| {
            (0..n).map(move |n| Ask::Read {
                address: nth(start, length, n),
                length,
            })
        };
        let colours = if view.has_light() {
            count.div_ceil(2)
        } else {
            0
        };
        if let Some((start, length)) = dpi::place(view.sensor()) {
            self.reads.extend(places(start, length, count));
        }
        self.reads.extend(places(AT_COLOURS, COLOURS, colours));
    }
}

/// The version in an answer: `01 30` is 1.30.
fn firmware(value: &[u8]) -> Option<(u8, u8)> {
    let [major, minor, ..] = value else {
        return None;
    };
    let digits = (minor >> 4, minor & 0x0F);
    let whole = digits.0 <= 9 && digits.1 <= 9;
    whole.then(|| (*major, digits.0.saturating_mul(10).saturating_add(digits.1)))
}

impl Dialog for Talk {
    fn next(&mut self) -> Option<Exchange> {
        if self.rest {
            self.rest = false;
            return Some(Exchange {
                frame: None,
                wait: SETTLE,
                read: false,
            });
        }
        let pending = self.pending.as_mut()?;
        let changes = pending.ask().is_change();
        let next = pending.next();
        if next.is_none() {
            // The guard did not let it through.
            self.stop(End::Moved);
        } else if changes {
            self.write_next();
        }
        next
    }

    fn answer(&mut self, report: &[u8]) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        match pending.answer(report) {
            Heard::NotYet => self.pending = Some(pending),
            Heard::Value(value) => self.take(pending.ask(), value),
            // It does not say which mouse of its series it is.
            Heard::Refused if *pending.ask() == Ask::Handshake => {
                self.identity = series::of(self.model).map(Series::unnamed);
                self.begin_round();
            }
            // Older ones can say nothing at all to these two.
            Heard::Silence if matches!(pending.ask(), Ask::Firmware | Ask::Range) => self.go_on(),
            // It does not have this one: then it is not offered.
            Heard::Refused if self.identity.is_some() => self.go_on(),
            Heard::Refused | Heard::Silence => self.stop(End::Away(ReadError::NoReply)),
        }
    }

    fn settings(&self) -> Settings {
        let changed = self.change.as_ref().map(|c| c.0.field());
        let end = self.end.clone().unwrap_or(End::Away(ReadError::NoReply));
        let view = match end {
            End::Read => self.view(),
            End::NotListed => None,
            End::Moved => return Settings::default(),
            // Not a part of it as if it were all: it is asked again.
            End::Away(error) => {
                let field = changed.unwrap_or(InputField::PollingRate);
                return Settings {
                    values: vec![(field, Err(error))],
                    ..Settings::default()
                };
            }
        };
        let Some(view) = view else {
            return Settings::default();
        };
        let offers = view.offers();
        let values = ITEMS
            .iter()
            .filter(|i| changed.is_none_or(|c| c == i.0) && offers.iter().any(|o| o.field == i.0))
            .filter_map(|i| view.value(i.1).map(|v| (i.0, Ok(v.setting()))));
        let new = |field: &InputField| {
            let item = ITEMS.iter().find(|i| i.0 == *field);
            let part = item.map(|i| view.rests_on(i.1, i.2));
            part.is_some_and(|p| !is_tried(view.second(), view.numbers(), p))
        };
        let not_tried = if changed.is_some() {
            Vec::new()
        } else {
            offers.iter().map(|o| o.field).filter(new).collect()
        };
        Settings {
            values: values.collect(),
            offers,
            not_tried,
            new_effects: Vec::new(),
            stored: None,
            unstored: Vec::new(),
            stage_by_button: view.series().is_some_and(|s| !s.takes_stage()),
            by_hand_only: false,
        }
    }

    /// A light that is asked for with a speed it does not use, or without one, keeps the one it had.
    fn taken_as(&self) -> Option<InputSetting> {
        let (InputSetting::Light(_, asked), _) = self.change.as_ref()? else {
            return None;
        };
        let (now, _) = self.view()?.light()?;
        let speed = asked.speed.is_none() || now.speed.is_none() || asked.speed == now.speed;
        (self.rounds > 0 && now.effect == asked.effect && speed)
            .then_some(InputSetting::Light(LIGHT, now))
    }
}
