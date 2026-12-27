//! The programs that run, by the file name of each and, when asked for, its path. The calls are in `src/sys/running.rs`; not
//! reached by tests (rule E5), the hardware checklist covers them.
// derived-doc: <https://learn.microsoft.com/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes>, read 2026-12-27.

/// Shows each program to `each`: its file name, as in "quake.exe", and its full path when `with_path` and Windows gives it. A
/// program of another person has no path. Whether Windows gave the list.
#[cfg(windows)]
pub fn programs(with_path: bool, each: &mut dyn FnMut(&str, Option<&str>)) -> bool {
    crate::sys::running::each(&mut |process, name| {
        let path = with_path
            .then(|| crate::sys::front::path_of_process(process))
            .flatten();
        each(name, path.as_deref());
    })
}

/// A name that ends at the first 0.
#[must_use]
pub fn until_zero(name: &[u16]) -> String {
    let letters = name.iter().copied().take_while(|c| *c != 0);
    String::from_utf16_lossy(&letters.collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_ends_at_the_first_zero() {
        let name: Vec<u16> = "quake.exe\0left over".encode_utf16().collect();
        assert_eq!(until_zero(&name), "quake.exe");
        assert_eq!(until_zero(&[]), "");
    }
}
