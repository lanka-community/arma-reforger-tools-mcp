use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

#[test]
fn lists_the_classes_added_and_removed_and_the_pages_added_changed_and_removed() {
    let repo = sample_repo("lists_the_changes");
    write_classes(&repo, &["ActionManager", "SCR_OldMenu", "World"]);
    write_page(&repo, "arma_reforger/server_config.md", "old text\n");
    write_page(&repo, "arma_reforger/old_guide.md", "guide\n");
    write_page(&repo, "enfusionscriptapipublic/page_rpl.md", "same\n");
    let before = Snapshot::read(&repo).unwrap();

    write_classes(
        &repo,
        &["ActionManager", "SCR_NewMenu", "SCR_NewTool", "World"],
    );
    write_page(&repo, "arma_reforger/server_config.md", "new text\n");
    fs::remove_file(repo.join("src/wiki/pages/arma_reforger/old_guide.md")).unwrap();
    write_page(&repo, "arma_reforger/new_guide.md", "guide\n");
    let after = Snapshot::read(&repo).unwrap();

    assert_eq!(
        ChangeReport::between(&before, &after).to_string(),
        "Classes added (2): SCR_NewMenu, SCR_NewTool\n\
         Classes removed (1): SCR_OldMenu\n\
         Pages added (1): arma_reforger/new_guide.md\n\
         Pages changed (1): arma_reforger/server_config.md\n\
         Pages removed (1): arma_reforger/old_guide.md\n"
    );
}

#[test]
fn says_that_nothing_changed_when_the_files_are_the_same() {
    let repo = sample_repo("says_that_nothing_changed");
    write_classes(&repo, &["ActionManager"]);
    write_page(&repo, "arma_reforger/server_config.md", "text\n");
    let before = Snapshot::read(&repo).unwrap();

    let after = Snapshot::read(&repo).unwrap();

    assert_eq!(
        ChangeReport::between(&before, &after).to_string(),
        "No class and no page changed.\n"
    );
}

#[test]
fn names_only_the_lists_that_have_a_change() {
    let repo = sample_repo("names_only_the_lists_that_have_a_change");
    write_classes(&repo, &["ActionManager"]);
    write_page(&repo, "arma_reforger/server_config.md", "text\n");
    let before = Snapshot::read(&repo).unwrap();

    write_classes(&repo, &["ActionManager", "SCR_NewTool"]);
    let after = Snapshot::read(&repo).unwrap();

    assert_eq!(
        ChangeReport::between(&before, &after).to_string(),
        "Classes added (1): SCR_NewTool\n"
    );
}

#[test]
fn stops_when_a_class_line_has_no_name() {
    let repo = sample_repo("stops_when_a_class_line_has_no_name");
    let classes = repo.join("src/api-docs/classes.jsonl");
    fs::create_dir_all(classes.parent().unwrap()).unwrap();
    fs::write(&classes, "{\"source\":\"enfusion\"}\n").unwrap();

    let err = Snapshot::read(&repo).unwrap_err();

    assert!(
        matches!(
            err,
            Error::Refresh(RefreshError::ClassWithoutName { line: 1, .. })
        ),
        "{err}"
    );
    assert!(
        err.to_string()
            .ends_with("then run `cargo xtask refresh` again.")
    );
}

#[test]
fn names_the_file_the_line_and_the_fix_when_a_class_line_is_not_valid_json() {
    let repo = sample_repo("class_line_is_not_valid_json");
    write_classes(&repo, &["ActionManager"]);
    let classes = repo.join("src/api-docs/classes.jsonl");
    fs::write(
        &classes,
        fs::read_to_string(&classes).unwrap() + "{\"name\":\n",
    )
    .unwrap();

    let err = Snapshot::read(&repo).unwrap_err();

    assert!(
        matches!(
            err,
            Error::Refresh(RefreshError::BadClassLine { line: 2, .. })
        ),
        "{err}"
    );
    let text = err.to_string();
    assert!(text.starts_with(&format!("{} line 2 is not valid JSON: ", classes.display())));
    assert!(text.ends_with(
        "Run `cargo xtask import` to write the file again, then run `cargo xtask refresh` again."
    ));
}

#[cfg(unix)]
#[test]
fn stops_when_a_page_name_is_not_utf8() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let repo = sample_repo("page_name_is_not_utf8");
    write_classes(&repo, &["ActionManager"]);
    let pages = repo.join("src/wiki/pages/arma_reforger");
    fs::create_dir_all(&pages).unwrap();
    fs::write(pages.join(OsStr::from_bytes(b"guide\xff.md")), "a\n").unwrap();
    fs::write(pages.join(OsStr::from_bytes(b"guide\xfe.md")), "b\n").unwrap();

    let err = Snapshot::read(&repo).unwrap_err();

    assert!(matches!(err, Error::PageNameNotUtf8 { .. }), "{err}");
}

fn sample_repo(test: &str) -> PathBuf {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/.out/change_report")
        .join(test);
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join("src/wiki/pages")).unwrap();
    repo
}

fn write_classes(repo: &Path, names: &[&str]) {
    let path = repo.join("src/api-docs/classes.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut lines = String::new();
    for name in names {
        writeln!(
            lines,
            "{{\"name\":\"{name}\",\"source\":\"enfusion\",\"methods\":[]}}"
        )
        .unwrap();
    }
    fs::write(path, lines).unwrap();
}

fn write_page(repo: &Path, relative: &str, text: &str) {
    let path = repo.join("src/wiki/pages").join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
