use std::path::PathBuf;
use std::process::ExitStatus;

use crate::import_facts::TOOLS_APP;
use crate::refresh_error::RefreshError;
use crate::step::Task;
use crate::{call_tool, net_api, port_status, vdf, wiki_export, wikitext};

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "Set REFORGER_WORKBENCH_DOCS to the docs folder of Arma Reforger Tools, for example \
         \"/mnt/d/Games/steamapps/common/Arma Reforger Tools/Workbench/docs\"."
    )]
    DocsPathNotSet,

    #[error(
        "No folder above {} has steamapps/appmanifest_{TOOLS_APP}.acf, so the import \
         cannot save the build of Arma Reforger Tools. Set REFORGER_WORKBENCH_DOCS to the \
         docs folder of the Steam install of Arma Reforger Tools.",
        .docs.display()
    )]
    NoToolsManifest { docs: PathBuf },

    #[error(
        "{} is damaged: {damage}. Let Steam verify the files of Arma Reforger Tools.",
        .path.display()
    )]
    DamagedToolsManifest { path: PathBuf, damage: vdf::Damage },

    #[error(
        "{} has no number in \"buildid\". Let Steam verify the files of Arma Reforger Tools.",
        .path.display()
    )]
    NoToolsBuildId { path: PathBuf },

    #[error(
        "{} has no Arma Reforger page. Save it again from the wiki's Special:Export page \
         with the developer skill `wiki-export`.",
        .path.display()
    )]
    NoWikiPages { path: PathBuf },

    #[error(
        "{} lists no engine page. Check that REFORGER_WORKBENCH_DOCS names the Workbench docs folder.",
        .path.display()
    )]
    NoEnginePages { path: PathBuf },

    #[error(
        "The name of {} is not UTF-8. Delete the file, then run `cargo xtask refresh` \
         again.",
        .path.display()
    )]
    PageNameNotUtf8 { path: PathBuf },

    #[error(
        "\"{first}\" and \"{second}\" both go to {path}. Change `page_path` in xtask/src/knowledge.rs."
    )]
    SamePath {
        path: String,
        first: String,
        second: String,
    },

    #[error("The CSS selector `{0}` in xtask/src/doxygen is not valid.")]
    BadSelector(&'static str),

    #[error("{task} failed at `{step}`: {status}. Fix it, then run `cargo xtask {task}` again.")]
    StepFailed {
        task: Task,
        step: &'static str,
        status: ExitStatus,
    },

    #[error(
        "{task} cannot start `{step}`: {source}. Install the program (see the \
         \"Development\" section of README.md)."
    )]
    StepNotStarted {
        task: Task,
        step: &'static str,
        source: std::io::Error,
    },

    #[error(
        "tests/tool-choice/cases.jsonl line {line}: {source}. A line needs \"question\" and \
         \"tools\", and can have \"args\"."
    )]
    BadCase {
        line: usize,
        source: serde_json::Error,
    },

    #[error("Cannot start `claude`: {source}. Install Claude Code and log in.")]
    ClaudeNotStarted { source: std::io::Error },

    #[error("A Claude Code run stopped with a panic.")]
    ClaudeRunStopped,

    #[error(
        "No test in tests/tool-choice/cases.jsonl accepts the Tool {tool}. Check the Tool \
         name, or add at least 2 tests for it (docs/agents/mcp.md)."
    )]
    NoToolChoiceCase { tool: String },

    #[error(
        "Only {passed} of {total} Tool-choice tests passed; at least 90 % must pass. Read \
         the FAIL lines, then fix the Tool description, the input text, or the Server guide."
    )]
    ToolChoiceBelowFloor { passed: usize, total: usize },

    #[error("Cannot read {}: {source}", .path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("Cannot write {}: {source}", .path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error(transparent)]
    CallTool(#[from] call_tool::Error),

    #[error(transparent)]
    Refresh(#[from] RefreshError),

    #[error(transparent)]
    NetApi(#[from] net_api::Error),

    #[error(transparent)]
    PortStatus(#[from] port_status::Error),

    #[error(transparent)]
    WikiExport(#[from] wiki_export::Error),

    #[error("Page \"{title}\": {source}")]
    Wikitext {
        title: String,
        source: wikitext::Error,
    },

    #[error("{file_name} is not valid XML: {source}")]
    Xml {
        file_name: String,
        source: quick_xml::Error,
    },

    #[error("{file_name} has a bad XML entity: {source}")]
    XmlEntity {
        file_name: String,
        source: quick_xml::escape::EscapeError,
    },

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
