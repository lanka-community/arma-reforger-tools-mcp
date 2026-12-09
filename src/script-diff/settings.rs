use std::path::PathBuf;

use super::{Error, Result};
use crate::host_path::host_path;

pub(super) const FOLDER_SETTING: &str = "REFORGER_SCRIPT_DIFF_PATH";

pub(super) const SCRIPT_DIFF_URL: &str =
    "https://github.com/BohemiaInteractive/Arma-Reforger-Script-Diff.git";

#[derive(Clone)]
pub(super) struct Settings {
    pub(super) folder: Option<String>,
    pub(super) source_url: String,
}

impl Settings {
    pub(super) fn from_env() -> Self {
        Self {
            folder: std::env::var(FOLDER_SETTING)
                .ok()
                .filter(|value| !value.trim().is_empty()),
            source_url: SCRIPT_DIFF_URL.to_owned(),
        }
    }

    pub(super) fn folder(&self) -> Result<PathBuf> {
        self.folder
            .as_deref()
            .map(host_path)
            .ok_or(Error::FolderNotSet)
    }
}
