use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::library::{Libraries, read_vdf};
use super::vdf_walk::Walk;
use crate::host_path::host_path;

pub const GAME_APP: u32 = 1_874_880;

const STEAM_KEY: &str = r"HKCU\Software\Valve\Steam";

pub const STEAM_PATH_QUERY: [&str; 4] = ["query", STEAM_KEY, "/v", "SteamPath"];

const DEFAULT_STEAM: &str = r"C:\Program Files (x86)\Steam";

const DOWNLOAD_OPTION: &str = "-addonDownloadDir";

#[derive(Clone, Debug)]
pub enum SteamSearch {
    Registry,

    #[cfg(test)]
    Folder(String),
}

#[derive(Debug)]
pub struct Found {
    pub game: Option<PathBuf>,
    pub mods: Option<Mods>,

    pub checked: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Mods {
    pub folder: PathBuf,
    pub from: ModsFrom,
}

#[derive(Debug, PartialEq)]
pub enum ModsFrom {
    LaunchOptions,

    Documents,
}

pub fn find(search: &SteamSearch, documents: Option<&Path>) -> Found {
    let mut checked = Vec::new();
    let steam = steam_folder(search, &mut checked);
    let game = steam.as_deref().and_then(|steam| game(steam, &mut checked));
    let mods = steam
        .as_deref()
        .and_then(|steam| download_folder(steam, &mut checked))
        .map(|folder| Mods {
            folder,
            from: ModsFrom::LaunchOptions,
        })
        .or_else(|| documents_folder(documents, &mut checked));
    Found {
        game,
        mods,
        checked,
    }
}

pub fn find_game(search: &SteamSearch) -> Option<PathBuf> {
    let mut checked = Vec::new();
    let steam = steam_folder(search, &mut checked)?;
    game(&steam, &mut checked)
}

pub fn find_app_build(search: &SteamSearch, app: u32) -> Option<u64> {
    let steam = steam_folder(search, &mut Vec::new())?;
    Libraries::read(&steam).ok()?.app_build(app)
}

fn steam_from_registry() -> Option<String> {
    let output = Command::new("reg.exe")
        .args(STEAM_PATH_QUERY)
        .output()
        .ok()?;
    registry_value(&String::from_utf8_lossy(&output.stdout))
}

fn steam_folder(search: &SteamSearch, checked: &mut Vec<String>) -> Option<PathBuf> {
    let candidates: Vec<String> = match search {
        SteamSearch::Registry => {
            let registry = steam_from_registry();
            checked.push(format!(
                "Registry {STEAM_KEY}, value SteamPath: {}",
                registry
                    .as_deref()
                    .unwrap_or("not set, or reg.exe did not run")
            ));
            registry
                .into_iter()
                .chain([DEFAULT_STEAM.to_owned()])
                .collect()
        }
        #[cfg(test)]
        SteamSearch::Folder(folder) => vec![folder.clone()],
    };
    for candidate in candidates {
        let steam = host_path(&candidate);
        let library = steam.join("steamapps/libraryfolders.vdf");
        if library.is_file() {
            return Some(steam);
        }
        checked.push(format!("{}: not found", library.display()));
    }
    None
}

fn game(steam: &Path, checked: &mut Vec<String>) -> Option<PathBuf> {
    let found = Libraries::read(steam).and_then(|libraries| {
        let folder = libraries.app_folder(GAME_APP)?;
        Ok((libraries.file().to_owned(), folder.here))
    });
    match found {
        Ok((file, folder)) => {
            checked.push(format!(
                "{}: the game (app {GAME_APP}) is in {}",
                file.display(),
                folder.display()
            ));
            Some(folder)
        }
        Err(err) => {
            checked.push(err.to_string());
            None
        }
    }
}

fn download_folder(steam: &Path, checked: &mut Vec<String>) -> Option<PathBuf> {
    let users = steam.join("userdata");
    let Ok(entries) = fs::read_dir(&users) else {
        checked.push(format!("{}: not found", users.display()));
        return None;
    };
    let mut files: Vec<_> = entries
        .filter_map(|user| Some(user.ok()?.path().join("config/localconfig.vdf")))
        .filter(|file| file.is_file())
        .map(|file| (fs::metadata(&file).and_then(|m| m.modified()).ok(), file))
        .collect();
    if files.is_empty() {
        checked.push(format!(
            "{}: no user has config/localconfig.vdf",
            users.display()
        ));
    }
    files.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    for (_, file) in files {
        let options = match read_vdf(&file) {
            Ok(top) => top
                .block_at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
                .and_then(|apps| apps.block(&GAME_APP.to_string()))
                .and_then(|app| app.text("LaunchOptions"))
                .map(str::to_owned),
            Err(err) => {
                checked.push(err.to_string());
                continue;
            }
        };
        let Some(raw) = options.as_deref().and_then(option_value) else {
            checked.push(format!(
                "{}: the launch options of the game have no {DOWNLOAD_OPTION}",
                file.display()
            ));
            continue;
        };
        let folder = host_path(&raw);
        if folder.is_dir() {
            checked.push(format!("{}: {DOWNLOAD_OPTION} \"{raw}\"", file.display()));
            return Some(folder);
        }
        checked.push(format!(
            "{}: {DOWNLOAD_OPTION} \"{raw}\", but {} does not exist",
            file.display(),
            folder.display()
        ));
    }
    None
}

fn documents_folder(documents: Option<&Path>, checked: &mut Vec<String>) -> Option<Mods> {
    let Some(folder) = documents.filter(|folder| folder.is_dir()) else {
        checked.push("The Workbench folder in Documents: not found".to_owned());
        return None;
    };
    checked.push(format!(
        "{}: the Workbench folder in Documents",
        folder.display()
    ));
    Some(Mods {
        folder: folder.to_owned(),
        from: ModsFrom::Documents,
    })
}

fn option_value(options: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in options.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    let mut words = words.into_iter();
    words.find(|word| word.eq_ignore_ascii_case(DOWNLOAD_OPTION))?;
    words.next().filter(|value| !value.starts_with('-'))
}

pub fn registry_value(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|line| Some(line.split_once("REG_SZ")?.1.trim().to_owned()))
        .filter(|path| !path.is_empty())
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
