# Build log: script-diff

## script_sync and script_diff (#101)

- New Capability `script-diff` with two Tools. It is not a Port: the old project could not see what changed between game versions. The data is a local bare clone of Bohemia's Arma-Reforger-Script-Diff repo, one tag for each game version.
- `script_sync` clones the repo into `REFORGER_SCRIPT_DIFF_PATH`, or fetches the new tags. `script_diff` lists the changed files between two versions, gives the diff of one file, or lists the versions in which one file changed.
- The server runs the `git` command, not the `gix` crate (ADR 0014). The tests build a small git repo with tags in a temp folder, so they need git but no internet.
- New skill `fix-after-update`: it reads the diff of the game file of each `modded class` of a mod. The default `to` is the newest tag, because the game folder has no version file (#156). The Experimental repo is not in this version.
