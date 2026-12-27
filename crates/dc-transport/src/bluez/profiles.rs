//! One BlueZ profile registration per service, shared by the devices that use it.
//!
//! BlueZ refuses a second registration of a UUID, also from the same program (derived-doc:
//! bluez `fc302ab` src/profile.c `register_profile`, "UUID already registered"). A registration
//! per link therefore let only one of two connected devices with the same service open: the
//! other showed "another app is using the device's control channel", and the app was us. A user
//! with two WH-1000XM3 connected met the same limit in another client
//! (mos9527/SonyHeadphonesClient issue 47, read 2026-12-21).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use bluer::rfcomm::{ConnectRequest, Profile, ProfileHandle, ReqError, Role};
use bluer::{Address, Session, Uuid};
use futures_util::stream::StreamExt as _;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use super::{Stage, map_bluer_error};
use crate::TransportError;

/// Requests waiting for one device's link; it takes one and refuses the rest.
const REQUEST_CAPACITY: usize = 4;

/// Which link gets the connection requests of which device.
#[derive(Debug)]
struct Routes<T>(Mutex<BTreeMap<[u8; 6], mpsc::Sender<T>>>);

impl<T> Routes<T> {
    fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    fn map(&self) -> MutexGuard<'_, BTreeMap<[u8; 6], mpsc::Sender<T>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` while a link of ours to the same device still holds the service.
    fn add(&self, address: [u8; 6]) -> Option<mpsc::Receiver<T>> {
        let mut map = self.map();
        if map.contains_key(&address) {
            return None;
        }
        let (tx, rx) = mpsc::channel(REQUEST_CAPACITY);
        map.insert(address, tx);
        Some(rx)
    }

    fn remove(&self, address: [u8; 6]) {
        self.map().remove(&address);
    }

    /// Hands `request` to the device's link, or gives it back when nobody waits for it.
    fn deliver(&self, address: [u8; 6], request: T) -> Result<(), T> {
        match self.map().get(&address) {
            Some(tx) => tx.try_send(request).map_err(|e| match e {
                mpsc::error::TrySendError::Full(r) | mpsc::error::TrySendError::Closed(r) => r,
            }),
            None => Err(request),
        }
    }
}

/// A registered profile. BlueZ unregisters it when the last link using it is gone.
struct Shared {
    routes: Arc<Routes<ConnectRequest>>,
    router: AbortHandle,
}

impl Drop for Shared {
    fn drop(&mut self) {
        // Drops the `ProfileHandle`, which unregisters.
        self.router.abort();
    }
}

/// The registrations of this transport.
#[derive(Default)]
pub(super) struct Profiles(tokio::sync::Mutex<BTreeMap<Uuid, Weak<Shared>>>);

impl Profiles {
    /// The client profile for `uuid`, for one link to `address`; registered if no link uses it yet.
    ///
    /// Dropping the future does not cut the registration short (see [`to_the_end`]).
    ///
    /// # Errors
    /// [`TransportError::ProfileBusy`] when another program registered the UUID, or when a link
    /// of ours to this device is still open.
    pub(super) async fn acquire(
        self: Arc<Self>,
        session: Session,
        uuid: Uuid,
        address: Address,
    ) -> Result<Registration, TransportError> {
        to_the_end(async move { self.share(&session, uuid, address).await }).await
    }

    /// Has the next link register anew: the service that knew the registrations is gone. Links that are open keep theirs.
    pub(super) async fn forget(&self) {
        self.0.lock().await.clear();
    }

    async fn share(
        &self,
        session: &Session,
        uuid: Uuid,
        address: Address,
    ) -> Result<Registration, TransportError> {
        // Held while registering, so two devices never register one UUID twice.
        let mut profiles = self.0.lock().await;
        let live = profiles
            .get(&uuid)
            .and_then(Weak::upgrade)
            .filter(|shared| !shared.router.is_finished());
        let shared = if let Some(shared) = live {
            shared
        } else {
            let handle = register(session, uuid).await?;
            let routes = Arc::new(Routes::new());
            let task = tokio::spawn(route(handle, Arc::clone(&routes))).abort_handle();
            let shared = Arc::new(Shared {
                routes,
                router: task,
            });
            profiles.insert(uuid, Arc::downgrade(&shared));
            shared
        };
        let requests = shared
            .routes
            .add(address.0)
            .ok_or(TransportError::ProfileBusy)?;
        Ok(Registration {
            requests,
            address: address.0,
            shared,
        })
    }
}

/// Runs `work` in a task of its own, to its end even when nobody waits for it any more; its result
/// is dropped then.
///
/// `BlueZ` keeps a registration whose caller left before the answer, and bluer makes the guard that
/// unregisters only after it (derived-doc: bluer 0.17.4 src/rfcomm/profile.rs `register`). Every
/// later open of that service then failed as "used by another app", until the app was started again.
async fn to_the_end<T: Send + 'static>(
    work: impl Future<Output = Result<T, TransportError>> + Send + 'static,
) -> Result<T, TransportError> {
    tokio::spawn(work)
        .await
        .map_err(|_| TransportError::Os("registering the profile was cut short".to_owned()))?
}

async fn register(session: &Session, uuid: Uuid) -> Result<ProfileHandle, TransportError> {
    session
        .register_profile(Profile {
            uuid,
            name: Some("device-center".to_owned()),
            role: Some(Role::Client),
            require_authentication: Some(false),
            require_authorization: Some(false),
            auto_connect: Some(false),
            ..Profile::default()
        })
        .await
        .map_err(|e| map_bluer_error(&e, Stage::Register))
}

/// Hands each connection request to its device's link; one nobody asked for is refused.
async fn route(mut handle: ProfileHandle, routes: Arc<Routes<ConnectRequest>>) {
    while let Some(request) = handle.next().await {
        if let Err(request) = routes.deliver(request.device().0, request) {
            request.reject(ReqError::Rejected);
        }
    }
}

/// One link's share of a registered profile. Dropping it ends the share.
pub(super) struct Registration {
    requests: mpsc::Receiver<ConnectRequest>,
    address: [u8; 6],
    shared: Arc<Shared>,
}

impl Registration {
    /// The next connection BlueZ offers for this link's device; `None` once BlueZ released the
    /// profile.
    pub(super) async fn next(&mut self) -> Option<ConnectRequest> {
        self.requests.recv().await
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.shared.routes.remove(self.address);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 6] = [2, 0, 0, 0, 0, 1];
    const B: [u8; 6] = [2, 0, 0, 0, 0, 2];

    #[test]
    fn two_devices_share_one_service_and_each_gets_its_own_connection() {
        // Behaviour defined here: see the module text.
        let routes = Routes::new();
        let mut a = routes.add(A).unwrap();
        let mut b = routes.add(B).unwrap();
        assert_eq!(routes.deliver(B, "for b"), Ok(()));
        assert_eq!(routes.deliver(A, "for a"), Ok(()));
        assert_eq!(a.try_recv(), Ok("for a"));
        assert_eq!(b.try_recv(), Ok("for b"));
        assert!(a.try_recv().is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_registration_nobody_waits_for_is_finished_and_given_back() {
        // provenance: derived-doc, bluer 0.17.4 src/rfcomm/profile.rs `register`: only a finished
        // registration has the guard that unregisters. The value stands for that guard.
        struct Guard(mpsc::UnboundedSender<&'static str>);
        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = self.0.send("unregistered");
            }
        }
        let (tx, mut seen) = mpsc::unbounded_channel();
        let work = to_the_end(async move {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            let _ = tx.send("registered");
            Ok(Guard(tx))
        });
        let waited = tokio::time::timeout(std::time::Duration::from_secs(1), work).await;
        assert!(waited.is_err());
        assert_eq!(seen.recv().await, Some("registered"));
        assert_eq!(seen.recv().await, Some("unregistered"));
    }

    #[test]
    fn a_connection_nobody_waits_for_is_given_back_to_be_refused() {
        let routes = Routes::new();
        assert_eq!(routes.deliver(A, 1), Err(1));
        let a = routes.add(A).unwrap();
        assert!(routes.add(A).is_none(), "one link per device and service");
        drop(a);
        assert_eq!(routes.deliver(A, 2), Err(2));
        routes.remove(A);
        assert!(routes.add(A).is_some());
    }
}
