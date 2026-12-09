# Build log: guid

## guid_generate (#39)

- New Capability `guid` with the Tool `guid_generate`. It is not a Port: the old project had only a helper of 1 line in `src/formats/guid.ts`, and the Port ledger has no row for it.
- It takes no inputs and returns one GUID: 8 random bytes of the operating system (`getrandom`) as 16 hex characters in upper case. A mod's GUID is also its Workshop ID, so it must be unique.
- It uses `server::no_inputs()` for its input schema, like `workbench` and `reference-mods`.
