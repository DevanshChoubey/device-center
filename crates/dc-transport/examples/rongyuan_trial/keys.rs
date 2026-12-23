//! Part 4: what a key does and how far it is pressed, only on a 4211 with firmware 5.xx.
//!
//! The steps are those of `docs/research/input/remapping.md`, "The smallest trial". Everything of the profile in use
//! is read twice and saved first. Then Caps Lock gets the bytes it has, Delete becomes F24 and Delete again, and the
//! depth of Delete is set to what it is, to another and back. After every step the whole table is compared. At the
//! first difference the one key gets its saved value back, and nothing more is sent.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use dc_protocol::input::{Family, Frame};
use dc_transport::input::InputBus;

use super::{INFO, REPORT, Stop, TRIES, Trial, hex, keep, model_id, open, question, report};

pub(super) const FILE: &str = "rongyuan-keys-saved.txt";
pub(super) const MODEL: u32 = 4211;
/// The firmware its driver was tried with counts depths in halves of a hundredth of a millimetre, as all 5.xx do.
const FIRMWARE: std::ops::Range<u16> = 0x0500..0x0600;

const PROFILE: u8 = 0x84;
/// The places of the two keys, and what Delete types.
const CAPS_LOCK: u8 = 3;
const DELETE: u8 = 78;
const TYPES_DELETE: [u8; 4] = [0, 0, 0x4C, 0];
const TYPES_F24: [u8; 4] = [0, 0, 0x73, 0];
/// 1.50 mm and 2.00 mm.
const DEPTHS: [u16; 2] = [300, 400];
/// 0.10 to 3.30 mm.
const DEPTH_LIMITS: std::ops::RangeInclusive<u16> = 20..=660;

/// Everything that is read of the profile in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Keys {
    profile: u8,
    /// Four bytes a key.
    actions: Vec<u8>,
    /// How each key reacts, one byte a key.
    modes: Vec<u8>,
    /// Two bytes a key.
    depths: Vec<u8>,
}

/// One value of one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Key(u8, [u8; 4]),
    Depth(u8, u16),
}

impl Keys {
    fn key(&self, place: u8) -> Option<[u8; 4]> {
        let (keys, _) = self.actions.as_chunks::<4>();
        keys.get(usize::from(place)).copied()
    }

    fn depth(&self, place: u8) -> Option<u16> {
        let (depths, _) = self.depths.as_chunks::<2>();
        let depth = depths.get(usize::from(place));
        depth.map(|d| u16::from_le_bytes(*d))
    }

    /// This, with one value in place of its own.
    fn with(&self, change: Change) -> Self {
        let mut all = self.clone();
        match change {
            Change::Key(place, value) => {
                let (keys, _) = all.actions.as_chunks_mut::<4>();
                if let Some(key) = keys.get_mut(usize::from(place)) {
                    *key = value;
                }
            }
            Change::Depth(place, count) => {
                let (depths, _) = all.depths.as_chunks_mut::<2>();
                if let Some(depth) = depths.get_mut(usize::from(place)) {
                    *depth = count.to_le_bytes();
                }
            }
        }
        all
    }

    /// The changes that lead from `now` to this.
    fn changes_from(&self, now: &Self) -> Vec<Change> {
        let keys = (0..=127).filter_map(|place| {
            let value = self.key(place)?;
            (now.key(place) != Some(value)).then_some(Change::Key(place, value))
        });
        let depths = (0..=127).filter_map(|place| {
            let count = self.depth(place)?;
            (now.depth(place) != Some(count)).then_some(Change::Depth(place, count))
        });
        keys.chain(depths).collect()
    }

    fn to_text(&self, firmware: u16) -> String {
        let mut text = format!("model {MODEL}\nfirmware {firmware:x}\n");
        let _ = writeln!(text, "profile {}", self.profile);
        for (name, table) in [
            ("keys", &self.actions),
            ("modes", &self.modes),
            ("depths", &self.depths),
        ] {
            for page in table.chunks(REPORT) {
                let _ = writeln!(text, "{name} {}", hex(page));
            }
        }
        text
    }

    /// Reads what [`Self::to_text`] made; `None` for anything else.
    pub(super) fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let model = lines.next()?.strip_prefix("model ")?;
        let firmware = lines.next()?.strip_prefix("firmware ")?;
        let firmware = u16::from_str_radix(firmware, 16).ok()?;
        let profile = lines.next()?.strip_prefix("profile ")?.parse().ok()?;
        if model.parse() != Ok(MODEL) || !FIRMWARE.contains(&firmware) || profile > 3 {
            return None;
        }
        let mut all = Self {
            profile,
            actions: Vec::new(),
            modes: Vec::new(),
            depths: Vec::new(),
        };
        for line in lines {
            let (name, bytes) = line.split_once(' ')?;
            let bytes = bytes.split(' ').map(|b| u8::from_str_radix(b, 16));
            let mut page: Vec<u8> = bytes.collect::<Result<_, _>>().ok()?;
            (page.len() <= REPORT).then(|| page.resize(REPORT, 0))?;
            match name {
                "keys" => all.actions.extend(page),
                "modes" => all.modes.extend(page),
                "depths" => all.depths.extend(page),
                _ => return None,
            }
        }
        let sizes = (all.actions.len(), all.modes.len(), all.depths.len());
        (sizes == (512, 128, 256)).then_some(all)
    }
}

impl Change {
    /// The report that makes it so and stores it.
    fn report(self, profile: u8) -> Vec<u8> {
        match self {
            Self::Key(place, [a, b, c, d]) => {
                report(&[0x0A, profile, place, 0, 0, 1, 0, 0, a, b, c, d], 7)
            }
            Self::Depth(place, count) => {
                let [low, high] = count.to_le_bytes();
                report(&[0x65, 0, 0, place, 1, 0, 0, 0, low, high], 7)
            }
        }
    }

    fn allowed(self, profile: u8) -> bool {
        let fits = match self {
            Self::Key(..) => true,
            Self::Depth(_, count) => DEPTH_LIMITS.contains(&count),
        };
        fits && Frame::new(Family::RongYuan, self.report(profile)).is_ok()
    }
}

impl Trial<'_> {
    fn ask_raw(&mut self, question: Vec<u8>) -> Result<Vec<u8>, Stop> {
        self.send(question)?;
        self.desk.rest(Duration::from_millis(40));
        self.link.fetch().map_err(|e| e.to_string())
    }

    /// The profile in use. The question has a mark that an answer writes over.
    fn profile(&mut self) -> Result<(u8, Vec<u8>), Stop> {
        for _ in 0..TRIES {
            let answer = self.ask_raw(report(&[PROFILE, 0xEE], 7))?;
            if let [PROFILE, profile @ 0..=3, ..] = answer[..]
                && answer.len() == REPORT
            {
                return Ok((profile, answer));
            }
            self.desk.rest(Duration::from_millis(350));
        }
        Err("the keyboard did not say which profile it uses".to_owned())
    }

    /// One page of a table. It has no mark of its own, so it must be neither the question nor the answer before it,
    /// which is always the profile.
    fn page(&mut self, start: &[u8], profile: u8) -> Result<Vec<u8>, Stop> {
        let question = report(start, 7);
        for _ in 0..TRIES {
            let (now, before) = self.profile()?;
            if now != profile {
                return Err("another profile is in use now".to_owned());
            }
            let answer = self.ask_raw(question.clone())?;
            if answer.len() == REPORT && answer != question && answer != before {
                return Ok(answer);
            }
            self.desk.rest(Duration::from_millis(350));
        }
        Err(format!("no usable answer to {}", hex(&question)))
    }

    fn read_keys(&mut self) -> Result<Keys, Stop> {
        let (profile, _) = self.profile()?;
        let mut all = Keys {
            profile,
            actions: Vec::new(),
            modes: Vec::new(),
            depths: Vec::new(),
        };
        for page in 0..8 {
            all.actions
                .extend(self.page(&[0x8A, profile, 0xFF, page, 0], profile)?);
        }
        for page in 0..2 {
            all.modes.extend(self.page(&[0xE5, 7, 1, page], profile)?);
        }
        for page in 0..4 {
            all.depths.extend(self.page(&[0xE5, 0, 1, page], profile)?);
        }
        let same = self.profile()?.0 == profile;
        same.then_some(all)
            .ok_or_else(|| "another profile is in use now".to_owned())
    }

    fn write_key(&mut self, what: &str, change: Change, profile: u8) -> Result<(), Stop> {
        let bytes = change.report(profile);
        self.note(format!("{what}: sending {}", hex(&bytes)));
        self.desk.rest(Duration::from_millis(500));
        // A key set in a profile that is not in use would copy the one in use over it.
        if self.profile()?.0 != profile {
            return Err("another profile is in use now".to_owned());
        }
        self.send(bytes)?;
        self.desk.rest(Duration::from_millis(1000));
        Ok(())
    }

    /// Makes one change and compares everything. When anything else came of it, `undo` is sent once.
    fn step(&mut self, what: &str, saved: &Keys, change: Change, undo: Change) -> Result<(), Stop> {
        self.write_key(what, change, saved.profile)?;
        let now = self.read_keys()?;
        if now == saved.with(change) {
            self.note(format!("{what}: as asked, and no other key differs"));
            return Ok(());
        }
        self.note(format!(
            "{what}: not as asked. Differs from the saved: {:?}",
            now.changes_from(saved)
        ));
        self.write_key("Saved value of that key", undo, saved.profile)?;
        let back = self.read_keys()? == *saved;
        let state = if back { "is" } else { "is NOT" };
        Err(format!(
            "{what} went wrong; everything {state} as it was saved"
        ))
    }

    /// Part 4. `bus` finds the keyboard again after it was unplugged.
    pub(super) fn keys(
        &mut self,
        bus: &dyn InputBus,
        firmware: u16,
        folder: &Path,
    ) -> Result<(), Stop> {
        if !FIRMWARE.contains(&firmware) {
            self.note("Part 4 is only for firmware 5.xx: left out.".to_owned());
            return Ok(());
        }
        if !self.agreed(
            "\nPart 4, keys. It reads what every key does and how far it is pressed, twice, and saves it.\n\
             Then it sets Caps Lock to what it is, makes Delete an F24 and Delete again, and does the same with the \
             depth of Delete.\n\
             Keep a second keyboard connected. Do not switch profiles, and do not type while it runs.\n\
             It shows the bytes and asks once more before it writes.",
        ) {
            return Ok(());
        }
        let saved = self.read_keys()?;
        if self.read_keys()? != saved {
            return Err("two readings of the keys differ".to_owned());
        }
        let path = folder.join(FILE);
        keep(&path, &saved.to_text(firmware))?;
        self.desk.say(&format!("Saved to {}", path.display()));
        let Some(plan) = plan(&saved) else {
            self.note(
                "Delete or Caps Lock has been changed, or Delete reacts in a special way: no writing."
                    .to_owned(),
            );
            return Ok(());
        };
        let mut text = String::from("\nIt will send:");
        for (what, change, _) in plan {
            let _ = write!(text, "\n  {what}: {}", hex(&change.report(saved.profile)));
        }
        if !self.agreed(&text) {
            return Ok(());
        }
        for (what, change, undo) in plan {
            self.step(what, &saved, change, undo)?;
            if change == Change::Key(DELETE, TYPES_F24) {
                self.see("Press Delete in a text: does it still delete? (yes/no)");
            }
        }
        self.after_unplugging(bus, &saved)
    }

    fn after_unplugging(&mut self, bus: &dyn InputBus, saved: &Keys) -> Result<(), Stop> {
        let asked = "Unplug the keyboard, plug it in again, wait five seconds, then type done:";
        if self.desk.ask(asked) != "done" {
            self.note("Not looked at after unplugging.".to_owned());
            return Ok(());
        }
        let mut link = open(bus);
        for _ in 0..TRIES {
            if link.is_ok() {
                break;
            }
            self.desk.rest(Duration::from_secs(1));
            link = open(bus);
        }
        self.link = link?;
        if model_id(&self.ask_raw(question(INFO))?) != Some(MODEL) {
            return Err("it did not say its model after it was plugged in".to_owned());
        }
        if self.read_keys()? != *saved {
            return Err("the keys differ from the saved ones after unplugging".to_owned());
        }
        self.note("After unplugging every key is as it was saved.".to_owned());
        Ok(())
    }

    /// Puts every key and depth of a saved file back that differs now.
    pub(super) fn restore_keys(&mut self, firmware: u16, saved: &Keys) -> Result<(), Stop> {
        if !FIRMWARE.contains(&firmware) {
            return Err("keys are only put back with firmware 5.xx".to_owned());
        }
        let now = self.read_keys()?;
        if now.profile != saved.profile {
            let profile = saved.profile.saturating_add(1);
            return Err(format!(
                "the file is of profile {profile}: switch to it first"
            ));
        }
        let all = saved.changes_from(&now);
        let (can, cannot): (Vec<Change>, Vec<Change>) =
            all.into_iter().partition(|c| c.allowed(saved.profile));
        if !cannot.is_empty() {
            self.note(format!(
                "Not put back, because it is never written: {cannot:?}"
            ));
        }
        if can.is_empty() {
            self.note("There is nothing to put back.".to_owned());
            return Ok(());
        }
        let mut text = String::from("\nPut these back?");
        for change in &can {
            let _ = write!(text, "\n  {}", hex(&change.report(saved.profile)));
        }
        if !self.agreed(&text) {
            return Ok(());
        }
        for change in &can {
            self.write_key("Saved value", *change, saved.profile)?;
        }
        let left = saved.changes_from(&self.read_keys()?);
        if left.len() == cannot.len() {
            self.note("The rest is as it was saved.".to_owned());
            return Ok(());
        }
        Err(format!("still different: {left:?}"))
    }
}

type Step = (&'static str, Change, Change);

/// The six writes, each with what undoes it; `None` when a value could not be put back exactly.
fn plan(saved: &Keys) -> Option<[Step; 6]> {
    let caps = Change::Key(CAPS_LOCK, saved.key(CAPS_LOCK)?);
    let delete = Change::Key(DELETE, saved.key(DELETE)?);
    let count = saved.depth(DELETE)?;
    let depth = Change::Depth(DELETE, count);
    let other = Change::Depth(DELETE, *DEPTHS.iter().find(|d| **d != count)?);
    let f24 = Change::Key(DELETE, TYPES_F24);
    let plain = saved.modes.get(usize::from(DELETE))?.trailing_zeros() >= 7;
    let steps = [
        ("Caps Lock, the same", caps, caps),
        ("Delete as F24", f24, delete),
        ("Delete again", delete, delete),
        ("Depth of Delete, the same", depth, depth),
        ("Depth of Delete, another", other, depth),
        ("Depth of Delete, the old", depth, depth),
    ];
    let fits = steps.iter().all(|s| s.1.allowed(saved.profile));
    (fits && plain && saved.key(DELETE) == Some(TYPES_DELETE)).then_some(steps)
}
