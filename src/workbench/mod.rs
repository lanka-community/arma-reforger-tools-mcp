#![doc = include_str!("README.md")]

mod bridge;
mod cleanup;
mod close;
mod error;
mod install;
mod launch;
mod mod_lookup;
mod net;
mod project;
mod project_list;
mod settings;
mod steam;
mod tools;
mod wire;

pub use bridge::Bridge;
use error::{Error, Result};
#[cfg(test)]
pub use install::HANDLER_SCRIPT;
pub use tools::tools;
