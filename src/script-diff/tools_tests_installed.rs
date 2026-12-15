use std::process::Command;

use serde_json::json;

use super::{Settings, Setup, router, test_support};
use crate::script_diff::test_pe::exe_with_file_version;

#[tokio::test]
async fn compares_with_the_installed_version_when_to_is_missing() {
    let setup = Setup::synced().await;
    setup.install_game(&exe_with_file_version("1.8.0.13"));

    let answer = setup.diff(json!({"from": "1.6.0.54"})).await;

    answer.assert_ok().assert_text(
        "1 script file changed from 1.6.0.54 to 1.8.0.13: 1 added, 0 changed, 0 deleted.\n\
         - added: scripts/Game/Other.c",
    );
}

#[tokio::test]
async fn asks_for_a_sync_when_the_clone_does_not_have_the_installed_version() {
    let setup = Setup::synced().await;
    setup.install_game(&exe_with_file_version("1.9.0.42"));

    let answer = setup.diff(json!({"from": "1.8.0.13"})).await;

    answer.assert_error().assert_text(
        "The installed game has version 1.9.0.42, and the clone does not have it yet. Call \
         `script_sync` to fetch the new versions, then call again. When the clone still does not \
         have it, give `to`, for example \"1.9.0.37\", the newest version in the clone.",
    );
}

#[tokio::test]
async fn compares_with_the_given_version_when_another_one_is_installed() {
    let setup = Setup::synced().await;
    setup.install_game(&exe_with_file_version("1.9.0.42"));

    let answer = setup
        .diff(json!({"from": "1.6.0.54", "to": "1.8.0.13"}))
        .await;

    answer
        .assert_ok()
        .assert_text_starts_with("1 script file changed from 1.6.0.54 to 1.8.0.13:");
}

#[tokio::test]
async fn compares_with_the_newest_version_when_the_game_program_gives_no_version() {
    let exe = exe_with_file_version("1.8.0.13");
    for broken in [
        b"not a program".to_vec(),
        exe[..exe.len() / 2].to_vec(),
        exe_with_file_version("Release"),
    ] {
        let setup = Setup::synced().await;
        setup.install_game(&broken);

        let answer = setup.diff(json!({"from": "1.6.0.54"})).await;

        answer
            .assert_ok()
            .assert_text_starts_with("4 script files changed from 1.6.0.54 to 1.9.0.37:");
    }
}

#[tokio::test]
async fn proposes_the_version_before_the_installed_one_when_from_is_missing() {
    let setup = Setup::synced().await;
    setup.install_game(&exe_with_file_version("1.8.0.13"));

    let answer = setup.diff(json!({})).await;

    answer.assert_error().assert_text_starts_with(
        "Give `from`, the old game version, for example \"1.6.0.54\", the version before \
         1.8.0.13.",
    );
}

#[tokio::test]
#[ignore = "needs the installed game and PowerShell: set REFORGER_GAME_PATH, then run `cargo nextest run --run-ignored only`"]
async fn compares_with_the_version_that_windows_shows_for_the_installed_game() {
    let game = Settings::from_env()
        .game_folder()
        .expect("REFORGER_GAME_PATH is not set");
    let shown = Command::new("powershell.exe")
        .current_dir(&game)
        .args([
            "-NoProfile",
            "-Command",
            "(Get-Item ArmaReforgerSteam.exe).VersionInfo.FileVersion",
        ])
        .output()
        .unwrap();
    let shown = String::from_utf8(shown.stdout).unwrap().trim().to_owned();
    assert!(!shown.is_empty(), "Windows shows no version");
    let setup = Setup::new();
    setup.origin_version(
        &shown,
        &[("scripts/Game/Installed.c", "class Installed {}\n")],
    );
    setup.origin_version("99.0.0.0", &[("scripts/Game/Next.c", "class Next {}\n")]);
    setup.sync().await.assert_ok();
    let client = test_support::connect(router(Settings {
        game: Settings::from_env().game,
        ..setup.settings()
    }))
    .await;

    let answer = test_support::call(&client, "script_diff", json!({"from": "1.9.0.37"})).await;

    answer.assert_ok().assert_text(format!(
        "1 script file changed from 1.9.0.37 to {shown}: 1 added, 0 changed, 0 deleted.\n\
         - added: scripts/Game/Installed.c"
    ));
}
