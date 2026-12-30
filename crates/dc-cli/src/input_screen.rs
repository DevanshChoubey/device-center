//! A temporary keyboard picture. The API owns the timer and the release, even on Ctrl+C.

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use clap::Args;
use dc_api::ApiError;
use dc_api::input_devices::{
    InputDevices, SCREEN_SECONDS, has_screen, picture, screen_may_need_release,
};

use crate::app::{Wake, on_interrupt};
use crate::batteries::TICK;
use crate::input::{failed, find};
use crate::{Failure, USAGE, say};

#[derive(Debug, Args)]
pub(crate) struct Screen {
    /// Id prefix (at least 4 hex characters from `dcx input list`) or exact name.
    device: String,
    /// A local image, converted to 128 × 40 black and white pixels. Save other formats as PNG first.
    #[arg(
        value_name = "IMAGE.png",
        required_unless_present = "restore",
        conflicts_with = "restore"
    )]
    image: Option<PathBuf>,
    /// Return control to the keyboard without sending a picture. Use this if a picture stays on screen.
    #[arg(long)]
    restore: bool,
}

const UNCONFIRMED: &str = "The keyboard cannot confirm what it shows.";

impl Screen {
    pub(crate) fn run(&self, devices: &InputDevices, json: bool) -> Result<u8, Failure> {
        let device = find(devices, &self.device)?;
        if !has_screen(&device) {
            return Err(Failure::new(
                1,
                "Screen pictures require a wired Apex Pro TKL (2023) or Apex Pro Gen 3 (4.16). Nothing was sent.",
            ));
        }
        let id = device.peripheral.id;
        let recovery = format!("dcx input screen {} --restore", id.short());
        if self.restore {
            devices.release_screen(id).wait().map_err(|e| failed(&e))?;
        } else {
            let path = self
                .image
                .as_deref()
                .ok_or_else(|| Failure::new(USAGE, "Choose a PNG file or use --restore."))?;
            let picture = picture::read(path).map_err(|e| Failure::new(USAGE, e.to_string()))?;
            let wake = Arc::new(Wake::default());
            let interrupted = on_interrupt(Arc::clone(&wake))?;
            writeln!(
                io::stderr().lock(),
                "Keep dcx open and the keyboard plugged in for {SCREEN_SECONDS} seconds. Press Ctrl+C to release the screen early. {UNCONFIRMED}\nA static picture can cause burn-in. If it stays on screen, run `{recovery}`."
            )?;
            if interrupted.load(Ordering::SeqCst) {
                return Err(Failure::new(1, "Cancelled. Nothing was sent."));
            }
            let preview = devices.send_picture(id, picture);
            finish(
                || preview.sent.poll().map(|answer| answer.map(|_| ())),
                || preview.release.poll(),
                || preview.stop(),
                || interrupted.swap(false, Ordering::SeqCst),
                || wake.wait(TICK),
                &recovery,
            )?;
        }
        if json {
            say(&serde_json::json!({
                "format": 1, "picture_sent": !self.restore, "release_sent": true, "can_confirm": false,
            })
            .to_string())?;
        } else {
            say(&format!("Screen release request sent. {UNCONFIRMED}"))?;
        }
        Ok(0)
    }
}

fn release_error(error: &ApiError, recovery: &str) -> Failure {
    Failure::new(
        1,
        format!(
            "{} To request the keyboard’s own screen again, run `{recovery}`.",
            failed(error).message
        ),
    )
}

/// Never exit between sending the image and the API's release attempt, even if stdout closes.
fn finish(
    mut sent: impl FnMut() -> Option<Result<(), ApiError>>,
    mut released: impl FnMut() -> Option<Result<(), ApiError>>,
    stop: impl Fn(),
    mut interrupted: impl FnMut() -> bool,
    mut wait: impl FnMut(),
    recovery: &str,
) -> Result<(), Failure> {
    let mut sent_already = false;
    loop {
        if interrupted() {
            stop();
        }
        if !sent_already && let Some(result) = sent() {
            result.map_err(|e| {
                if screen_may_need_release(&e) || matches!(e, ApiError::Shutdown) {
                    release_error(&e, recovery)
                } else {
                    failed(&e)
                }
            })?;
            sent_already = true;
            let _ = writeln!(io::stderr().lock(), "Picture sent. {UNCONFIRMED}");
        }
        if sent_already && let Some(result) = released() {
            return result.map_err(|e| release_error(&e, recovery));
        }
        wait();
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;
    use std::cell::Cell;

    use super::*;
    use crate::args::{Cli, Command};
    use crate::input::InputCommand;

    #[test]
    fn choose_one_file_or_explicit_restore() {
        let parse = |args: &[&str]| {
            Cli::try_parse_from(
                ["dcx", "input", "screen", "abcd"]
                    .into_iter()
                    .chain(args.iter().copied()),
            )
        };
        for args in [
            &[][..],
            &["image.png", "--restore"],
            &["one.png", "two.png"],
        ] {
            assert!(parse(args).is_err());
        }
        for arg in ["restore", "my image.png", "--restore"] {
            let Command::Input {
                command: InputCommand::Screen(screen),
            } = parse(&[arg]).unwrap().command
            else {
                panic!("expected a screen command")
            };
            assert_eq!(screen.restore, arg == "--restore");
            assert_eq!(screen.image, (!screen.restore).then(|| PathBuf::from(arg)));
        }
    }

    // The API owns the 30-second deadline. Script its ticket completions here,
    // including a Ctrl+C while the send itself is still pending.
    #[test]
    fn wait_for_release_on_expiry_or_interrupt() {
        for interrupt in [None, Some(0), Some(2)] {
            let tick = Cell::new(0u8);
            let stopped = Cell::new(None);
            let done = finish(
                || (tick.get() == 1).then_some(Ok(())),
                || (tick.get() == 3).then_some(Ok(())),
                || stopped.set(Some(tick.get())),
                || interrupt == Some(tick.get()),
                || {
                    assert!(tick.get() < 3);
                    tick.set(tick.get().saturating_add(1));
                },
                "restore",
            );
            assert!(done.is_ok());
            assert_eq!(stopped.get(), interrupt);
            assert_eq!(tick.get(), 3);
        }
    }

    #[test]
    fn an_uncertain_send_with_a_failed_cleanup_gives_the_recovery_command() {
        // The API attempts cleanup before reporting the failed send on this ticket.
        let command = "dcx input screen abcd --restore";
        let error = finish(
            || {
                Some(Err(ApiError::Refused {
                    reason: dc_api::input_devices::SCREEN_TRANSFER_FAILED,
                }))
            },
            || panic!("cleanup has already failed"),
            || {},
            || false,
            || panic!("the send has an answer"),
            command,
        )
        .unwrap_err();
        assert!(error.message.contains(command));
    }

    #[test]
    fn a_failed_release_gives_the_recovery_command_but_a_refusal_does_not() {
        let command = "dcx input screen abcd --restore";
        for refused in [false, true] {
            let error = finish(
                || {
                    Some(if refused {
                        Err(ApiError::WritePending)
                    } else {
                        Ok(())
                    })
                },
                || {
                    assert!(!refused);
                    Some(Err(ApiError::NotConnected))
                },
                || {},
                || false,
                || panic!("both tickets have an answer"),
                command,
            )
            .unwrap_err();
            assert_eq!(error.message.contains(command), !refused);
        }
    }
}
