//! Game controllers on a Mac, the part that is plain data. The calls are in `sys::controllers`.

use std::fmt;

/// A controller, as macOS tells it.
#[derive(Clone, PartialEq, Eq)]
pub struct RawController {
    /// Its kind, such as `DualSense`.
    pub category: String,
    /// The name its maker gave it. Not unique.
    pub name: Option<String>,
    /// Which one it is of those with the same kind and name, from 0.
    pub nth: usize,
    /// How full its battery is, in thousandths.
    pub thousandths: u16,
    /// The state of its battery, as macOS numbers it.
    pub state: isize,
}

impl fmt::Debug for RawController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the name (rule D7).
        f.debug_struct("RawController")
            .field("category", &self.category)
            .field("thousandths", &self.thousandths)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl RawController {
    /// Those of a list of kind, name, level from 0.0 to 1.0, and state, sorted, and those that look the same numbered.
    pub fn numbered(list: impl Iterator<Item = (String, Option<String>, f32, isize)>) -> Vec<Self> {
        let mut found: Vec<Self> = list
            .map(|(category, name, level, state)| Self {
                category,
                name,
                nth: 0,
                thousandths: thousandths(level),
                state,
            })
            .collect();
        found.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
        let mut nth = 0usize;
        for at in 1..found.len() {
            let same = matches!(found.get(at.saturating_sub(1)..=at), Some([a, b]) if a.category == b.category && a.name == b.name);
            nth = if same { nth.saturating_add(1) } else { 0 };
            if let Some(controller) = found.get_mut(at) {
                controller.nth = nth;
            }
        }
        found
    }
}

/// `level` in thousandths; 0 for what is no level, which counts as not known.
fn thousandths(level: f32) -> u16 {
    if !(0.0..=1.0).contains(&level) {
        return 0;
    }
    #[expect(
        clippy::float_arithmetic,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "macOS gives a float, checked just above to be from 0 to 1"
    )]
    let whole = (level * 1000.0).round() as u16;
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_of_one_kind_are_numbered_and_the_order_is_stable() {
        let one =
            |category: &str, level| (category.to_owned(), Some("Made up".to_owned()), level, 0);
        let list = [
            one("Xbox One", 0.5),
            one("DualSense", 0.25),
            one("DualSense", 1.0),
        ];
        let found = RawController::numbered(list.into_iter());
        let told: Vec<_> = found
            .iter()
            .map(|c| (c.category.as_str(), c.nth, c.thousandths))
            .collect();
        assert_eq!(
            told,
            [
                ("DualSense", 0, 250),
                ("DualSense", 1, 1000),
                ("Xbox One", 0, 500)
            ]
        );
        assert!(!format!("{found:?}").contains("Made up"));
    }

    #[test]
    fn what_is_no_level_is_0() {
        for wrong in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
            assert_eq!(thousandths(wrong), 0);
        }
    }
}
