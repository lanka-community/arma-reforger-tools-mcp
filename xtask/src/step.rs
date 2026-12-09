use std::fmt;
use std::process::Command;

use crate::import::repo_root;
use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Ci,
    Refresh,
    ToolChoice,
}

impl Task {
    fn command(self) -> &'static str {
        match self {
            Self::Ci => "ci",
            Self::Refresh => "refresh",
            Self::ToolChoice => "tool-choice",
        }
    }
}

impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.command())
    }
}

pub fn run(task: Task, step: &'static str) -> Result<()> {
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

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;
    use crate::cmd::Cmd;

    #[test]
    fn each_task_names_a_cargo_xtask_command() {
        let cmd = Cmd::command();
        for task in [Task::Ci, Task::Refresh, Task::ToolChoice] {
            assert!(
                cmd.find_subcommand(task.command()).is_some(),
                "`cargo xtask {task}` is not a command"
            );
        }
    }
}
