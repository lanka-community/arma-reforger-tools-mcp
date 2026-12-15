use std::fs::File;
use std::path::Path;

use object::LittleEndian;
use object::pe::RT_VERSION;
use object::read::ReadCache;
use object::read::pe::{PeFile64, ResourceDirectory, ResourceDirectoryTable};

use super::settings::Settings;
use super::versions::Version;
use super::{Error, Result};

const GAME_PROGRAM: &str = "ArmaReforgerSteam.exe";

const FILE_VERSION_KEY: &str = "FileVersion\0";

pub(super) async fn installed_version(settings: &Settings) -> Result<Option<Version>> {
    let Some(game) = settings.game_folder() else {
        return Ok(None);
    };
    let program = game.join(GAME_PROGRAM);
    version_from(move || file_version(&program)).await
}

async fn version_from(
    read: impl FnOnce() -> Option<String> + Send + 'static,
) -> Result<Option<Version>> {
    tokio::task::spawn_blocking(move || Version::parse(&read()?))
        .await
        .map_err(|_| Error::ProgramReaderStopped)
}

fn file_version(program: &Path) -> Option<String> {
    let cache = ReadCache::new(File::open(program).ok()?);
    let exe = PeFile64::parse(&cache).ok()?;
    let sections = exe.section_table();
    let resources = exe
        .data_directories()
        .resource_directory(&cache, &sections)
        .ok()??;
    let names = subfolder(&resources, &resources.root().ok()?, Some(RT_VERSION))?;
    let languages = subfolder(&resources, &names, None)?;
    let version_info = languages.entries.first()?.data(resources).ok()?.data()?;
    let size = usize::try_from(version_info.size.get(LittleEndian)).ok()?;
    let bytes = sections
        .pe_data_at(&cache, version_info.offset_to_data.get(LittleEndian))?
        .get(..size)?;
    text_after_key(bytes, FILE_VERSION_KEY)
}

fn subfolder<'data>(
    resources: &ResourceDirectory<'data>,
    folder: &ResourceDirectoryTable<'data>,
    id: Option<u16>,
) -> Option<ResourceDirectoryTable<'data>> {
    folder
        .entries
        .iter()
        .find(|entry| id.is_none() || entry.name_or_id().id() == id)?
        .data(*resources)
        .ok()?
        .table()
}

fn text_after_key(version_info: &[u8], key: &str) -> Option<String> {
    let key: Vec<u16> = key.encode_utf16().collect();
    let units: Vec<u16> = version_info
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let at = units.windows(key.len()).position(|window| window == key)?;
    let text: Vec<u16> = units
        .into_iter()
        .skip(at.saturating_add(key.len()))
        .skip_while(|unit| *unit == 0)
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn gives_an_error_when_the_reader_of_the_game_program_panics() {
        let version = version_from(|| panic!("a bug in the reader")).await;

        assert!(
            matches!(version, Err(Error::ProgramReaderStopped)),
            "{version:?}"
        );
    }
}
