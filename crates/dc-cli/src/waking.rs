//! Half a minute after waking up: one Corsair headset and one mouse are not changed before that, and the command waits it out.

use std::io::Write as _;
use std::time::Duration;

use dc_api::headsets::JUST_WOKE;
use dc_api::{ApiError, WriteOutcome};

/// How long between two tries, and how many: a little more than the half minute.
const PAUSE: Duration = Duration::from_secs(1);
const TRIES: u8 = 40;
const WAITS: &str = "This computer may have woken up a moment ago, and this device is not changed in the first half minute after that. Waiting...";

/// Asks for a change, and once more each second while the only thing in the way is that the computer may have just woken up.
pub(crate) fn wait_out(
    ask: impl FnMut() -> Result<WriteOutcome, ApiError>,
) -> Result<WriteOutcome, ApiError> {
    let says = || drop(writeln!(std::io::stderr(), "{WAITS}"));
    wait_with(ask, says, || std::thread::sleep(PAUSE))
}

fn wait_with(
    mut ask: impl FnMut() -> Result<WriteOutcome, ApiError>,
    says: impl FnOnce(),
    pause: impl Fn(),
) -> Result<WriteOutcome, ApiError> {
    let too_soon = |end: &Result<_, ApiError>| matches!(end, Err(ApiError::Refused { reason }) if *reason == JUST_WOKE);
    let mut end = ask();
    if too_soon(&end) {
        says();
        for _ in 0..TRIES {
            pause();
            end = ask();
            if !too_soon(&end) {
                break;
            }
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const WOKE: Result<WriteOutcome, ApiError> = Err(ApiError::Refused { reason: JUST_WOKE });

    /// How it ended, how often it was asked, and how often it said that it waits.
    fn run(after: u32, then: &Result<WriteOutcome, ApiError>) -> (bool, u32, u32) {
        let (asked, said) = (Cell::new(0), Cell::new(0));
        let ask = || {
            asked.set(u32::saturating_add(asked.get(), 1));
            if asked.get() > after {
                then.clone()
            } else {
                WOKE
            }
        };
        let end = wait_with(ask, || said.set(u32::saturating_add(said.get(), 1)), || {});
        (end == *then, asked.get(), said.get())
    }

    #[test]
    fn it_waits_only_after_waking_and_says_so_once() {
        let done = Ok(WriteOutcome::Confirmed);
        assert_eq!(run(0, &done), (true, 1, 0));
        assert_eq!(run(5, &done), (true, 6, 1));
        // Any other refusal ends it at once.
        let other = Err(ApiError::Refused { reason: "another" });
        assert_eq!(run(0, &other), (true, 1, 0));
        assert_eq!(run(2, &other), (true, 3, 1));
        // And it never waits for ever.
        assert_eq!(run(1000, &done), (false, 41, 1));
    }
}
