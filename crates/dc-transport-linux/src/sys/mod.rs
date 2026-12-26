//! The `ioctl` layer. Every `unsafe` block in this crate lives here.
#![allow(unsafe_code, reason = "hidraw ioctls")]

use std::ffi::c_void;
use std::io;
use std::os::fd::AsFd;

use rustix::io::Errno;
use rustix::ioctl::{Direction, Ioctl, IoctlOutput, Opcode, ioctl, opcode};

/// The longest report these calls take, with its id. The size field of an `ioctl` number has 14 bits.
pub const MAX_REPORT: usize = 4096;

/// `HIDIOCSFEATURE(len)` and `HIDIOCGFEATURE(len)`: `_IOC(_IOC_WRITE|_IOC_READ, 'H', 0x06 or 0x07, len)`,
/// `include/uapi/linux/hidraw.h`, Linux 7.3.
struct Feature<'a> {
    number: u8,
    report: &'a mut [u8],
}

// SAFETY: the kernel reads or writes at most the length in the opcode (`_IOC_SIZE`, `hidraw_ioctl` in
// drivers/hid/hidraw.c), which `opcode` makes from the length of the very slice `as_ptr` points to. The slice
// is borrowed mutably for the whole call.
unsafe impl Ioctl for Feature<'_> {
    type Output = usize;

    const IS_MUTATING: bool = true;

    fn opcode(&self) -> Opcode {
        opcode::from_components(Direction::ReadWrite, b'H', self.number, self.report.len())
    }

    fn as_ptr(&mut self) -> *mut c_void {
        self.report.as_mut_ptr().cast()
    }

    unsafe fn output_from_ptr(out: IoctlOutput, _: *mut c_void) -> rustix::io::Result<usize> {
        // The number of bytes; an error was already returned as one.
        usize::try_from(out).map_err(|_| Errno::IO)
    }
}

fn call(node: impl AsFd, number: u8, report: &mut [u8]) -> io::Result<usize> {
    if report.is_empty() || report.len() > MAX_REPORT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let length = report.len();
    // SAFETY: `Feature` upholds the contract of `Ioctl` (above). On a file that is not a hidraw node the
    // kernel refuses the number with ENOTTY.
    let done = unsafe { ioctl(node, Feature { number, report }) }?;
    Ok(done.min(length))
}

/// Sends a feature report. The first byte is its id, 0 when the interface numbers none. Returns how many
/// bytes went out.
///
/// # Errors
/// The system's error, or `InvalidInput` for an empty or too long report.
pub fn set_feature(node: impl AsFd, report: &[u8]) -> io::Result<usize> {
    // The kernel may write to the buffer, so it gets its own.
    call(node, 0x06, &mut report.to_vec())
}

/// Reads the feature report whose id is in the first byte of `report` into it, id first. Returns how many
/// bytes came.
///
/// # Errors
/// As [`set_feature`].
pub fn get_feature(node: impl AsFd, report: &mut [u8]) -> io::Result<usize> {
    call(node, 0x07, report)
}

/// Asks the device for the input report whose id is in the first byte of `report` (`HIDIOCGINPUT`, Linux
/// 5.11 and later), id first. Returns how many bytes came.
///
/// # Errors
/// As [`set_feature`]; an older kernel refuses it.
pub fn get_input(node: impl AsFd, report: &mut [u8]) -> io::Result<usize> {
    call(node, 0x0A, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/hidraw.h (HIDIOCSFEATURE,
    // HIDIOCGFEATURE) and include/uapi/asm-generic/ioctl.h, for 91 bytes: 3 << 30 | 91 << 16 | 'H' << 8 | nr.
    #[test]
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    fn the_numbers_are_the_kernels() {
        // HIDIOCGINPUT is nr 0x0A (the same header, Linux 5.11).
        for (number, expected) in [
            (0x06, 0xC05B_4806_u32),
            (0x07, 0xC05B_4807),
            (0x0A, 0xC05B_480A),
        ] {
            let mut report = [0u8; 91];
            let code = Feature {
                number,
                report: &mut report,
            }
            .opcode();
            assert_eq!(expected, code);
        }
    }

    #[test]
    fn a_file_that_is_no_hid_node_is_refused_and_so_is_a_wrong_length() {
        let null = std::fs::File::open("/dev/null").unwrap();
        assert_eq!(
            set_feature(&null, &[0; 9]).unwrap_err().raw_os_error(),
            Some(Errno::NOTTY.raw_os_error())
        );
        assert!(get_feature(&null, &mut [0; 9]).is_err());
        assert!(get_input(&null, &mut [0; 9]).is_err());
        for wrong in [0, MAX_REPORT + 1] {
            let error = set_feature(&null, &vec![0; wrong]).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
    }
}
