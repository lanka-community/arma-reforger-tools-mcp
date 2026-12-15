use std::fmt::Write as _;
use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;

use super::files::{FileList, Lookup};
use super::git::git;
use super::history::history;
use super::installed::installed_version;
use super::settings::Settings;
use super::sync::open_clone;
use super::versions::{Tagged, Version, Versions};
use super::{Error, Result};
use crate::mcp::Answer;

const LIST_LIMIT: usize = 500;

const LONG_DIFF_CHARS: usize = 90_000;

const DIFF_FLAGS: [&str; 4] = [
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
];

#[derive(Deserialize, JsonSchema)]
pub(super) struct DiffInput {
    #[schemars(
        description = "The old game version, for example `1.7.0.54`. Without `from`, and with \
                       `file`, the answer lists the versions in which the file changed."
    )]
    from: Option<String>,

    #[schemars(
        description = "The new game version, for example `1.8.0.10`. The default is the \
                       installed game version, or the newest version in the clone when the \
                       installed one is not known."
    )]
    to: Option<String>,

    #[schemars(
        description = "One script path, for example `scripts/Game/Weapon/SCR_WeaponInfo.c`. \
                       With it, the answer is the diff of that file. Without it, the answer \
                       lists the changed files. Capital letters do not matter. A class \
                       name, for example `SCR_WeaponInfo`, works when one script has that \
                       name."
    )]
    file: Option<String>,

    #[schemars(
        description = "Only for the list of changed files: list only the paths with this \
                       part, for example `scripts/Game/Vehicle/`."
    )]
    path: Option<String>,
}

pub(super) async fn diff(settings: &Settings, input: DiffInput) -> Answer {
    let clone = open_clone(settings).await.map_err(|err| err.to_string())?;
    let versions = Versions::read(&clone)
        .await
        .map_err(|err| err.to_string())?;
    let to = if let Some(raw) = filled(input.to.as_deref()) {
        versions.find(raw).map_err(|wrong| wrong.to_string())?
    } else {
        let newest = versions.newest().ok_or_else(|| {
            Error::NoVersions {
                folder: clone.clone(),
            }
            .to_string()
        })?;
        match installed_version(settings)
            .await
            .map_err(|err| err.to_string())?
        {
            Some(installed) => versions
                .find_installed(&installed, newest)
                .map_err(|wrong| wrong.to_string())?,
            None => newest,
        }
    };
    let file = filled(input.file.as_deref());
    let Some(from) = filled(input.from.as_deref()) else {
        return match file {
            Some(file) => history(&clone, &versions, to, file)
                .await
                .map_err(|err| err.to_string())?
                .map_err(|wrong| wrong.to_string()),
            None => Err(no_from_hint(&versions, &to.version)),
        };
    };
    let from = versions.find(from).map_err(|wrong| wrong.to_string())?;
    match file {
        Some(file) => file_diff(&clone, from, to, file)
            .await
            .map_err(|err| err.to_string())?
            .map_err(|wrong| wrong.to_string()),
        None => changed_files(&clone, from, to, filled(input.path.as_deref()))
            .await
            .map_err(|err| err.to_string()),
    }
}

pub(super) fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn no_from_hint(versions: &Versions, to: &Version) -> String {
    let names = versions.names();
    let newest: Vec<&str> = names.iter().rev().take(3).map(String::as_str).collect();
    let example = versions.before(to).map_or_else(String::new, |before| {
        format!(
            ", for example \"{}\", the version before {to}",
            before.version
        )
    });
    format!(
        "Give `from`, the old game version{example}. To list the versions in which one script \
         changed, give `file` with no `from`. The newest versions are: {}.",
        newest.join(", ")
    )
}

async fn changed_files(
    clone: &Path,
    from: &Tagged,
    to: &Tagged,
    part: Option<&str>,
) -> Result<String> {
    let mut args = vec!["diff", "--name-status", "-z"];
    args.extend(DIFF_FLAGS);
    args.extend([from.commit.as_str(), to.commit.as_str(), "--", "scripts"]);
    let output = git(Some(clone), &args).await?;
    let part = part.map(|part| part.replace('\\', "/").to_lowercase());
    let mut fields = output.split('\0').filter(|field| !field.is_empty());
    let mut changes = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        if part
            .as_deref()
            .is_none_or(|part| path.to_lowercase().contains(part))
        {
            changes.push((state(status), path));
        }
    }
    let count = |wanted: &str| changes.iter().filter(|(state, _)| *state == wanted).count();
    let filter = part.as_deref().map_or_else(String::new, |part| {
        format!(" with \"{part}\" in their path")
    });
    let (from, to) = (&from.version, &to.version);
    if changes.is_empty() {
        return Ok(format!(
            "No script file{filter} changed from {from} to {to}."
        ));
    }
    let mut text = format!(
        "{}{filter} changed from {from} to {to}: {} added, {} changed, {} deleted.",
        counted(changes.len(), "script file"),
        count("added"),
        count("changed"),
        count("deleted")
    );
    if changes.len() > LIST_LIMIT {
        let _ = write!(
            text,
            " The list shows the first {LIST_LIMIT}. For the rest, call again with `path`, a \
             folder such as `scripts/Game/`."
        );
    }
    for (state, path) in changes.iter().take(LIST_LIMIT) {
        let _ = write!(text, "\n- {state}: {path}");
    }
    Ok(text)
}

fn counted(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        _ => format!("{count} {thing}s"),
    }
}

pub(super) fn state(status: &str) -> &'static str {
    match status.chars().next() {
        Some('A') => "added",
        Some('D') => "deleted",
        _ => "changed",
    }
}

async fn file_diff(clone: &Path, from: &Tagged, to: &Tagged, file: &str) -> Result<Lookup<String>> {
    let files = FileList::read(clone, &[from, to]).await?;
    let file = match files.path(file) {
        Ok(file) => file,
        Err(wrong) => return Ok(Err(wrong)),
    };
    let mut args = vec!["diff"];
    args.extend(DIFF_FLAGS);
    args.extend([
        from.commit.as_str(),
        to.commit.as_str(),
        "--",
        file.as_str(),
    ]);
    let diff = git(Some(clone), &args).await?;
    let (from_version, to_version) = (&from.version, &to.version);
    if diff.trim().is_empty() {
        return Ok(Ok(format!(
            "{file} did not change from {from_version} to {to_version}."
        )));
    }
    let added = diff
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .count();
    let removed = diff
        .lines()
        .filter(|line| line.starts_with('-') && !line.starts_with("---"))
        .count();
    let state = if diff.contains("\nnew file mode") {
        "added"
    } else if diff.contains("\ndeleted file mode") {
        "deleted"
    } else {
        "changed"
    };
    let mut text = format!(
        "{file} from {from_version} to {to_version}: {state}, {} added, {} removed.",
        counted(added, "line"),
        counted(removed, "line")
    );
    if diff.chars().count() > LONG_DIFF_CHARS {
        let _ = write!(
            text,
            " The diff is too long for one answer. For the full diff, run in a terminal: git -C \
             \"{}\" diff {} {} -- {file}",
            clone.display(),
            from_version.tag(),
            to_version.tag()
        );
    }
    let _ = write!(text, "\n\n{diff}");
    Ok(Ok(text))
}
