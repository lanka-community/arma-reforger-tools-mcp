use std::fmt;

use super::bridge::Bridge;
use super::error::{NoProject, Unusable, unusable_list};
use super::project::{Listed, Project, listed_mods};
use super::{Error, Result};

pub(super) type Lookup<T> = core::result::Result<T, WrongMod>;

#[derive(Debug)]
pub(super) enum WrongMod {
    Unknown {
        tool: ModTool,
        wanted: String,
        names: Vec<String>,
        unusable: Vec<Unusable>,
    },

    Choose {
        names: Vec<String>,
    },

    Required {
        names: Vec<String>,
        unusable: Vec<Unusable>,
    },
}

#[derive(Debug, Clone, Copy)]
pub(super) enum ModTool {
    Launch,
    Cleanup,
}

pub(super) fn find_mod(bridge: &Bridge, wanted: &str) -> Result<Lookup<Project>> {
    let mods = mods(bridge)?;
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return Ok(Err(WrongMod::Required {
            names: names(&mods.projects),
            unusable: mods.unusable,
        }));
    }
    Ok(named(mods, wanted, ModTool::Cleanup))
}

pub(super) fn choose_mod(bridge: &Bridge, wanted: Option<&str>) -> Result<Lookup<Option<Project>>> {
    let mods = mods(bridge)?;
    let Some(wanted) = wanted.map(str::trim).filter(|wanted| !wanted.is_empty()) else {
        return Ok(match mods.projects.len() {
            0 => Ok(None),
            1 => Ok(mods.projects.into_iter().next()),
            _ => Err(WrongMod::Choose {
                names: names(&mods.projects),
            }),
        });
    };
    Ok(named(mods, wanted, ModTool::Launch).map(Some))
}

impl fmt::Display for WrongMod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown {
                wanted,
                names,
                unusable,
                ..
            } if names.is_empty() => write!(
                f,
                "The project list of Workbench has no mod \"{wanted}\": it has no mods.{} Call \
                 workbench_launch without a mod to open the Workbench launcher, and create the \
                 mod there.",
                unusable_list(unusable)
            ),
            Self::Unknown {
                tool,
                wanted,
                names,
                unusable,
            } => write!(
                f,
                "The project list of Workbench has no mod \"{wanted}\". Its mods: {}.{} Call \
                 {tool} again with one of them.",
                names.join(", "),
                unusable_list(unusable)
            ),
            Self::Choose { names } => write!(
                f,
                "The project list of Workbench has more than one mod: {}. Call workbench_launch \
                 again with `mod` set to one of them.",
                names.join(", ")
            ),
            Self::Required { names, unusable } if names.is_empty() => write!(
                f,
                "workbench_cleanup needs `mod`: the mod to clean up. The project list of \
                 Workbench has no mods, so no mod has a Handler script to delete.{} If the mod \
                 is not in the list, call workbench_launch without a mod to open the Workbench \
                 launcher, and ask the user to add the mod there (Add Existing). Then call \
                 workbench_cleanup again with `mod` set to it.",
                unusable_list(unusable)
            ),
            Self::Required { names, .. } => write!(
                f,
                "workbench_cleanup needs `mod`: the mod to clean up. The project list of \
                 Workbench has these mods: {}. Call workbench_cleanup again with `mod` set to \
                 one of them.",
                names.join(", ")
            ),
        }
    }
}

impl fmt::Display for ModTool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Launch => "workbench_launch",
            Self::Cleanup => "workbench_cleanup",
        })
    }
}

fn mods(bridge: &Bridge) -> Result<Listed> {
    let documents = match bridge.settings().documents() {
        Ok(documents) => documents,
        Err(Error::DocumentsNotFound) => return Ok(Listed::default()),
        Err(error) => return Err(error),
    };
    match listed_mods(&documents) {
        Err(Error::NoProject {
            reason: NoProject::NoList { .. },
        }) => Ok(Listed::default()),
        listed => listed,
    }
}

fn named(mods: Listed, wanted: &str, tool: ModTool) -> Lookup<Project> {
    let names = names(&mods.projects);
    let is_wanted = |project: &Project| {
        project.id.eq_ignore_ascii_case(wanted)
            || project
                .folder
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
    };
    let Listed { projects, unusable } = mods;
    projects
        .into_iter()
        .find(is_wanted)
        .ok_or_else(|| WrongMod::Unknown {
            tool,
            wanted: wanted.to_owned(),
            names,
            unusable,
        })
}

fn names(mods: &[Project]) -> Vec<String> {
    mods.iter().map(|project| project.id.clone()).collect()
}
