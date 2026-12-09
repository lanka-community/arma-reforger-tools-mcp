use std::fs;
use std::path::{Path, PathBuf};

use crate::import_facts::TOOLS_APP;

pub const LIBRARY_FOLDERS: &str = include_str!("samples/libraryfolders.vdf");
pub const APP_MANIFEST: &str = include_str!("samples/appmanifest_1874880.acf");
pub const TOOLS_MANIFEST: &str = include_str!("samples/appmanifest_1874910.acf");
pub const LOCAL_CONFIG: &str = include_str!("samples/localconfig.vdf");

pub fn write_sample_steam(steam: &Path, mods: &Path) -> PathBuf {
    let game = steam.join("steamapps/common/Arma Reforger");
    fs::create_dir_all(&game).unwrap();
    fs::write(
        steam.join("steamapps/libraryfolders.vdf"),
        LIBRARY_FOLDERS.replace(r"D:\\Games", &escaped(steam)),
    )
    .unwrap();
    fs::write(
        steam.join("steamapps/appmanifest_1874880.acf"),
        APP_MANIFEST,
    )
    .unwrap();
    write_local_config(
        steam,
        &LOCAL_CONFIG.replace(r"D:\\DownloadedMods", &escaped(mods)),
    );
    game
}

pub fn write_tools_manifest(steam: &Path) {
    fs::write(
        steam.join(format!("steamapps/appmanifest_{TOOLS_APP}.acf")),
        TOOLS_MANIFEST,
    )
    .unwrap();
}

pub fn write_local_config(steam: &Path, text: &str) {
    let config = steam.join("userdata/12345678/config");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("localconfig.vdf"), text).unwrap();
}

fn escaped(path: &Path) -> String {
    path.display().to_string().replace('\\', r"\\")
}
