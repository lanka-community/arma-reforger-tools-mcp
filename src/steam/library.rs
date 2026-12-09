use std::fs;
use std::path::{Path, PathBuf};

use super::vdf::{Block, app_build, parse};
use super::vdf_walk::Walk;
use super::{Error, Result};
use crate::host_path::host_path;

pub struct Libraries {
    file: PathBuf,
    top: Block,
}

#[derive(Debug, PartialEq)]
pub struct AppFolder {
    pub windows: String,

    pub here: PathBuf,
}

pub fn read_vdf(file: &Path) -> Result<Block> {
    let text = fs::read_to_string(file).map_err(|err| Error::Read {
        file: file.to_owned(),
        err,
    })?;
    parse(&text).map_err(|damage| Error::Damaged {
        file: file.to_owned(),
        damage,
    })
}

impl Libraries {
    pub fn read(steam: &Path) -> Result<Self> {
        let file = steam.join("steamapps/libraryfolders.vdf");
        let top = read_vdf(&file)?;
        Ok(Self { file, top })
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn app_folder(&self, app: u32) -> Result<AppFolder> {
        let manifest = self.manifest(app)?;
        let folder =
            manifest
                .state("installdir")
                .map(str::to_owned)
                .ok_or(Error::NoInstallDir {
                    file: manifest.file,
                })?;
        let here = host_path(manifest.root)
            .join("steamapps/common")
            .join(&folder);
        if !here.is_dir() {
            return Err(Error::NoAppFolder { folder: here });
        }
        Ok(AppFolder {
            windows: format!(r"{}\steamapps\common\{folder}", manifest.root),
            here,
        })
    }

    pub fn app_build(&self, app: u32) -> Option<u64> {
        app_build(&self.manifest(app).ok()?.top)
    }

    fn manifest(&self, app: u32) -> Result<Manifest<'_>> {
        let id = app.to_string();
        let root = self
            .top
            .block("libraryfolders")
            .into_iter()
            .flat_map(Walk::blocks)
            .find(|(_, library)| {
                library
                    .block("apps")
                    .is_some_and(|apps| apps.get(&id).is_some())
            })
            .and_then(|(_, library)| library.text("path"))
            .ok_or_else(|| Error::AppNotInLibrary {
                file: self.file.clone(),
                app,
            })?;
        let file = host_path(root).join(format!("steamapps/appmanifest_{app}.acf"));
        let top = read_vdf(&file)?;
        Ok(Manifest { root, file, top })
    }
}

struct Manifest<'a> {
    root: &'a str,
    file: PathBuf,
    top: Block,
}

impl Manifest<'_> {
    fn state(&self, key: &str) -> Option<&str> {
        self.top.block("AppState")?.text(key)
    }
}
