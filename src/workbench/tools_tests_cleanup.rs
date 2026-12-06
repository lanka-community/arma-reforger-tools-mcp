use std::fs;

use serde_json::json;

use super::*;

#[tokio::test]
async fn deletes_only_the_handler_folder_and_changes_no_other_file() {
    let setup = Setup::new();
    let project = setup.project("BridgeTest");
    let handler = setup.handler_file();
    fs::create_dir_all(handler.parent().unwrap()).unwrap();
    fs::write(&handler, "class ReforgerBridge {}").unwrap();
    fs::write(handler.with_file_name("ReforgerBridge.c.tmp"), "half").unwrap();
    fs::write(
        project.join("Scripts/WorkbenchGame/MyPlugin.c"),
        "class MyPlugin {}",
    )
    .unwrap();
    fs::create_dir_all(project.join("Scripts/Game")).unwrap();
    fs::write(project.join("Scripts/Game/MyMode.c"), "class MyMode {}").unwrap();
    let before = snapshot(&project);

    let answer = setup.cleanup(json!({ "mod": "BridgeTest" })).await;

    answer.assert_ok();
    assert!(!handler.parent().unwrap().exists());
    let mut expected = before;
    expected.retain(|path, _| !path.starts_with("Scripts/WorkbenchGame/ReforgerBridge"));
    assert_eq!(snapshot(&project), expected);
    answer.assert_text(format!(
        "workbench_cleanup deleted the folder Scripts/WorkbenchGame/ReforgerBridge with the \
             Handler script from the mod BridgeTest in {}. The mod is ready to pack or publish. \
             Workbench keeps the Handler script loaded until its next script reload. When a \
             Workbench Tool needs the Handler script again, workbench_status copies it back.",
        project.display()
    ));
}

#[tokio::test]
async fn deletes_the_empty_folders_above_the_handler_folder() {
    let setup = Setup::new();
    let project = setup.project("BridgeTest");
    let handler = setup.handler_file();
    fs::create_dir_all(handler.parent().unwrap()).unwrap();
    fs::write(&handler, "class ReforgerBridge {}").unwrap();

    let answer = setup.cleanup(json!({ "mod": "bridgetest" })).await;

    answer.assert_ok();
    assert!(!project.join("Scripts").exists());
    assert!(project.join("addon.gproj").exists());
}

#[tokio::test]
async fn keeps_the_scripts_folder_when_it_holds_another_folder() {
    let setup = Setup::new();
    let project = setup.project("BridgeTest");
    let handler = setup.handler_file();
    fs::create_dir_all(handler.parent().unwrap()).unwrap();
    fs::write(&handler, "class ReforgerBridge {}").unwrap();
    fs::create_dir_all(project.join("Scripts/Game")).unwrap();

    let answer = setup.cleanup(json!({ "mod": "BridgeTest" })).await;

    answer.assert_ok();
    assert!(!project.join("Scripts/WorkbenchGame").exists());
    assert!(project.join("Scripts/Game").is_dir());
}

#[tokio::test]
async fn deletes_nothing_when_the_mod_has_no_handler_folder() {
    let setup = Setup::new();
    let project = setup.project("BridgeTest");
    fs::create_dir_all(project.join("Scripts/WorkbenchGame")).unwrap();

    let answer = setup.cleanup(json!({ "mod": "BridgeTest" })).await;

    answer.assert_ok().assert_text(format!(
        "The mod BridgeTest in {} has no folder Scripts/WorkbenchGame/ReforgerBridge, so \
             workbench_cleanup deleted nothing. The mod is ready to pack or publish.",
        project.display()
    ));
    assert!(project.join("Scripts/WorkbenchGame").is_dir());
}

#[tokio::test]
async fn deletes_nothing_on_a_second_call() {
    let setup = Setup::new();
    let handler = setup.handler_file();
    fs::create_dir_all(handler.parent().unwrap()).unwrap();
    fs::write(&handler, "class ReforgerBridge {}").unwrap();
    let first = setup.cleanup(json!({ "mod": "BridgeTest" })).await;

    let second = setup.cleanup(json!({ "mod": "BridgeTest" })).await;

    first.assert_ok();
    second
        .assert_ok()
        .assert_text_contains("so workbench_cleanup deleted nothing");
}

#[tokio::test]
async fn names_the_real_mods_when_the_mod_is_unknown() {
    let setup = Setup::with_projects(&[
        ("Alpha", "4444444444444444", &[]),
        ("Bravo", "5555555555555555", &[]),
    ])
    .with_packed("CoopSlotLobby", "672B195EAD3036D4");

    let unknown = setup.cleanup(json!({ "mod": "Charlie" })).await;
    let packed = setup.cleanup(json!({ "mod": "CoopSlotLobby" })).await;

    unknown.assert_error().assert_text(
        "The project list of Workbench has no mod \"Charlie\". Its mods: Alpha, Bravo. Call \
         workbench_cleanup again with one of them.",
    );
    packed
        .assert_error()
        .assert_text_starts_with("The project list of Workbench has no mod \"CoopSlotLobby\".");
}

#[tokio::test]
async fn needs_a_mod_and_deletes_nothing_when_the_mod_is_empty() {
    let setup = Setup::new();
    let handler = setup.handler_file();
    fs::create_dir_all(handler.parent().unwrap()).unwrap();
    fs::write(&handler, "class ReforgerBridge {}").unwrap();

    let empty = setup.cleanup(json!({ "mod": "" })).await;
    let spaces = setup.cleanup(json!({ "mod": "   " })).await;

    let expected = "workbench_cleanup needs `mod`: the mod to clean up. The project list of \
                    Workbench has these mods: BridgeTest. Call workbench_cleanup again with \
                    `mod` set to one of them.";
    empty.assert_error().assert_text(expected);
    spaces.assert_error().assert_text(expected);
    assert!(handler.is_file());
}

#[tokio::test]
async fn needs_a_mod_when_the_mod_is_empty_and_the_project_list_has_no_mods() {
    let setup = Setup::with_projects(&[]);

    let answer = setup.cleanup(json!({ "mod": "" })).await;

    answer.assert_error().assert_text(
        "workbench_cleanup needs `mod`: the mod to clean up. The project list of Workbench has \
         no mods, so no mod has a Handler script to delete. If the mod is not in the list, call \
         workbench_launch without a mod to open the Workbench launcher, and ask the user to add \
         the mod there (Add Existing). Then call workbench_cleanup again with `mod` set to it.",
    );
}

#[tokio::test]
async fn labels_workbench_cleanup_as_destructive_and_safe_to_call_again() {
    let setup = Setup::new();
    let settings = setup.settings(Port::Valid(5775), None, Starter::PowerShell);
    let client = test_support::connect(router::<Server>(settings)).await;

    let tools = client.list_all_tools().await.unwrap();

    let tool = tools
        .iter()
        .find(|tool| tool.name == "workbench_cleanup")
        .unwrap();
    let labels = tool.annotations.clone().unwrap();
    assert_eq!(labels.read_only_hint, Some(false));
    assert_eq!(labels.destructive_hint, Some(true));
    assert_eq!(labels.idempotent_hint, Some(true));
    assert_eq!(labels.open_world_hint, Some(false));
}

#[tokio::test]
async fn names_a_listed_gproj_with_no_id_line_instead_of_only_saying_not_listed() {
    let setup = Setup::with_projects(&[]).with_gproj(
        "NoId",
        Some(b"GameProject {\n GUID \"8888888888888888\"\n TITLE \"NoId\"\n}"),
    );

    let answer = setup.cleanup(json!({ "mod": "NoId" })).await;

    answer.assert_error().assert_text(format!(
        "The project list of Workbench has no mod \"NoId\": it has no mods. The project list \
         names files that the bridge could not use: {}: it has no ID line. If your mod is one \
         of them, fix that file, then call again. Call workbench_launch without a mod to open \
         the Workbench launcher, and create the mod there.",
        setup.project("NoId").join("addon.gproj").display()
    ));
}
