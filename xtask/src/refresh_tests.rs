use std::fs::{self, File};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};

use super::*;
use crate::import_facts::TOOLS_APP;

const TOOLS_MANIFEST: &str = include_str!("../../src/steam/samples/appmanifest_1874910.acf");
const DAY: Duration = Duration::from_hours(24);

#[test]
fn numbers_the_steps_in_the_order_of_the_step_list() {
    let headings: Vec<String> = Step::ALL.iter().map(|step| step.heading()).collect();

    assert_eq!(
        headings,
        [
            "\n=== refresh 1/6: compare the installed Arma Reforger Tools build with the saved one",
            "\n=== refresh 2/6: check the age of the wiki export",
            "\n=== refresh 3/6: import the Knowledge base",
            "\n=== refresh 4/6: cargo nextest run --run-ignored all --test knowledge_base --test server",
            "\n=== refresh 5/6: cargo build --release",
            "\n=== refresh 6/6: report the changes of the Knowledge base",
        ]
    );
}

#[test]
fn says_that_the_api_docs_need_the_import_when_the_installed_build_is_another_one() {
    let repo = sample_repo("api_docs_need_the_import");
    write_facts(&repo, "{\"tools_buildid\": 26600000");

    let line = compare_builds(&repo, &sample_docs(&repo)).unwrap();

    assert_eq!(
        line,
        "The API docs are from Arma Reforger Tools build 26600000, but build 26634956 is \
         installed. The import in step 3 updates them."
    );
}

#[test]
fn says_that_the_api_docs_are_current_when_the_installed_build_is_the_saved_one() {
    let repo = sample_repo("api_docs_are_current");
    write_facts(&repo, "{\"tools_buildid\": 26634956");

    let line = compare_builds(&repo, &sample_docs(&repo)).unwrap();

    assert_eq!(
        line,
        "The API docs are from the installed Arma Reforger Tools build 26634956."
    );
}

#[test]
fn names_the_file_and_the_fix_when_the_saved_facts_are_not_valid_json() {
    let repo = sample_repo("saved_facts_are_not_valid_json");
    fs::write(repo.join("src/import-facts.json"), "{\"tools_buildid\": ").unwrap();

    let err = compare_builds(&repo, &sample_docs(&repo)).unwrap_err();

    assert!(
        matches!(err, Error::Refresh(RefreshError::BadFacts { .. })),
        "{err}"
    );
    let text = err.to_string();
    assert!(text.starts_with(&format!(
        "{} is not valid JSON of the import facts: ",
        repo.join("src/import-facts.json").display()
    )));
    assert!(text.ends_with(
        "Run `cargo xtask import` to write it again, then run `cargo xtask refresh` again."
    ));
}

#[test]
fn gives_only_the_age_of_an_export_of_30_days_or_less() {
    let repo = sample_repo("export_of_30_days");
    let now = SystemTime::now();
    write_export(&repo, now - 30 * DAY - Duration::from_mins(10));

    let line = export_age(&repo, now).unwrap();

    assert_eq!(line, "src/wiki/source/export.xml is 30 days old.");
}

#[test]
fn names_the_wiki_export_skill_when_the_export_is_older_than_30_days() {
    let repo = sample_repo("export_older_than_30_days");
    let now = SystemTime::now();
    write_export(&repo, now - 31 * DAY);

    let line = export_age(&repo, now).unwrap();

    assert_eq!(
        line,
        "src/wiki/source/export.xml is 31 days old. The import in step 3 uses it as it is. To \
         get the current wiki pages, run the developer skill `wiki-export` \
         (.claude/skills/wiki-export/) after this refresh: it saves a new export.xml and \
         imports it."
    );
}

#[test]
fn takes_the_age_of_a_committed_export_from_its_commit() {
    let repo = sample_repo("committed_export");
    let now = SystemTime::now();
    write_export(&repo, now);
    commit_all(&repo, now - 3 * DAY - Duration::from_mins(10));

    let line = export_age(&repo, now).unwrap();

    assert_eq!(line, "src/wiki/source/export.xml is 3 days old.");
}

#[test]
fn names_the_wiki_export_skill_when_the_export_is_missing() {
    let repo = sample_repo("export_is_missing");

    let err = export_age(&repo, SystemTime::now()).unwrap_err();

    assert_eq!(
        err.to_string(),
        format!(
            "{} is missing. Run the developer skill `wiki-export` \
             (.claude/skills/wiki-export/) to save it from the wiki, then run `cargo xtask \
             refresh` again.",
            repo.join("src/wiki/source/export.xml").display()
        )
    );
}

#[test]
fn says_to_use_a_git_clone_when_the_repo_is_not_one() {
    let repo = sample_repo("repo_is_not_a_git_clone");
    fs::remove_dir_all(repo.join(".git")).unwrap();
    fs::write(repo.join(".git"), "not a git folder\n").unwrap();
    write_export(&repo, SystemTime::now());

    let err = export_age(&repo, SystemTime::now()).unwrap_err();

    assert!(
        matches!(err, Error::Refresh(RefreshError::Git { .. })),
        "{err}"
    );
    assert!(
        err.to_string()
            .ends_with("Run refresh in a git clone of this repo.")
    );
}

fn sample_repo(test: &str) -> PathBuf {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/.out/refresh")
        .join(test);
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join("src/wiki/source")).unwrap();
    git(&repo, &["init", "--quiet"], None);
    repo
}

fn sample_docs(repo: &Path) -> PathBuf {
    let library = repo.join("steam");
    let docs = library.join("steamapps/common/Arma Reforger Tools/Workbench/docs");
    fs::create_dir_all(&docs).unwrap();
    fs::write(
        library.join(format!("steamapps/appmanifest_{TOOLS_APP}.acf")),
        TOOLS_MANIFEST,
    )
    .unwrap();
    docs
}

fn write_facts(repo: &Path, start: &str) {
    fs::write(
        repo.join("src/import-facts.json"),
        format!(
            "{start}, \"wiki_pages\": 1, \"engine_pages\": 1, \"enfusion_classes\": 1, \
             \"arma_classes\": 1}}\n"
        ),
    )
    .unwrap();
}

fn write_export(repo: &Path, modified: SystemTime) {
    let path = repo.join("src/wiki/source/export.xml");
    fs::write(&path, "<mediawiki/>\n").unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

fn commit_all(repo: &Path, at: SystemTime) {
    let seconds = at.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    git(repo, &["add", "--all"], None);
    git(
        repo,
        &[
            "-c",
            "user.name=refresh test",
            "-c",
            "user.email=refresh@test",
            "commit",
            "--quiet",
            "--message=sample",
        ],
        Some(&format!("@{seconds} +0000")),
    );
}

fn git(repo: &Path, args: &[&str], date: Option<&str>) {
    let mut command = Command::new("git");
    command.args(args).current_dir(repo);
    if let Some(date) = date {
        command
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date);
    }
    assert!(command.status().unwrap().success(), "git {args:?}");
}
