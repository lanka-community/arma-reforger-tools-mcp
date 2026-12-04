use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use super::error::NoCleanup;
use super::install::handler_folder;
use super::{Error, Result};

pub(super) fn cleanup(project: &Path) -> Result<bool> {
    let folder = handler_folder(project);
    match fs::remove_dir_all(&folder) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(NoCleanup::Failed { path: folder, err }.into()),
    }
    for parent in folder
        .ancestors()
        .skip(1)
        .take_while(|parent| *parent != project)
    {
        let failed = |err| -> Error {
            NoCleanup::Failed {
                path: parent.to_owned(),
                err,
            }
            .into()
        };
        if fs::read_dir(parent).map_err(failed)?.next().is_some() {
            break;
        }
        fs::remove_dir(parent).map_err(failed)?;
    }
    Ok(true)
}
