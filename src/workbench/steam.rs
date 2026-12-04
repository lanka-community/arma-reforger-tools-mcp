use tokio::process::Command;

use super::Result;
use super::error::NoStart;
use crate::host_path::host_path;
use crate::steam::{GAME_APP, Libraries, steam_from_registry};

const ACTIVE_PROCESS_KEY: &str = r"HKCU\Software\Valve\Steam\ActiveProcess";

const STEAM_EXE: &str = "steam.exe";

const WORKBENCH_EXE: &str = r"Workbench\ArmaReforgerWorkbenchSteamDiag.exe";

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
            Self::Tools => 1_874_910,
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

pub(super) async fn find_install(steam: Option<&str>) -> Result<Install> {
    let steam = match steam {
        Some(steam) => steam.to_owned(),
        None => tokio::task::spawn_blocking(steam_from_registry)
            .await
            .ok()
            .flatten()
            .ok_or(NoStart::NoSteam)?,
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

pub(super) async fn steam_logged_in() -> bool {
    let Ok(output) = Command::new("reg.exe")
        .args(["query", ACTIVE_PROCESS_KEY, "/v", "ActiveUser"])
        .output()
        .await
    else {
        return false;
    };
    if !active_user(&String::from_utf8_lossy(&output.stdout)) {
        return false;
    }
    let Ok(output) = Command::new("tasklist.exe")
        .args(["/FI", "IMAGENAME eq steam.exe", "/FO", "CSV", "/NH"])
        .output()
        .await
    else {
        return false;
    };
    steam_process(&String::from_utf8_lossy(&output.stdout))
}

fn active_user(output: &str) -> bool {
    output
        .lines()
        .filter(|line| line.trim_start().starts_with("ActiveUser"))
        .find_map(|line| line.split_once("REG_DWORD")?.1.trim().strip_prefix("0x"))
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .is_some_and(|user| user != 0)
}

fn steam_process(output: &str) -> bool {
    output.lines().any(|line| {
        line.get(..11)
            .is_some_and(|start| start.eq_ignore_ascii_case("\"steam.exe\""))
    })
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

        assert!(active_user(&windows_11_reg_query_with_steam_2026(
            "0x37cfa8c0"
        )));
        assert!(!active_user(&windows_11_reg_query_with_steam_2026("0x0")));
        assert!(!active_user(
            "ERROR: The system was unable to find the specified registry key or value.\r\n"
        ));
    }

    #[test]
    fn finds_the_steam_process_in_the_process_list() {
        let windows_11_tasklist_with_steam =
            "\"steam.exe\",\"12345\",\"Console\",\"1\",\"80 000 K\"\r\n";
        let windows_11_tasklist_with_no_match =
            "INFO: No tasks are running which match the specified criteria.\r\n";

        assert!(steam_process(windows_11_tasklist_with_steam));
        assert!(!steam_process(windows_11_tasklist_with_no_match));
        assert!(!steam_process(
            "\"steamwebhelper.exe\",\"222\",\"Console\",\"1\",\"9 K\"\r\n"
        ));
    }
}
