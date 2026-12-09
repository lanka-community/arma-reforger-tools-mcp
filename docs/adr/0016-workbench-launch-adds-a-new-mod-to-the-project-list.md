# workbench_launch adds a new mod to the project list of Workbench

The Tool `workbench_launch` takes the path of a mod folder or of its `.gproj` file in its input `gproj`. When the mod is not in a project list of Workbench, the Tool adds one entry for it to the project list of the logged-in Steam user for app 1874880, `profile/.projectList_app1874880_user<SteamID64>.conf` in the Workbench folder in Documents. Then it starts Workbench with `-gproj`. This is the first Workbench file that the plugin writes, apart from the Handler script.

`-gproj` alone opens a mod that is not in the list, but Workbench does not add the mod to the list. The bridge finds the open mod only through the list (ADR 0009), so the user had to click Add Existing in the Workbench launcher by hand (issue #97). The Tool now does the same as Add Existing.

## Facts from Workbench 1.6 (2026-12-07)

- **Which list.** Steam takes the app ID from `steam_appid.txt` in the work folder of Workbench. `workbench_launch` uses the game folder as the work folder (ADR 0010), and its `steam_appid.txt` has `1874880`. So the Workbench that `workbench_launch` starts reads and writes the app 1874880 list. A Workbench that the user starts from Steam has app 1874910 (Arma Reforger Tools) and its own list. The bridge reads both lists.
- **The file name.** The user part is the SteamID64 of the logged-in user: 76561197960265728 plus `ActiveUser` in `HKCU\Software\Valve\Steam\ActiveProcess`.
- **When Workbench writes.** Add Existing changes nothing on the disk. Workbench keeps the list in memory and writes the full file when it closes. An entry that another program writes while Workbench runs is lost.
- **The format.** Add Existing puts the new entry first, after the line `Projects {`: `WBProjectListItem {` with one line `FilePath "D:/.../addon.gproj"`, forward slashes, one space for each indent level, and LF line ends.

## Why it is safe

- **Only while Workbench is closed.** The Tool writes only when the NET API does not answer and `tasklist.exe` shows no `ArmaReforgerWorkbench*` process. The NET API check alone is not enough: the Workbench launcher has no NET API, and it overwrites the list when it closes.
- **Add only.** The Tool inserts one entry after `Projects {` and keeps every other byte of the file. It never removes or changes an entry.
- **Only when the mod is missing.** When a list names the same `.gproj` already, in any form or case, the Tool writes nothing. A call for a mod in the list writes nothing, so a second call is safe.
- **Only a known form.** When the file has no line `Projects {`, the Tool changes nothing and tells the user to use Add Existing.
- **No half file.** The Tool writes a temp file in the same folder, then renames it.

## Considered

- **Read the `-gproj` path from `CLI Params` in the newest `console.log`.** The plugin writes no Workbench file. But it depends on the text of a log line, and it finds the mod only after a start with `-gproj`. After the user starts Workbench from the launcher, the mod is still not in the list.
- **Keep Add Existing as a manual step.** No risk, but the manual step was the problem of issue #97.
- **Write both lists, app 1874880 and app 1874910.** The mod would also show in the launcher of a Workbench that the user starts from Steam. But it writes a file that the started Workbench does not use. The Tool writes only the list that Add Existing writes in the Workbench that it starts.

## Consequences

- When Workbench changes the list format or the app ID of the start, the Tool stops with an error and the hint to use Add Existing, or it writes a list that Workbench does not read. A test on the real Workbench after each Workbench update shows which.
- A user who starts Workbench from Steam does not see the new mod in that launcher until they add it there, or start it with `workbench_launch`.
