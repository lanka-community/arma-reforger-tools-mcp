use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::{Error, Result};

const RATCHET_FILE: &str = "lint/comment-ratchet.txt";
const SCANNED: &[&str] = &["build.rs", "src", "tests", "xtask"];

type Counts = BTreeMap<String, usize>;

#[derive(Deserialize)]
struct Finding {
    file: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Same,
    Fewer { lowered: Vec<String> },
    More { raised: Vec<String> },
}

pub fn run(update: bool) -> Result<()> {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
    let ratchet_path = root.join(RATCHET_FILE);
    let found = scan(root)?;
    let allowed = read_ratchet(&ratchet_path)?;
    match compare(&allowed, &found) {
        Verdict::More { raised } => Err(Error::MoreComments { raised }),
        Verdict::Fewer { lowered } if update => {
            write_ratchet(&ratchet_path, &found)?;
            eprintln!(
                "comments: {} comment lines left. Lowered the ratchet for {} files.",
                found.values().sum::<usize>(),
                lowered.len()
            );
            Ok(())
        }
        Verdict::Fewer { lowered } => Err(Error::CommentRatchetNotLowered { lowered }),
        Verdict::Same => {
            eprintln!(
                "comments: {} comment lines left, the same as the ratchet.",
                found.values().sum::<usize>()
            );
            Ok(())
        }
    }
}

fn scan(root: &Path) -> Result<Counts> {
    let output = Command::new("ast-grep")
        .args([
            "scan",
            "-c",
            "lint/ast-grep/sgconfig.yml",
            "--filter",
            "^no-comment$",
            "--error=no-comment",
            "--json=stream",
        ])
        .args(SCANNED)
        .current_dir(root)
        .output()
        .map_err(|source| Error::AstGrepNotStarted { source })?;
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(Error::AstGrepFailed {
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    let mut counts = Counts::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let finding: Finding = serde_json::from_str(line)?;
        *counts.entry(finding.file.replace('\\', "/")).or_default() += 1;
    }
    Ok(counts)
}

fn read_ratchet(path: &Path) -> Result<Counts> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    parse_ratchet(&text)
}

fn parse_ratchet(text: &str) -> Result<Counts> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            line.rsplit_once(' ')
                .and_then(|(file, count)| Some((file.to_owned(), count.parse().ok()?)))
                .ok_or(Error::BadRatchetLine { line: index + 1 })
        })
        .collect()
}

fn write_ratchet(path: &Path, counts: &Counts) -> Result<()> {
    std::fs::write(path, format_ratchet(counts)).map_err(|source| Error::Write {
        path: path.to_owned(),
        source,
    })
}

fn format_ratchet(counts: &Counts) -> String {
    let mut text = String::new();
    for (file, count) in counts {
        let _ = writeln!(text, "{file} {count}");
    }
    text
}

fn compare(allowed: &Counts, found: &Counts) -> Verdict {
    let raised: Vec<String> = found
        .iter()
        .filter_map(|(file, &count)| {
            let limit = allowed.get(file).copied().unwrap_or(0);
            (count > limit).then(|| format!("{file}: {count} comment lines, {limit} allowed"))
        })
        .collect();
    if !raised.is_empty() {
        return Verdict::More { raised };
    }
    let lowered: Vec<String> = allowed
        .iter()
        .filter_map(|(file, &limit)| {
            let count = found.get(file).copied().unwrap_or(0);
            (count < limit).then(|| format!("{file}: {limit} -> {count}"))
        })
        .collect();
    if lowered.is_empty() {
        Verdict::Same
    } else {
        Verdict::Fewer { lowered }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(pairs: &[(&str, usize)]) -> Counts {
        pairs
            .iter()
            .map(|&(file, count)| (file.to_owned(), count))
            .collect()
    }

    #[test]
    fn the_same_counts_pass() {
        let allowed = counts(&[("src/main.rs", 3)]);

        let verdict = compare(&allowed, &allowed.clone());

        assert_eq!(verdict, Verdict::Same);
    }

    #[test]
    fn a_new_comment_in_a_file_of_the_ratchet_fails() {
        let allowed = counts(&[("src/main.rs", 3)]);
        let found = counts(&[("src/main.rs", 4)]);

        let verdict = compare(&allowed, &found);

        assert_eq!(
            verdict,
            Verdict::More {
                raised: vec!["src/main.rs: 4 comment lines, 3 allowed".to_owned()]
            }
        );
    }

    #[test]
    fn a_comment_in_a_file_that_the_ratchet_does_not_list_fails() {
        let allowed = counts(&[("src/main.rs", 3)]);
        let found = counts(&[("src/main.rs", 3), ("src/new.rs", 1)]);

        let verdict = compare(&allowed, &found);

        assert_eq!(
            verdict,
            Verdict::More {
                raised: vec!["src/new.rs: 1 comment lines, 0 allowed".to_owned()]
            }
        );
    }

    #[test]
    fn a_deleted_comment_asks_to_lower_the_ratchet() {
        let allowed = counts(&[("src/main.rs", 3), ("src/wsl.rs", 2)]);
        let found = counts(&[("src/main.rs", 3)]);

        let verdict = compare(&allowed, &found);

        assert_eq!(
            verdict,
            Verdict::Fewer {
                lowered: vec!["src/wsl.rs: 2 -> 0".to_owned()]
            }
        );
    }

    #[test]
    fn a_new_comment_fails_also_when_another_file_has_fewer() {
        let allowed = counts(&[("src/main.rs", 3), ("src/wsl.rs", 2)]);
        let found = counts(&[("src/main.rs", 4)]);

        let verdict = compare(&allowed, &found);

        assert!(matches!(verdict, Verdict::More { .. }));
    }

    #[test]
    fn the_ratchet_file_reads_back_what_it_wrote() {
        let written = counts(&[("src/api-docs/search.rs", 12), ("tests/server.rs", 1)]);

        let read = parse_ratchet(&format_ratchet(&written)).expect("the written file is valid");

        assert_eq!(read, written);
    }

    #[test]
    fn a_ratchet_line_without_a_count_names_its_line_number() {
        let result = parse_ratchet("src/main.rs 3\nsrc/wsl.rs\n");

        assert!(matches!(result, Err(Error::BadRatchetLine { line: 2 })));
    }
}
