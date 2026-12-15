use std::path::Path;

use serde_json::json;

use super::*;
use crate::game_files::et::Prefab;
use crate::game_files::index::build;
use crate::game_files::read::text_of;

const BASE: &str = "Prefabs/Items/Base.et";
const RADIO: &str = "Prefabs/Items/Radio.et";

const BASE_TEXT: &str = "GenericEntity {\n components {\n  BaseRadioComponent \"{5A30BAE7673C63CA}\" {\n   Transceivers {\n    RadioTransceiver \"{5EA4A89F0D06E18F}\" {\n     \"Transmitting Range\" 2000\n    }\n   }\n  }\n }\n}\n";

const RADIO_TEXT: &str = "GenericEntity : \"{5879D8E9C56E358E}Prefabs/Items/Base.et\" {\n components {\n  BaseRadioComponent \"{5A30BAE7673C63CA}\" {\n   Transceivers {\n    RadioTransceiver \"{5E06C824E007EA8F}\" {\n     \"Transmitting Range\" 1300\n    }\n   }\n  }\n }\n}\n";

async fn merge_in(settings: Settings, arguments: serde_json::Value) -> Answer {
    let tools: ToolRouter<Server> = router(settings);
    let client = test_support::connect(tools).await;
    test_support::call(&client, "game_merge", arguments).await
}

fn game_with(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let game = out_folder(test).join("game");
    write_built_pak(
        &game.join("addons/data/data.pak"),
        &PakBuilder::with_texts(files),
    );
    game
}

#[tokio::test]
async fn merges_a_prefab_with_its_parent_and_names_the_file_of_each_value() {
    let game = game_with(
        "merges_a_prefab_with_its_parent_and_names_the_file_of_each_value",
        &[(BASE, BASE_TEXT), (RADIO, RADIO_TEXT)],
    );

    let answer = merge_in(settings(&game, None), json!({ "path": RADIO })).await;

    answer.assert_ok().assert_text(
        "Prefabs/Items/Radio.et (game), merged with its 1 parent. The number in the comment at \
         the end of each line names the file that gives the value. A block names the file that \
         added it.\n\
         [0] Prefabs/Items/Base.et (game)\n\
         [1] Prefabs/Items/Radio.et (game), this file\n\
         \n\
         GenericEntity {  // [0]\n \
         components {  // [0]\n  \
         BaseRadioComponent \"{5A30BAE7673C63CA}\" {  // [0]\n   \
         Transceivers {  // [0]\n    \
         RadioTransceiver \"{5EA4A89F0D06E18F}\" {  // [0]\n     \
         \"Transmitting Range\" 2000  // [0]\n    \
         }\n    \
         RadioTransceiver \"{5E06C824E007EA8F}\" {  // [1]\n     \
         \"Transmitting Range\" 1300  // [1]\n    \
         }\n   \
         }\n  \
         }\n \
         }\n\
         }\n",
    );
}

#[tokio::test]
async fn finds_the_parent_of_a_mod_prefab_in_the_game() {
    let game = game_with(
        "finds_the_parent_of_a_mod_prefab_in_the_game",
        &[(BASE, BASE_TEXT)],
    );
    let profile = game.with_file_name("profile");
    write_built_pak(
        &profile.join("addons/tvtLobby_5F2A6A1D2A3B4C5D/data.pak"),
        &PakBuilder::with_texts(&[(RADIO, RADIO_TEXT)]),
    );

    let answer = merge_in(settings(&game, Some(&profile)), json!({ "path": RADIO })).await;

    answer
        .assert_ok()
        .assert_text_contains(
            "[0] Prefabs/Items/Base.et (game)\n[1] Prefabs/Items/Radio.et (mod tvtLobby), this file\n",
        )
        .assert_text_contains("\"Transmitting Range\" 2000  // [0]");
}

#[tokio::test]
async fn takes_the_parent_from_the_mod_of_the_child_before_the_game() {
    let game = game_with(
        "takes_the_parent_from_the_mod_of_the_child_before_the_game",
        &[(BASE, BASE_TEXT)],
    );
    let profile = game.with_file_name("profile");
    let mod_base = BASE_TEXT.replace("2000", "3000");
    write_built_pak(
        &profile.join("addons/tvtLobby_5F2A6A1D2A3B4C5D/data.pak"),
        &PakBuilder::with_texts(&[(BASE, &mod_base), (RADIO, RADIO_TEXT)]),
    );

    let answer = merge_in(settings(&game, Some(&profile)), json!({ "path": RADIO })).await;

    answer
        .assert_text_contains("[0] Prefabs/Items/Base.et (mod tvtLobby)\n")
        .assert_text_contains("\"Transmitting Range\" 3000  // [0]");
}

#[tokio::test]
async fn says_which_parent_is_missing_and_merges_the_rest() {
    let game = game_with(
        "says_which_parent_is_missing_and_merges_the_rest",
        &[(RADIO, RADIO_TEXT)],
    );

    let answer = merge_in(settings(&game, None), json!({ "path": RADIO })).await;

    answer
        .assert_ok()
        .assert_text_contains(
            "The parent Prefabs/Items/Base.et of Prefabs/Items/Radio.et is not in the game or in \
             a downloaded mod, so its values and the values of its parents are missing.\n",
        )
        .assert_text_contains("\"Transmitting Range\" 1300  // [0]");
}

#[tokio::test]
async fn stops_at_a_parent_that_is_already_in_the_chain() {
    let looped = "GenericEntity : \"{5879D8E9C56E358E}Prefabs/Items/Radio.et\" {\n}\n";
    let game = game_with(
        "stops_at_a_parent_that_is_already_in_the_chain",
        &[(BASE, looped), (RADIO, RADIO_TEXT)],
    );

    let answer = merge_in(settings(&game, None), json!({ "path": RADIO })).await;

    answer.assert_ok().assert_text_contains(
        "Prefabs/Items/Base.et names Prefabs/Items/Radio.et as its parent, but that file is \
         already a child in the chain. The chain stops there.",
    );
}

#[tokio::test]
async fn names_the_line_of_a_damaged_prefab() {
    let game = game_with(
        "names_the_line_of_a_damaged_prefab",
        &[(RADIO, "GenericEntity {\n}\n}\n")],
    );

    let answer = merge_in(settings(&game, None), json!({ "path": RADIO })).await;

    answer.assert_error().assert_text(
        "Could not read Prefabs/Items/Radio.et (game): line 3 has a } with no { before it. To \
         see its text, call game_read.",
    );
}

#[tokio::test]
async fn sends_a_script_to_game_read() {
    let script = "scripts/Game/Radio.c";
    let game = game_with("sends_a_script_to_game_read", &[(script, "class A {}\n")]);

    let answer = merge_in(settings(&game, None), json!({ "path": script })).await;

    answer.assert_error().assert_text(
        "scripts/Game/Radio.c is not a Prefab (.et) or a config (.conf), so it has no parents. \
         To open it, call game_read.",
    );
}

#[tokio::test]
async fn suggests_the_closest_real_paths_for_a_wrong_prefab_path() {
    let game = game_with(
        "suggests_the_closest_real_paths_for_a_wrong_prefab_path",
        &[(BASE, BASE_TEXT), (RADIO, RADIO_TEXT)],
    );

    let answer = merge_in(
        settings(&game, None),
        json!({ "path": "Prefabs/Items/Radios.et" }),
    )
    .await;

    answer
        .assert_error()
        .assert_text_starts_with("No Game file has the path \"Prefabs/Items/Radios.et\".")
        .assert_text_contains("- Prefabs/Items/Radio.et (game)");
}

#[tokio::test]
async fn game_read_names_the_parent_and_game_merge() {
    let game = game_with(
        "game_read_names_the_parent_and_game_merge",
        &[(BASE, BASE_TEXT), (RADIO, RADIO_TEXT)],
    );

    let child = read_in(settings(&game, None), json!({ "path": RADIO })).await;
    let root = read_in(settings(&game, None), json!({ "path": BASE })).await;

    child.assert_text(format!(
        "Prefabs/Items/Radio.et (game, {} bytes)\nIts parent is Prefabs/Items/Base.et. For the \
         final values after all its parents, call game_merge.\n\n{RADIO_TEXT}",
        RADIO_TEXT.len()
    ));
    root.assert_text_missing("game_merge");
}

#[tokio::test]
#[ignore = "needs the installed game: set REFORGER_GAME_PATH, then run `cargo nextest run --run-ignored only`"]
async fn gives_two_transceivers_to_the_anprc77_of_the_installed_game() {
    let settings = Settings {
        game: Settings::from_env().game,
        ..Settings::default()
    };

    let anprc77 = merge_in(
        settings.clone(),
        json!({ "path": "Prefabs/Items/Equipment/Radios/Radio_ANPRC77.et" }),
    )
    .await;
    let anprc68 = merge_in(
        settings,
        json!({ "path": "Prefabs/Items/Equipment/Radios/Radio_ANPRC68.et" }),
    )
    .await;

    anprc77
        .assert_ok()
        .assert_text_contains(
            "[2] Prefabs/Items/Equipment/Radios/Radio_Deployable_Base.et (game)\n\
             [3] Prefabs/Items/Equipment/Radios/Radio_ANPRC77.et (game), this file\n",
        )
        .assert_text_contains(
            "    RadioTransceiver \"{5EA4A89F0D06E18F}\" {  // [2]\n     \
             ChannelFrequency 48000  // [2]\n     \
             \"Transmitting Range\" 2000  // [2]\n     \
             \"Min tunable frequency\" 30000  // [2]\n     \
             \"Max tunable frequency\" 76000  // [2]\n     \
             \"Frequency resolution\" 200  // [3]\n    \
             }\n    \
             RadioTransceiver \"{5E06C824E007EA8F}\" {  // [3]\n",
        );
    anprc68
        .assert_ok()
        .assert_text_contains("\"Transmitting Range\" 1300  // [2]");
}

#[test]
#[ignore = "needs the installed game: set REFORGER_GAME_PATH, then run `cargo nextest run --run-ignored only`"]
fn reads_every_10th_prefab_and_config_of_the_installed_game() {
    let settings = Settings {
        game: Settings::from_env().game,
        ..Settings::default()
    };
    let index = build(&settings, &CancellationToken::new()).unwrap();
    let files: Vec<_> = index
        .files
        .iter()
        .filter(|file| {
            Path::new(&file.path).extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("et") || ext.eq_ignore_ascii_case("conf")
            })
        })
        .step_by(10)
        .collect();

    let failed: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let text = text_of(&file.read().unwrap())?;
            Prefab::parse(&text)
                .err()
                .map(|error| format!("{}: {error}", file.path))
        })
        .collect();

    assert!(files.len() > 1000, "only {} files", files.len());
    assert!(
        failed.is_empty(),
        "{} of {} failed: {failed:#?}",
        failed.len(),
        files.len()
    );
}
