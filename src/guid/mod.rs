#![doc = include_str!("README.md")]

mod error;
mod tools;

use error::{Error, Result};
pub use tools::tools;
