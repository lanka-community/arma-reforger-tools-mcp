use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::workbench::Bridge;

pub enum Reply {
    Workbench {
        loaded: Vec<String>,
        handler_script: Mutex<Option<String>>,
        reload: Reload,
        workshop: Option<Arc<Workshop>>,
        calls: HandlerCalls,
        script_after_ping: Option<String>,
    },

    Silent,

    Reset,

    Bytes(Vec<u8>),
}

#[derive(Clone, Default)]
pub struct HandlerCalls(Arc<Mutex<Vec<HandlerCall>>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandlerCall {
    content_hash: Option<String>,
    action: String,
}

impl HandlerCall {
    pub fn to(script: &str, action: &str) -> Self {
        Self {
            content_hash: string_constant(script, "CONTENT_HASH").map(str::to_owned),
            action: action.to_owned(),
        }
    }
}

impl HandlerCalls {
    pub fn all(&self) -> Vec<HandlerCall> {
        self.0.lock().unwrap().clone()
    }

    fn push(&self, call: HandlerCall) {
        self.0.lock().unwrap().push(call);
    }
}

#[derive(Clone, Copy)]
pub enum Reload {
    Loads,

    CompilationFailed,

    KeepsOld,
}

impl Reply {
    pub fn ready() -> Self {
        Self::workbench(Some(Bridge::handler_script_for_test()), Reload::Loads)
    }

    pub fn workbench(handler_script: Option<&str>, reload: Reload) -> Self {
        Self::Workbench {
            loaded: vec!["ArmaReforger".to_owned(), "BridgeTest".to_owned()],
            handler_script: Mutex::new(handler_script.map(str::to_owned)),
            reload,
            workshop: None,
            calls: HandlerCalls::default(),
            script_after_ping: None,
        }
    }

    pub fn with_workshop(mut self, new: Arc<Workshop>) -> Self {
        if let Self::Workbench { workshop, .. } = &mut self {
            *workshop = Some(new);
        }
        self
    }

    pub fn loading(mut self, ids: &[&str]) -> Self {
        if let Self::Workbench { loaded, .. } = &mut self {
            *loaded = ids.iter().map(|id| (*id).to_owned()).collect();
        }
        self
    }

    pub fn recording(mut self, record: &HandlerCalls) -> Self {
        if let Self::Workbench { calls, .. } = &mut self {
            *calls = record.clone();
        }
        self
    }

    pub fn changing_script_after_ping(mut self, script: &str) -> Self {
        if let Self::Workbench {
            script_after_ping, ..
        } = &mut self
        {
            *script_after_ping = Some(script.to_owned());
        }
        self
    }
}

pub struct Workshop {
    addons: PathBuf,
    mods: Mutex<BTreeMap<String, WorkshopMod>>,

    started_unknown: Mutex<BTreeSet<String>>,

    progress_delay: Mutex<Duration>,
}

struct WorkshopMod {
    name: String,
    version: String,
    license: String,
    percent: u8,
    starts: usize,

    in_handler_memory: bool,
    complete: bool,
}

impl Workshop {
    pub fn new(addons: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            addons,
            mods: Mutex::new(BTreeMap::new()),
            started_unknown: Mutex::new(BTreeSet::new()),
            progress_delay: Mutex::new(Duration::ZERO),
        })
    }

    pub fn add(&self, id: &str, name: &str, version: &str, license: &str, percent: u8) {
        self.mods.lock().unwrap().insert(
            id.to_owned(),
            WorkshopMod {
                name: name.to_owned(),
                version: version.to_owned(),
                license: license.to_owned(),
                percent,
                starts: 0,
                in_handler_memory: false,
                complete: false,
            },
        );
    }

    pub async fn start_workbench(self: &Arc<Self>) -> u16 {
        fake_workbench(Reply::ready().with_workshop(Arc::clone(self))).await
    }

    pub fn finish(&self, id: &str) {
        let mut mods = self.mods.lock().unwrap();
        self.complete(id, mods.get_mut(id).unwrap());
    }

    pub fn answer_progress_after(&self, delay: Duration) {
        *self.progress_delay.lock().unwrap() = delay;
    }

    pub fn forget(&self) {
        for workshop_mod in self.mods.lock().unwrap().values_mut() {
            workshop_mod.in_handler_memory = false;
            workshop_mod.complete = false;
        }
        self.started_unknown.lock().unwrap().clear();
    }

    pub fn starts(&self, id: &str) -> usize {
        self.mods.lock().unwrap().get(id).map_or(0, |m| m.starts)
    }

    fn answer(&self, action: &str, id: &str) -> Value {
        let mut mods = self.mods.lock().unwrap();
        let Some(workshop_mod) = mods.get_mut(id) else {
            let mut started = self.started_unknown.lock().unwrap();
            return match action {
                "reference_download" => {
                    started.insert(id.to_owned());
                    json!({})
                }
                _ if started.contains(id) => json!({
                    "state": "failed",
                    "reason": "the Workshop has no mod with this ID"
                }),
                _ => json!({ "state": "unknown" }),
            };
        };
        match action {
            "reference_download" => {
                workshop_mod.starts += 1;
                if workshop_mod.in_handler_memory && !workshop_mod.complete {
                    return json!({});
                }
                workshop_mod.in_handler_memory = true;
                workshop_mod.complete = false;
                if workshop_mod.percent == 100 {
                    self.complete(id, workshop_mod);
                }
                json!({})
            }
            _ if !workshop_mod.in_handler_memory => json!({ "state": "unknown" }),
            _ if workshop_mod.complete => json!({
                "state": "complete",
                "name": workshop_mod.name,
                "mod_version": workshop_mod.version,
                "license": workshop_mod.license
            }),
            _ => json!({ "state": "downloading", "percent": workshop_mod.percent }),
        }
    }

    fn complete(&self, id: &str, workshop_mod: &mut WorkshopMod) {
        workshop_mod.complete = true;
        let folder = self.addons.join(format!("{}_{id}", workshop_mod.name));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("data.pak"), "pak").unwrap();
    }
}

pub async fn fake_workbench(reply: Reply) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    serve(listener, Arc::new(reply));
    port
}

pub async fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

pub fn serve(listener: TcpListener, reply: Arc<Reply>) {
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let reply = Arc::clone(&reply);
            tokio::spawn(async move {
                if let Reply::Reset = reply.as_ref() {
                    close_with_the_request_unread_so_the_system_sends_a_reset(stream).await;
                    return;
                }
                let mut request = Vec::new();
                stream.read_to_end(&mut request).await.unwrap();
                if let Reply::Workbench {
                    workshop: Some(workshop),
                    ..
                } = reply.as_ref()
                {
                    let payload: Value = serde_json::from_slice(json_payload(&request)).unwrap();
                    if payload["action"] == "reference_progress" {
                        let delay = *workshop.progress_delay.lock().unwrap();
                        tokio::time::sleep(delay).await;
                    }
                }
                let bytes = match reply.as_ref() {
                    Reply::Silent => {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        return;
                    }
                    Reply::Reset => return,
                    Reply::Bytes(bytes) => bytes.clone(),
                    Reply::Workbench {
                        loaded,
                        handler_script,
                        reload,
                        workshop,
                        calls,
                        script_after_ping,
                    } => {
                        let mut script = handler_script.lock().unwrap();
                        let payload: Value =
                            serde_json::from_slice(json_payload(&request)).unwrap();
                        let action = payload["action"].as_str().unwrap_or_default();
                        if let Some(script) = script.as_deref()
                            && payload["APIFunc"] == "ReforgerBridge"
                        {
                            calls.push(HandlerCall::to(script, action));
                        }
                        let bytes = answer_like_workbench(
                            &payload,
                            loaded,
                            &mut script,
                            *reload,
                            workshop.as_deref(),
                        );
                        if action == "ping"
                            && let Some(other) = script_after_ping
                        {
                            *script = Some(other.clone());
                        }
                        bytes
                    }
                };
                stream.write_all(&bytes).await.unwrap();
            });
        }
    });
}

async fn close_with_the_request_unread_so_the_system_sends_a_reset(stream: TcpStream) {
    let time_for_the_request_to_arrive = Duration::from_millis(100);
    tokio::time::sleep(time_for_the_request_to_arrive).await;
    drop(stream);
}

fn push_pascal_string(bytes: &mut Vec<u8>, text: &str) {
    let len = u32::try_from(text.len()).unwrap();
    bytes.extend_from_slice(&len.to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

fn answer_like_workbench(
    payload: &Value,
    loaded: &[String],
    handler_script: &mut Option<String>,
    reload: Reload,
    workshop: Option<&Workshop>,
) -> Vec<u8> {
    let (status, body) = match (
        payload["APIFunc"].as_str().unwrap(),
        handler_script.as_deref(),
    ) {
        ("GetLoadedProjects", _) => ("Ok", json!({ "Loaded Projects": loaded })),
        ("IsWorkbenchRunning", _) => (
            "Ok",
            json!({
                "IsRunning": true,
                "ScriptsCompiled": !matches!(reload, Reload::CompilationFailed)
            }),
        ),
        ("ReloadScripts", _) => match reload {
            Reload::Loads => {
                *handler_script = Some(Bridge::handler_script_for_test().to_owned());
                if let Some(workshop) = workshop {
                    workshop.forget();
                }
                ("Ok", json!({}))
            }
            Reload::CompilationFailed => ("Compilation failed", json!({})),
            Reload::KeepsOld => ("Ok", json!({})),
        },
        ("ReforgerBridge", Some(script)) => {
            let action = payload["action"].as_str().unwrap_or_default();
            let mut body = match (action, workshop) {
                ("reference_download" | "reference_progress", Some(workshop)) => {
                    workshop.answer(action, payload["id"].as_str().unwrap_or_default())
                }
                _ => json!({}),
            };
            body["version"] = json!(string_constant(script, "VERSION"));
            if let Some(hash) = string_constant(script, "CONTENT_HASH") {
                body["content_hash"] = json!(hash);
            }
            body["action"] = json!(action);
            body["error"] = json!("");
            ("Ok", body)
        }
        _ => ("Undefined API func", json!({})),
    };
    let mut bytes = Vec::new();
    push_pascal_string(&mut bytes, status);
    push_pascal_string(&mut bytes, &body.to_string());
    bytes
}

fn string_constant<'a>(script: &'a str, name: &str) -> Option<&'a str> {
    let (_, value) = script.split_once(&format!("static const string {name} = \""))?;
    value.split_once('"').map(|(value, _)| value)
}

fn json_payload(request: &[u8]) -> &[u8] {
    let mut rest = request.get(4..).unwrap();
    let mut last = rest;
    while let Some((len, after)) = rest.split_first_chunk::<4>() {
        let len = usize::try_from(u32::from_le_bytes(*len)).unwrap();
        let (text, after) = after.split_at(len);
        last = text;
        rest = after;
    }
    last
}
