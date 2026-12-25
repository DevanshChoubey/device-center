//! Which scene the program in front asks for.
//!
//! A program's name is compared with the person's lists here and forgotten at once: only the name of the scene it
//! stands for is kept, and nothing is logged. Windows that pass quickly change nothing, and what the person changes by
//! hand stays until a program of another scene comes to the front.

use dc_core::Timestamp;

use super::library::Library;

/// How many milliseconds a program must stay in front before its scene is put on.
pub const SETTLES_AFTER_MS: i64 = 3000;

/// Follows the program in front.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Switcher {
    /// The scene that what is in front asks for; `None` is "change nothing".
    front: Option<String>,
    /// When it is put on, unless something else comes to the front first.
    due_at: Option<Timestamp>,
    /// The last one put on this way, until the person puts one on.
    last: Option<String>,
}

impl Switcher {
    /// `program` came to the front.
    pub fn seen(&mut self, program: &str, library: &Library, now: Timestamp) {
        let listed = library.for_program(program).map(|s| s.name.clone());
        let wanted = listed.or_else(|| library.otherwise.clone());
        if wanted == self.front {
            return;
        }
        self.front = wanted;
        let new = self.front.is_some() && self.front != self.last;
        self.due_at =
            new.then(|| Timestamp::from_millis(now.as_millis().saturating_add(SETTLES_AFTER_MS)));
    }

    /// The scene to put on now, given out once.
    pub fn due(&mut self, now: Timestamp) -> Option<String> {
        if self.due_at.is_none_or(|at| at > now) {
            return None;
        }
        self.due_at = None;
        self.last.clone_from(&self.front);
        self.front.clone()
    }

    /// When [`Switcher::due`] has something to give out; `None` when nothing waits.
    #[must_use]
    pub const fn due_at(&self) -> Option<Timestamp> {
        self.due_at
    }

    /// The scene that what is in front asks for.
    #[must_use]
    pub fn wish(&self) -> Option<&str> {
        self.front.as_deref()
    }

    /// The last scene did not come to it: its program may ask for it again.
    pub fn gave_up(&mut self) {
        self.last = None;
    }

    /// The person put a scene on. It stays while the same program is in front.
    pub fn by_hand(&mut self) {
        self.due_at = None;
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::Scene;

    fn library(otherwise: Option<&str>) -> Library {
        let scene = |name: &str, programs: &[&str]| Scene {
            by_program: !programs.is_empty(),
            programs: programs.iter().map(|p| (*p).to_owned()).collect(),
            ..Scene::new(name.to_owned())
        };
        Library {
            scenes: vec![
                scene("Game", &["quake", "Doom"]),
                scene("Draw", &["blender"]),
                scene("Office", &[]),
            ],
            otherwise: otherwise.map(str::to_owned),
            ..Library::default()
        }
    }

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_millis(1_797_900_000_000_i64.saturating_add(ms))
    }

    /// What is put on while `seen` come to the front at these times, looked at every 100 ms for thirty seconds.
    fn put_on(library: &Library, seen: &[(i64, &str)]) -> Vec<(i64, String)> {
        let mut switcher = Switcher::default();
        let mut all = Vec::new();
        for ms in (0..30_000).step_by(100) {
            for (_, program) in seen.iter().filter(|(when, _)| *when == ms) {
                switcher.seen(program, library, at(ms));
            }
            all.extend(switcher.due(at(ms)).map(|name| (ms, name)));
        }
        all
    }

    #[test]
    fn a_program_puts_its_scene_on_once_it_has_stayed_in_front() {
        assert_eq!(
            put_on(&library(None), &[(0, "QUAKE")]),
            [(3000, "Game".to_owned())]
        );
        // Windows that pass quickly.
        let quick = [(0, "quake"), (300, "blender"), (600, "firefox")];
        assert_eq!(put_on(&library(None), &quick), []);
    }

    #[test]
    fn a_program_in_no_list_changes_nothing_or_puts_the_other_one_on() {
        let seen = [(0, "quake"), (5000, "firefox")];
        assert_eq!(put_on(&library(None), &seen).len(), 1);
        assert_eq!(
            put_on(&library(Some("Office")), &seen),
            [(3000, "Game".to_owned()), (8000, "Office".to_owned())]
        );
    }

    // What the person changed meanwhile stays: the scene is not put on a second time.
    #[test]
    fn a_scene_is_not_put_on_again_when_its_program_comes_back() {
        let seen = [
            (0, "quake"),
            (5000, "firefox"),
            (10_000, "quake"),
            (15_000, "doom"),
        ];
        assert_eq!(put_on(&library(None), &seen).len(), 1);
        let other = [(0, "quake"), (5000, "blender"), (10_000, "quake")];
        assert_eq!(put_on(&library(None), &other).len(), 3);
    }

    #[test]
    fn a_scene_put_on_by_hand_stays_until_the_next_switch() {
        let library = library(None);
        let mut s = Switcher::default();
        s.seen("quake", &library, at(0));
        assert_eq!(s.due_at(), Some(at(3000)));
        // Even one that was about to be put on gives way.
        s.by_hand();
        assert_eq!(s.due(at(5000)), None);
        s.seen("doom", &library, at(5000));
        assert_eq!(s.due(at(9000)), None, "still the same scene's program");
        s.seen("firefox", &library, at(9000));
        s.seen("quake", &library, at(10_000));
        assert_eq!(s.due(at(13_000)), Some("Game".to_owned()));
    }
}
