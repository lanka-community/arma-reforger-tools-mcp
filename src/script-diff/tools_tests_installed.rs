use serde_json::json;

use super::Setup;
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
