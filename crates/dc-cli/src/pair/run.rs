//! `dcx pair`: find the device, confirm, pair, answer its questions, report.

use std::fmt::Write as _;
use std::io;
use std::time::Duration;

use dc_api::{
    AdapterView, Answer, CancelReason, CodeKind, DeviceManager, NearbyRow, PAIR_EFFECT,
    PairConfirmation, PairDone, PairFailure, PairView, Pairing, Prompt, Recognition, Scan, Support,
};
use tokio::time::{Instant, sleep_until};

use super::{
    DONE, FAILED, Interrupt, NEEDS_TERMINAL, REFUSED, Terminal, adapter_notice, after, brand_label,
    errln, facts, grouped, name_of, out, outln, yes,
};
use crate::select::MIN_PREFIX;

/// How long `dcx pair` looks for the device it was named by.
const FIND_LIMIT: Duration = Duration::from_secs(10);
/// How long after the first match it keeps looking for a second one with the same name, so a name
/// that fits two devices is refused rather than guessed. A first match close to [`FIND_LIMIT`]
/// still gets the whole time.
const MATCH_SETTLE: Duration = Duration::from_secs(2);
/// How long after pairing `dcx pair` waits for the model information (ruling 12).
const MODEL_NOT_REPORTED_AFTER: Duration = Duration::from_secs(15);

/// `dcx pair`: pairs the nearby device `target` names. Returns the exit code: 0 paired, 1 failed,
/// 2 refused.
pub(crate) async fn run_pair(m: &DeviceManager, target: &str, t: &mut impl Terminal) -> u8 {
    run_pair_with(m, target, t, Interrupt::ctrl_c()).await
}

/// [`run_pair`] with the interrupt given. One interrupt listener covers the whole run, from the
/// search to the last line, so Ctrl-C works at every step, including the confirmation.
pub(crate) async fn run_pair_with(
    m: &DeviceManager,
    target: &str,
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
) -> u8 {
    // main.rs refuses before it starts anything; this keeps the runner safe on its own.
    if !t.is_tty() {
        errln(t, NEEDS_TERMINAL);
        return REFUSED;
    }
    let mut scan = m.scan();
    let row = match find(&mut scan, target, &mut interrupt).await {
        Found::One(row) => *row,
        Found::Many(rows) => {
            let mut text = format!("\"{target}\" matches {} nearby devices:\n", rows.len());
            for r in &rows {
                let _ = writeln!(text, "  {}  {}", r.id.short(), name_of(r));
            }
            text.push_str("Give the id instead (at least 4 characters of it).");
            errln(t, &text);
            return REFUSED;
        }
        Found::Nothing => {
            errln(
                t,
                &format!(
                    "No nearby device matches \"{target}\". Put it in pairing mode, keep it close \
                     and try again; `dcx scan` lists what is nearby."
                ),
            );
            return REFUSED;
        }
        Found::Unavailable(notice) => {
            errln(t, &notice);
            return FAILED;
        }
        Found::Interrupted => {
            errln(t, "Nothing was paired.");
            return REFUSED;
        }
    };
    let name = name_of(&row);
    if let Some(why) = not_to_be_paired(&row, &name) {
        errln(t, &why);
        return REFUSED;
    }
    out(t, &facts(&row));
    out(t, &format!("Pair {name} with this computer? [y/N] "));
    let confirmed = tokio::select! {
        biased;
        () = interrupt.fire() => false,
        line = t.read_line() => line.is_ok_and(|l| yes(&l)),
    };
    if !confirmed {
        out(t, "\n");
        errln(t, "Nothing was paired.");
        return REFUSED;
    }
    let mut pairing = match m.pair(PairConfirmation::shown(&row, PAIR_EFFECT)) {
        Ok(p) => p,
        Err(e) => {
            // Ruling 20: the ApiError's own sentence.
            errln(t, &format!("{e}"));
            return FAILED;
        }
    };
    outln(
        t,
        "Pairing with this computer… Stops by itself after 60 seconds.",
    );
    let code = drive(&mut pairing, &name, t, &mut interrupt).await;
    // The scan lives until here: pairing needs its row.
    drop(scan);
    code
}

/// Why the row is not offered for pairing, if it is not.
fn not_to_be_paired(row: &NearbyRow, name: &str) -> Option<String> {
    if row.paired {
        Some(format!(
            "{name} is already paired with this computer. `dcx list` shows it."
        ))
    } else if !row.pairable() {
        Some(format!(
            "{name} is heard only over Bluetooth Low Energy, so its sound cannot be paired yet. \
             Keep it in pairing mode and try again. Nothing was paired."
        ))
    } else {
        None
    }
}

/// What looking for the named device found.
enum Found {
    One(Box<NearbyRow>),
    Many(Vec<NearbyRow>),
    Nothing,
    /// Bluetooth cannot scan; the words say why.
    Unavailable(String),
    Interrupted,
}

/// The rows `query` names: an id prefix (at least [`MIN_PREFIX`] hex characters) or an exact name.
fn matching<'a>(rows: &'a [NearbyRow], query: &str) -> Vec<&'a NearbyRow> {
    let prefix = (query.len() >= MIN_PREFIX && query.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| query.to_ascii_lowercase());
    rows.iter()
        .filter(|r| {
            r.name.as_deref() == Some(query)
                || prefix
                    .as_deref()
                    .is_some_and(|p| r.id.to_string().starts_with(p))
        })
        .collect()
}

async fn find(scan: &mut Scan, query: &str, interrupt: &mut Interrupt<'_>) -> Found {
    let limit = after(FIND_LIMIT);
    let mut first_match: Option<Instant> = None;
    // The last adapter report that was not Unknown: a scan that ends resets it.
    let mut adapter = AdapterView::Unknown;
    loop {
        let view = scan.view();
        if view.adapter != AdapterView::Unknown {
            adapter = view.adapter.clone();
        }
        if let Some(notice) = adapter_notice(&adapter) {
            return Found::Unavailable(notice);
        }
        let rows = matching(&view.rows, query);
        if !rows.is_empty() && first_match.is_none() {
            first_match = Some(Instant::now());
        }
        // A device heard over Low Energy first answers classic inquiry later: wait for that.
        let settled = first_match.map_or(limit, |at| at.checked_add(MATCH_SETTLE).unwrap_or(at));
        let wake = if rows.iter().any(|r| !r.pairable()) {
            limit.max(settled)
        } else {
            settled
        };
        if Instant::now() >= wake {
            return match rows.as_slice() {
                [] => Found::Nothing,
                [one] => Found::One(Box::new((*one).clone())),
                many => Found::Many(many.iter().map(|r| (*r).clone()).collect()),
            };
        }
        tokio::select! {
            () = interrupt.fire() => return Found::Interrupted,
            () = sleep_until(wake) => {}
            _ = scan.changed() => {}
        }
    }
}

/// How a question ended.
enum Asked {
    /// An answer, or a cancel, was sent (or nothing is asked: a code to type).
    Done,
    /// Ctrl-C came first; nothing was sent.
    Interrupted,
    /// dc-api closed the question first; nothing was sent.
    Closed(PairView),
}

/// A typed line, or why there is none.
enum Read {
    Line(io::Result<String>),
    Interrupted,
    Closed(PairView),
}

/// Reads one line, unless Ctrl-C or dc-api's closing the question comes first (a timeout, a
/// cancel that settles, `Done`): then the read is dropped and its line, if it comes, is not used.
async fn read(
    pairing: &mut Pairing,
    prompt: &Prompt,
    t: &mut impl Terminal,
    interrupt: &mut Interrupt<'_>,
) -> Read {
    let open = PairView::Prompt(prompt.clone());
    loop {
        tokio::select! {
            biased;
            () = interrupt.fire() => return Read::Interrupted,
            v = pairing.changed() => {
                // The watch may still hold this question as news; that is not a closing.
                if v != open {
                    return Read::Closed(v);
                }
            }
            line = t.read_line() => return Read::Line(line),
        }
    }
}

/// A typed code as it is sent: this CLI shows a passkey grouped ("482 915"), so a user types it
/// that way. ASCII spaces are not part of any code and are dropped; anything else is sent as
/// typed and the transport judges it.
fn typed_code(line: &str) -> String {
    line.chars()
        .filter(|c| *c != ' ')
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Asks what `prompt` asks and sends the answer.
async fn ask(
    pairing: &mut Pairing,
    prompt: &Prompt,
    name: &str,
    shown_code: &mut Option<String>,
    t: &mut impl Terminal,
    interrupt: &mut Interrupt<'_>,
) -> Asked {
    match prompt {
        Prompt::ConfirmNumber { passkey } => {
            *shown_code = None;
            out(
                t,
                &format!("Does this code match? {} [y/N] ", grouped(*passkey)),
            );
            match read(pairing, prompt, t, interrupt).await {
                Read::Line(Ok(line)) => {
                    pairing.answer(if yes(&line) { Answer::Yes } else { Answer::No });
                }
                // No answer was given, so none is made up: it is not "the codes did not match".
                Read::Line(Err(_)) => pairing.cancel(),
                Read::Interrupted => return Asked::Interrupted,
                Read::Closed(v) => return Asked::Closed(v),
            }
            Asked::Done
        }
        Prompt::EnterCode { kind } => {
            *shown_code = None;
            match kind {
                CodeKind::Pin | CodeKind::Passkey => {}
            }
            outln(
                t,
                &format!("Enter the code for {name} (shown as you type):"),
            );
            // Never logged, never printed back (rule D7).
            match read(pairing, prompt, t, interrupt).await {
                Read::Line(Ok(code)) if !typed_code(&code).is_empty() => {
                    pairing.answer(Answer::Code(typed_code(&code)));
                }
                Read::Line(Ok(_) | Err(_)) => pairing.cancel(),
                Read::Interrupted => return Asked::Interrupted,
                Read::Closed(v) => return Asked::Closed(v),
            }
            Asked::Done
        }
        Prompt::ShowCode { code, .. } => {
            if shown_code.as_deref() != Some(code.as_str()) {
                let text = match (code.len(), code.bytes().all(|b| b.is_ascii_digit())) {
                    (6, true) => code
                        .split_at_checked(3)
                        .map_or_else(|| code.clone(), |(a, b)| format!("{a} {b}")),
                    _ => code.clone(),
                };
                outln(t, &format!("Type this code on {name}: {text}"));
                *shown_code = Some(code.clone());
            }
            Asked::Done
        }
    }
}

/// Follows the pairing to its end, asking what it asks.
async fn drive(
    pairing: &mut Pairing,
    name: &str,
    t: &mut impl Terminal,
    interrupt: &mut Interrupt<'_>,
) -> u8 {
    let mut cancelled = false;
    // Whether the question the view holds was already asked (it stays in the view until the next
    // change, and is never asked twice, nor after a cancel).
    let mut handled = false;
    let mut shown_code: Option<String> = None;
    let mut view = pairing.view();
    loop {
        match &view {
            PairView::Prompt(prompt) if !cancelled && !handled => {
                handled = true;
                match ask(pairing, prompt, name, &mut shown_code, t, interrupt).await {
                    Asked::Done => {}
                    Asked::Interrupted => {
                        cancelled = true;
                        announce_cancel(t, &view);
                        pairing.cancel();
                        view = pairing.view();
                        continue;
                    }
                    Asked::Closed(v) => {
                        match &v {
                            PairView::Prompt(_) => {}
                            PairView::Starting
                            | PairView::Pairing
                            | PairView::Bonded
                            | PairView::Done(_) => outln(t, "\nThe code prompt closed."),
                        }
                        view = v;
                        handled = false;
                        continue;
                    }
                }
            }
            PairView::Starting | PairView::Pairing | PairView::Bonded | PairView::Prompt(_) => {}
            PairView::Done(Ok(done)) => return finish(pairing, done, name, t, interrupt).await,
            PairView::Done(Err(failure)) => {
                errln(t, &failure_text(failure, name));
                return match failure {
                    PairFailure::AlreadyPaired => REFUSED,
                    PairFailure::TimedOut
                    | PairFailure::Rejected
                    | PairFailure::NotReached
                    | PairFailure::Cancelled { .. }
                    | PairFailure::Busy
                    | PairFailure::NotOnThisPlatform
                    | PairFailure::Bluetooth { .. } => FAILED,
                };
            }
        }
        tokio::select! {
            () = interrupt.fire(), if !cancelled => {
                cancelled = true;
                announce_cancel(t, &view);
                pairing.cancel();
                view = pairing.view();
            }
            v = pairing.changed() => {
                if v != view {
                    handled = false;
                }
                view = v;
            }
        }
    }
}

/// What Ctrl-C does: before `Bonded` it cancels; after, the device is paired and stays so.
fn announce_cancel(t: &mut impl Terminal, view: &PairView) {
    match view {
        PairView::Bonded => outln(t, "\nAlready paired; finishing up."),
        PairView::Starting | PairView::Pairing | PairView::Prompt(_) | PairView::Done(_) => {
            outln(t, "\nCancelling…");
        }
    }
}

/// The sentences of a failed pairing: the app's banner (design/mock/index.html:1182-1185, commit
/// ad7aa27), each ending "Nothing was paired.".
pub(super) fn failure_text(failure: &PairFailure, name: &str) -> String {
    match failure {
        PairFailure::Cancelled {
            reason: CancelReason::CodesDidNotMatch,
        } => format!(
            "You said the codes did not match. Pairing with {name} was stopped on this computer. \
             Nothing was paired."
        ),
        PairFailure::Cancelled {
            reason: CancelReason::ByUser,
        } => format!("Pairing cancelled. {name} was not paired."),
        PairFailure::TimedOut => format!(
            "Pairing timed out. {name} did not finish pairing within 60 seconds. Nothing was \
             paired."
        ),
        PairFailure::Rejected => format!(
            "Pairing was rejected. {name} refused the pairing, or did not accept the code it was \
             given. Nothing was paired."
        ),
        PairFailure::NotReached => format!(
            "Could not reach {name}. It may be switched off, out of range or not in pairing mode. \
             Device Center cannot tell which. Nothing was paired."
        ),
        PairFailure::AlreadyPaired => {
            format!("{name} is already paired with this computer. `dcx list` shows it.")
        }
        PairFailure::Busy => "Another pairing is in progress. Nothing was paired.".to_owned(),
        PairFailure::NotOnThisPlatform => {
            adapter_notice(&AdapterView::NotOnThisPlatform).unwrap_or_default()
        }
        PairFailure::Bluetooth { error } => {
            format!("Bluetooth error: {error}. Nothing was paired.")
        }
    }
}

/// What a finished pairing says before the model check: the success title (mock :1169), then
/// what is not as expected. The not-connected line is the Task 12 ruling's, ending for the CLI.
pub(super) fn paired_lines(done: &PairDone, name: &str) -> Vec<String> {
    let mut lines = vec![format!("Paired with this computer. {name} is now paired.")];
    if !done.connected {
        lines.push(
            "Not connected yet. Connect it from your system's Bluetooth settings.".to_owned(),
        );
    }
    if !done.listed {
        lines
            .push("Not listed yet. It appears in `dcx list` when Bluetooth reports it.".to_owned());
    }
    lines
}

/// What the model check says once decided (mock :1169-1181, ruling 12, ruling 6 for a model with
/// no controls). `Checking` here means the wait ran out: the device did not report its model.
pub(super) fn model_lines(recognised: Recognition, name: &str) -> Vec<String> {
    match recognised {
        Recognition::Model {
            name: model,
            brand,
            support,
        } => {
            let more = match support {
                Support::InApp => {
                    "Matched by the model information it reported. Controls are untested on \
                     hardware."
                }
                Support::CliOnly => {
                    "Matched by the model information it reported. Its settings are in the dcx \
                     command-line tool for now."
                }
                Support::NotPorted => "Controls for this model are not supported yet.",
            };
            vec![
                format!("Recognised as {} {model}", brand_label(brand)),
                more.to_owned(),
            ]
        }
        Recognition::NoMatch => vec![format!(
            "Paired. {name} matches no model Device Center supports. It works as a normal audio \
             device. Device Center shows no controls for it."
        )],
        Recognition::Checking => vec![format!(
            "Paired. {name} did not report its model. Device Center cannot tell whether it is \
             supported, so it shows no controls. It works as a normal audio device."
        )],
    }
}

/// Reports the pairing, then the model check.
async fn finish(
    pairing: &mut Pairing,
    done: &PairDone,
    name: &str,
    t: &mut impl Terminal,
    interrupt: &mut Interrupt<'_>,
) -> u8 {
    for line in paired_lines(done, name) {
        outln(t, &line);
    }
    // Never connected: services never resolved, so the device could not report a model and none
    // is awaited (the app's `done_view` and `watch_model` do the same).
    if !done.connected {
        return DONE;
    }
    let mut recognised = done.recognised;
    if recognised == Recognition::Checking && !interrupt.has_fired() {
        outln(t, "Checking the model…");
    }
    let deadline = after(MODEL_NOT_REPORTED_AFTER);
    let mut timed_out = false;
    // Ctrl-C ends the wait (the device is paired either way), also one that came earlier.
    while recognised == Recognition::Checking && !timed_out && !interrupt.has_fired() {
        tokio::select! {
            () = interrupt.fire() => {}
            () = sleep_until(deadline) => timed_out = true,
            v = pairing.changed() => {
                if let PairView::Done(Ok(d)) = v {
                    recognised = d.recognised;
                }
            }
        }
    }
    if recognised == Recognition::Checking && !timed_out {
        return DONE;
    }
    for line in model_lines(recognised, name) {
        outln(t, &line);
    }
    DONE
}
