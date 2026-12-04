use std::path::PathBuf;

use crate::steam::SteamSearch;
use crate::workbench_documents::{DOCUMENTS_SETTING, workbench_documents};

pub(super) const GAME_SETTING: &str = "REFORGER_GAME_PATH";

pub(super) const PROFILE_SETTING: &str = "REFORGER_WORKBENCH_PROFILE_PATH";

#[derive(Clone, Default)]
pub(super) struct Settings {
    pub(super) game: Option<String>,
    pub(super) profile: Option<String>,

    pub(super) documents: Option<PathBuf>,

    pub(super) steam: Option<SteamSearch>,
}

impl Settings {
    pub(super) fn from_env() -> Self {
        let read = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        Self {
            game: read(GAME_SETTING),
            profile: read(PROFILE_SETTING),
            documents: workbench_documents(read(DOCUMENTS_SETTING).as_deref()),
            steam: Some(SteamSearch::Registry),
        }
    }
}
