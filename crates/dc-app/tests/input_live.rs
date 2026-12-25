//! While somebody looks at the page of a mouse, the service follows what is changed on the mouse itself; not while the
//! window is minimised or nobody uses it. The service is a fake one that keeps what it was asked.

#![allow(
    clippy::unwrap_used,
    reason = "integration-test helpers outside #[test] functions"
)]

mod rig;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_api::WriteOutcome;
use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{
    InputSetting, InputSnapshot, KeyCopyChoice, KeyPosition, KeyRequest, Macro, MacroEnd, MacroId,
};
use dc_api::peripherals::Peripheral;
use dc_api::testing::ReplayOptions;
use dc_app::input_devices::{Answer, InputHub, InputService};
use dc_app::route::Route;
use dc_core::DeviceId;
use rig::inputs::{Fake, mouse};
use rig::{Rig, ThemeMode};

/// What the service was asked, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Follow(Option<DeviceId>),
    Read,
}

#[derive(Clone)]
struct Service(Fake, Arc<Mutex<Vec<Asked>>>);

impl InputService for Service {
    fn snapshots(&self) -> Vec<InputSnapshot> {
        self.0.snapshots()
    }

    fn connected(&self, system: &[Peripheral]) -> Vec<ConnectedInput> {
        self.0.connected(system)
    }

    fn read(&self, id: DeviceId) -> Answer<()> {
        self.1.lock().unwrap().push(Asked::Read);
        self.0.read(id)
    }

    fn set(&self, id: DeviceId, setting: InputSetting) -> Answer<WriteOutcome> {
        self.0.set(id, setting)
    }

    fn read_keys(&self, id: DeviceId) -> Answer<()> {
        self.0.read_keys(id)
    }

    fn set_keys(&self, id: DeviceId, requested: KeyRequest) -> Answer<WriteOutcome> {
        self.0.set_keys(id, requested)
    }

    fn read_macros(&self, id: DeviceId) -> Answer<()> {
        self.0.read_macros(id)
    }

    fn store_macro(
        &self,
        id: DeviceId,
        to: KeyPosition,
        name: &str,
        new: Macro,
    ) -> Answer<MacroEnd> {
        self.0.store_macro(id, to, name, new)
    }

    fn give_macro(&self, id: DeviceId, to: KeyPosition, given: MacroId) -> Answer<MacroEnd> {
        self.0.give_macro(id, to, given)
    }

    fn delete_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        self.0.delete_macro(id, which)
    }

    fn forget_macro(&self, id: DeviceId, which: MacroId) -> Answer<MacroEnd> {
        self.0.forget_macro(id, which)
    }

    fn choose_copy(&self, id: DeviceId, choice: KeyCopyChoice) -> Answer<()> {
        self.0.choose_copy(id, choice)
    }

    fn check(&self, id: DeviceId) -> Answer<dc_api::check::Report> {
        self.0.check(id)
    }

    fn follow(&self, id: Option<DeviceId>) {
        self.1.lock().unwrap().push(Asked::Follow(id));
    }
}

impl Service {
    fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.1.lock().unwrap())
    }
}

#[test]
fn a_mouse_is_followed_only_while_somebody_looks_at_its_page() {
    let fake = Fake::with(vec![mouse()]);
    {
        let mut state = fake.0.lock().unwrap();
        state.read_ends = Some(Ok(()));
        state.key_read_ends = Some(Ok(()));
    }
    let id = fake.snapshots()[0].peripheral.id;
    let service = Service(fake, Arc::default());
    let mut rig = Rig::new(
        "xm4_mock_base_derived.txt",
        ReplayOptions::default(),
        ThemeMode::Dark,
    );
    rig.use_inputs(InputHub::on(service.clone()));
    rig.advance_ms(100);
    assert_eq!(service.asked(), []);

    // Followed before it is read: a change while it is read is seen then.
    let opened = [Asked::Follow(Some(id)), Asked::Read];
    let closed = [Asked::Follow(None)];
    rig.go(Route::Device(id));
    rig.advance_ms(100);
    assert_eq!(service.asked(), opened);

    // Minimised, and back: it is read at once.
    rig.minimise(true);
    assert_eq!(service.asked(), closed);
    rig.advance_ms(100);
    assert_eq!(service.asked(), []);
    rig.minimise(false);
    rig.advance_ms(100);
    assert_eq!(service.asked(), opened);
    // Nobody did anything for some minutes, whether or not the window has the focus.
    let now = Instant::now();
    let mut used = |at: Instant| {
        rig.core_mut().set_window_use(false, true, at);
        rig.advance_ms(100);
        service.asked()
    };
    assert_eq!(used(now), []);
    assert_eq!(
        used(now.checked_sub(Duration::from_mins(4)).unwrap()),
        closed
    );
    assert_eq!(used(now), opened);
    // Another page.
    rig.go(Route::Home);
    rig.advance_ms(100);
    assert_eq!(service.asked(), closed);
}
