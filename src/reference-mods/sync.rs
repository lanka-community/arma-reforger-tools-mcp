use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::error::{BadLine, RecordStep};
use super::plan::{
    Action, Delete, Line, Listed, ModId, Planned, Progress, Recorded, State, answer, folder_of,
    parse_line, parse_progress, parse_record, plan, record_text, remove_started, set, unknown,
};
use super::{Error, Result};
use crate::host_path::host_path;
use crate::workbench::BridgeCalls;
use crate::workbench_documents::workbench_documents;

pub(super) const MODS_SETTING: &str = "REFORGER_MODS_PATH";

pub(super) const LIST_FILE: &str = "reference-mods.jsonl";

const RECORD_FILE: &str = ".reference-mods.jsonl";

pub(super) struct Settings {
    pub(super) mods: Option<String>,
    pub(super) documents: Option<String>,
}

impl Settings {
    pub(super) fn from_env() -> Self {
        let read = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        Self {
            mods: read(MODS_SETTING),
            documents: read(crate::workbench_documents::DOCUMENTS_SETTING),
        }
    }
}

pub(super) struct Wait {
    pub(super) poll: Duration,

    pub(super) total: Duration,
}

impl Wait {
    pub(super) fn workshop() -> Self {
        Self {
            poll: Duration::from_secs(2),
            total: Duration::from_secs(30),
        }
    }
}

pub(super) async fn sync(
    settings: &Settings,
    bridge: &BridgeCalls<'_>,
    wait: &Wait,
    cancel: CancellationToken,
) -> Result<String> {
    let mods = settings.mods.clone();
    let documents = settings.documents.clone();
    let clean_cancel = cancel.clone();
    let Cleaned {
        reference,
        deleted,
        addons,
        mut record,
    } = blocking(move || clean(mods.as_deref(), documents.as_deref(), &clean_cancel)).await?;

    let mut states: Vec<Option<State>> = Vec::new();
    let mut known: BTreeMap<usize, Known> = BTreeMap::new();
    let mut started_any = false;
    let deadline = Instant::now() + wait.total;
    for (index, planned) in reference.iter().enumerate() {
        let id = &planned.listed.id;
        let state = match first_step(bridge, wait, deadline, planned).await {
            Step::Present => Some(State::Present),
            Step::Known(now) => {
                known.insert(index, now);
                None
            }
            Step::Start => match bridge.call("reference_download", id_param(id)).await {
                Ok(_) => {
                    set(
                        &mut record,
                        Recorded::Started {
                            id: id.to_string(),
                            name: planned.listed.name.clone(),
                        },
                    );
                    started_any = true;
                    known.insert(index, Known::Answer(Progress::Running { percent: 0 }));
                    None
                }
                Err(error) => Some(State::Failed {
                    reason: error.to_string(),
                }),
            },
        };
        states.push(state);
    }
    if started_any {
        let file = addons.join(RECORD_FILE);
        let kept = record.clone();
        blocking(move || write_record(RecordStep::Starts, &file, &kept)).await?;
    }

    wait_for(bridge, wait, deadline, &reference, &mut known).await;
    let ids: BTreeMap<usize, ModId> = known
        .keys()
        .filter_map(|&index| Some((index, reference.get(index)?.listed.id.clone())))
        .collect();
    let mut settled = blocking(move || settle(&addons, record, &ids, known, &cancel)).await?;

    let mut lines = Vec::new();
    for (index, planned) in reference.iter().enumerate() {
        let (license, state) = match (
            states.get_mut(index).and_then(Option::take),
            &planned.action,
        ) {
            (Some(state), Action::Present { license }) => (license.clone(), state),
            (Some(state), _) => (unknown(), state),
            (None, _) => settled.remove(&index).unwrap_or_else(|| {
                (
                    unknown(),
                    State::Failed {
                        reason: "the Tool got no progress of the download".to_owned(),
                    },
                )
            }),
        };
        lines.push(line(&planned.listed, license, state));
    }
    lines.extend(deleted);
    Ok(answer(&lines))
}

struct Cleaned {
    reference: Vec<Planned>,

    deleted: Vec<Line>,

    addons: PathBuf,

    record: Vec<Recorded>,
}

fn clean(
    mods: Option<&str>,
    documents: Option<&str>,
    cancel: &CancellationToken,
) -> Result<Cleaned> {
    let mods = mods.ok_or(Error::ModsNotSet).map(host_path)?;
    if !mods.is_dir() {
        return Err(Error::ModsNotFolder { folder: mods });
    }
    let addons = workbench_documents(documents)
        .ok_or(Error::DocumentsNotFound)?
        .join("addons");
    let lists = read_lists(&mods, cancel)?;
    let record_file = addons.join(RECORD_FILE);
    let mut record = read_record(&record_file)?;
    let folders = folder_names(&addons)?;

    let plan = plan(&lists, &record, &folders);

    let mut deleted = Vec::new();
    for Delete { entry, folder } in &plan.delete {
        if cancel.is_cancelled() {
            break;
        }
        let state = folder
            .as_ref()
            .map_or(State::Deleted, |folder| delete(&addons.join(folder)));
        if matches!(state, State::Deleted) {
            record.retain(|kept| kept != entry);
        }
        deleted.push(Line {
            name: entry.name().to_owned(),
            id: entry.id().to_ascii_uppercase(),
            license: entry.license().to_owned(),
            state,
        });
    }
    if deleted
        .iter()
        .any(|line| matches!(line.state, State::Deleted))
    {
        write_record(RecordStep::Deletes, &record_file, &record)?;
    }
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(Cleaned {
        reference: plan.reference,
        deleted,
        addons,
        record,
    })
}

enum Known {
    Answer(Progress),

    NoAnswer { reason: String },
}

enum Step {
    Present,

    Start,

    Known(Known),
}

async fn first_step(
    bridge: &BridgeCalls<'_>,
    wait: &Wait,
    deadline: Instant,
    planned: &Planned,
) -> Step {
    let folder = match &planned.action {
        Action::Present { .. } => return Step::Present,
        Action::Download => return Step::Start,
        Action::Follow { folder } => folder,
    };
    let now = ask(bridge, &planned.listed.id, deadline)
        .await
        .unwrap_or_else(|| Known::NoAnswer {
            reason: format!(
                "Workbench did not answer the progress question within the wait of {} seconds",
                wait.total.as_secs()
            ),
        });
    match (now, folder) {
        (Known::Answer(Progress::Unknown), Some(_)) => {
            Step::Known(Known::Answer(Progress::Complete {
                version: unknown(),
                license: unknown(),
            }))
        }
        (Known::Answer(Progress::Unknown), None) => Step::Start,
        (now, _) => Step::Known(now),
    }
}

async fn ask(bridge: &BridgeCalls<'_>, id: &ModId, deadline: Instant) -> Option<Known> {
    let call = bridge.call("reference_progress", id_param(id));
    let known = match tokio::time::timeout_at(deadline, call).await.ok()? {
        Ok(answer) => Known::Answer(parse_progress(&answer)),
        Err(error) => Known::NoAnswer {
            reason: error.to_string(),
        },
    };
    Some(known)
}

async fn wait_for(
    bridge: &BridgeCalls<'_>,
    wait: &Wait,
    deadline: Instant,
    reference: &[Planned],
    known: &mut BTreeMap<usize, Known>,
) {
    loop {
        for (&index, now) in known.iter_mut() {
            if !matches!(now, Known::Answer(Progress::Running { .. })) {
                continue;
            }
            let Some(planned) = reference.get(index) else {
                continue;
            };
            let Some(answer) = ask(bridge, &planned.listed.id, deadline).await else {
                return;
            };
            *now = answer;
        }
        let running = known
            .values()
            .any(|now| matches!(now, Known::Answer(Progress::Running { .. })));
        if !running || Instant::now() + wait.poll > deadline {
            return;
        }
        tokio::time::sleep(wait.poll).await;
    }
}

fn settle(
    addons: &Path,
    mut record: Vec<Recorded>,
    ids: &BTreeMap<usize, ModId>,
    known: BTreeMap<usize, Known>,
    cancel: &CancellationToken,
) -> Result<BTreeMap<usize, (String, State)>> {
    let before = record.clone();
    let folders = folder_names(addons)?;
    let mut settled = BTreeMap::new();
    for (index, now) in known {
        if cancel.is_cancelled() {
            break;
        }
        let Some(id) = ids.get(&index) else {
            continue;
        };
        let end = match now {
            Known::Answer(Progress::Running { percent }) => {
                (unknown(), State::Downloading { percent })
            }
            Known::Answer(Progress::Complete { version, license }) => {
                if let Some(folder) = folder_of(id, &folders) {
                    set(
                        &mut record,
                        Recorded::Downloaded {
                            id: id.to_string(),
                            folder: folder.clone(),
                            version,
                            license: license.clone(),
                        },
                    );
                    (license, State::Downloaded)
                } else {
                    remove_started(&mut record, id);
                    let reason = format!(
                        "Workbench says that the download is complete, but addons has no folder \
                         <Name>_{id}"
                    );
                    (unknown(), State::Failed { reason })
                }
            }
            Known::Answer(Progress::Failed { reason }) => {
                remove_started(&mut record, id);
                (unknown(), State::Failed { reason })
            }
            Known::Answer(Progress::Unknown) => (
                unknown(),
                State::Failed {
                    reason: "Workbench no longer knows this download, for example because it \
                             loaded the scripts again. Call again."
                        .to_owned(),
                },
            ),
            Known::NoAnswer { reason } => (unknown(), State::Failed { reason }),
        };
        settled.insert(index, end);
    }
    if record != before {
        write_record(RecordStep::Ends, &addons.join(RECORD_FILE), &record)?;
    }
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(settled)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Stopped)?
}

fn id_param(id: &ModId) -> Map<String, Value> {
    let mut params = Map::new();
    params.insert("id".to_owned(), Value::from(id.to_string()));
    params
}

fn read_lists(mods: &Path, cancel: &CancellationToken) -> Result<Vec<Listed>> {
    let mut repos: Vec<PathBuf> = fs::read_dir(mods)
        .map_err(|err| Error::ReadFailed {
            path: mods.to_owned(),
            err,
        })?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    repos.sort();
    let mut lists = Vec::new();
    for repo in repos {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let file = repo.join(LIST_FILE);
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(err) if err.kind() == ErrorKind::NotFound => continue,
            Err(err) => return Err(Error::ReadFailed { path: file, err }),
        };
        for (index, line) in text.lines().enumerate() {
            let listed = parse_line(line).map_err(|reason| Error::BadListLine {
                file: file.clone(),
                line: index + 1,
                reason,
            })?;
            lists.extend(listed);
        }
    }
    Ok(lists)
}

fn read_record(file: &Path) -> Result<Vec<Recorded>> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(Error::ReadFailed {
                path: file.to_owned(),
                err,
            });
        }
    };
    parse_record(&text).map_err(|(line, reason): (usize, BadLine)| Error::BadRecordLine {
        file: file.to_owned(),
        line,
        reason,
    })
}

fn folder_names(addons: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(addons) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(Error::ReadFailed {
                path: addons.to_owned(),
                err,
            });
        }
    };
    Ok(entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .path()
                .is_dir()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect())
}

fn delete(folder: &Path) -> State {
    match fs::symlink_metadata(folder) {
        Err(err) if err.kind() == ErrorKind::NotFound => State::Deleted,
        Err(err) => State::Failed {
            reason: format!("could not read {}: {err}", folder.display()),
        },
        Ok(meta) if !meta.is_dir() => State::Failed {
            reason: format!(
                "{} is not a folder, so the Tool did not delete it",
                folder.display()
            ),
        },
        Ok(_) => match fs::remove_dir_all(folder) {
            Ok(()) => State::Deleted,
            Err(err) => State::Failed {
                reason: format!("could not delete {}: {err}", folder.display()),
            },
        },
    }
}

fn write_record(step: RecordStep, file: &Path, record: &[Recorded]) -> Result<()> {
    let temp = file.with_extension("jsonl.tmp");
    record_text(record)
        .map_err(std::io::Error::from)
        .and_then(|text| fs::write(&temp, text))
        .and_then(|()| fs::rename(&temp, file))
        .map_err(|err| Error::WriteRecord {
            step,
            file: file.to_owned(),
            err,
        })
}

fn line(listed: &Listed, license: String, state: State) -> Line {
    Line {
        name: listed.name.clone(),
        id: listed.id.to_string(),
        license,
        state,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn deletes_nothing_after_a_cancel() {
        let mods = TempDir::new().unwrap();
        let documents = TempDir::new().unwrap();
        let addons = documents.path().join("addons");
        let folder = addons.join("OldMod_5965770215E93269");
        fs::create_dir_all(&folder).unwrap();
        let record = "{\"state\":\"downloaded\",\"id\":\"5965770215E93269\",\"folder\":\"OldMod_5965770215E93269\",\
                      \"version\":\"1.0.0\",\"license\":\"MIT\"}\n";
        fs::write(addons.join(RECORD_FILE), record).unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();

        let result = clean(mods.path().to_str(), documents.path().to_str(), &cancel);

        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(folder.is_dir());
        assert_eq!(
            fs::read_to_string(addons.join(RECORD_FILE)).unwrap(),
            record
        );
    }
}
