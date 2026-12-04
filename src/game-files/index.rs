use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use tokio_util::sync::CancellationToken;

use super::error::FoundGame;
use super::pak::{FileData, PakFile, list_files, read_file};
use super::settings::{PROFILE_SETTING, Settings};
use super::{Error, Result};
use crate::host_path::host_path;
use crate::mod_folder::ModFolder;
use crate::setup;
use crate::steam::find_game;
use crate::workbench_documents::DOCUMENTS_SETTING;

const GAME: &str = "game";

pub(super) struct Index {
    pub(super) files: Vec<GameFile>,

    pub(super) sources: Vec<Source>,

    pub(super) notes: Vec<String>,

    pub(super) mods: ModsOnDisk,
}

pub(super) struct Source {
    pub(super) name: String,

    pub(super) id: Option<String>,
}

#[derive(PartialEq, Eq)]
pub(super) struct ModsOnDisk(Vec<ModOnDisk>);

#[derive(PartialEq, Eq)]
struct ModOnDisk {
    folder: PathBuf,
    paks: Vec<PakStamp>,
}

#[derive(PartialEq, Eq)]
struct PakStamp {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
}

impl ModsOnDisk {
    pub(super) fn list(settings: &Settings) -> Self {
        Self::of(mod_folders(settings).folders)
    }

    fn of(folders: Vec<PathBuf>) -> Self {
        Self(
            folders
                .into_iter()
                .map(|folder| {
                    let mut paks = Vec::new();
                    collect_paks(&folder, 1, &mut paks);
                    let paks = paks
                        .into_iter()
                        .map(|path| {
                            let meta = fs::metadata(&path).ok();
                            PakStamp {
                                len: meta.as_ref().map_or(0, fs::Metadata::len),
                                modified: meta.and_then(|meta| meta.modified().ok()),
                                path,
                            }
                        })
                        .collect();
                    ModOnDisk { folder, paks }
                })
                .collect(),
        )
    }
}

pub(super) struct GameFile {
    pub(super) path: String,

    pub(super) source: usize,

    pub(super) pak: Arc<Path>,

    data: FileData,
}

impl GameFile {
    pub(super) fn len(&self) -> u32 {
        self.data.len()
    }

    pub(super) fn read(&self) -> Result<Vec<u8>> {
        read_file(&mut File::open(&self.pak)?, self.data)
    }
}

pub(super) fn build(settings: &Settings, cancel: &CancellationToken) -> Result<Index> {
    let raw_game = settings
        .game
        .as_deref()
        .ok_or_else(|| Error::GamePathNotSet {
            found: found_game(settings, None),
        })?;
    let game_folder = host_path(raw_game);
    let mut game_paks = Vec::new();
    collect_paks(&game_folder.join("addons"), 2, &mut game_paks);
    if game_paks.is_empty() {
        return Err(Error::NoGamePaks {
            value: raw_game.to_owned(),
            found: found_game(settings, Some(&game_folder)),
            folder: game_folder,
        });
    }
    let mut index = Index {
        files: Vec::new(),
        sources: vec![Source {
            name: GAME.to_owned(),
            id: None,
        }],
        notes: Vec::new(),
        mods: ModsOnDisk(Vec::new()),
    };
    index.add(0, &game_paks, cancel)?;
    let ModFolders { folders, notes } = mod_folders(settings);
    index.notes.extend(notes);
    let mods = ModsOnDisk::of(folders);
    for ModOnDisk { folder, paks } in &mods.0 {
        if paks.is_empty() {
            continue;
        }
        let paks: Vec<PathBuf> = paks.iter().map(|pak| pak.path.clone()).collect();
        index.sources.push(mod_source(folder));
        index.add(index.sources.len() - 1, &paks, cancel)?;
    }
    index.mods = mods;
    Ok(index)
}

struct ModFolders {
    folders: Vec<PathBuf>,
    notes: Vec<String>,
}

fn mod_folders(settings: &Settings) -> ModFolders {
    let mut notes = Vec::new();
    let mut folders = Vec::new();
    if let Some(documents) = &settings.documents {
        folders.extend(sub_folders(&documents.join("addons")).unwrap_or_default());
    }
    let has_documents = settings.documents.is_some();
    match settings.profile.as_deref() {
        None if !has_documents => notes.push(format!(
            "{DOCUMENTS_SETTING} is not set and the Tool found no Workbench folder in Documents, \
             so the search covered the game only. To also search the Workshop mods that Workbench \
             downloaded, set {DOCUMENTS_SETTING} to the Workbench folder in Documents, for example \
             \"C:\\Users\\<you>\\Documents\\My Games\\ArmaReforgerWorkbench\". To also search \
             another folder of Workshop mods, for example \"D:\\DownloadedMods\", set \
             {PROFILE_SETTING} to it."
        )),
        None => {}
        Some(raw_profile) => {
            let mods_folder = host_path(raw_profile).join("addons");
            if let Some(profile_folders) = sub_folders(&mods_folder) {
                let in_documents: HashSet<String> = folders.iter().map(|f| mod_key(f)).collect();
                folders.extend(
                    profile_folders
                        .into_iter()
                        .filter(|folder| !in_documents.contains(&mod_key(folder))),
                );
            } else {
                let covered = if has_documents {
                    "the search did not cover its mods"
                } else {
                    "the search covered the game only"
                };
                notes.push(format!(
                    "{PROFILE_SETTING} is \"{raw_profile}\", but {} is not a folder, so \
                     {covered}. Set it to a folder of Workshop mods that holds addons, for \
                     example \"D:\\DownloadedMods\".",
                    mods_folder.display()
                ));
            }
        }
    }
    folders.sort_by_key(|folder| folder.file_name().map(ToOwned::to_owned));
    ModFolders { folders, notes }
}

impl Index {
    pub(super) fn source_of(&self, file: &GameFile) -> String {
        self.source_name(file.source)
    }

    pub(super) fn source_name(&self, source: usize) -> String {
        match self.sources.get(source) {
            Some(Source { name, .. }) if source > 0 => format!("mod {name}"),
            _ => GAME.to_owned(),
        }
    }

    pub(super) fn is_source(&self, source: usize, wanted: &str) -> bool {
        let Some(Source { name, id }) = self.sources.get(source) else {
            return false;
        };
        let wanted = wanted.trim();
        let name_wanted = wanted.strip_prefix("mod ").unwrap_or(wanted).trim();
        if source == 0 {
            return wanted.eq_ignore_ascii_case(GAME);
        }
        name_wanted.eq_ignore_ascii_case(name)
            || id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(wanted))
    }

    pub(super) fn searched(&self) -> String {
        let mods: Vec<&str> = self
            .sources
            .get(1..)
            .unwrap_or_default()
            .iter()
            .map(|source| source.name.as_str())
            .collect();
        match mods.len() {
            0 => "the game".to_owned(),
            1 => format!("the game and 1 mod ({})", mods.join(", ")),
            count => format!("the game and {count} mods ({})", mods.join(", ")),
        }
    }

    fn add(&mut self, source: usize, paks: &[PathBuf], cancel: &CancellationToken) -> Result<()> {
        for pak in paks {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            match read_pak(pak) {
                Ok(files) => {
                    let pak: Arc<Path> = Arc::from(pak.as_path());
                    self.files
                        .extend(files.into_iter().map(|PakFile { path, data }| GameFile {
                            path,
                            source,
                            pak: Arc::clone(&pak),
                            data,
                        }));
                }
                Err(error) => self.notes.push(format!(
                    "Skipped {}: {error}. The file may be damaged: verify the game files in Steam, \
                     or download the mod again.",
                    pak.display()
                )),
            }
        }
        Ok(())
    }
}

fn found_game(settings: &Settings, set: Option<&Path>) -> Option<FoundGame> {
    let folder = find_game(settings.steam.as_ref()?)?;
    if set.is_some_and(|set| set == folder) {
        return None;
    }
    Some(FoundGame {
        folder,
        setup: setup::command(),
    })
}

fn read_pak(pak: &Path) -> Result<Vec<PakFile>> {
    let mut file = File::open(pak)?;
    let len = file.metadata()?.len();
    list_files(&mut file, len)
}

fn collect_paks(folder: &Path, depth: usize, paks: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            if depth > 1 {
                collect_paks(&entry, depth - 1, paks);
            }
        } else if entry
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pak"))
        {
            paks.push(entry);
        }
    }
}

fn sub_folders(folder: &Path) -> Option<Vec<PathBuf>> {
    let entries = fs::read_dir(folder).ok()?;
    Some(
        entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|folder| folder.is_dir())
            .collect(),
    )
}

fn mod_key(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    match ModFolder::parse(&name) {
        Some(parts) => parts.id.to_ascii_uppercase(),
        None => name.into_owned(),
    }
}

fn mod_source(folder: &Path) -> Source {
    let folder = folder.file_name().unwrap_or_default().to_string_lossy();
    match ModFolder::parse(&folder) {
        Some(parts) => Source {
            name: parts.name.to_owned(),
            id: Some(parts.id.to_owned()),
        },
        None => Source {
            name: folder.into_owned(),
            id: None,
        },
    }
}
