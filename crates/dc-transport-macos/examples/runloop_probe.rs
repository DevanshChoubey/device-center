//! `runloop_probe [seconds]`: hardware gate HW-M0 (see `dc_transport_macos::sys::probe`).
//! `DC_MACOS_RUNLOOP=ns` selects the `NSRunLoop` fallback.

#[cfg(target_os = "macos")]
fn main() {
    use dc_transport_macos::host::host_from_env;
    let seconds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(30);
    let host = std::env::var("DC_MACOS_RUNLOOP").ok();
    dc_transport_macos::sys::probe::probe(host_from_env(host.as_deref()), seconds);
}

#[cfg(not(target_os = "macos"))]
#[expect(clippy::print_stderr, reason = "a command-line tool's message")]
fn main() {
    eprintln!("runloop_probe runs only on macOS");
    std::process::exit(2);
}
