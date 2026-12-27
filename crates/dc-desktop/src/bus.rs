//! The bus for code that waits: `zbus` has only async calls since version 6, and everything here runs on threads of its own.
//!
//! Each call is one [`zbus::block_on`]. Between two of them a thread of `zbus` looks after the connection, so signals are kept
//! and our own objects answer meanwhile. None of these may be called from inside a method of an object that we serve: it would wait for
//! itself, and `zbus` panics there.

use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::export::futures_core::Stream;
use zbus::{DBusError as _, DynamicType, Message, MessageStream, Type, block_on};

/// The standard name of the error a program answered with; `None` for a failure of another kind.
///
/// `zbus` has the well-known ones as a type of their own and every other by its name, so both are looked at here, and only here.
pub(crate) fn error_name(error: &zbus::Error) -> Option<String> {
    if let zbus::Error::FDO(known) = error {
        Some(known.name().as_str().to_owned())
    } else if let zbus::Error::MethodError(name, ..) = error {
        Some(name.as_str().to_owned())
    } else {
        None
    }
}

/// Which bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    /// The person's session.
    Session,
    /// The whole computer.
    System,
}

/// A connection to a bus. Each clone is the same connection.
#[derive(Debug, Clone)]
pub(crate) struct Connection(zbus::Connection);

impl Connection {
    /// Connects. With a `limit`, a call that hangs gives up after it.
    pub(crate) fn open(which: Which, limit: Option<Duration>) -> zbus::Result<Self> {
        let builder = match which {
            Which::Session => zbus::connection::Builder::session(),
            Which::System => zbus::connection::Builder::system(),
        };
        let builder = match limit {
            Some(limit) => builder.method_timeout(limit),
            None => builder,
        };
        block_on(builder.build()).map(Self)
    }

    /// Two that talk with each other, without a bus.
    #[cfg(test)]
    pub(crate) fn pair() -> (Self, Self) {
        let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let guid = zbus::Guid::generate();
            let builder = zbus::connection::Builder::unix_stream(a).server(guid);
            Self(block_on(builder.p2p().build()).unwrap())
        });
        let builder = zbus::connection::Builder::unix_stream(b).p2p();
        let client = Self(block_on(builder.build()).unwrap());
        (client, server.join().unwrap())
    }

    /// Calls `method`, as (interface, name), of the object `path` of `destination`.
    pub(crate) fn call<B: Serialize + DynamicType>(
        &self,
        destination: &str,
        path: &str,
        (interface, name): (&str, &str),
        body: &B,
    ) -> zbus::Result<Message> {
        block_on(
            self.0
                .call_method(Some(destination), path, Some(interface), name, body),
        )
    }

    /// The name the bus gave this connection.
    pub(crate) fn unique_name(&self) -> Option<String> {
        self.0.unique_name().map(ToString::to_string)
    }

    /// Serves `object` at `path`.
    pub(crate) fn serve<I: zbus::object_server::Interface>(
        &self,
        path: &str,
        object: I,
    ) -> zbus::Result<()> {
        block_on(self.0.object_server().at(path, object)).map(drop)
    }

    /// Every message that comes from now on.
    pub(crate) fn messages(&self) -> Signals<MessageStream> {
        Signals(Box::pin(MessageStream::from(&self.0)))
    }

    /// The messages that `rule` asks the bus for, of which `most` may wait.
    pub(crate) fn matching(
        &self,
        rule: zbus::MatchRule<'static>,
        most: std::num::NonZeroUsize,
    ) -> zbus::Result<Signals<MessageStream>> {
        let stream = block_on(MessageStream::for_match_rule(rule, &self.0, Some(most)))?;
        Ok(Signals(Box::pin(stream)))
    }

    /// Whether the connection has ended: nothing gets through any more.
    pub(crate) fn has_ended(&self) -> bool {
        self.0.is_closed()
    }

    /// Waits until the connection has ended, by whoever.
    pub(crate) fn wait_for_end(&self) {
        block_on(self.0.closed());
    }

    /// Has the connection end when the program `name` ends, or is replaced by a new one.
    pub(crate) fn end_with(&self, name: &'static str) -> zbus::Result<()> {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.DBus")
            .member("NameOwnerChanged")
            .arg(0, name)
            .build()?;
        let changes = self.matching(rule, std::num::NonZeroUsize::MIN)?;
        let bus = self.clone();
        let follows = move || {
            for change in changes.flatten() {
                let owners = change.body().deserialize::<(String, String, String)>();
                // One that starts had no owner before.
                if owners.is_ok_and(|(_, before, _)| !before.is_empty()) {
                    return bus.close();
                }
            }
        };
        std::thread::Builder::new()
            .name("dc-bus-name".to_owned())
            .spawn(follows)
            .map(drop)
            .map_err(|e| zbus::Error::InputOutput(Arc::new(e)))
    }

    /// Ends the connection, and with it every [`Signals`] of it.
    pub(crate) fn close(&self) {
        // It is not used any more, whatever comes of it.
        let _ended = block_on(self.0.clone().close());
    }
}

/// A connection that is opened again after it ended. What was asked meanwhile is not sent later.
pub(crate) struct Kept {
    open: Box<dyn Fn() -> zbus::Result<Connection> + Send + Sync>,
    now: Mutex<Connection>,
}

impl Kept {
    /// `open` is asked at once, and again each time the connection has ended.
    pub(crate) fn new(
        open: impl Fn() -> zbus::Result<Connection> + Send + Sync + 'static,
    ) -> zbus::Result<Self> {
        let now = Mutex::new(open()?);
        let open = Box::new(open);
        Ok(Self { open, now })
    }

    /// The connection to use now.
    pub(crate) fn get(&self) -> zbus::Result<Connection> {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        if now.has_ended() {
            *now = (self.open)()?;
        }
        Ok(now.clone())
    }
}

/// What comes over a connection. Asking for the next one waits for it; it ends when the connection does.
pub(crate) struct Signals<S>(Pin<Box<S>>);

impl<S: Stream> Iterator for Signals<S> {
    type Item = S::Item;

    fn next(&mut self) -> Option<S::Item> {
        block_on(std::future::poll_fn(|context| {
            self.0.as_mut().poll_next(context)
        }))
    }
}

impl<S: Stream> Signals<S> {
    /// The stream itself, for a wait that can end before something comes.
    pub(crate) fn stream(&mut self) -> Pin<&mut S> {
        self.0.as_mut()
    }
}

/// An interface of an object of another program.
#[derive(Debug, Clone)]
pub(crate) struct Proxy(zbus::Proxy<'static>);

impl Proxy {
    pub(crate) fn new(
        bus: &Connection,
        destination: &'static str,
        path: String,
        interface: &'static str,
    ) -> zbus::Result<Self> {
        block_on(zbus::Proxy::new(&bus.0, destination, path, interface)).map(Self)
    }

    pub(crate) fn call_method<B: Serialize + DynamicType>(
        &self,
        name: &str,
        body: &B,
    ) -> zbus::Result<Message> {
        block_on(self.0.call_method(name, body))
    }

    pub(crate) fn call<B, R>(&self, name: &str, body: &B) -> zbus::Result<R>
    where
        B: Serialize + DynamicType,
        R: DeserializeOwned + Type,
    {
        self.call_method(name, body)?.body().deserialize()
    }

    /// A number among its properties.
    pub(crate) fn number(&self, name: &str) -> zbus::Result<u32> {
        block_on(self.0.get_property(name))
    }

    /// The signal `name` of it, from now on.
    pub(crate) fn signal(
        &self,
        name: &'static str,
    ) -> zbus::Result<Signals<zbus::proxy::SignalStream<'static>>> {
        block_on(self.0.receive_signal(name)).map(|s| Signals(Box::pin(s)))
    }

    /// Every signal of it, from now on.
    pub(crate) fn signals(&self) -> zbus::Result<Signals<zbus::proxy::SignalStream<'static>>> {
        block_on(self.0.receive_all_signals()).map(|s| Signals(Box::pin(s)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    // derived-doc: the D-Bus specification, `org.freedesktop.DBus.NameOwnerChanged` (name, old owner, new owner; empty for none).
    #[test]
    fn a_connection_can_end_with_the_program_it_is_for() {
        let (ours, theirs) = Connection::pair();
        ours.end_with("org.example.Portal").unwrap();
        let changed = |name: &str, old: &str, new: &str| {
            let (path, interface) = ("/org/freedesktop/DBus", "org.freedesktop.DBus");
            let body = (name, old, new);
            let sent =
                theirs
                    .0
                    .emit_signal(None::<&str>, path, interface, "NameOwnerChanged", &body);
            block_on(sent).unwrap();
        };
        let ends_soon = |limit: u64| {
            let began = std::time::Instant::now();
            while !ours.has_ended() && began.elapsed() < Duration::from_millis(limit) {
                std::thread::sleep(Duration::from_millis(5));
            }
            ours.has_ended()
        };
        // It starts, and another program ends.
        changed("org.example.Portal", "", ":1.7");
        changed("org.example.Other", ":1.8", "");
        assert!(!ends_soon(200));
        changed("org.example.Portal", ":1.7", "");
        assert!(ends_soon(20_000));
    }

    #[test]
    fn a_connection_that_ended_is_opened_again_when_it_is_needed() {
        let opened = Arc::new(AtomicUsize::new(0));
        let others = Arc::new(Mutex::new(Vec::new()));
        let (count, ends) = (Arc::clone(&opened), Arc::clone(&others));
        let kept = Kept::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            let (ours, other) = Connection::pair();
            ends.lock().unwrap().push(other);
            Ok(ours)
        });
        let kept = kept.unwrap();
        let first = kept.get().unwrap();
        assert_eq!(opened.load(Ordering::Relaxed), 1);
        others.lock().unwrap()[0].close();
        first.wait_for_end();
        assert!(!kept.get().unwrap().has_ended());
        assert_eq!(opened.load(Ordering::Relaxed), 2);
    }

    // derived-upstream: zbus 6.9.0 `src/connection/mod.rs` L540-L542: "error replies whose name is defined by fdo::Error are returned as
    // Error::FDO, and all other error replies as Error::MethodError". Before version 6 all of them were the second.
    #[test]
    fn a_well_known_error_has_its_name_like_every_other() {
        let known = zbus::fdo::Error::ServiceUnknown(String::new());
        let known = zbus::Error::FDO(Box::new(known));
        let name = "org.freedesktop.DBus.Error.ServiceUnknown";
        assert_eq!(error_name(&known).as_deref(), Some(name));
        assert_eq!(error_name(&zbus::Error::InvalidReply), None);
    }
}
