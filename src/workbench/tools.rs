use std::sync::Arc;

use rmcp::handler::server::{
    common::schema_for_type, router::tool::ToolRouter, wrapper::Parameters,
};
use rmcp::model::{Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde::Deserialize;

use super::bridge::{Bridge, BridgeCalls, Setup};
use super::cleanup::cleanup;
use super::close::{Outcome, close};
use super::error::unusable_files;
use super::install::HANDLER_FOLDER;
use super::launch::{Launched, Wanted, launch};
use super::mod_lookup::find_mod;
use super::settings::Settings;
use super::{Error, Result};
use crate::mcp::{Answer, answer};
use crate::server::no_inputs;

#[derive(Deserialize, JsonSchema)]
pub(super) struct LaunchInput {
    #[schemars(
        description = "The mod to open: its name in the project list of Workbench, for example `TrainingRange`. \
                       Leave it out when the user has one mod, or to open the Workbench launcher when the user \
                       has none."
    )]
    #[serde(rename = "mod")]
    #[schemars(rename = "mod")]
    wanted: Option<String>,

    #[schemars(
        description = "The path of a mod that is not in the project list of Workbench yet, for \
                       example a new mod: its folder or its .gproj file, in Windows or WSL form, \
                       for example `D:\\Mods\\LankaCore\\addon.gproj` or `/mnt/d/Mods/LankaCore`. \
                       The Tool finds the .gproj file in the folder itself, adds the mod to the \
                       project list, then opens it. Give `mod` or `gproj`, not both."
    )]
    gproj: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct CleanupInput {
    #[schemars(
        description = "The mod to clean up: its name in the project list of Workbench, for example \
                       `TrainingRange`."
    )]
    #[serde(rename = "mod")]
    #[schemars(rename = "mod")]
    wanted: String,
}

pub fn tools<S: Send + Sync + 'static>() -> ToolRouter<S> {
    router_with(Bridge::from_env())
}

#[cfg(test)]
pub(super) fn router<S: Send + Sync + 'static>(settings: Settings) -> ToolRouter<S> {
    router_with(Bridge::new(settings))
}

fn router_with<S: Send + Sync + 'static>(bridge: Bridge) -> ToolRouter<S> {
    let bridge = Arc::new(bridge);
    let workbench_status = Tool::new(
        "workbench_status",
        "Check the connection to Arma Reforger Workbench, the editor for mods, and get it ready \
         for the Workbench Tools. When Workbench runs, it returns the version of the Handler \
         script of this plugin and the open mod project. When the Handler script is missing or \
         old, it first copies the new one into the open mod and reloads the scripts, and says \
         so. It never starts or stops Workbench: to start Workbench or open a mod in it, use \
         workbench_launch. It writes only its own file \
         Scripts/WorkbenchGame/ReforgerBridge/ReforgerBridge.c in the open mod.",
        no_inputs(),
    )
    .with_title("Check the Workbench connection")
    .annotate(labels());
    let workbench_launch = Tool::new(
        "workbench_launch",
        "Start or open Arma Reforger Workbench, the editor for mods, with one mod of the user \
         open, and wait until it has compiled the scripts (up to 3 minutes). It finds \
         Workbench through Steam. When Arma Reforger Tools or the game is not installed, it says how to install \
         it. When Workbench already runs, it starts nothing and gives the open mod. When that \
         Workbench does not answer, for example because only its launcher is open, it gives \
         the next step instead. Before the start, it copies the Handler script of this plugin \
         into the mod, like workbench_status. Without a mod and with no mods in the project \
         list of Workbench, it opens the Workbench launcher. An unknown mod name gives the names of the user's mods. \
         For a mod that is not in the project list yet, for example a new mod, give the path \
         of its folder or its .gproj file in `gproj`: while Workbench is closed, the Tool adds \
         the mod to the project list, the same as Add Existing in the Workbench launcher, then \
         opens it.",
        schema_for_type::<LaunchInput>(),
    )
    .with_title("Start Workbench with a mod")
    .annotate(labels());
    let workbench_cleanup = Tool::new(
        "workbench_cleanup",
        "Delete the Handler script of this plugin from one mod of the user, so that Workbench \
         does not pack it with the mod. Call it before the user packs or publishes the mod. It \
         deletes only the folder Scripts/WorkbenchGame/ReforgerBridge, then the folders \
         Scripts/WorkbenchGame and Scripts when they are empty. It works when Workbench is \
         closed. When the folder is not there, it deletes nothing and says that the mod is \
         ready to pack. An unknown mod name gives the names of the user's mods.",
        schema_for_type::<CleanupInput>(),
    )
    .with_title("Delete the Handler script from a mod")
    .annotate(labels());
    let workbench_close = Tool::new(
        "workbench_close",
        "Close Arma Reforger Workbench, the editor for mods, the normal way, like the X button \
         of its window, and wait until it ends (up to 30 seconds). It saves nothing itself: \
         when an editor in Workbench has unsaved work, Workbench asks the user whether to \
         save it, and the answer says that Workbench waits for the user. It never stops \
         Workbench by force, so no work is lost without a question. When Workbench does not \
         run, it closes nothing and says so.",
        no_inputs(),
    )
    .with_title("Close Workbench")
    .annotate(labels());
    let launch_bridge = Arc::clone(&bridge);
    let close_bridge = Arc::clone(&bridge);
    let cleanup_bridge = Arc::clone(&bridge);
    ToolRouter::new()
        .with_route((workbench_status, move || {
            let bridge = Arc::clone(&bridge);
            async move {
                answer(
                    bridge
                        .tool_answer(async |calls| report(&bridge, calls).await)
                        .await,
                )
            }
        }))
        .with_route((
            workbench_launch,
            move |Parameters(input): Parameters<LaunchInput>| {
                let bridge = Arc::clone(&launch_bridge);
                async move {
                    let wanted = Wanted {
                        name: input.wanted.as_deref(),
                        gproj: input.gproj.as_deref(),
                    };
                    answer(
                        bridge
                            .tool_answer(async |calls| launch_answer(&bridge, calls, wanted).await)
                            .await,
                    )
                }
            },
        ))
        .with_route((
            workbench_cleanup,
            move |Parameters(input): Parameters<CleanupInput>| {
                let bridge = Arc::clone(&cleanup_bridge);
                async move { answer(cleanup_answer(&bridge, &input.wanted)) }
            },
        ))
        .with_route((workbench_close, move || {
            let bridge = Arc::clone(&close_bridge);
            async move { answer(close_answer(bridge.settings()).await) }
        }))
}

fn labels() -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(false)
        .destructive(true)
        .idempotent(true)
        .open_world(false)
}

async fn report(bridge: &Bridge, calls: &BridgeCalls<'_>) -> Result<String> {
    let setup = match calls.load_current_handler_script().await {
        Ok(setup) => setup,
        Err(error @ Error::NotRunning { .. }) => return Ok(error.to_string()),
        Err(error) => return Err(error),
    };
    let version = env!("CARGO_PKG_VERSION");
    let loaded = match setup {
        Setup::Loaded => format!("the Handler script is loaded (version {version})"),
        Setup::Installed { file } => format!(
            "the Handler script of this plugin was not loaded. The bridge copied it to {} and \
             reloaded the scripts, and now it is loaded (version {version})",
            file.display()
        ),
        Setup::Updated { file, old } => format!(
            "it had another Handler script (version {old}). The bridge copied the script of \
             this server to {} and reloaded the scripts, and now it is loaded (version {version})",
            file.display()
        ),
    };
    let project = match bridge.open_project().await {
        Ok(project) => format!(
            "The open mod project is {} in {}.",
            project.id,
            project.folder.display()
        ),
        Err(error) => format!("The open mod project is not known: {error}"),
    };
    Ok(format!(
        "Workbench is running, and {loaded}. {project} The Workbench Tools can use it now. Before \
         you pack or publish the mod, call workbench_cleanup to delete its folder \
         {HANDLER_FOLDER}: Workbench packs the Handler script with the mod."
    ))
}

async fn launch_answer(bridge: &Bridge, calls: &BridgeCalls<'_>, wanted: Wanted<'_>) -> Answer {
    let launched = launch(bridge, wanted)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|wrong| wrong.to_string())?;
    let started = match launched {
        Launched::AlreadyRunning { not_opened: None } => {
            "Workbench was running already, so workbench_launch started nothing.".to_owned()
        }
        Launched::AlreadyRunning {
            not_opened: Some(gproj),
        } => format!(
            "Workbench was running already, so workbench_launch started nothing and did not \
             open {gproj}. It adds a mod to the project list only while Workbench is closed. To \
             open the mod, ask the user to close Workbench, then call workbench_launch again."
        ),
        Launched::Started {
            project,
            steam,
            added,
        } => {
            let added = added.map_or_else(String::new, |list| {
                format!(
                    "workbench_launch added {} to the project list of Workbench ({}). ",
                    project.gproj,
                    list.display()
                )
            });
            format!(
                "{}{added}Workbench started with the mod {} and compiled the scripts.",
                steam_started(steam),
                project.id
            )
        }
        Launched::StartedLauncher { steam, unusable } if unusable.is_empty() => {
            return Ok(format!(
                "{}Workbench started on its launcher, because the project list of Workbench has \
                 no mod. Ask the user to create a mod there (Create New) or to add one (Add \
                 Existing). Then call workbench_status.",
                steam_started(steam)
            ));
        }
        Launched::StartedLauncher { steam, unusable } => {
            return Ok(format!(
                "{}Workbench started on its launcher, because the project list of Workbench has \
                 no mod that the bridge can use. {} If your mod is one of them, first call \
                 workbench_close to close the launcher, then fix that file, then call \
                 workbench_launch again. If your mod is not one of them, keep the launcher open \
                 and ask the user to create a mod there (Create New) or to add one (Add \
                 Existing), then call workbench_status.",
                steam_started(steam),
                unusable_files(&unusable)
            ));
        }
    };
    report(bridge, calls)
        .await
        .map(|text| format!("{started} {text}"))
        .map_err(|error| format!("{started} {error}"))
}

fn cleanup_answer(bridge: &Bridge, wanted: &str) -> Answer {
    let project = find_mod(bridge, wanted)
        .map_err(|error| error.to_string())?
        .map_err(|wrong| wrong.to_string())?;
    let place = format!("mod {} in {}", project.id, project.folder.display());
    if cleanup(&project.folder).map_err(|error| error.to_string())? {
        Ok(format!(
            "workbench_cleanup deleted the folder {HANDLER_FOLDER} with the Handler script from \
             the {place}. The mod is ready to pack or publish. Workbench keeps the Handler script \
             loaded until its next script reload. When a Workbench Tool needs the Handler script \
             again, workbench_status copies it back."
        ))
    } else {
        Ok(format!(
            "The {place} has no folder {HANDLER_FOLDER}, so workbench_cleanup deleted nothing. The \
             mod is ready to pack or publish."
        ))
    }
}

async fn close_answer(settings: &Settings) -> Result<String> {
    let secs = settings.close_timeout.as_secs();
    Ok(match close(settings).await? {
        Outcome::NotRunning => {
            "Workbench is not running, so workbench_close closed nothing.".to_owned()
        }
        Outcome::Ended => "Workbench is closed. workbench_close asked it to close the normal \
                           way, like the X button of its window, and Workbench ended. To start \
                           it again, call workbench_launch."
            .to_owned(),
        Outcome::Waiting { questions } => {
            let waits = if questions.is_empty() {
                "Workbench waits for the user, or it is still busy: it shows no question now."
                    .to_owned()
            } else {
                format!(
                    "Workbench waits for the user: it asks \"Do you want to save changes?\" in \
                     these windows: {}.",
                    questions.join("; ")
                )
            };
            format!(
                "workbench_close asked Workbench to close the normal way, like the X button of \
                 its window, but Workbench still runs after {secs} seconds. {waits} Ask the user \
                 to answer in Workbench: Yes saves the work, No drops it, and Cancel keeps \
                 Workbench open. workbench_close never stops Workbench by force. To see if \
                 Workbench closed, call workbench_close again: it does not ask a second time \
                 while a question is open."
            )
        }
    })
}

fn steam_started(steam: bool) -> &'static str {
    if steam {
        "No user was logged in to Steam, so workbench_launch started Steam. "
    } else {
        ""
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
