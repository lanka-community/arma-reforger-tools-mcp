use std::path::PathBuf;

use super::vdf::Damage;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{} cannot be read: {err}", .file.display())]
    Read {
        file: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error("{} is damaged: {damage}", .file.display())]
    Damaged { file: PathBuf, damage: Damage },

    #[error("{} lists no library with app {app}", .file.display())]
    AppNotInLibrary { file: PathBuf, app: u32 },

    #[error("{} has no \"installdir\"", .file.display())]
    NoInstallDir { file: PathBuf },

    #[error(
        "{} has no number in \"buildid\". Let Steam verify the files of the app.",
        .file.display()
    )]
    NoBuildId { file: PathBuf },

    #[error("{} does not exist", .folder.display())]
    NoAppFolder { folder: PathBuf },
}
