use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
    #[error(
        "{} is not valid JSON of the import facts: {source}. Run `cargo xtask import` to \
         write it again, then run `cargo xtask refresh` again.",
        .path.display()
    )]
    BadFacts {
        path: PathBuf,
        source: serde_json::Error,
    },

    #[error(
        "{} is missing. Run the developer skill `wiki-export` \
         (.claude/skills/wiki-export/) to save it from the wiki, then run `cargo xtask \
         refresh` again.",
        .path.display()
    )]
    NoExport { path: PathBuf },

    #[error("`git {args}` failed: {detail}. Run refresh in a git clone of this repo.")]
    Git { args: String, detail: String },

    #[error("Cannot start `git`: {source}. Install git and check that it is on the PATH.")]
    GitNotStarted { source: std::io::Error },

    #[error(
        "{} line {line} is not valid JSON: {source}. Run `cargo xtask import` to write \
         the file again, then run `cargo xtask refresh` again.",
        .path.display()
    )]
    BadClassLine {
        path: PathBuf,
        line: usize,
        source: serde_json::Error,
    },

    #[error(
        "{} line {line} has no \"name\". Run `cargo xtask import` to write the file again, \
         then run `cargo xtask refresh` again.",
        .path.display()
    )]
    ClassWithoutName { path: PathBuf, line: usize },
}
