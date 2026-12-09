use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::change_report::{ChangeReport, Snapshot};
use crate::import::{self, docs_path, export_path, facts_path, repo_root};
use crate::import_facts::ImportFacts;
use crate::refresh_error::RefreshError;
use crate::step::{self, Task};
use crate::tools_build::installed_tools_buildid;
use crate::{Error, Result};

const TESTS: &str = "cargo nextest run --run-ignored all --test knowledge_base --test server";
const RELEASE_BUILD: &str = "cargo build --release";
const MAX_EXPORT_DAYS: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    CompareBuilds,
    ExportAge,
    Import,
    Tests,
    ReleaseBuild,
    Report,
}

impl Step {
    const ALL: &[Self] = &[
        Self::CompareBuilds,
        Self::ExportAge,
        Self::Import,
        Self::Tests,
        Self::ReleaseBuild,
        Self::Report,
    ];

    fn number(self) -> usize {
        self as usize + 1
    }

    fn heading(self) -> String {
        format!(
            "\n=== refresh {}/{}: {}",
            self.number(),
            Self::ALL.len(),
            self.title()
        )
    }

    fn title(self) -> &'static str {
        match self {
            Self::CompareBuilds => {
                "compare the installed Arma Reforger Tools build with the saved one"
            }
            Self::ExportAge => "check the age of the wiki export",
            Self::Import => "import the Knowledge base",
            Self::Tests => TESTS,
            Self::ReleaseBuild => RELEASE_BUILD,
            Self::Report => "report the changes of the Knowledge base",
        }
    }
}

pub fn run() -> Result<()> {
    let repo = repo_root();

    println!("{}", Step::CompareBuilds.heading());
    println!("{}", compare_builds(&repo, &docs_path()?)?);

    println!("{}", Step::ExportAge.heading());
    println!("{}", export_age(&repo, SystemTime::now())?);

    println!("{}", Step::Import.heading());
    let before = Snapshot::read(&repo)?;
    import::run()?;
    let after = Snapshot::read(&repo)?;

    println!("{}", Step::Tests.heading());
    step::run(Task::Refresh, TESTS)?;

    println!("{}", Step::ReleaseBuild.heading());
    step::run(Task::Refresh, RELEASE_BUILD)?;

    println!("{}", Step::Report.heading());
    print!("{}", ChangeReport::between(&before, &after));
    Ok(())
}

pub fn compare_builds(repo: &Path, docs: &Path) -> Result<String> {
    let saved = saved_facts(&facts_path(repo))?;
    let installed = installed_tools_buildid(docs)?;
    Ok(match saved.outdated_docs(installed) {
        Some(outdated) => format!(
            "{outdated} The import in step {} updates them.",
            Step::Import.number()
        ),
        None => {
            format!("The API docs are from the installed Arma Reforger Tools build {installed}.")
        }
    })
}

pub fn export_age(repo: &Path, now: SystemTime) -> Result<String> {
    let export = export_path(repo);
    let saved_at = export_saved_at(repo, &export)?;
    let days = now.duration_since(saved_at).unwrap_or_default().as_secs() / 86_400;
    let shown = export.strip_prefix(repo).unwrap_or(&export).display();
    let age = format!("{shown} is {days} days old.");
    if days <= MAX_EXPORT_DAYS {
        return Ok(age);
    }
    Ok(format!(
        "{age} The import in step {} uses it as it is. To get the current wiki pages, run the \
         developer skill `wiki-export` (.claude/skills/wiki-export/) after this refresh: it \
         saves a new export.xml and imports it.",
        Step::Import.number()
    ))
}

fn saved_facts(path: &Path) -> Result<ImportFacts> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    Ok(
        serde_json::from_str(&text).map_err(|source| RefreshError::BadFacts {
            path: path.to_owned(),
            source,
        })?,
    )
}

fn export_saved_at(repo: &Path, export: &Path) -> Result<SystemTime> {
    let modified = match fs::metadata(export).and_then(|meta| meta.modified()) {
        Ok(modified) => modified,
        Err(source) if source.kind() == ErrorKind::NotFound => {
            return Err(RefreshError::NoExport {
                path: export.to_owned(),
            }
            .into());
        }
        Err(source) => {
            return Err(Error::Read {
                path: export.to_owned(),
                source,
            });
        }
    };
    let changed = git(repo, &["status", "--porcelain", "--"], export)?;
    if !changed.trim().is_empty() {
        return Ok(modified);
    }
    let committed = git(repo, &["log", "-1", "--format=%ct", "--"], export)?;
    Ok(committed.trim().parse().map_or(modified, |seconds| {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }))
}

fn git(repo: &Path, args: &[&str], path: &Path) -> Result<String> {
    let shown = || format!("{} {}", args.join(" "), path.display());
    let output = Command::new("git")
        .args(args)
        .arg(path)
        .current_dir(repo)
        .output()
        .map_err(|source| RefreshError::GitNotStarted { source })?;
    if !output.status.success() {
        return Err(RefreshError::Git {
            args: shown(),
            detail: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
