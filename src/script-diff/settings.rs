use std::path::PathBuf;

use super::{Error, Result};
use crate::host_path::host_path;

pub(super) const FOLDER_SETTING: &str = "REFORGER_SCRIPT_DIFF_PATH";

const GAME_SETTING: &str = "REFORGER_GAME_PATH";

pub(super) const SCRIPT_DIFF_URL: &str =
    "https://github.com/BohemiaInteractive/Arma-Reforger-Script-Diff.git";

#[derive(Clone)]
pub(super) struct Settings {
    pub(super) folder: Option<String>,
    pub(super) source_url: String,
    pub(super) game: Option<String>,
}

impl Settings {
    pub(super) fn from_env() -> Self {
        let read = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        Self {
            folder: read(FOLDER_SETTING),
            source_url: SCRIPT_DIFF_URL.to_owned(),
            game: read(GAME_SETTING),
        }
    }

    pub(super) fn folder(&self) -> Result<PathBuf> {
        self.folder
            .as_deref()
            .map(host_path)
            .ok_or(Error::FolderNotSet)
    }

    pub(super) fn game_folder(&self) -> Option<PathBuf> {
        self.game.as_deref().map(host_path)
    }
}
