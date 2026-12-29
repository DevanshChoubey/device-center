//! One key that does up to four things by how deep it is. The makers call it DKS, or dynamic keystroke.
//!
//! There are two points on the way of the key, and four moments: it passes the first point and the second one on the way down, and the second and
//! the first one on the way up. A key that is typed can be tapped, pressed or let go at each of them.
//!
//! The rule that no typed key stays pressed ([`DepthKey::stays_pressed`]) is the same for the page and for the protocol.

use serde::{Deserialize, Serialize};

use crate::input_keys::{DepthLimits, KeyStroke, PressDepth};

/// What happens to a typed key at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DepthDoes {
    /// Nothing.
    #[default]
    Nothing,
    /// It is pressed and let go at once.
    Tap,
    /// It is pressed, and stays so until it is let go.
    Press,
    /// It is let go.
    LetGo,
}

impl DepthDoes {
    /// All of them, in the order of the page.
    pub const ALL: [Self; 4] = [Self::Nothing, Self::Tap, Self::Press, Self::LetGo];
}

/// The four moments, in the order in which they come when a key goes all the way down and up again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Moment {
    /// Past the first point on the way down.
    DownFirst,
    /// Past the second one on the way down.
    DownSecond,
    /// Past the second one on the way up.
    UpSecond,
    /// Past the first one on the way up: the key is up again.
    UpFirst,
}

impl Moment {
    /// All of them.
    pub const ALL: [Self; 4] = [
        Self::DownFirst,
        Self::DownSecond,
        Self::UpSecond,
        Self::UpFirst,
    ];
}

/// One key that is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthKey {
    /// A plain key, or one of Ctrl, Shift, Alt and Win.
    pub key: KeyStroke,
    /// What happens to it, in the order of [`Moment::ALL`].
    pub does: [DepthDoes; 4],
}

impl DepthKey {
    /// What happens at a moment.
    #[must_use]
    pub fn at(self, moment: Moment) -> DepthDoes {
        let [down_first, down_second, up_second, up_first] = self.does;
        match moment {
            Moment::DownFirst => down_first,
            Moment::DownSecond => down_second,
            Moment::UpSecond => up_second,
            Moment::UpFirst => up_first,
        }
    }

    /// The same key with something else at a moment.
    #[must_use]
    pub fn with(self, moment: Moment, new: DepthDoes) -> Self {
        let does = Moment::ALL.map(|m| if m == moment { new } else { self.at(m) });
        Self { does, ..self }
    }

    /// Whether anything happens to it at all.
    #[must_use]
    pub fn does_something(self) -> bool {
        let press = [DepthDoes::Tap, DepthDoes::Press];
        self.does.iter().any(|does| press.contains(does))
    }

    /// The moment at which it is pressed and after which it can stay so when the key is up again; `None` when it never does.
    ///
    /// A person can press the key only a little: then the second point is never passed. Or all the way, and pass the second point several
    /// times before the key is up. On every such way it must be let go.
    #[must_use]
    pub fn stays_pressed(self) -> Option<Stuck> {
        let little = self.after(&[Moment::DownFirst, Moment::UpFirst]);
        let whole = [Moment::DownSecond, Moment::UpSecond];
        // After twice nothing new can come: what is pressed then depends only on these two.
        let once = [&[Moment::DownFirst], &whole[..], &[Moment::UpFirst]].concat();
        let twice = [
            &[Moment::DownFirst],
            &whole[..],
            &whole[..],
            &[Moment::UpFirst],
        ]
        .concat();
        match (little, self.after(&once) || self.after(&twice)) {
            (true, _) => Some(Stuck::PressedALittle),
            (false, true) => Some(Stuck::PressedWhole),
            (false, false) => None,
        }
    }

    /// Whether it is pressed after these moments.
    fn after(self, way: &[Moment]) -> bool {
        way.iter()
            .fold(false, |pressed, moment| match self.at(*moment) {
                DepthDoes::Nothing => pressed,
                DepthDoes::Press => true,
                DepthDoes::Tap | DepthDoes::LetGo => false,
            })
    }
}

/// On which way a typed key stays pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuck {
    /// When the key is pressed only past the first point.
    PressedALittle,
    /// When it is pressed past both.
    PressedWhole,
}

/// What a keyboard can do by depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthJobs {
    /// Where the two points can be; `None` on a keyboard that does not say it in a unit that is known.
    pub points: Option<DepthLimits>,
    /// What is set for [`Moment::UpFirst`] happens only when the second point was passed. Without that every typed key is only let go.
    pub up_first_only_after_second: bool,
}

impl DepthJobs {
    /// Whether a job can have these points here: two where the keyboard has them, and else none.
    #[must_use]
    pub fn fits(self, points: Option<DepthPoints>) -> bool {
        match (self.points, points) {
            (Some(limits), Some(points)) => [points.first, points.second]
                .iter()
                .all(|p| limits.contains(*p) && p.0.is_multiple_of(10)),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }
}

/// The two points, where the keyboard has a second one of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthPoints {
    /// The first one.
    pub first: PressDepth,
    /// The second one, further down.
    pub second: PressDepth,
}

/// All that a key does by depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByDepth {
    /// Where; `None` on a keyboard that does not say it in a unit that is known.
    pub points: Option<DepthPoints>,
    /// What is typed. An empty place comes after those that are in use.
    pub keys: [Option<DepthKey>; 4],
}

/// Why a key cannot do this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoDepth {
    /// Nothing is typed.
    Empty,
    /// This key is typed and nothing happens to it.
    Nothing(KeyStroke),
    /// This one can stay pressed.
    Stays(KeyStroke, Stuck),
    /// The same key is typed twice, and one could let go what the other presses.
    Twice(KeyStroke),
    /// The second point is not below the first.
    Points,
}

impl ByDepth {
    /// The keys that are typed.
    pub fn typed(&self) -> impl Iterator<Item = DepthKey> + use<> {
        self.keys.into_iter().flatten()
    }

    /// Whether it can be, by what is the same for every keyboard.
    ///
    /// # Errors
    /// Why not.
    pub fn can_be(&self) -> Result<(), NoDepth> {
        let mut seen: Vec<KeyStroke> = Vec::new();
        for typed in self.typed() {
            if seen.contains(&typed.key) {
                return Err(NoDepth::Twice(typed.key));
            }
            seen.push(typed.key);
            if !typed.does_something() {
                return Err(NoDepth::Nothing(typed.key));
            }
            if let Some(stuck) = typed.stays_pressed() {
                return Err(NoDepth::Stays(typed.key, stuck));
            }
        }
        if seen.is_empty() {
            return Err(NoDepth::Empty);
        }
        match self.points {
            Some(points) if points.second <= points.first => Err(NoDepth::Points),
            Some(_) | None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(does: [DepthDoes; 4]) -> DepthKey {
        let key = KeyStroke::new(0, 0x1A).unwrap();
        DepthKey { key, does }
    }

    /// Everything a key can do at the four moments.
    fn all() -> impl Iterator<Item = [DepthDoes; 4]> {
        let four = DepthDoes::ALL;
        let two = move || four.into_iter().flat_map(move |a| four.map(|b| [a, b]));
        two().flat_map(move |[a, b]| two().map(move |[c, d]| [a, b, c, d]))
    }

    /// A keyboard of its own, that knows nothing of the rule: how deep the key is goes up and down by steps, and it does what it is told at each
    /// point that is passed. Whether something is still pressed once the key is up.
    fn simulated(does: [DepthDoes; 4], depths: &[u8]) -> bool {
        let (first, second) = (1, 3);
        let (mut was, mut pressed) = (0, false);
        for now in depths {
            let passed = [
                was < first && *now >= first,
                was < second && *now >= second,
                was >= second && *now < second,
                was >= first && *now < first,
            ];
            for (_, does) in passed.iter().zip(does).filter(|(passed, _)| **passed) {
                match does {
                    DepthDoes::Nothing => {}
                    // A tap ends with the key let go.
                    DepthDoes::Tap | DepthDoes::LetGo => pressed = false,
                    DepthDoes::Press => pressed = true,
                }
            }
            was = *now;
        }
        assert_eq!(was, 0, "the key is up in the end");
        pressed
    }

    // All 256, against a small keyboard: none that passes can leave a key pressed, and none is refused for nothing.
    #[test]
    fn nothing_that_passes_stays_pressed_on_any_way() {
        assert_eq!(all().count(), 256);
        let little: &[&[u8]] = &[&[1, 0], &[2, 1, 2, 0]];
        let whole: &[&[u8]] = &[
            &[2, 4, 2, 0],
            &[4, 0],
            &[2, 4, 2, 4, 2, 0],
            &[4, 1, 4, 1, 4, 1, 0],
        ];
        let mut free = 0;
        for does in all() {
            let stuck = |ways: &[&[u8]]| ways.iter().any(|way| simulated(does, way));
            let expected = if stuck(little) {
                Some(Stuck::PressedALittle)
            } else if stuck(whole) {
                Some(Stuck::PressedWhole)
            } else {
                None
            };
            assert_eq!(key(does).stays_pressed(), expected, "{does:?}");
            free += usize::from(expected.is_none());
        }
        // As the coordinator put it: a press at the first point down needs a let go at the first point up, and so on.
        let by_hand = all().filter(|[a, b, c, d]| {
            use DepthDoes::{LetGo, Press, Tap};
            let frees = |does: &DepthDoes| [LetGo, Tap].contains(does);
            let first = *a != Press || frees(d);
            let second = *b != Press || frees(c) || frees(d);
            first && second && (*c != Press || frees(d)) && *d != Press
        });
        assert_eq!(free, by_hand.count());
    }

    #[test]
    fn a_job_needs_keys_that_do_something_and_two_points() {
        use DepthDoes::{LetGo, Nothing, Press};
        let points = |first, second| {
            let (first, second) = (PressDepth(first), PressDepth(second));
            Some(DepthPoints { first, second })
        };
        let walk = key([Press, Nothing, Nothing, LetGo]);
        let job = |keys, points| ByDepth { points, keys };
        let good = job([Some(walk), None, None, None], points(80, 300));
        assert_eq!(good.can_be(), Ok(()));
        let none = job([None; 4], None);
        assert_eq!(none.can_be(), Err(NoDepth::Empty));
        let idle = key([Nothing, LetGo, Nothing, LetGo]);
        let idle = job([Some(idle), None, None, None], None);
        assert_eq!(idle.can_be(), Err(NoDepth::Nothing(walk.key)));
        let twice = job([Some(walk), Some(walk), None, None], None);
        assert_eq!(twice.can_be(), Err(NoDepth::Twice(walk.key)));
        let stays = walk.with(Moment::UpFirst, Nothing);
        let stays = job([Some(stays), None, None, None], None);
        let little = NoDepth::Stays(walk.key, Stuck::PressedALittle);
        assert_eq!(stays.can_be(), Err(little));
        for wrong in [points(80, 80), points(200, 100)] {
            let wrong = job([Some(walk), None, None, None], wrong);
            assert_eq!(wrong.can_be(), Err(NoDepth::Points));
        }
    }
}
