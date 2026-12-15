use std::path::PathBuf;

use super::settings::FOLDER_SETTING;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "{FOLDER_SETTING} is not set. Set it to an empty folder for the clone of the game \
         scripts, for example \"D:\\Reforger\\Script-Diff\". Then restart Claude Code and call \
         `script_sync`."
    )]
    FolderNotSet,

    #[error(
        "{} has no clone of the game scripts yet. Call `script_sync` first: it downloads \
         about 14 MB one time.",
        .folder.display()
    )]
    NoClone { folder: PathBuf },

    #[error(
        "The clone in {} has no game versions. Call `script_sync` to fetch them.",
        .folder.display()
    )]
    NoVersions { folder: PathBuf },

    #[error(
        "{} is not empty and is not a clone of {source_url}. Set {FOLDER_SETTING} to an empty \
         or new folder, then restart Claude Code. Nothing was changed.",
        .folder.display()
    )]
    NotAClone { folder: PathBuf, source_url: String },

    #[error(
        "The Tool could not prepare the folder {}: {err}. Check that the folder is not \
         read-only, then call again.",
        .folder.display()
    )]
    Folder {
        folder: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error(
        "The Tool could not read the installed game version: the reader of the game program \
         stopped with an error. Give `to`, the new game version, then call again."
    )]
    ProgramReaderStopped,

    #[error(
        "The git command is not on the PATH of the server. Install Git \
         (https://git-scm.com/downloads), then restart Claude Code."
    )]
    GitMissing,

    #[error("The Tool could not start git: {0}. Call again.")]
    GitStart(#[source] std::io::Error),

    #[error("\"git {command}\" failed: {stderr}")]
    GitFailed { command: String, stderr: String },
}
