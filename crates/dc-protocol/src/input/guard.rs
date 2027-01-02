//! What may be sent to a mouse or keyboard, and what must never be.
//!
//! Only this module makes a [`Frame`], and the access code sends nothing else. Each constructor takes only
//! a report that is, byte for byte, one its family lists as [`Sent`]. Screen and Wooting reports check the model and any firmware restrictions.

use thiserror::Error;

use super::{
    Family, asus, atk, aula, corsair, glorious, lamzu, logitech, mchose, mchose_he, ninjutso,
    rapoo, razer, rongyuan, steelseries, via, wooting,
};

/// One independent source of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof {
    /// Project, file and line, with the commit.
    pub url: &'static str,
    /// Whether it was seen on a real device (a capture, a log, or tried by its owner).
    pub real: bool,
}

/// What a command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// It asks, and changes nothing.
    Ask,
    /// It changes a setting. The command given reads that setting back: without one, a change could not be
    /// confirmed (rule H5).
    Change {
        /// Its number, as in [`Sent::command`].
        read_back: u16,
    },
    /// It changes something that no question reads back. Only [`super::unread`] has such ones, and nothing that is sent this way is
    /// shown as what the device has.
    Unread,
}

/// A command we send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Its number in the family's own numbering: Razer, class and id; `RongYuan`, the command byte;
    /// VIA, the command byte and its first argument.
    pub command: u16,
    /// What it asks or changes.
    pub name: &'static str,
    /// Which of these.
    pub purpose: Purpose,
    /// Two independent sources. One of them is official ([`crate::sources`]), or at least one is from a real device.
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

/// A report that may be sent ([`super::Channel`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    bytes: Vec<u8>,
    listed: &'static Sent,
}

impl Frame {
    /// Checks `bytes` against the lists of `family`.
    ///
    /// # Errors
    /// [`Refused`] when it is not exactly a listed one.
    pub fn new(family: Family, bytes: Vec<u8>) -> Result<Self, Refused> {
        // A Logitech report to a feature says which one by an index; only [`Self::logitech`] can check it.
        let by_index = family == Family::Logitech && bytes.get(2) != Some(&0);
        let listed = listed(family, &bytes).filter(|_| !by_index);
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Only the Wooting dialog knows the model and the firmware it just read.
    /// [`Self::new`] rejects every list containing a four-step action.
    pub(super) fn wooting(
        model: &super::Model,
        firmware: Option<[u8; 3]>,
        bytes: Vec<u8>,
    ) -> Result<Self, Refused> {
        let command = wooting::command_for(model, firmware, &bytes).ok_or(Refused)?;
        let listed = on_list(Family::Wooting, command).ok_or(Refused)?;
        Ok(Self { bytes, listed })
    }

    /// Recheck the destination of a Wooting four-step action at the transport.
    /// Other frames pass this check and remain subject to their own checks.
    #[must_use]
    pub fn fits_wooting(&self, model: &super::Model) -> bool {
        self.listed.command != 0x0118
            || self.family() != Some(Family::Wooting)
            || wooting::command_of(&self.bytes).is_some()
            || wooting::supports_dks(model)
    }

    /// Checks a write from the temporary-mode transaction of the wired Ironclaw.
    pub(crate) fn ironclaw(model: &super::Model, bytes: Vec<u8>) -> Result<Self, Refused> {
        let listed = corsair::ironclaw::write_command(model, &bytes).ok_or(Refused)?;
        Ok(Self { bytes, listed })
    }

    /// Checks the one write of the Scimitar RGB Elite, angle snapping.
    pub(crate) fn scimitar(model: &super::Model, bytes: Vec<u8>) -> Result<Self, Refused> {
        let listed = corsair::scimitar::write_command(model, &bytes).ok_or(Refused)?;
        Ok(Self { bytes, listed })
    }

    /// Checks a Logitech report to `feature` (0 for the root) against what is sent to that feature.
    ///
    /// # Errors
    /// [`Refused`] when it is not one of its listed commands.
    pub fn logitech(feature: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = logitech::command_of_feature(feature, &bytes);
        let listed = command.and_then(|c| on_list(Family::Logitech, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a Logitech report to `feature` about the buttons of a mouse. [`Self::logitech`] refuses them: only a
    /// diversion that the device does not keep is ever sent, and never of the left or right button.
    ///
    /// # Errors
    /// [`Refused`] when it is anything else.
    pub fn logitech_buttons(feature: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = logitech::button_command(feature, &bytes);
        let listed = command.and_then(|c| on_list(Family::Logitech, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a Logitech report to `feature` about the keys a keyboard keeps or its computers. [`Self::logitech`] refuses them.
    ///
    /// # Errors
    /// [`Refused`] when it is anything else.
    pub fn logitech_extra(feature: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = logitech::extra_command(feature, &bytes);
        let listed = command.and_then(|c| on_list(Family::Logitech, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks the report that sends a Logitech device to another computer, which nothing confirms. The owner allowed it on 2026-12-26,
    /// after a question to the person and never from a scene or an action.
    ///
    /// # Errors
    /// [`Refused`] when it is anything else.
    pub fn logitech_leaving(feature: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = logitech::leaving_command(feature, &bytes);
        let mut all = logitech::extras::LEAVES.iter();
        let listed = command.and_then(|c| all.find(|s| s.command == c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a Logitech report about a sector for macros against what `may` allows: reading one, or writing the one
    /// sector that it was made for. [`Self::logitech`] refuses every sector beyond the profiles.
    ///
    /// # Errors
    /// [`Refused`] when it is anything else.
    pub fn logitech_macro(bytes: Vec<u8>, may: &logitech::MacroUse) -> Result<Self, Refused> {
        let command = logitech::macro_command(&bytes, may);
        let listed = command.and_then(|c| on_list(Family::Logitech, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a change of the one light of a Razer mouse that takes it by the number 0. [`Self::new`] refuses that number, for
    /// every other device and as a question.
    ///
    /// # Errors
    /// [`Refused`] for another mouse, or when it is no such change.
    pub fn razer_light(product: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = razer::light_of(product, &bytes);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a change of what a Razer mouse does now, which it does not store, for a model of which that is known
    /// ([`super::unstored`]). [`Self::new`] refuses these: every other change goes to a stored profile.
    ///
    /// # Errors
    /// [`Refused`] for another mouse, or when it is no such change.
    pub fn razer_for_now(product: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = super::unstored::razer_command(product, &bytes);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Whether the device stores nothing because of it: it only asks, or is a change in the form that is not stored
    /// ([`super::unstored`]). Only such ones are sent for a game or for the program in front.
    #[must_use]
    pub fn keeps_nothing(&self) -> bool {
        match self.listed.purpose {
            Purpose::Ask => true,
            Purpose::Change { .. } => self.family().is_some_and(|f| {
                super::unstored::is_not_stored(f, self.listed.command, &self.bytes)
            }),
            Purpose::Unread => false,
        }
    }

    /// The family whose list has its command.
    fn family(&self) -> Option<Family> {
        let mut all = FAMILIES.into_iter();
        all.find(|f| sent(*f).iter().any(|s| std::ptr::eq(s, self.listed)))
    }

    /// Checks a change of the sleep time of a Razer keyboard that takes longer times than the others. [`Self::new`] refuses them.
    ///
    /// # Errors
    /// [`Refused`] for another keyboard, or when it is no such change.
    pub fn razer_sleep(product: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = razer::long_sleep_of(product, &bytes);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a change that only one `SteelSeries` mouse takes: a brightness of 0 to 100, or DPI stages in its own layout; or a question or a change of an Apex Pro
    /// keyboard, whose commands have another meaning for a mouse.
    /// [`Self::new`] refuses both, for every device.
    ///
    /// # Errors
    /// [`Refused`] for another device, or when it is no such change.
    pub fn steelseries_own(product: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = steelseries::own_of(product, &bytes);
        let listed = command.and_then(|c| on_list(Family::SteelSeries, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a question about how the keys of a Razer keyboard react in a stored profile. Only one that can keep it there is asked; [`Self::new`] refuses it.
    ///
    /// # Errors
    /// [`Refused`] for another keyboard, or when it is no such question.
    pub(super) fn razer_at_rest(product: u16, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = razer::hall::stored_question(product, &bytes);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a change of how the keys of a Razer keyboard react in a stored profile, which a person asked to keep, or which goes back.
    /// [`Self::new`] refuses these: every other change is of what the keyboard does now.
    ///
    /// # Errors
    /// [`Refused`] when `by` was not made for exactly these bytes.
    pub(super) fn razer_kept(bytes: Vec<u8>, by: &razer::hall::Permit) -> Result<Self, Refused> {
        let command = by.allows(&bytes);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a write about a macro of a Razer mouse against what allows it: a new macro under a free number, a button that
    /// plays a macro of ours, or deleting one of ours that nothing plays. The owner allowed these on 2026-12-25, and only
    /// these. [`Self::new`] refuses all of them.
    ///
    /// # Errors
    /// [`Refused`] when `by` was not made for exactly these bytes.
    pub fn razer_macro(bytes: Vec<u8>, by: &razer::MacroUse) -> Result<Self, Refused> {
        let command = razer::macro_command(&bytes, by);
        let listed = command.and_then(|c| on_list(Family::Razer, c));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a report of something that a person tries on their own device, or of the old value that goes back, against the
    /// permit for exactly that report. The owner allowed trials on 2026-12-26.
    ///
    /// # Errors
    /// [`Refused`] when `by` is for anything else, and for every command that is never sent.
    pub fn trial(
        family: Family,
        bytes: Vec<u8>,
        by: &super::trial::Permit,
    ) -> Result<Self, Refused> {
        // What is on no list but that of the trials.
        let tried = || match family {
            Family::RongYuan => rongyuan::settings::trial::listed(&bytes)
                .or_else(|| rongyuan::keymap::trial::listed(&bytes)),
            Family::Razer => razer::trial::values::listed(&bytes),
            Family::Logitech
            | Family::SteelSeries
            | Family::Corsair
            | Family::CorsairNxp
            | Family::Atk
            | Family::Mchose
            | Family::Asus
            | Family::Rapoo
            | Family::Ninjutso
            | Family::Glorious
            | Family::Aula
            | Family::Lamzu
            | Family::Wooting
            | Family::MchoseHe
            | Family::Via => None,
        };
        let never = |c: u16| never_sent(family).iter().any(|n| n.command == c);
        let listed = listed(family, &bytes).or_else(tried);
        let listed = listed.filter(|l| by.allows(family, l.command, &bytes) && !never(l.command));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// Checks a change that nothing can confirm, for the one model that it is offered on ([`super::unread`]). The owner allowed
    /// these on 2026-12-26. [`Self::new`] refuses all of them.
    ///
    /// # Errors
    /// [`Refused`] for another model or value, and for every command that is never sent.
    pub fn unread(model: &super::Model, bytes: Vec<u8>) -> Result<Self, Refused> {
        let command = match model.family {
            Family::SteelSeries => steelseries::unread::command_of(model, &bytes),
            Family::Razer
            | Family::RongYuan
            | Family::Logitech
            | Family::Corsair
            | Family::CorsairNxp
            | Family::Atk
            | Family::Mchose
            | Family::Asus
            | Family::Lamzu
            | Family::Rapoo
            | Family::Ninjutso
            | Family::Glorious
            | Family::Aula
            | Family::Wooting
            | Family::MchoseHe
            | Family::Via => None,
        };
        let never = |c: u16| never_sent(model.family).iter().any(|n| n.command == c);
        let mut all = super::unread::sent(model.family).iter();
        let listed = command.and_then(|c| all.find(|s| s.command == c && !never(c)));
        listed.map(|listed| Self { bytes, listed }).ok_or(Refused)
    }

    /// The screen has its own gate. The ordinary unread path does not know the firmware of the open link.
    pub(super) fn screen(
        model: &super::Model,
        firmware: Option<u16>,
        bytes: Vec<u8>,
    ) -> Result<Self, Refused> {
        let (command, opcode) =
            steelseries::screen::command_of(model, firmware, &bytes).ok_or(Refused)?;
        if never_sent(Family::SteelSeries)
            .iter()
            .any(|s| [opcode, command].contains(&s.command))
        {
            return Err(Refused);
        }
        let listed = steelseries::unread::SENT
            .iter()
            .find(|s| s.command == command && s.purpose == Purpose::Unread)
            .ok_or(Refused)?;
        Ok(Self { bytes, listed })
    }

    /// The command it is, with what it is for.
    #[must_use]
    pub fn command(&self) -> &'static Sent {
        self.listed
    }

    /// The report.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

const FAMILIES: [Family; 17] = [
    Family::Razer,
    Family::RongYuan,
    Family::Logitech,
    Family::SteelSeries,
    Family::Corsair,
    Family::CorsairNxp,
    Family::Via,
    Family::Atk,
    Family::Mchose,
    Family::Asus,
    Family::Lamzu,
    Family::Rapoo,
    Family::Ninjutso,
    Family::Glorious,
    Family::Aula,
    Family::Wooting,
    Family::MchoseHe,
];

/// What is sent to a family.
#[must_use]
pub fn sent(family: Family) -> &'static [Sent] {
    match family {
        Family::Razer => razer::SENT,
        Family::RongYuan => rongyuan::SENT,
        Family::Logitech => logitech::SENT,
        Family::SteelSeries => steelseries::SENT,
        Family::Corsair => corsair::SENT,
        Family::CorsairNxp => corsair::nxp::SENT,
        Family::Via => via::SENT,
        Family::Atk => atk::SENT,
        Family::Mchose => mchose::SENT,
        Family::Asus => asus::SENT,
        Family::Lamzu => lamzu::SENT,
        Family::Rapoo => rapoo::SENT,
        Family::Ninjutso => ninjutso::SENT,
        Family::Glorious => glorious::SENT,
        Family::Aula => aula::SENT,
        Family::Wooting => wooting::SENT,
        Family::MchoseHe => mchose_he::SENT,
    }
}

/// What must never be sent to a family.
#[must_use]
pub fn never_sent(family: Family) -> &'static [NeverSent] {
    match family {
        Family::Razer => razer::NEVER_SENT,
        Family::RongYuan => rongyuan::NEVER_SENT,
        Family::Logitech => logitech::NEVER_SENT,
        Family::SteelSeries => steelseries::NEVER_SENT,
        Family::Corsair => corsair::NEVER_SENT,
        Family::CorsairNxp => corsair::nxp::NEVER_SENT,
        Family::Via => via::NEVER_SENT,
        Family::Atk => atk::NEVER_SENT,
        Family::Mchose => mchose::NEVER_SENT,
        Family::Asus => asus::NEVER_SENT,
        Family::Lamzu => lamzu::NEVER_SENT,
        Family::Rapoo => rapoo::NEVER_SENT,
        Family::Ninjutso => ninjutso::NEVER_SENT,
        Family::Glorious => glorious::NEVER_SENT,
        Family::Aula => aula::NEVER_SENT,
        Family::Wooting => wooting::NEVER_SENT,
        Family::MchoseHe => mchose_he::NEVER_SENT,
    }
}

/// Whether `bytes` is exactly a report on the family's list.
#[must_use]
pub fn allowed(family: Family, bytes: &[u8]) -> bool {
    listed(family, bytes).is_some()
}

/// The entry of a command on the family's list, unless it must never be sent.
fn on_list(family: Family, command: u16) -> Option<&'static Sent> {
    let never = never_sent(family).iter().any(|n| n.command == command);
    let mut sent = sent(family).iter();
    sent.find(|s| s.command == command && !never)
}

/// The entry that `bytes` is exactly a report of.
fn listed(family: Family, bytes: &[u8]) -> Option<&'static Sent> {
    let command = match family {
        Family::Razer => razer::command_of(bytes),
        Family::RongYuan => rongyuan::command_of(bytes),
        Family::Logitech => logitech::command_of(bytes),
        Family::SteelSeries => steelseries::command_of(bytes),
        Family::Corsair => corsair::command_of(bytes),
        Family::CorsairNxp => corsair::nxp::command_of(bytes),
        Family::Via => via::command_of(bytes),
        Family::Atk => atk::command_of(bytes),
        Family::Mchose => mchose::command_of(bytes),
        Family::Asus => asus::command_of(bytes),
        Family::Lamzu => lamzu::command_of(bytes),
        Family::Rapoo => rapoo::command_of(bytes),
        Family::Ninjutso => ninjutso::command_of(bytes),
        Family::Glorious => glorious::command_of(bytes),
        Family::Aula => aula::command_of(bytes),
        Family::Wooting => wooting::command_of(bytes),
        Family::MchoseHe => mchose_he::command_of(bytes),
    };
    command.and_then(|c| on_list(family, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{basis, official};

    /// VIA: the LED matrix. These three were opened by the coordinator on 2026-12-24 on the owner's general request, where two sources agree,
    /// without a record of a real keyboard: `docs/research/unblock.md`. Nothing else may be added here.
    const WITHOUT_A_REAL_KEYBOARD: [u16; 3] = [0x0705, 0x0805, 0x0905];

    #[test]
    fn every_command_has_an_official_source_or_two_with_a_real_device() {
        for family in FAMILIES {
            for s in sent(family) {
                let owner = |url: &str| url.split('/').nth(3).map(str::to_owned);
                let real = s.proofs.iter().any(|p| p.real);
                let without = family == Family::Via && WITHOUT_A_REAL_KEYBOARD.contains(&s.command);
                // One official source is enough (the owner, 2026-12-25).
                let official = s.proofs.iter().any(|p| official(p.url).is_some());
                // And one of those that is seen on a real keyboard later leaves that list.
                assert!(official || real != without, "{}", s.name);
                let two = owner(s.proofs[0].url) != owner(s.proofs[1].url);
                assert!(official || two, "{}", s.name);
                // The shared type says the same. Of two ordinary links some lead to an issue, which has no commit.
                let urls = s.proofs.map(|p| p.url);
                if official || urls.iter().all(|u| u.contains("/blob/")) {
                    let lacks = basis(s.command, s.name, urls).lacks(s.command);
                    assert_eq!(lacks, None, "{}", s.name);
                }
                for p in s.proofs {
                    let known = ["https://github.com/", "https://gitlab.com/"];
                    assert!(known.iter().any(|k| p.url.starts_with(k)), "{}", p.url);
                }
                assert!(never_sent(family).iter().all(|n| n.command != s.command));
            }
        }
    }

    #[test]
    fn every_change_can_be_read_back() {
        for family in FAMILIES {
            for s in sent(family) {
                if let Purpose::Change { read_back } = s.purpose {
                    let asks = |o: &Sent| o.command == read_back && o.purpose == Purpose::Ask;
                    assert!(sent(family).iter().any(asks), "{}", s.name);
                }
            }
        }
    }

    #[test]
    fn what_cannot_be_read_back_is_only_on_its_own_list_and_has_a_source() {
        for family in FAMILIES {
            assert!(sent(family).iter().all(|s| s.purpose != Purpose::Unread));
            for s in super::super::unread::sent(family) {
                assert_eq!(s.purpose, Purpose::Unread);
                let basis = basis(s.command, s.name, s.proofs.map(|p| p.url));
                assert_eq!(basis.lacks(s.command), None, "{}", s.name);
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
