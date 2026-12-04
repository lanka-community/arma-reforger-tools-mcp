#![doc = include_str!("README.md")]

mod error;
mod pages;
mod read;
mod search;
mod sections;
mod tools;

use error::{Error, Result};
pub use tools::tools;
