use std::sync::Arc;

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext},
    model::{
        CallToolRequestParams, CallToolResponse, Implementation, JsonObject, ServerCapabilities,
        ServerConfig, ToolAnnotations,
    },
    service::RequestContext,
    tool_handler,
    transport::stdio,
};

use crate::mcp::answer_size;
use crate::{api_docs, game_files, guid, reference_mods, script_diff, wiki, workbench};

const SERVER_GUIDE: &str =
    "Arma Reforger modding help. The script API, the wiki, and the game's own \
files are on this computer, so these Tools answer fast and need no internet.

- `api_search`: classes and methods of the Enfusion and Arma Reforger script API, with \
signatures and parent classes.
- `wiki_search`: find how-to pages of the Arma Reforger wiki and the Enfusion engine pages. \
`wiki_read`: read one page by its `title`. When the user names the page, call `wiki_read` \
directly.
- `game_find`: the scripts, Prefabs, and configs of the game and of the Workshop mods that \
Workbench downloaded. They are inside .pak archives, so grep, find, and file search cannot see \
them, and they are not in the project folder. When the user asks for the script of a class, \
call `game_find` directly with the class name as `query`.
- `game_read`: open one file of the game or of a downloaded mod by its `path`, and get its full \
text. When the user gives a file path and names a mod or the game, call `game_read` directly \
with that path. The file is inside a .pak archive, not in the project folder, so Read, cat, and \
find cannot open it. Do not call `game_find` first: a wrong path gives the closest real paths.
- `game_merge`: the final values of a Prefab after its parent Prefabs, by its `path`. Each \
value says which Prefab in the chain sets it. When the user asks what a Prefab really has, for \
example its range, its slots, or how many of something, call it directly, not `game_read`: \
`game_read` shows only the values that one file changes.
- `game_list`: the Workshop mods that Workbench downloaded, each with its ID, file count, and \
size. For the files of one mod with the size of each, call it with the mod name as `source`. For \
the size of one kind of file, call it directly with a part of their path as `path`: `path` \
\"scripts/\" gives the size of the scripts of each mod. It does not search file names: when the \
user asks which files have a word in their name, call `game_find`.
- `workbench_status`: the live state of the user's running Workbench: whether it runs, whether \
the Handler script of this plugin is loaded, and which mod is open. For how to do something in \
Workbench, use the wiki Tools.
- `workbench_launch`: start Workbench with the user's mod named in `mod`, and wait until it is \
ready. When Workbench runs already, it starts nothing and gives the next step. It finds the \
user's mods itself, so call it directly, also when the user names no mod, and do not look for a \
.gproj file first. For a mod that is not in the project list of Workbench yet, for example a new \
mod, call it directly with the path of the mod folder or of its .gproj file in `gproj`: it finds \
the .gproj file itself, adds the mod to the list, and opens it.
- `workbench_cleanup`: delete the Handler script of this plugin from the user's mod named in \
`mod`, before the user packs or publishes the mod. When the user wants to clean up a mod or \
get it ready to pack or publish, call it directly. It finds the mod itself and works when \
Workbench is closed, so do not look for files or call `workbench_status` first.
- `workbench_close`: close Workbench, also when the user asks to save the work first. It closes \
Workbench like its X button, and Workbench asks the user about unsaved work. Do not call \
`workbench_status` first.
- `reference_sync`: get, update, or clean up the Reference mods: the Workshop mods that the \
user's mod repos list for study. It downloads the missing ones and deletes the dropped ones. It \
finds and reads the lists itself, and they are not in the project folder, so call it directly, \
with no input, and do not look for the lists first.
- `script_sync`: download or update the local copy of the game scripts of every game version. \
`script_diff`: what Bohemia changed in the game scripts between two versions, `from` and `to`. \
With `file`, a script path or a class name, the diff of one script. With `file` and no `from`, the versions in which it changed. Call `script_diff` \
directly: when it needs `script_sync` first, its answer says so.
- `guid_generate`: make a new GUID for the .gproj file of a new mod. It takes no input. Do not \
make up a GUID or write a script for one.

A class name, a method signature, or a game file path from memory is often wrong. These Tools \
give the real one.";

#[derive(Clone)]
pub struct Server {
    tools: ToolRouter<Self>,
}

impl Server {
    pub fn new(tools: ToolRouter<Self>) -> Self {
        Self { tools }
    }
}

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the rmcp tool_handler macro writes list_tools as async"
)]
#[tool_handler(router = self.tools)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("reforger", env!("CARGO_PKG_VERSION")))
            .with_instructions(SERVER_GUIDE)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let cancelled = context.ct.clone();
        let call = self
            .tools
            .call(ToolCallContext::new(self, request, context));
        tokio::select! {
            response = call => response.map(cut_answer),
            () = cancelled.cancelled() => {
                Err(ErrorData::internal_error("Claude cancelled the call", None))
            }
        }
    }
}

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let server = Server::new(
        wiki::tools()?
            + api_docs::tools()?
            + game_files::tools()
            + workbench::tools()
            + reference_mods::tools()
            + script_diff::tools()
            + guid::tools(),
    );
    server.serve(stdio()).await?.waiting().await?;
    Ok(())
}

pub fn no_inputs() -> Arc<JsonObject> {
    let mut schema = JsonObject::new();
    schema.insert("type".to_owned(), "object".into());
    Arc::new(schema)
}

pub fn read_only_labels() -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(true)
        .destructive(false)
        .idempotent(true)
        .open_world(false)
}

fn cut_answer(response: CallToolResponse) -> CallToolResponse {
    match response {
        CallToolResponse::Complete(answer) => CallToolResponse::Complete(answer_size::cut(answer)),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rmcp::model::{CallToolRequest, CallToolResult, ClientRequest, Tool};
    use rmcp::service::PeerRequestOptions;
    use serde_json::Map;
    use tokio::sync::Notify;

    use super::*;
    use crate::mcp::test_support;

    #[tokio::test]
    async fn stops_a_tool_when_claude_cancels_the_call() {
        let started = Arc::new(Notify::new());
        let stopped = Arc::new(Notify::new());
        let client = test_support::connect(wait_forever_tool(&started, &stopped)).await;
        let request = ClientRequest::CallToolRequest(CallToolRequest::new(
            CallToolRequestParams::new("wait_forever"),
        ));

        let call = client
            .send_cancellable_request(request, PeerRequestOptions::no_options())
            .await
            .unwrap();
        started.notified().await;
        call.cancel(Some("the user pressed Esc".into()))
            .await
            .unwrap();

        tokio::time::timeout(Duration::from_secs(5), stopped.notified())
            .await
            .expect("the Tool still runs 5 seconds after the cancel");
    }

    fn wait_forever_tool(started: &Arc<Notify>, stopped: &Arc<Notify>) -> ToolRouter<Server> {
        let tool = Tool::new("wait_forever", "Waits until it is cancelled.", Map::new());
        let (started, stopped) = (Arc::clone(started), Arc::clone(stopped));
        ToolRouter::new().with_route((tool, move || {
            let guard = SignalOnDrop(Arc::clone(&stopped));
            started.notify_one();
            async move {
                let _guard = guard;
                std::future::pending::<CallToolResult>().await
            }
        }))
    }

    struct SignalOnDrop(Arc<Notify>);

    impl Drop for SignalOnDrop {
        fn drop(&mut self) {
            self.0.notify_one();
        }
    }
}
