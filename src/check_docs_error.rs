pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "reforger check-docs cannot read src/import-facts.json, which is built into the \
         program: {0}. Run `cargo xtask import`, then `cargo build --release`."
    )]
    SavedFacts(#[source] serde_json::Error),

    #[error("reforger check-docs cannot write its warning to stdout: {0}")]
    Write(#[from] std::io::Error),
}
