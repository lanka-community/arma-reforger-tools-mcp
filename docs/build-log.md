# Build log

What each Port and each change of the server changed, and why. There is one file for each Capability, and the entries in each file are in the order they were added. Add a new entry at the end of the file of its Capability.

- [`server.md`](build-log/server.md): the Rust server, `cargo xtask import`, `reforger setup`, and the code that every Capability shares
- [`wiki.md`](build-log/wiki.md): `wiki_read`, `wiki_search`
- [`api-docs.md`](build-log/api-docs.md): `api_search`
- [`game-files.md`](build-log/game-files.md): `game_find`, `game_read`, `game_list`, `game_merge`
- [`workbench.md`](build-log/workbench.md): `workbench_status`, `workbench_launch`, `workbench_cleanup`, `workbench_close`
- [`reference-mods.md`](build-log/reference-mods.md): `reference_sync`
- [`guid.md`](build-log/guid.md): `guid_generate`
- [`script-diff.md`](build-log/script-diff.md): `script_sync`, `script_diff`
- [`skills.md`](build-log/skills.md): the plugin skills
