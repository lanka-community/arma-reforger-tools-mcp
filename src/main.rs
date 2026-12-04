mod answer_size;
#[path = "api-docs/mod.rs"]
mod api_docs;
#[path = "game-files/mod.rs"]
mod game_files;
mod guid;
mod host_path;
mod mod_folder;
#[path = "reference-mods/mod.rs"]
mod reference_mods;
mod server;
mod wiki;
mod workbench;
mod workbench_documents;
mod wsl;

#[cfg(test)]
mod test_support;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing_subscriber::filter::LevelFilter::INFO)
        .init();
    server::run().await
}
