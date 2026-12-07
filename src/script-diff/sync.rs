use std::fs;
use std::path::{Path, PathBuf};

use super::git::git;
use super::settings::Settings;
use super::versions::Versions;
use super::{Error, Result};

pub(super) async fn sync(settings: &Settings) -> Result<String> {
    let folder = settings.folder()?;
    if is_empty_or_missing(&folder)? {
        clone(settings, &folder).await?;
        let versions = Versions::read(&folder).await?;
        return Ok(format!(
            "Cloned the game scripts into {}. {}",
            folder.display(),
            summary(&versions)
        ));
    }
    check_clone(settings, &folder).await?;
    let before = Versions::read(&folder).await?.names();
    git(Some(&folder), &["fetch", "--quiet", "--tags", "origin"]).await?;
    let versions = Versions::read(&folder).await?;
    let new: Vec<String> = versions
        .names()
        .into_iter()
        .filter(|name| !before.contains(name))
        .collect();
    let fetched = match new.len() {
        0 => "No new game version.".to_owned(),
        1 => format!("Fetched 1 new game version: {}.", new.join(", ")),
        count => format!("Fetched {count} new game versions: {}.", new.join(", ")),
    };
    Ok(format!("{fetched} {}", summary(&versions)))
}

pub(super) async fn open_clone(settings: &Settings) -> Result<PathBuf> {
    let folder = settings.folder()?;
    if is_empty_or_missing(&folder)? {
        return Err(Error::NoClone { folder });
    }
    check_clone(settings, &folder).await?;
    Ok(folder)
}

fn summary(versions: &Versions) -> String {
    let newest = versions
        .newest()
        .map_or_else(|| "none".to_owned(), |tagged| tagged.version.to_string());
    format!(
        "The clone has {} game versions. The newest is {newest}.",
        versions.count()
    )
}

fn is_empty_or_missing(folder: &Path) -> Result<bool> {
    match fs::read_dir(folder) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(err) => Err(Error::Folder {
            folder: folder.to_path_buf(),
            err,
        }),
    }
}

async fn check_clone(settings: &Settings, folder: &Path) -> Result<()> {
    let not_a_clone = || Error::NotAClone {
        folder: folder.to_path_buf(),
        source_url: settings.source_url.clone(),
    };
    let bare = git(Some(folder), &["rev-parse", "--is-bare-repository"]).await;
    let url = git(Some(folder), &["config", "--get", "remote.origin.url"]).await;
    match (bare, url) {
        (Ok(bare), Ok(url)) if bare.trim() == "true" && url.trim() == settings.source_url => Ok(()),
        (Err(Error::GitMissing), _) | (_, Err(Error::GitMissing)) => Err(Error::GitMissing),
        _ => Err(not_a_clone()),
    }
}

async fn clone(settings: &Settings, folder: &Path) -> Result<()> {
    let folder_error = |err| Error::Folder {
        folder: folder.to_path_buf(),
        err,
    };
    let part = part_folder(folder);
    if let Some(parent) = part.parent() {
        fs::create_dir_all(parent).map_err(folder_error)?;
    }
    if part.exists() {
        fs::remove_dir_all(&part).map_err(folder_error)?;
    }
    let part_text = part.to_string_lossy().into_owned();
    git(
        None,
        &[
            "clone",
            "--bare",
            "--quiet",
            settings.source_url.as_str(),
            part_text.as_str(),
        ],
    )
    .await?;
    if folder.exists() {
        fs::remove_dir(folder).map_err(folder_error)?;
    }
    fs::rename(&part, folder).map_err(folder_error)
}

fn part_folder(folder: &Path) -> PathBuf {
    let name = folder
        .file_name()
        .map_or_else(|| "script-diff".into(), |name| name.to_string_lossy());
    folder.with_file_name(format!(".{name}.part"))
}
