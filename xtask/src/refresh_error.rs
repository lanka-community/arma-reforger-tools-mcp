use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum RefreshError {
    BadFacts {
        path: PathBuf,
        source: serde_json::Error,
    },

    NoExport {
        path: PathBuf,
    },
    Git {
        args: String,
        detail: String,
    },
    GitNotStarted {
        source: std::io::Error,
    },

    BadClassLine {
        path: PathBuf,
        line: usize,
        source: serde_json::Error,
    },
    ClassWithoutName {
        path: PathBuf,
        line: usize,
    },
}

impl fmt::Display for RefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadFacts { path, source } => write!(
                f,
                "{} is not valid JSON of the import facts: {source}. Run `cargo xtask import` to \
                 write it again, then run `cargo xtask refresh` again.",
                path.display()
            ),
            Self::NoExport { path } => write!(
                f,
                "{} is missing. Run the developer skill `wiki-export` \
                 (.claude/skills/wiki-export/) to save it from the wiki, then run `cargo xtask \
                 refresh` again.",
                path.display()
            ),
            Self::Git { args, detail } => write!(
                f,
                "`git {args}` failed: {detail}. Run refresh in a git clone of this repo."
            ),
            Self::GitNotStarted { source } => write!(
                f,
                "Cannot start `git`: {source}. Install git and check that it is on the PATH."
            ),
            Self::BadClassLine { path, line, source } => write!(
                f,
                "{} line {line} is not valid JSON: {source}. Run `cargo xtask import` to write \
                 the file again, then run `cargo xtask refresh` again.",
                path.display()
            ),
            Self::ClassWithoutName { path, line } => write!(
                f,
                "{} line {line} has no \"name\". Run `cargo xtask import` to write the file again, \
                 then run `cargo xtask refresh` again.",
                path.display()
            ),
        }
    }
}

impl std::error::Error for RefreshError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BadFacts { source, .. } | Self::BadClassLine { source, .. } => Some(source),
            Self::GitNotStarted { source } => Some(source),
            Self::NoExport { .. } | Self::Git { .. } | Self::ClassWithoutName { .. } => None,
        }
    }
}
