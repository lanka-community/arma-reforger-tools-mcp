#[path = "check_docs_error.rs"]
mod error;

use std::io::Write;

use serde_json::json;

use crate::import_facts::{ImportFacts, TOOLS_APP};
use crate::steam::{SteamSearch, find_app_build};
use error::{Error, Result};

pub const EXIT_SHOWN_TO_USER: i32 = 2;

pub fn run_from_env(out: &mut impl Write) -> Result<()> {
    run(&saved_facts()?, &SteamSearch::Registry, out)
}

fn saved_facts() -> Result<ImportFacts> {
    read_facts(include_str!("import-facts.json"))
}

fn read_facts(text: &str) -> Result<ImportFacts> {
    serde_json::from_str(text).map_err(Error::SavedFacts)
}

pub fn run(saved: &ImportFacts, search: &SteamSearch, out: &mut impl Write) -> Result<()> {
    let Some(installed) = find_app_build(search, TOOLS_APP) else {
        return Ok(());
    };
    if installed == saved.tools_buildid {
        return Ok(());
    }
    let line = format!(
        "The API docs are from Arma Reforger Tools build {}, but build {installed} is installed. \
         Run `cargo xtask import`.",
        saved.tools_buildid
    );
    let hook_output = json!({
        "systemMessage": line,
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": line
        }
    });
    writeln!(out, "{hook_output}")?;
    Ok(())
}

#[cfg(test)]
#[path = "check_docs_tests.rs"]
mod tests;
