# script-diff runs the git command

The `script-diff` Tools read the game scripts of each game version from a local clone of Bohemia's [Arma-Reforger-Script-Diff](https://github.com/BohemiaInteractive/Arma-Reforger-Script-Diff) repo. The server runs the `git` command for the clone, the fetch, and each read. It does not use the `gix` crate (git in pure Rust).

## Why

- **Every user has git.** The install steps in `README.md` start with `git clone`, so git is on the computer of each user of the plugin. The server is a child process of Claude Code, so it gets the same `PATH`.
- **WSL and Windows.** The server runs on the computer that Claude Code runs on (ADR 0006). In WSL, it runs the git of WSL (`/usr/bin/git` or Homebrew), and the clone folder is a WSL path. On Windows, it runs `git.exe` of Git for Windows. On the test computer on 2026-12-07, git 2.53.0 is on the `PATH` of WSL. Windows has no `git.exe`, because the owner works only in WSL. A user with no git gets an error that says to install it.
- **Small and known.** `git clone`, `git fetch`, `git diff`, and `git log` give the exact answers that a person sees in a terminal. Claude can run the same command in a terminal when an answer is cut. The server adds no dependency.
- **gix needs more.** `gix` can clone, fetch, and diff, but a clone over HTTPS needs a transport feature, `blocking-http-transport-curl` with OpenSSL or `blocking-http-transport-reqwest` with rustls. That adds many crates to `cargo deny` and to the build time. The gitoxide bug list names a clone that fails with `blocking-http-transport-reqwest` (gitoxide issue 2140). A unified diff of one file is new in `gix`, and its output can differ from git.

## How

- The server runs `git` with `tokio::process::Command`, with `kill_on_drop`, so a cancelled call stops git too. It sets `GIT_TERMINAL_PROMPT=0` and closes stdin, so git never waits for a password.
- The clone is bare (`git clone --bare`): it has the git data only, about 14 MB, and no checked-out copy of the 6,721 script files.
- Diff and log calls add `--no-color --no-ext-diff --no-textconv --no-renames`, so the settings of the user do not change the output.

## Consequences

- A user with no git cannot use `script_sync` and `script_diff`. The other Tools work.
- If the plugin gets users with no git, change to `gix` and write a new ADR.
