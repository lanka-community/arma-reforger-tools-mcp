use std::process::Command;

use crate::import::repo_root;
use crate::{Error, Result};

pub fn run(task: &'static str, step: &'static str) -> Result<()> {
    let mut words = step.split_whitespace();
    let Some(program) = words.next() else {
        return Ok(());
    };
    let status = Command::new(program)
        .args(words)
        .current_dir(repo_root())
        .status()
        .map_err(|source| Error::StepNotStarted { task, step, source })?;
    if !status.success() {
        return Err(Error::StepFailed { task, step, status });
    }
    Ok(())
}
