//! `dcx report`: what an owner tells of their device (`dc_api::works`), as the app's "Report that it works" has it.
//! It prints the text and the link of the form, and opens nothing: the person does.

use std::io::Write as _;

use dc_api::check::Report;
use dc_api::works::{Answer, Group, Told};

use crate::{Failure, USAGE};

const RECORDING: &str =
    "This is a recording, not a real device, so there is nothing to report and no link.";
/// A device that is not listed, or a check by a running app that is older than this command.
const NOTHING_FOUND: &str = "The check found no device to report on. If Device Center is running in an older version, close it \
                             and try again.";
const NOTHING_SENT: &str = "Nothing was sent. Open the link, read the form and send it yourself; what you send there is \
                            public.";

/// What `dcx report` is told.
#[derive(Debug, clap::Args)]
pub(crate) struct ReportArgs {
    /// Id prefix (at least 4 hex characters) or exact name: see `dcx list`, and for a mouse or
    /// keyboard on USB `dcx input list`.
    pub(crate) device: String,
    /// What you tried and saw working, with commas between: `battery,noise`. Without it the command says
    /// which words the device has.
    #[arg(long, value_delimiter = ',', value_parser = group_of)]
    works: Vec<Group>,
    /// What you tried and saw not working.
    #[arg(long, value_delimiter = ',', value_parser = group_of)]
    fails: Vec<Group>,
}

/// The group a word of the command line names.
pub(crate) fn group_of(word: &str) -> Result<Group, String> {
    let found = Group::ALL.into_iter().find(|g| g.word() == word);
    found.ok_or_else(|| format!("it is one of: {}", words(&Group::ALL)))
}

fn words(groups: &[Group]) -> String {
    let words: Vec<&str> = groups.iter().map(|g| g.word()).collect();
    words.join(", ")
}

/// Prints the text, and the link once something was tried. What is only for the person goes to stderr.
pub(crate) fn print(report: &Report, args: &ReportArgs, recording: bool) -> Result<u8, Failure> {
    let (out, note) = write(report, &args.works, &args.fails, recording)?;
    write!(std::io::stdout().lock(), "{out}")?;
    let _ = writeln!(std::io::stderr().lock(), "{note}");
    Ok(0)
}

fn write(
    report: &Report,
    works: &[Group],
    fails: &[Group],
    recording: bool,
) -> Result<(String, String), Failure> {
    let Some(subject) = report.subject.clone() else {
        return Err(Failure::new(
            1,
            format!("{} {NOTHING_FOUND}", report.first_line),
        ));
    };
    let mut told = Told::about(subject);
    let has = words(told.subject().groups());
    let said = [(works, Answer::Works), (fails, Answer::DoesNotWork)];
    for (groups, answer) in said {
        for group in groups {
            if !told.subject().groups().contains(group) {
                let text = format!("The device has no `{}`. It has: {has}.", group.word());
                return Err(Failure::new(USAGE, text));
            }
            let before = told.answer(*group);
            if before != Answer::NotTried && before != answer {
                let text = format!("`{}` cannot both work and not work.", group.word());
                return Err(Failure::new(USAGE, text));
            }
            told.say(*group, answer);
        }
    }
    let mut out = told.text();
    let confirmed = told.subject().confirmed();
    let confirmed = confirmed.map_or_default(|c| {
        let detail = c.detail().map_or_default(|d| format!(". {d}"));
        format!("{}{detail}\n", c.title())
    });
    let note = if recording {
        RECORDING.to_owned()
    } else if told.says_something() {
        out.push('\n');
        out.push_str(&told.link());
        out.push('\n');
        NOTHING_SENT.to_owned()
    } else {
        format!(
            "Say what you tried, only what you saw yourself, to get the link: --works and --fails take {has}."
        )
    };
    Ok((out, format!("{confirmed}{note}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A report as the app would hand it over: a subject cannot be made here, so it is read as it crosses the
    /// connection to the running app.
    fn report() -> Report {
        serde_json::from_value(serde_json::json!({
            "first_line": "All is well.",
            "well": true,
            "text": "",
            "subject": {
                "model": "Sony WH-1000XM4",
                "product": "054C:0D58",
                "firmware": null,
                "app": "0.1.25",
                "system": "macOS 15.2 (aarch64)",
                "connection": "Bluetooth",
                "groups": ["Connecting", "Battery", "Noise"],
            },
        }))
        .unwrap()
    }

    #[test]
    fn the_link_comes_once_something_was_tried() {
        let (out, note) = write(&report(), &[], &[], false).unwrap();
        assert!(!out.contains("http"), "{out}");
        assert!(out.ends_with("- Battery: not tried\n- Noise control: not tried\n"));
        assert!(note.contains("connecting, battery, noise"), "{note}");
        assert!(
            note.starts_with("Confirmed by 1 owner. On Linux.\n"),
            "{note}"
        );

        let (out, note) = write(&report(), &[Group::Battery], &[Group::Noise], false).unwrap();
        assert!(
            out.contains("- Battery: works\n- Noise control: does not work\n\nhttps://github.com/")
        );
        let link = out.lines().last().unwrap();
        assert!(link.contains("template=device.yml") && link.contains("Battery%3A%20works"));
        assert!(note.contains("Nothing was sent"));
    }

    #[test]
    fn a_recording_has_no_link() {
        let (out, note) = write(&report(), &[Group::Battery], &[], true).unwrap();
        assert!(!out.contains("http") && note.ends_with(RECORDING));
    }

    #[test]
    fn what_cannot_be_is_refused() {
        let no = |works: &[Group], fails: &[Group]| {
            write(&report(), works, fails, false).unwrap_err().message
        };
        assert!(no(&[Group::Dpi], &[]).contains("connecting, battery, noise"));
        assert!(no(&[Group::Battery], &[Group::Battery]).contains("both"));
        assert!(group_of("nois").unwrap_err().contains("noise, sound"));
        assert_eq!(group_of("polling-rate"), Ok(Group::PollingRate));
        let computer = Report {
            subject: None,
            ..report()
        };
        assert!(write(&computer, &[], &[], false).is_err());
    }
}
