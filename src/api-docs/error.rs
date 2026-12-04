pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "Line {line} of src/api-docs/classes.jsonl is not a valid class ({error}). Run `cargo xtask import` again."
    )]
    BadClassLine {
        line: usize,
        #[source]
        error: serde_json::Error,
    },
}
