//! The colours of the keys, as the hub holds them: they are read once when the page of a keyboard opens. What is chosen stays here, and goes to the
//! keyboard only with "Save", all in one go.

use std::collections::BTreeMap;

use dc_api::ApiError;
use dc_api::input_devices::{InputState, KeyColours, Painted, has_key_colours};
use dc_core::DeviceId;

use super::{Answer, InputHub};
use crate::view::input::key_colours::{
    ColourAsk, ColourState, ColourStep, Draft, PaintAsk, draft_with,
};

type Ended = (ColourAsk, Result<Painted, ApiError>);

#[derive(Default)]
pub(super) struct ColourDesk {
    /// The device whose page is open and which was asked.
    read: Option<(DeviceId, Option<Answer<()>>)>,
    /// What is chosen and not saved.
    drafts: BTreeMap<DeviceId, Draft>,
    asked: Option<(DeviceId, ColourAsk, Answer<Painted>)>,
    ended: BTreeMap<DeviceId, Ended>,
}

impl InputHub {
    /// What a keyboard said of them.
    #[must_use]
    pub fn key_colours(&self, id: DeviceId) -> Option<KeyColours> {
        self.service.as_ref()?.key_colours(id)
    }

    /// What is chosen, and how a change stands.
    #[must_use]
    pub fn colour_state(&self, id: DeviceId) -> ColourState<'_> {
        let asked = self.colours.asked.as_ref();
        let on = self.get(id).is_some_and(|s| s.state == InputState::On);
        ColourState {
            draft: self.colours.drafts.get(&id),
            waits: asked.filter(|a| a.0 == id).map(|a| a.1),
            ended: self.colours.ended.get(&id).map(|(ask, end)| (*ask, end)),
            free: on && !self.busy(id) && asked.is_none(),
        }
    }

    pub(crate) fn apply_colours(&mut self, id: DeviceId, step: ColourStep) {
        if self.colours.asked.is_some() {
            return;
        }
        let ask = match step {
            ColourStep::Pick(keys) => {
                if let Some(now) = self.key_colours(id) {
                    let old = self.colours.drafts.remove(&id).unwrap_or_default();
                    let draft = draft_with(old, &keys, &now);
                    if !draft.is_empty() {
                        self.colours.drafts.insert(id, draft);
                    }
                }
                self.colours.ended.remove(&id);
                return;
            }
            ColourStep::Cancel => {
                self.colours.drafts.remove(&id);
                self.colours.ended.remove(&id);
                return;
            }
            ColourStep::Save => {
                let Some(draft) = self.colours.drafts.get(&id) else {
                    return;
                };
                let keys: Vec<_> = draft.iter().map(|(k, c)| (*k, *c)).collect();
                (ColourAsk::Save(keys.len()), PaintAsk::Keys(keys))
            }
            ColourStep::Show => (ColourAsk::Show, PaintAsk::Show),
            ColourStep::OldEffect => (ColourAsk::OldEffect, PaintAsk::OldEffect),
            ColourStep::Zone(keys, zone) => (ColourAsk::Zones, PaintAsk::Zone(keys, zone)),
            ColourStep::Look(zone, look) => (ColourAsk::Zones, PaintAsk::Look(zone, look)),
            ColourStep::ShowZones => (ColourAsk::Zones, PaintAsk::ShowZones),
            ColourStep::ZonesBack => (ColourAsk::Zones, PaintAsk::ZonesBack),
            ColourStep::Brightness(level) => (ColourAsk::Brightness, PaintAsk::Brightness(level)),
        };
        self.colours.ended.remove(&id);
        if let Some(service) = &self.service {
            let answer = service.paint(id, ask.1);
            self.colours.asked = Some((id, ask.0, answer));
        }
    }

    /// Asks the keyboard whose page is open, once, and takes the answers that came. Returns whether anything changed.
    pub(super) fn poll_colours(&mut self) -> bool {
        let mut changed = false;
        let asked = self.colours.asked.as_ref();
        if let Some((id, ask, end)) =
            asked.and_then(|(id, ask, answer)| Some((*id, *ask, answer()?)))
        {
            self.colours.asked = None;
            if matches!((ask, &end), (ColourAsk::Save(_), Ok(Painted::Confirmed))) {
                self.colours.drafts.remove(&id);
            }
            self.colours.ended.insert(id, (ask, end));
            // What it has now nobody knows: ask again.
            if self.key_colours(id).is_none() {
                self.colours.read = None;
            }
            changed = true;
        }
        let answered = |read: &Option<Answer<()>>| read.as_ref().is_some_and(|a| a().is_some());
        if let Some((_, read)) = self.colours.read.as_mut().filter(|(_, r)| answered(r)) {
            *read = None;
            changed = true;
        }
        // After its settings, so that the page is there first.
        let open = self.open.as_ref().filter(|o| o.on);
        let open = open.filter(|o| o.settings.waits.is_none() && o.settings.asked.is_some());
        let open = open.map(|o| o.id);
        let has = open.filter(|id| self.get(*id).is_some_and(|s| has_key_colours(s)));
        let is_read = |id| self.colours.read.as_ref().is_some_and(|(of, _)| *of == id);
        if let Some(id) = has {
            if !is_read(id) {
                self.colours.ended.remove(&id);
                let read = self.service.as_ref().map(|s| s.read_key_colours(id));
                self.colours.read = Some((id, read));
            }
        } else if open.is_none() {
            // The next time the page opens, or the keyboard is back, it is asked again.
            self.colours.read = None;
        }
        changed
    }
}
