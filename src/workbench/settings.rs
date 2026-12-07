use std::fmt;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;

use super::{Error, Result};
use crate::workbench_documents::{DOCUMENTS_SETTING, workbench_documents};
use crate::wsl::{is_wsl, windows_host};

pub(super) const HOST_SETTING: &str = "REFORGER_WORKBENCH_HOST";

pub(super) const PORT_SETTING: &str = "REFORGER_WORKBENCH_PORT";

pub(super) const DOWNLOADS_SETTING: &str = "REFORGER_WORKBENCH_PROFILE_PATH";

const DEFAULT_PORT: u16 = 5775;

pub(super) struct Settings {
    pub(super) host: Option<String>,

    pub(super) port: Port,

    pub(super) documents: Option<String>,

    pub(super) downloads: Option<String>,

    pub(super) connect_timeout: Duration,

    pub(super) answer_timeout: Duration,

    pub(super) reload_timeout: Duration,

    pub(super) steam: Option<String>,

    pub(super) starter: Starter,

    pub(super) steam_timeout: Duration,

    pub(super) start_timeout: Duration,

    pub(super) close_timeout: Duration,

    pub(super) poll_interval: Duration,
}

pub(super) enum Starter {
    PowerShell,

    #[cfg(test)]
    Test(std::sync::Arc<super::launch::FakeWindows>),
}

pub(super) enum Port {
    Valid(u16),

    Invalid(String),
}

#[derive(Debug)]
pub(crate) struct Address {
    pub(super) host: String,
    pub(super) port: u16,
}

impl Settings {
    pub(super) fn from_env() -> Self {
        let read = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        Self {
            host: read(HOST_SETTING),
            port: Port::parse(read(PORT_SETTING).as_deref()),
            documents: read(DOCUMENTS_SETTING),
            downloads: read(DOWNLOADS_SETTING),
            connect_timeout: Duration::from_secs(3),
            answer_timeout: Duration::from_secs(10),
            reload_timeout: Duration::from_secs(120),
            steam: None,
            starter: Starter::PowerShell,
            steam_timeout: Duration::from_secs(120),
            start_timeout: Duration::from_secs(180),
            close_timeout: Duration::from_secs(30),
            poll_interval: Duration::from_secs(2),
        }
    }

    pub(super) fn address(&self) -> Result<Address> {
        let port = match &self.port {
            Port::Valid(port) => *port,
            Port::Invalid(value) => {
                return Err(Error::BadPort {
                    value: value.clone(),
                });
            }
        };
        let host = match self.host.as_deref() {
            Some(host) => host.trim().to_owned(),
            None if is_wsl() => windows_host().ok_or(Error::NoWindowsHost)?.to_string(),
            None => Ipv4Addr::LOCALHOST.to_string(),
        };
        Ok(Address { host, port })
    }

    pub(super) fn documents(&self) -> Result<PathBuf> {
        workbench_documents(self.documents.as_deref()).ok_or(Error::DocumentsNotFound)
    }
}

impl Port {
    pub(super) fn parse(raw: Option<&str>) -> Self {
        let Some(raw) = raw else {
            return Self::Valid(DEFAULT_PORT);
        };
        match raw.trim().parse() {
            Ok(port) if port != 0 => Self::Valid(port),
            _ => Self::Invalid(raw.to_owned()),
        }
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}
