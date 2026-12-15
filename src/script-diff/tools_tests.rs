use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::mcp::test_support::{self, Answer};

const GAME_MODE: &str = "scripts/Game/GameMode/SCR_BaseGameMode.c";

#[path = "tools_tests_diff.rs"]
mod diff;
#[path = "tools_tests_installed.rs"]
mod installed;

#[tokio::test]
async fn clones_the_repo_into_an_empty_folder_and_names_the_newest_version() {
    let setup = Setup::new();
    fs::create_dir(setup.clone_folder()).unwrap();

    let answer = setup.sync().await;

    answer.assert_ok().assert_text(format!(
        "Cloned the game scripts into {}. The clone has 3 game versions. The newest is 1.9.0.37.",
        setup.clone_folder().display()
    ));
    assert!(setup.clone_folder().join("HEAD").is_file());
    assert_eq!(
        fs::read_dir(setup.work.path()).unwrap().count(),
        2,
        "only the origin and the clone, no part folder"
    );
}

#[tokio::test]
async fn clones_into_a_folder_that_does_not_exist_yet() {
    let setup = Setup::new();

    setup.sync().await.assert_ok();

    assert!(setup.clone_folder().join("HEAD").is_file());
}

#[tokio::test]
async fn fetches_only_the_new_versions_on_a_second_call() {
    let setup = Setup::new();
    setup.sync().await.assert_ok();
    setup.origin_version(
        "1.9.0.42",
        &[("scripts/Core/Keep.c", "class Keep { int y; }\n")],
    );

    let second = setup.sync().await;
    let third = setup.sync().await;

    second.assert_ok().assert_text(
        "Fetched 1 new game version: 1.9.0.42. The clone has 4 game versions. The newest is \
         1.9.0.42.",
    );
    third
        .assert_ok()
        .assert_text("No new game version. The clone has 4 game versions. The newest is 1.9.0.42.");
}

#[tokio::test]
async fn refuses_a_folder_that_holds_other_files() {
    let setup = Setup::new();
    fs::create_dir(setup.clone_folder()).unwrap();
    fs::write(setup.clone_folder().join("notes.txt"), "mine").unwrap();

    let answer = setup.sync().await;

    answer.assert_error().assert_text_starts_with(format!(
        "{} is not empty and is not a clone of {}.",
        setup.clone_folder().display(),
        setup.origin().display()
    ));
    assert!(setup.clone_folder().join("notes.txt").is_file());
}

#[tokio::test]
async fn names_the_setting_when_the_folder_is_not_set() {
    let setup = Setup::new();
    let client = test_support::connect(router(Settings {
        folder: None,
        source_url: setup.origin().to_string_lossy().into_owned(),
        game: None,
    }))
    .await;

    let answer = test_support::call(&client, "script_sync", json!({})).await;

    answer
        .assert_error()
        .assert_text_starts_with("REFORGER_SCRIPT_DIFF_PATH is not set.");
}

#[tokio::test]
async fn asks_for_a_sync_before_the_first_diff() {
    let setup = Setup::new();

    let answer = setup
        .diff(json!({"from": "1.8.0.13", "to": "1.9.0.37"}))
        .await;

    answer.assert_error().assert_text(format!(
        "{} has no clone of the game scripts yet. Call `script_sync` first: it downloads about \
         14 MB one time.",
        setup.clone_folder().display()
    ));
}

struct Setup {
    work: TempDir,
}

impl Setup {
    fn new() -> Self {
        let setup = Self {
            work: TempDir::new().unwrap(),
        };
        fs::create_dir(setup.origin()).unwrap();
        git(
            &setup.origin(),
            &["init", "--quiet", "--initial-branch=main"],
        );
        setup.origin_commit(
            "Added: Readme / License files.",
            &[("README.md", "Scripts\n")],
        );
        setup.origin_version(
            "1.6.0.54",
            &[
                (GAME_MODE, "class SCR_BaseGameMode\n{\n\tint m_iScore;\n}\n"),
                ("scripts/Game/Old.c", "class Old {}\n"),
                ("scripts/Core/Keep.c", "class Keep {}\n"),
            ],
        );
        setup.origin_version("1.8.0.13", &[("scripts/Game/Other.c", "class Other {}\n")]);
        fs::remove_file(setup.origin().join("scripts/Game/Old.c")).unwrap();
        setup.origin_version(
            "1.9.0.37",
            &[
                (
                    GAME_MODE,
                    "class SCR_BaseGameMode\n{\n\tint m_iScore;\n\tint m_iRound;\n}\n",
                ),
                ("scripts/Game/New.c", "class New {}\n"),
                ("scripts/Game/Other.c", "class Other { int x; }\n"),
                ("README.md", "Scripts of 1.9.0.37\n"),
            ],
        );
        setup
    }

    fn origin(&self) -> PathBuf {
        self.work.path().join("origin")
    }

    fn clone_folder(&self) -> PathBuf {
        self.work.path().join("Script-Diff")
    }

    fn game_folder(&self) -> PathBuf {
        self.work.path().join("Arma Reforger")
    }

    fn origin_commit(&self, message: &str, files: &[(&str, &str)]) {
        for (path, text) in files {
            let file = self.origin().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        git(&self.origin(), &["add", "--all"]);
        git(&self.origin(), &["commit", "--quiet", "-m", message]);
    }

    fn origin_version(&self, version: &str, files: &[(&str, &str)]) {
        self.origin_commit(version, files);
        git(
            &self.origin(),
            &["tag", "-a", &format!("v{version}"), "-m", version],
        );
    }

    fn settings(&self) -> Settings {
        Settings {
            folder: Some(self.clone_folder().to_string_lossy().into_owned()),
            source_url: self.origin().to_string_lossy().into_owned(),
            game: self
                .game_folder()
                .exists()
                .then(|| self.game_folder().to_string_lossy().into_owned()),
        }
    }

    fn install_game(&self, exe: &[u8]) {
        fs::create_dir(self.game_folder()).unwrap();
        fs::write(self.game_folder().join("ArmaReforgerSteam.exe"), exe).unwrap();
    }

    async fn sync(&self) -> Answer {
        let client = test_support::connect(router(self.settings())).await;
        test_support::call(&client, "script_sync", json!({})).await
    }

    async fn diff(&self, input: Value) -> Answer {
        let client = test_support::connect(router(self.settings())).await;
        test_support::call(&client, "script_diff", input).await
    }

    async fn synced() -> Self {
        let setup = Self::new();
        setup.sync().await.assert_ok();
        setup
    }
}

fn git(folder: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
        ])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}
