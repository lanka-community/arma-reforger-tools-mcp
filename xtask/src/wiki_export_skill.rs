use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::cmd::WikiExportCmd;
use crate::import::{EXPORT_XML, export_path, repo_root};
use crate::wiki_export;
use crate::{Error, Result};

const INPUT_NAME: &str = "WIKI_EXPORT_INPUT";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScriptInput<'a> {
    titles: &'a [String],
    export_path: &'a Path,
}

pub fn run(command: &WikiExportCmd) -> Result<()> {
    match command {
        WikiExportCmd::Script => write_script(),
        WikiExportCmd::Check => check(&repo_root()),
    }
}

pub fn script(template: &str, titles: &[String], export_path: &Path) -> Result<String> {
    if template.matches(INPUT_NAME).count() != 1 {
        return Err(Error::ScriptInputNotExactlyOnce);
    }
    let input = serde_json::to_string(&ScriptInput {
        titles,
        export_path,
    })?;
    Ok(template.replace(INPUT_NAME, &input))
}

pub fn lost_titles(before: &[String], after: &[String]) -> Vec<String> {
    let after: HashSet<&String> = after.iter().collect();
    before
        .iter()
        .filter(|title| !after.contains(title))
        .cloned()
        .collect()
}

fn write_script() -> Result<()> {
    let repo = repo_root();
    let export = export_path(&repo);
    let titles = wiki_export::reforger_titles(&export)?;
    let template_path = template_path(&repo);
    let template = fs::read_to_string(&template_path).map_err(|source| Error::Read {
        path: template_path.clone(),
        source,
    })?;
    let script = script(&template, &titles, &export)?;
    let script_path = repo.join("target/wiki-export/export.js");
    if let Some(folder) = script_path.parent() {
        fs::create_dir_all(folder).map_err(|source| Error::Write {
            path: folder.to_owned(),
            source,
        })?;
    }
    fs::write(&script_path, script).map_err(|source| Error::Write {
        path: script_path.clone(),
        source,
    })?;
    println!(
        "Wrote the browser script with {} titles. Run it with `filename`: {}",
        titles.len(),
        script_path.display()
    );
    Ok(())
}

fn check(repo: &Path) -> Result<()> {
    let committed_name = format!("HEAD:{EXPORT_XML}");
    let committed = committed_export(repo, &committed_name)?;
    let before = wiki_export::reforger_titles_in_xml(&committed, &committed_name)?;
    let after = wiki_export::reforger_titles(&export_path(repo))?;
    let lost = lost_titles(&before, &after);
    if !lost.is_empty() {
        return Err(Error::LostWikiPages { titles: lost });
    }
    println!(
        "No page lost: the committed export.xml has {} pages, the new one has {}.",
        before.len(),
        after.len()
    );
    Ok(())
}

fn committed_export(repo: &Path, committed_name: &str) -> Result<String> {
    let output = Command::new("git")
        .arg("show")
        .arg(committed_name)
        .current_dir(repo)
        .output()
        .map_err(|source| Error::GitNotStarted { source })?;
    if !output.status.success() {
        return Err(Error::GitFailed {
            command: format!("git show {committed_name}"),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn template_path(repo: &Path) -> PathBuf {
    repo.join(".claude/skills/wiki-export/scripts/export.js")
}

#[cfg(test)]
#[path = "wiki_export_skill_tests.rs"]
mod tests;
