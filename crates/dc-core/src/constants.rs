//! Reading back the constant texts and lists that snapshots hold as `&'static`.
//!
//! The running app sends snapshots to `dcx`, which has the same constants but cannot tell which
//! one arrived, so it keeps one copy of each. The store is the one exception to rule C6 (no global
//! state): it only ever answers with a value equal to the one it was given.

use std::sync::{Mutex, PoisonError};

use serde::de::{Deserialize, Deserializer, Error};

/// More different constants than any build has; the store grows no further (rule D5).
const LIMIT: usize = 1024;

/// One kept copy of each different value of `T`.
pub struct Constants<T: ?Sized + 'static>(Mutex<Vec<&'static T>>);

impl<T: ?Sized + PartialEq> Constants<T> {
    /// An empty store.
    #[must_use]
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// The kept copy of `value`, or `None` when the store is full.
    pub fn keep(&self, value: Box<T>) -> Option<&'static T> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(same) = kept.iter().find(|k| ***k == *value) {
            return Some(same);
        }
        if kept.len() >= LIMIT {
            return None;
        }
        let new: &'static T = Box::leak(value);
        kept.push(new);
        Some(new)
    }
}

impl<T: ?Sized + PartialEq> Default for Constants<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// A constant text. serde would borrow a field written `&'static str` from its input, which never
/// lives that long, so a type that is read back names this instead.
pub type Text = &'static str;

static TEXTS: Constants<str> = Constants::new();

/// A constant text, for `#[serde(deserialize_with)]`.
///
/// # Errors
/// The deserializer's own, or too many different texts.
pub fn text<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
    keep_text(String::deserialize(d)?)
}

/// A constant text or none, for `#[serde(deserialize_with)]`.
///
/// # Errors
/// As [`text`].
pub fn optional_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<&'static str>, D::Error> {
    Option::<String>::deserialize(d)?.map(keep_text).transpose()
}

/// Pairs of a value and a constant text, for `#[serde(deserialize_with)]`.
///
/// # Errors
/// As [`text`].
pub fn with_text<'de, D, T>(d: D) -> Result<Vec<(T, &'static str)>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Vec::<(T, String)>::deserialize(d)?
        .into_iter()
        .map(|(value, text)| Ok((value, keep_text(text)?)))
        .collect()
}

fn keep_text<E: Error>(text: String) -> Result<&'static str, E> {
    TEXTS
        .keep(text.into_boxed_str())
        .ok_or_else(|| E::custom("too many different texts"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_are_kept_once_and_the_store_is_bounded() {
        let store: Constants<str> = Constants::new();
        let first = store.keep("a".into()).unwrap();
        assert!(std::ptr::eq(first, store.keep("a".into()).unwrap()));
        for i in 1..LIMIT {
            assert!(store.keep(i.to_string().into()).is_some());
        }
        assert_eq!(store.keep("one more".into()), None);
        assert_eq!(store.keep("a".into()), Some("a"));
    }
}
