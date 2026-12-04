use std::fmt;
use std::path::PathBuf;

use super::vdf::Damage;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Read { file: PathBuf, err: std::io::Error },

    Damaged { file: PathBuf, damage: Damage },

    AppNotInLibrary { file: PathBuf, app: u32 },

    NoInstallDir { file: PathBuf },

    NoAppFolder { folder: PathBuf },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { file, err } => write!(f, "{} cannot be read: {err}", file.display()),
            Self::Damaged { file, damage } => {
                write!(f, "{} is damaged: {damage}", file.display())
            }
            Self::AppNotInLibrary { file, app } => {
                write!(f, "{} lists no library with app {app}", file.display())
            }
            Self::NoInstallDir { file } => {
                write!(f, "{} has no \"installdir\"", file.display())
            }
            Self::NoAppFolder { folder } => write!(f, "{} does not exist", folder.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { err, .. } => Some(err),
            Self::Damaged { .. }
            | Self::AppNotInLibrary { .. }
            | Self::NoInstallDir { .. }
            | Self::NoAppFolder { .. } => None,
        }
    }
}
