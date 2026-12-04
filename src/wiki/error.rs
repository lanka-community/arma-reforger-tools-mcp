pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "src/wiki/pages/{path} has no valid header with `title:` and `url:`. Run `cargo xtask import` again."
    )]
    BadPageHeader { path: &'static str },
}
