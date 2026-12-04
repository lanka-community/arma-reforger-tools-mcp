use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::error::BadLine;
use crate::mod_folder::ModFolder;

const UNKNOWN_LICENSE: &str = "unknown";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ModId(String);

impl ModId {
    pub(super) fn parse(raw: &str) -> Option<Self> {
        (raw.len() == 16 && raw.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| Self(raw.to_ascii_uppercase()))
    }

    fn names(&self, folder: &str) -> bool {
        ModFolder::parse(folder).is_some_and(|parts| parts.is(&self.0))
    }
}

impl fmt::Display for ModId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listed {
    pub(super) id: ModId,
    pub(super) name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Recorded {
    Started {
        id: String,
        name: String,
    },

    Downloaded {
        id: String,
        folder: String,
        version: String,
        license: String,
    },
}

impl Recorded {
    pub(super) fn id(&self) -> &str {
        match self {
            Self::Started { id, .. } | Self::Downloaded { id, .. } => id,
        }
    }

    pub(super) fn name(&self) -> &str {
        match self {
            Self::Started { name, .. } => name,
            Self::Downloaded { folder, .. } => {
                ModFolder::parse(folder).map_or(folder.as_str(), |parts| parts.name)
            }
        }
    }

    pub(super) fn license(&self) -> &str {
        match self {
            Self::Started { .. } => UNKNOWN_LICENSE,
            Self::Downloaded { license, .. } => license,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub(super) reference: Vec<Planned>,

    pub(super) delete: Vec<Delete>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Planned {
    pub(super) listed: Listed,
    pub(super) action: Action,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Present { license: String },

    Download,

    Follow { folder: Option<String> },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Delete {
    pub(super) entry: Recorded,

    pub(super) folder: Option<String>,
}

pub(super) struct Line {
    pub(super) name: String,
    pub(super) id: String,
    pub(super) license: String,
    pub(super) state: State,
}

pub(super) enum State {
    Present,
    Downloaded,
    Downloading { percent: u8 },
    Deleted,
    Failed { reason: String },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Progress {
    Running { percent: u8 },
    Complete { version: String, license: String },
    Failed { reason: String },

    Unknown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLine {
    id: String,
    name: String,
}

pub(super) fn parse_line(line: &str) -> Result<Option<Listed>, BadLine> {
    if line.trim().is_empty() {
        return Ok(None);
    }
    let raw: RawLine = serde_json::from_str(line).map_err(|err| BadLine::NotJson {
        detail: err.to_string(),
    })?;
    let id = ModId::parse(&raw.id).ok_or(BadLine::BadId { id: raw.id })?;
    if raw.name.trim().is_empty() {
        return Err(BadLine::EmptyName);
    }
    Ok(Some(Listed { id, name: raw.name }))
}

pub(super) fn parse_record(text: &str) -> Result<Vec<Recorded>, (usize, BadLine)> {
    let mut record = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let entry = parse_record_line(line).map_err(|reason| (index + 1, reason))?;
        record.push(entry);
    }
    Ok(record)
}

pub(super) fn record_text(record: &[Recorded]) -> String {
    record.iter().fold(String::new(), |mut text, entry| {
        if let Ok(line) = serde_json::to_string(entry) {
            text.push_str(&line);
            text.push('\n');
        }
        text
    })
}

pub(super) fn plan(lists: &[Listed], record: &[Recorded], folders: &[String]) -> Plan {
    let mut reference: Vec<Planned> = Vec::new();
    for listed in lists {
        if reference
            .iter()
            .any(|planned| planned.listed.id == listed.id)
        {
            continue;
        }
        let folder = folder_of(&listed.id, folders);
        let action = match (recorded(record, &listed.id), folder) {
            (Some(Recorded::Started { .. }), folder) => Action::Follow {
                folder: folder.cloned(),
            },
            (entry, Some(_)) => Action::Present {
                license: entry.map_or(UNKNOWN_LICENSE, Recorded::license).to_owned(),
            },
            (_, None) => Action::Download,
        };
        reference.push(Planned {
            listed: listed.clone(),
            action,
        });
    }
    let delete = record
        .iter()
        .filter(|entry| !lists.iter().any(|listed| same_id(&listed.id, entry.id())))
        .map(|entry| Delete {
            entry: entry.clone(),
            folder: match entry {
                Recorded::Started { .. } => {
                    ModId::parse(entry.id()).and_then(|id| folder_of(&id, folders).cloned())
                }
                Recorded::Downloaded { folder, .. } => Some(folder.clone()),
            },
        })
        .collect();
    Plan { reference, delete }
}

pub(super) fn answer(lines: &[Line]) -> String {
    if lines.is_empty() {
        return "No list has a Reference mod, and the record has no mod to delete.".to_owned();
    }
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        let _ = write!(
            text,
            "{} ({}), license {}: ",
            line.name, line.id, line.license
        );
        match &line.state {
            State::Present => text.push_str("present"),
            State::Downloaded => text.push_str("downloaded"),
            State::Downloading { percent } => {
                let _ = write!(text, "downloading {percent}%");
            }
            State::Deleted => text.push_str("deleted"),
            State::Failed { reason } => {
                let _ = write!(text, "failed: {reason}");
            }
        }
    }
    text
}

pub(super) fn parse_progress(answer: &Map<String, Value>) -> Progress {
    let text = |field| {
        answer
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or(UNKNOWN_LICENSE)
            .to_owned()
    };
    match answer.get("state").and_then(Value::as_str) {
        Some("searching") => Progress::Running { percent: 0 },
        Some("downloading") => Progress::Running {
            percent: answer
                .get("percent")
                .and_then(Value::as_u64)
                .map_or(0, |percent| u8::try_from(percent.min(100)).unwrap_or(100)),
        },
        Some("complete") => Progress::Complete {
            version: text("mod_version"),
            license: text("license"),
        },
        Some("unknown") => Progress::Unknown,
        Some("failed") => Progress::Failed {
            reason: answer
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("Workbench gave no reason")
                .to_owned(),
        },
        other => Progress::Failed {
            reason: format!(
                "the Handler script gave the download state {}, which the Tool does not know",
                other.map_or_else(|| "none".to_owned(), |state| format!("\"{state}\""))
            ),
        },
    }
}

pub(super) fn folder_of<'a>(id: &ModId, folders: &'a [String]) -> Option<&'a String> {
    folders.iter().find(|folder| id.names(folder))
}

pub(super) fn unknown_license() -> String {
    UNKNOWN_LICENSE.to_owned()
}

pub(super) fn set(record: &mut Vec<Recorded>, entry: Recorded) {
    record.retain(|kept| !kept.id().eq_ignore_ascii_case(entry.id()));
    record.push(entry);
}

pub(super) fn remove_started(record: &mut Vec<Recorded>, id: &ModId) {
    record.retain(|kept| !(matches!(kept, Recorded::Started { .. }) && same_id(id, kept.id())));
}

fn parse_record_line(line: &str) -> Result<Recorded, BadLine> {
    let entry: Recorded = serde_json::from_str(line).map_err(|err| BadLine::NotJson {
        detail: err.to_string(),
    })?;
    let id = ModId::parse(entry.id()).ok_or_else(|| BadLine::BadId {
        id: entry.id().to_owned(),
    })?;
    match &entry {
        Recorded::Started { name, .. } if name.trim().is_empty() => Err(BadLine::EmptyName),
        Recorded::Downloaded { folder, .. }
            if folder.contains(['/', '\\']) || folder.starts_with('.') || !id.names(folder) =>
        {
            Err(BadLine::BadFolder {
                folder: folder.clone(),
            })
        }
        Recorded::Started { .. } | Recorded::Downloaded { .. } => Ok(entry),
    }
}

fn recorded<'a>(record: &'a [Recorded], id: &ModId) -> Option<&'a Recorded> {
    record.iter().find(|entry| same_id(id, entry.id()))
}

fn same_id(id: &ModId, raw: &str) -> bool {
    id.0.eq_ignore_ascii_case(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_delete_download_present_and_follow() {
        let listed = |id: &str, name: &str| Listed {
            id: ModId::parse(id).unwrap(),
            name: name.to_owned(),
        };
        let downloaded = |id: &str, folder: &str| Recorded::Downloaded {
            id: id.to_owned(),
            folder: folder.to_owned(),
            version: "1.0.0".to_owned(),
            license: "MIT".to_owned(),
        };
        let started = |id: &str, name: &str| Recorded::Started {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        let lists = [
            listed("6AA81EE549F50CB7", "tvtLobby"),
            listed("6a09759015ffda26", "S3C_CameraFix"),
            listed("6AA81EE549F50CB7", "tvtLobby again"),
            listed("591AF5BDA9F7CE8B", "ByHand"),
            listed("1111111111111111", "Running"),
            listed("2222222222222222", "DoneAfterRestart"),
        ];
        let record = [
            downloaded("6AA81EE549F50CB7", "tvtLobby_6AA81EE549F50CB7"),
            downloaded("5965770215E93269", "OldMod_5965770215E93269"),
            started("1111111111111111", "Running"),
            started("2222222222222222", "DoneAfterRestart"),
            started("3333333333333333", "StartedOnDisk"),
            started("4444444444444444", "StartedNotOnDisk"),
        ];
        let folders = [
            "tvtLobby_6aa81ee549f50cb7".to_owned(),
            "_6A09759015FFDA26".to_owned(),
            "ByHand_591AF5BDA9F7CE8B".to_owned(),
            "DoneAfterRestart_2222222222222222".to_owned(),
            "StartedOnDisk_3333333333333333".to_owned(),
            "saves".to_owned(),
        ];

        let plan = plan(&lists, &record, &folders);

        let planned = |listed, action| Planned { listed, action };
        assert_eq!(
            plan,
            Plan {
                reference: vec![
                    planned(
                        listed("6AA81EE549F50CB7", "tvtLobby"),
                        Action::Present {
                            license: "MIT".to_owned()
                        }
                    ),
                    planned(
                        listed("6A09759015FFDA26", "S3C_CameraFix"),
                        Action::Download
                    ),
                    planned(
                        listed("591AF5BDA9F7CE8B", "ByHand"),
                        Action::Present {
                            license: "unknown".to_owned()
                        }
                    ),
                    planned(
                        listed("1111111111111111", "Running"),
                        Action::Follow { folder: None }
                    ),
                    planned(
                        listed("2222222222222222", "DoneAfterRestart"),
                        Action::Follow {
                            folder: Some("DoneAfterRestart_2222222222222222".to_owned())
                        }
                    ),
                ],
                delete: vec![
                    Delete {
                        entry: downloaded("5965770215E93269", "OldMod_5965770215E93269"),
                        folder: Some("OldMod_5965770215E93269".to_owned()),
                    },
                    Delete {
                        entry: started("3333333333333333", "StartedOnDisk"),
                        folder: Some("StartedOnDisk_3333333333333333".to_owned()),
                    },
                    Delete {
                        entry: started("4444444444444444", "StartedNotOnDisk"),
                        folder: None,
                    },
                ],
            }
        );
    }

    #[test]
    fn reads_back_the_record_that_it_writes() {
        let record = vec![
            Recorded::Started {
                id: "6A09759015FFDA26".to_owned(),
                name: "S3C_CameraFix".to_owned(),
            },
            Recorded::Downloaded {
                id: "6AA81EE549F50CB7".to_owned(),
                folder: "tvtLobby_6AA81EE549F50CB7".to_owned(),
                version: "1.0.0".to_owned(),
                license: "MIT".to_owned(),
            },
        ];

        let text = record_text(&record);

        assert_eq!(
            text,
            "{\"state\":\"started\",\"id\":\"6A09759015FFDA26\",\"name\":\"S3C_CameraFix\"}\n\
             {\"state\":\"downloaded\",\"id\":\"6AA81EE549F50CB7\",\
             \"folder\":\"tvtLobby_6AA81EE549F50CB7\",\"version\":\"1.0.0\",\"license\":\"MIT\"}\n"
        );
        assert_eq!(parse_record(&text).unwrap(), record);
    }

    #[test]
    fn refuses_a_record_folder_with_a_path_in_it() {
        let result = parse_record(
            r#"{"state":"downloaded","id":"5965770215E93269","folder":"../x_5965770215E93269","version":"1","license":"MIT"}"#,
        );

        assert!(matches!(result, Err((1, BadLine::BadFolder { .. }))));
    }
}
