# Arma Reforger Tools MCP

> **Work in progress.** The plugin installs and has the tools below. Follow the [roadmap](https://github.com/lanka-community/arma-reforger-tools-mcp/issues/1) to see what is done and what comes next.

`reforger` is a Claude Code plugin that helps you learn, build, and fix Arma Reforger mods. It gives Claude two kinds of help:

- **MCP tools** for jobs that need code: searching the Enfusion script API and the Reforger wiki, and finding and reading the game's own files.
- **Skills** with Reforger know-how: steps, rules, examples, and templates for modding tasks.

This project rebuilds the older [enfusion-mcp](https://github.com/lanka-community/arma-enfusion-mcp) step by step, one part at a time.

## Install

You need Claude Code and Rust. Install Rust with [rustup](https://rustup.rs/). This repo's `rust-toolchain.toml` names the Rust version, and rustup installs it on the first `cargo` command.

```sh
git clone https://github.com/lanka-community/arma-reforger-tools-mcp.git
cd arma-reforger-tools-mcp
cargo build --release
claude plugin marketplace add ./
claude plugin install reforger@reforger-local
```

`cargo build --release` makes the server program `target/release/reforger`. Claude Code runs it from this folder, so keep the folder after the install. After a `git pull`, run `cargo build --release` again. To check the install, run `claude mcp list`. The line `plugin:reforger:reforger` must show `Connected`.

## Tools

| Tool               | What it does                                                                                                   |
| ------------------ | -------------------------------------------------------------------------------------------------------------- |
| `api_search`       | Finds classes and methods of the Enfusion and Arma Reforger script API, with signatures and parent classes.    |
| `wiki_search`      | Finds wiki pages and engine pages by words, with the best Section of each.                                     |
| `wiki_read`        | Returns one Arma Reforger wiki page or Enfusion engine page by its title, or one Section of it.                |
| `game_find`        | Finds the scripts, Prefabs, and configs inside the `.pak` files of the game and of downloaded Workshop mods.   |
| `game_read`        | Returns the full text of one file inside the `.pak` files of the game or of a downloaded Workshop mod.         |
| `game_merge`       | Gives the final values of a Prefab after its parent Prefabs, and names the Prefab that gives each value.     |
| `game_list`        | Lists the downloaded Workshop mods with their ID, file count, and size, or the files of one mod with their size. |
| `workbench_status` | Checks the connection to a running Workbench, copies the Handler script into the open mod, and names that mod. |
| `workbench_launch` | Starts Workbench with one of your mods open, finds it through Steam, and waits until the scripts are compiled. |
| `workbench_cleanup` | Deletes the Handler script folder from one of your mods, so that Workbench does not pack it. Works when Workbench is closed. |
| `workbench_close` | Closes Workbench like the X button of its window. Workbench asks you about unsaved work, and the tool never stops it by force. |
| `reference_sync`   | Downloads the Reference mods that your mod repos list, and deletes the ones it downloaded that no list has.    |
| `script_sync`      | Downloads or updates a local copy of the game scripts of every game version, from Bohemia's Script-Diff repo. |
| `script_diff`      | Shows what changed in the game scripts between two game versions: the changed files, the diff of one file, or the versions in which a file changed. |
| `guid_generate`    | Makes a new random GUID for the `.gproj` file of a new mod: 16 hex characters in upper case.                   |

`game_find`, `game_read`, `game_merge`, `game_list`, the Workbench tools, `reference_sync`, `script_sync`, and `script_diff` need settings. To find the game folder and the folder of the downloaded mods through Steam and write them to `~/.claude/settings.json`, run `target/release/reforger setup` in a terminal in the plugin folder. It shows what it found and writes only after you type `y`. Their READMEs list them: [`src/game-files/README.md`](src/game-files/README.md), [`src/script-diff/README.md`](src/script-diff/README.md), [`src/workbench/README.md`](src/workbench/README.md), and [`src/reference-mods/README.md`](src/reference-mods/README.md).

## Skills

| Skill        | What it does                                                                                                                |
| ------------ | --------------------------------------------------------------------------------------------------------------------------- |
| `create-mod` | Starts a new mod from an empty folder: the `.gproj` file with a GUID from `guid_generate`, the first open in Workbench, and the download of two of Bohemia's sample mods with `reference_sync`, which Claude reads before the first script. |
| `fix-after-update` | Checks a mod after a game update: reads the diff of the game file of each `modded class` with `script_diff`, and fixes the mod. |

## Development

```sh
cargo fmt             # fix the format
cargo xtask ci        # run every check of CI, in the same order
cargo xtask refresh   # update the Knowledge base after a game update
cargo xtask import    # rebuild the Knowledge base only, a step of refresh
cargo xtask tool-choice  # check that Claude calls the right Tool (needs a Claude Code login)
```

`cargo xtask ci` runs these checks in this order and stops at the first failure. CI runs `cargo xtask ci` on every push and pull request. When you add a check, add it here and to `STEPS` in [`xtask/src/ci.rs`](xtask/src/ci.rs).

```sh
cargo fmt --check
ast-grep test -c lint/ast-grep/sgconfig.yml --skip-snapshot-tests
ast-grep scan -c lint/ast-grep/sgconfig.yml build.rs src tests xtask
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace --profile ci
cargo deny --workspace check
```

The checks need `ast-grep`, `cargo-deny`, and `cargo-nextest`. Install them with `cargo install --locked ast-grep cargo-deny cargo-nextest`. `cargo-nextest` runs the tests. Its settings are in [`.config/nextest.toml`](.config/nextest.toml). `ast-grep` stops a `String` used as an error and code comments (see "Comments" in [`docs/agents/rust.md`](docs/agents/rust.md)). Its rules are in [`lint/ast-grep/`](lint/ast-grep/).

`cargo xtask tool-choice` asks Claude Code (Haiku) each question in [`tests/tool-choice/cases.jsonl`](tests/tool-choice/cases.jsonl) 3 times, blocks the Tool call, and checks that the first call uses the expected Tool and inputs. At least 90 % must pass. CI does not run it, because it needs a Claude Code login and costs model use: about $0.02 for one run.

`cargo xtask refresh` and `cargo xtask import` need the Workbench docs of Arma Reforger Tools. [`src/wiki/README.md`](src/wiki/README.md) has the steps.

When a session starts, resumes, or is cleared, the plugin runs `target/release/reforger check-docs`. When the installed Arma Reforger Tools has a different Steam build than the one of the last import, it shows one line: run `cargo xtask refresh`. It shows nothing when the builds are the same, or when Arma Reforger Tools is not installed.

Each Capability has its own folder in `src/`. The rules for Rust code are in [`docs/agents/rust.md`](docs/agents/rust.md), and the rules for Tools are in [`docs/agents/mcp.md`](docs/agents/mcp.md).

## Learn more

- [`GLOSSARY.md`](GLOSSARY.md): the words this project uses
- [`docs/adr/`](docs/adr/): the design decisions and why we made them
- [`docs/build-log.md`](docs/build-log.md): what each Port changed

## Disclaimer

Unofficial. Not affiliated with Bohemia Interactive. Arma Reforger is a trademark of Bohemia Interactive a.s.
