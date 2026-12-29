//! "Try it" on a gaming headset (design/mock/try-it.js `npages` and `novaPage`, approved 2026-12-29 by the coordinator, under the owner's
//! delegation): the row on the page of the headset, and the words of its page. No egui.

use std::time::Instant;

use dc_api::headsets::{
    HEADSET_TRIAL, HEADSET_TRIAL_CHANGE, HEADSET_TRIAL_QUESTION, HEADSET_TRIAL_THEN,
    HEADSET_TRIAL_UNSURE, HeadsetOpened, HeadsetSnapshot, HeadsetState, HeadsetTrial,
    HeadsetTrialView,
};

use super::input::trial::{About, Around, Ran, TrialPage, Which, page_of};

/// The row of what can be tried.
pub const ROW: (&str, &str) = (
    HEADSET_TRIAL,
    "It is not certain how to set it on this model. Find out on your headset: the old value goes back unless you say that it worked.",
);

/// The line of what a trial opened.
#[must_use]
pub fn opened(is: &HeadsetOpened) -> String {
    format!(
        "For all headsets of this model with firmware {}.",
        is.headset
    )
}

/// The page of the trial of this headset. `None` when nothing can be tried on it, and no trial of it is under way or just over.
#[must_use]
pub(crate) fn page(
    s: &HeadsetSnapshot,
    view: Option<&HeadsetTrialView>,
    around: Around<'_>,
    now: Instant,
) -> Option<TrialPage> {
    let can = s.trial == HeadsetTrial::Can;
    if view.is_none() && !can {
        return None;
    }
    let about = About {
        id: s.peripheral.id,
        it: "headset",
        many: false,
        which: Which::Headset,
        title: HEADSET_TRIAL,
        unsure: HEADSET_TRIAL_UNSURE,
        other: HEADSET_TRIAL_UNSURE,
        change: HEADSET_TRIAL_CHANGE,
        value: view.map_or("another value", |v| &v.value),
        question: HEADSET_TRIAL_QUESTION,
        only_you: "The headset says that it has the new value. Only you can hear whether it does what it should.",
        then: HEADSET_TRIAL_THEN,
        care: None,
        fails: "the headset goes off or the computer",
        finds: "the next time it finds the headset",
        ready: can && s.state == HeadsetState::On,
        now: None,
        saved: Some("All ten bands are kept on this computer."),
        asks: "The headset is asked whether it has it",
        ways: &[0],
        stays: true,
        every: "all headsets",
    };
    let ran = view.map(|view| Ran {
        stage: view.stage,
        old: &view.old,
        report: view.report.as_ref(),
        way: 0,
    });
    Some(page_of(&about, ran, around, now))
}
