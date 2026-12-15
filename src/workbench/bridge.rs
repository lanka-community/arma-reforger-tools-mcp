use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Map, Value};

use super::error::Garbled;
use super::install::{CONTENT_HASH, HANDLER_FUNC, install};
use super::net::{self, Answer, Wait};
use super::project::{Project, open_project};
use super::settings::Settings;
use super::{Error, Result};
use crate::mcp::Answer as ToolAnswer;

const LOADED_PROJECTS_FUNC: &str = "GetLoadedProjects";

const RELOAD_FUNC: &str = "ReloadScripts";

const RUNNING_FUNC: &str = "IsWorkbenchRunning";

const PING: &str = "ping";

const COMPILE_FAILED: &str = "Compilation failed";

pub(super) const SCRIPT_REPLACED_NOTE: &str = "Note: Workbench had another Handler script, so the bridge \
    copied the script of this server into the open mod and asked Workbench to reload the scripts. \
    The other script can come from another version of this plugin, or from another server that uses \
    the same Workbench. A reload clears the downloads that the Handler script knew. If \
    reference_sync has a download that is not complete, call reference_sync again: when Workbench \
    no longer knows the download and addons has no folder of the mod, it starts the download \
    again. If this note comes back, check if another Claude Code session uses this Workbench, and \
    close that session.";

pub struct Bridge {
    settings: Settings,
}

pub struct BridgeCalls<'a> {
    bridge: &'a Bridge,
    replaced_another_script: AtomicBool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Setup {
    Loaded,

    Installed { file: PathBuf },

    Updated { file: PathBuf, old: String },
}

impl Bridge {
    pub fn from_env() -> Self {
        Self::new(Settings::from_env())
    }

    pub(super) fn new(settings: Settings) -> Self {
        Self { settings }
    }

    #[cfg(test)]
    pub fn for_test(port: u16, documents: &std::path::Path) -> Self {
        let mut settings = Settings::from_env();
        settings.host = Some("127.0.0.1".to_owned());
        settings.port = super::settings::Port::Valid(port);
        settings.documents = Some(documents.to_string_lossy().into_owned());
        settings.connect_timeout = Duration::from_secs(2);
        settings.answer_timeout = Duration::from_millis(300);
        settings.reload_timeout = Duration::from_secs(2);
        Self::new(settings)
    }

    #[cfg(test)]
    pub fn handler_script_for_test() -> &'static str {
        &super::install::HANDLER_SCRIPT
    }

    pub async fn tool_answer<E: Display>(
        &self,
        work: impl AsyncFnOnce(&BridgeCalls<'_>) -> core::result::Result<String, E>,
    ) -> ToolAnswer {
        let calls = BridgeCalls {
            bridge: self,
            replaced_another_script: AtomicBool::new(false),
        };
        let result = work(&calls).await;
        let note = if calls.replaced_another_script.load(Ordering::Relaxed) {
            format!("\n\n{SCRIPT_REPLACED_NOTE}")
        } else {
            String::new()
        };
        result
            .map(|text| format!("{text}{note}"))
            .map_err(|error| format!("{error}{note}"))
    }

    pub(super) fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(super) async fn scripts_compiled(&self) -> Result<bool> {
        match self
            .call_func(RUNNING_FUNC, self.settings.answer_timeout)
            .await?
        {
            Answer::Ok(answer) => Ok(answer
                .get("ScriptsCompiled")
                .and_then(Value::as_bool)
                .ok_or(Garbled::NoField {
                    field: "ScriptsCompiled",
                })?),
            Answer::UndefinedFunc => Err(Error::WorkbenchFailed {
                func: RUNNING_FUNC,
                status: "Undefined API func".to_owned(),
            }),
        }
    }

    pub(super) async fn open_project(&self) -> Result<Project> {
        let loaded = self.loaded_projects().await?;
        open_project(&self.settings.documents()?, &loaded)
    }

    pub(super) async fn loaded_projects(&self) -> Result<Vec<String>> {
        let answer = match self
            .call_func(LOADED_PROJECTS_FUNC, self.settings.answer_timeout)
            .await?
        {
            Answer::Ok(answer) => answer,
            Answer::UndefinedFunc => {
                return Err(Error::WorkbenchFailed {
                    func: LOADED_PROJECTS_FUNC,
                    status: "Undefined API func".to_owned(),
                });
            }
        };
        Ok(answer
            .get("Loaded Projects")
            .and_then(Value::as_array)
            .ok_or(Garbled::NoField {
                field: "Loaded Projects",
            })?
            .iter()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect())
    }
}

impl BridgeCalls<'_> {
    pub async fn call(
        &self,
        action: &str,
        params: Map<String, Value>,
    ) -> Result<Map<String, Value>> {
        self.load_current_handler_script().await?;
        match self.bridge.call_handler_script(action, params).await? {
            HandlerScript::Current(answer) => answer,
            HandlerScript::Missing | HandlerScript::Old(_) => Err(Error::HandlerReplaced),
        }
    }

    pub(super) async fn load_current_handler_script(&self) -> Result<Setup> {
        let old = match self.bridge.call_handler_script(PING, Map::new()).await? {
            HandlerScript::Current(pong) => return pong.map(|_| Setup::Loaded),
            HandlerScript::Missing => None,
            HandlerScript::Old(old) => Some(old),
        };
        let file = install(&self.bridge.open_project().await?.folder)?;
        if old.is_some() {
            self.replaced_another_script.store(true, Ordering::Relaxed);
        }
        self.bridge.reload(&file).await?;
        match self.bridge.call_handler_script(PING, Map::new()).await? {
            HandlerScript::Current(pong) => pong?,
            HandlerScript::Missing | HandlerScript::Old(_) => {
                return Err(Error::HandlerNotLoaded { file });
            }
        };
        Ok(match old {
            None => Setup::Installed { file },
            Some(old) => Setup::Updated { file, old },
        })
    }
}

enum HandlerScript {
    Current(Result<Map<String, Value>>),
    Missing,
    Old(String),
}

impl Bridge {
    async fn call_handler_script(
        &self,
        action: &str,
        mut params: Map<String, Value>,
    ) -> Result<HandlerScript> {
        params.insert("action".to_owned(), Value::from(action));
        let wait = self.wait(self.settings.answer_timeout);
        let answer = match net::call(self.settings.address()?, HANDLER_FUNC, params, wait).await? {
            Answer::Ok(answer) => answer,
            Answer::UndefinedFunc => return Ok(HandlerScript::Missing),
        };
        let version = answer
            .get("version")
            .and_then(Value::as_str)
            .ok_or(Garbled::NoField { field: "version" })?;
        let content_hash = answer.get("content_hash").and_then(Value::as_str);
        if content_hash != Some(CONTENT_HASH.as_str()) {
            return Ok(HandlerScript::Old(version.to_owned()));
        }
        Ok(HandlerScript::Current(
            match answer.get("error").and_then(Value::as_str) {
                Some(message) if !message.is_empty() => Err(Error::HandlerFailed {
                    message: message.to_owned(),
                }),
                _ => Ok(answer),
            },
        ))
    }

    async fn reload(&self, file: &Path) -> Result<()> {
        let file = file.to_owned();
        match self
            .call_func(RELOAD_FUNC, self.settings.reload_timeout)
            .await
        {
            Ok(Answer::Ok(_)) => Ok(()),
            Ok(Answer::UndefinedFunc) => Err(Error::HandlerNotLoaded { file }),
            Err(Error::WorkbenchFailed { status, .. }) if status == COMPILE_FAILED => {
                Err(Error::CompileFailed { file })
            }
            Err(error) => Err(error),
        }
    }

    async fn call_func(&self, func: &'static str, answer: Duration) -> Result<Answer> {
        net::call(
            self.settings.address()?,
            func,
            Map::new(),
            self.wait(answer),
        )
        .await
    }

    fn wait(&self, answer: Duration) -> Wait {
        Wait {
            connect: self.settings.connect_timeout,
            answer,
        }
    }
}
