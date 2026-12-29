//! What a key does by depth, in the words of `dcx` and its JSON.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthJobs, DepthKey, Moment, NoDepth};
use dc_core::input_keys::{KeyAction, KeyChange, KeyStroke, PressDepth};

use super::key_words::{key_action_word, key_change};

/// What happens to a typed key at a moment.
#[must_use]
pub fn depth_does_word(does: DepthDoes) -> &'static str {
    match does {
        DepthDoes::Nothing => "nothing",
        DepthDoes::Tap => "tap",
        DepthDoes::Press => "press",
        DepthDoes::LetGo => "let-go",
    }
}

/// A key that is typed by depth: "w=press,nothing,nothing,let-go", in the order in which the points are passed.
#[must_use]
pub fn depth_key_word(typed: DepthKey) -> String {
    let does = typed.does.map(depth_does_word).join(",");
    format!("{}={does}", key_action_word(KeyAction::Key(typed.key)))
}

/// The key that `word` means; `None` for anything else. Only a plain key, or one of Ctrl, Shift, Alt and Win, can be typed so.
#[must_use]
pub fn depth_key_of(word: &str) -> Option<DepthKey> {
    let (key, does) = word.split_once('=')?;
    let KeyChange::Key(key) = key_change(key)? else {
        return None;
    };
    let mut words = does.split(',');
    let mut next = || {
        let word = words.next()?;
        let mut all = DepthDoes::ALL.into_iter();
        all.find(|does| depth_does_word(*does) == word)
    };
    let does = [next()?, next()?, next()?, next()?];
    let whole = words.next().is_none();
    (whole && is_single(key)).then_some(DepthKey { key, does })
}

/// Whether this is one key and not several at once.
#[must_use]
pub fn is_single(key: KeyStroke) -> bool {
    if key.usage() == 0 {
        key.modifiers().is_power_of_two()
    } else {
        key.modifiers() == 0
    }
}

/// Why a key cannot do this by depth, for an error: the page has its own words, with the names of the keys.
pub(super) fn no_depth(why: NoDepth) -> &'static str {
    match why {
        NoDepth::Empty => "nothing would be typed",
        NoDepth::Nothing(_) => "one of the keys would never be tapped or pressed",
        NoDepth::Stays(..) => {
            "one of the keys could stay pressed; let it go at the first point on the way up"
        }
        NoDepth::Twice(_) => {
            "the same key is there twice, and one would let go what the other presses"
        }
        NoDepth::NotKept(..) => {
            "this keyboard cannot keep one of the keys as it was asked for: when the second point is passed again, it would do something else"
        }
        NoDepth::Points => "the second point must be below the first",
    }
}

/// What a person should know before a job by depth is asked for, where the sources of the keyboard disagree on its second point.
#[must_use]
pub fn second_point_note(can: DepthJobs, job: &ByDepth) -> Option<String> {
    let mm = |PressDepth(depth): PressDepth| format!("{}.{} mm", depth / 100, depth % 100 / 10);
    let other = can.second_elsewhere(job)?;
    let chosen = job.points?.second;
    Some(format!(
        "The second point may be at {} and not at {}: the sources disagree about this keyboard.",
        mm(other),
        mm(chosen)
    ))
}

/// What is typed at each moment, in a sentence for `dcx`: "w: press at the first point down, let go at the first point up".
#[must_use]
pub fn by_depth_words(job: &ByDepth) -> Vec<String> {
    let line = |typed: DepthKey| {
        let named = Moment::ALL.map(|m| (typed.at(m), m));
        let named = named
            .into_iter()
            .filter(|(does, _)| *does != DepthDoes::Nothing);
        let parts: Vec<String> = named
            .map(|(does, moment)| {
                let does = depth_does_word(does).replace('-', " ");
                format!("{does} {}", at_words(moment))
            })
            .collect();
        format!(
            "{}: {}",
            key_action_word(KeyAction::Key(typed.key)),
            parts.join(", ")
        )
    };
    job.typed().map(line).collect()
}

fn at_words(moment: Moment) -> &'static str {
    match moment {
        Moment::DownFirst => "at the first point down",
        Moment::DownSecond => "at the second point down",
        Moment::UpSecond => "at the second point up",
        Moment::UpFirst => "at the first point up",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_as_it_is_written() {
        let word = "shift=nothing,press,let-go,let-go";
        let typed = depth_key_of(word).unwrap();
        assert_eq!(depth_key_word(typed), word);
        assert_eq!(typed.key.modifiers(), 2);
        for wrong in [
            "w",
            "w=press",
            "w=press,nothing,nothing,let-go,tap",
            "w=press,nothing,nothing,go",
            "ctrl+w=tap,nothing,nothing,nothing",
            "mute=tap,nothing,nothing,nothing",
        ] {
            assert_eq!(depth_key_of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_job_is_told_in_words() {
        let walk = depth_key_of("w=press,nothing,nothing,let-go");
        let job = ByDepth {
            points: None,
            keys: [walk, None, None, None],
        };
        let words = ["w: press at the first point down, let go at the first point up"];
        assert_eq!(by_depth_words(&job), words);
    }
}
