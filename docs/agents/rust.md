# Rust

This repo follows the shared Rust practices in `~/www/home/docs/agents/rust/`. Read its `README.md` first, then the topic files that your task needs. This file adds the rules for this repo. Where the two differ, this file wins.

`cargo fmt` and `cargo clippy` check most rules. The lints are in `[lints]` in `Cargo.toml`.

`xtask` has its own lint table in `xtask/Cargo.toml`, without `print_stdout` and `print_stderr`. Those two lints protect the stdout of the MCP server, but `xtask` is a command-line tool that prints for a person, so it uses `println!`.

## rmcp examples

The `rmcp` API changes between versions. Copy from the working code here before you read the `rmcp` source:

- A server with Tools: `src/server.rs`.
- A Capability that gives its Tools: `src/wiki/tools.rs`.
- A test with an in-memory client: the tests in `src/wiki/read.rs`.
- A test that starts the real program over stdio: `tests/server.rs`.
- An in-memory server and client for the tests of every Capability: `src/mcp/test_support.rs`.

## Comments

This repo has no code comments: no `//`, `///`, `//!`, `/* */`, and no `#[doc = "..."]` (ADR 0012). This rule wins over the comments, regions, and test markers that the shared `layout.md`, `docs.md`, `tests.md`, and `errors.md` ask for. Say it in the code instead:

- **What the code does:** a name of a function, a type, a variable, or a test.
- **Why the code is so:** an ADR in `docs/adr/`, or the Capability `README.md` for how a Tool behaves.
- **A text that a derive macro reads:** an attribute, for example `#[schemars(description = "...")]` for a Tool input, or `#[command(about = "...")]` and `#[arg(help = "...")]` for an `xtask` command.
- **A known shortcut in the code:** a GitHub issue, not a comment that says why the shortcut is fine.

Two lines stay: `// ast-grep-ignore: <rule>` switches off a check for the next line, and `#![doc = include_str!("README.md")]` makes a Capability README the module doc.

`cargo xtask comments` checks the rule with a ratchet: `lint/comment-ratchet.txt` holds the number of comment lines that each file still has. A file may not get more. When you delete comments, run `cargo xtask comments --update` and commit the file. The `/delete-comment` skill deletes the comments of one area.

## Public items

- A function for a later ticket becomes `pub` in the PR that adds its first caller. This crate is a program with no library part, so `cargo clippy` fails on a `pub` function that nothing calls (`dead_code`).

## Errors

- A Tool turns its result into the answer with `mcp::answer`: `Ok` gives a normal answer, and `Err` gives an error answer with the `Display` text of the error. The `tool-answer` check of ast-grep stops an error answer that is built in another way.
- A wrong input from Claude is not a Rust error. Answer it as a Tool error with a hint (see `mcp.md`): the Tool returns `mcp::Answer`, and its `Err` is the hint text. When the logic below the Tool finds the wrong input, it returns its own type with a `Display` hint, not a case of `Error`. Example: `WrongMod` in `src/workbench/mod_lookup.rs`. The `input-error-case` check of ast-grep stops an error enum case with a field `wanted`.
- A failure inside a Tool, for example a missing file or a setting that is not set, is a case of the Capability's `Error` enum (shared `errors.md`). `mcp::answer` gives it as an error answer, and the error's `Display` text is the hint for Claude.
- A Tool whose job is to report a state answers each state as a normal answer, also when another Tool gives that state as an error. Example: `workbench_status` answers "Workbench is not running" with `Ok`.
- Error enums derive with `thiserror`: `#[derive(Debug, thiserror::Error)]`, the text of each case in `#[error("...")]`, and `#[from]`, `#[source]`, or `#[error(transparent)]` for an inner error. When a text needs logic, call a named function in `error.rs`: `#[error("{}", log_errors(.errors))]`. Example: `src/workbench/error.rs`. When a conversion is a decision and not a plain wrap, write it as a named function, not as a `From` impl (shared `errors.md`).
- A Capability's `mod.rs` brings in `Error` and `Result` with `use error::{Error, Result};`, not `pub use`: ADR 0004 lets a Capability make only its `tools()` function public (and `Bridge` in `workbench`). This rule wins over "Its parent re-exports both" in the shared `errors.md`.
- Use `#[expect]` only for code that a macro writes, and say which macro in the reason.

## Async

- The server runs on one thread. Do blocking work, for example reading `.pak` files or a long search, in `tokio::task::spawn_blocking`, so that the other Tools still answer.
- When Claude cancels a call, `src/server.rs` stops the Tool at its next `await`. Work in `spawn_blocking` does not stop that way. Give the Tool a `CancellationToken` argument (rmcp fills it in), move a clone into the blocking work, and check `is_cancelled()` in each step of its loop.
- A Tool that writes a file first writes a temp file in the same folder, then renames it. A rename is all or nothing, so a stopped call never leaves half a file.

## Logs

- The server writes logs to stderr at the INFO level (`src/main.rs`). rmcp logs the start, each notification, each cancel, and the stop. Claude Code saves the logs in `~/.cache/claude-cli-nodejs/<project>/mcp-logs-plugin-reforger-reforger/`.
- To log from a Tool, add the `tracing` crate and use `tracing::info!` or `tracing::warn!`. Never print to stdout: it carries the MCP messages. The one exception is `reforger setup` (`src/setup/`): it is a terminal command for a person, not the MCP server, so it writes to stdout. A test in `tests/server.rs` fails when a log line goes to stdout.

## Tests

- Test a Capability through its public `tools()` function: serve it with `mcp::test_support::connect`, call the Tool with `mcp::test_support::call`, and check the answer with its chained checks: `assert_ok()`, `assert_error()`, `assert_text(expected)`, `assert_text_contains(part)`, `assert_text_missing(part)`, `assert_text_starts_with(part)`, `assert_text_ends_with(part)`. Example: `answer.assert_error().assert_text_starts_with("The path is empty.");`. Each check has `#[track_caller]`, so a failure names the line in the test. The `answer-check` check of ast-grep stops an `assert!` on the text of an answer. Example: the tests in `src/wiki/read.rs`.
- A new check of the answer goes in `src/mcp/test_support/answer.rs`, with `#[track_caller]`, and returns the answer, so that checks chain.
- `tests/server.rs` starts the real program. It calls one Tool from each Capability, and it tests the work of the server for all Tools, for example the cut of long answers.
- A Port keeps the expected answers of the old TypeScript tests. Take other expected values from the wiki text.
