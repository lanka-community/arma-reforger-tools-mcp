use std::fmt;

#[derive(Debug)]
pub enum Error {
    ScriptInputNotExactlyOnce,
    LostWikiPages { titles: Vec<String> },
    GitNotStarted { source: std::io::Error },
    GitFailed { command: String, stderr: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScriptInputNotExactlyOnce => write!(
                f,
                ".claude/skills/wiki-export/scripts/export.js must name WIKI_EXPORT_INPUT exactly \
                 once, in the line `const {{ titles, exportPath }} = WIKI_EXPORT_INPUT;`."
            ),
            Self::LostWikiPages { titles } => write!(
                f,
                "The new export.xml lost {} pages of the committed one: {}. Check each page on the \
                 wiki. If the wiki renamed or deleted it, tell the owner. Else export again.",
                titles.len(),
                titles.join(", ")
            ),
            Self::GitNotStarted { source } => write!(f, "Cannot start `git`: {source}."),
            Self::GitFailed { command, stderr } => {
                write!(f, "`{command}` failed: {}", stderr.trim())
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GitNotStarted { source } => Some(source),
            Self::ScriptInputNotExactlyOnce
            | Self::LostWikiPages { .. }
            | Self::GitFailed { .. } => None,
        }
    }
}
