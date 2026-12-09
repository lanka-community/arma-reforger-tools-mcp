use crate::Result;
use crate::step::{self, Task};

const STEPS: &[&str] = &[
    "cargo fmt --check",
    "ast-grep test -c lint/ast-grep/sgconfig.yml --skip-snapshot-tests",
    "ast-grep scan -c lint/ast-grep/sgconfig.yml build.rs src tests xtask",
    "cargo clippy --workspace --all-targets -- -D warnings",
    "cargo nextest run --workspace --profile ci",
    "cargo deny --workspace check",
];

pub fn run() -> Result<()> {
    for &step in STEPS {
        eprintln!("\n=== ci: {step}");
        step::run(Task::Ci, step)?;
    }
    eprintln!("\nci: all {} steps passed.", STEPS.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_the_same_checks_as_the_list_in_the_readme() {
        let readme = include_str!("../../README.md");
        let after_intro = readme
            .split_once("runs these checks in this order")
            .expect("README.md has the sentence before the check list")
            .1;
        let block = after_intro
            .split_once("```sh\n")
            .and_then(|(_, rest)| rest.split_once("```"))
            .expect("README.md has an sh block after that sentence")
            .0;

        let readme_steps: Vec<&str> = block.lines().collect();

        assert_eq!(readme_steps, STEPS);
    }
}
