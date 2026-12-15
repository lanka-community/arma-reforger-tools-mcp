use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value};

use super::error::Garbled;
use super::install::{CONTENT_HASH, HANDLER_FUNC, install};
use super::net::{self, Answer, Wait};
use super::project::{Project, open_project};
use super::settings::Settings;
use super::{Error, Result};

const LOADED_PROJECTS_FUNC: &str = "GetLoadedProjects";

const RELOAD_FUNC: &str = "ReloadScripts";

const RUNNING_FUNC: &str = "IsWorkbenchRunning";

pub(super) const PING: &str = "ping";

const COMPILE_FAILED: &str = "Compilation failed";

pub struct Bridge {
    settings: Settings,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Setup {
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

    pub async fn call(
        &self,
        action: &str,
        params: Map<String, Value>,
    ) -> Result<(Map<String, Value>, Setup)> {
        let (pong, setup) = self.load_current_handler_script().await?;
        if action == PING {
            return Ok((pong, setup));
        }
        match self.call_handler_script(action, params).await? {
            HandlerScript::Current(answer) => Ok((answer?, setup)),
            HandlerScript::Missing | HandlerScript::Old(_) => Err(Error::HandlerReplaced),
        }
    }

    async fn load_current_handler_script(&self) -> Result<(Map<String, Value>, Setup)> {
        let old = match self.call_handler_script(PING, Map::new()).await? {
            HandlerScript::Current(pong) => return Ok((pong?, Setup::Loaded)),
            HandlerScript::Missing => None,
            HandlerScript::Old(old) => Some(old),
        };
        let file = self.install_and_reload().await?;
        let pong = match self.call_handler_script(PING, Map::new()).await? {
            HandlerScript::Current(pong) => pong?,
            HandlerScript::Missing | HandlerScript::Old(_) => {
                return Err(Error::HandlerNotLoaded { file });
            }
        };
        let setup = match old {
            None => Setup::Installed { file },
            Some(old) => Setup::Updated { file, old },
        };
        Ok((pong, setup))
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

    async fn install_and_reload(&self) -> Result<PathBuf> {
        let file = install(&self.open_project().await?.folder)?;
        match self
            .call_func(RELOAD_FUNC, self.settings.reload_timeout)
            .await
        {
            Ok(Answer::Ok(_)) => Ok(file),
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
