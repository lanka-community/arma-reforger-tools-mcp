use std::fs;
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::mcp::test_support::fake_workbench::{Reload, Reply, Workshop, fake_workbench};

const NOTE: &str = "Note: Workbench had another Handler script, so the bridge copied the script of \
                    this server into the open mod and asked Workbench to reload the scripts. The \
                    other script can come from another version of this plugin, or from another \
                    server that uses the same Workbench. A reload clears the downloads that the \
                    Handler script knew. If reference_sync has a download that is not complete, \
                    call reference_sync again: when Workbench no longer knows the download and \
                    addons has no folder of the mod, it starts the download again. If this note \
                    comes back, check if another Claude Code session uses this Workbench, and \
                    close that session.";

const OTHER_SCRIPT: &str = r#"static const string VERSION = "0.0.1";"#;

#[tokio::test]
async fn says_once_that_the_bridge_replaced_another_script_during_two_downloads() {
    let setup = setup_with_two_listed_mods();
    let workshop = workshop_with_two_mods(&setup, 40);
    let first = setup
        .call_on_new_server(workshop.start_workbench().await)
        .await;
    let workshop = workshop_with_two_mods(&setup, 100);
    let port = workbench_with_script(Some(OTHER_SCRIPT), &workshop).await;

    let after_replacement = setup.call_on_new_server(port).await;
    let next = setup.call_on_new_server(port).await;

    first.assert_ok().assert_text(format!(
        "S3C_CameraFix ({MISSING}), license unknown: downloading 40%\n\
         tvtLobby ({KEPT}), license unknown: downloading 40%"
    ));
    after_replacement.assert_ok().assert_text(format!(
        "S3C_CameraFix ({MISSING}), license APL-SA: downloaded\n\
         tvtLobby ({KEPT}), license MIT: downloaded\n\n{NOTE}"
    ));
    assert_eq!((workshop.starts(MISSING), workshop.starts(KEPT)), (1, 1));
    next.assert_ok().assert_text_missing("Note:");
}

#[tokio::test]
async fn says_that_the_bridge_replaced_another_script_when_the_wait_ends_during_that_call() {
    let setup = setup_with_two_listed_mods();
    setup.record(&[started_line(MISSING, "S3C_CameraFix").trim_end().to_owned()]);
    let workshop = workshop_with_two_mods(&setup, 40);
    let longer_than_the_wait = Duration::from_millis(250);
    workshop.answer_progress_after(longer_than_the_wait);
    let port = workbench_with_script(Some(OTHER_SCRIPT), &workshop).await;

    let answer = setup.call_on_new_server(port).await;

    answer
        .assert_ok()
        .assert_text_contains("Workbench did not answer the progress question within the wait")
        .assert_text_ends_with(format!("\n\n{NOTE}"));
}

#[tokio::test]
async fn gives_no_note_when_the_script_was_missing_or_already_loaded() {
    for script in [None, Some(Bridge::handler_script_for_test())] {
        let setup = setup_with_two_listed_mods();
        let workshop = workshop_with_two_mods(&setup, 100);
        let port = workbench_with_script(script, &workshop).await;

        let answer = setup.call_on_new_server(port).await;

        answer.assert_ok().assert_text(format!(
            "S3C_CameraFix ({MISSING}), license APL-SA: downloaded\n\
             tvtLobby ({KEPT}), license MIT: downloaded"
        ));
    }
}

fn setup_with_two_listed_mods() -> Setup {
    let setup = Setup::new();
    setup.list(
        "TvtMission",
        &format!(
            "{{\"id\":\"{MISSING}\",\"name\":\"S3C_CameraFix\"}}\n{{\"id\":\"{KEPT}\",\"name\":\"tvtLobby\"}}\n"
        ),
    );
    let project = setup.documents.path().join("BridgeTest");
    let gproj = project.join("addon.gproj");
    fs::create_dir(&project).unwrap();
    fs::write(
        &gproj,
        "GameProject {\n ID \"BridgeTest\"\n GUID \"6AE15995AB330875\"\n}",
    )
    .unwrap();
    let profile = setup.documents.path().join("profile");
    fs::create_dir(&profile).unwrap();
    fs::write(
        profile.join(".projectList_app1874880_user1.conf"),
        format!(
            "WBProjectList {{\n Projects {{\n  WBProjectListItem {{\n   FilePath \"{}\"\n  }}\n }}\n}}\n",
            gproj.display()
        ),
    )
    .unwrap();
    setup
}

fn workshop_with_two_mods(setup: &Setup, percent: u8) -> Arc<Workshop> {
    let workshop = Workshop::new(setup.addons());
    workshop.add(MISSING, "S3C_CameraFix", "1.0.2", "APL-SA", percent);
    workshop.add(KEPT, "tvtLobby", "1.0.0", "MIT", percent);
    workshop
}

async fn workbench_with_script(script: Option<&str>, workshop: &Arc<Workshop>) -> u16 {
    fake_workbench(Reply::workbench(script, Reload::Loads).with_workshop(Arc::clone(workshop)))
        .await
}
