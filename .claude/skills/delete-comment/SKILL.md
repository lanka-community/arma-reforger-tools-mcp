---
name: delete-comment
description: Delete the code comments of one area of this repo, and keep what each one knew in a name, an ADR, an attribute, or an issue.
disable-model-invocation: true
---

This repo has no code comments ("Comments" in `docs/agents/rust.md`). `lint/comment-ratchet.txt` lists each Rust file that still has some, with the number of comment lines. This skill takes one **area** to zero. The argument names the area: a Capability folder (`src/workbench`), `src/test_support`, `tests`, or an `xtask/src` folder. Without an argument, show the owner the areas with their sums from the ratchet file, and ask which one.

## Steps

1. **Read.** Read the area's `README.md`, the ADRs that name the area, and `docs/agents/mcp.md`. These are where a deleted comment's knowledge can already be. Then list every comment of the area with its line number: `grep -nE '^\s*//|\S\s+//' <files>`. Done when you have read every comment line in its code.

2. **Sort.** Give each comment one category. Write the list as a table: file and line, the first words, the category, the action.

   | Category | What it is | Action |
   | --- | --- | --- |
   | **Tautology** | It says what the name, the type, or the code says. Region lines and `// -- Setup & Fixtures` test markers are here. | Delete. |
   | **Stale** | It is wrong now, or a README, ADR, `docs/agents/` file, test name, or error text already says it. | Delete. |
   | **Excuse** | It says why a shortcut, a fallback, a hidden case, or a cast is fine. | Delete, and open an issue for the shortcut. |
   | **Decision record** | It says why the code is so, the reason is not obvious, and no doc has it yet. | Move it into an ADR, or into the area's README when it says how a Tool behaves. |
   | **Macro text** | A derive macro reads it: `///` in `xtask/src/cmd.rs` is `--help` text. | Make it an attribute: `#[command(about = "...")]` or `#[arg(help = "...")]`. |
   | **Test data source** | It says where the expected values of a test come from. | Put it in the name of the variable, for example `searches_claude_sent_to_the_old_server`. |

   Keep `// ast-grep-ignore: <rule>` lines. They are switches, not text. Done when every comment line of the area has a row.

3. **Check the facts.** Before a decision record goes into a doc, check each fact and example in the Knowledge base, a test, or the code. An old comment can have a wrong example. Done when each fact in the new text has a source that you read.

4. **Write the new homes.**
   - An ADR is `docs/adr/<next number>-<title>.md`: a title that states the decision, the decision and its reasons, then `## Consequences`. Put related decision records of one area in one ADR.
   - An issue for an excuse: `gh issue create --label needs-triage`, with the file and line, what the shortcut does, what can go wrong, and a fix to consider.
   - For macro text in `xtask/src/cmd.rs`, save `cargo xtask <command> --help` of each command before the change, and compare it after. The words must stay the same.

   Done when each decision record, excuse, and macro text has its new home.

5. **Delete.** Run `cargo xtask comments --delete <files or folders>`. It deletes every comment in them except `ast-grep-ignore` lines. Then run `cargo fmt` and `cargo xtask comments --update`. Done when the area has no file in `lint/comment-ratchet.txt`.

6. **Check.** Send `cargo xtask ci` to the Runner agent. Fix each failure in the code. Done when every step passes.

7. **Report and commit.** Tell the owner: the number of comment lines deleted, the count for each category, the new ADRs and issues with links, and the number of comment lines left in the repo. Commit with `refactor(<area>): delete the code comments`, on a branch, and open a PR.
