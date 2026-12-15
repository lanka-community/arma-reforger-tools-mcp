use std::sync::Arc;

use rmcp::handler::server::{
    common::schema_for_type, router::tool::ToolRouter, wrapper::Parameters,
};
use rmcp::model::{Tool, ToolAnnotations};

use super::diff::{DiffInput, diff};
use super::settings::Settings;
use super::sync::sync;
use crate::mcp::answer;
use crate::server::{no_inputs, read_only_labels};

pub fn tools<S: Send + Sync + 'static>() -> ToolRouter<S> {
    router(Settings::from_env())
}

pub(super) fn router<S: Send + Sync + 'static>(settings: Settings) -> ToolRouter<S> {
    let settings = Arc::new(settings);
    let diff_settings = Arc::clone(&settings);
    let script_sync = Tool::new(
        "script_sync",
        "Download or update the local copy of the game scripts of every Arma Reforger version, \
         from Bohemia's Arma-Reforger-Script-Diff repo on GitHub. The first call clones it, \
         about 14 MB. A later call fetches only the new game versions. The answer names the \
         new versions and the newest version. After it, script_diff works with no internet.",
        no_inputs(),
    )
    .with_title("Download the game scripts of each version")
    .annotate(sync_labels());
    let script_diff = Tool::new(
        "script_diff",
        "Show what Bohemia changed in the game scripts between two Arma Reforger versions. \
         With from and to: the list of changed script files, each added, changed, or deleted. \
         With from, to, and file: the diff of that one file. With file and no from: the \
         versions in which the file changed. Without to, it uses the installed game \
         version, or the newest version when the installed one is not known. A version that \
         the copy does not have gives the nearest versions. Call it directly: when the copy is \
         missing or has no such version, the answer says to call script_sync.",
        schema_for_type::<DiffInput>(),
    )
    .with_title("Diff the game scripts between versions")
    .annotate(read_only_labels());
    ToolRouter::new()
        .with_route((script_sync, move || {
            let settings = Arc::clone(&settings);
            async move { answer(sync(&settings).await) }
        }))
        .with_route((
            script_diff,
            move |Parameters(input): Parameters<DiffInput>| {
                let settings = Arc::clone(&diff_settings);
                async move { answer(diff(&settings, input).await) }
            },
        ))
}

fn sync_labels() -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(false)
        .destructive(false)
        .idempotent(true)
        .open_world(true)
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
