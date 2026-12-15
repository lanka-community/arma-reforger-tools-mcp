# Build log: workbench

## workbench_status (#40)

- Ported the NET API wire format and the TCP call from the old `src/workbench/protocol.ts` and `client.ts`, and the Windows host of WSL from `detectWslHostIp` in `src/utils/wsl-path.ts`. It reads `/proc/net/route` and runs no `ip` command. One new Tool, `workbench_status`, and one Handler script, `ReforgerBridge.c`, in place of the old 20 handler files.
- Not ported: the start of Workbench, the 30-second poll for a recompile, and the dependency links (ADR 0009). After a copy, the bridge calls the built-in `ReloadScripts` once. A test on Workbench 1.6 showed that it loads a new or changed Handler script with no restart.
- Changed: the bridge finds the open mod from `GetLoadedProjects` and the project list of Workbench in Documents. The old code guessed it from a project folder setting. Every answer of the Handler script has its version, so an old copy is replaced.
- Pack test: Workbench packs the Handler script into the mod (`data.pak` of BridgeTest held `Scripts/WorkbenchGame/ReforgerBridge/ReforgerBridge.c`), and has no setting to leave a folder out. The README says to delete the folder before a pack and gives the `.gitignore` line.

## workbench_launch (#61)

- Ported the start of Workbench from `launchWorkbench` in the old `src/workbench/client.ts` as a new Tool, `workbench_launch`. The bridge still never starts Workbench (ADR 0009).
- Changed: it finds Workbench and the game through Steam (the registry, `libraryfolders.vdf`, `appmanifest_<app>.acf`), with no path setting (ADR 0010). A missing app gives its `steam://install/<app>` link. It takes the mod from the project list of Workbench, by ID or folder name, and never a packed project: the game or a Workshop mod.
- Changed: in place of the old dependency links, the start adds `-addonsDir` from `REFORGER_WORKBENCH_PROFILE_PATH`. A test on Workbench 1.6 showed that a `-gproj` start without it does not load a mod whose Workshop dependency is in a moved download folder. The Tool now checks that the mod loaded and gives the errors of the Workbench log when it did not.
- Real test, BridgeTest from WSL: loaded and compiled in 8 to 15 seconds; with a Workshop dependency, loaded only with `-addonsDir`.

## workbench_launch starts Steam

- Workbench needs Steam with a logged-in user, and it does not start Steam itself. On Workbench 1.6 without Steam, it logged `SteamAPI_Init failed. Is Steam running?` and closed after 9 seconds, so `workbench_launch` waited 180 seconds for nothing.
- Now, when `ActiveUser` in `HKCU\Software\Valve\Steam\ActiveProcess` is 0, the Tool starts `steam.exe -silent` and waits for a user (at most 120 seconds), then starts Workbench. A Steam folder with no `steam.exe` gives the "install Steam" error.
- Real test, BridgeTest from WSL with Steam closed: Steam had a logged-in user after 8 seconds, and the whole call took 13 seconds.

## workbench_launch checks that Steam runs (#77)

- The real Workbench check of #77 found the bug: Steam was closed, but `ActiveUser` in the registry still named the user. `workbench_launch` did not start Steam, and Workbench closed with `SteamAPI_Init failed. Is Steam running?`.
- Now a user counts as logged in only when `steam.exe` runs (`tasklist.exe`) and `ActiveUser` is not 0. The check reads only the CSV row of `steam.exe`, because `tasklist.exe` writes its "no match" message in the language of Windows.
- After the fix, the Tool started Steam and then Workbench. The four checks of #77 passed with `S3C_CameraFix`: downloaded, present, found by `game_find`, and deleted after its line went.

## workbench_cleanup (#62)

- Ported `wb_cleanup` from the old `src/tools/wb-launch.ts` as the Tool `workbench_cleanup`. The old answers stay: a delete says that the mod is ready to publish, and a mod with no Handler script gives a normal answer, not an error.
- Changed: the input is `mod`, a name in the project list, with the same lookup as `workbench_launch`, not a folder path. So the Tool deletes only in a mod of the user, and never in the game or a Workshop mod.
- New: after the delete, it also deletes `Scripts/WorkbenchGame` and `Scripts` when they are empty, because the bridge made them. A folder with any file in it stays.
- It makes no NET API call, so it works when Workbench is closed. Workbench keeps the old Handler script loaded until its next script reload.

## workbench_close (#109)

- New Tool `workbench_close`. It is not a Port: the old `wb_save` saved the world of the World Editor, and `wb_stop` stopped the game mode. Neither closed Workbench.
- It closes Workbench like the X button of its main window, and Workbench asks the user about unsaved work (ADR 0015). It never stops Workbench by force. A test on Workbench 1.9 showed that the API cannot save all open work, and that `Workbench.Exit(0)` loses unsaved work with no question.
- The `workbench-test` skill now closes Workbench with this Tool. Its PowerShell command stopped Workbench by force after 20 seconds.

## workbench_launch opens a new mod (#97)

- New input `gproj` of `workbench_launch`: the path of a mod folder or of its `.gproj` file, in Windows or WSL form. A Tool-choice test showed that Claude looks for the `.gproj` file with Bash when the user names only the folder, so the Tool takes the folder too. It is not a Port: the old bridge did not add mods to the project list.
- When the mod is not in a project list, the Tool adds one entry to the app 1874880 list of the logged-in Steam user, then starts Workbench with `-gproj` (ADR 0016). It writes only while no Workbench process runs, because Workbench overwrites the list when it closes.
- The Steam check now gives the logged-in user, not only yes or no: the user names the list file.
- The `create-mod` skill opens the new mod with `gproj`, so the user no longer clicks Add Existing by hand.

## Handler script compared by content (#157)

- The bridge compared only the version of the running Handler script, so a change to `ReforgerBridge.c` with the same version did not reach a running Workbench.
- Now the server puts a hash of `ReforgerBridge.c` into the copy in the mod, and each answer of the script has this `content_hash`. The bridge replaces a running script with another hash or with no hash.

## workbench_launch checks for an open Workbench (#180)

- The Workbench launcher has no NET API, so `workbench_launch` took it for a closed Workbench. Only a mod that was not in the project list got the check for a Workbench process, so a listed mod or an empty list could start a second Workbench.
- Now every call gets the check, before the Tool starts Steam or changes a file. When the Tool started Steam, it checks again after the login.
- Both errors are now true for every call. The error for an open Workbench gives the next step for the launcher, for a Workbench that is still loading, and for a NET API that is off or on another host or port.

## The bridge asks with ping before each action (#181)

- `Bridge::call` sent the action first and saw only in the answer that the running Handler script was old. So the old script could run the action once, and the new script ran it again.
- Now the bridge sends `ping` before each action, and it sends the action only when the running script is its own. Every version of the Handler script knows `ping`. A hash in the request cannot do this, because an old script does not check it.
- Each action costs one more call. `workbench_status` sends only `ping`, once. When the script changes between the `ping` and the action, the call is an error, and the bridge does not send the action again.

## A replaced Handler script is in the answer (#182)

- Two servers with different Handler scripts on one Workbench replace the script of each other. `reference_sync` dropped this fact, and the reload clears the downloads that Workbench knew.
- Now a Tool calls the Handler script only inside `Bridge::tool_answer`, which adds one note to the answer when the bridge replaced another script. So a new Tool cannot drop it. The bridge notes it before the reload, so a call that ends early still tells it.
- `workbench_status` says "another Handler script", not "an old" one: the other script can be newer. The bridge still replaces it: the owner decided to show it, not to stop it.
