---
name: fix-after-update
description: Check an Arma Reforger mod after a game update - list each modded class of the mod, read what Bohemia changed in its game script between the old and the new game version, and fix the mod. Use when the user says that a game update broke their mod, asks what changed in the game scripts, or wants to check a mod before a new game version goes live.
---

A mod changes game classes with `modded class`. When Bohemia changes such a class in a game update, the mod can break: a method that the mod overrides gets new parameters, a variable is renamed, or the file is deleted. This skill reads the diff of each game file that the mod changes, between the old and the new game version, and fixes the mod.

The Tools come from the `reforger` MCP server of this plugin: `script_sync`, `script_diff`, `game_find`, `game_read`, and `api_search`.

## Steps

1. **Check the server.** When `script_diff` is not in your Tools, stop and tell the user:

   > The `reforger` server is not connected. Run `claude mcp list` in a terminal. The line `plugin:reforger:reforger` must show `Connected`. If it does not, run `cargo build --release` in the plugin folder and restart Claude Code.

   The step is done when `script_diff` is in your Tools.

2. **Get the new game versions.** Call `script_sync` with no input. The first call downloads about 14 MB. When it gives an error about `REFORGER_SCRIPT_DIFF_PATH`, tell the user to set it to an empty folder in the `env` of `~/.claude/settings.json`, for example `D:\Reforger\Script-Diff`, and to restart Claude Code. The step is done when the answer names the newest version.

3. **Choose the two versions.** Ask the user for the game version that the mod worked with last. That is `from`. The default `to` is the installed game version, or the newest version when the server does not know the installed one. When the user wants to check the mod before a new game version goes live, use that new version as `to`. When the user does not know `from`, use the version before `to`: call `script_diff` with no `from` and no `file`, and the answer names both versions. The step is done when you have `from` and `to`, each as four numbers, for example `1.8.0.13` and `1.9.0.37`.

4. **List the modded classes of the mod.** Search the `Scripts` folder of the user's mod for `modded class`. The mod is in the user's project folder, so use grep or the file search. For each match, write down the class name and the file of the mod. Also write down each mod script at the same path as a game script: such a file replaces the whole game script. The step is done when you have the list.

5. **Find the game file of each class.** Call `game_find` with the class name as `query`. The game file is the one marked `(game)` whose file name is the class name, for example `scripts/Game/GameMode/SCR_BaseGameMode.c` for `SCR_BaseGameMode`. A class without a game file comes from a mod dependency: skip it, and tell the user. The step is done when each class has a game path or is skipped.

6. **Read the diff of each game file.** Call `script_diff` with `from`, `to`, and the game path as `file`.
   - "did not change": the mod needs no fix for this class.
   - A diff: compare it with the modded class. Look for an overridden method with new or removed parameters, a new return type, or a removed method; a variable or a constant that the mod uses and that is renamed or removed; a method that the mod calls with `super.` and that now does a different job.
   - "deleted": Bohemia removed the file. Call `script_diff` with `from`, `to`, and no `file` to find a new file with the class, or `game_find` with the class name.
   - A game path that no version has: the answer lists the closest real paths. Use the right one and call again.

   For the new signature of a method, call `api_search` with the method name, or `game_read` with the game path. The step is done when each class has a result.

7. **Tell the user and fix the mod.** For each class, give the game path, what Bohemia changed, and what the mod must change. Show each fix before you write it. Change only the lines that the update broke. The step is done when the user accepted or declined each fix.

## When the user asks which update broke an override

Call `script_diff` with the game path as `file` and no `from`. The answer lists the game versions in which the file changed, each with the version before it. Then call `script_diff` with `file`, `from`, and `to` of the change that came after the last version that worked.
