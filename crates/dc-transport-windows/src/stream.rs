//! The pure rules of an RFCOMM link: how a read completion is read, and what is torn down when
//! one end of the link finishes.

/// What one `ReadAsync` completion means for the link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    /// Bytes arrived; send them to the host.
    Data(Vec<u8>),
    /// The device closed the stream.
    Eof,
    /// The read failed; the link is over.
    Failed,
}

/// Reads a completed read: an empty completion of a partial read is end of stream, an error (the
/// HRESULT is dropped, never logged with device data) a failed link.
///
/// The zero-length rule is our reading: Microsoft's `InputStreamOptions` page
/// (<https://learn.microsoft.com/en-us/uwp/api/windows.storage.streams.inputstreamoptions>, read
/// 2026-11-30) defines `Partial` only. It is `pending` until hardware step W-6.
#[must_use]
pub fn read_outcome(result: Result<Vec<u8>, u32>) -> ReadOutcome {
    match result {
        Ok(bytes) if bytes.is_empty() => ReadOutcome::Eof,
        Ok(bytes) => ReadOutcome::Data(bytes),
        Err(_) => ReadOutcome::Failed,
    }
}

/// The step of the write path that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStep {
    /// Creating the data writer on the output stream.
    Setup,
    /// `DataWriter.WriteBytes`.
    WriteBytes,
    /// `DataWriter.StoreAsync`.
    StoreAsync,
    /// `DataWriter.FlushAsync`.
    FlushAsync,
}

/// Why a link task ended. Shown in the debug log only: it never holds an address or a name, and an
/// HRESULT is not personal data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// A zero-length read, taken as the device closing the stream (`pending` until W-6).
    Eof,
    /// A read failed with this HRESULT.
    ReadFailed(u32),
    /// A write step failed with this HRESULT.
    WriteFailed(WriteStep, u32),
    /// The host dropped the receiving half of the link.
    HostDroppedRx,
    /// The host dropped the sending half of the link.
    HostDroppedTx,
}

impl std::fmt::Display for EndReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Eof => write!(f, "eof (zero-length read)"),
            Self::ReadFailed(code) => write!(f, "read failed ({code:#010x})"),
            Self::WriteFailed(step, code) => write!(f, "write failed at {step:?} ({code:#010x})"),
            Self::HostDroppedRx => write!(f, "host dropped the receiver"),
            Self::HostDroppedTx => write!(f, "host dropped the sender"),
        }
    }
}

/// The reason a read completion ends the link, or `None` when it carries data.
#[must_use]
pub fn read_end_reason(result: &Result<Vec<u8>, u32>) -> Option<EndReason> {
    match result {
        Ok(bytes) if bytes.is_empty() => Some(EndReason::Eof),
        Ok(_) => None,
        Err(code) => Some(EndReason::ReadFailed(*code)),
    }
}

/// Which end of a link finished first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEnd {
    /// The reader task ended (EOF, a failed read, or the host dropped `rx`).
    Reader,
    /// The writer task ended (the host dropped `tx`, or a write failed).
    Writer,
    /// The host side went away as a whole; both tasks are still alive.
    HostClosed,
}

/// One of the two link tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    /// The device-to-host task.
    Reader,
    /// The host-to-device task.
    Writer,
}

/// What the supervisor does when the link ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teardown {
    /// The tasks still alive, which must be aborted.
    pub abort: Vec<Half>,
    /// Whether the socket is closed (always). Closing releases the OS channel; whether it also
    /// ends a pending read is `pending` until hardware step W-6, so the reader is aborted anyway.
    pub close_socket: bool,
}

/// The teardown for `end`: every task still alive is aborted, the ended one is not, and the
/// socket is always closed.
#[must_use]
pub fn teardown(end: LinkEnd) -> Teardown {
    let abort = match end {
        LinkEnd::Reader => vec![Half::Writer],
        LinkEnd::Writer => vec![Half::Reader],
        LinkEnd::HostClosed => vec![Half::Reader, Half::Writer],
    };
    Teardown {
        abort,
        close_socket: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_outcome_maps_eof_and_errors() {
        // Behaviour defined here (Review Focus 2): a zero-length completion of a Partial read is
        // taken as end of stream, an error as a failed link. The Microsoft page for InputStreamOptions
        // (https://learn.microsoft.com/en-us/uwp/api/windows.storage.streams.inputstreamoptions, read
        // 2026-11-30) defines Partial only; the zero-length rule is `pending` until hardware step W-6.
        assert_eq!(read_outcome(Ok(vec![1, 2])), ReadOutcome::Data(vec![1, 2]));
        assert_eq!(read_outcome(Ok(vec![])), ReadOutcome::Eof);
        assert_eq!(read_outcome(Err(0x8007_048F)), ReadOutcome::Failed);
    }

    #[test]
    fn read_end_reason_names_eof_and_the_code() {
        assert_eq!(read_end_reason(&Ok(vec![0])), None);
        assert_eq!(read_end_reason(&Ok(vec![])), Some(EndReason::Eof));
        assert_eq!(
            read_end_reason(&Err(0x8007_274C)),
            Some(EndReason::ReadFailed(0x8007_274C))
        );
    }

    #[test]
    fn end_reason_text_carries_the_code_and_step() {
        assert_eq!(EndReason::Eof.to_string(), "eof (zero-length read)");
        assert_eq!(
            EndReason::ReadFailed(0x8007_274C).to_string(),
            "read failed (0x8007274c)"
        );
        assert_eq!(
            EndReason::WriteFailed(WriteStep::StoreAsync, 0x8007_10DF).to_string(),
            "write failed at StoreAsync (0x800710df)"
        );
    }

    #[test]
    fn every_link_end_closes_both_halves() {
        // Rule D4: dropping either half of the Link, or the device closing, closes the OS channel.
        // The ended half is never aborted again; each live half always is.
        assert_eq!(
            teardown(LinkEnd::Reader),
            Teardown {
                abort: vec![Half::Writer],
                close_socket: true
            }
        );
        assert_eq!(
            teardown(LinkEnd::Writer),
            Teardown {
                abort: vec![Half::Reader],
                close_socket: true
            }
        );
        assert_eq!(
            teardown(LinkEnd::HostClosed),
            Teardown {
                abort: vec![Half::Reader, Half::Writer],
                close_socket: true
            }
        );
    }
}
