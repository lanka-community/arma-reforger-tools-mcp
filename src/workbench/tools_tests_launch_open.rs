use serde_json::json;

use super::*;

#[tokio::test]
async fn starts_nothing_for_a_listed_mod_while_a_workbench_without_net_api_is_open() {
    let setup = Setup::new();

    for input in [json!({ "mod": "BridgeTest" }), json!({})] {
        let answer = setup
            .launch_that_changes_nothing(FakeTasklist::Works, open_workbench(), input)
            .await;

        answer.assert_error().assert_text(WORKBENCH_OPEN);
    }
}

#[tokio::test]
async fn starts_no_second_launcher_for_an_empty_project_list() {
    let setup = Setup::with_projects(&[]);

    let answer = setup
        .launch_that_changes_nothing(FakeTasklist::Works, open_workbench(), json!({}))
        .await;

    answer.assert_error().assert_text(WORKBENCH_OPEN);
}

#[tokio::test]
async fn starts_nothing_when_it_cannot_check_if_workbench_runs() {
    for setup in [Setup::new(), Setup::with_projects(&[])] {
        for (tasklist, reason) in [
            (
                FakeTasklist::FailsFor("ArmaReforgerWorkbench*"),
                "tasklist.exe failed (exit status: 1)",
            ),
            (
                FakeTasklist::NotStarted,
                "tasklist.exe did not start (entity not found)",
            ),
        ] {
            let answer = setup
                .launch_that_changes_nothing(tasklist, closed_workbench(), json!({}))
                .await;

            answer
                .assert_error()
                .assert_text(workbench_not_checked(reason));
        }
    }
}
