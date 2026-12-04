# No code comments

The Rust code of this repo has no comments: no `//`, `///`, `//!`, `/* */`, and no `#[doc = "..."]`. `cargo xtask comments` checks it with a ratchet in `lint/comment-ratchet.txt`, and the `/delete-comment` skill deletes the comments that are left, one area at a time.

Agents write most of the code here, and they copy what they see. A comment often explains a shortcut, repeats the code, or goes stale when the code changes, and the next agent copies it too. So each kind of knowledge has a place that a check or a reader keeps true:

- What the code does: the names of functions, types, variables, and tests.
- Why the code is so: an ADR, or the Capability `README.md` for how a Tool behaves.
- Text that a derive macro reads: an attribute, for example `#[schemars(description = "...")]` for a Tool input, or `#[arg(help = "...")]` for an `xtask` command.
- A known shortcut: a GitHub issue.

Normal Rust style writes the docs of public items as `///` comments, and `rustdoc` makes them into pages. That style is for libraries, whose users read those pages. This crate is a program with no library part, so nobody reads its `rustdoc` pages, and the Clippy lints that ask for docs (`missing_errors_doc`, `missing_panics_doc`) do not apply to it.

## Consequences

- Two lines stay, because they are not comments: `// ast-grep-ignore: <rule>` switches off a check for the next line, and `#![doc = include_str!("README.md")]` makes a Capability README the module doc.
- An IDE shows no text when you hover a function. The name and the types must explain it.
- This rule wins over the shared Rust rules in `~/www/home/docs/agents/rust/` that ask for doc comments, regions, and test markers.
- If the crate gets a library part or publishes `rustdoc` pages, its public items get `///` docs again. If it ever allows `unsafe`, each `unsafe` block gets a `// SAFETY:` comment.
