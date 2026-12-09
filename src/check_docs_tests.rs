use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::steam::sample_steam::{write_sample_steam, write_tools_manifest};

#[test]
fn tells_the_user_and_claude_to_import_when_the_installed_tools_build_is_newer() {
    let steam = sample_steam("tells_the_user_and_claude_to_import");
    write_tools_manifest(&steam);

    let out = run_with_saved_build(26_600_000, &steam);

    let line = "The API docs are from Arma Reforger Tools build 26600000, but build 26634956 \
                is installed. Run `cargo xtask refresh`.";
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({
            "systemMessage": line,
            "hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": line
            }
        })
    );
}

#[test]
fn prints_nothing_when_the_installed_tools_build_is_the_saved_one() {
    let steam = sample_steam("prints_nothing_when_the_build_is_the_saved_one");
    write_tools_manifest(&steam);

    let out = run_with_saved_build(26_634_956, &steam);

    assert_eq!(out, "");
}

#[test]
fn prints_nothing_when_the_tools_are_not_installed() {
    let steam = sample_steam("prints_nothing_when_the_tools_are_not_installed");

    let out = run_with_saved_build(26_600_000, &steam);

    assert_eq!(out, "");
}

#[test]
fn reads_the_saved_facts_of_the_last_import() {
    assert!(saved_facts().unwrap().tools_buildid > 0);
}

#[test]
fn names_the_saved_facts_and_the_fix_when_they_are_not_valid_json() {
    let text = read_facts("{").unwrap_err().to_string();

    assert!(
        text.starts_with(
            "reforger check-docs cannot read src/import-facts.json, which is built into \
             the program:"
        ),
        "{text}"
    );
    assert!(
        text.ends_with("Run `cargo xtask import`, then `cargo build --release`."),
        "{text}"
    );
}

fn run_with_saved_build(tools_buildid: u64, steam: &Path) -> String {
    let mut out = Vec::new();
    run(
        &ImportFacts {
            tools_buildid,
            wiki_pages: 0,
            engine_pages: 0,
            enfusion_classes: 0,
            arma_classes: 0,
        },
        &SteamSearch::Folder(steam.display().to_string()),
        &mut out,
    )
    .unwrap();
    String::from_utf8(out).unwrap()
}

fn sample_steam(test: &str) -> PathBuf {
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/.out/check_docs")
        .join(test);
    assert!(out.to_string_lossy().contains("tests/.out"));
    let _ = fs::remove_dir_all(&out);
    let steam = out.join("Games");
    let mods = out.join("DownloadedMods");
    fs::create_dir_all(&mods).unwrap();
    write_sample_steam(&steam, &mods);
    steam
}
