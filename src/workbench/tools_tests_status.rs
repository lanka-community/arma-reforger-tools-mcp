use std::fs;
use std::path::PathBuf;

use super::*;
use crate::mcp::test_support::fake_workbench::{Reload, Reply, fake_workbench, free_port};
use crate::workbench::bridge::SCRIPT_REPLACED_NOTE;
use crate::workbench::install::{HANDLER_SCRIPT, changed_handler_script_of_the_same_version};
use crate::workbench::settings::Port;
use crate::workbench::wire::push_string;

#[tokio::test]
async fn says_workbench_is_not_running_when_nothing_answers() {
    let port = free_port().await;
    let setup = Setup::new();

    let answer = setup.status(port).await;

    answer
        .assert_ok()
        .assert_text_starts_with(format!(
            "Workbench is not running: nothing answers on 127.0.0.1:{port}. Call \
             workbench_launch to start it with your mod."
        ))
        .assert_text_contains("REFORGER_WORKBENCH_HOST")
        .assert_text_contains("REFORGER_WORKBENCH_PORT");
}

#[tokio::test]
async fn copies_and_loads_the_handler_when_it_is_not_loaded() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::workbench(None, Reload::Loads)).await;

    let answer = setup.status(port).await;

    let file = setup.handler_file();
    answer.assert_ok().assert_text(format!(
        "Workbench is running, and the Handler script of this plugin was not loaded. The \
             bridge copied it to {} and reloaded the scripts, and now it is loaded (version {}). \
             The open mod project is BridgeTest in {}. {NEXT_STEP}",
        file.display(),
        env!("CARGO_PKG_VERSION"),
        setup.project("BridgeTest").display()
    ));
    assert_eq!(fs::read_to_string(file).unwrap(), *HANDLER_SCRIPT);
}

#[tokio::test]
async fn changes_no_file_outside_its_own_folder_when_it_copies_the_handler() {
    let setup = Setup::new();
    let project = setup.project("BridgeTest");
    for (file, text) in [
        ("Scripts/WorkbenchGame/MyPlugin/Tool.c", "class Tool {}"),
        ("Scripts/Game/Mode.c", "class Mode {}"),
    ] {
        fs::create_dir_all(project.join(file).parent().unwrap()).unwrap();
        fs::write(project.join(file), text).unwrap();
    }
    let before = snapshot(&project);
    let port = fake_workbench(Reply::workbench(None, Reload::Loads)).await;

    let answer = setup.status(port).await;

    answer.assert_ok();
    let mut after = snapshot(&project);
    let handler = PathBuf::from("Scripts/WorkbenchGame/ReforgerBridge/ReforgerBridge.c");
    assert_eq!(
        after.remove(&handler).as_deref(),
        Some(HANDLER_SCRIPT.as_bytes())
    );
    assert_eq!(after, before, "it changed a file outside its folder");
}

#[tokio::test]
async fn copies_and_loads_the_new_handler_when_workbench_runs_an_old_one() {
    let setup = Setup::new();
    let file = setup.handler_file();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "old").unwrap();
    let script = r#"static const string VERSION = "0.0.1";"#;
    let port = fake_workbench(Reply::workbench(Some(script), Reload::Loads)).await;

    let answer = setup.status(port).await;

    answer.assert_ok().assert_text(format!(
        "Workbench is running, and it had another Handler script (version 0.0.1). The bridge \
             copied the script of this server to {} and reloaded the scripts, and now it is loaded (version \
             {}). The open mod project is BridgeTest in {}. {NEXT_STEP}\n\n{SCRIPT_REPLACED_NOTE}",
        file.display(),
        env!("CARGO_PKG_VERSION"),
        setup.project("BridgeTest").display()
    ));
    assert_eq!(fs::read_to_string(&file).unwrap(), *HANDLER_SCRIPT);
    assert_eq!(
        fs::read_dir(file.parent().unwrap()).unwrap().count(),
        1,
        "a temp file is left"
    );
}

#[tokio::test]
async fn replaces_a_running_handler_of_the_same_version_with_other_content() {
    let script_before_it_had_a_hash = format!(
        "static const string VERSION = \"{}\";",
        env!("CARGO_PKG_VERSION")
    );
    for running in [
        changed_handler_script_of_the_same_version(),
        script_before_it_had_a_hash,
    ] {
        let setup = Setup::new();
        let file = setup.handler_file();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, &running).unwrap();
        let port = fake_workbench(Reply::workbench(Some(&running), Reload::Loads)).await;

        let first = setup.status(port).await;
        let second = setup.status(port).await;

        first.assert_ok().assert_text_starts_with(format!(
            "Workbench is running, and it had another Handler script (version {}). The bridge \
             copied the script of this server to {} and reloaded the scripts, and now it is loaded",
            env!("CARGO_PKG_VERSION"),
            file.display()
        ));
        assert_eq!(fs::read_to_string(&file).unwrap(), *HANDLER_SCRIPT);
        second
            .assert_ok()
            .assert_text_starts_with("Workbench is running, and the Handler script is loaded");
    }
}

#[tokio::test]
async fn says_the_new_copy_does_not_run_when_the_reload_keeps_old_content() {
    let setup = Setup::new();
    let running = changed_handler_script_of_the_same_version();
    let port = fake_workbench(Reply::workbench(Some(&running), Reload::KeepsOld)).await;

    let answer = setup.status(port).await;

    answer
        .assert_error()
        .assert_text_contains("but Workbench still does not run this copy");
}

#[tokio::test]
async fn says_to_fix_the_scripts_when_workbench_cannot_compile_them() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::workbench(None, Reload::CompilationFailed)).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text(format!(
        "The bridge copied the Handler script of this plugin to {}, but Workbench could not \
             compile the scripts of the open mod. Open the Script Editor in Workbench, press F7 \
             to see the errors, fix them, and call again.",
        setup.handler_file().display()
    ));
}

#[tokio::test]
async fn says_what_to_check_when_the_reload_does_not_load_the_handler() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::workbench(None, Reload::KeepsOld)).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text(format!(
        "The bridge copied the Handler script of this plugin to {} and reloaded the scripts, \
             but Workbench still does not run this copy (version {}). Check that this folder is the mod \
             that is open in Workbench. If it is not, set REFORGER_WORKBENCH_DOCUMENTS_PATH to \
             the Workbench folder in Documents, the folder whose project list names the open \
             mod. Then call again.",
        setup.handler_file().display(),
        env!("CARGO_PKG_VERSION")
    ));
}

#[tokio::test]
async fn gives_the_version_and_the_open_mod_when_the_handler_is_loaded() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::ready()).await;

    let answer = setup.status(port).await;

    answer.assert_ok().assert_text(format!(
        "Workbench is running, and the Handler script is loaded (version {}). The open mod \
             project is BridgeTest in {}. {NEXT_STEP}",
        env!("CARGO_PKG_VERSION"),
        setup.project("BridgeTest").display()
    ));
    assert!(
        !setup.handler_file().exists(),
        "it copied a Handler script that was loaded"
    );
}

#[tokio::test]
async fn picks_the_loaded_mod_that_needs_the_other_loaded_mod() {
    let setup = Setup::with_projects(&[
        ("Lobby", "2222222222222222", &[]),
        ("Mission", "3333333333333333", &["2222222222222222"]),
    ]);
    let port = fake_workbench(Reply::ready().loading(&["ArmaReforger", "Lobby", "Mission"])).await;

    let answer = setup.status(port).await;

    answer.assert_ok().assert_text_contains(format!(
        "The open mod project is Mission in {}.",
        setup.project("Mission").display()
    ));
}

#[tokio::test]
async fn says_how_to_open_the_mod_when_workbench_has_only_the_game_loaded() {
    let setup = Setup::new();
    let port =
        fake_workbench(Reply::workbench(None, Reload::Loads).loading(&["ArmaReforger"])).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text(
        "Workbench has no mod of yours open: it has loaded ArmaReforger, and none of them is in \
         the project list of Workbench. Open your mod in Workbench. If your mod is open, add it \
         to the project list: in the Workbench launcher, click Add Existing and pick its .gproj \
         file. Then call again.",
    );
}

#[tokio::test]
async fn never_takes_the_game_or_a_downloaded_mod_as_the_open_mod() {
    let loaded_by_workbench_1_6_when_the_mod_missed_a_dependency =
        ["ArmaReforger", "CoopSlotLobby"];
    let setup = Setup::new()
        .with_packed("ArmaReforger", "58D0FB3206B6F859")
        .with_packed("CoopSlotLobby", "672B195EAD3036D4");
    let before = snapshot(setup.documents.path());
    let port = fake_workbench(
        Reply::workbench(None, Reload::Loads)
            .loading(&loaded_by_workbench_1_6_when_the_mod_missed_a_dependency),
    )
    .await;

    let answer = setup.status(port).await;

    answer
        .assert_error()
        .assert_text_starts_with("Workbench has no mod of yours open");
    assert_eq!(snapshot(setup.documents.path()), before);
}

#[tokio::test]
async fn names_both_mods_when_two_unrelated_mods_are_loaded() {
    let setup = Setup::with_projects(&[
        ("A", "4444444444444444", &[]),
        ("B", "5555555555555555", &[]),
    ]);
    let port = fake_workbench(Reply::workbench(None, Reload::Loads).loading(&["A", "B"])).await;

    let answer = setup.status(port).await;

    answer
        .assert_error()
        .assert_text_starts_with("Workbench has more than one mod of yours loaded");
    for id in ["A", "B"] {
        answer.assert_text_contains(setup.project(id).display().to_string());
    }
}

#[tokio::test]
async fn names_the_setting_when_the_documents_folder_has_no_project_list() {
    let setup = Setup::with_projects(&[]);
    fs::remove_dir_all(setup.documents.path().join("profile")).unwrap();
    let port = fake_workbench(Reply::workbench(None, Reload::Loads)).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text_starts_with(format!(
        "{} has no project list of Workbench (profile/.projectList_*.conf). Set \
             REFORGER_WORKBENCH_DOCUMENTS_PATH",
        setup.documents.path().display()
    ));
}

#[tokio::test]
async fn names_the_setting_when_the_port_is_not_a_port() {
    for raw in ["abc", "0", "70000", "-1"] {
        let answer = Setup::new().status_on(Port::parse(Some(raw))).await;
        answer.assert_error().assert_text_starts_with(format!(
            "REFORGER_WORKBENCH_PORT is \"{raw}\", which is not a port."
        ));
    }
}

#[tokio::test]
async fn gives_an_error_when_workbench_takes_the_connection_but_never_answers() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::Silent).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text_starts_with(format!(
        "Workbench on 127.0.0.1:{port} took the connection but sent no answer in 0.3 seconds."
    ));
}

#[tokio::test]
async fn gives_an_error_when_the_connection_breaks_before_the_answer() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::Reset).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text_starts_with(format!(
        "The program on 127.0.0.1:{port} took the connection, then closed it before it \
             answered:"
    ));
}

#[tokio::test]
async fn gives_an_error_when_the_answer_is_not_a_net_api_answer() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::Bytes(b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec())).await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text_starts_with(
        "The program on the Workbench port sent an answer that is not a Workbench NET API \
             answer: it ends in the middle of a string.",
    );
}

#[tokio::test]
async fn gives_an_error_when_the_payload_is_not_json() {
    let setup = Setup::new();
    let mut bytes = Vec::new();
    push_string(&mut bytes, "Ok");
    push_string(&mut bytes, "not json");
    let port = fake_workbench(Reply::Bytes(bytes)).await;

    let answer = setup.status(port).await;

    answer
        .assert_error()
        .assert_text_contains("its payload is not JSON: \"not json\"");
}

#[tokio::test]
async fn names_a_listed_gproj_that_is_not_utf_8_instead_of_only_saying_not_listed() {
    let setup = Setup::new().with_gproj(
        "Broken",
        Some(b"GameProject {\n ID \"Broken\"\n GUID \"7777777777777777\"\n TITLE \"Caf\xe9\"\n}"),
    );
    let port =
        fake_workbench(Reply::workbench(None, Reload::Loads).loading(&["ArmaReforger", "Broken"]))
            .await;

    let answer = setup.status(port).await;

    answer.assert_error().assert_text(format!(
        "Workbench has no mod of yours open: it has loaded ArmaReforger, Broken, and none of \
         them is in the project list of Workbench. The project list names files that the \
         bridge could not use: {}: stream did not contain valid UTF-8. If your mod is one of \
         them, fix that file, then call again. Open your mod in Workbench. If your mod is open, \
         add it to the project list: in the Workbench launcher, click Add Existing and pick its \
         .gproj file. Then call again.",
        setup.project("Broken").join("addon.gproj").display()
    ));
}
