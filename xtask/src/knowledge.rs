use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Error, Result};

pub struct PageFile {
    pub title: String,
    pub url: String,

    pub path: String,
    pub markdown: String,
}

#[derive(Default)]
pub struct Changes {
    pub written: usize,
    pub deleted: usize,
    pub unchanged: usize,
}

impl PageFile {
    pub fn new(title: String, url: String, name: &str, markdown: &str) -> Self {
        Self {
            path: page_path(name),
            title,
            url,
            markdown: markdown.to_owned(),
        }
    }

    pub fn text(&self) -> String {
        format!(
            "---\ntitle: {}\nurl: {}\n---\n\n{}",
            self.title, self.url, self.markdown
        )
    }
}

pub fn write_pages(dir: &Path, pages: &[PageFile]) -> Result<Changes> {
    let mut wanted: BTreeMap<&str, &PageFile> = BTreeMap::new();
    for page in pages {
        if let Some(first) = wanted.insert(&page.path, page) {
            return Err(Error::SamePath {
                path: page.path.clone(),
                first: first.title.clone(),
                second: page.title.clone(),
            });
        }
    }
    let mut changes = Changes::default();
    for (relative, old) in markdown_files(dir)? {
        if !wanted.contains_key(relative.as_str()) {
            fs::remove_file(&old).map_err(|source| Error::Write { path: old, source })?;
            changes.deleted += 1;
        }
    }
    for (path, page) in wanted {
        let path = dir.join(path);
        if write_if_changed(&path, &page.text())? {
            changes.written += 1;
        } else {
            changes.unchanged += 1;
        }
    }
    remove_empty_dirs(dir)?;
    Ok(changes)
}

pub fn write_if_changed(path: &Path, text: &str) -> Result<bool> {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_owned(),
            source,
        })?;
    }
    fs::write(path, text).map_err(|source| Error::Write {
        path: path.to_owned(),
        source,
    })?;
    Ok(true)
}

pub fn page_path(name: &str) -> String {
    let lower = name.to_lowercase().replacen(':', "/", 1);
    let mapped: String = lower
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '/') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let segments: Vec<String> = mapped
        .split('/')
        .map(|segment| {
            segment
                .split('_')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("_")
        })
        .filter(|segment| !segment.is_empty())
        .collect();
    format!("{}.md", segments.join("/"))
}

pub fn markdown_files(dir: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut files = BTreeMap::new();
    add_markdown_files(dir, "", &mut files)?;
    Ok(files)
}

fn add_markdown_files(
    dir: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, PathBuf>,
) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries {
        let entry = entry.map_err(|source| Error::Read {
            path: dir.to_owned(),
            source,
        })?;
        let path = entry.path();
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::PageNameNotUtf8 { path: path.clone() })?;
        let is_dir = entry
            .file_type()
            .map_err(|source| Error::Read {
                path: path.clone(),
                source,
            })?
            .is_dir();
        if is_dir {
            add_markdown_files(&path, &format!("{prefix}{name}/"), files)?;
        } else if path.extension().is_some_and(|ext| ext == "md") {
            files.insert(format!("{prefix}{name}"), path);
        }
    }
    Ok(())
}

fn remove_empty_dirs(dir: &Path) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            remove_empty_dirs(&path)?;
            if fs::read_dir(&path).is_ok_and(|mut rest| rest.next().is_none()) {
                fs::remove_dir(&path).map_err(|source| Error::Write { path, source })?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_file_path_from_the_end_of_the_url() {
        for (name, expected) in [
            (
                "Arma_Reforger:Server_Config",
                "arma_reforger/server_config.md",
            ),
            (
                "Arma_Reforger:Audio:_SCR_SoundManagerModule",
                "arma_reforger/audio_scr_soundmanagermodule.md",
            ),
            (
                "Arma_Reforger:Modding/Fire_Geometry_(LOD)",
                "arma_reforger/modding/fire_geometry_lod.md",
            ),
            (
                "EnfusionScriptAPIPublic/Page_WorldSystems",
                "enfusionscriptapipublic/page_worldsystems.md",
            ),
        ] {
            assert_eq!(page_path(name), expected, "{name}");
        }
    }

    #[test]
    fn writes_changed_pages_and_deletes_pages_that_are_gone() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/.out/writes_changed_pages_and_deletes_pages_that_are_gone");
        assert!(dir.to_string_lossy().contains("tests/.out"));
        let _ = fs::remove_dir_all(&dir);
        let page = |name: &str, markdown: &str| {
            PageFile::new(name.to_owned(), format!("https://x/{name}"), name, markdown)
        };
        write_pages(&dir, &[page("A:One", "1\n"), page("A:Two", "2\n")]).unwrap();

        let again = write_pages(&dir, &[page("A:One", "1\n"), page("A:Two", "2\n")]).unwrap();
        let changed = write_pages(&dir, &[page("A:One", "one\n")]).unwrap();

        assert_eq!((again.written, again.deleted, again.unchanged), (0, 0, 2));
        assert_eq!((changed.written, changed.deleted), (1, 1));
        assert_eq!(
            fs::read_to_string(dir.join("a/one.md")).unwrap(),
            "---\ntitle: A:One\nurl: https://x/A:One\n---\n\none\n"
        );
        assert!(!dir.join("a/two.md").exists());
    }
}
