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
    /// Whether the socket is closed (always: closing it also cancels a pending read).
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
