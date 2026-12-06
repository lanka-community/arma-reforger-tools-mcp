use std::fmt;
use std::path::PathBuf;

use super::sync::{LIST_FILE, MODS_SETTING};
use crate::workbench_documents::DOCUMENTS_SETTING;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "{MODS_SETTING} is not set. Set it to the folder that holds your mod repos, for \
         example \"D:\\Mods\". The Tool reads {LIST_FILE} in each folder in it. Then \
         restart Claude Code. Nothing was deleted."
    )]
    ModsNotSet,
    #[error(
        "{MODS_SETTING} names {}, which is not a folder. Set it to the folder that holds \
         your mod repos, then restart Claude Code. Nothing was deleted.",
        .folder.display()
    )]
    ModsNotFolder { folder: PathBuf },
    #[error(
        "The Tool did not find the Workbench folder in Documents, the folder whose \
         \"addons\" folder holds the mods that Workbench downloads. Set \
         {DOCUMENTS_SETTING} to it, for example \
         \"C:\\Users\\<you>\\Documents\\My Games\\ArmaReforgerWorkbench\". Then restart \
         Claude Code. Nothing was deleted."
    )]
    DocumentsNotFound,

    #[error(
        "The Tool could not read {}: {err}. Nothing was deleted.",
        .path.display()
    )]
    ReadFailed {
        path: PathBuf,
        #[source]
        err: std::io::Error,
    },
    #[error(
        "Line {line} of {} is not valid: {reason}. A line is \
         {{\"id\":\"<16 hex digits>\",\"name\":\"<mod name>\"}}, with no other fields, \
         for example {{\"id\":\"6AA81EE549F50CB7\",\"name\":\"tvtLobby\"}}. Fix the line \
         and call again. Nothing was deleted.",
        .file.display()
    )]
    BadListLine {
        file: PathBuf,
        line: usize,
        reason: BadLine,
    },
    #[error(
        "Line {line} of the record {} is not valid: {reason}. The Tool writes this file \
         itself. Delete the line, then call again. Nothing was deleted.",
        .file.display()
    )]
    BadRecordLine {
        file: PathBuf,
        line: usize,
        reason: BadLine,
    },
    #[error(
        "{step} {}: {err}. Check that the folder is not read-only, then call again.",
        .file.display()
    )]
    WriteRecord {
        step: RecordStep,
        file: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error(
        "The call was cancelled. The record names only the mod folders that are still on \
         disk. Call again to finish the sync."
    )]
    Cancelled,

    #[error("The work on the files stopped with an error inside the Tool. Call again.")]
    Stopped,
}

#[derive(Debug, Clone, Copy)]
pub enum RecordStep {
    Deletes,
    Starts,
    Ends,
}

impl fmt::Display for RecordStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Deletes => "The Tool deleted mods, but could not write the record",
            Self::Starts => {
                "Workbench started the downloads, but the Tool could not record them in"
            }
            Self::Ends => "The downloads ended, but the Tool could not record their result in",
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BadLine {
    #[error("it is not a JSON object with exactly the fields of a line ({detail})")]
    NotJson { detail: String },
    #[error("the id \"{id}\" is not 16 hex digits")]
    BadId { id: String },
    #[error("the name is empty")]
    EmptyName,
    #[error("the folder \"{folder}\" is not a folder name of the form <Name>_<ID>")]
    BadFolder { folder: String },
}
