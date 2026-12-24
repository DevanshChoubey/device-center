//! The program in front of a Wayland desktop that lists its windows: `zwlr_foreign_toplevel_manager_v1`.
//!
//! derived-doc: wlr-foreign-toplevel-management-unstable-v1.xml, version 3 (in wayland-protocols-wlr 0.3.12): each
//! window sends `app_id` and `state` (an array of numbers, 2 is `activated`), then `done`, after which they hold.
//! Titles are sent too; they are not looked at.

use std::collections::HashMap;

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    Event as WindowEvent, ZwlrForeignToplevelHandleV1 as Window,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{
    EVT_TOPLEVEL_OPCODE, Event as ManagerEvent, ZwlrForeignToplevelManagerV1 as Manager,
};

use super::linux::{End, Stop, Woke};
use super::{FrontState, Sink};

/// `activated` in the protocol's enum `state`.
const ACTIVATED: u32 = 2;

pub(super) fn run(sink: &Sink, stop: &Stop) -> End {
    let Ok(connection) = Connection::connect_to_env() else {
        return End::Lost;
    };
    let Ok((globals, mut queue)) = registry_queue_init::<Seen>(&connection) else {
        return End::Lost;
    };
    // Version 1 has all that is used here.
    if globals
        .bind::<Manager, _, _>(&queue.handle(), 1..=3, ())
        .is_err()
    {
        return End::NotOffered;
    }
    let mut seen = Seen {
        windows: Windows::default(),
        sink: sink.clone(),
        over: false,
    };
    sink.state(FrontState::Watching);
    loop {
        if queue.dispatch_pending(&mut seen).is_err() || queue.flush().is_err() || seen.over {
            return End::Lost;
        }
        let Some(reading) = queue.prepare_read() else {
            // More came in meanwhile.
            continue;
        };
        match stop.wait(reading.connection_fd()) {
            Ok(Woke::Ready) => {}
            Ok(Woke::Stop) => return End::Stopped,
            Err(_) => return End::Lost,
        }
        if let Err(error) = reading.read()
            && !nothing_yet(&error)
        {
            return End::Lost;
        }
    }
}

fn nothing_yet(error: &wayland_client::backend::WaylandError) -> bool {
    matches!(error, wayland_client::backend::WaylandError::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock)
}

struct Seen {
    windows: Windows<ObjectId>,
    sink: Sink,
    /// The desktop ended the list.
    over: bool,
}

/// What the windows said of themselves.
struct Windows<Id> {
    all: HashMap<Id, One>,
    /// The one that was active last.
    active: Option<Id>,
}

impl<Id> Default for Windows<Id> {
    fn default() -> Self {
        Self {
            all: HashMap::new(),
            active: None,
        }
    }
}

#[derive(Default)]
struct One {
    program: Option<String>,
    active: bool,
}

/// The most windows that are followed: how many there are is up to the desktop.
const MOST: usize = 4096;

impl<Id: Eq + std::hash::Hash + Clone> Windows<Id> {
    fn one(&mut self, id: Id) -> Option<&mut One> {
        if self.all.len() >= MOST && !self.all.contains_key(&id) {
            return None;
        }
        Some(self.all.entry(id).or_default())
    }

    fn program(&mut self, id: Id, name: String) {
        if let Some(one) = self.one(id) {
            one.program = Some(name);
        }
    }

    fn state(&mut self, id: Id, state: &[u8]) {
        let active = state
            .as_chunks::<4>()
            .0
            .iter()
            .any(|n| u32::from_ne_bytes(*n) == ACTIVATED);
        if let Some(one) = self.one(id) {
            one.active = active;
        }
    }

    /// What it said holds now. The program that came to the front with it.
    fn done(&mut self, id: &Id) -> Option<&str> {
        let one = self.all.get(id)?;
        if !one.active {
            if self.active.as_ref() == Some(id) {
                self.active = None;
            }
            return None;
        }
        let name = one.program.as_deref()?;
        if self.active.as_ref() == Some(id) {
            return None;
        }
        self.active = Some(id.clone());
        Some(name)
    }

    fn closed(&mut self, id: &Id) {
        self.all.remove(id);
        if self.active.as_ref() == Some(id) {
            self.active = None;
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Seen {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<Manager, ()> for Seen {
    fn event(
        seen: &mut Self,
        _: &Manager,
        event: ManagerEvent,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, ManagerEvent::Finished) {
            seen.over = true;
        }
    }

    event_created_child!(Seen, Manager, [EVT_TOPLEVEL_OPCODE => (Window, ())]);
}

impl Dispatch<Window, ()> for Seen {
    fn event(
        seen: &mut Self,
        window: &Window,
        event: WindowEvent,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = window.id();
        if let WindowEvent::AppId { app_id } = event {
            seen.windows.program(id, app_id);
        } else if let WindowEvent::State { state } = event {
            seen.windows.state(id, &state);
        } else if matches!(event, WindowEvent::Done) {
            if let Some(name) = seen.windows.done(&id) {
                seen.sink.program(name);
            }
        } else if matches!(event, WindowEvent::Closed) {
            seen.windows.closed(&id);
            window.destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(all: &[u32]) -> Vec<u8> {
        all.iter().flat_map(|n| n.to_ne_bytes()).collect()
    }

    // derived-doc: the protocol file (above): what is sent holds from `done` on; 0 is maximized, 2 activated.
    #[test]
    fn the_activated_window_names_the_program_once_done_says_so() {
        let mut windows = Windows::default();
        windows.program(1, "foot".to_owned());
        windows.state(1, &state(&[0, 2]));
        assert_eq!(windows.done(&1), Some("foot"));
        // A new title, or a size: still the same.
        assert_eq!(windows.done(&1), None);
        windows.program(2, "org.blender.Blender".to_owned());
        windows.state(2, &state(&[0]));
        assert_eq!(windows.done(&2), None, "not activated");
        windows.state(1, &state(&[]));
        assert_eq!(windows.done(&1), None);
        windows.state(2, &state(&[2]));
        assert_eq!(windows.done(&2), Some("org.blender.Blender"));
        windows.closed(&2);
        windows.state(1, &state(&[2]));
        assert_eq!(windows.done(&1), Some("foot"));
    }

    #[test]
    fn a_window_without_a_name_and_an_odd_state_say_nothing() {
        let mut windows = Windows::default();
        windows.state(1, &state(&[2]));
        assert_eq!(windows.done(&1), None);
        windows.state(1, &[2, 0]);
        windows.program(1, "foot".to_owned());
        assert_eq!(windows.done(&1), None);
    }
}
