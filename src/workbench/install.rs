use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use super::{Error, Result};

const HANDLER_SOURCE: &str = include_str!("ReforgerBridge.c");

const HASH_PLACEHOLDER: &str = "@CONTENT_HASH@";

pub(super) static CONTENT_HASH: LazyLock<String> = LazyLock::new(|| content_hash(HANDLER_SOURCE));

pub static HANDLER_SCRIPT: LazyLock<String> = LazyLock::new(|| with_content_hash(HANDLER_SOURCE));

pub(super) const HANDLER_FUNC: &str = "ReforgerBridge";

pub(super) const HANDLER_FOLDER: &str = "Scripts/WorkbenchGame/ReforgerBridge";

const HANDLER_FILE: &str = "ReforgerBridge.c";

pub(super) fn install(project: &Path) -> Result<PathBuf> {
    let folder = handler_folder(project);
    let file = folder.join(HANDLER_FILE);
    if fs::read_to_string(&file).is_ok_and(|text| text == *HANDLER_SCRIPT) {
        return Ok(file);
    }
    let failed = |err| Error::InstallFailed {
        folder: folder.clone(),
        err,
    };
    fs::create_dir_all(&folder).map_err(failed)?;
    let temp = folder.join(format!("{HANDLER_FILE}.tmp"));
    fs::write(&temp, HANDLER_SCRIPT.as_bytes()).map_err(failed)?;
    fs::rename(&temp, &file).map_err(failed)?;
    Ok(file)
}

fn with_content_hash(source: &str) -> String {
    source.replace(HASH_PLACEHOLDER, &content_hash(source))
}

fn content_hash(source: &str) -> String {
    const FNV_1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_1A_64_PRIME: u64 = 0x0100_0000_01b3;
    let hash = source.bytes().fold(FNV_1A_64_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_1A_64_PRIME)
    });
    format!("{hash:016x}")
}

#[cfg(test)]
pub(super) fn changed_handler_script_of_the_same_version() -> String {
    let changed = HANDLER_SOURCE.replace("Known actions: ping, ", "Known actions: ");
    assert_ne!(changed, HANDLER_SOURCE);
    with_content_hash(&changed)
}

pub(super) fn handler_folder(project: &Path) -> PathBuf {
    HANDLER_FOLDER
        .split('/')
        .fold(project.to_owned(), |path, part| path.join(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_version_of_the_server_in_the_handler_script() {
        let line = format!(
            "static const string VERSION = \"{}\";",
            env!("CARGO_PKG_VERSION")
        );
        assert!(
            HANDLER_SCRIPT.contains(&line),
            "set VERSION in ReforgerBridge.c to the version in Cargo.toml: {line}"
        );
    }

    #[test]
    fn content_hash_is_fnv_1a_64() {
        for (source, hash_in_the_fnv_reference) in [
            ("", "cbf29ce484222325"),
            ("a", "af63dc4c8601ec8c"),
            ("foobar", "85944171f73967e8"),
        ] {
            assert_eq!(content_hash(source), hash_in_the_fnv_reference);
        }
    }

    #[test]
    fn handler_script_answers_with_the_hash_that_the_server_puts_into_it() {
        let constant = format!("static const string CONTENT_HASH = \"{}\";", *CONTENT_HASH);
        for line in [
            constant.as_str(),
            "RegV(\"content_hash\");",
            "response.content_hash = CONTENT_HASH;",
        ] {
            assert_eq!(
                HANDLER_SCRIPT.matches(line).count(),
                1,
                "the Handler script must have this line once: {line}"
            );
        }
    }

    #[test]
    fn handler_script_knows_the_actions_and_fields_of_reference_sync() {
        let actions_of_reference_sync = ["\"reference_download\"", "\"reference_progress\""];
        let fields_of_reference_sync = [
            "id",
            "state",
            "percent",
            "name",
            "mod_version",
            "license",
            "reason",
        ];

        for action in actions_of_reference_sync {
            assert!(
                HANDLER_SCRIPT.contains(&format!("req.action == {action}")),
                "the Handler script has no branch for the action {action}"
            );
        }
        for field in fields_of_reference_sync {
            assert!(
                HANDLER_SCRIPT.contains(&format!("RegV(\"{field}\");")),
                "the Handler script does not register the field \"{field}\""
            );
        }
        for state in ["searching", "downloading", "complete", "failed", "unknown"] {
            assert!(
                HANDLER_SCRIPT.contains(&format!("\"{state}\"")),
                "the Handler script never answers the state \"{state}\""
            );
        }
    }

    #[test]
    fn handler_script_starts_a_download_again_unless_it_searches_or_downloads() {
        let start = HANDLER_SCRIPT
            .split_once("static void Start(string id)")
            .and_then(|(_, rest)| rest.split_once("static void SearchEnded()"))
            .map(|(start, _)| start)
            .unwrap();

        assert!(
            start.contains("if (download && download.IsRunning())\n\t\t\treturn;"),
            "Start must skip only a download that runs: {start}"
        );
        assert!(
            HANDLER_SCRIPT.contains(
                "bool IsRunning()\n\t{\n\t\treturn m_State == \"searching\" || m_State == \"downloading\";"
            ),
            "IsRunning must be true only while the download searches or downloads"
        );
    }
}
