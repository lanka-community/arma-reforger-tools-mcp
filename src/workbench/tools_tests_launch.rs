use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::json;

use super::*;
use crate::mcp::test_support::fake_workbench::{Reload, Reply, fake_workbench, free_port};
use crate::workbench::install::HANDLER_SCRIPT;
use crate::workbench::launch::{FakePowerShell, FakeWindows, StartCommand};
use crate::workbench::steam::{App, FakeSteam};

#[tokio::test]
async fn starts_workbench_with_the_one_mod_and_waits_for_the_scripts() {
    let setup = Setup::new();
    let steam = FakeSteam::with_game_and_tools();

    let (answer, starts) = setup
        .launch_starting(&steam, Reply::ready(), json!({}))
        .await;

    answer.assert_ok().assert_text(format!(
        "Workbench started with the mod BridgeTest and compiled the scripts. Workbench is \
         running, and the Handler script is loaded (version {}). The open mod project is \
         BridgeTest in {}. {NEXT_STEP}",
        env!("CARGO_PKG_VERSION"),
        setup.project("BridgeTest").display()
    ));
    let started = starts.commands();
    let [command] = started.as_slice() else {
        panic!("it started Workbench {} times", started.len());
    };
    assert!(
        command.contains(r#"\\Workbench\\ArmaReforgerWorkbenchSteamDiag.exe""#),
        "{command}"
    );
    assert!(
        command.contains(r#"\\steamapps\\common\\Arma Reforger""#),
        "{command}"
    );
    assert!(
        command.contains(&format!(
            "gproj: Some({:?})",
            setup
                .project("BridgeTest")
                .join("addon.gproj")
                .display()
                .to_string()
        )),
        "{command}"
    );
    assert_eq!(
        fs::read_to_string(setup.handler_file()).unwrap(),
        *HANDLER_SCRIPT,
        "it did not copy the Handler script before the start"
    );
}

#[tokio::test]
async fn starts_nothing_when_workbench_runs_already() {
    let setup = Setup::new();
    let port = fake_workbench(Reply::ready()).await;

    let (answer, starts) = setup
        .launch_to(port, &FakeSteam::without_library(), json!({}))
        .await;

    answer.assert_ok().assert_text_starts_with(
        "Workbench was running already, so workbench_launch started nothing. Workbench is \
         running, and the Handler script is loaded",
    );
    assert_eq!(starts.count(), 0);
}

#[tokio::test]
async fn starts_steam_first_when_no_user_is_logged_in() {
    let setup = Setup::new();
    let steam = FakeSteam::with_game_and_tools();
    let port = free_port().await;
    let starts = Starts::default();
    let start = start_fake_workbench(port, Reply::ready(), &starts);
    let windows = Arc::new_cyclic(|windows: &std::sync::Weak<FakeWindows>| {
        let windows = windows.clone();
        fake_windows(
            move |command: &StartCommand| {
                let windows = windows.upgrade().unwrap();
                assert!(windows.steam_logged_in.load(Ordering::SeqCst));
                start(command);
            },
            false,
            true,
        )
    });

    let answer = setup
        .launch_on(port, &steam, Arc::clone(&windows), json!({}))
        .await;

    answer.assert_ok().assert_text_starts_with(
        "No user was logged in to Steam, so workbench_launch started Steam. Workbench \
         started with the mod BridgeTest and compiled the scripts.",
    );
    assert_eq!(
        *windows.steam_starts.lock().unwrap(),
        [format!(r"{}\steam.exe", steam.path().display())]
    );
    assert_eq!(starts.count(), 1);
}

#[tokio::test]
async fn starts_no_steam_when_a_user_is_logged_in() {
    let setup = Setup::new();
    let steam = FakeSteam::with_game_and_tools();
    let port = free_port().await;
    let start = start_fake_workbench(port, Reply::ready(), &Starts::default());
    let windows = Arc::new(fake_windows(start, true, true));

    let answer = setup
        .launch_on(port, &steam, Arc::clone(&windows), json!({}))
        .await;

    answer
        .assert_ok()
        .assert_text_starts_with("Workbench started with the mod BridgeTest");
    assert!(windows.steam_starts.lock().unwrap().is_empty());
}

#[tokio::test]
async fn starts_nothing_when_it_cannot_check_if_steam_runs() {
    let setup = Setup::new();
    let starts = Starts::default();
    let record = starts.clone();
    let windows = Arc::new(FakeWindows {
        tasklist: FakeTasklist::FailsFor("steam.exe"),
        ..fake_windows(
            move |command: &StartCommand| record.push(command),
            true,
            true,
        )
    });

    let answer = setup
        .launch_on(
            free_port().await,
            &FakeSteam::with_game_and_tools(),
            Arc::clone(&windows),
            json!({}),
        )
        .await;

    answer.assert_error().assert_text(
        "Workbench needs Steam with a logged-in user, and workbench_launch could not check if \
         Steam runs: tasklist.exe failed (exit status: 1). Ask the user to log in to Steam, \
         start Arma Reforger Tools from Steam, and open the mod. Then call workbench_status.",
    );
    assert!(windows.steam_starts.lock().unwrap().is_empty());
    assert_eq!(starts.count(), 0, "it started Workbench");
}

#[tokio::test]
async fn says_to_start_steam_by_hand_when_powershell_does_not_start_it() {
    for (powershell, reason) in broken_powershells() {
        let no_steam_user = false;

        let answer = launch_with_powershell(powershell, no_steam_user).await;

        answer.assert_error().assert_text(format!(
            "Workbench needs Steam with a logged-in user, and no user was logged in. The bridge \
             could not start Steam through PowerShell: {reason}. Start Steam yourself, log in, \
             and call workbench_launch again."
        ));
    }
}

#[tokio::test]
async fn says_to_start_workbench_by_hand_when_powershell_does_not_start_it() {
    for (powershell, reason) in broken_powershells() {
        let steam_user = true;

        let answer = launch_with_powershell(powershell, steam_user).await;

        answer.assert_error().assert_text(format!(
            "The bridge could not start Workbench through PowerShell: {reason}. Start Arma \
             Reforger Tools from Steam yourself, open your mod, and call workbench_status."
        ));
    }
}

fn broken_powershells() -> [(FakePowerShell, &'static str); 2] {
    [
        (FakePowerShell::NotStarted, "entity not found"),
        (
            FakePowerShell::Fails,
            "PowerShell ended with exit status: 1",
        ),
    ]
}

async fn launch_with_powershell(powershell: FakePowerShell, logged_in: bool) -> Answer {
    let windows = Arc::new(FakeWindows {
        powershell,
        ..fake_windows(|_| {}, logged_in, true)
    });
    Setup::new()
        .launch_on(
            free_port().await,
            &FakeSteam::with_game_and_tools(),
            windows,
            json!({}),
        )
        .await
}

#[tokio::test]
async fn says_to_log_in_to_steam_when_no_user_logs_in() {
    let setup = Setup::new();
    let steam = FakeSteam::with_game_and_tools();
    let starts = Starts::default();
    let record = starts.clone();
    let windows = Arc::new(fake_windows(
        move |command: &StartCommand| record.push(command),
        false,
        false,
    ));

    let answer = setup
        .launch_on(free_port().await, &steam, Arc::clone(&windows), json!({}))
        .await;

    answer.assert_error().assert_text(
        "Workbench needs Steam with a logged-in user. The bridge started Steam, but no user \
         logged in within 0 seconds. Ask the user to log in to Steam, or to wait until the Steam \
         update ends. Then call workbench_launch again.",
    );
    assert_eq!(windows.steam_starts.lock().unwrap().len(), 1);
    assert_eq!(starts.count(), 0, "it started Workbench");
    assert!(
        !setup.handler_file().exists(),
        "it copied the Handler script into the mod"
    );
}

#[tokio::test]
async fn says_how_to_install_arma_reforger_tools_when_steam_does_not_have_them() {
    let setup = Setup::new();

    let (answer, _) = setup
        .launch(&FakeSteam::with(&[App::Game]), json!({}))
        .await;

    answer.assert_error().assert_text(
        "Arma Reforger Tools is not installed in Steam. Install it: open \
         steam://install/1874910 in a browser, or find Arma Reforger Tools in the Steam library \
         and click Install. Then call workbench_launch again.",
    );
}

#[tokio::test]
async fn says_how_to_install_the_game_when_steam_does_not_have_it() {
    let setup = Setup::new();

    let (answer, _) = setup
        .launch(&FakeSteam::with(&[App::Tools]), json!({}))
        .await;

    answer
        .assert_error()
        .assert_text_starts_with("Arma Reforger is not installed in Steam.")
        .assert_text_contains("steam://install/1874880");
}

#[tokio::test]
async fn says_how_to_install_steam_when_the_steam_folder_has_no_library() {
    let setup = Setup::new();

    let (answer, _) = setup.launch(&FakeSteam::without_library(), json!({})).await;

    answer
        .assert_error()
        .assert_text_starts_with("The bridge did not find Steam");
}

#[tokio::test]
async fn names_the_mods_when_there_are_many_and_claude_named_none() {
    let setup = Setup::with_projects(&[
        ("Alpha", "4444444444444444", &[]),
        ("Bravo", "5555555555555555", &[]),
    ]);

    let (answer, _) = setup
        .launch(&FakeSteam::with_game_and_tools(), json!({}))
        .await;

    answer.assert_error().assert_text(
        "The project list of Workbench has more than one mod: Alpha, Bravo. Call \
         workbench_launch again with `mod` set to one of them.",
    );
}

#[tokio::test]
async fn names_the_real_mods_when_the_mod_is_unknown() {
    let setup = Setup::with_projects(&[
        ("Alpha", "4444444444444444", &[]),
        ("Bravo", "5555555555555555", &[]),
    ]);

    let (answer, _) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "mod": "Charlie" }),
        )
        .await;

    answer.assert_error().assert_text(
        "The project list of Workbench has no mod \"Charlie\". Its mods: Alpha, Bravo. Call \
         workbench_launch again with one of them.",
    );
}

#[tokio::test]
async fn opens_the_mod_that_claude_named_in_any_case() {
    let setup = Setup::with_projects(&[
        ("Alpha", "4444444444444444", &[]),
        ("Bravo", "5555555555555555", &[]),
    ]);
    let reply = Reply::ready().loading(&["ArmaReforger", "Bravo"]);

    let (answer, starts) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            reply,
            json!({ "mod": "bravo" }),
        )
        .await;

    answer
        .assert_ok()
        .assert_text_starts_with("Workbench started with the mod Bravo and compiled the scripts.");
    assert!(starts.commands()[0].contains("Bravo"));
}

#[tokio::test]
async fn opens_the_launcher_when_the_user_has_no_mod() {
    let setup = Setup::with_projects(&[]);

    let (answer, starts) = setup
        .launch(&FakeSteam::with_game_and_tools(), json!({}))
        .await;

    answer.assert_ok().assert_text(
        "Workbench started on its launcher, because the project list of Workbench has no mod. \
             Ask the user to create a mod there (Create New) or to add one (Add Existing). Then \
             call workbench_status.",
    );
    let started = starts.commands();
    assert!(started[0].contains("gproj: None"), "{started:?}");
}

#[tokio::test]
async fn names_a_listed_gproj_that_is_not_utf_8_when_it_opens_the_launcher() {
    let setup = Setup::with_projects(&[]).with_gproj(
        "Broken",
        Some(b"GameProject {\n ID \"Broken\"\n GUID \"7777777777777777\"\n TITLE \"Caf\xe9\"\n}"),
    );

    let (answer, starts) = setup
        .launch(&FakeSteam::with_game_and_tools(), json!({}))
        .await;

    answer.assert_ok().assert_text(format!(
        "Workbench started on its launcher, because the project list of Workbench has no mod \
         that the bridge can use. The project list names files that the bridge could not use: \
         {}: stream did not contain valid UTF-8. If your mod is one of them, first call \
         workbench_close to close the launcher, then fix that file, then call workbench_launch \
         again. If your mod is not one of them, keep the launcher open and ask the user to \
         create a mod there (Create New) or to add one (Add Existing), then call \
         workbench_status.",
        setup.project("Broken").join("addon.gproj").display()
    ));
    let started = starts.commands();
    assert!(started[0].contains("gproj: None"), "{started:?}");
}

#[tokio::test]
async fn says_to_fix_the_scripts_when_a_started_workbench_does_not_compile_them() {
    let setup = Setup::new();
    let reply = Reply::workbench(None, Reload::CompilationFailed);

    let (answer, _) = setup
        .launch_starting(&FakeSteam::with_game_and_tools(), reply, json!({}))
        .await;

    answer.assert_error().assert_text_starts_with(
        "Workbench was started, but its scripts were not compiled after 0 seconds. Open the \
         Script Editor",
    );
}

#[tokio::test]
async fn says_to_turn_on_the_net_api_when_a_started_workbench_never_answers() {
    let setup = Setup::new();

    let (answer, _) = setup
        .launch(&FakeSteam::with_game_and_tools(), json!({}))
        .await;

    answer.assert_error().assert_text_starts_with(
        "Workbench was started, but its NET API did not answer in 0 seconds. In Workbench, \
         turn on File > Options > General > Net API",
    );
}

#[tokio::test]
async fn names_the_folder_of_the_downloaded_mods_in_the_start() {
    let mut setup = Setup::new();
    setup.downloads = Some("/mnt/d/DownloadedMods".to_owned());

    let (answer, starts) = setup
        .launch_starting(&FakeSteam::with_game_and_tools(), Reply::ready(), json!({}))
        .await;

    answer.assert_ok();
    let started = starts.commands();
    assert!(
        started[0].contains(r#"addons: Some("D:\\DownloadedMods\\addons")"#),
        "{}",
        started[0]
    );
}

#[tokio::test]
async fn gives_the_log_errors_when_a_started_workbench_does_not_load_the_mod() {
    let setup = Setup::new();
    let workbench_1_6_logs_older_then_newest_with_bridgetest_missing_a_dependency = [
        (
            "logs_2026-11-16_22-56-50",
            "Addon 'Old' dependency 'AAAAAAAAAAAAAAAA' can't be added",
        ),
        (
            "logs_2026-11-17_02-19-25",
            "Addon 'BridgeTest' dependency '672B195EAD3036D4' can't be added",
        ),
    ];
    for (folder, line) in workbench_1_6_logs_older_then_newest_with_bridgetest_missing_a_dependency
    {
        let logs = setup.documents.path().join("logs").join(folder);
        fs::create_dir_all(&logs).unwrap();
        fs::write(
            logs.join("error.log"),
            format!(
                "Log error.log started at 2026-11-17 02:19:26\n02:19:26.290   ENGINE    (E): {line}\n\
                 02:19:29.368    SCRIPT    (W): 'GetRefCount' is obsolete\n"
            ),
        )
        .unwrap();
    }
    let reply = Reply::workbench(None, Reload::Loads).loading(&["ArmaReforger"]);

    let (answer, _) = setup
        .launch_starting(
            &FakeSteam::with_game_and_tools(),
            reply,
            json!({ "mod": "BridgeTest" }),
        )
        .await;

    answer
        .assert_error()
        .assert_text_starts_with(
            "Workbench started, but it did not load the mod BridgeTest: it has only the game \
             open. Errors in the Workbench log: Addon 'BridgeTest' dependency '672B195EAD3036D4' \
             can't be added. When a dependency",
        )
        .assert_text_contains("REFORGER_WORKBENCH_PROFILE_PATH");
}

#[tokio::test]
async fn never_offers_a_downloaded_mod_to_open() {
    let setup = Setup::new().with_packed("CoopSlotLobby", "672B195EAD3036D4");
    let steam = FakeSteam::with_game_and_tools();

    let (named, _) = setup
        .launch(&steam, json!({ "mod": "CoopSlotLobby" }))
        .await;
    let (unnamed, _) = setup
        .launch_starting(&steam, Reply::ready(), json!({}))
        .await;

    named.assert_error().assert_text_starts_with(
        "The project list of Workbench has no mod \"CoopSlotLobby\". Its mods: BridgeTest.",
    );
    unnamed
        .assert_ok()
        .assert_text_starts_with("Workbench started with the mod BridgeTest");
}

#[tokio::test]
async fn skips_a_listed_gproj_that_does_not_exist_without_a_word() {
    let setup = Setup::with_projects(&[
        ("Alpha", "4444444444444444", &[]),
        ("Bravo", "5555555555555555", &[]),
    ])
    .with_gproj("Deleted", None);

    let (answer, _) = setup
        .launch(
            &FakeSteam::with_game_and_tools(),
            json!({ "mod": "Deleted" }),
        )
        .await;

    answer.assert_error().assert_text(
        "The project list of Workbench has no mod \"Deleted\". Its mods: Alpha, Bravo. Call \
         workbench_launch again with one of them.",
    );
}
