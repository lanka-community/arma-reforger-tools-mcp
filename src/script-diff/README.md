# script-diff

Shows what Bohemia changed in the game scripts between two game versions. The data comes from a local clone of Bohemia's [Arma-Reforger-Script-Diff](https://github.com/BohemiaInteractive/Arma-Reforger-Script-Diff) repo. Each tag of that repo, for example `v1.9.0.37`, holds all game scripts of one game version in `scripts/`. One commit is one game version. The license is the Arma Public License (APL). The clone stays on the user's computer, and nothing of it goes into this repo.

The server runs the `git` command for the clone and for each read (ADR 0014). After the first `script_sync`, `script_diff` works with no internet (ADR 0006).

## Tools

- `script_sync`: clones the repo into the folder of the setting when the folder is empty or does not exist. When the folder has the clone, it fetches the new tags (`git fetch --tags origin`). It has no inputs.
  - The clone is bare: only the git data, about 14 MB on 2026-12-07, with 14 game versions from 1.6.0.54 to 1.9.0.42.
  - It clones into a part folder `.<name>.part` next to the folder, then renames it, so a stopped clone never leaves half a clone in the folder. A part folder from a stopped call is deleted on the next clone.
  - Answers: `Cloned the game scripts into <folder>. The clone has 14 game versions. The newest is 1.9.0.42.`, `Fetched 1 new game version: 1.9.0.42. ...`, or `No new game version. ...`.
  - A folder with other files, or with a clone of another repo, gives an error and stays as it is.
  - Tool labels: not read-only, not destructive, safe to call again, and open-world (it downloads from GitHub).
- `script_diff`: reads the clone. Tool labels: read-only.
  - `from` and `to`: the list of changed files in `scripts/`, each `added`, `changed`, or `deleted`, in path order. A renamed file shows as deleted and added. `path` keeps only the paths with that part, for example `scripts/Game/Vehicle/`. The list shows at most 500 files, and the first line says how to see the rest with `path`. Example: from 1.8.0.13 to 1.9.0.37, 527 files changed: 178 added, 322 changed, 27 deleted.
  - `from`, `to`, and `file`: the first line gives the state and the count of added and removed lines, then the unified diff of git (`git diff`). A file that did not change gives one line that says so. A diff longer than 90,000 characters gets a first line with the git command that gives the full diff in a terminal, because the server cuts the answer at 100,000 characters.
  - `file` and no `from`: the game versions in which the file changed, newest first, each with the version before it, so Claude can ask for the diff of one change. The first commit of the repo has no tag, so it is not a version.
  - Without `to`, the Tool uses the installed game version: the file version of `ArmaReforgerSteam.exe` in the game folder. When `REFORGER_GAME_PATH` is not set, or the program gives no version, it uses the newest version of the clone. When the reader of the program stops with an error inside the Tool, the answer is an error that asks for `to`. When the clone does not have the installed version, the answer is an error that says to call `script_sync`.
  - A version is four numbers, with or without the `v` of the tag. A version with no tag gives an error with the two nearest versions on each side, and says to call `script_sync` when the version is new.
  - `file` and `path` accept back slashes and other capital letters. `file` also accepts a class name or a file name, for example `SCR_BaseGameMode`, when exactly one script has that name. A file that no version has gives the 5 closest real paths.
  - Without `from` and without `file`, the answer is an error that asks for `from`. It names the version before `to` as the example.

## Settings

- `REFORGER_SCRIPT_DIFF_PATH`: the folder of the clone, for example `D:\Reforger\Script-Diff`. It is empty or does not exist before the first `script_sync`. A path works in Windows form and in WSL form (ADR 0006). Restart Claude Code after a change.
- `REFORGER_GAME_PATH`: the game folder, also used by `game-files`. `script_diff` reads the installed game version from it. It works without this setting.

## How it works

`git.rs` runs one git command. `sync.rs` clones and fetches. `versions.rs` reads the tags (`git for-each-ref`) and finds a version. `diff.rs` lists the changed files (`git diff --name-status`) and gives the diff of one file. `history.rs` lists the versions of one file (`git log --name-status`). `files.rs` finds the real path of a file (`git ls-tree`). `installed.rs` reads the installed game version.

No text file in the game folder has the game version. It is in the version resource (VERSIONINFO) of `ArmaReforgerSteam.exe`. The `object` crate finds the resource and reads only the headers and the resource section, not the full file of about 36 MB. The Tool uses the text `FileVersion`, for example `1.9.0.42`, which has the form of the tags. The number fields of the same resource are not complete: for 1.9.0.42 they say 1.9.0.0.
