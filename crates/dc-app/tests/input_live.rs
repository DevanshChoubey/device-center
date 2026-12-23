//! While somebody looks at the page of a mouse, the service follows what is changed on the mouse itself; not while the
//! window is minimised or nobody uses it. The service is a fake one that keeps what it was asked.

mod rig;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dc_api::WriteOutcome;
use dc_api::connected_inputs::ConnectedInput;
use dc_api::input_devices::{InputSetting, InputSnapshot, KeyRequest};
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

    let mut window = |covered, used, at: Instant| {
        rig.core_mut().set_window_use(covered, used, at);
        rig.advance_ms(100);
        service.asked()
    };
    let now = Instant::now();
    assert_eq!(window(false, true, now), []);
    // Minimised, and back: it is read at once.
    assert_eq!(window(true, false, now), closed);
    assert_eq!(window(false, false, now), opened);
    // Nobody did anything for some minutes, whether or not the window has the focus.
    let before = now.checked_sub(Duration::from_mins(4)).unwrap();
    assert_eq!(window(false, true, before), closed);
    assert_eq!(window(false, false, now), []);
    assert_eq!(window(false, true, now), opened);
    // Hidden in the tray, and another page.
    rig.core_mut().set_window_shown(false);
    rig.advance_ms(100);
    let hidden = service.asked();
    rig.core_mut().set_window_shown(true);
    rig.advance_ms(100);
    rig.go(Route::Home);
    rig.advance_ms(100);
    let left = service.asked();
    // The rig says each frame that its window is shown, so it may see the page again by itself.
    assert_eq!(left.last(), closed.last(), "{hidden:?} {left:?}");
}
