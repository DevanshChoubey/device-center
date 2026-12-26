//! Gives away all rights but one: to be the owner of the interface it opens.

use std::fs;

use rustix::fs::Mode;
use rustix::io::Errno;
use rustix::process::{
    DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit, umask,
};
use rustix::thread::{
    CapabilitySet, CapabilitySets, capabilities, capability_is_in_bounding_set,
    clear_ambient_capability_set, remove_capability_from_bounding_set, set_capabilities,
    set_no_new_privs,
};

/// Done before the first byte is read, and before there is a second thread. The interfaces belong to `root` with mode 0600,
/// so being `root` is enough to open one: no capability is kept. `None` when something could not be given away; then
/// the program ends.
#[must_use]
pub fn confine() -> Option<()> {
    close_what_was_inherited()?;
    // Keys of the mouse can be in its memory for a moment: no copy of that goes to a disk, or to a debugger.
    let none = Rlimit {
        current: Some(0),
        maximum: Some(0),
    };
    setrlimit(Resource::Core, none).ok()?;
    set_dumpable_behavior(DumpableBehavior::NotDumpable).ok()?;
    umask(Mode::RWXG | Mode::RWXO);
    std::env::set_current_dir("/").ok()?;
    set_no_new_privs(true).ok()?;
    give_away_capabilities()
}

/// Every file but the two pipes and the error output. `pkexec` has done that already.
fn close_what_was_inherited() -> Option<()> {
    let list = fs::read_dir("/proc/self/fd").ok()?;
    let names = list.map(|e| e.ok()?.file_name().to_str()?.parse().ok());
    // The list itself is among them, and is closed when it ends.
    let open = names.collect::<Option<Vec<i32>>>()?;
    for file in open.into_iter().filter(|f| *f > 2) {
        match nix::unistd::close(file) {
            Ok(()) | Err(nix::errno::Errno::EBADF) => {}
            Err(_) => return None,
        }
    }
    Some(())
}

fn give_away_capabilities() -> Option<()> {
    clear_ambient_capability_set().ok()?;
    // Who has none cannot take one out of the bounding set, and with `no_new_privs` never gets one either.
    if !capabilities(None).ok()?.permitted.is_empty() {
        for number in 0..u64::BITS {
            let one = CapabilitySet::from_bits_retain(1_u64.checked_shl(number)?);
            match capability_is_in_bounding_set(one) {
                Ok(true) => remove_capability_from_bounding_set(one).ok()?,
                Ok(false) => {}
                // This system knows no more.
                Err(Errno::INVAL) => break,
                Err(_) => return None,
            }
        }
    }
    let none = CapabilitySets {
        effective: CapabilitySet::empty(),
        permitted: CapabilitySet::empty(),
        inheritable: CapabilitySet::empty(),
    };
    set_capabilities(None, none).ok()
}
