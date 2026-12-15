use serde_json::json;

use super::{GAME_MODE, Setup};

#[tokio::test]
async fn lists_the_changed_files_between_two_versions() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "to": "1.9.0.37"}))
        .await;

    answer.assert_ok().assert_text(
        "4 script files changed from 1.8.0.13 to 1.9.0.37: 1 added, 2 changed, 1 deleted.\n\
         - changed: scripts/Game/GameMode/SCR_BaseGameMode.c\n\
         - added: scripts/Game/New.c\n\
         - deleted: scripts/Game/Old.c\n\
         - changed: scripts/Game/Other.c",
    );
}

#[tokio::test]
async fn lists_only_the_files_with_the_part_of_the_path() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "to": "1.9.0.37", "path": "scripts\\game\\gamemode"}))
        .await;

    answer.assert_ok().assert_text(
        "1 script file with \"scripts/game/gamemode\" in their path changed from 1.8.0.13 to \
         1.9.0.37: 0 added, 1 changed, 0 deleted.\n\
         - changed: scripts/Game/GameMode/SCR_BaseGameMode.c",
    );
}

#[tokio::test]
async fn compares_with_the_newest_version_when_to_is_missing() {
    let setup = Setup::synced().await;

    let answer = setup.diff(json!({"from": "v1.6.0.54"})).await;

    answer
        .assert_ok()
        .assert_text_starts_with("4 script files changed from 1.6.0.54 to 1.9.0.37:");
}

#[tokio::test]
async fn shows_the_diff_of_one_file() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "to": "1.9.0.37", "file": GAME_MODE}))
        .await;

    answer
        .assert_ok()
        .assert_text_starts_with(
            "scripts/Game/GameMode/SCR_BaseGameMode.c from 1.8.0.13 to 1.9.0.37: changed, 1 line \
             added, 0 lines removed.\n\ndiff --git",
        )
        .assert_text_contains(" \tint m_iScore;\n+\tint m_iRound;\n }");
}

#[tokio::test]
async fn finds_the_file_with_other_capital_letters_and_back_slashes() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({
            "from": "1.8.0.13",
            "to": "1.9.0.37",
            "file": "Scripts\\game\\Old.c"
        }))
        .await;

    answer.assert_ok().assert_text_starts_with(
        "scripts/Game/Old.c from 1.8.0.13 to 1.9.0.37: deleted, 0 lines added, 1 line removed.",
    );
}

#[tokio::test]
async fn says_when_the_file_did_not_change() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.6.0.54", "to": "1.9.0.37", "file": "scripts/Core/Keep.c"}))
        .await;

    answer
        .assert_ok()
        .assert_text("scripts/Core/Keep.c did not change from 1.6.0.54 to 1.9.0.37.");
}

#[tokio::test]
async fn lists_the_nearest_versions_when_a_version_has_no_tag() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.20", "to": "1.9.0.37"}))
        .await;

    answer.assert_error().assert_text_starts_with(
        "The clone has no version 1.8.0.20. The nearest versions are: 1.6.0.54, 1.8.0.13, \
         1.9.0.37.",
    );
}

#[tokio::test]
async fn gives_the_closest_paths_when_no_version_has_the_file() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "file": "scripts/Game/GameMode/SCR_BaseGameMod.c"}))
        .await;

    answer.assert_error().assert_text_starts_with(
        "No game version in the clone has the script \
         \"scripts/Game/GameMode/SCR_BaseGameMod.c\". The closest real paths are:\n\
         - scripts/Game/GameMode/SCR_BaseGameMode.c",
    );
}

#[tokio::test]
async fn lists_the_versions_in_which_a_file_changed() {
    let setup = Setup::synced().await;

    let answer = setup.diff(json!({"file": GAME_MODE})).await;

    answer.assert_ok().assert_text(
        "scripts/Game/GameMode/SCR_BaseGameMode.c changed in 2 game versions up to 1.9.0.37, \
         newest first:\n\
         - 1.9.0.37: changed (from 1.8.0.13)\n\
         - 1.6.0.54: added (the oldest version in the clone)\n\
         For the diff of one change, call `script_diff` with this `file`, the old version as \
         `from`, and the new version as `to`.",
    );
}

#[tokio::test]
async fn lists_the_history_of_a_deleted_file() {
    let setup = Setup::synced().await;

    let answer = setup.diff(json!({"file": "scripts/Game/Old.c"})).await;

    answer.assert_ok().assert_text_starts_with(
        "scripts/Game/Old.c changed in 2 game versions up to 1.9.0.37, newest first:\n\
         - 1.9.0.37: deleted (from 1.8.0.13)\n\
         - 1.6.0.54: added (the oldest version in the clone)",
    );
}

#[tokio::test]
async fn asks_for_from_when_there_is_no_from_and_no_file() {
    let setup = Setup::synced().await;

    let answer = setup.diff(json!({"to": "1.9.0.37"})).await;

    answer.assert_error().assert_text(
        "Give `from`, the old game version, for example \"1.8.0.13\", the version before \
         1.9.0.37. To list the versions in which one script changed, give `file` with no `from`. \
         The newest versions are: 1.9.0.37, 1.8.0.13, 1.6.0.54.",
    );
}

#[tokio::test]
async fn finds_the_file_by_its_class_name() {
    let setup = Setup::synced().await;

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "to": "1.9.0.37", "file": "scr_basegamemode"}))
        .await;

    answer.assert_ok().assert_text_starts_with(
        "scripts/Game/GameMode/SCR_BaseGameMode.c from 1.8.0.13 to 1.9.0.37: changed,",
    );
}
