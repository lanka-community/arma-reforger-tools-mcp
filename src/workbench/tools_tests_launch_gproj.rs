use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::json;

use super::*;
use crate::mcp::test_support::fake_workbench::{Reply, fake_workbench};
use crate::workbench::launch::StartCommand;
use crate::workbench::steam::FakeSteam;

fn unlisted_mod(setup: &Setup, id: &str, gproj: &str) -> PathBuf {
    let folder = setup.project(id);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("addon.gproj");
    fs::write(
        &file,
        format!(
            "GameProject {{\n ID \"{id}\"\n GUID \"{gproj}\"\n TITLE \"{id}\"\n Dependencies {{\n  \"58D0FB3206B6F859\"\n }}\n}}"
        ),
    )
    .unwrap();
    file
}

#[tokio::test]
async fn adds_a_new_mod_to_the_project_list_first_and_opens_it() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let listed_before = fs::read_to_string(setup.launch_list()).unwrap();
    let reply = Reply::ready().loading(&["ArmaReforger", "NewMod"]);

    let (answer, starts) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            reply,
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer
        .assert_ok()
        .assert_text_starts_with(format!(
            "workbench_launch added {} to the project list of Workbench ({}). Workbench \
             started with the mod NewMod and compiled the scripts.",
            gproj.display(),
            setup.launch_list().display()
        ))
        .assert_text_contains(format!(
            "The open mod project is NewMod in {}.",
            setup.project("NewMod").display()
        ));
    let new_entry = format!(
        "  WBProjectListItem {{\n   FilePath \"{}\"\n  }}\n",
        gproj.display()
    );
    let workbench_1_6_puts_a_new_entry_first =
        listed_before.replacen(" Projects {\n", &format!(" Projects {{\n{new_entry}"), 1);
    assert_eq!(
        fs::read_to_string(setup.launch_list()).unwrap(),
        workbench_1_6_puts_a_new_entry_first
    );
    assert!(
        starts.commands()[0].contains(&format!("gproj: Some({:?})", gproj.display().to_string())),
        "{:?}",
        starts.commands()
    );
}

#[tokio::test]
async fn writes_no_list_when_the_gproj_is_in_the_list_already() {
    let setup = Setup::new();
    let gproj = setup.project("BridgeTest").join("addon.gproj");
    let listed_before = snapshot(&setup.documents.path().join("profile"));

    let (answer, _) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            Reply::ready(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_ok().assert_text_starts_with(
        "Workbench started with the mod BridgeTest and compiled the scripts.",
    );
    assert_eq!(
        snapshot(&setup.documents.path().join("profile")),
        listed_before
    );
}

#[tokio::test]
async fn makes_the_project_list_of_the_user_when_it_is_missing() {
    let setup = Setup::with_projects(&[]);
    fs::remove_file(setup.launch_list()).unwrap();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let reply = Reply::ready().loading(&["ArmaReforger", "NewMod"]);

    let (answer, _) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            reply,
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_ok();
    assert_eq!(
        fs::read_to_string(setup.launch_list()).unwrap(),
        format!(
            "WBProjectList {{\n Projects {{\n  WBProjectListItem {{\n   FilePath \"{}\"\n  }}\n }}\n}}",
            gproj.display()
        )
    );
}

#[tokio::test]
async fn writes_no_list_while_a_workbench_window_is_open() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");

    let answer = setup
        .launch_that_changes_nothing(
            FakeTasklist::Works,
            open_workbench(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(WORKBENCH_OPEN);
}

#[tokio::test]
async fn writes_no_list_when_the_process_list_fails() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");

    let answer = setup
        .launch_that_changes_nothing(
            FakeTasklist::FailsFor("ArmaReforgerWorkbench*"),
            closed_workbench(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(workbench_not_checked(
        "tasklist.exe failed (exit status: 1)",
    ));
}

#[tokio::test]
async fn writes_no_list_when_workbench_opens_during_the_steam_login() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let files_before = snapshot(setup.documents.path());
    let starts = Starts::default();
    let record = starts.clone();
    let windows = Arc::new(FakeWindows {
        workbench_process: closed_workbench(),
        ..fake_windows(
            move |command: &StartCommand| record.push(command),
            false,
            false,
        )
    });
    let steam = FakeSteam::with_game_and_tools();
    let user_opens_workbench_then_logs_in = async {
        while windows.steam_starts.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        windows
            .workbench_process
            .running
            .store(true, Ordering::SeqCst);
        windows.steam_logged_in.store(true, Ordering::SeqCst);
    };

    let (answer, ()) = tokio::join!(
        setup.launch_on(
            free_port().await,
            &steam,
            Arc::clone(&windows),
            json!({ "gproj": gproj.to_str().unwrap() }),
        ),
        user_opens_workbench_then_logs_in
    );

    answer.assert_error().assert_text(WORKBENCH_OPEN);
    assert_eq!(snapshot(setup.documents.path()), files_before);
    assert_eq!(starts.count(), 0, "it started Workbench");
}

#[tokio::test]
async fn says_to_add_the_mod_by_hand_when_the_list_has_an_unknown_form() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    fs::write(setup.launch_list(), "WBProjectList {\n}").unwrap();

    let (answer, starts) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer
        .assert_error()
        .assert_text_starts_with(format!(
            "{} has no line \"Projects {{\", so workbench_launch did not change it.",
            setup.launch_list().display()
        ))
        .assert_text_contains("Add Existing Project");
    assert_eq!(
        fs::read_to_string(setup.launch_list()).unwrap(),
        "WBProjectList {\n}"
    );
    assert_eq!(starts.count(), 0, "it started Workbench");
}

#[tokio::test]
async fn says_the_path_is_not_a_gproj_file() {
    let setup = Setup::new();
    let folder = setup.project("NewMod");
    fs::create_dir_all(&folder).unwrap();
    let text_file = folder.join("addon.txt");
    fs::write(&text_file, "").unwrap();

    for path in [text_file.clone(), folder.clone()] {
        let (answer, starts) = setup
            .launch(
                &FakeSteam::with_game_and_tools(),
                json!({ "gproj": path.to_str().unwrap() }),
            )
            .await;

        answer.assert_error().assert_text(format!(
            "`gproj` must be the path of a mod folder or of its .gproj file, the project file of \
             the mod, for example D:\\Mods\\TrainingRange\\addon.gproj. {} is not a .gproj file \
             and not a folder with one. Call workbench_launch again with the path of the mod \
             folder or of the .gproj file in it.",
            path.display()
        ));
        assert_eq!(starts.count(), 0, "it started Workbench");
    }
}

#[tokio::test]
async fn opens_the_one_gproj_in_a_mod_folder() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let reply = Reply::ready().loading(&["ArmaReforger", "NewMod"]);

    let (answer, starts) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            reply,
            json!({ "gproj": format!("{}/", setup.project("NewMod").display()) }),
        )
        .await;

    answer.assert_ok().assert_text_starts_with(format!(
        "workbench_launch added {} to the project list of Workbench",
        gproj.display()
    ));
    assert!(
        starts.commands()[0].contains(&format!("gproj: Some({:?})", gproj.display().to_string())),
        "{:?}",
        starts.commands()
    );
}

#[tokio::test]
async fn names_the_gproj_files_when_a_folder_has_many() {
    let setup = Setup::new();
    let first = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let second = setup.project("NewMod").join("dev.gproj");
    fs::copy(&first, &second).unwrap();

    let (answer, starts) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": setup.project("NewMod").to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(format!(
        "The folder has more than one .gproj file: {}, {}. Call workbench_launch again with \
         `gproj` set to the path of one of them.",
        first.display(),
        second.display()
    ));
    assert_eq!(starts.count(), 0, "it started Workbench");
}

#[tokio::test]
async fn says_it_did_not_open_a_new_mod_when_workbench_runs_already() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");
    let listed_before = snapshot(&setup.documents.path().join("profile"));
    let port = fake_workbench(Reply::ready()).await;

    let (answer, starts) = setup
        .launch_to(
            port,
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_ok().assert_text_starts_with(format!(
        "Workbench was running already, so workbench_launch started nothing and did not open \
         {}. It adds a mod to the project list only while Workbench is closed. To open the mod, \
         ask the user to close Workbench, then call workbench_launch again. Workbench is \
         running",
        gproj.display()
    ));
    assert_eq!(starts.count(), 0);
    assert_eq!(
        snapshot(&setup.documents.path().join("profile")),
        listed_before
    );
}

#[tokio::test]
async fn checks_the_gproj_also_when_workbench_runs_already() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::ready()).await;
    let missing = setup.project("NewMod").join("addon.gproj");

    let (answer, _) = setup
        .launch_to(
            port,
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": missing.to_str().unwrap() }),
        )
        .await;

    answer
        .assert_error()
        .assert_text_starts_with(format!("There is no file {}.", missing.display()));
}

#[tokio::test]
async fn says_the_gproj_file_does_not_exist() {
    let setup = Setup::new();
    let missing = setup.project("NewMod").join("addon.gproj");

    let (answer, starts) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": missing.to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(format!(
        "There is no file {}. Check the path of the .gproj file in the mod folder. A path \
         works in Windows form (D:\\Mods\\TrainingRange\\addon.gproj) and in WSL form \
         (/mnt/d/Mods/TrainingRange/addon.gproj). Then call workbench_launch again.",
        missing.display()
    ));
    assert_eq!(starts.count(), 0, "it started Workbench");
}

#[tokio::test]
async fn says_to_fix_a_gproj_with_no_id() {
    let setup = Setup::new();
    let folder = setup.project("NewMod");
    fs::create_dir_all(&folder).unwrap();
    let gproj = folder.join("addon.gproj");
    fs::write(&gproj, "GameProject {\n GUID \"7777777777777777\"\n}").unwrap();

    let (answer, _) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(format!(
        "workbench_launch cannot open {}: it has no ID line. Fix the .gproj file: it needs an \
         ID line and a GUID line. Then call workbench_launch again.",
        gproj.display()
    ));
}

#[tokio::test]
async fn says_to_give_mod_or_gproj_but_not_both() {
    let setup = Setup::new();
    let gproj = unlisted_mod(&setup, "NewMod", "7777777777777777");

    let (answer, starts) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "mod": "BridgeTest", "gproj": gproj.to_str().unwrap() }),
        )
        .await;

    answer.assert_error().assert_text(
        "workbench_launch takes `mod` or `gproj`, not both. Give `mod` for a mod in the project \
         list of Workbench, or `gproj` for the path of a .gproj file. Then call workbench_launch \
         again.",
    );
    assert_eq!(starts.count(), 0, "it started Workbench");
}
