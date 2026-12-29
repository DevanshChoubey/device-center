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

/// Every way a key can go, as far as it makes a difference: only past the first point; past both; and past the second one again. After twice nothing new
/// can come: what is pressed then depends only on these two.
const WAYS: [&[Moment]; 3] = [
    &[Moment::DownFirst, Moment::UpFirst],
    &Moment::ALL,
    &[
        Moment::DownFirst,
        Moment::DownSecond,
        Moment::UpSecond,
        Moment::DownSecond,
        Moment::UpSecond,
        Moment::UpFirst,
    ],
];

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
        let [little, once, twice] = WAYS;
        match (self.after(little), self.after(once) || self.after(twice)) {
            (true, _) => Some(Stuck::PressedALittle),
            (false, true) => Some(Stuck::PressedWhole),
            (false, false) => None,
        }
    }

    /// Whether it is pressed after each moment, when the key goes all the way down and up once.
    #[must_use]
    pub fn pressed(self) -> [bool; 4] {
        let mut pressed = false;
        Moment::ALL.map(|moment| {
            pressed = self.next(pressed, moment);
            pressed
        })
    }

    /// The same key on a keyboard that knows for each moment only whether it is pressed after it, whatever came before.
    ///
    /// # Errors
    /// The moment at which such a keyboard would do something else on some way of the key.
    fn by_state(self) -> Result<Self, Moment> {
        let pressed = self.pressed();
        let [_, down, up, _] = pressed;
        if up && !down {
            // Pressed only on the way up, nothing lets it go when the second point is passed again.
            return Err(Moment::UpSecond);
        }
        let mut pressed = pressed.into_iter();
        let does = self.does.map(|does| {
            let pressed = pressed.next().unwrap_or(false);
            match does {
                DepthDoes::Tap => DepthDoes::Tap,
                DepthDoes::Nothing | DepthDoes::Press | DepthDoes::LetGo if pressed => {
                    DepthDoes::Press
                }
                DepthDoes::Nothing | DepthDoes::Press | DepthDoes::LetGo => DepthDoes::LetGo,
            }
        });
        let kept = Self { does, ..self };
        if self.does_the_same(kept) {
            Ok(kept.simplest())
        } else {
            Err(Moment::DownSecond)
        }
    }

    /// Whether both do the same on every way of the key: they are pressed and tapped at the same moments.
    #[must_use]
    pub fn does_the_same(self, other: Self) -> bool {
        self.key == other.key && WAYS.iter().all(|way| self.along(way) == other.along(way))
    }

    /// The same said with the fewest things.
    #[must_use]
    pub fn simplest(self) -> Self {
        Moment::ALL.into_iter().fold(self, |key, moment| {
            let less = key.with(moment, DepthDoes::Nothing);
            if less.does_the_same(self) { less } else { key }
        })
    }

    /// What happens along a way: whether the key is tapped at each moment, and whether it is pressed after it.
    fn along(self, way: &[Moment]) -> Vec<(bool, bool)> {
        let mut pressed = false;
        let each = way.iter().map(|moment| {
            pressed = self.next(pressed, *moment);
            (self.at(*moment) == DepthDoes::Tap, pressed)
        });
        each.collect()
    }

    fn next(self, pressed: bool, moment: Moment) -> bool {
        match self.at(moment) {
            DepthDoes::Nothing => pressed,
            DepthDoes::Press => true,
            DepthDoes::Tap | DepthDoes::LetGo => false,
        }
    }

    /// Whether it is pressed after these moments.
    fn after(self, way: &[Moment]) -> bool {
        way.iter()
            .fold(false, |pressed, moment| self.next(pressed, *moment))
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
    /// Where the first and the second point can be; `None` on a keyboard that does not say it in a unit that is known.
    pub points: Option<[DepthLimits; 2]>,
    /// How many keys it types besides the one that the key types itself.
    pub besides: u8,
    /// Where the second point may be, whatever is chosen: the sources of this keyboard disagree. `None` where they do not.
    pub second_may_be: Option<PressDepth>,
    /// It knows for each moment only whether a key is pressed after it: see [`DepthJobs::as_kept`].
    pub by_state: bool,
    /// A job can be changed while it is in use. Without that it is taken off first.
    pub at_once: bool,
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
                .zip(limits)
                .all(|(p, limits)| limits.contains(*p) && p.0.is_multiple_of(10)),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    /// The job as this keyboard keeps it: the same on every way of the key, said with the fewest things.
    ///
    /// # Errors
    /// [`NoDepth::NotKept`] when it would do something else on one of them.
    pub fn as_kept(self, job: ByDepth) -> Result<ByDepth, NoDepth> {
        let mut keys = job.keys;
        if self.by_state {
            for typed in keys.iter_mut().flatten() {
                let kept = typed.by_state();
                *typed = kept.map_err(|moment| NoDepth::NotKept(typed.key, moment))?;
            }
        }
        Ok(ByDepth { keys, ..job })
    }

    /// Where the second point of `job` may be instead, when that makes a difference: it is not where the job has it, and something happens there.
    #[must_use]
    pub fn second_elsewhere(self, job: &ByDepth) -> Option<PressDepth> {
        let other = self.second_may_be?;
        let points = job.points.filter(|points| points.second != other)?;
        let nothing = DepthDoes::Nothing;
        let at_it = |key: DepthKey| {
            key.at(Moment::DownSecond) != nothing || key.at(Moment::UpSecond) != nothing
        };
        (job.typed().any(at_it) && points.second < other).then_some(other)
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
    /// This keyboard would do something else with this key when the second point is passed again. The moment is the one to change.
    NotKept(KeyStroke, Moment),
}

impl ByDepth {
    /// The keys that are typed.
    pub fn typed(&self) -> impl Iterator<Item = DepthKey> + use<> {
        self.keys.into_iter().flatten()
    }

    /// Whether both do the same: the order of the keys means nothing.
    #[must_use]
    pub fn is_like(&self, other: &Self) -> bool {
        let all = |one: &Self, of: &Self| one.typed().all(|key| of.typed().any(|k| k == key));
        self.points == other.points && all(self, other) && all(other, self)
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

    // For a keyboard that knows only what is pressed after each moment. What it takes does the same on every way; what it does not take, does not.
    #[test]
    fn what_is_kept_by_state_does_the_same_on_every_way() {
        use DepthDoes::{LetGo, Nothing, Press};
        let (mut kept, mut refused) = (0, 0);
        for key in all().map(key).filter(|key| key.stays_pressed().is_none()) {
            match key.by_state() {
                Ok(short) => {
                    kept += 1;
                    assert!(short.does_the_same(key), "{key:?}");
                    assert_eq!(short.stays_pressed(), None, "{key:?}");
                    assert_eq!(short.by_state(), Ok(short));
                }
                Err(moment) => {
                    refused += 1;
                    let again = [Moment::DownSecond, Moment::UpSecond].contains(&moment);
                    assert!(again, "{key:?}");
                }
            }
        }
        assert!(kept > refused && refused > 0, "{kept} {refused}");
        // Let go on the way up, it would be pressed again by the second point.
        let once = key([Press, Nothing, LetGo, LetGo]);
        assert_eq!(once.by_state(), Err(Moment::DownSecond));
        let again = key([Press, Press, LetGo, LetGo]);
        assert_eq!(again.by_state(), Ok(again));
        let walk = key([Press, Nothing, Nothing, LetGo]);
        assert_eq!(key([Press, Press, Press, LetGo]).by_state(), Ok(walk));
    }

    #[test]
    fn a_second_point_that_may_be_elsewhere_is_told_only_where_it_matters() {
        use DepthDoes::{LetGo, Nothing, Press, Tap};
        let limits = DepthLimits {
            min: PressDepth(50),
            max: PressDepth(320),
        };
        let can = DepthJobs {
            points: Some([limits, limits]),
            besides: 3,
            second_may_be: Some(PressDepth(320)),
            by_state: true,
            at_once: false,
            up_first_only_after_second: false,
        };
        let job = |second, does| ByDepth {
            points: Some(DepthPoints {
                first: PressDepth(80),
                second: PressDepth(second),
            }),
            keys: [Some(key(does)), None, None, None],
        };
        let walk = [Press, Nothing, Nothing, LetGo];
        let deep = [Nothing, Tap, Nothing, Nothing];
        assert_eq!(can.second_elsewhere(&job(300, walk)), None);
        assert_eq!(can.second_elsewhere(&job(320, deep)), None);
        assert_eq!(can.second_elsewhere(&job(300, deep)), Some(PressDepth(320)));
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
