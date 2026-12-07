use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::Result;
use super::error::{NoProject, Unusable};
use crate::host_path::host_path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Project {
    pub(super) gproj: String,

    pub(super) folder: PathBuf,
    pub(super) id: String,
    pub(super) guid: String,
    pub(super) dependencies: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct Listed {
    pub(super) projects: Vec<Project>,
    pub(super) unusable: Vec<Unusable>,
}

pub(super) fn open_project(documents: &Path, loaded: &[String]) -> Result<Project> {
    let listed = listed_projects(documents)?;
    let mut candidates: Vec<Project> = listed
        .projects
        .into_iter()
        .filter(|project| loaded.contains(&project.id) && !is_packed(&project.folder))
        .collect();
    let needed: Vec<String> = candidates
        .iter()
        .flat_map(|project| project.dependencies.iter().cloned())
        .collect();
    candidates.retain(|project| !needed.contains(&project.guid));
    match candidates.len() {
        0 => Err(NoProject::NotListed {
            loaded: loaded.to_vec(),
            unusable: listed.unusable,
        }
        .into()),
        1 => Ok(candidates.swap_remove(0)),
        _ => Err(NoProject::Many {
            folders: candidates
                .into_iter()
                .map(|project| project.folder)
                .collect(),
        }
        .into()),
    }
}

pub(super) fn listed_mods(documents: &Path) -> Result<Listed> {
    let mut listed = listed_projects(documents)?;
    listed
        .projects
        .retain(|project| !is_packed(&project.folder));
    Ok(listed)
}

fn listed_projects(documents: &Path) -> Result<Listed> {
    let profile = documents.join("profile");
    let lists: Vec<PathBuf> = fs::read_dir(&profile)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with(".projectList")
                        && Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("conf"))
                })
        })
        .collect();
    if lists.is_empty() {
        return Err(NoProject::NoList {
            folder: documents.to_owned(),
        }
        .into());
    }
    let mut listed = Listed::default();
    for list in lists {
        let text = match fs::read_to_string(&list) {
            Ok(text) => text,
            Err(err) => {
                listed.add_unusable(Unusable::Unreadable { path: list, err });
                continue;
            }
        };
        for file_path in quoted_values(&text, "FilePath") {
            let gproj = host_path(&file_path);
            match read_project(file_path, &gproj) {
                Ok(Some(project)) => {
                    if !listed.projects.contains(&project) {
                        listed.projects.push(project);
                    }
                }
                Ok(None) => {}
                Err(unusable) => listed.add_unusable(unusable),
            }
        }
    }
    Ok(listed)
}

impl Listed {
    fn add_unusable(&mut self, unusable: Unusable) {
        if !self
            .unusable
            .iter()
            .any(|known| known.path() == unusable.path())
        {
            self.unusable.push(unusable);
        }
    }
}

pub(super) fn read_project(
    file_path: String,
    gproj: &Path,
) -> core::result::Result<Option<Project>, Unusable> {
    let text = match fs::read_to_string(gproj) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(Unusable::Unreadable {
                path: gproj.to_owned(),
                err,
            });
        }
    };
    let Some(folder) = gproj.parent() else {
        return Ok(None);
    };
    let Some(id) = quoted_values(&text, "ID").next() else {
        return Err(Unusable::NoId {
            path: gproj.to_owned(),
        });
    };
    let Some(guid) = quoted_values(&text, "GUID").next() else {
        return Err(Unusable::NoGuid {
            path: gproj.to_owned(),
        });
    };
    Ok(Some(Project {
        gproj: file_path,
        folder: folder.to_owned(),
        id,
        guid,
        dependencies: dependencies(&text),
    }))
}

fn is_packed(folder: &Path) -> bool {
    fs::read_dir(folder).into_iter().flatten().any(|entry| {
        entry.is_ok_and(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pak"))
        })
    })
}

fn quoted_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let value = line
            .trim()
            .strip_prefix(key)?
            .strip_prefix(char::is_whitespace)?;
        Some(
            value
                .trim()
                .strip_prefix('"')?
                .strip_suffix('"')?
                .to_owned(),
        )
    })
}

fn dependencies(text: &str) -> Vec<String> {
    let mut lines = text.lines().map(str::trim);
    if !lines.any(|line| line.starts_with("Dependencies") && line.ends_with('{')) {
        return Vec::new();
    }
    lines
        .take_while(|line| *line != "}")
        .filter_map(|line| Some(line.strip_prefix('"')?.strip_suffix('"')?.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_project_list_that_workbench_wrote() {
        let workbench_1_6_list_with_one_project = "WBProjectList {\n Projects {\n  WBProjectListItem {\n   FilePath \"D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj\"\n  }\n }\n}";

        assert_eq!(
            quoted_values(workbench_1_6_list_with_one_project, "FilePath").collect::<Vec<_>>(),
            ["D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj"]
        );
    }
}
