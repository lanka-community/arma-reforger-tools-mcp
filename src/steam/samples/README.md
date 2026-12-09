# Steam sample files

Copies of the files of a real Steam install from 2026, cut to the keys that the search in `src/steam/` reads and a few others. The library is `D:\Games`, and the launch options of the game name the mod folder `D:\DownloadedMods`.

- `libraryfolders.vdf`: from `steamapps/` of the Steam folder.
- `appmanifest_1874880.acf`: the manifest of Arma Reforger, from `steamapps/` of the library.
- `appmanifest_1874910.acf`: the manifest of Arma Reforger Tools, from `steamapps/` of the library.
- `localconfig.vdf`: from `userdata/<user>/config/`.

`src/steam/sample_steam.rs` writes them into a test folder, with the test folders in place of `D:\Games` and `D:\DownloadedMods`. It writes the manifest of Arma Reforger Tools only when a test asks for it with `write_tools_manifest`.
