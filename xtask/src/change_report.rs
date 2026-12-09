use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::knowledge;
use crate::refresh_error::RefreshError;
use crate::{Error, Result};

#[derive(Debug)]
pub struct Snapshot {
    classes: BTreeSet<String>,
    pages: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ClassName {
    name: Option<String>,
}

impl Snapshot {
    pub fn read(repo: &Path) -> Result<Self> {
        Ok(Self {
            classes: class_names(&repo.join("src/api-docs/classes.jsonl"))?,
            pages: page_texts(&repo.join("src/wiki/pages"))?,
        })
    }
}

fn class_names(path: &Path) -> Result<BTreeSet<String>> {
    let text = fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    let mut names = BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        let class: ClassName =
            serde_json::from_str(line).map_err(|source| RefreshError::BadClassLine {
                path: path.to_owned(),
                line: index + 1,
                source,
            })?;
        let name = class.name.ok_or_else(|| RefreshError::ClassWithoutName {
            path: path.to_owned(),
            line: index + 1,
        })?;
        names.insert(name);
    }
    Ok(names)
}

fn page_texts(dir: &Path) -> Result<BTreeMap<String, String>> {
    let mut pages = BTreeMap::new();
    for (relative, file) in knowledge::markdown_files(dir)? {
        let text = fs::read_to_string(&file).map_err(|source| Error::Read {
            path: file.clone(),
            source,
        })?;
        pages.insert(relative, text);
    }
    Ok(pages)
}

pub struct ChangeReport {
    classes_added: Vec<String>,
    classes_removed: Vec<String>,
    pages_added: Vec<String>,
    pages_changed: Vec<String>,
    pages_removed: Vec<String>,
}

impl ChangeReport {
    pub fn between(before: &Snapshot, after: &Snapshot) -> Self {
        let names = |from: &BTreeSet<String>, without: &BTreeSet<String>| {
            from.difference(without).cloned().collect()
        };
        let page_keys = |from: &BTreeMap<String, String>, without: &BTreeMap<String, String>| {
            from.keys()
                .filter(|path| !without.contains_key(*path))
                .cloned()
                .collect()
        };
        let pages_changed = after
            .pages
            .iter()
            .filter(|(path, text)| before.pages.get(*path).is_some_and(|old| old != *text))
            .map(|(path, _)| path.clone())
            .collect();
        Self {
            classes_added: names(&after.classes, &before.classes),
            classes_removed: names(&before.classes, &after.classes),
            pages_added: page_keys(&after.pages, &before.pages),
            pages_changed,
            pages_removed: page_keys(&before.pages, &after.pages),
        }
    }

    fn lists(&self) -> [(&'static str, &[String]); 5] {
        [
            ("Classes added", &self.classes_added),
            ("Classes removed", &self.classes_removed),
            ("Pages added", &self.pages_added),
            ("Pages changed", &self.pages_changed),
            ("Pages removed", &self.pages_removed),
        ]
    }
}

impl fmt::Display for ChangeReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lists = self.lists();
        if lists.iter().all(|(_, items)| items.is_empty()) {
            return writeln!(f, "No class and no page changed.");
        }
        for (label, items) in lists {
            if !items.is_empty() {
                writeln!(f, "{label} ({}): {}", items.len(), items.join(", "))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "change_report_tests.rs"]
mod tests;
