//! `mouse-helper`: started by `pkexec` for the app, see the library.

/// Nothing is said on the screen or in a log, whatever happens: the answer in the pipe has a word for it.
#[cfg(target_os = "linux")]
fn main() {
    use dc_mouse_helper::{Limits, Usb, confine, serve};

    // What it is asked comes through the pipe alone.
    if confine().is_none() || std::env::args_os().len() > 1 {
        return;
    }
    let limits = Limits::default();
    // Its end does not depend on the other side.
    let end = limits.whole.saturating_add(limits.idle);
    let clock = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(end);
        std::process::exit(1);
    });
    if clock.is_ok() {
        serve(
            std::io::stdin().lock(),
            std::io::stdout().lock(),
            &Usb::system(),
            limits,
        );
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
