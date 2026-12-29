//! What was chosen with a slider that may still move, for a mouse each change of which is a visit in a special mode: it is sent once the slider
//! rests. Every other device is sent a change at once.

use std::time::{Duration, Instant};

use dc_api::headsets::SpecialMode;
use dc_api::input_devices::{InputField, InputSetting};
use dc_core::DeviceId;

use super::{Change, InputHub};

/// How long a slider rests before its change is sent.
const RESTS: Duration = Duration::from_millis(700);

impl InputHub {
    /// Keeps `setting` until the slider rests; `false` when it is to go out at once.
    pub(super) fn chooses(&mut self, id: DeviceId, setting: &InputSetting) -> bool {
        let visits = self
            .get(id)
            .is_some_and(|s| s.special != SpecialMode::Never);
        let slides = matches!(setting.field(), InputField::Brightness(_));
        let before = self.choosing.remove(&id).map(|(before, _)| before);
        if !visits || !(slides || before.is_some()) {
            return false;
        }
        self.ended.remove(&id);
        self.choosing.insert(id, (setting.clone(), Instant::now()));
        // Another setting that still waited goes out now, and this one after it.
        if let Some(other) = before.filter(|b| b.field() != setting.field()) {
            self.send(id, Change::Setting(other));
        }
        true
    }

    /// Sends what rests by now. Whether anything did.
    pub(super) fn send_chosen(&mut self) -> bool {
        let rests = |id: &DeviceId, since: &Instant| since.elapsed() >= RESTS && !self.busy(*id);
        let all = self.choosing.iter();
        let due: Vec<DeviceId> = all
            .filter_map(|(id, (_, since))| rests(id, since).then_some(*id))
            .collect();
        for id in &due {
            if let Some((setting, _)) = self.choosing.remove(id) {
                self.send(*id, Change::Setting(setting));
            }
        }
        !due.is_empty()
    }

    /// Looks at every device again now: one that is owed the way back from its special mode is sent it.
    pub(crate) fn try_now(&self) {
        if let Some(service) = &self.service {
            service.look_again();
        }
    }
}
