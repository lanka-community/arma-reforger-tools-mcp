use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use super::Result;
use super::git::git;
use super::versions::Tagged;

const CLOSEST: usize = 5;

pub(super) type Lookup<T> = core::result::Result<T, UnknownFile>;

#[derive(Debug)]
pub(super) struct UnknownFile {
    wanted: String,
    closest: Vec<String>,
}

pub(super) struct FileList {
    paths: BTreeSet<String>,
}

impl FileList {
    pub(super) async fn read(clone: &Path, versions: &[&Tagged]) -> Result<Self> {
        let mut paths = BTreeSet::new();
        for tagged in versions {
            let listing = git(
                Some(clone),
                &["ls-tree", "-r", "--name-only", "-z", tagged.commit.as_str()],
            )
            .await?;
            paths.extend(
                listing
                    .split('\0')
                    .filter(|path| !path.is_empty())
                    .map(str::to_owned),
            );
        }
        Ok(Self { paths })
    }

    pub(super) fn path(&self, wanted: &str) -> Lookup<String> {
        self.real_path(wanted).ok_or_else(|| self.unknown(wanted))
    }

    pub(super) fn real_path(&self, wanted: &str) -> Option<String> {
        let wanted = normal_path(wanted);
        if self.paths.contains(&wanted) {
            return Some(wanted);
        }
        let lower = wanted.to_lowercase();
        if let Some(path) = self.paths.iter().find(|path| path.to_lowercase() == lower) {
            return Some(path.clone());
        }
        let name = lower.strip_suffix(".c").unwrap_or(&lower);
        let mut same_name = self.paths.iter().filter(|path| {
            let file_name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
            file_name.strip_suffix(".c") == Some(name)
        });
        match (same_name.next(), same_name.next()) {
            (Some(path), None) => Some(path.clone()),
            _ => None,
        }
    }

    fn unknown(&self, wanted: &str) -> UnknownFile {
        let lower = normal_path(wanted).to_lowercase();
        let mut scored: Vec<(f64, &String)> = self
            .paths
            .iter()
            .map(|path| {
                (
                    strsim::normalized_levenshtein(&lower, &path.to_lowercase()),
                    path,
                )
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        UnknownFile {
            wanted: wanted.to_owned(),
            closest: scored
                .into_iter()
                .take(CLOSEST)
                .map(|(_, path)| path.clone())
                .collect(),
        }
    }
}

pub(super) fn normal_path(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned()
}

impl fmt::Display for UnknownFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "No game version in the clone has the script \"{}\". The closest real paths are:",
            self.wanted
        )?;
        for path in &self.closest {
            write!(f, "\n- {path}")?;
        }
        Ok(())
    }
}
