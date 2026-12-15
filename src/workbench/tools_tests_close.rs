use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::*;

#[tokio::test]
async fn closes_workbench_and_waits_until_it_ends() {
    let setup = Setup::new();
    let windows = workbench_that(true, OnClose::Ends { after_polls: 3 });

    let answer = setup.close(Arc::clone(&windows)).await;

    answer.assert_ok().assert_text(
        "Workbench is closed. workbench_close asked it to close the normal way, like the X \
         button of its window, and Workbench ended. To start it again, call workbench_launch.",
    );
    assert_eq!(windows.workbench_process.requests.load(Ordering::SeqCst), 1);
    assert!(!windows.workbench_process.running.load(Ordering::SeqCst));
}

#[tokio::test]
async fn says_that_workbench_waits_for_the_user_when_it_asks_about_unsaved_work() {
    let setup = Setup::new();
    let questions = vec![
        "World editor - closing".to_owned(),
        "Script editor - closing".to_owned(),
    ];
    let windows = workbench_that(true, OnClose::Asks(questions));

    let answer = setup.close(Arc::clone(&windows)).await;

    answer.assert_ok().assert_text(
        "workbench_close asked Workbench to close the normal way, like the X button of its \
         window, but Workbench still runs after 0 seconds. Workbench waits for the user: it \
         asks \"Do you want to save changes?\" in these windows: World editor - closing; Script \
         editor - closing. Ask the user to answer in Workbench: Yes saves the work, No drops \
         it, and Cancel keeps Workbench open. workbench_close never stops Workbench by force. \
         To see if Workbench closed, call workbench_close again: it does not ask a second \
         time while a question is open.",
    );
    assert!(windows.workbench_process.running.load(Ordering::SeqCst));
}

#[tokio::test]
async fn says_that_workbench_is_busy_when_it_runs_with_no_question_after_the_wait() {
    let setup = Setup::new();
    let windows = workbench_that(true, OnClose::Asks(Vec::new()));

    let answer = setup.close(windows).await;

    answer
        .assert_ok()
        .assert_text_contains(
            "but Workbench still runs after 0 seconds. Workbench waits for the user, or it is \
             still busy: it shows no question now.",
        )
        .assert_text_missing("in these windows");
}

#[tokio::test]
async fn says_so_and_closes_nothing_when_workbench_does_not_run() {
    let setup = Setup::new();
    let windows = workbench_that(false, OnClose::Ends { after_polls: 0 });

    let answer = setup.close(Arc::clone(&windows)).await;

    answer
        .assert_ok()
        .assert_text("Workbench is not running, so workbench_close closed nothing.");
    assert_eq!(windows.workbench_process.requests.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn gives_an_error_when_workbench_runs_with_no_main_window() {
    let setup = Setup::new();
    let windows = workbench_that(true, OnClose::HasNoMainWindow);

    let answer = setup.close(Arc::clone(&windows)).await;

    answer.assert_error().assert_text_starts_with(
        "Workbench runs, but workbench_close found no main window of Workbench",
    );
    assert!(windows.workbench_process.running.load(Ordering::SeqCst));
}

#[tokio::test]
async fn says_it_does_not_know_if_workbench_closed_when_the_process_list_fails() {
    let setup = Setup::new();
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
        let windows = Arc::new(FakeWindows {
            tasklist,
            workbench_process: FakeProcess::new(true, OnClose::Asks(Vec::new())),
            ..fake_windows(|_| {}, true, true)
        });

        let answer = setup.close(windows).await;

        answer.assert_error().assert_text(format!(
            "workbench_close asked Workbench to close, but it could not check if Workbench \
             still runs: {reason}. Ask the user if Workbench is closed. If it shows a question, \
             the user must answer it."
        ));
    }
}

fn workbench_that(running: bool, on_close: OnClose) -> Arc<FakeWindows> {
    Arc::new(FakeWindows {
        workbench_process: FakeProcess::new(running, on_close),
        ..fake_windows(|_| {}, true, true)
    })
}
