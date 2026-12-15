use serde_json::Map;

use super::*;
use crate::mcp::test_support::fake_workbench::{HandlerCall, HandlerCalls, Reload, fake_workbench};
use crate::workbench::install::{HANDLER_SCRIPT, changed_handler_script_of_the_same_version};

const ACTION: &str = "reference_download";

#[tokio::test]
async fn sends_the_action_only_to_the_new_handler_when_workbench_runs_an_old_one() {
    let old = changed_handler_script_of_the_same_version();

    let (result, calls) = call(Reply::workbench(Some(&old), Reload::Loads), ACTION).await;

    result.unwrap();
    assert_eq!(
        calls,
        [
            HandlerCall::to(&old, "ping"),
            HandlerCall::to(&HANDLER_SCRIPT, "ping"),
            HandlerCall::to(&HANDLER_SCRIPT, ACTION),
        ]
    );
}

#[tokio::test]
async fn sends_the_action_once_when_the_handler_is_missing() {
    let (result, calls) = call(Reply::workbench(None, Reload::Loads), ACTION).await;

    result.unwrap();
    assert_eq!(
        calls,
        [
            HandlerCall::to(&HANDLER_SCRIPT, "ping"),
            HandlerCall::to(&HANDLER_SCRIPT, ACTION)
        ]
    );
}

#[tokio::test]
async fn never_sends_the_action_when_the_reload_keeps_the_old_handler() {
    let old = changed_handler_script_of_the_same_version();

    let (result, calls) = call(Reply::workbench(Some(&old), Reload::KeepsOld), ACTION).await;

    assert!(matches!(result, Err(Error::HandlerNotLoaded { .. })));
    assert_eq!(
        calls,
        [HandlerCall::to(&old, "ping"), HandlerCall::to(&old, "ping")]
    );
}

#[tokio::test]
async fn sends_ping_once_when_it_only_loads_the_handler() {
    let calls = HandlerCalls::default();
    let port = fake_workbench(Reply::ready().recording(&calls)).await;

    let answer = Setup::new().status(port).await;

    answer.assert_ok();
    let calls = calls.all();
    assert_eq!(calls, [HandlerCall::to(&HANDLER_SCRIPT, "ping")]);
}

#[tokio::test]
async fn does_not_send_the_action_again_when_the_handler_changes_after_the_ping() {
    let other = changed_handler_script_of_the_same_version();

    let (result, calls) = call(Reply::ready().changing_script_after_ping(&other), ACTION).await;

    assert!(matches!(result, Err(Error::HandlerReplaced)));
    assert_eq!(
        calls,
        [
            HandlerCall::to(&HANDLER_SCRIPT, "ping"),
            HandlerCall::to(&other, ACTION)
        ]
    );
}

async fn call(reply: Reply, action: &str) -> (Result<()>, Vec<HandlerCall>) {
    let setup = Setup::new();
    let calls = HandlerCalls::default();
    let port = fake_workbench(reply.recording(&calls)).await;
    let bridge = Bridge::for_test(port, setup.documents.path());
    let mut result = None;
    let _ = bridge
        .tool_answer(async |calls| {
            result = Some(calls.call(action, Map::new()).await.map(|_| ()));
            Ok::<_, Error>(String::new())
        })
        .await;
    (result.unwrap(), calls.all())
}
