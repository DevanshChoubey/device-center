//! The game that puts a set on, as it is kept and travels in a file. Who looks for it is `dc_api::desktop::running`.

use serde::{Deserialize, Serialize};

use super::library::valid_program;

/// How a game is known when it runs. Nothing in it is about the person: a number or a name, never where the game is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Sign {
    /// A game of Steam.
    Steam {
        /// Its number, the same on every computer.
        number: u32,
        /// The name of its folder in Steam's library.
        folder: String,
    },
    /// Any other program, by the name the system gives it.
    Program(String),
}

impl Sign {
    /// Whether both are the same game. Windows and macOS do not tell names apart by case, and neither would a person.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Steam { number: a, .. }, Self::Steam { number: b, .. }) => a == b,
            (Self::Program(a), Self::Program(b)) => a.to_lowercase() == b.to_lowercase(),
            (Self::Steam { .. }, Self::Program(_)) | (Self::Program(_), Self::Steam { .. }) => {
                false
            }
        }
    }

    /// It in words, for a list: "Steam, number 620".
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Steam { number, .. } => format!("Steam, number {number}"),
            Self::Program(name) => name.clone(),
        }
    }
}

/// Whether `sign` can be kept: names, never a path, which could have the person's own name in it.
pub(super) fn valid_sign(sign: &Sign) -> bool {
    match sign {
        Sign::Steam { number, folder } => *number != 0 && valid_program(folder),
        Sign::Program(name) => valid_program(name),
    }
}

#[cfg(feature = "desktop")]
impl From<&Sign> for dc_desktop::running::Sign {
    fn from(sign: &Sign) -> Self {
        match sign {
            Sign::Steam { number, folder } => Self::Steam {
                number: *number,
                folder: folder.clone(),
            },
            Sign::Program(name) => Self::Program(name.clone()),
        }
    }
}

#[cfg(feature = "desktop")]
impl From<dc_desktop::running::Sign> for Sign {
    fn from(sign: dc_desktop::running::Sign) -> Self {
        match sign {
            dc_desktop::running::Sign::Steam { number, folder } => Self::Steam { number, folder },
            dc_desktop::running::Sign::Program(name) => Self::Program(name),
        }
    }
}
