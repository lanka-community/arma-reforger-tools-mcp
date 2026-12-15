use std::fmt;
use std::path::Path;

use super::Result;
use super::git::git;

const NEAREST_ON_EACH_SIDE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version {
    numbers: Vec<u32>,
    text: String,
}

impl Version {
    pub(super) fn parse(raw: &str) -> Option<Self> {
        let text = raw.trim().trim_start_matches(['v', 'V']);
        let numbers = text
            .split('.')
            .map(|part| part.parse::<u32>().ok())
            .collect::<Option<Vec<u32>>>()?;
        Some(Self {
            numbers,
            text: text.to_owned(),
        })
    }

    pub(super) fn tag(&self) -> String {
        format!("v{}", self.text)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Tagged {
    pub(super) version: Version,
    pub(super) commit: String,
}

#[derive(Debug)]
pub(super) struct Versions {
    oldest_first: Vec<Tagged>,
}

#[derive(Debug)]
pub(super) enum WrongVersion {
    Unknown {
        wanted: String,
        nearest: Vec<String>,
    },
    NotAVersion {
        wanted: String,
        newest: Vec<String>,
    },
    InstalledNotInClone {
        installed: String,
        newest: String,
    },
}

impl Versions {
    pub(super) async fn read(clone: &Path) -> Result<Self> {
        let refs = git(
            Some(clone),
            &[
                "for-each-ref",
                "--format=%(refname:strip=2)%00%(objectname)%00%(*objectname)",
                "refs/tags",
            ],
        )
        .await?;
        Ok(Self::from_refs(&refs))
    }

    fn from_refs(refs: &str) -> Self {
        let mut oldest_first: Vec<Tagged> = refs
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\0');
                let name = fields.next()?;
                let object = fields.next()?;
                let peeled = fields.next().unwrap_or_default();
                let version = Version::parse(name.strip_prefix('v')?)?;
                let commit = if peeled.is_empty() { object } else { peeled };
                Some(Tagged {
                    version,
                    commit: commit.to_owned(),
                })
            })
            .collect();
        oldest_first.sort_by(|a, b| a.version.cmp(&b.version));
        Self { oldest_first }
    }

    pub(super) fn count(&self) -> usize {
        self.oldest_first.len()
    }

    pub(super) fn newest(&self) -> Option<&Tagged> {
        self.oldest_first.last()
    }

    pub(super) fn oldest_first(&self) -> &[Tagged] {
        &self.oldest_first
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.oldest_first
            .iter()
            .map(|tagged| tagged.version.to_string())
            .collect()
    }

    pub(super) fn before(&self, version: &Version) -> Option<&Tagged> {
        self.oldest_first
            .iter()
            .rev()
            .find(|tagged| tagged.version < *version)
    }

    pub(super) fn of_commit(&self, commit: &str) -> Option<&Tagged> {
        self.oldest_first
            .iter()
            .find(|tagged| tagged.commit == commit)
    }

    pub(super) fn find_installed(
        &self,
        installed: &Version,
        newest: &Tagged,
    ) -> core::result::Result<&Tagged, WrongVersion> {
        self.with_numbers_of(installed)
            .ok_or_else(|| WrongVersion::InstalledNotInClone {
                installed: installed.to_string(),
                newest: newest.version.to_string(),
            })
    }

    fn with_numbers_of(&self, wanted: &Version) -> Option<&Tagged> {
        self.oldest_first
            .iter()
            .find(|tagged| tagged.version.numbers == wanted.numbers)
    }

    pub(super) fn find(&self, raw: &str) -> core::result::Result<&Tagged, WrongVersion> {
        let Some(wanted) = Version::parse(raw) else {
            return Err(WrongVersion::NotAVersion {
                wanted: raw.to_owned(),
                newest: self
                    .oldest_first
                    .iter()
                    .rev()
                    .take(NEAREST_ON_EACH_SIDE * 2)
                    .map(|tagged| tagged.version.to_string())
                    .collect(),
            });
        };
        if let Some(found) = self.with_numbers_of(&wanted) {
            return Ok(found);
        }
        let split = self
            .oldest_first
            .partition_point(|tagged| tagged.version.numbers < wanted.numbers);
        let start = split.saturating_sub(NEAREST_ON_EACH_SIDE);
        let end = split
            .saturating_add(NEAREST_ON_EACH_SIDE)
            .min(self.oldest_first.len());
        Err(WrongVersion::Unknown {
            wanted: wanted.to_string(),
            nearest: self
                .oldest_first
                .get(start..end)
                .unwrap_or_default()
                .iter()
                .map(|tagged| tagged.version.to_string())
                .collect(),
        })
    }
}

impl fmt::Display for WrongVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { wanted, nearest } => write!(
                f,
                "The clone has no version {wanted}. The nearest versions are: {}. If \
                 {wanted} is a new game version, call `script_sync` to fetch the new \
                 versions, then call again.",
                nearest.join(", ")
            ),
            Self::NotAVersion { wanted, newest } => write!(
                f,
                "\"{wanted}\" is not a game version. Give the four numbers of a version, for \
                 example \"{}\". The newest versions are: {}.",
                newest.first().map_or("1.9.0.37", String::as_str),
                newest.join(", ")
            ),
            Self::InstalledNotInClone { installed, newest } => write!(
                f,
                "The installed game has version {installed}, and the clone does not have it yet. \
                 Call `script_sync` to fetch the new versions, then call again. When the clone \
                 still does not have it, give `to`, for example \"{newest}\", the newest version \
                 in the clone."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFS: &str = "v1.9.0.37\0aaa\0c937\n\
                        v1.6.0.54\0c654\0\n\
                        v1.10.0.5\0bbb\0c1005\n\
                        v1.8.0.13\0ccc\0c813\n\
                        notes\0ddd\0\n";

    #[test]
    fn orders_versions_by_their_numbers_and_skips_other_tags() {
        let versions = Versions::from_refs(REFS);

        assert_eq!(
            versions.names(),
            ["1.6.0.54", "1.8.0.13", "1.9.0.37", "1.10.0.5"]
        );
        assert_eq!(versions.newest().unwrap().commit, "c1005");
        assert_eq!(versions.find("1.6.0.54").unwrap().commit, "c654");
    }

    #[test]
    fn finds_a_version_with_or_without_the_v_of_the_tag() {
        let versions = Versions::from_refs(REFS);

        assert_eq!(versions.find("v1.8.0.13").unwrap().commit, "c813");
        assert_eq!(versions.find(" 1.8.0.13 ").unwrap().commit, "c813");
    }

    #[test]
    fn names_the_two_versions_on_each_side_of_an_unknown_version() {
        let versions = Versions::from_refs(REFS);

        let wrong = versions.find("1.9.0.40").unwrap_err().to_string();

        assert!(
            wrong.starts_with(
                "The clone has no version 1.9.0.40. The nearest versions are: 1.8.0.13, \
                 1.9.0.37, 1.10.0.5."
            ),
            "{wrong}"
        );
    }

    #[test]
    fn gives_an_example_when_the_input_is_not_a_version() {
        let versions = Versions::from_refs(REFS);

        let wrong = versions.find("latest").unwrap_err().to_string();

        assert!(
            wrong.starts_with("\"latest\" is not a game version."),
            "{wrong}"
        );
        assert!(wrong.contains("1.10.0.5, 1.9.0.37"), "{wrong}");
    }
}
