#![doc = include_str!("README.md")]

mod error;
mod et;
mod find;
mod index;
mod list;
mod merge;
mod pak;
mod read;
mod settings;
mod tools;

use error::{Error, Result};
pub use tools::tools;

#[cfg(test)]
mod test_pak;
