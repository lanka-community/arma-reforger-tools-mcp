use std::fmt;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    BadPageHeader { path: &'static str },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadPageHeader { path } => write!(
                f,
                "src/wiki/pages/{path} has no valid header with `title:` and `url:`. Run `cargo xtask import` again."
            ),
        }
    }
}

impl std::error::Error for Error {}
