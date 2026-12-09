#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        ".claude/skills/wiki-export/scripts/export.js must name WIKI_EXPORT_INPUT exactly \
         once, in the line `const {{ titles, exportPath }} = WIKI_EXPORT_INPUT;`."
    )]
    ScriptInputNotExactlyOnce,

    #[error(
        "The new export.xml lost {} pages of the committed one: {}. Check each page on the \
         wiki. If the wiki renamed or deleted it, tell the owner. Else export again.",
        .titles.len(),
        .titles.join(", ")
    )]
    LostWikiPages { titles: Vec<String> },

    #[error("Cannot start `git`: {source}.")]
    GitNotStarted { source: std::io::Error },

    #[error("`{command}` failed: {}", .stderr.trim())]
    GitFailed { command: String, stderr: String },
}
