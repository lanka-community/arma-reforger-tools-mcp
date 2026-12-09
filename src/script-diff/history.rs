use std::fmt::Write as _;
use std::path::Path;

use super::Result;
use super::diff::state;
use super::files::{FileList, Lookup, normal_path};
use super::git::git;
use super::versions::{Tagged, Versions};

const COMMIT_MARK: char = '\u{1}';

pub(super) async fn history(
    clone: &Path,
    versions: &Versions,
    to: &Tagged,
    file: &str,
) -> Result<Lookup<String>> {
    let files = FileList::read(clone, &[to]).await?;
    let path = files.real_path(file).unwrap_or_else(|| normal_path(file));
    let log = git(
        Some(clone),
        &[
            "log",
            "--format=%x01%H",
            "--name-status",
            "--no-renames",
            to.commit.as_str(),
            "--",
            path.as_str(),
        ],
    )
    .await?;
    let changes = changes(&log, versions);
    if changes.is_empty() {
        let all: Vec<&Tagged> = versions.oldest_first().iter().collect();
        let everywhere = FileList::read(clone, &all).await?;
        return Ok(everywhere.path(file).map(|found| {
            format!(
                "{found} did not change in any game version up to {}.",
                to.version
            )
        }));
    }
    let mut text = format!(
        "{path} changed in {} game versions up to {}, newest first:",
        changes.len(),
        to.version
    );
    for (tagged, state) in &changes {
        let _ = write!(text, "\n- {}: {state}", tagged.version);
        let _ = match versions.before(&tagged.version) {
            Some(before) => write!(text, " (from {})", before.version),
            None => write!(text, " (the oldest version in the clone)"),
        };
    }
    let _ = write!(
        text,
        "\nFor the diff of one change, call `script_diff` with this `file`, the old version as \
         `from`, and the new version as `to`."
    );
    Ok(Ok(text))
}

fn changes<'a>(log: &str, versions: &'a Versions) -> Vec<(&'a Tagged, &'static str)> {
    let mut changes = Vec::new();
    let mut commit: Option<&Tagged> = None;
    for line in log.lines() {
        if let Some(hash) = line.strip_prefix(COMMIT_MARK) {
            commit = versions.of_commit(hash.trim());
        } else if let Some(tagged) = commit
            && let Some((status, _)) = line.split_once('\t')
        {
            changes.push((tagged, state(status)));
            commit = None;
        }
    }
    changes
}
