//! What may be sent to a mouse or keyboard, and what must never be.
//!
//! [`Frame::new`] is the only way to make a [`Frame`], and the access code sends nothing else. It takes only
//! a report that is, byte for byte, one its family lists as [`Sent`]: a wrong builder cannot get past it.

use thiserror::Error;

use super::{Family, razer, rongyuan};

/// One independent source of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof {
    /// Project, file and line, with the commit.
    pub url: &'static str,
    /// Whether it was seen on a real device (a capture, a log, or tried by its owner).
    pub real: bool,
}

/// A command we send. None changes a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Its number in the family's own numbering: Razer, class and id; `RongYuan`, the command byte.
    pub command: u16,
    /// What it asks.
    pub name: &'static str,
    /// Two independent sources, at least one of them from a real device.
    pub proofs: [Proof; 2],
}

/// A command that must never be sent from here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeverSent {
    /// Its number, as in [`Sent::command`].
    pub command: u16,
    /// What it is called.
    pub name: &'static str,
    /// Why not.
    pub why: &'static str,
}

/// The guard refused a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("this report is not one that may be sent to the device")]
pub struct Refused;

/// A feature report without number that may be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame(Vec<u8>);

impl Frame {
    /// Checks `bytes`, the report without its number, against the lists of `family`.
    ///
    /// # Errors
    /// [`Refused`] when it is not exactly a listed one.
    pub fn new(family: Family, bytes: Vec<u8>) -> Result<Self, Refused> {
        if allowed(family, &bytes) {
            Ok(Self(bytes))
        } else {
            Err(Refused)
        }
    }

    /// The report, without its number.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// What is sent to a family.
#[must_use]
pub fn sent(family: Family) -> &'static [Sent] {
    match family {
        Family::Razer => razer::SENT,
        Family::RongYuan => rongyuan::SENT,
    }
}

/// What must never be sent to a family.
#[must_use]
pub fn never_sent(family: Family) -> &'static [NeverSent] {
    match family {
        Family::Razer => razer::NEVER_SENT,
        Family::RongYuan => rongyuan::NEVER_SENT,
    }
}

/// Whether `bytes` is exactly a report on the family's list.
#[must_use]
pub fn allowed(family: Family, bytes: &[u8]) -> bool {
    let command = match family {
        Family::Razer => razer::command_of(bytes),
        Family::RongYuan => rongyuan::command_of(bytes),
    };
    command.is_some_and(|c| {
        sent(family).iter().any(|s| s.command == c)
            && !never_sent(family).iter().any(|n| n.command == c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAMILIES: [Family; 2] = [Family::Razer, Family::RongYuan];

    #[test]
    fn every_command_has_two_sources_and_one_of_a_real_device() {
        for family in FAMILIES {
            for s in sent(family) {
                let owner = |url: &str| url.split('/').nth(3).map(str::to_owned);
                assert!(s.proofs.iter().any(|p| p.real), "{}", s.name);
                assert_ne!(owner(s.proofs[0].url), owner(s.proofs[1].url), "{}", s.name);
                for p in s.proofs {
                    assert!(p.url.starts_with("https://github.com/"), "{}", p.url);
                }
                assert!(never_sent(family).iter().all(|n| n.command != s.command));
            }
        }
    }

    #[test]
    fn nothing_else_becomes_a_frame() {
        for family in FAMILIES {
            for bytes in [vec![], vec![0; 64], vec![0; 90], vec![0xFF; 90]] {
                assert_eq!(Frame::new(family, bytes), Err(Refused));
            }
        }
    }
}
