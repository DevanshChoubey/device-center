//! What happened while a link to a device was opened, used and ended, as the code that did it saw
//! it. "Check my device" (`dc_api::check`) puts these steps in its report.
//!
//! Nothing here can hold a name, an address or any other text of the system: a step is one of a
//! closed set, a code is a number or one of our own fixed words (rule D7).

use std::fmt;
use std::sync::Arc;

/// A code the system answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCode {
    /// A code usually written in hexadecimal: an `IOReturn` of macOS, an HRESULT of Windows.
    Hex(u32),
    /// A plain number, for example an `errno` of Linux.
    Number(i64),
    /// A name from a fixed list of ours, for example one of BlueZ's error names.
    Named(&'static str),
}

impl fmt::Display for SystemCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hex(code) => write!(f, "0x{code:08X}"),
            Self::Number(code) => write!(f, "{code}"),
            Self::Named(name) => f.write_str(name),
        }
    }
}

/// What was asked of the system when it answered with a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCall {
    /// Reading the service's channel number from a record.
    ReadRecord,
    /// Asking the device which services it has.
    AskDevice,
    /// Opening the channel.
    Open,
    /// Reading from the channel.
    Read,
    /// Writing to the channel.
    Write,
}

/// Where the record of a service was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordFrom {
    /// The computer had it from an earlier time.
    Cache,
    /// The device was asked for it now.
    Device,
    /// The system finds the service on its own and does not say.
    NotSaid,
}

/// What ended a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEnd {
    /// The device closed it, or the system did for it.
    ByDevice,
    /// This app closed it.
    ByApp,
    /// Reading from it failed.
    ReadFailed,
    /// Writing to it failed.
    WriteFailed,
    /// The device sent faster than the app read.
    TooFast,
}

/// One step of a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkStep {
    /// The system has the device, paired and connected.
    DeviceReady,
    /// The device is asked which services it has.
    AskingDevice,
    /// The service was found.
    ServiceFound {
        /// Its channel number, where the system says it.
        channel: Option<u8>,
        /// Where its record came from.
        from: RecordFrom,
    },
    /// The device was asked and does not have the service.
    ServiceMissing,
    /// The channel is being opened.
    Opening,
    /// The channel is open.
    Opened,
    /// The system answered a call with an error.
    Status {
        /// The call.
        call: SystemCall,
        /// Its code.
        code: SystemCode,
    },
    /// The link ended. The first one of a link counts.
    Ended(LinkEnd),
}

/// Whether the system lets this app use Bluetooth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Allowed.
    Allowed,
    /// This system does not ask.
    NotNeeded,
    /// The person has not been asked yet, or has not answered.
    NotAsked,
    /// Not allowed.
    Denied,
    /// Not known, with the system's code if it gave one.
    NotKnown(Option<SystemCode>),
}

/// The Bluetooth radio of this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Radio {
    /// Switched on.
    On,
    /// Switched off.
    Off,
    /// There is none.
    Missing,
    /// The Bluetooth service of the system does not run, so nothing is known of the radio.
    NoService,
    /// Not known, with the system's code if it gave one.
    NotKnown(Option<SystemCode>),
}

/// What the system says of Bluetooth itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioHealth {
    /// Whether this app may use it.
    pub permission: Permission,
    /// The radio.
    pub radio: Radio,
}

/// Where the code that opens a link tells its steps. It is called on background threads and must
/// return quickly.
#[derive(Clone, Default)]
pub struct LinkNotes(Option<Arc<dyn Fn(LinkStep) + Send + Sync>>);

impl LinkNotes {
    /// Notes nobody reads.
    #[must_use]
    pub const fn none() -> Self {
        Self(None)
    }

    /// Notes that `f` is called with.
    pub fn new(f: impl Fn(LinkStep) + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(f)))
    }

    /// Tells one step.
    pub fn note(&self, step: LinkStep) {
        if let Some(f) = &self.0 {
            f(step);
        }
    }

    /// Tells a call that failed with an `IOReturn` or an HRESULT.
    pub fn failed(&self, call: SystemCall, code: u32) {
        let code = SystemCode::Hex(code);
        self.note(LinkStep::Status { call, code });
    }
}

impl fmt::Debug for LinkNotes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LinkNotes")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn codes_are_written_as_people_look_them_up() {
        assert_eq!(SystemCode::Hex(0xE000_02BC).to_string(), "0xE00002BC");
        assert_eq!(SystemCode::Hex(5).to_string(), "0x00000005");
        assert_eq!(SystemCode::Number(-3).to_string(), "-3");
        assert_eq!(SystemCode::Named("busy").to_string(), "busy");
    }

    #[test]
    fn steps_reach_the_reader_and_nobody_need_read() {
        LinkNotes::none().note(LinkStep::Opened);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let to = Arc::clone(&seen);
        let notes = LinkNotes::new(move |step| to.lock().unwrap().push(step));
        notes.note(LinkStep::Opening);
        notes.failed(SystemCall::Open, 1);
        assert_eq!(
            *seen.lock().unwrap(),
            [
                LinkStep::Opening,
                LinkStep::Status {
                    call: SystemCall::Open,
                    code: SystemCode::Hex(1)
                }
            ]
        );
    }
}
