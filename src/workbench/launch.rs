use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Instant;

use tokio::process::Command;

use super::bridge::Bridge;
use super::error::{NoPowerShell, NoStart, Unusable};
use super::install::install;
use super::mod_lookup::{Choice, Lookup, choose};
use super::project::Project;
use super::project_list::add_to_list;
use super::settings::{Settings, Starter};
use super::steam::{SteamUser, find_install, steam_user, workbench_runs};
use super::{Error, Result};
use crate::host_path::windows_path;

const MAX_LOG_ERRORS: usize = 5;

pub(super) enum Launched {
    AlreadyRunning {
        not_opened: Option<String>,
    },

    Started {
        project: Project,
        steam: bool,
        added: Option<PathBuf>,
    },

    StartedLauncher {
        steam: bool,
        unusable: Vec<Unusable>,
    },
}

#[derive(Debug)]
pub(super) struct StartCommand {
    pub(super) workbench: String,

    pub(super) game: String,

    pub(super) gproj: Option<String>,

    pub(super) addons: Option<String>,
}

pub(super) struct Wanted<'a> {
    pub(super) name: Option<&'a str>,

    pub(super) gproj: Option<&'a str>,
}

pub(super) async fn launch(bridge: &Bridge, wanted: Wanted<'_>) -> Result<Lookup<Launched>> {
    let choice = match choose(bridge, wanted.name, wanted.gproj)? {
        Ok(choice) => choice,
        Err(wrong) => return Ok(Err(wrong)),
    };
    match bridge.scripts_compiled().await {
        Err(Error::NotRunning { .. }) => {}
        Ok(_) => {
            let not_opened = match choice {
                Choice::Unlisted(project) => Some(project.gproj),
                Choice::Listed(_) | Choice::NoMods { .. } => None,
            };
            return Ok(Ok(Launched::AlreadyRunning { not_opened }));
        }
        Err(error) => return Err(error),
    }
    let settings = bridge.settings();
    ensure_no_workbench(&settings.starter).await?;
    let install_folders = find_install(settings.steam.as_deref()).await?;
    let (steam, user) = ensure_steam(settings, &install_folders.steam).await?;
    if steam {
        ensure_no_workbench(&settings.starter).await?;
    }
    let (project, added, unusable) = match choice {
        Choice::Listed(project) => (Some(project), None, Vec::new()),
        Choice::NoMods { unusable } => (None, None, unusable),
        Choice::Unlisted(project) => {
            let list = add_to_list(&settings.documents()?, user, &project.gproj)?;
            (Some(project), Some(list), Vec::new())
        }
    };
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
        return Ok(Ok(Launched::StartedLauncher { steam, unusable }));
    };
    wait_for_scripts(bridge).await?;
    if !bridge.loaded_projects().await?.contains(&project.id) {
        return Err(NoStart::NotLoaded {
            id: project.id,
            errors: log_errors(&settings.documents()?),
        }
        .into());
    }
    Ok(Ok(Launched::Started {
        project,
        steam,
        added,
    }))
}

#[cfg(test)]
pub(super) struct FakeWindows {
    pub(super) start_workbench: Box<dyn Fn(&StartCommand) + Send + Sync>,

    pub(super) steam_logged_in: std::sync::atomic::AtomicBool,

    pub(super) steam_logs_in: bool,

    pub(super) steam_starts: std::sync::Mutex<Vec<String>>,

    pub(super) powershell: FakePowerShell,

    pub(super) tasklist: super::steam::FakeTasklist,

    pub(super) workbench_process: super::close::FakeProcess,
}

#[cfg(test)]
pub(super) enum FakePowerShell {
    Works,

    NotStarted,

    Fails,
}

#[cfg(test)]
impl FakePowerShell {
    fn run(&self, script: impl FnOnce()) -> std::io::Result<ExitStatus> {
        use super::steam::ended_with;

        match self {
            Self::Works => {
                script();
                Ok(ended_with(0, "").status)
            }
            Self::NotStarted => Err(std::io::ErrorKind::NotFound.into()),
            Self::Fails => Ok(ended_with(1, "").status),
        }
    }
}

async fn ensure_no_workbench(starter: &Starter) -> Result<()> {
    let runs = workbench_runs(starter)
        .await
        .map_err(|err| NoStart::NoProcessList { err })?;
    if runs {
        Err(NoStart::WorkbenchOpen.into())
    } else {
        Ok(())
    }
}

async fn ensure_steam(settings: &Settings, exe: &str) -> Result<(bool, SteamUser)> {
    if let Some(user) = logged_in(&settings.starter).await? {
        return Ok((false, user));
    }
    start_steam(&settings.starter, exe)
        .await
        .map_err(|err| NoStart::SteamStartFailed { err })?;
    let deadline = Instant::now() + settings.steam_timeout;
    loop {
        tokio::time::sleep(settings.poll_interval).await;
        if let Some(user) = logged_in(&settings.starter).await? {
            return Ok((true, user));
        }
        if Instant::now() >= deadline {
            let secs = settings.steam_timeout.as_secs();
            return Err(NoStart::NoSteamLogin { secs }.into());
        }
    }
}

async fn logged_in(starter: &Starter) -> Result<Option<SteamUser>> {
    Ok(steam_user(starter)
        .await
        .map_err(|err| NoStart::NoSteamCheck { err })?)
}

async fn start_steam(starter: &Starter, exe: &str) -> core::result::Result<(), NoPowerShell> {
    let ended = match starter {
        Starter::PowerShell => {
            powershell(&format!(
                "Start-Process -FilePath {} -ArgumentList '-silent'",
                quote(exe)
            ))
            .await
        }
        #[cfg(test)]
        Starter::Test(windows) => windows.powershell.run(|| {
            windows.steam_starts.lock().unwrap().push(exe.to_owned());
            if windows.steam_logs_in {
                windows
                    .steam_logged_in
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }),
    };
    ensure_success(ended)
}

async fn start(
    starter: &Starter,
    command: &StartCommand,
) -> core::result::Result<(), NoPowerShell> {
    let ended = match starter {
        Starter::PowerShell => powershell(&start_script(command)).await,
        #[cfg(test)]
        Starter::Test(windows) => windows
            .powershell
            .run(|| (windows.start_workbench)(command)),
    };
    ensure_success(ended)
}

async fn powershell(script: &str) -> std::io::Result<ExitStatus> {
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(script)
        .status()
        .await
}

fn ensure_success(ended: std::io::Result<ExitStatus>) -> core::result::Result<(), NoPowerShell> {
    let status = ended.map_err(|err| NoPowerShell::NotStarted { err })?;
    if status.success() {
        Ok(())
    } else {
        Err(NoPowerShell::Failed { status })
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
