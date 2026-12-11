use std::sync::{Arc, Mutex, PoisonError};

use rmcp::handler::server::{
    common::schema_for_type, router::tool::ToolRouter, wrapper::Parameters,
};
use rmcp::model::Tool;
use tokio_util::sync::CancellationToken;

use super::find::{FindInput, find};
use super::index::{Index, ModsOnDisk, build};
use super::list::{ListInput, list};
use super::merge::{MergeInput, merge};
use super::read::{ReadInput, read};
use super::settings::Settings;
use super::{Error, Result};
use crate::mcp::{Answer, answer};
use crate::server::read_only_labels;

pub fn tools<S: Send + Sync + 'static>() -> ToolRouter<S> {
    router(Settings::from_env())
}

pub(super) fn router<S: Send + Sync + 'static>(settings: Settings) -> ToolRouter<S> {
    let files = Arc::new(Files {
        settings,
        index: Mutex::new(None),
    });
    let read_files = Arc::clone(&files);
    let list_files = Arc::clone(&files);
    let merge_files = Arc::clone(&files);
    let game_find = Tool::new(
        "game_find",
        "Find Game files, the files inside the .pak archives of the installed game and of the \
         Workshop mods that Workbench downloaded, by a part of their name or path, or by a class \
         name, for example \"CharacterCameraHandler\" or \"SCR_PreGameGameModeStateComponent\". \
         Returns the real paths, best match first: the full file name, then names that start \
         with the query, then names and paths that have it inside. Each path says if it comes \
         from the game or from which mod. If no file matches, the answer says how many files it \
         searched. The first call reads the file lists, which takes about a second.",
        schema_for_type::<FindInput>(),
    )
    .with_title("Find Game files")
    .annotate(read_only_labels());
    let game_read = Tool::new(
        "game_read",
        "Open one Game file, a file inside the .pak archives of the installed game or of a \
         Workshop mod that Workbench downloaded, by its path, and return its full text: a script \
         (.c), a Prefab (.et), a config (.conf), or a layout (.layout). Capital letters in the \
         path do not matter. If no file has the path, the answer lists the closest real paths, \
         so a full path can be opened directly. To find a path by a part of its name, call \
         game_find first.",
        schema_for_type::<ReadInput>(),
    )
    .with_title("Open a Game file")
    .annotate(read_only_labels());
    let game_list = Tool::new(
        "game_list",
        "List the Workshop mods that Workbench downloaded, and the game, each with its mod ID, \
         file count, and full size in bytes. With source, list the files of one mod or of the \
         game, each with its full size. With path, count only the files with that part in their \
         path: \"scripts/\" gives the size of the scripts of each mod. To find a file by its name, call game_find.",
        schema_for_type::<ListInput>(),
    )
    .with_title("List downloaded mods and file sizes")
    .annotate(read_only_labels());
    let game_merge = Tool::new(
        "game_merge",
        "Give the final values of a Prefab (.et) or a config (.conf) of the game or of a \
         downloaded mod after its parent Prefabs: the file merged with its parent, the parent of \
         its parent, and so on. Each component, nested object, and value says which file it \
         comes from, so it answers what a Prefab really has, for example how many radio \
         transceivers and which range. A value that the file itself does not set comes from a \
         parent. If no file has the path, the answer lists the closest real paths. To see only \
         the text of one file, call game_read.",
        schema_for_type::<MergeInput>(),
    )
    .with_title("Merge a Prefab with its parents")
    .annotate(read_only_labels());
    ToolRouter::new()
        .with_route((
            game_merge,
            move |Parameters(input): Parameters<MergeInput>, cancel: CancellationToken| {
                let files = Arc::clone(&merge_files);
                async move { answer(merge_answer(&files, input, cancel).await) }
            },
        ))
        .with_route((
            game_list,
            move |Parameters(input): Parameters<ListInput>, cancel: CancellationToken| {
                let files = Arc::clone(&list_files);
                async move {
                    let index = files.index(cancel).await;
                    answer(
                        index
                            .map_err(|error| error.to_string())
                            .and_then(|index| list(&index, &input)),
                    )
                }
            },
        ))
        .with_route((
            game_read,
            move |Parameters(input): Parameters<ReadInput>, cancel: CancellationToken| {
                let files = Arc::clone(&read_files);
                async move { answer(read_answer(&files, input, cancel).await) }
            },
        ))
        .with_route((
            game_find,
            move |Parameters(input): Parameters<FindInput>, cancel: CancellationToken| {
                let files = Arc::clone(&files);
                async move {
                    let index = files.index(cancel).await;
                    answer(
                        index
                            .map_err(|error| error.to_string())
                            .and_then(|index| find(&index, &input)),
                    )
                }
            },
        ))
}

async fn read_answer(files: &Files, input: ReadInput, cancel: CancellationToken) -> Answer {
    let index = files
        .index(cancel)
        .await
        .map_err(|error| error.to_string())?;
    let read = tokio::task::spawn_blocking(move || read(&index, &input)).await;
    read.map_err(|_| Error::ReaderStopped.to_string())?
}

async fn merge_answer(files: &Files, input: MergeInput, cancel: CancellationToken) -> Answer {
    let index = files
        .index(cancel.clone())
        .await
        .map_err(|error| error.to_string())?;
    let merged = tokio::task::spawn_blocking(move || merge(&index, &input, &cancel)).await;
    merged.map_err(|_| Error::ReaderStopped.to_string())?
}

struct Files {
    settings: Settings,
    index: Mutex<Option<Arc<Index>>>,
}

impl Files {
    async fn index(&self, cancel: CancellationToken) -> Result<Arc<Index>> {
        let settings = self.settings.clone();
        let cached = self.cached();
        let index = tokio::task::spawn_blocking(move || match cached {
            Some(index) if index.mods == ModsOnDisk::list(&settings) => Ok(index),
            _ => build(&settings, &cancel).map(Arc::new),
        });
        let index = match index.await {
            Ok(index) => index?,
            Err(join_error) if join_error.is_panic() => return Err(Error::ReaderStopped),
            Err(_) => return Err(Error::Cancelled),
        };
        *self.index.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&index));
        Ok(index)
    }

    fn cached(&self) -> Option<Arc<Index>> {
        self.index
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
