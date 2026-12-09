//! The pure rule that lets a device go when macOS dropped its audio while our control channel
//! holds its link up.
//!
//! When the user disconnects headphones from the Bluetooth menu or System Settings, macOS drops
//! the audio profiles (hands-free, AVRCP, A2DP). Our RFCOMM control channel keeps the bare ACL
//! link up, so IOBluetooth still reports the device connected, sends no disconnect notification,
//! and the buds never really disconnect (observed: macOS 26, Galaxy Buds Pro, owner's Mac,
//! 2026-12-09: bluetoothd disconnected the three profiles with result 0, `system_profiler` showed
//! `Services: 0x800000 < ACL >`, `dcx list` still showed the device connected, and quitting the
//! app dropped the link at once).
//!
//! The signal is Core Audio: while macOS has a device's audio connected, the device list holds a
//! Bluetooth audio device whose unique id begins with the device's address
//! (`aa-bb-cc-dd-ee-ff:output`, as `dc-desktop-macos` reads it). The rule, per address:
//! - It acts only on a device whose audio it has seen on this connection ("heard"). A device that
//!   never had audio on the Mac (a control-only link, or the app starting while the link is
//!   already ACL-only) is never let go: there is no evidence (rule A1).
//! - Audio missing while we hold a channel to the device starts a wait of [`AUDIO_SETTLE`]; audio
//!   seen again ends it (the buds switching between hands-free and A2DP). A reading that could
//!   not be made ends it too, since nothing then shows the audio stayed away.
//! - Still missing after the wait: the device is released. The release is latched before the
//!   caller acts on it, so the caller can report the device disconnected, then close its
//!   channels, and a listing or open made after that sees the latch.
//! - The latch holds until IOBluetooth reports the link itself connecting or disconnecting, or
//!   the audio comes back (the user connected it again while something else held the link).
//!
//! The backend reads Core Audio on its power poll, only while it holds a channel or a release is
//! latched (rule D9).

use crate::addr::parse_address_string;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// How long a device's audio must stay missing before the device is released. Our choice, not a
/// measured figure: longer than a switch between the hands-free and A2DP audio devices is
/// expected to take (`pending`: the owner's Mac shows how long the device leaves the list during
/// one), short enough that a disconnect from the menu shows within a few seconds.
pub const AUDIO_SETTLE: Duration = Duration::from_secs(4);

/// What the caller does after a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioAction {
    /// macOS dropped this device's audio: report it disconnected, then close our channels to it.
    Release([u8; 6]),
    /// The audio of a released device is back: report it connected.
    Back([u8; 6]),
}

impl AudioAction {
    /// The device it is about.
    #[must_use]
    pub fn addr(&self) -> [u8; 6] {
        match *self {
            Self::Release(addr) | Self::Back(addr) => addr,
        }
    }
}

/// The address at the start of a Core Audio unique id (`aa-bb-cc-dd-ee-ff:output`); `None` for
/// an id that does not begin with one.
#[must_use]
pub fn uid_address(uid: &str) -> Option<[u8; 6]> {
    let addr = parse_address_string(uid.get(..17)?)?;
    match uid.as_bytes().get(17) {
        None | Some(b':') => Some(addr),
        Some(_) => None,
    }
}

/// The addresses of the Bluetooth audio devices in one Core Audio reading, each given as whether
/// it is a Bluetooth device and its unique id if it could be read. `None` when a Bluetooth
/// device's id could not be read or names no address: that device may be any of ours, so the
/// reading shows nothing about which audio is missing.
#[must_use]
pub fn audio_addresses(
    devices: impl IntoIterator<Item = (bool, Option<String>)>,
) -> Option<BTreeSet<[u8; 6]>> {
    let mut out = BTreeSet::new();
    for (bluetooth, uid) in devices {
        if bluetooth {
            out.insert(uid.as_deref().and_then(uid_address)?);
        }
    }
    Some(out)
}

/// One device's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Track {
    /// Its audio was seen.
    Heard,
    /// Its audio was seen, and has been missing since then while we held a channel.
    Missing { since: Instant },
    /// Released: listed as not connected, and not opened, until the latch clears.
    Released,
}

/// The rule's state, per address.
#[derive(Debug, Default)]
pub struct AudioWatch {
    tracks: BTreeMap<[u8; 6], Track>,
}

impl AudioWatch {
    /// Takes in one reading: `audio` as [`audio_addresses`] gave it, `held` the addresses we hold
    /// a channel to (open or opening). Returns what to do, in address order.
    pub fn observe(
        &mut self,
        audio: Option<&BTreeSet<[u8; 6]>>,
        held: &BTreeSet<[u8; 6]>,
        now: Instant,
    ) -> Vec<AudioAction> {
        let Some(audio) = audio else {
            for track in self.tracks.values_mut() {
                if let Track::Missing { .. } = track {
                    *track = Track::Heard;
                }
            }
            return Vec::new();
        };
        let mut actions = Vec::new();
        for &addr in audio {
            if self.tracks.insert(addr, Track::Heard) == Some(Track::Released) {
                actions.push(AudioAction::Back(addr));
            }
        }
        self.tracks.retain(|addr, track| {
            if audio.contains(addr) {
                return true;
            }
            match *track {
                Track::Released => true,
                Track::Heard | Track::Missing { .. } if !held.contains(addr) => false,
                Track::Heard => {
                    *track = Track::Missing { since: now };
                    true
                }
                Track::Missing { since } => {
                    if now.saturating_duration_since(since) >= AUDIO_SETTLE {
                        *track = Track::Released;
                        actions.push(AudioAction::Release(*addr));
                    }
                    true
                }
            }
        });
        actions.sort_by_key(AudioAction::addr);
        actions
    }

    /// IOBluetooth reported the link of `addr` connecting or disconnecting: a new connection
    /// starts with no evidence, and a release no longer holds.
    pub fn link_changed(&mut self, addr: [u8; 6]) {
        self.tracks.remove(&addr);
    }

    /// Whether `addr` is released: listed as not connected, and refused an open.
    #[must_use]
    pub fn released(&self, addr: [u8; 6]) -> bool {
        self.tracks.get(&addr) == Some(&Track::Released)
    }

    /// Whether a reading is needed: a channel is held or a release is latched.
    #[must_use]
    pub fn wanted(&self, held: &BTreeSet<[u8; 6]>) -> bool {
        !held.is_empty() || self.tracks.values().any(|t| *t == Track::Released)
    }
}

#[cfg(test)]
mod tests {
    // Expected values are the rule written in the module documentation (behaviour defined here),
    // except where a test names another source.
    use super::*;

    // Test data uses locally administered addresses (rule E8).
    const A: [u8; 6] = [0x02, 0, 0, 0, 0, 0x01];
    const B: [u8; 6] = [0x02, 0, 0, 0, 0, 0x02];

    const NOTHING: Vec<AudioAction> = Vec::new();

    fn set(addrs: &[[u8; 6]]) -> BTreeSet<[u8; 6]> {
        addrs.iter().copied().collect()
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start.checked_add(Duration::from_millis(ms)).unwrap()
    }

    /// A watch that has heard `A` while holding a channel to it, at `start`.
    fn heard_a(start: Instant) -> AudioWatch {
        let mut watch = AudioWatch::default();
        assert_eq!(watch.observe(Some(&set(&[A])), &set(&[A]), start), NOTHING);
        watch
    }

    #[test]
    fn a_device_whose_audio_was_never_seen_is_never_released() {
        // A control-only link, or the app starting while the link is already ACL-only: no
        // evidence that macOS dropped anything (rule A1).
        let start = Instant::now();
        let mut watch = AudioWatch::default();
        for ms in (0..=60_000).step_by(2_000) {
            assert_eq!(
                watch.observe(Some(&set(&[])), &set(&[A]), at(start, ms)),
                NOTHING
            );
        }
        assert!(!watch.released(A));
    }

    #[test]
    fn audio_missing_for_the_settle_time_while_held_releases_the_device_once() {
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        let held = set(&[A]);
        assert_eq!(watch.observe(Some(&none), &held, at(start, 2_000)), NOTHING);
        assert_eq!(watch.observe(Some(&none), &held, at(start, 5_999)), NOTHING);
        assert!(!watch.released(A));
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 6_000)),
            vec![AudioAction::Release(A)]
        );
        // Latched before the caller closes the channel, so the listing it triggers sees it.
        assert!(watch.released(A));
        // Once.
        assert_eq!(watch.observe(Some(&none), &held, at(start, 8_000)), NOTHING);
        // The channel is closed now; the latch stays.
        assert_eq!(
            watch.observe(Some(&none), &none, at(start, 10_000)),
            NOTHING
        );
        assert!(watch.released(A));
    }

    #[test]
    fn a_flap_shorter_than_the_settle_time_restarts_the_wait() {
        // The buds switching between the hands-free and A2DP audio devices.
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        let held = set(&[A]);
        assert_eq!(watch.observe(Some(&none), &held, at(start, 1_000)), NOTHING);
        assert_eq!(watch.observe(Some(&held), &held, at(start, 3_000)), NOTHING);
        assert_eq!(watch.observe(Some(&none), &held, at(start, 4_000)), NOTHING);
        // 7 s after the first miss, 3 s after the second.
        assert_eq!(watch.observe(Some(&none), &held, at(start, 7_000)), NOTHING);
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 8_000)),
            vec![AudioAction::Release(A)]
        );
    }

    #[test]
    fn an_unreadable_reading_restarts_the_wait() {
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        let held = set(&[A]);
        assert_eq!(watch.observe(Some(&none), &held, at(start, 1_000)), NOTHING);
        assert_eq!(watch.observe(None, &held, at(start, 3_000)), NOTHING);
        assert_eq!(watch.observe(None, &held, at(start, 9_000)), NOTHING);
        assert!(!watch.released(A));
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 11_000)),
            NOTHING
        );
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 15_000)),
            vec![AudioAction::Release(A)]
        );
    }

    #[test]
    fn audio_missing_while_no_channel_is_held_is_left_to_the_os() {
        // Nothing of ours holds the link: IOBluetooth reports the disconnect itself. The device
        // is forgotten, so a channel opened later starts with no evidence.
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        for ms in (2_000..=20_000).step_by(2_000) {
            assert_eq!(watch.observe(Some(&none), &none, at(start, ms)), NOTHING);
        }
        assert!(!watch.released(A));
        for ms in (22_000..=40_000).step_by(2_000) {
            assert_eq!(
                watch.observe(Some(&none), &set(&[A]), at(start, ms)),
                NOTHING
            );
        }
        assert!(!watch.released(A));
    }

    #[test]
    fn audio_seen_before_the_channel_opens_counts() {
        // macOS usually connects the audio first and our open follows.
        let start = Instant::now();
        let mut watch = AudioWatch::default();
        let none = set(&[]);
        assert_eq!(watch.observe(Some(&set(&[A])), &none, start), NOTHING);
        assert_eq!(
            watch.observe(Some(&set(&[A])), &set(&[A]), at(start, 2_000)),
            NOTHING
        );
        assert_eq!(
            watch.observe(Some(&none), &set(&[A]), at(start, 4_000)),
            NOTHING
        );
        assert_eq!(
            watch.observe(Some(&none), &set(&[A]), at(start, 8_000)),
            vec![AudioAction::Release(A)]
        );
    }

    #[test]
    fn audio_back_after_a_release_reports_the_device_back() {
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        let held = set(&[A]);
        watch.observe(Some(&none), &held, at(start, 2_000));
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 6_000)),
            vec![AudioAction::Release(A)]
        );
        assert_eq!(
            watch.observe(Some(&set(&[A])), &none, at(start, 30_000)),
            vec![AudioAction::Back(A)]
        );
        assert!(!watch.released(A));
        // Heard again: a later drop is released again.
        watch.observe(Some(&none), &held, at(start, 32_000));
        assert_eq!(
            watch.observe(Some(&none), &held, at(start, 36_000)),
            vec![AudioAction::Release(A)]
        );
    }

    #[test]
    fn a_link_event_clears_the_release_and_the_evidence() {
        let start = Instant::now();
        let mut watch = heard_a(start);
        let none = set(&[]);
        let held = set(&[A]);
        watch.observe(Some(&none), &held, at(start, 2_000));
        watch.observe(Some(&none), &held, at(start, 6_000));
        assert!(watch.released(A));
        // Our channel closed and the ACL dropped: IOBluetooth's disconnect notification.
        watch.link_changed(A);
        assert!(!watch.released(A));
        // A new connection whose audio never shows is not released.
        for ms in (8_000..=30_000).step_by(2_000) {
            assert_eq!(watch.observe(Some(&none), &held, at(start, ms)), NOTHING);
        }
        assert!(!watch.released(A));
    }

    #[test]
    fn devices_are_followed_one_by_one() {
        let start = Instant::now();
        let mut watch = AudioWatch::default();
        let both = set(&[A, B]);
        watch.observe(Some(&both), &both, start);
        watch.observe(Some(&set(&[B])), &both, at(start, 2_000));
        assert_eq!(
            watch.observe(Some(&set(&[B])), &both, at(start, 6_000)),
            vec![AudioAction::Release(A)]
        );
        assert!(!watch.released(B));
        watch.observe(Some(&set(&[])), &both, at(start, 8_000));
        assert_eq!(
            watch.observe(Some(&set(&[A])), &both, at(start, 12_000)),
            vec![AudioAction::Back(A), AudioAction::Release(B)]
        );
    }

    #[test]
    fn a_reading_is_wanted_only_while_a_channel_is_held_or_a_release_latched() {
        let start = Instant::now();
        let mut watch = AudioWatch::default();
        assert!(!watch.wanted(&set(&[])));
        assert!(watch.wanted(&set(&[A])));
        watch.observe(Some(&set(&[A])), &set(&[A]), start);
        watch.observe(Some(&set(&[])), &set(&[A]), at(start, 2_000));
        watch.observe(Some(&set(&[])), &set(&[A]), at(start, 6_000));
        assert!(watch.released(A));
        assert!(watch.wanted(&set(&[])));
    }

    // `pending` (rule A6): the unique-id shape is the one `dc-desktop-macos` already reads the
    // default output's address from (`output.rs`); Apple documents no format. The owner's
    // checklist row M-22 confirms it on a Mac.
    #[test]
    fn a_unique_id_gives_the_address_it_begins_with() {
        assert_eq!(uid_address("02-00-00-00-00-01:output"), Some(A));
        assert_eq!(uid_address("02-00-00-00-00-01:input"), Some(A));
        assert_eq!(uid_address("02:00:00:00:00:01"), Some(A));
        assert_eq!(uid_address("BuiltInSpeakerDevice"), None);
        assert_eq!(uid_address("02-00-00-00-00"), None);
        assert_eq!(uid_address("02-00-00-00-00-0g:output"), None);
        assert_eq!(uid_address("02-00-00-00-00-01x"), None);
    }

    #[test]
    fn a_reading_lists_the_bluetooth_audio_devices_by_address() {
        let devices = vec![
            (true, Some("02-00-00-00-00-01:output".to_owned())),
            (true, Some("02-00-00-00-00-01:input".to_owned())),
            (true, Some("02-00-00-00-00-02:output".to_owned())),
            (false, Some("BuiltInSpeakerDevice".to_owned())),
            (false, None),
        ];
        assert_eq!(audio_addresses(devices), Some(set(&[A, B])));
        assert_eq!(audio_addresses(Vec::new()), Some(set(&[])));
    }

    #[test]
    fn a_bluetooth_device_whose_address_cannot_be_read_makes_the_reading_unknown() {
        // It may be the device whose audio looks missing (rule A1).
        let unread = vec![
            (true, Some("02-00-00-00-00-01:output".to_owned())),
            (true, None),
        ];
        assert_eq!(audio_addresses(unread), None);
        let unnamed = vec![(true, Some("SomeBluetoothThing".to_owned()))];
        assert_eq!(audio_addresses(unnamed), None);
    }
}
