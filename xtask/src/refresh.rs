use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::change_report::{ChangeReport, Snapshot};
use crate::import::{self, docs_path, export_path, facts_path, repo_root};
use crate::import_facts::ImportFacts;
use crate::step;
use crate::tools_build::installed_tools_buildid;
use crate::{Error, Result};

const TESTS: &str = "cargo nextest run --test knowledge_base --test server";
const RELEASE_BUILD: &str = "cargo build --release";
const MAX_EXPORT_DAYS: u64 = 30;

pub fn run() -> Result<()> {
    let repo = repo_root();

    heading(
        1,
        "compare the installed Arma Reforger Tools build with the saved one",
    );
    let saved = saved_facts(&facts_path(&repo))?;
    println!(
        "{}",
        docs_line(&saved, installed_tools_buildid(&docs_path()?)?)
    );

    heading(2, "check the age of the wiki export");
    let export = export_path(&repo);
    let saved_at = export_saved_at(&repo, &export)?;
    println!("{}", export_line(days_between(saved_at, SystemTime::now())));

    heading(3, "import the Knowledge base");
    let before = Snapshot::read(&repo)?;
    import::run()?;
    let after = Snapshot::read(&repo)?;

    heading(4, TESTS);
    step::run("refresh", TESTS)?;

    heading(5, RELEASE_BUILD);
    step::run("refresh", RELEASE_BUILD)?;

    heading(6, "report the changes of the Knowledge base");
    print!("{}", ChangeReport::between(&before, &after));
    Ok(())
}

fn heading(number: usize, title: &str) {
    println!("\n=== refresh {number}/6: {title}");
}

fn saved_facts(path: &Path) -> Result<ImportFacts> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    Ok(serde_json::from_str(&text)?)
}

fn docs_line(saved: &ImportFacts, installed: u64) -> String {
    match saved.outdated_docs(installed) {
        Some(outdated) => format!("{outdated} The import in step 3 updates them."),
        None => {
            format!("The API docs are from the installed Arma Reforger Tools build {installed}.")
        }
    }
}

fn export_line(days: u64) -> String {
    let age = format!("src/wiki/source/export.xml is {days} days old.");
    if days <= MAX_EXPORT_DAYS {
        return age;
    }
    format!(
        "{age} To get the current wiki pages, save a new one with the developer skill \
         `wiki-export` (.claude/skills/wiki-export/), then run `cargo xtask refresh` again."
    )
}

fn days_between(saved: SystemTime, now: SystemTime) -> u64 {
    now.duration_since(saved).unwrap_or_default().as_secs() / 86_400
}

fn export_saved_at(repo: &Path, export: &Path) -> Result<SystemTime> {
    let changed = git(repo, &["status", "--porcelain", "--"], export)?;
    if !changed.trim().is_empty() {
        return fs::metadata(export)
            .and_then(|meta| meta.modified())
            .map_err(|source| Error::Read {
                path: export.to_owned(),
                source,
            });
    }
    let committed = git(repo, &["log", "-1", "--format=%ct", "--"], export)?;
    let seconds = committed.trim().parse().map_err(|_| Error::Git {
        args: format!("log -1 --format=%ct -- {}", export.display()),
        detail: format!("no commit time in \"{}\"", committed.trim()),
    })?;
    Ok(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

fn git(repo: &Path, args: &[&str], path: &Path) -> Result<String> {
    let shown = || format!("{} {}", args.join(" "), path.display());
    let output = Command::new("git")
        .args(args)
        .arg(path)
        .current_dir(repo)
        .output()
        .map_err(|source| Error::Git {
            args: shown(),
            detail: source.to_string(),
        })?;
    if !output.status.success() {
        return Err(Error::Git {
            args: shown(),
            detail: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
