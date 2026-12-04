//! Errors of the developer commands.

use std::fmt;
use std::path::PathBuf;
use std::process::ExitStatus;

use crate::{call_tool, net_api, port_status, wikitext};

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The setting that names the Workbench docs folder is missing.
    DocsPathNotSet,

    /// The wiki export has no page in the Arma Reforger namespace.
    NoWikiPages {
        path: PathBuf,
    },

    /// The Workbench docs list no engine page.
    NoEnginePages {
        path: PathBuf,
    },

    /// Two pages get the same file path.
    SamePath {
        path: String,
        first: String,
        second: String,
    },

    /// A CSS selector in the Doxygen readers is not valid.
    BadSelector(&'static str),

    /// A check of `cargo xtask ci` failed.
    CiStepFailed {
        step: &'static str,
        status: ExitStatus,
    },
    /// A program of `cargo xtask ci` cannot start, for example because it is not installed.
    CiStepNotStarted {
        step: &'static str,
        source: std::io::Error,
    },

    /// A line of tests/tool-choice/cases.jsonl is not a valid Tool-choice test.
    BadCase {
        line: usize,
        source: serde_json::Error,
    },
    /// The `claude` program cannot start.
    ClaudeNotStarted {
        source: std::io::Error,
    },
    /// A thread that ran Claude Code stopped with a panic.
    ClaudeRunStopped,
    /// No Tool-choice test accepts the Tool of `--tool`.
    NoToolChoiceCase {
        tool: String,
    },
    /// Too few Tool-choice tests passed.
    ToolChoiceBelowFloor {
        passed: usize,
        total: usize,
    },

    AstGrepNotStarted {
        source: std::io::Error,
    },
    AstGrepFailed {
        stderr: String,
    },
    MoreComments {
        raised: Vec<String>,
    },
    CommentRatchetNotLowered {
        lowered: Vec<String>,
    },
    BadRatchetLine {
        line: usize,
    },

    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    // -- Modules
    CallTool(call_tool::Error),
    NetApi(net_api::Error),
    PortStatus(port_status::Error),
    Wikitext {
        title: String,
        source: wikitext::Error,
    },

    // -- Externals
    Xml {
        path: PathBuf,
        source: quick_xml::Error,
    },
    XmlEntity {
        path: PathBuf,
        source: quick_xml::escape::EscapeError,
    },
    Json(serde_json::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocsPathNotSet => write!(
                f,
                "Set REFORGER_WORKBENCH_DOCS to the docs folder of Arma Reforger Tools, for example \
                 \"/mnt/d/Games/steamapps/common/Arma Reforger Tools/Workbench/docs\"."
            ),
            Self::NoWikiPages { path } => write!(
                f,
                "{} has no Arma Reforger page. Save it again from the wiki's Special:Export page \
                 (run `cargo xtask import --export-list` for the steps).",
                path.display()
            ),
            Self::NoEnginePages { path } => write!(
                f,
                "{} lists no engine page. Check that REFORGER_WORKBENCH_DOCS names the Workbench docs folder.",
                path.display()
            ),
            Self::SamePath {
                path,
                first,
                second,
            } => write!(
                f,
                "\"{first}\" and \"{second}\" both go to {path}. Change `page_path` in xtask/src/knowledge.rs."
            ),
            Self::BadSelector(css) => write!(
                f,
                "The CSS selector `{css}` in xtask/src/doxygen is not valid."
            ),
            Self::CiStepFailed { step, status } => write!(
                f,
                "ci failed at `{step}`: {status}. Fix it, then run `cargo xtask ci` again."
            ),
            Self::CiStepNotStarted { step, source } => write!(
                f,
                "ci cannot start `{step}`: {source}. Install the program (see the \"Development\" \
                 section of README.md)."
            ),
            Self::BadCase { line, source } => write!(
                f,
                "tests/tool-choice/cases.jsonl line {line}: {source}. A line needs \"question\" and \
                 \"tools\", and can have \"args\"."
            ),
            Self::ClaudeNotStarted { source } => write!(
                f,
                "Cannot start `claude`: {source}. Install Claude Code and log in."
            ),
            Self::ClaudeRunStopped => write!(f, "A Claude Code run stopped with a panic."),
            Self::NoToolChoiceCase { tool } => write!(
                f,
                "No test in tests/tool-choice/cases.jsonl accepts the Tool {tool}. Check the Tool \
                 name, or add at least 2 tests for it (docs/agents/mcp.md)."
            ),
            Self::ToolChoiceBelowFloor { passed, total } => write!(
                f,
                "Only {passed} of {total} Tool-choice tests passed; at least 90 % must pass. Read \
                 the FAIL lines, then fix the Tool description, the input text, or the Server guide."
            ),
            Self::AstGrepNotStarted { source } => write!(
                f,
                "Cannot start `ast-grep`: {source}. Install it with `cargo install --locked ast-grep`."
            ),
            Self::AstGrepFailed { stderr } => write!(f, "ast-grep failed: {stderr}"),
            Self::MoreComments { raised } => write!(
                f,
                "New code comments:\n  {}\nThis repo has no code comments (docs/agents/rust.md, \
                 Comments). Say it in a name, a type, an error text, or a test name. Write a \
                 decision in an ADR in docs/adr/. Put text that a derive macro reads in an \
                 attribute, for example `#[schemars(description = \"...\")]`.",
                raised.join("\n  ")
            ),
            Self::CommentRatchetNotLowered { lowered } => write!(
                f,
                "Fewer code comments than lint/comment-ratchet.txt allows:\n  {}\nRun `cargo \
                 xtask comments --update` and commit lint/comment-ratchet.txt.",
                lowered.join("\n  ")
            ),
            Self::BadRatchetLine { line } => write!(
                f,
                "lint/comment-ratchet.txt line {line} is not `<file> <count>`. Run `cargo xtask \
                 comments --update` to write it again."
            ),
            Self::Read { path, source } => write!(f, "Cannot read {}: {source}", path.display()),
            Self::Write { path, source } => write!(f, "Cannot write {}: {source}", path.display()),
            Self::CallTool(err) => write!(f, "{err}"),
            Self::NetApi(err) => write!(f, "{err}"),
            Self::PortStatus(err) => write!(f, "{err}"),
            Self::Wikitext { title, source } => write!(f, "Page \"{title}\": {source}"),
            Self::Xml { path, source } => {
                write!(f, "{} is not valid XML: {source}", path.display())
            }
            Self::XmlEntity { path, source } => {
                write!(f, "{} has a bad XML entity: {source}", path.display())
            }
            Self::Json(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. }
            | Self::Write { source, .. }
            | Self::CiStepNotStarted { source, .. }
            | Self::ClaudeNotStarted { source }
            | Self::AstGrepNotStarted { source } => Some(source),
            Self::BadCase { source, .. } => Some(source),
            Self::CallTool(err) => Some(err),
            Self::NetApi(err) => Some(err),
            Self::PortStatus(err) => Some(err),
            Self::Wikitext { source, .. } => Some(source),
            Self::Xml { source, .. } => Some(source),
            Self::XmlEntity { source, .. } => Some(source),
            Self::Json(err) => Some(err),
            Self::DocsPathNotSet
            | Self::NoWikiPages { .. }
            | Self::NoEnginePages { .. }
            | Self::SamePath { .. }
            | Self::BadSelector(_)
            | Self::CiStepFailed { .. }
            | Self::ClaudeRunStopped
            | Self::NoToolChoiceCase { .. }
            | Self::ToolChoiceBelowFloor { .. }
            | Self::AstGrepFailed { .. }
            | Self::MoreComments { .. }
            | Self::CommentRatchetNotLowered { .. }
            | Self::BadRatchetLine { .. } => None,
        }
    }
}

// region:    --- Froms

impl From<call_tool::Error> for Error {
    fn from(err: call_tool::Error) -> Self {
        Self::CallTool(err)
    }
}

impl From<net_api::Error> for Error {
    fn from(err: net_api::Error) -> Self {
        Self::NetApi(err)
    }
}

impl From<port_status::Error> for Error {
    fn from(err: port_status::Error) -> Self {
        Self::PortStatus(err)
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

// endregion: --- Froms
