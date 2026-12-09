use std::io::{self, Write};

use serde_json::json;

use crate::import_facts::{ImportFacts, TOOLS_APP};
use crate::steam::{SteamSearch, find_app_build};

pub fn saved_facts() -> serde_json::Result<ImportFacts> {
    serde_json::from_str(include_str!("import-facts.json"))
}

pub fn run(saved: &ImportFacts, search: &SteamSearch, out: &mut impl Write) -> io::Result<()> {
    let Some(installed) = find_app_build(search, TOOLS_APP) else {
        return Ok(());
    };
    let Some(outdated) = saved.outdated_docs(installed) else {
        return Ok(());
    };
    let line = format!("{outdated} Run `cargo xtask refresh`.");
    let hook_output = json!({
        "systemMessage": line,
        "hookSpecificOutput": {
            "hookEventName": "SessionStart",
            "additionalContext": line
        }
    });
    writeln!(out, "{hook_output}")
}

#[cfg(test)]
#[path = "check_docs_tests.rs"]
mod tests;
