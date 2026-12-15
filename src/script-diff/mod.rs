#![doc = include_str!("README.md")]

mod diff;
mod error;
mod files;
mod git;
mod history;
mod installed;
mod settings;
mod sync;
#[cfg(test)]
mod test_pe;
mod tools;
mod versions;

use error::{Error, Result};
pub use tools::tools;
