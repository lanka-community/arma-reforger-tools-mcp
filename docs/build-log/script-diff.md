# Build log: script-diff

## script_sync and script_diff (#101)

- New Capability `script-diff` with two Tools. It is not a Port: the old project could not see what changed between game versions. The data is a local bare clone of Bohemia's Arma-Reforger-Script-Diff repo, one tag for each game version.
- `script_sync` clones the repo into `REFORGER_SCRIPT_DIFF_PATH`, or fetches the new tags. `script_diff` lists the changed files between two versions, gives the diff of one file, or lists the versions in which one file changed.
- The server runs the `git` command, not the `gix` crate (ADR 0014). The tests build a small git repo with tags in a temp folder, so they need git but no internet.
- New skill `fix-after-update`: it reads the diff of the game file of each `modded class` of a mod. The Experimental repo is not in this version.

## The installed game version as the default `to` (#156)

- `script_diff` with no `to` uses the installed game version, read from the `FileVersion` text in the version resource of `ArmaReforgerSteam.exe`. Without it, the default is the newest tag.
- The `object` crate reads the program file. `pelite` also reads the version texts, but it needs the full file in memory or mapped into memory, and a mapped file can stop the server when Steam changes it during an update.
