//! Fetching the answer of a mouse that sends none by itself.

use dc_protocol::input::fetched::{Fetch, Fetcher, Fetching};

use super::HidError;

/// Fetches the input report of a [`dc_protocol::input::Channel::Fetched`] with `get`, until it is the answer. Empty when the device did not take the question.
/// `get` is given a buffer with the number of the report in front, and says how many bytes came.
pub(super) fn fetched(
    (number, length): (u8, usize),
    how: Fetching,
    mut get: impl FnMut(&mut [u8]) -> Result<usize, HidError>,
) -> Result<Vec<u8>, HidError> {
    let mut fetcher = Fetcher::new(how, number);
    loop {
        let mut report = vec![0; length.saturating_add(1)];
        if let Some(first) = report.first_mut() {
            *first = number;
        }
        let got = get(&mut report)?;
        report.truncate(got);
        match fetcher.take(&report) {
            Fetch::Again => std::thread::sleep(how.every()),
            Fetch::Said(said) => return Ok(said),
            Fetch::Lost => return Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_for_by_its_number_until_it_is_there() {
        let mut says = vec![&[1_u8, 0, 0, 0, 7][..], &[2], &[0; 33]];
        let answer = fetched((6, 32), Fetching::Emptied, |buffer| {
            assert_eq!((buffer.len(), buffer[0]), (33, 6));
            assert!(buffer[1..].iter().all(|b| *b == 0));
            let next = says.pop().unwrap();
            buffer[..next.len()].copy_from_slice(next);
            Ok(next.len())
        });
        assert_eq!(answer, Ok(vec![6, 1, 0, 0, 0, 7]));
        assert_eq!(says, Vec::<Vec<u8>>::new());
    }

    #[test]
    fn what_was_not_taken_is_empty_and_an_error_ends_it() {
        let old = |buffer: &mut [u8]| {
            buffer[..3].copy_from_slice(&[1, 1, 0x62]);
            Ok(32)
        };
        assert_eq!(
            fetched((0xBA, 31), Fetching::AfterBusy, old),
            Ok(Vec::new())
        );
        let gone = |_: &mut [u8]| Err(HidError::Unplugged);
        let answer = fetched((6, 32), Fetching::Emptied, gone);
        assert_eq!(answer, Err(HidError::Unplugged));
    }
}
