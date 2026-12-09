mod call_tool;
mod change_report;
mod ci;
mod cmd;
mod doxygen;
mod error;
mod import;
#[path = "../../src/import_facts.rs"]
mod import_facts;
mod knowledge;
mod net_api;
mod port_status;
mod refresh;
mod refresh_error;
mod step;
mod tool_choice;
mod tools_build;
#[path = "../../src/steam/vdf.rs"]
mod vdf;
mod wiki_export;
mod wikitext;
#[path = "../../src/workbench/wire.rs"]
mod wire;
#[path = "../../src/wsl.rs"]
mod wsl;

pub use error::{Error, Result};

use std::process::ExitCode;

use clap::Parser as _;

use cmd::{Cmd, ImportArgs, SubCmd};

fn main() -> ExitCode {
    let result = match Cmd::parse().command {
        SubCmd::Ci => ci::run(),
        SubCmd::Import(ImportArgs { export_list: true }) => import::print_export_steps(),
        SubCmd::Import(ImportArgs { export_list: false }) => import::run(),
        SubCmd::Refresh => refresh::run(),
        SubCmd::ToolChoice(args) => tool_choice::run(&args),
        SubCmd::NetApi(args) => net_api::run(&args).map_err(Error::from),
        SubCmd::CallTool(args) => call_tool::run(&args).map_err(Error::from),
        SubCmd::PortStatus(command) => port_status::run(&command).map_err(Error::from),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
