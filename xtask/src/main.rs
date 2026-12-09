mod call_tool;
mod ci;
mod cmd;
mod doxygen;
mod error;
mod import;
mod knowledge;
mod net_api;
mod port_status;
mod tool_choice;
mod wiki_export;
mod wiki_export_skill;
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
        SubCmd::ToolChoice(args) => tool_choice::run(&args),
        SubCmd::NetApi(args) => net_api::run(&args).map_err(Error::from),
        SubCmd::CallTool(args) => call_tool::run(&args).map_err(Error::from),
        SubCmd::PortStatus(command) => port_status::run(&command).map_err(Error::from),
        SubCmd::WikiExport(command) => wiki_export_skill::run(&command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
