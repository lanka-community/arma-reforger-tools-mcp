use std::fmt;
use std::path::PathBuf;
use std::process::ExitStatus;

use crate::import_facts::TOOLS_APP;
use crate::{call_tool, net_api, port_status, vdf, wikitext};

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    DocsPathNotSet,

    NoToolsManifest {
        docs: PathBuf,
    },
    DamagedToolsManifest {
        path: PathBuf,
        damage: vdf::Damage,
    },
    NoToolsBuildId {
        path: PathBuf,
    },

    NoWikiPages {
        path: PathBuf,
    },

    NoEnginePages {
        path: PathBuf,
    },

    ScriptInputNotExactlyOnce,
    LostWikiPages {
        titles: Vec<String>,
    },
    GitNotStarted {
        source: std::io::Error,
    },
    GitFailed {
        command: String,
        stderr: String,
    },

    SamePath {
        path: String,
        first: String,
        second: String,
    },

    BadSelector(&'static str),

    CiStepFailed {
        step: &'static str,
        status: ExitStatus,
    },
    CiStepNotStarted {
        step: &'static str,
        source: std::io::Error,
    },

    BadCase {
        line: usize,
        source: serde_json::Error,
    },
    ClaudeNotStarted {
        source: std::io::Error,
    },
    ClaudeRunStopped,
    NoToolChoiceCase {
        tool: String,
    },
    ToolChoiceBelowFloor {
        passed: usize,
        total: usize,
    },

    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    CallTool(call_tool::Error),
    NetApi(net_api::Error),
    PortStatus(port_status::Error),
    Wikitext {
        title: String,
        source: wikitext::Error,
    },

    Xml {
        file_name: String,
        source: quick_xml::Error,
    },
    XmlEntity {
        file_name: String,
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
            Self::NoToolsManifest { docs } => write!(
                f,
                "No folder above {} has steamapps/appmanifest_{TOOLS_APP}.acf, so the import \
                 cannot save the build of Arma Reforger Tools. Set REFORGER_WORKBENCH_DOCS to the \
                 docs folder of the Steam install of Arma Reforger Tools.",
                docs.display()
            ),
            Self::DamagedToolsManifest { path, damage } => write!(
                f,
                "{} is damaged: {damage}. Let Steam verify the files of Arma Reforger Tools.",
                path.display()
            ),
            Self::NoToolsBuildId { path } => write!(
                f,
                "{} has no number in \"buildid\". Let Steam verify the files of Arma Reforger Tools.",
                path.display()
            ),
            Self::NoWikiPages { path } => write!(
                f,
                "{} has no Arma Reforger page. Save it again from the wiki's Special:Export page \
                 with the developer skill `wiki-export`.",
                path.display()
            ),
            Self::NoEnginePages { path } => write!(
                f,
                "{} lists no engine page. Check that REFORGER_WORKBENCH_DOCS names the Workbench docs folder.",
                path.display()
            ),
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
            Self::Read { path, source } => write!(f, "Cannot read {}: {source}", path.display()),
            Self::Write { path, source } => write!(f, "Cannot write {}: {source}", path.display()),
            Self::CallTool(err) => write!(f, "{err}"),
            Self::NetApi(err) => write!(f, "{err}"),
            Self::PortStatus(err) => write!(f, "{err}"),
            Self::Wikitext { title, source } => write!(f, "Page \"{title}\": {source}"),
            Self::Xml { file_name, source } => {
                write!(f, "{file_name} is not valid XML: {source}")
            }
            Self::XmlEntity { file_name, source } => {
                write!(f, "{file_name} has a bad XML entity: {source}")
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
            | Self::GitNotStarted { source } => Some(source),
            Self::BadCase { source, .. } => Some(source),
            Self::CallTool(err) => Some(err),
            Self::NetApi(err) => Some(err),
            Self::PortStatus(err) => Some(err),
            Self::Wikitext { source, .. } => Some(source),
            Self::Xml { source, .. } => Some(source),
            Self::XmlEntity { source, .. } => Some(source),
            Self::Json(err) => Some(err),
            Self::DocsPathNotSet
            | Self::NoToolsManifest { .. }
            | Self::DamagedToolsManifest { .. }
            | Self::NoToolsBuildId { .. }
            | Self::NoWikiPages { .. }
            | Self::NoEnginePages { .. }
            | Self::ScriptInputNotExactlyOnce
            | Self::LostWikiPages { .. }
            | Self::GitFailed { .. }
            | Self::SamePath { .. }
            | Self::BadSelector(_)
            | Self::CiStepFailed { .. }
            | Self::ClaudeRunStopped
            | Self::NoToolChoiceCase { .. }
            | Self::ToolChoiceBelowFloor { .. } => None,
        }
    }
}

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
