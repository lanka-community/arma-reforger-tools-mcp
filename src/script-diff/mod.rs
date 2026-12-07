#![doc = include_str!("README.md")]

mod diff;
mod error;
mod files;
mod git;
mod history;
mod settings;
mod sync;
mod tools;
mod versions;

use error::{Error, Result};
pub use tools::tools;
