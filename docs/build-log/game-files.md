# Build log: game-files

## game_find (#6)

- Ported the .pak reader from the old `src/pak/reader.ts` as `src/game-files/pak.rs`, and added the new `game_find` Tool. Its ranking comes from the old `asset_search`: full file name, then start of name, then part of name, then part of path.
- Fixed: a file `offset` is a position from the start of the .pak file, not from the DATA chunk. The old reader checked every chunk size, but not the sizes, offsets, and child counts in the FILE table. Now each one is checked, and a property test gives the reader damaged files.
- Changed: `game_find` also searches the Workshop mods that Workbench downloaded, and names the mod of each path. A class name with `SCR_` also finds the file without the prefix. A damaged .pak file is skipped and named in the answer. The old code skipped it in silence.
- The settings are `REFORGER_GAME_PATH` and `REFORGER_WORKBENCH_PROFILE_PATH`, in Windows or WSL form. The old `ENFUSION_GAME_PATH` is not read.

## game_read (#7)

- Ported `game_read` from the old `src/tools/game-read.ts` and the file read of `src/pak/vfs.ts`. It reads the .pak files of the game and of the downloaded mods, with the index that `game_find` builds.
- Fixed: a compressed file is unpacked with zlib, not raw deflate (the old "invalid block type"), and the full size is checked against a 64 MB limit before memory is reserved. A real test opens every 20th script of the game.
- Changed: capital letters in the path do not matter, and a wrong path gives the 5 closest real paths. In the old project, 27 of 42 reads failed on guessed paths. A binary file is found by a zero byte, not by a list of extensions. `source` picks the game or a mod when both have the path.
- Not ported: the read of loose files outside the .pak files. The installed game has only .pak files.

## game_list (#90)

- New Tool `game_list` in `game-files`. It is not a Port: the old project had no Tool that lists the downloaded mods, and the Port ledger has no row for it.
- With no input, it lists the game and each downloaded mod with its ID, file count, and full size. `source` lists the files of one of them, each with its size, and `path` counts and lists only the files with that part in their path.
- The sizes come from the FILE table that `pak.rs` already reads, so the Tool unpacks no file and uses the same index as `game_find`.
- The source match moved to `Index::is_source`, which `game_read` uses too. It now also takes a mod ID.

## game_merge (#111)

- Ported the `inspect` action of the old `prefab` Tool (`src/tools/prefab.ts`, `src/utils/prefab-ancestry.ts`) as the new Tool `game_merge`. It is a `game-files` Tool, so its name starts with `game_` (ADR 0004). It walks the parent chain through the .pak index of `game_read`, so a mod Prefab can name a game Prefab.
- Fixed: the old code merged only by GUID, and a child component replaced the whole body of the parent component. So `Radio_ANPRC77.et` lost the `ChannelFrequency` and range of its first transceiver. Now the merge goes into every nested block and names the file of each value. Lists of plain values are replaced, and child entities match by their `ID`.
- Fixed: the old code counted each `{` and `}` as a block, also inside a string. The new parser reads strings first, also strings over two lines. A test reads every 10th Prefab and config of the installed game.
- Changed: `game_read` names the parent of a Prefab and `game_merge`. Not ported: the `create` action, its template, and its recipes, and the read of loose files.
