use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use tokio::process::Command;

use super::bridge::Bridge;
use super::error::{ModTool, NoCleanup, NoProject, NoStart};
use super::install::install;
use super::project::{Project, listed_mods};
use super::settings::{Settings, Starter};
use super::steam::{find_install, steam_logged_in};
use super::{Error, Result};
use crate::host_path::windows_path;

const MAX_LOG_ERRORS: usize = 5;

pub(super) enum Launched {
    AlreadyRunning,

    Started { project: Project, steam: bool },

    StartedLauncher { steam: bool },
}

#[derive(Debug)]
pub(super) struct StartCommand {
    pub(super) workbench: String,

    pub(super) game: String,

    pub(super) gproj: Option<String>,

    pub(super) addons: Option<String>,
}

pub(super) async fn launch(bridge: &Bridge, wanted: Option<&str>) -> Result<Launched> {
    match bridge.scripts_compiled().await {
        Err(Error::NotRunning { .. }) => {}
        Ok(_) => return Ok(Launched::AlreadyRunning),
        Err(error) => return Err(error),
    }
    let settings = bridge.settings();
    let install_folders = find_install(settings.steam.as_deref()).await?;
    let project = choose(mods(bridge)?, wanted)?;
    let steam = ensure_steam(settings, &install_folders.steam).await?;
    if let Some(project) = &project {
        install(&project.folder)?;
    }
    let command = StartCommand {
        workbench: install_folders.workbench,
        game: install_folders.game,
        gproj: project.as_ref().map(|project| project.gproj.clone()),
        addons: settings
            .downloads
            .as_deref()
            .map(|downloads| format!(r"{}\addons", windows_path(downloads))),
    };
    start(&settings.starter, &command)
        .await
        .map_err(|err| NoStart::StartFailed { err })?;
    let Some(project) = project else {
        return Ok(Launched::StartedLauncher { steam });
    };
    wait_for_scripts(bridge).await?;
    if !bridge.loaded_projects().await?.contains(&project.id) {
        return Err(NoStart::NotLoaded {
            id: project.id,
            errors: log_errors(&settings.documents()?),
        }
        .into());
    }
    Ok(Launched::Started { project, steam })
}

pub(super) fn find_mod(bridge: &Bridge, wanted: &str) -> Result<Project> {
    let mods = mods(bridge)?;
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return Err(NoCleanup::ModRequired {
            names: names(&mods),
        }
        .into());
    }
    named(mods, wanted, ModTool::Cleanup)
}

#[cfg(test)]
pub(super) struct FakeWindows {
    pub(super) start_workbench: Box<dyn Fn(&StartCommand) + Send + Sync>,

    pub(super) steam_logged_in: std::sync::atomic::AtomicBool,

    pub(super) steam_logs_in: bool,

    pub(super) steam_starts: std::sync::Mutex<Vec<String>>,
}

fn mods(bridge: &Bridge) -> Result<Vec<Project>> {
    let documents = match bridge.settings().documents() {
        Ok(documents) => documents,
        Err(Error::DocumentsNotFound) => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    match listed_mods(&documents) {
        Err(Error::NoProject {
            reason: NoProject::NoList { .. },
        }) => Ok(Vec::new()),
        listed => listed,
    }
}

fn choose(mods: Vec<Project>, wanted: Option<&str>) -> Result<Option<Project>> {
    let Some(wanted) = wanted.map(str::trim).filter(|wanted| !wanted.is_empty()) else {
        return match mods.len() {
            0 => Ok(None),
            1 => Ok(mods.into_iter().next()),
            _ => Err(NoStart::ChooseMod {
                names: names(&mods),
            }
            .into()),
        };
    };
    named(mods, wanted, ModTool::Launch).map(Some)
}

fn named(mods: Vec<Project>, wanted: &str, tool: ModTool) -> Result<Project> {
    let names = names(&mods);
    let is_wanted = |project: &Project| {
        project.id.eq_ignore_ascii_case(wanted)
            || project
                .folder
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
    };
    mods.into_iter().find(is_wanted).ok_or_else(|| {
        NoStart::UnknownMod {
            tool,
            wanted: wanted.to_owned(),
            names,
        }
        .into()
    })
}

fn names(mods: &[Project]) -> Vec<String> {
    mods.iter().map(|project| project.id.clone()).collect()
}

async fn ensure_steam(settings: &Settings, exe: &str) -> Result<bool> {
    if logged_in(&settings.starter).await {
        return Ok(false);
    }
    start_steam(&settings.starter, exe)
        .await
        .map_err(|err| NoStart::SteamStartFailed { err })?;
    let deadline = Instant::now() + settings.steam_timeout;
    loop {
        tokio::time::sleep(settings.poll_interval).await;
        if logged_in(&settings.starter).await {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            let secs = settings.steam_timeout.as_secs();
            return Err(NoStart::NoSteamLogin { secs }.into());
        }
    }
}

async fn logged_in(starter: &Starter) -> bool {
    match starter {
        Starter::PowerShell => steam_logged_in().await,
        #[cfg(test)]
        Starter::Test(windows) => windows
            .steam_logged_in
            .load(std::sync::atomic::Ordering::SeqCst),
    }
}

async fn start_steam(starter: &Starter, exe: &str) -> std::io::Result<()> {
    match starter {
        Starter::PowerShell => {
            powershell(&format!(
                "Start-Process -FilePath {} -ArgumentList '-silent'",
                quote(exe)
            ))
            .await
        }
        #[cfg(test)]
        Starter::Test(windows) => {
            windows.steam_starts.lock().unwrap().push(exe.to_owned());
            if windows.steam_logs_in {
                windows
                    .steam_logged_in
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
            Ok(())
        }
    }
}

async fn start(starter: &Starter, command: &StartCommand) -> std::io::Result<()> {
    match starter {
        Starter::PowerShell => powershell(&start_script(command)).await,
        #[cfg(test)]
        Starter::Test(windows) => {
            (windows.start_workbench)(command);
            Ok(())
        }
    }
}

async fn powershell(script: &str) -> std::io::Result<()> {
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(script)
        .status()
        .await?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "PowerShell ended with {status}"
        )))
    }
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn start_script(command: &StartCommand) -> String {
    let mut script = format!(
        "Start-Process -FilePath {} -WorkingDirectory {}",
        quote(&command.workbench),
        quote(&command.game)
    );
    let mut arguments = Vec::new();
    for (option, path) in [("-gproj", &command.gproj), ("-addonsDir", &command.addons)] {
        if let Some(path) = path {
            arguments.push(quote(option));
            arguments.push(quote(&format!("\"{path}\"")));
        }
    }
    if !arguments.is_empty() {
        let _ = write!(script, " -ArgumentList {}", arguments.join(","));
    }
    script
}

fn log_errors(documents: &Path) -> Vec<String> {
    let newest = fs::read_dir(documents.join("logs"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .max();
    let Some(text) = newest.and_then(|folder| fs::read_to_string(folder.join("error.log")).ok())
    else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| Some(line.split_once("(E): ")?.1.trim().to_owned()))
        .take(MAX_LOG_ERRORS)
        .collect()
}

async fn wait_for_scripts(bridge: &Bridge) -> Result<()> {
    let settings = bridge.settings();
    let deadline = Instant::now() + settings.start_timeout;
    let mut answered = false;
    loop {
        match bridge.scripts_compiled().await {
            Ok(true) => return Ok(()),
            Ok(false) => answered = true,
            Err(
                Error::NotRunning { .. } | Error::ConnectionLost { .. } | Error::NoAnswer { .. },
            ) => {}
            Err(error) => return Err(error),
        }
        if Instant::now() >= deadline {
            let secs = settings.start_timeout.as_secs();
            let reason = if answered {
                NoStart::NotCompiled { secs }
            } else {
                NoStart::NoNetApi { secs }
            };
            return Err(reason.into());
        }
        tokio::time::sleep(settings.poll_interval).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_start_command_that_powershell_reads_as_one_path() {
        let command = StartCommand {
            workbench: r"D:\Games\steamapps\common\Arma Reforger Tools\Workbench\ArmaReforgerWorkbenchSteamDiag.exe".to_owned(),
            game: r"D:\Games\steamapps\common\Arma Reforger".to_owned(),
            gproj: Some("D:/Mods/Bob's Mod/addon.gproj".to_owned()),
            addons: Some(r"D:\Downloaded Mods\addons".to_owned()),
        };

        assert_eq!(
            start_script(&command),
            r#"Start-Process -FilePath 'D:\Games\steamapps\common\Arma Reforger Tools\Workbench\ArmaReforgerWorkbenchSteamDiag.exe' -WorkingDirectory 'D:\Games\steamapps\common\Arma Reforger' -ArgumentList '-gproj','"D:/Mods/Bob''s Mod/addon.gproj"','-addonsDir','"D:\Downloaded Mods\addons"'"#
        );
    }
}
