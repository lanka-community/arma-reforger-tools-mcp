use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(about = "Developer commands of the reforger plugin repo")]
pub struct Cmd {
    #[command(subcommand)]
    pub command: SubCmd,
}

#[derive(Subcommand, Debug)]
pub enum SubCmd {
    #[command(about = "Run every check of CI, in the same order as CI. Stops at the first failure")]
    Ci,
    #[command(
        about = "Count the code comments of each Rust file and compare them with lint/comment-ratchet.txt. Fails when a file has more comments than the ratchet allows, or fewer."
    )]
    Comments(CommentsArgs),
    #[command(
        about = "Rebuild the Knowledge base from the Workbench docs (`REFORGER_WORKBENCH_DOCS`) and src/wiki/source/export.xml"
    )]
    Import(ImportArgs),
    #[command(
        about = "Ask Claude every Tool-choice test in tests/tool-choice/cases.jsonl and check its first call. Needs a Claude Code login, and costs model use"
    )]
    ToolChoice(ToolChoiceArgs),
    #[command(
        about = "Send one call to the Workbench NET API, and print the status and the JSON answer. Reads `REFORGER_WORKBENCH_HOST` and `REFORGER_WORKBENCH_PORT`, the same as the Workbench bridge"
    )]
    NetApi(NetApiArgs),
    #[command(
        about = "Call one Tool of target/release/reforger, and print only the text of the answer. Passes the `REFORGER_*` settings of ~/.claude/settings.json; a shell variable wins. Exits with 1 when the answer is an error. Run `cargo build --release` first"
    )]
    CallTool(CallToolArgs),
    #[command(
        about = "Keep the Port ledger (docs/port-ledger.md) up to date. Reads `PORT_STATUS_OLD_REPO` (the old project, default ~/www/arma-enfusion-mcp) and `PORT_STATUS_HISTORY` (Claude Code session history, default ~/.claude/projects)"
    )]
    #[command(subcommand)]
    PortStatus(PortStatusCmd),
}

#[derive(Args, Debug)]
pub struct CommentsArgs {
    #[arg(
        long,
        help = "Write the lower counts into lint/comment-ratchet.txt. It never raises a count."
    )]
    pub update: bool,
    #[arg(
        long,
        num_args = 1..,
        help = "Delete every code comment in these files or folders, except `// ast-grep-ignore:` lines."
    )]
    pub delete: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ImportArgs {
    #[arg(
        help = "Only print the steps and the page list to save a new export.xml from the wiki",
        long
    )]
    pub export_list: bool,
}

#[derive(Args, Debug)]
pub struct ToolChoiceArgs {
    #[arg(
        help = "The Claude model. A small model shows a weak Tool description first",
        long,
        default_value = "haiku"
    )]
    pub model: String,
    #[arg(
        help = "How many times to ask each question. Answers differ between runs",
        long,
        default_value_t = 3
    )]
    pub runs: usize,
    #[arg(
        help = "Ask only the tests that accept this Tool, for example `reference_sync`. Use it before the PR of a new or changed Tool; run every test before the merge",
        long
    )]
    pub tool: Option<String>,
}

#[derive(Args, Debug)]
pub struct NetApiArgs {
    #[arg(
        help = "The NET API function (`APIFunc`), for example `IsWorkbenchRunning` or `ReforgerBridge`"
    )]
    pub function: String,
    #[arg(
        help = "The parameters as one JSON object, for example '{\"action\":\"ping\"}'. Default: {}"
    )]
    pub params: Option<String>,
}

#[derive(Args, Debug)]
pub struct CallToolArgs {
    #[arg(help = "The Tool, for example `game_find`")]
    pub tool: String,
    #[arg(help = "The inputs of the Tool, each as name=value, for example query=S3C")]
    pub inputs: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum PortStatusCmd {
    #[command(
        about = "Add missing features to docs/port-ledger.md, write new suggestions, check the \"ported\" rows, and print the open rows and the verdict"
    )]
    Report,
    #[command(
        about = "Give every row that a selector names the same status. not-needed needs --reason. ported needs --tool or --skill. not-yet takes an optional --ticket"
    )]
    Set(PortStatusSetArgs),
}

#[derive(Args, Debug)]
pub struct PortStatusSetArgs {
    #[arg(help = "The new status of the rows")]
    pub status: NewStatus,
    #[arg(
        help = "A name, a glob such as \"*_create\", or \"<kind>:<name or glob>\"",
        required = true
    )]
    pub selectors: Vec<String>,
    #[arg(help = "The reason for not-needed", long)]
    pub reason: Option<String>,
    #[arg(
        help = "The Tool of this repo for ported",
        long,
        conflicts_with = "skill"
    )]
    pub tool: Option<String>,
    #[arg(help = "The skill of this repo for ported", long)]
    pub skill: Option<String>,
    #[arg(
        help = "The port ticket for not-yet, for example \"[#12](https://github.com/...)\"",
        long
    )]
    pub ticket: Option<String>,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum NewStatus {
    Ported,
    NotNeeded,
    NotYet,
}
