---
name: wiki-export
description: Renew src/wiki/source/export.xml from the wiki's Special:Export page in the browser, then import it. Use when export.xml is old, or when the wiki pages of the Knowledge base must match the current wiki.
---

The wiki blocks plain HTTP requests with a Cloudflare check, so only a browser can save the export. The browser step is one call of the `browser_run_code_unsafe` Tool of the Playwright plugin. Load it first with ToolSearch `select:mcp__plugin_playwright_playwright__browser_run_code_unsafe`.

`cargo xtask wiki-export` does the steps around the browser. `cargo xtask wiki-export --help` shows them.

## Steps

1. **Write the browser script.** Run `cargo xtask wiki-export script`. It puts the titles of the committed export.xml and the full path of export.xml into `scripts/export.js`, and writes the result to `target/wiki-export/export.js`. The step is done when the command prints the path of the script.

2. **Export.** Call `browser_run_code_unsafe` with `filename` set to the path from step 1, and no `code`. The script opens Special:Export, waits for the Cloudflare check, fills in the titles, adds the pages of the category "Arma Reforger", turns on "Include only the current revision" and "Save as file", and saves the download over `src/wiki/source/export.xml`. The step is done when the answer starts with `Saved`. When the Cloudflare check does not pass within 60 seconds, take a snapshot of the page and tell the owner.

3. **Check for lost pages.** Run `cargo xtask wiki-export check`. It compares the titles of the new export.xml with the committed one. The step is done when it prints `No page lost`. When it names lost pages, look up each page on the wiki and tell the owner what happened to it, renamed or deleted. Commit nothing until the owner decides.

4. **Import.** Run `cargo xtask import`. It needs `REFORGER_WORKBENCH_DOCS`, and it takes a few minutes. The step is done when the import ends with no error. Then `git status --short src/` shows what changed in the Knowledge base.

5. **Test the Knowledge base.** Run `cargo nextest run --test knowledge_base`. The import skips a page whose text is empty and gives no error, so step 3 does not see that loss. These tests count the pages and check known pages. The step is done when all tests pass. When a test fails, show the owner the failed test and the changed pages, and ask what to do. Commit nothing until the owner decides.

6. **Commit.** Commit export.xml and the Knowledge base together, as `fix(wiki): import the current wiki pages` (see `docs/agents/commits.md`). Say in the body which pages are new and which pages changed. When `git diff --stat src/wiki/pages` is empty, the wiki pages did not change, and only the order of pages in export.xml is new: commit nothing.

## Facts

- The export does not need the Template: pages. The import renders templates itself, in `xtask/src/wikitext/templates.rs`.
- The Tool wraps the file as `await (<file>)(page);`, so `scripts/export.js` is one function expression with no `;` after it. It runs in the Playwright server, with no `require`, `import`, or `process`. That is why the xtask writes the titles and the path into the script.
- The category adds pages that the old export did not have. The export holds only the pages that exist, so it can have fewer pages than the list.
