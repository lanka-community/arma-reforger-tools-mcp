use std::fs;
use std::path::Path;

use crate::import_facts::TOOLS_APP;
use crate::vdf;
use crate::{Error, Result};

pub fn installed_tools_buildid(docs: &Path) -> Result<u64> {
    let manifest_name = format!("appmanifest_{TOOLS_APP}.acf");
    let path = docs
        .ancestors()
        .filter(|folder| folder.file_name().is_some_and(|name| name == "steamapps"))
        .map(|steamapps| steamapps.join(&manifest_name))
        .find(|manifest| manifest.is_file())
        .ok_or_else(|| Error::NoToolsManifest {
            docs: docs.to_owned(),
        })?;
    let text = fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let top = vdf::parse(&text).map_err(|damage| Error::DamagedToolsManifest {
        path: path.clone(),
        damage,
    })?;
    top.block("AppState")
        .and_then(|state| state.text("buildid"))
        .and_then(|build| build.parse().ok())
        .ok_or(Error::NoToolsBuildId { path })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Error;

    const TOOLS_MANIFEST: &str = include_str!("../../src/steam/samples/appmanifest_1874910.acf");

    #[test]
    fn reads_the_buildid_from_the_manifest_in_the_steam_library_of_the_docs() {
        let library = tempfile::tempdir().unwrap();
        let docs = library
            .path()
            .join("steamapps/common/Arma Reforger Tools/Workbench/docs");
        fs::create_dir_all(&docs).unwrap();
        fs::write(
            library
                .path()
                .join(format!("steamapps/appmanifest_{TOOLS_APP}.acf")),
            TOOLS_MANIFEST,
        )
        .unwrap();

        assert_eq!(installed_tools_buildid(&docs).unwrap(), 26_634_956);
    }

    #[test]
    fn stops_when_the_docs_are_not_in_a_steam_library() {
        let folder = tempfile::tempdir().unwrap();
        let docs = folder.path().join("Workbench/docs");
        fs::create_dir_all(&docs).unwrap();

        let err = installed_tools_buildid(&docs).unwrap_err();

        assert!(matches!(err, Error::NoToolsManifest { .. }), "{err}");
    }
}
