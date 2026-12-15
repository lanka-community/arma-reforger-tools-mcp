use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::*;
use crate::mcp::test_support::fake_workbench::{Reply, free_port, serve};
use crate::mcp::test_support::{self, Answer};
use crate::server::Server;
use crate::workbench::close::{FakeProcess, OnClose};
use crate::workbench::launch::{FakePowerShell, FakeWindows, StartCommand};
use crate::workbench::settings::{Port, Starter};
use crate::workbench::steam::{FakeSteam, FakeTasklist};

const NEXT_STEP: &str = "The Workbench Tools can use it now. Before you pack or publish the mod, \
                         call workbench_cleanup to delete its folder \
                         Scripts/WorkbenchGame/ReforgerBridge: Workbench packs the Handler \
                         script with the mod.";

const WORKBENCH_OPEN: &str = "A Workbench process runs, but its NET API does not answer, so \
                              workbench_launch did not start a second Workbench. If the \
                              Workbench launcher is open, call workbench_close, then call \
                              workbench_launch again. If Workbench is still loading, wait, then \
                              call workbench_status. If Workbench is open with a mod, turn on \
                              File > Options > General > Net API in Workbench, and check that \
                              REFORGER_WORKBENCH_HOST and REFORGER_WORKBENCH_PORT match it. Then \
                              call workbench_status.";

#[path = "tools_tests_status.rs"]
mod status;

#[path = "tools_tests_launch.rs"]
mod launch;

#[path = "tools_tests_launch_gproj.rs"]
mod launch_gproj;

#[path = "tools_tests_launch_open.rs"]
mod launch_open;

#[path = "tools_tests_cleanup.rs"]
mod cleanup;

#[path = "tools_tests_close.rs"]
mod close;

const LAUNCH_LIST: &str = "profile/.projectList_app1874880_user76561198896621760.conf";

struct Setup {
    documents: tempfile::TempDir,

    downloads: Option<String>,
}

impl Setup {
    fn new() -> Self {
        Self::with_projects(&[("BridgeTest", "6AE15995AB330875", &[])])
    }

    fn with_projects(projects: &[(&str, &str, &[&str])]) -> Self {
        let documents = tempfile::tempdir().unwrap();
        let setup = Self {
            documents,
            downloads: None,
        };
        let mut workbench_1_6_project_list = "WBProjectList {\n Projects {\n".to_owned();
        for (id, guid, dependencies) in projects {
            let folder = setup.project(id);
            fs::create_dir_all(&folder).unwrap();
            let mut workbench_1_6_gproj =
                format!("GameProject {{\n ID \"{id}\"\n GUID \"{guid}\"\n TITLE \"{id}\"\n");
            workbench_1_6_gproj.push_str(" Dependencies {\n  \"58D0FB3206B6F859\"\n");
            for dependency in *dependencies {
                let _ = writeln!(workbench_1_6_gproj, "  \"{dependency}\"");
            }
            workbench_1_6_gproj.push_str(" }\n}");
            let file = folder.join("addon.gproj");
            fs::write(&file, workbench_1_6_gproj).unwrap();
            let _ = writeln!(
                workbench_1_6_project_list,
                "  WBProjectListItem {{\n   FilePath \"{}\"\n  }}",
                file.display()
            );
        }
        workbench_1_6_project_list.push_str(" }\n}\n");
        fs::create_dir_all(setup.documents.path().join("profile")).unwrap();
        fs::write(setup.launch_list(), workbench_1_6_project_list).unwrap();
        setup
    }

    fn with_packed(self, id: &str, guid: &str) -> Self {
        let folder = self.project(id);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("addon.gproj");
        fs::write(
            &file,
            format!("GameProject {{\n ID \"{id}\"\n GUID \"{guid}\"\n TITLE \"{id}\"\n}}"),
        )
        .unwrap();
        fs::write(folder.join("data.pak"), "").unwrap();
        self.add_to_list(&file);
        self
    }

    fn with_gproj(self, folder: &str, text: Option<&[u8]>) -> Self {
        let folder = self.project(folder);
        let file = folder.join("addon.gproj");
        if let Some(text) = text {
            fs::create_dir_all(&folder).unwrap();
            fs::write(&file, text).unwrap();
        }
        self.add_to_list(&file);
        self
    }

    fn add_to_list(&self, file: &Path) {
        let list = self
            .documents
            .path()
            .join("profile/.projectList_app1874910_user1.conf");
        let mut text = fs::read_to_string(&list)
            .unwrap_or_else(|_| "WBProjectList {\n Projects {\n }\n}\n".to_owned());
        let item = format!(
            "  WBProjectListItem {{\n   FilePath \"{}\"\n  }}\n }}\n}}\n",
            file.display()
        );
        text.truncate(text.rfind(" }\n}").unwrap());
        text.push_str(&item);
        fs::write(&list, text).unwrap();
    }

    fn launch_list(&self) -> PathBuf {
        self.documents.path().join(LAUNCH_LIST)
    }

    fn project(&self, id: &str) -> PathBuf {
        self.documents.path().join("Mods").join(id)
    }

    fn handler_file(&self) -> PathBuf {
        self.project("BridgeTest")
            .join("Scripts/WorkbenchGame/ReforgerBridge/ReforgerBridge.c")
    }

    async fn status(&self, port: u16) -> Answer {
        self.status_on(Port::Valid(port)).await
    }

    async fn status_on(&self, port: Port) -> Answer {
        let settings = self.settings(port, None, Starter::PowerShell);
        let client = test_support::connect(router::<Server>(settings)).await;
        test_support::call(&client, "workbench_status", json!({})).await
    }

    async fn launch(&self, steam: &FakeSteam, input: Value) -> (Answer, Starts) {
        self.launch_to(free_port().await, steam, input).await
    }

    async fn launch_to(&self, port: u16, steam: &FakeSteam, input: Value) -> (Answer, Starts) {
        let starts = Starts::default();
        let record = starts.clone();
        let start = move |command: &StartCommand| record.push(command);
        let answer = self.launch_with(port, steam, start, input).await;
        (answer, starts)
    }

    async fn launch_starting(
        &self,
        steam: &FakeSteam,
        reply: Reply,
        input: Value,
    ) -> (Answer, Starts) {
        let port = free_port().await;
        let starts = Starts::default();
        let start = start_fake_workbench(port, reply, &starts);
        let answer = self.launch_with(port, steam, start, input).await;
        (answer, starts)
    }

    async fn launch_with(
        &self,
        port: u16,
        steam: &FakeSteam,
        start: impl Fn(&StartCommand) + Send + Sync + 'static,
        input: Value,
    ) -> Answer {
        let windows = Arc::new(fake_windows(start, true, true));
        self.launch_on(port, steam, windows, input).await
    }

    async fn launch_on(
        &self,
        port: u16,
        steam: &FakeSteam,
        windows: Arc<FakeWindows>,
        input: Value,
    ) -> Answer {
        let settings = self.settings(
            Port::Valid(port),
            Some(steam.path().to_str().unwrap().to_owned()),
            Starter::Test(windows),
        );
        let client = test_support::connect(router::<Server>(settings)).await;
        test_support::call(&client, "workbench_launch", input).await
    }

    async fn launch_that_changes_nothing(
        &self,
        tasklist: FakeTasklist,
        workbench_process: FakeProcess,
        input: Value,
    ) -> Answer {
        let starts = Starts::default();
        let record = starts.clone();
        let no_steam_user = false;
        let windows = Arc::new(FakeWindows {
            tasklist,
            workbench_process,
            ..fake_windows(
                move |command: &StartCommand| record.push(command),
                no_steam_user,
                true,
            )
        });
        let files_before = snapshot(self.documents.path());

        let answer = self
            .launch_on(
                free_port().await,
                &FakeSteam::with_game_and_tools(),
                Arc::clone(&windows),
                input,
            )
            .await;

        assert_eq!(starts.count(), 0, "it started Workbench");
        assert!(
            windows.steam_starts.lock().unwrap().is_empty(),
            "it started Steam"
        );
        assert_eq!(
            snapshot(self.documents.path()),
            files_before,
            "it changed the project list or a mod"
        );
        answer
    }

    async fn cleanup(&self, input: Value) -> Answer {
        let port = Port::Valid(free_port().await);
        let settings = self.settings(port, None, Starter::PowerShell);
        let client = test_support::connect(router::<Server>(settings)).await;
        test_support::call(&client, "workbench_cleanup", input).await
    }

    async fn close(&self, windows: Arc<FakeWindows>) -> Answer {
        let port = Port::Valid(free_port().await);
        let settings = self.settings(port, None, Starter::Test(windows));
        let client = test_support::connect(router::<Server>(settings)).await;
        test_support::call(&client, "workbench_close", json!({})).await
    }

    fn settings(&self, port: Port, steam: Option<String>, starter: Starter) -> Settings {
        Settings {
            host: Some("127.0.0.1".to_owned()),
            port,
            documents: Some(self.documents.path().to_str().unwrap().to_owned()),
            downloads: self.downloads.clone(),
            connect_timeout: Duration::from_secs(2),
            answer_timeout: Duration::from_millis(300),
            reload_timeout: Duration::from_secs(2),
            steam,
            starter,
            steam_timeout: Duration::from_millis(300),
            start_timeout: Duration::from_millis(600),
            close_timeout: Duration::from_millis(300),
            poll_interval: Duration::from_millis(50),
        }
    }
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    files
}

fn fake_windows(
    start: impl Fn(&StartCommand) + Send + Sync + 'static,
    logged_in: bool,
    logs_in: bool,
) -> FakeWindows {
    FakeWindows {
        start_workbench: Box::new(start),
        steam_logged_in: AtomicBool::new(logged_in),
        steam_logs_in: logs_in,
        steam_starts: Mutex::new(Vec::new()),
        powershell: FakePowerShell::Works,
        tasklist: FakeTasklist::Works,
        workbench_process: FakeProcess::new(false, OnClose::Ends { after_polls: 0 }),
    }
}

fn open_workbench() -> FakeProcess {
    FakeProcess::new(true, OnClose::HasNoMainWindow)
}

fn closed_workbench() -> FakeProcess {
    FakeProcess::new(false, OnClose::HasNoMainWindow)
}

fn workbench_not_checked(reason: &str) -> String {
    format!(
        "workbench_launch could not check if a Workbench process runs: {reason}. It did not \
         start Workbench, because a Workbench may be open already. Call workbench_launch again. \
         If the check fails again, ask the user to open the mod in the open Workbench, or to \
         start Arma Reforger Tools from Steam and open the mod there. In the Workbench launcher, \
         Create New makes a mod and Add Existing adds one. Then call workbench_status."
    )
}

#[derive(Clone, Default)]
struct Starts(Arc<Mutex<Vec<String>>>);

impl Starts {
    fn push(&self, command: &StartCommand) {
        self.0.lock().unwrap().push(format!("{command:?}"));
    }

    fn commands(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }
}

fn start_fake_workbench(
    port: u16,
    reply: Reply,
    starts: &Starts,
) -> impl Fn(&StartCommand) + Send + Sync + 'static {
    let reply = Arc::new(reply);
    let starts = starts.clone();
    move |command: &StartCommand| {
        starts.push(command);
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        serve(TcpListener::from_std(listener).unwrap(), Arc::clone(&reply));
    }
}
