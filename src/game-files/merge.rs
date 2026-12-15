use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use super::Error;
use super::et::{Merged, Prefab};
use super::index::{GameFile, Index};
use super::read::{clean_path, has_parents, lookup, text_of};
use crate::mcp::Answer;

const MAX_PARENTS: usize = 32;

#[derive(Deserialize, JsonSchema)]
pub(super) struct MergeInput {
    #[schemars(
        description = "The path of the Prefab (.et) or config (.conf), as `game_find` gives it, \
                       for example `Prefabs/Weapons/Rifles/M16/Rifle_M16A2.et`. Capital letters \
                       do not matter."
    )]
    #[schemars(length(min = 1))]
    path: String,

    #[schemars(
        description = "Where to open the file when the same path is in the game and in a mod: \
                       `game`, or the name of a downloaded mod, for example `tvtLobby`. The \
                       default is the game first, then the mods."
    )]
    source: Option<String>,
}

struct Level<'a> {
    file: &'a GameFile,
    prefab: Prefab,
}

pub(super) fn merge(index: &Index, input: &MergeInput, cancel: &CancellationToken) -> Answer {
    let found = lookup(index, &input.path, input.source.as_deref())?;
    let file = found.file;
    if !has_parents(&file.path) {
        let text = format!(
            "{} is not a Prefab (.et) or a config (.conf), so it has no parents. To open it, \
             call game_read.",
            file.path
        );
        return Err(text);
    }
    let mut chain = vec![Level {
        file,
        prefab: open(index, file)?,
    }];
    let mut notes = Vec::new();
    while let Some(child) = chain.last()
        && let Some(parent) = child.prefab.parent()
    {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled).map_err(|error| error.to_string());
        }
        let (parent_path, _) = clean_path(parent);
        if chain.len() > MAX_PARENTS {
            notes.push(format!(
                "The chain stops after {MAX_PARENTS} parents. The parents of {} are missing.",
                child.file.path
            ));
            break;
        }
        let Some(parent_file) = find_parent(index, &parent_path, child.file.source) else {
            notes.push(format!(
                "The parent {parent_path} of {} is not in the game or in a downloaded mod, so \
                 its values and the values of its parents are missing.",
                child.file.path
            ));
            break;
        };
        if chain
            .iter()
            .any(|level| std::ptr::eq(level.file, parent_file))
        {
            notes.push(format!(
                "{} names {} as its parent, but that file is already a child in the chain. The \
                 chain stops there.",
                child.file.path, parent_file.path
            ));
            break;
        }
        match open(index, parent_file) {
            Ok(prefab) => chain.push(Level {
                file: parent_file,
                prefab,
            }),
            Err(error) => {
                notes.push(error);
                break;
            }
        }
    }
    chain.reverse();
    Ok(answer(index, &chain, &notes))
}

fn answer(index: &Index, chain: &[Level], notes: &[String]) -> String {
    let merged = Merged::new(chain.iter().map(|level| &level.prefab));
    let parents = chain.len().saturating_sub(1);
    let mut text = String::new();
    if let Some(last) = chain.last() {
        let parents = match parents {
            0 => "with no parent".to_owned(),
            1 => "merged with its 1 parent".to_owned(),
            count => format!("merged with its {count} parents"),
        };
        let _ = writeln!(
            text,
            "{} ({}), {parents}. The number in the comment at the end of each line names the \
             file that gives the value. A block names the file that added it.",
            last.file.path,
            index.source_of(last.file)
        );
    }
    for (number, level) in chain.iter().enumerate() {
        let this = if number == parents { ", this file" } else { "" };
        let _ = writeln!(
            text,
            "[{number}] {} ({}){this}",
            level.file.path,
            index.source_of(level.file)
        );
    }
    for note in notes {
        let _ = writeln!(text, "{note}");
    }
    if merged.has_inner_parents() {
        let _ = writeln!(
            text,
            "A block with `: \"...\"` in its first line takes more values from that file, a \
             config or a Prefab. game_merge does not merge them here: to see them, call \
             game_merge with that path."
        );
    }
    let _ = write!(text, "\n{}", merged.render());
    text
}

fn find_parent<'a>(index: &'a Index, path: &str, child_source: usize) -> Option<&'a GameFile> {
    index
        .files
        .iter()
        .filter(|file| file.path.eq_ignore_ascii_case(path))
        .min_by_key(|file| (file.source != child_source, file.source, file.path != path))
}

// ast-grep-ignore: string-error
fn open(index: &Index, file: &GameFile) -> Result<Prefab, String> {
    let source = index.source_of(file);
    let content = file.read().map_err(|error| {
        format!(
            "Could not open {} ({source}) from {}: {error}.",
            file.path,
            file.pak.display()
        )
    })?;
    let Some(text) = text_of(&content) else {
        let text = format!("{} ({source}) is a binary file, not text.", file.path);
        return Err(text);
    };
    Prefab::parse(&text).map_err(|error| {
        format!(
            "Could not read {} ({source}): {error}. To see its text, call game_read.",
            file.path
        )
    })
}
