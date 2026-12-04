# The developer commands copy the rules of their sources

The `xtask` commands read formats that other programs made: the wiki export, the Doxygen docs of Workbench, the Port ledger, and the output of Claude Code. Each command reads a format by the rules of the program that made it, so its result is the same as what a person sees in that program.

## The wiki export (`cargo xtask import`)

The converter in `xtask/src/wikitext/` follows the MediaWiki rules:

- **Template names.** The wiki matches the first letter of a template name in any case, so `{{hl|...}}` and `{{Hl|...}}` are one template.
- **Parser functions.** A template call with a `:` in its name, for example `{{DISPLAYTITLE:...}}`, changes only how the wiki shows the page. The converter drops it.
- **Link trails.** Lowercase letters right after a link belong to its words: `[[Mod]]s` shows "Mods".
- **Program links.** An `enfusion://` or `steam://` link opens Workbench or Steam, not a page. The converter writes it as a code path.
- **Raw tags.** The wiki does not read markup inside `<nowiki>`, `<pre>`, and the code tags. The converter takes their content out before it expands the templates, and puts it back at the end. It marks each place with the private-use characters U+E000 and U+E001, which a wiki page never has.
- **Gallery and spoiler.** A `<gallery>` holds only image names, so the converter drops it. The wiki reads the content of a `<spoiler>` as a page of its own, so a table can start in the middle of a line there. The converter converts it as a page of its own too.

## The Doxygen docs (`cargo xtask import`)

- **Latin-1 files.** A few Doxygen files are in Latin-1, not UTF-8. When a file is not valid UTF-8, each byte is one character.
- **Inherited members.** A class page also lists the members of its parent classes. The import leaves these rows out, because the parent class has them. Doxygen marks such a row with a second word after the hash in its `memitem:` class.
- **Member text.** A member has a one-line text in the table at the top of the page and a long text below the tables. The long text wins.

## The Port ledger (`cargo xtask port-status`)

`cargo xtask port-status` replaced the script `port-status.ts` (commit eb5fd6a), and it writes the same ledger, with no diff:

- Feature names are in the root order of the Unicode Collation Algorithm. That is the order of the JavaScript `localeCompare`, which the old script used.
- File paths are sorted as text, not part by part as `PathBuf` compares them. So "a-c" comes before "a/b", as in the old script.
- A slash command of the old server counts as a use of its MCP prompt, because Claude Code runs an MCP prompt as a slash command.
- The old Tools that use each template, recipe, pattern, knowledge page, or animation graph are a fixed list in the code. They were read once from the imports of the old code. The old repo is archived, so the list does not change.

## The Tool-choice tests (`cargo xtask tool-choice`)

Each test asks Claude Code one question, with only the reforger server, in an empty folder. A `PreToolUse` hook stops every call except `ToolSearch`, which Claude Code uses to load MCP Tools. So no Tool runs, and a search of the folder finds nothing. The built-in Tools stay on, as for a real user, so a test also fails when Claude uses Bash instead of a Tool. The first call that is not `ToolSearch` is the answer of the test.

## Consequences

- When the wiki, Doxygen, or Claude Code changes a rule, the command must change too. A test of each rule shows the change: the test names in `xtask/src/` name the rules.
- The Port ledger keeps the order of the old script. A new sort order would change every row of the ledger in one diff.
