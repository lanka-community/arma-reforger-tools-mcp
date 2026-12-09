# Build log: Plugin skills

## create-mod skill (#8)

- New plugin skill `skills/create-mod/` from the old prompt `src/prompts/create-mod.ts` and the template `src/templates/gproj.ts`. The old prompt built a whole mod with Tools that this plugin does not have. The skill does only the start: the `.gproj` file, `.gitignore`, `reference-mods.jsonl`, and the first open with `workbench_launch`.
- The `.gproj` template is the file that the Workbench launcher writes: `ID`, `GUID`, `TITLE`, and the game as the one dependency. The old template also wrote empty `PC` and `HEADLESS` configurations, which Workbench does not write.
- The GUID comes only from `guid_generate`. When the server is not connected, the skill stops and says to run `claude mcp list`.
- A new test in `tests/server.rs` fails when a skill names a Tool that the server does not serve.

## create-mod reads Bohemia's sample mods (#98)

- The skill writes `reference-mods.jsonl` from the new template `templates/reference-mods.jsonl` with two sample mods from the Workshop: Sample Mod - Main Addon (`5614E48162D7B84F`) and Sample Mod - Modded Script (`5614E482B37103E5`). It calls `reference_sync` after the first open, and Claude reads the samples with `game_find` and `game_read` before the first script.
- A real download on 2026-11-22: Main Addon is 5.2 MB in `SampleMod-MainAddon_5614E48162D7B84F`, and Modded Script is 0.35 MB in `SampleMod-ModdedScript_5614E482B37103E5`. The source names in `game_find` are `SampleMod-MainAddon` and `SampleMod-ModdedScript`. Main Addon lists the other samples as dependencies, but `reference_sync` downloads only the listed mods, so the list has both.
- The `.gproj` template now has the empty `Configurations` blocks of the sample mods, one for each platform.
- A test in `src/reference-mods/tools_tests_lists.rs` reads the template as a list and checks it against the folder names of the real download.
