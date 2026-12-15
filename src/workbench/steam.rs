use std::process::Output;

use tokio::process::Command;

use super::Result;
use super::error::{NoStart, NoTasklist};
use super::settings::Starter;
use crate::host_path::host_path;
use crate::import_facts::TOOLS_APP;
use crate::steam::{GAME_APP, Libraries, STEAM_PATH_QUERY, registry_value};

const ACTIVE_PROCESS_KEY: &str = r"HKCU\Software\Valve\Steam\ActiveProcess";

const STEAM_EXE: &str = "steam.exe";

const WORKBENCH_EXE: &str = r"Workbench\ArmaReforgerWorkbenchSteamDiag.exe";

const WORKBENCH_PROCESSES: &str = "ArmaReforgerWorkbench";

const FIRST_STEAM_ID: u64 = 76_561_197_960_265_728;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SteamUser(pub(super) u32);

impl SteamUser {
    pub(super) fn steam_id(self) -> u64 {
        FIRST_STEAM_ID + u64::from(self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum App {
    Tools,

    Game,
}

pub(super) struct Install {
    pub(super) workbench: String,
    pub(super) game: String,
    pub(super) steam: String,
}

impl App {
    pub(super) fn id(self) -> u32 {
        match self {
            Self::Tools => TOOLS_APP,
            Self::Game => GAME_APP,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Tools => "Arma Reforger Tools",
            Self::Game => "Arma Reforger",
        }
    }
}

pub(super) async fn find_install(steam: Option<&str>, starter: &Starter) -> Result<Install> {
    let steam = match steam {
        Some(steam) => steam.to_owned(),
        None => registry_value(&reg(starter, &STEAM_PATH_QUERY).await?).ok_or(NoStart::NoSteam)?,
    };
    if !host_path(&steam).join(STEAM_EXE).is_file() {
        return Err(NoStart::NoSteam.into());
    }
    let libraries = Libraries::read(&host_path(&steam)).map_err(|_| NoStart::NoSteam)?;
    let app_folder = |app: App| {
        libraries
            .app_folder(app.id())
            .map_err(|_| NoStart::NotInstalled { app })
    };
    let tools = app_folder(App::Tools)?;
    if !tools.here.join(WORKBENCH_EXE.replace('\\', "/")).is_file() {
        return Err(NoStart::NotInstalled { app: App::Tools }.into());
    }
    let game = app_folder(App::Game)?.windows;
    let tools = tools.windows;
    Ok(Install {
        workbench: format!(r"{tools}\{WORKBENCH_EXE}"),
        game,
        steam: format!(r"{steam}\{STEAM_EXE}"),
    })
}

pub(super) async fn steam_user(starter: &Starter) -> Result<Option<SteamUser>> {
    let query = ["query", ACTIVE_PROCESS_KEY, "/v", "ActiveUser"];
    let Some(user) = active_user(&reg(starter, &query).await?) else {
        return Ok(None);
    };
    let processes = tasklist(starter, STEAM_EXE)
        .await
        .map_err(|err| NoStart::NoSteamCheck { err })?;
    Ok(process_listed(&processes, "steam.exe\"").then_some(SteamUser(user)))
}

pub(super) async fn workbench_runs(starter: &Starter) -> core::result::Result<bool, NoTasklist> {
    let processes = tasklist(starter, &format!("{WORKBENCH_PROCESSES}*")).await?;
    Ok(process_listed(&processes, WORKBENCH_PROCESSES))
}

async fn reg(starter: &Starter, query: &[&str]) -> Result<String> {
    let output = run(starter, "reg.exe", query)
        .await
        .map_err(|err| NoStart::RegNotStarted { err })?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn tasklist(starter: &Starter, image: &str) -> core::result::Result<String, NoTasklist> {
    let filter = format!("IMAGENAME eq {image}");
    let output = run(
        starter,
        "tasklist.exe",
        &["/FI", &filter, "/FO", "CSV", "/NH"],
    )
    .await
    .map_err(|err| NoTasklist::NotStarted { err })?;
    if !output.status.success() {
        return Err(NoTasklist::Failed {
            status: output.status,
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn run(starter: &Starter, program: &str, args: &[&str]) -> std::io::Result<Output> {
    match starter {
        Starter::PowerShell => Command::new(program).args(args).output().await,
        #[cfg(test)]
        Starter::Test(windows) => windows.run(program, args),
    }
}

fn active_user(output: &str) -> Option<u32> {
    output
        .lines()
        .filter(|line| line.trim_start().starts_with("ActiveUser"))
        .find_map(|line| line.split_once("REG_DWORD")?.1.trim().strip_prefix("0x"))
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .filter(|user| *user != 0)
}

fn process_listed(output: &str, name_start: &str) -> bool {
    output.lines().any(|line| {
        line.strip_prefix('"').is_some_and(|name| {
            name.get(..name_start.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(name_start))
        })
    })
}

#[cfg(test)]
pub(super) enum FakeReg {
    Works,

    NotStarted,
}

#[cfg(test)]
pub(super) enum FakeTasklist {
    Works,

    NotStarted,

    FailsFor(&'static str),
}

#[cfg(test)]
impl super::launch::FakeWindows {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output> {
        use std::sync::atomic::Ordering;

        let steam_runs = self.steam_logged_in.load(Ordering::SeqCst);
        if program == "reg.exe" {
            if let FakeReg::NotStarted = self.reg {
                return Err(std::io::ErrorKind::NotFound.into());
            }
            return Ok(if steam_runs {
                ended_with(0, "    ActiveUser    REG_DWORD    0x37cfa8c0\r\n")
            } else {
                ended_with(1, "")
            });
        }
        assert_eq!(program, "tasklist.exe");
        let is_for = |image: &str| args.contains(&format!("IMAGENAME eq {image}").as_str());
        match self.tasklist {
            FakeTasklist::NotStarted => return Err(std::io::ErrorKind::NotFound.into()),
            FakeTasklist::FailsFor(image) if is_for(image) => return Ok(ended_with(1, "")),
            FakeTasklist::FailsFor(_) | FakeTasklist::Works => {}
        }
        let row = if is_for("steam.exe") {
            steam_runs.then_some("\"steam.exe\",\"9284\",\"Console\",\"11\",\"198 564 K\"\r\n")
        } else {
            assert!(is_for("ArmaReforgerWorkbench*"), "{args:?}");
            self.workbench_process.runs().then_some(
                "\"ArmaReforgerWorkbenchSteamDiag.exe\",\"18736\",\"Console\",\"7\",\"512 000 K\"\r\n",
            )
        };
        Ok(ended_with(
            0,
            row.unwrap_or("INFO: No tasks are running which match the specified criteria.\r\n"),
        ))
    }
}

#[cfg(test)]
fn ended_with(code: u8, stdout: &str) -> Output {
    #[cfg(unix)]
    let status = std::os::unix::process::ExitStatusExt::from_raw(i32::from(code) << 8);
    #[cfg(windows)]
    let status = std::os::windows::process::ExitStatusExt::from_raw(u32::from(code));
    Output {
        status,
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

#[cfg(test)]
pub(super) struct FakeSteam(tempfile::TempDir);

#[cfg(test)]
impl FakeSteam {
    pub(super) fn with_game_and_tools() -> Self {
        Self::with(&[App::Game, App::Tools])
    }

    pub(super) fn with(apps: &[App]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        write_steam(folder.path(), apps);
        Self(folder)
    }

    pub(super) fn without_library() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub(super) fn path(&self) -> &std::path::Path {
        self.0.path()
    }
}

#[cfg(test)]
fn write_steam(steam: &std::path::Path, apps: &[App]) {
    use std::fmt::Write as _;
    use std::fs;

    let mut library = format!(
        "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n",
        steam.display().to_string().replace('\\', r"\\")
    );
    for app in apps {
        let _ = writeln!(library, "\t\t\t\"{}\"\t\t\"1000\"", app.id());
        let folder = steam.join("steamapps/common").join(app.name());
        fs::create_dir_all(folder.join("Workbench")).unwrap();
        fs::write(
            steam.join(format!("steamapps/appmanifest_{}.acf", app.id())),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{}\"\n\t\"name\"\t\t\"{}\"\n\t\"installdir\"\t\t\"{}\"\n}}\n",
                app.id(),
                app.name(),
                app.name()
            ),
        )
        .unwrap();
        if let App::Tools = app {
            fs::write(
                folder.join("Workbench/ArmaReforgerWorkbenchSteamDiag.exe"),
                "",
            )
            .unwrap();
        }
    }
    library.push_str("\t\t}\n\t}\n}\n");
    fs::write(steam.join(STEAM_EXE), "").unwrap();
    fs::write(steam.join("steamapps/libraryfolders.vdf"), library).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_logged_in_user_from_the_registry() {
        let windows_11_reg_query_with_steam_2026 = |user: &str| {
            format!(
                "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\\ActiveProcess\r\n    ActiveUser    REG_DWORD    {user}\r\n\r\n"
            )
        };

        assert_eq!(
            active_user(&windows_11_reg_query_with_steam_2026("0x37cfa8c0")),
            Some(936_356_032)
        );
        assert_eq!(
            active_user(&windows_11_reg_query_with_steam_2026("0x0")),
            None
        );
        assert_eq!(
            active_user(
                "ERROR: The system was unable to find the specified registry key or value.\r\n"
            ),
            None
        );
    }

    #[test]
    fn finds_the_steam_process_in_the_process_list() {
        let windows_11_tasklist_with_steam =
            "\"steam.exe\",\"12345\",\"Console\",\"1\",\"80 000 K\"\r\n";
        let windows_11_tasklist_with_no_match =
            "INFO: No tasks are running which match the specified criteria.\r\n";

        assert!(process_listed(
            windows_11_tasklist_with_steam,
            "steam.exe\""
        ));
        assert!(!process_listed(
            windows_11_tasklist_with_no_match,
            "steam.exe\""
        ));
        assert!(!process_listed(
            "\"steamwebhelper.exe\",\"222\",\"Console\",\"1\",\"9 K\"\r\n",
            "steam.exe\""
        ));
    }

    #[test]
    fn finds_a_workbench_window_in_the_process_list() {
        let windows_11_tasklist_with_the_workbench_1_6_launcher =
            "\"ArmaReforgerWorkbenchSteamDiag.exe\",\"18736\",\"Console\",\"7\",\"512 000 K\"\r\n";
        let windows_11_tasklist_with_no_match =
            "INFO: No tasks are running which match the specified criteria.\r\n";

        assert!(process_listed(
            windows_11_tasklist_with_the_workbench_1_6_launcher,
            WORKBENCH_PROCESSES
        ));
        assert!(!process_listed(
            windows_11_tasklist_with_no_match,
            WORKBENCH_PROCESSES
        ));
    }

    #[test]
    fn gives_the_steam_id_that_names_the_project_list_of_the_user() {
        assert_eq!(SteamUser(936_356_032).steam_id(), 76_561_198_896_621_760);
    }
}
