# Build log: Server, setup, and shared code

## Rust server (#21)

- Translated the `wiki_read` Tool and the page search from TypeScript into Rust with the MCP SDK `rmcp` (ADR 0008).
- Same answers as before: a script sent 1,813 titles (every page title, with case, underscore, namespace and typo changes) to both servers, and all answers matched.
- Changed: an empty title now gives an error with an example title. Before, the input check gave "Too small", and that did not help Claude.
- The pages are built into the program with `include_str!`. The server checks them when it starts.

## docs import (#25)

- Replaced the old scrapers (`scripts/parse-wiki-export.ts`, `src/scraper/`) with one Rust command, `cargo xtask import`. It rebuilds the wiki pages, the engine pages, and the API classes. `pages.json` is gone: each page is now a Markdown file.
- The wikitext converter expands templates inner first, as the wiki does. The old regular expressions lost code names (`fastValidation`), broke headings, and left `}}`. An unknown template now stops the import.
- 252 wiki pages, not 251: the old converter kept "Known Issues" and dropped "Roadmap", two pages of the same kind. The new rule keeps every page with text.
- 24 engine pages, not 7, with headings, lists, tables, and code kept. 9,119 API classes, not 8,693: the basic types such as `string` and `array` are classes too. Method names no longer have their parameter types glued on (old: `SetParentRplNodebool`).

## One input schema for Tools with no inputs

- The input schema of a Tool with no inputs is now one function, `server::no_inputs()`, for `workbench` and `reference-mods`. Before, each Capability had its own copy.

## Setup of the settings (#50)

- New command `reforger setup`. It is not a Port: the old project had no setup. It finds the game folder and the folder of the downloaded mods through Steam, shows them with each file it read, and writes them to the `env` of `~/.claude/settings.json` only after the user types `y`.
- New shared folder `src/steam/` with a real parser of the Steam KeyValues format. `workbench_launch` now uses it too, in place of its own reader of `"key" "value"` lines, which did not read a `\"` inside a value. A damaged file gives an error line, not a crash.
- The mod folder comes from `-addonDownloadDir` in the launch options of the game in `localconfig.vdf`. ADR 0010 did not read that file for `workbench_launch`; the setup reads it only to suggest a value.
- The `game_find`, `game_read`, and `game_list` error for a missing or wrong `REFORGER_GAME_PATH` names the game folder that Steam names, and the setup command. The server still reads its settings only from environment variables.

## Code in the style of the Laravel for Rust team (#139)

- The owner chose to write the server code in the style of the Laravel for Rust team (github.com/laravel/rust-framework), where it fits the ADRs.
- The shared MCP code is now in `src/mcp/`: the answer of a Tool, the cut of long answers, and the test support.
- Tool tests check the answer with chained checks, for example `answer.assert_error().assert_text_starts_with(..)`. An ast-grep check stops the old `assert!` style. The fake Workbench and the fake Steam folder have short controls, for example `Reply::ready()` and `FakeSteam::with_game_and_tools()`.
- The error enums derive with `thiserror`. Every error text stays the same. Clippy now also warns on a redundant `clone()` and on `push_str(&format!(..))`.
