use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use super::bridge::Bridge;
use super::error::{NoProject, Unusable, unusable_list};
use super::project::{Listed, Project, listed_mods, read_project};
use super::project_list::{list_file_path, same_gproj};
use super::{Error, Result};
use crate::host_path::host_path;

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

    Both,

    NotGproj {
        path: PathBuf,
    },

    NoGproj {
        path: PathBuf,
    },

    ManyGproj {
        files: Vec<PathBuf>,
    },

    BadGproj {
        unusable: Unusable,
    },
}

pub(super) enum Choice {
    Listed(Project),

    Unlisted(Project),

    NoMods { unusable: Vec<Unusable> },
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

pub(super) fn choose(
    bridge: &Bridge,
    wanted: Option<&str>,
    gproj: Option<&str>,
) -> Result<Lookup<Choice>> {
    match (given(wanted), given(gproj)) {
        (Some(_), Some(_)) => Ok(Err(WrongMod::Both)),
        (_, Some(gproj)) => by_gproj(bridge, gproj),
        (wanted, None) => choose_mod(bridge, wanted),
    }
}

fn given(input: Option<&str>) -> Option<&str> {
    input.map(str::trim).filter(|input| !input.is_empty())
}

fn by_gproj(bridge: &Bridge, raw: &str) -> Result<Lookup<Choice>> {
    let (file, file_path) = match gproj_file(raw) {
        Ok(found) => found,
        Err(wrong) => return Ok(Err(wrong)),
    };
    let project = match read_project(file_path.clone(), &file) {
        Ok(Some(project)) => project,
        Ok(None) => return Ok(Err(WrongMod::NoGproj { path: file })),
        Err(unusable) => return Ok(Err(WrongMod::BadGproj { unusable })),
    };
    let listed = mods(bridge)?
        .projects
        .into_iter()
        .find(|listed| same_gproj(&listed.gproj, &file_path));
    Ok(Ok(match listed {
        Some(listed) => Choice::Listed(listed),
        None => Choice::Unlisted(project),
    }))
}

fn gproj_file(raw: &str) -> Lookup<(PathBuf, String)> {
    let path = host_path(raw);
    if !path.is_dir() {
        if is_gproj(&path) {
            return Ok((path, list_file_path(raw)));
        }
        return Err(WrongMod::NotGproj { path });
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&path)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|file| file.is_file() && is_gproj(file))
        .collect();
    files.sort();
    match files.as_slice() {
        [file] => {
            let name = file
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let folder = list_file_path(raw);
            Ok((
                file.clone(),
                format!("{}/{name}", folder.trim_end_matches('/')),
            ))
        }
        [] => Err(WrongMod::NotGproj { path }),
        _ => Err(WrongMod::ManyGproj { files }),
    }
}

fn is_gproj(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gproj"))
}

fn choose_mod(bridge: &Bridge, wanted: Option<&str>) -> Result<Lookup<Choice>> {
    let mut mods = mods(bridge)?;
    let Some(wanted) = wanted.map(str::trim).filter(|wanted| !wanted.is_empty()) else {
        return Ok(match mods.projects.len() {
            0 => Ok(Choice::NoMods {
                unusable: mods.unusable,
            }),
            1 => Ok(Choice::Listed(mods.projects.swap_remove(0))),
            _ => Err(WrongMod::Choose {
                names: names(&mods.projects),
            }),
        });
    };
    Ok(named(mods, wanted, ModTool::Launch).map(Choice::Listed))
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
            Self::Both => f.write_str(
                "workbench_launch takes `mod` or `gproj`, not both. Give `mod` for a mod in the \
                 project list of Workbench, or `gproj` for the path of a .gproj file. Then call \
                 workbench_launch again.",
            ),
            Self::NotGproj { path } => write!(
                f,
                "`gproj` must be the path of a mod folder or of its .gproj file, the project \
                 file of the mod, for example D:\\Mods\\TrainingRange\\addon.gproj. {} is not a \
                 .gproj file and not a folder with one. Call workbench_launch again with the \
                 path of the mod folder or of the .gproj file in it.",
                path.display()
            ),
            Self::ManyGproj { files } => write!(
                f,
                "The folder has more than one .gproj file: {}. Call workbench_launch again with \
                 `gproj` set to the path of one of them.",
                files
                    .iter()
                    .map(|file| file.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::NoGproj { path } => write!(
                f,
                "There is no file {}. Check the path of the .gproj file in the mod folder. A \
                 path works in Windows form (D:\\Mods\\TrainingRange\\addon.gproj) and in WSL \
                 form (/mnt/d/Mods/TrainingRange/addon.gproj). Then call workbench_launch again.",
                path.display()
            ),
            Self::BadGproj { unusable } => write!(
                f,
                "workbench_launch cannot open {unusable}. Fix the .gproj file: it needs an ID \
                 line and a GUID line. Then call workbench_launch again."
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
