//! The program in front of an X11 desktop.
//!
//! derived-doc: the window manager names the active window in the root window's `_NET_ACTIVE_WINDOW` and lists what it
//! supports in `_NET_SUPPORTED` (Extended Window Manager Hints 1.5,
//! <https://specifications.freedesktop.org/wm-spec/latest/ar01s03.html>); `WM_CLASS` is two strings, each ended by a
//! zero byte: the instance and the class of the program (ICCCM 2.0, 4.1.2.5,
//! <https://www.x.org/releases/X11R7.6/doc/xorg-docs/specs/ICCCM/icccm.html>). Read 2026-12-24.

use std::os::fd::AsFd;

use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt, EventMask, Window,
};
use x11rb::rust_connection::RustConnection;

use super::linux::{End, Stop, Woke};
use super::{FrontState, Sink};

/// The most that is read of a property, in units of four bytes.
const MOST: u32 = 1024;

pub(super) fn run(sink: &Sink, stop: &Stop) -> End {
    let Ok((connection, screen)) = RustConnection::connect(None) else {
        return End::Lost;
    };
    let Some(root) = connection.setup().roots.get(screen).map(|s| s.root) else {
        return End::Lost;
    };
    follow(&connection, root, sink, stop).unwrap_or(End::Lost)
}

fn follow(
    connection: &RustConnection,
    root: Window,
    sink: &Sink,
    stop: &Stop,
) -> Result<End, ReplyError> {
    let atom = |name: &[u8]| -> Result<Atom, ReplyError> {
        Ok(connection.intern_atom(false, name)?.reply()?.atom)
    };
    let active = atom(b"_NET_ACTIVE_WINDOW")?;
    let supported = atom(b"_NET_SUPPORTED")?;
    // Before the first reading, so that no change is missed between the two.
    let changes = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    connection
        .change_window_attributes(root, &changes)?
        .check()?;
    if !numbers(connection, root, supported, AtomEnum::ATOM)?.contains(&active) {
        return Ok(End::NotOffered);
    }
    sink.state(FrontState::Watching);
    look(connection, root, active, sink)?;
    loop {
        while let Some(event) = connection.poll_for_event()? {
            if let Event::PropertyNotify(change) = event
                && change.atom == active
            {
                look(connection, root, active, sink)?;
            }
        }
        match stop.wait(connection.stream().as_fd()) {
            Ok(Woke::Ready) => {}
            Ok(Woke::Stop) => return Ok(End::Stopped),
            Err(_) => return Ok(End::Lost),
        }
    }
}

fn look(
    connection: &RustConnection,
    root: Window,
    active: Atom,
    sink: &Sink,
) -> Result<(), ReplyError> {
    let windows = numbers(connection, root, active, AtomEnum::WINDOW)?;
    // 0: no window is active.
    let Some(window) = windows.first().copied().filter(|w| *w != 0) else {
        return Ok(());
    };
    let class = connection
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, MOST)?
        .reply();
    match class {
        Ok(class) => {
            if let Some(name) = program(&class.value) {
                sink.program(&name);
            }
            Ok(())
        }
        // The window is gone already.
        Err(ReplyError::X11Error(_)) => Ok(()),
        Err(lost @ ReplyError::ConnectionError(_)) => Err(lost),
    }
}

fn numbers(
    connection: &RustConnection,
    window: Window,
    property: Atom,
    kind: AtomEnum,
) -> Result<Vec<u32>, ReplyError> {
    let reply = connection
        .get_property(false, window, property, kind, 0, MOST)?
        .reply()?;
    Ok(reply.value32().map_or_else(Vec::new, Iterator::collect))
}

/// The class in a `WM_CLASS`; the instance when it has no class.
fn program(value: &[u8]) -> Option<String> {
    let mut parts = value.split(|b| *b == 0).filter(|p| !p.is_empty());
    let instance = parts.next()?;
    let name = parts.next().unwrap_or(instance);
    // Latin-1, the encoding of STRING.
    Some(name.iter().copied().map(char::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: ICCCM 4.1.2.5 (above); "xterm" and "XTerm" are its own example of the two.
    #[test]
    fn the_class_names_the_program() {
        assert_eq!(program(b"xterm\0XTerm\0").as_deref(), Some("XTerm"));
        assert_eq!(program(b"xterm\0").as_deref(), Some("xterm"));
        assert_eq!(program(b"caf\xe9\0\0").as_deref(), Some("caf\u{e9}"));
        assert_eq!(program(b"\0\0"), None);
        assert_eq!(program(b""), None);
    }
}
