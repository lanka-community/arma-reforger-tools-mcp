use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use super::settings::{Address, DOWNLOADS_SETTING, HOST_SETTING, PORT_SETTING};
use super::steam::App;
use super::wire::BadBytes;
use crate::workbench_documents::DOCUMENTS_SETTING;

const ISSUES_URL: &str = "https://github.com/lanka-community/arma-reforger-tools-mcp/issues";

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "Workbench is not running: nothing answers on {address}. Call workbench_launch to \
         start it with your mod. If Workbench runs, check that File > Options > General > \
         Net API is on, and that {HOST_SETTING} and {PORT_SETTING} match it. Without \
         {HOST_SETTING}, the bridge uses the Windows host under WSL and 127.0.0.1 on \
         Windows. Without {PORT_SETTING}, it uses 5775."
    )]
    NotRunning { address: Address },

    #[error(
        "The bridge copied the Handler script of this plugin to {} and reloaded the \
         scripts, but Workbench still does not run this copy (version {}). Check that this folder \
         is the mod that is open in Workbench. If it is not, set {DOCUMENTS_SETTING} to \
         the Workbench folder in Documents, the folder whose project list names the open \
         mod. Then call again.",
        .file.display(),
        env!("CARGO_PKG_VERSION")
    )]
    HandlerNotLoaded { file: PathBuf },

    #[error(
        "The bridge copied the Handler script of this plugin to {}, but Workbench could \
         not compile the scripts of the open mod. Open the Script Editor in Workbench, \
         press F7 to see the errors, fix them, and call again.",
        .file.display()
    )]
    CompileFailed { file: PathBuf },

    #[error(
        "Workbench on {address} took the connection but sent no answer in {secs} \
         seconds. Workbench may be busy, for example loading a World. Wait and call \
         workbench_status again."
    )]
    NoAnswer { address: Address, secs: f32 },

    #[error(
        "The program on {address} took the connection, then closed it before it \
         answered: {err}. Workbench may have stopped, or a port-forward rule may answer \
         for a Workbench that does not run. Check that Workbench runs, then call \
         workbench_status again."
    )]
    ConnectionLost {
        address: Address,
        #[source]
        err: std::io::Error,
    },

    #[error(
        "The program on the Workbench port sent an answer that is not a Workbench NET \
         API answer: {garbled}. Check that {PORT_SETTING} is the Net API port in \
         Workbench (File > Options > General)."
    )]
    BadAnswer {
        #[from]
        garbled: Garbled,
    },

    #[error(
        "Workbench answered \"{status}\" to {func}. The bridge was tested with Workbench \
         1.6: update Workbench if it is older. Otherwise, read the newest log in the \
         \"logs\" folder of the Workbench folder in Documents, fix what it names, and \
         call again."
    )]
    WorkbenchFailed { func: &'static str, status: String },

    #[error(
        "The Handler script in Workbench answered: {message}. If this text does not say \
         what to do, report it as a bug at {ISSUES_URL}."
    )]
    HandlerFailed { message: String },

    #[error(
        "{PORT_SETTING} is \"{value}\", which is not a port. Set it to the Net API port in \
         Workbench (File > Options > General), for example 5775, or remove it. Then \
         restart Claude Code."
    )]
    BadPort { value: String },
    #[error(
        "The bridge runs in WSL but did not find the Windows host in /proc/net/route. Set \
         {HOST_SETTING} to the address of Windows as WSL sees it, for example \
         172.17.240.1. Then restart Claude Code."
    )]
    NoWindowsHost,
    #[error(
        "The bridge did not find the Workbench folder in Documents, the folder that holds \
         \"profile\" and \"logs\". Set {DOCUMENTS_SETTING} to it, for example \
         \"C:\\Users\\<you>\\Documents\\My Games\\ArmaReforgerWorkbench\". Then restart \
         Claude Code."
    )]
    DocumentsNotFound,

    #[error(transparent)]
    NoProject {
        #[from]
        reason: NoProject,
    },
    #[error(
        "The bridge could not copy the Handler script into {}: {err}. Check that the \
         folder is not read-only, then call again.",
        .folder.display()
    )]
    InstallFailed {
        folder: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error(transparent)]
    NoCleanup {
        #[from]
        reason: NoCleanup,
    },

    #[error(transparent)]
    NoStart {
        #[from]
        reason: NoStart,
    },

    #[error(transparent)]
    NoClose {
        #[from]
        reason: NoClose,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum NoProject {
    #[error(
        "{} has no project list of Workbench (profile/.projectList_*.conf). Set \
         {DOCUMENTS_SETTING} to the Workbench folder in Documents, the folder that holds \
         \"profile\" and \"logs\". Then restart Claude Code.",
        .folder.display()
    )]
    NoList { folder: PathBuf },

    #[error(
        "Workbench has no mod of yours open: it has loaded {}, and none of them is in \
         the project list of Workbench.{} Open your mod in Workbench. If your mod is open, \
         add it to the project list: in the Workbench launcher, click Add Existing and \
         pick its .gproj file. Then call again.",
        .loaded.join(", "),
        unusable_list(.unusable)
    )]
    NotListed {
        loaded: Vec<String>,
        unusable: Vec<Unusable>,
    },

    #[error(
        "Workbench has more than one mod of yours loaded, and none of them is a \
         dependency of the others:{} Open only one mod in Workbench, then call again.",
        folder_list(.folders)
    )]
    Many { folders: Vec<PathBuf> },
}

#[derive(Debug, thiserror::Error)]
pub enum Unusable {
    #[error("{}: {err}", .path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        err: std::io::Error,
    },
    #[error("{}: it has no ID line", .path.display())]
    NoId { path: PathBuf },
    #[error("{}: it has no GUID line", .path.display())]
    NoGuid { path: PathBuf },
}

impl Unusable {
    pub(super) fn path(&self) -> &Path {
        match self {
            Self::Unreadable { path, .. } | Self::NoId { path } | Self::NoGuid { path } => path,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NoCleanup {
    #[error(
        "workbench_cleanup could not delete {}: {err}. Close the programs that use a \
         file in it, check that the folder is not read-only, then call \
         workbench_cleanup again.",
        .path.display()
    )]
    Failed {
        path: PathBuf,
        #[source]
        err: std::io::Error,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum NoStart {
    #[error(
        "The bridge did not find Steam: the Windows registry names no Steam folder \
         (HKCU\\Software\\Valve\\Steam, SteamPath), or the folder has no steam.exe or \
         no steamapps\\libraryfolders.vdf. Install Steam, sign in, and install Arma Reforger \
         and Arma Reforger Tools. Then call workbench_launch again."
    )]
    NoSteam,

    #[error(
        "Workbench needs Steam with a logged-in user, and no user was logged in. The \
         bridge could not start Steam through PowerShell: {err}. Start Steam yourself, \
         log in, and call workbench_launch again."
    )]
    SteamStartFailed {
        #[source]
        err: std::io::Error,
    },

    #[error(
        "Workbench needs Steam with a logged-in user. The bridge started Steam, but no \
         user logged in within {secs} seconds. Ask the user to log in to Steam, or to \
         wait until the Steam update ends. Then call workbench_launch again."
    )]
    NoSteamLogin { secs: u64 },

    #[error(
        "Workbench needs Steam with a logged-in user, and workbench_launch could not check \
         if Steam runs: {err}. Ask the user to log in to Steam, start Arma Reforger Tools \
         from Steam, and open the mod. Then call workbench_status."
    )]
    NoSteamCheck {
        #[source]
        err: NoTasklist,
    },

    #[error(
        "Workbench needs Steam with a logged-in user, and workbench_launch could not read \
         the Steam folder and the logged-in user from the Windows registry: reg.exe did not \
         start ({err}). Ask the user to log in to Steam, start Arma Reforger Tools from \
         Steam, and open the mod. Then call workbench_status."
    )]
    RegNotStarted {
        #[source]
        err: std::io::Error,
    },

    #[error(
        "{} is not installed in Steam. Install it: open steam://install/{} in a browser, \
         or find {} in the Steam library and click Install. Then call workbench_launch \
         again.",
        .app.name(),
        .app.id(),
        .app.name()
    )]
    NotInstalled { app: App },

    #[error(
        "The bridge could not start Workbench through PowerShell: {err}. Start Arma \
         Reforger Tools from Steam yourself, open your mod, and call workbench_status."
    )]
    StartFailed {
        #[source]
        err: std::io::Error,
    },

    #[error(
        "Workbench was started, but its NET API did not answer in {secs} seconds. In \
         Workbench, turn on File > Options > General > Net API, and check that \
         {HOST_SETTING} and {PORT_SETTING} match it. Then call workbench_status."
    )]
    NoNetApi { secs: u64 },

    #[error(
        "Workbench was started, but its scripts were not compiled after {secs} seconds. \
         Open the Script Editor in Workbench, press F7 to see the errors, fix them, and \
         call workbench_status."
    )]
    NotCompiled { secs: u64 },

    #[error(
        "Workbench started, but it did not load the mod {id}: it has only the game \
         open. {} When a dependency \"can't be added\", Workbench did not find that mod. If \
         the user moved the folder of the downloaded mods, set {DOWNLOADS_SETTING} to the \
         folder that holds its addons folder. Else download the dependency in the \
         Workbench launcher. Then close Workbench and call workbench_launch again.",
        log_errors(.errors)
    )]
    NotLoaded { id: String, errors: Vec<String> },

    #[error(
        "A Workbench process runs, but its NET API does not answer, so workbench_launch did \
         not start a second Workbench. If the Workbench launcher is open, call \
         workbench_close, then call workbench_launch again. If Workbench is still loading, \
         wait, then call workbench_status. If Workbench is open with a mod, turn on File > \
         Options > General > Net API in Workbench, and check that {HOST_SETTING} and \
         {PORT_SETTING} match it. Then call workbench_status."
    )]
    WorkbenchOpen,

    #[error(
        "workbench_launch could not check if a Workbench process runs: {err}. It did not \
         start Workbench, because a Workbench may be open already. Call workbench_launch \
         again. If the check fails again, ask the user to open the mod in the open Workbench, \
         or to start Arma Reforger Tools from Steam and open the mod there. In the Workbench \
         launcher, Create New makes a mod and Add Existing adds one. Then call \
         workbench_status."
    )]
    NoProcessList {
        #[source]
        err: NoTasklist,
    },

    #[error(
        "{} has no line \"Projects {{\", so workbench_launch did not change it. Add the mod \
         by hand: start Arma Reforger Tools, click Add Project > Add Existing Project in the \
         Workbench launcher, and pick the .gproj file of the mod. Close the launcher. Then \
         call workbench_launch with `mod` set to the ID of the mod.",
        .list.display()
    )]
    ListUnknown { list: PathBuf },

    #[error(
        "workbench_launch could not add the mod to the project list of Workbench, {}: {err}. \
         Check that the file and its folder are not read-only, then call workbench_launch \
         again.",
        .list.display()
    )]
    ListWriteFailed {
        list: PathBuf,
        #[source]
        err: std::io::Error,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum NoClose {
    #[error(
        "workbench_close could not run PowerShell to close Workbench: {err}. Ask the user \
         to close Workbench with the X button of its window."
    )]
    PowerShellFailed {
        #[source]
        err: std::io::Error,
    },

    #[error(
        "Workbench runs, but workbench_close found no main window of Workbench (a window \
         whose title starts with \"Enfusion Workbench\"), so it closed nothing. Ask the user \
         to close Workbench with the X button of its window."
    )]
    NoMainWindow,

    #[error(
        "workbench_close asked Workbench to close, but it could not check if Workbench still \
         runs: {err}. Ask the user if Workbench is closed. If it \
         shows a question, the user must answer it."
    )]
    NoProcessList {
        #[source]
        err: NoTasklist,
    },

    #[error(
        "workbench_close got an answer from PowerShell that it does not know: \"{output}\". \
         Ask the user to close Workbench with the X button of its window, and report this \
         as a bug at {ISSUES_URL}."
    )]
    UnknownOutput { output: String },
}

#[derive(Debug, thiserror::Error)]
pub enum NoTasklist {
    #[error("tasklist.exe did not start ({err})")]
    NotStarted {
        #[source]
        err: std::io::Error,
    },
    #[error("tasklist.exe failed ({status})")]
    Failed { status: ExitStatus },
}

#[derive(Debug, thiserror::Error)]
pub enum Garbled {
    #[error("{0}")]
    Bytes(BadBytes),
    #[error("it is longer than {max} bytes")]
    TooLong { max: usize },
    #[error("its payload is not JSON: \"{}\"", payload_start(.payload))]
    NotJson { payload: String },
    #[error("its payload has no \"{field}\"")]
    NoField { field: &'static str },
}

fn folder_list(folders: &[PathBuf]) -> String {
    let mut list = String::new();
    for folder in folders {
        list.push(' ');
        list.push_str(&folder.display().to_string());
        list.push(';');
    }
    list
}

pub(super) fn unusable_list(unusable: &[Unusable]) -> String {
    if unusable.is_empty() {
        return String::new();
    }
    format!(
        " {} If your mod is one of them, fix that file, then call again.",
        unusable_files(unusable)
    )
}

pub(super) fn unusable_files(unusable: &[Unusable]) -> String {
    let files: Vec<String> = unusable.iter().map(ToString::to_string).collect();
    format!(
        "The project list names files that the bridge could not use: {}.",
        files.join("; ")
    )
}

fn log_errors(errors: &[String]) -> String {
    if errors.is_empty() {
        "The Workbench log has no errors.".to_owned()
    } else {
        format!("Errors in the Workbench log: {}.", errors.join("; "))
    }
}

fn payload_start(payload: &str) -> String {
    payload.chars().take(80).collect()
}
