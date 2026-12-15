use std::path::PathBuf;

use super::settings::GAME_SETTING;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub struct FoundGame {
    pub folder: PathBuf,
    pub setup: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{GAME_SETTING} is not set. {}", game_path_not_set_hint(.found.as_ref()))]
    GamePathNotSet { found: Option<FoundGame> },

    #[error(
        "{GAME_SETTING} is \"{value}\", but {} has no addons folder with .pak files. {}",
        .folder.display(),
        no_game_paks_hint(.found.as_ref())
    )]
    NoGamePaks {
        value: String,
        folder: PathBuf,
        found: Option<FoundGame>,
    },

    #[error("The call was cancelled before the file lists were read.")]
    Cancelled,

    #[error("The reader of the .pak files stopped with an error. Call the Tool again.")]
    ReaderStopped,

    #[error("it does not start with a FORM PAC1 header")]
    NotAPak,
    #[error("the chunk at byte {at} goes past the end of the file")]
    ChunkOutsidePak { at: u64 },
    #[error("it has no FILE table")]
    NoFileTable,
    #[error("its FILE table has {len} bytes, more than the limit of {max}")]
    FileTableTooLarge { len: u64, max: u64 },
    #[error("its FILE table ends in the middle of an entry")]
    FileTableEnds,
    #[error("the first entry of its FILE table is not a folder")]
    RootNotAFolder,
    #[error("the entry \"{path}\" has the unknown kind {kind}")]
    BadEntryKind { path: String, kind: u8 },
    #[error("the folder \"{path}\" says it has {count} entries, more than its FILE table can hold")]
    TooManyChildren { path: String, count: u32 },
    #[error("the folder \"{path}\" is more than {max} folders deep")]
    TooDeep { path: String, max: usize },
    #[error("the path \"{path}\" is longer than {max} bytes")]
    PathTooLong { path: String, max: usize },
    #[error("the file \"{path}\" ends at byte {end}, past the end of the .pak file at byte {len}")]
    FileOutsidePak { path: String, end: u64, len: u64 },

    #[error("it has {len} bytes, more than the limit of {max} bytes that game_read opens")]
    FileTooLarge { len: u32, max: u32 },
    #[error(
        "the FILE table says it has {len} bytes, but its content has {}",
        content_size(*.len, *.got)
    )]
    WrongSize { len: u32, got: usize },
    #[error("its compressed content does not unpack: {0}")]
    Unpack(#[source] std::io::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

fn game_path_not_set_hint(found: Option<&FoundGame>) -> String {
    match found {
        Some(found) => found_game_hint(found),
        None => "Set it to the game folder, the folder that holds ArmaReforgerSteam.exe, \
                 for example \"D:\\SteamLibrary\\steamapps\\common\\Arma Reforger\" or \
                 \"/mnt/d/SteamLibrary/steamapps/common/Arma Reforger\". Then restart Claude Code."
            .to_owned(),
    }
}

fn no_game_paks_hint(found: Option<&FoundGame>) -> String {
    match found {
        Some(found) => found_game_hint(found),
        None => format!(
            "Set {GAME_SETTING} to the game folder, the folder that holds ArmaReforgerSteam.exe and \
             addons. Then restart Claude Code."
        ),
    }
}

fn found_game_hint(found: &FoundGame) -> String {
    format!(
        "Found the game at {}. Set {GAME_SETTING} to it, or ask the user to run the setup in a \
         terminal: {}. Then restart Claude Code.",
        found.folder.display(),
        found.setup
    )
}

fn content_size(len: u32, got: usize) -> String {
    if got > usize::try_from(len).unwrap_or(usize::MAX) {
        "more".to_owned()
    } else {
        got.to_string()
    }
}
