//! A key that does up to four things by how deep it is: the job that the maker's app calls DKS.
//!
//! Two lists of four bytes: the codes of up to four keys, 255 for none, and one byte for each point, in which every key has two bits, the first the
//! lowest: 0 "Hold", 1 "Down", 2 "Up", 3 "Single". The points are the start, fully pressed, let go from there, and let go.
//!
//! `OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/wooting-support.md` L355-L376 and `src/wooting/index.ts` L2872-L2932, which has the names from
//! Wootility 5.4.2. `eng1n88r/wooting` 7d4c6ad0, `docs/captures/README.md` L124-L125, has one that Wootility wrote to a real 60HE+, W and the left Shift: W goes
//! down at the start and up in the end, the Shift down when the key is fully pressed and up from there. An empty place says "Up" at every point there.
//!
//! A third number, a second depth, was never seen, and its unit is not known: a job that has one is only shown.

use dc_core::by_depth::{ByDepth, DepthDoes, DepthJobs, DepthKey};
use dc_core::input_keys::KeyAction;

use super::proto::{Field, Value, message};
use super::values::{action, code_of};

/// The three gamepad modes of the same wired 60HE+ (eng1n88r 7d4c6ad0,
/// docs/protocol.md L3–4, L92 and L186–187). No other model has owner approval.
pub(super) fn supported(model: &super::Model) -> bool {
    matches!(model.product, 0x1320..=0x1322) && super::MODELS.contains(model)
}

/// The documented 60HE+ releases only. `OpenMouse` 518e27c7 docs/wooting-support.md
/// L13–14 identifies 2.13.0, eng1n88r 7d4c6ad0 docs/protocol.md L1–7 and
/// docs/captures/README.md session 3 identify 2.14.1 and 2.14.2.
pub(super) fn available(model: &super::Model, version: [u8; 3]) -> bool {
    supported(model) && matches!(version, [2, 13, 0] | [2, 14, 1 | 2])
}

/// A code for no key.
const NOTHING: u8 = 0xFF;
const HOLD: u8 = 0;
const DOWN: u8 = 1;
const UP: u8 = 2;
const SINGLE: u8 = 3;

/// What this keyboard can do by depth. Where its points are is not a matter of the job: the first is the depth of the key.
pub(super) const CAN: DepthJobs = DepthJobs {
    points: None,
    besides: 4,
    second_may_be: None,
    by_state: false,
    // The whole list of jobs is written at once.
    at_once: true,
    up_first_only_after_second: false,
};

/// The bytes of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Dks {
    /// The keys.
    codes: [u8; 4],
    /// What happens at the four points.
    does: [u8; 4],
}

impl Dks {
    /// From the message; `None` when it has something else.
    pub(super) fn of(all: &[Field]) -> Option<Self> {
        let four = |field: &Field| match &field.value {
            Value::Bytes(bytes) => <[u8; 4]>::try_from(bytes.as_slice()).ok(),
            Value::Number(_) => None,
        };
        let [codes, does] = all else {
            return None;
        };
        let known = (codes.number, does.number) == (1, 2);
        Some(Self {
            codes: four(codes).filter(|_| known)?,
            does: four(does)?,
        })
    }

    pub(super) fn message(self) -> Vec<u8> {
        message(&[
            Field::bytes(1, self.codes.to_vec()),
            Field::bytes(2, self.does.to_vec()),
        ])
    }

    /// What it does; `None` when one of its keys is none that this program knows.
    pub(super) fn job(self) -> Option<ByDepth> {
        let mut keys = [None; 4];
        for ((code, at), place) in self.codes.into_iter().zip([0, 2, 4, 6]).zip(&mut keys) {
            if code == NOTHING {
                continue;
            }
            let KeyAction::Key(key) = action(code) else {
                return None;
            };
            let does = self.does.map(|point| match point >> at & 3 {
                HOLD => DepthDoes::Nothing,
                DOWN => DepthDoes::Press,
                UP => DepthDoes::LetGo,
                SINGLE.. => DepthDoes::Tap,
            });
            *place = Some(DepthKey { key, does });
        }
        let job = ByDepth { points: None, keys };
        // Reject unknown codes, ambiguous unused slots and a press that can stay down,
        // even if the bytes came from a backup rather than an edit.
        (Self::wanted(&job)? == self).then_some(job)
    }

    /// The bytes for a job; `None` for one that cannot be, or that has points of its own.
    pub(super) fn wanted(job: &ByDepth) -> Option<Self> {
        if job.points.is_some() || job.can_be().is_err() {
            return None;
        }
        let mut codes = [NOTHING; 4];
        let mut does = [0; 4];
        let typed = job.keys.into_iter().zip(&mut codes).zip([0, 2, 4, 6]);
        for ((typed, code), at) in typed {
            let points = match typed {
                None => [UP; 4],
                Some(typed) => {
                    *code = code_of(typed.key)?;
                    typed.does.map(|does| match does {
                        DepthDoes::Nothing => HOLD,
                        DepthDoes::Press => DOWN,
                        DepthDoes::LetGo => UP,
                        DepthDoes::Tap => SINGLE,
                    })
                }
            };
            for (byte, point) in does.iter_mut().zip(points) {
                *byte |= point << at;
            }
        }
        Some(Self { codes, does })
    }
}
