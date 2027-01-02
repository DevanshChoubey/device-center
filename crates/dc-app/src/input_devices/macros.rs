//! The macros that a mouse stores: what the pages about them ask of the hub, and which page follows.

use std::time::Instant;

use dc_api::ApiError;
use dc_api::input_devices::{InputMacros, InputState, MacroEnd, MacroId, StoredMacro};
use dc_core::DeviceId;

use super::{Answer, Buttons, InputHub, InputService};
use crate::input_macros::{Draft, MacroAsk, MacroIntent, MacroPage, MacroState, Missed};
use crate::route::{InputSub, Route};
use crate::view::input::Shown;

/// The macros that a mouse stores.
impl InputHub {
    /// How the last reading of its macros ended; `None` before the first.
    #[must_use]
    pub fn macros_read_ended(&self, id: DeviceId) -> Option<&Result<(), ApiError>> {
        self.macros_read.get(&id)
    }

    /// Whether its macros are being read.
    #[must_use]
    pub fn reads_macros(&self, id: DeviceId) -> bool {
        let open = self.open.as_ref().filter(|o| o.id == id);
        open.is_some_and(|o| o.macros.waits.is_some())
    }

    /// The macro that is being made for `id`.
    #[must_use]
    pub fn draft(&self, id: DeviceId) -> Option<&Draft> {
        self.macros.draft.as_ref().filter(|d| d.device == id)
    }

    /// What was last asked of its macros here.
    #[must_use]
    pub fn ask_macros(&self, id: DeviceId) -> MacroState<'_> {
        self.macros.state(id)
    }

    fn macros_of(&self, id: DeviceId) -> Option<&InputMacros> {
        self.get(id)?.macros.as_ref()?.value()
    }

    fn stored(&self, id: DeviceId, which: MacroId) -> Option<&StoredMacro> {
        self.macros_of(id)?.stored.iter().find(|m| m.id == which)
    }

    /// The mouse and the macro of the open dialog "Delete?". `None` when it cannot be deleted any more.
    #[must_use]
    pub fn delete_dialog(&self) -> Option<(&Shown, &StoredMacro)> {
        let (id, which) = self.macros.deleting?;
        let device = self.get(id).filter(|s| s.state == InputState::On)?;
        let stored = self.stored(id, which).filter(|m| m.can_delete)?;
        (!self.busy(id)).then_some((device, stored))
    }

    /// Does what a page about macros asks for. The page to go to, when it is another one.
    pub(crate) fn apply_macro(&mut self, id: DeviceId, intent: MacroIntent) -> Option<Route> {
        match intent {
            MacroIntent::New(position) => {
                let nth = self.macros_of(id).map_or(0, |m| m.stored.len());
                self.macros.begin(id, position, nth.saturating_add(1));
                Some(Route::Input(id, InputSub::NewMacro))
            }
            MacroIntent::From(which) => {
                let stored = self.stored(id, which)?.clone();
                let keys = self.get(id).and_then(|s| s.keys.as_ref()?.map.value());
                let profile = keys.map(|map| map.profile);
                let mut on = stored.on.iter().filter(|u| Some(u.profile) == profile);
                let position = on.next().map(|u| u.position);
                self.macros.begin_from(id, &stored, position);
                Some(Route::Input(id, InputSub::NewMacro))
            }
            MacroIntent::Store => {
                let draft = self.draft(id)?;
                let (position, name) = (draft.position?, draft.name.clone());
                let new = draft.made().ok()?;
                self.count_change(id, Buttons::One(position));
                self.send_macro(id, MacroAsk::Store, |service| {
                    service.store_macro(id, position, &name, new)
                });
                None
            }
            MacroIntent::Give(position, which) => {
                self.count_change(id, Buttons::One(position));
                self.send_macro(id, MacroAsk::Give(position, which), |service| {
                    service.give_macro(id, position, which)
                });
                None
            }
            MacroIntent::AskDelete(which) => {
                self.macros.deleting = Some((id, which));
                None
            }
            MacroIntent::Delete => {
                let asked = self.delete_dialog();
                let asked = asked.map(|(s, m)| (s.peripheral.id, m.id, m.name.clone()));
                self.macros.deleting = None;
                let (id, which, name) = asked?;
                self.send_macro(id, MacroAsk::Delete(which, name), |service| {
                    service.delete_macro(id, which)
                });
                None
            }
            MacroIntent::Hide(which) => {
                let name = self.stored(id, which)?.name.clone();
                self.send_macro(id, MacroAsk::Hide(which, name), |service| {
                    service.hide_macro(id, which)
                });
                None
            }
            MacroIntent::ReadAgain => {
                self.macros_read.remove(&id);
                if let Some(open) = self.open.as_mut().filter(|o| o.id == id) {
                    open.macros.asked = None;
                }
                None
            }
            MacroIntent::Name(_)
            | MacroIntent::Button(_)
            | MacroIntent::Held(_)
            | MacroIntent::Times(_)
            | MacroIntent::Wait(..)
            | MacroIntent::Remove(_)
            | MacroIntent::Record(_)
            | MacroIntent::Heard(_) => {
                if self.macros.draft.as_ref().is_some_and(|d| d.device == id) {
                    let now = self.macros.heard_at.unwrap_or_else(Instant::now);
                    self.macros.edit(intent, now);
                }
                None
            }
        }
    }

    /// Hears every key of a recording at the time `at`, however long the computer takes between them (tests).
    #[cfg(feature = "test-seams")]
    pub fn hear_keys_at(&mut self, at: Instant) {
        self.macros.heard_at = Some(at);
    }

    /// Storing a macro failed after its page was left: it is told behind the bell.
    #[must_use]
    pub fn missed_macro(&self) -> Option<&Missed> {
        self.macros.missed.as_ref()
    }

    pub(super) fn note_missed(&mut self, device: DeviceId) {
        let mouse = self.get(device).map(|s| crate::view::input::name(s));
        self.macros
            .note_missed(mouse.unwrap_or_else(|| "The mouse".to_owned()));
    }

    /// Asks for a change of the macros. One at a time, and none while something else of the device waits.
    fn send_macro(
        &mut self,
        id: DeviceId,
        ask: MacroAsk,
        send: impl FnOnce(&dyn InputService) -> Answer<MacroEnd>,
    ) {
        if self.busy(id) || self.macros.asked.is_some() {
            return;
        }
        self.ended.remove(&id);
        match &self.service {
            Some(service) => {
                self.macros.ended = None;
                self.macros.missed = None;
                self.macros.asked = Some((id, ask, send(&**service)));
            }
            None => self.macros.ended = Some((id, ask, Err(ApiError::NotConnected))),
        }
    }

    /// The page to show in place of `route`, when what that one is about is over. Leaving a page forgets what it kept.
    pub(crate) fn follow_macros(&mut self, route: Route) -> Option<Route> {
        let to = match route {
            Route::Input(id, InputSub::NewMacro) => {
                let state = self.macros.state(id);
                let done = matches!(
                    state,
                    MacroState::Ended(MacroAsk::Store, Ok(MacroEnd::Done))
                );
                (done || self.draft(id).is_none()).then_some((id, InputSub::Keys))
            }
            Route::Input(id, InputSub::Macro(which)) => {
                let gone = match self.macros.state(id) {
                    MacroState::Ended(
                        MacroAsk::Delete(of, _) | MacroAsk::Hide(of, _),
                        Ok(MacroEnd::Done),
                    ) => *of == which,
                    MacroState::Waiting(_) => false,
                    MacroState::Nothing | MacroState::Ended(..) => {
                        self.macros_of(id).is_some() && self.stored(id, which).is_none()
                    }
                };
                gone.then_some((id, InputSub::Macros))
            }
            Route::Input(
                _,
                InputSub::Keys
                | InputSub::Depth
                | InputSub::Jobs
                | InputSub::Ready(_)
                | InputSub::Macros
                | InputSub::Knobs
                | InputSub::OwnKeys
                | InputSub::Colours
                | InputSub::Access
                | InputSub::Try(_)
                | InputSub::AppButtons
                | InputSub::AppButton(_)
                | InputSub::FollowLights,
            )
            | Route::Home
            | Route::Batteries
            | Route::Device(_)
            | Route::Sub(..)
            | Route::Settings
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::AddDevice => None,
        };
        let making = matches!(route, Route::Input(_, InputSub::NewMacro));
        if !making || to.is_some() {
            self.macros.leave();
        }
        self.macros.page = page_for(route);
        let of = match route {
            Route::Input(id, _) => Some(id),
            Route::Home
            | Route::Batteries
            | Route::Device(_)
            | Route::Sub(..)
            | Route::Settings
            | Route::Check(_)
            | Route::Scenes(_)
            | Route::OneColour
            | Route::Actions(_)
            | Route::AddDevice => None,
        };
        if self
            .macros
            .ended
            .as_ref()
            .is_some_and(|(id, ..)| Some(*id) != of)
        {
            self.macros.ended = None;
        }
        to.map(|(id, sub)| Route::Input(id, sub))
    }
}

/// Which page about macros this is.
fn page_for(route: Route) -> MacroPage {
    match route {
        Route::Input(id, InputSub::NewMacro) => MacroPage::New(id),
        Route::Input(id, InputSub::Macros | InputSub::Macro(_)) => MacroPage::Stored(id),
        Route::Input(
            _,
            InputSub::Keys
            | InputSub::Depth
            | InputSub::Jobs
            | InputSub::Ready(_)
            | InputSub::Knobs
            | InputSub::OwnKeys
            | InputSub::Colours
            | InputSub::Access
            | InputSub::Try(_)
            | InputSub::AppButtons
            | InputSub::AppButton(_)
            | InputSub::FollowLights,
        )
        | Route::Home
        | Route::Batteries
        | Route::Device(_)
        | Route::Sub(..)
        | Route::Settings
        | Route::Check(_)
        | Route::Scenes(_)
        | Route::OneColour
        | Route::Actions(_)
        | Route::AddDevice => MacroPage::None,
    }
}
