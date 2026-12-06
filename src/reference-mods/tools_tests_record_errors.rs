use std::fs;

use super::*;
use crate::mcp::test_support::fake_workbench::Workshop;

const READ_ONLY_HINT: &str = "Check that the folder is not read-only, then call again.";

impl Setup {
    fn block_record_writes(&self) {
        fs::create_dir(self.addons().join(".reference-mods.jsonl.tmp")).unwrap();
    }

    fn record_path(&self) -> String {
        self.addons()
            .join(".reference-mods.jsonl")
            .display()
            .to_string()
    }

    fn list_missing(&self) {
        self.list(
            "TvtMission",
            &format!(r#"{{"id":"{MISSING}","name":"S3C_CameraFix"}}"#),
        );
    }
}

#[tokio::test]
async fn says_that_mods_were_deleted_when_the_record_write_after_the_deletes_fails() {
    let setup = Setup::new();
    setup.mod_folder(&format!("OldMod_{DROPPED}"));
    setup.record(&[record_line(DROPPED, &format!("OldMod_{DROPPED}"), "APL-SA")]);
    setup.block_record_writes();

    let answer = setup.sync().await;

    answer
        .assert_error()
        .assert_text_starts_with(format!(
            "The Tool deleted mods, but could not write the record {}: ",
            setup.record_path()
        ))
        .assert_text_ends_with(READ_ONLY_HINT);
}

#[tokio::test]
async fn says_that_workbench_started_the_downloads_when_the_record_write_after_the_starts_fails() {
    let setup = Setup::new();
    setup.list_missing();
    let workshop = Workshop::new(setup.addons());
    workshop.add(MISSING, "S3C_CameraFix", "1.0.2", "APL-SA", 40);
    let port = workshop.start_workbench().await;
    setup.block_record_writes();

    let answer = setup.call_on_new_server(port).await;

    answer
        .assert_error()
        .assert_text_starts_with(format!(
            "Workbench started the downloads, but the Tool could not record them in {}: ",
            setup.record_path()
        ))
        .assert_text_ends_with(READ_ONLY_HINT);
    assert_eq!(workshop.starts(MISSING), 1);
}

#[tokio::test]
async fn says_that_the_downloads_ended_when_the_record_write_after_the_wait_fails() {
    let setup = Setup::new();
    setup.list_missing();
    let workshop = Workshop::new(setup.addons());
    workshop.add(MISSING, "S3C_CameraFix", "1.0.2", "APL-SA", 40);
    let port = workshop.start_workbench().await;
    setup.call_on_new_server(port).await;
    workshop.finish(MISSING);
    setup.block_record_writes();

    let answer = setup.call_on_new_server(port).await;

    answer
        .assert_error()
        .assert_text_starts_with(format!(
            "The downloads ended, but the Tool could not record their result in {}: ",
            setup.record_path()
        ))
        .assert_text_ends_with(READ_ONLY_HINT);
    assert_eq!(setup.record_text(), started_line(MISSING, "S3C_CameraFix"));
}
