//! Mice and keyboards on USB, by their cable or their own receiver: which ones are known, and what they are
//! asked. Batteries only: nothing here changes a device.
//!
//! Every family is asked the same way: a feature report goes out, the device takes a moment, and its
//! answer is read as a feature report. A [`Conversation`] says what to send next and reads the answers; it
//! does no I/O. Every report it sends is a [`Frame`], which only [`guard`] makes.
//!
//! Which models, and from which sources: `docs/input-id-audit.md`.

use std::time::Duration;

pub mod guard;
pub mod razer;
pub mod rongyuan;

pub use guard::Frame;

/// What kind of device it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A mouse.
    Mouse,
    /// A keyboard.
    Keyboard,
}

/// How a device is talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Razer's 90-byte report ([`razer`]).
    Razer,
    /// Keyboards and mice on `RongYuan` hardware: `MonsGeek`, Akko and others ([`rongyuan`]).
    RongYuan,
}

/// How it is plugged in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plug {
    /// Its own cable.
    Cable,
    /// Its wireless receiver.
    Receiver,
}

/// What is plugged in: a device, or the receiver of one.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// USB vendor id.
    pub vendor: u16,
    /// USB product id.
    pub product: u16,
    /// The maker.
    pub maker: &'static str,
    /// The model name. For a receiver many models share, what is known of all of them; a
    /// [`Found::name`] is then more exact.
    pub name: &'static str,
    /// What kind of device it is.
    pub kind: Kind,
    /// Its cable or its receiver.
    pub plug: Plug,
    /// How it is talked to.
    pub family: Family,
    /// The USB interface that is opened. No other is.
    pub interface: u8,
    /// The usage page and usage a top-level collection of that interface must have.
    pub usage: (u16, u16),
    /// The length of the feature report without number that interface must have.
    pub feature_len: usize,
    /// What its family needs to know about it: Razer, the transaction id.
    pub variant: u8,
    /// Whether it can say if it charges. If not, it is not asked.
    pub charging: bool,
    /// How long it needs before its answer can be read.
    pub wait: Duration,
}

/// The next thing to do on the open interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// What to send first; `None` to only read the answer again.
    pub frame: Option<Frame>,
    /// How long to wait after sending, before reading.
    pub wait: Duration,
    /// Whether an answer is read. It then goes to [`Conversation::answer`].
    pub read: bool,
}

/// Whether the device itself is there. A receiver answers for a device that is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// It answered.
    On,
    /// Its receiver says that it is asleep, switched off or out of reach.
    Off,
    /// Nothing usable came.
    NoAnswer,
}

/// One device, as the conversation left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Tells apart the devices of one receiver; 0 when there is only one.
    pub slot: u8,
    /// What kind of device it is.
    pub kind: Kind,
    /// Its own name, when it said which model it is.
    pub name: Option<&'static str>,
    /// Whether it is there.
    pub presence: Presence,
    /// Its battery in percent; `None` when it reported none. Never 0 for "not known" (rule A1).
    pub percent: Option<u8>,
    /// Whether it charges; `None` when it does not say.
    pub charging: Option<bool>,
}

/// Asks one device for its battery.
pub trait Conversation: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange, without the report's number.
    fn answer(&mut self, report: &[u8]);

    /// What was learned.
    fn found(&self) -> Vec<Found>;
}

/// Every device and receiver that is known.
pub fn models() -> impl Iterator<Item = &'static Model> {
    razer::mice::MODELS
        .iter()
        .chain(razer::keyboards::MODELS)
        .chain(rongyuan::MODELS)
}

/// The known device or receiver with these USB ids.
#[must_use]
pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    models().find(|m| (m.vendor, m.product) == (vendor, product))
}

/// Starts asking `model` for its battery.
#[must_use]
pub fn ask(model: &'static Model) -> Box<dyn Conversation> {
    match model.family {
        Family::Razer => Box::new(razer::Battery::new(model)),
        Family::RongYuan => Box::new(rongyuan::Battery::new(model)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_entries_have_the_same_usb_ids() {
        let mut ids: Vec<_> = models().map(|m| (m.vendor, m.product)).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }

    #[test]
    fn every_model_is_asked_only_what_the_guard_allows_and_stops_without_an_answer() {
        for model in models() {
            let mut talk = ask(model);
            let mut exchanges = 0;
            while let Some(next) = talk.next() {
                exchanges += 1;
                assert!(exchanges < 100, "{} never ends", model.name);
                if let Some(frame) = next.frame {
                    assert!(guard::allowed(model.family, frame.bytes()));
                    assert_eq!(frame.bytes().len(), model.feature_len, "{}", model.name);
                }
                if next.read {
                    talk.answer(&vec![0; model.feature_len]);
                }
            }
            for found in talk.found() {
                assert_eq!(found.percent, None, "{}", model.name);
            }
        }
    }
}
