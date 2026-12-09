use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[path = "../src/import_facts.rs"]
#[expect(dead_code, reason = "these tests read only the counts of ImportFacts")]
mod import_facts;
mod support;

use import_facts::ImportFacts;

const WIKI_PAGES_WITH_ONLY_A_TODO_PLACEHOLDER: [&str; 1] =
    ["Arma Reforger:Resource Manager: Material Editor"];

#[test]
fn server_config_keeps_code_names_and_real_headings() {
    let page = read("src/wiki/pages/arma_reforger/server_config.md");

    assert!(page.contains("### fastValidation\n"));
    assert!(page.contains("\n## gameProperties\n"));
    assert!(page.contains("`-maxFPS`"));
}

#[test]
fn has_a_page_file_for_every_wiki_page_of_the_export_that_has_text() {
    let (placeholders, pages): (Vec<_>, Vec<_>) = support::reforger_wiki_pages()
        .into_iter()
        .partition(|page| WIKI_PAGES_WITH_ONLY_A_TODO_PLACEHOLDER.contains(&page.title.as_str()));
    assert_eq!(
        placeholders.len(),
        WIKI_PAGES_WITH_ONLY_A_TODO_PLACEHOLDER.len()
    );
    for page in &placeholders {
        assert!(
            page.text.starts_with("{{Wiki|TODO|placeholder}}"),
            "{} has text now: take it out of WIKI_PAGES_WITH_ONLY_A_TODO_PLACEHOLDER",
            page.title
        );
    }
    let mut expected: Vec<String> = pages.into_iter().map(|page| page.title).collect();

    let mut titles: Vec<String> = page_headers()
        .into_iter()
        .filter(|(_, url)| url.starts_with("https://community.bistudio.com/wiki/"))
        .map(|(title, _)| title)
        .collect();

    expected.sort_unstable();
    titles.sort_unstable();
    assert_eq!(titles, expected);
    assert_eq!(import_facts().wiki_pages, expected.len());
}

#[test]
#[ignore = "needs the installed Arma Reforger Tools: set REFORGER_WORKBENCH_DOCS, then run `cargo nextest run --run-ignored only`"]
fn has_a_page_file_for_every_engine_page_of_the_installed_workbench_docs() {
    let pages_html =
        fs::read_to_string(workbench_docs().join("EnfusionScriptAPI/html/pages.html")).unwrap();
    let mut expected: Vec<String> = pages_html
        .split("<td class=\"entry\">")
        .skip(1)
        .filter_map(|cell| {
            cell.split_once("</td>")?
                .0
                .split_once("href=\"")?
                .1
                .split_once('"')
        })
        .map(|(file, _)| file)
        .filter(|file| file.starts_with("Page_"))
        .map(str::to_owned)
        .collect();

    let mut files: Vec<String> = page_headers()
        .into_iter()
        .filter_map(|(_, url)| {
            url.strip_prefix(
                "https://community.bistudio.com/wikidata/external-data/arma-reforger/EnfusionScriptAPIPublic/",
            )
            .map(str::to_owned)
        })
        .collect();

    expected.sort_unstable();
    files.sort_unstable();
    assert_eq!(files, expected, "{}", rerun_import_hint());
    assert_eq!(import_facts().engine_pages, expected.len());
}

#[test]
fn no_page_has_template_braces_or_wiki_markup_outside_code() {
    for file in markdown_files(&root().join("src/wiki/pages")) {
        let text = without_code(&fs::read_to_string(&file).unwrap());
        for markup in ["{{", "}}", "<!--", "-->", "[[", "]]", "'''", "{|", "|}"] {
            assert!(!text.contains(markup), "{} has {markup}", file.display());
        }
    }
}

#[test]
fn no_page_has_the_text_of_a_wiki_comment() {
    let export = read("src/wiki/source/export.xml");
    let shortest_comment_that_is_not_normal_page_text = 40;
    let comments: Vec<String> = export
        .split("&lt;!--")
        .skip(1)
        .filter_map(|rest| rest.split_once("--&gt;").map(|(comment, _)| comment))
        .map(|comment| comment.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|comment| {
            comment.len() >= shortest_comment_that_is_not_normal_page_text && !comment.contains('&')
        })
        .collect();
    let pages: Vec<String> = markdown_files(&root().join("src/wiki/pages"))
        .iter()
        .map(|file| {
            fs::read_to_string(file)
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();

    assert_ne!(comments, [] as [std::string::String; 0]);
    for comment in &comments {
        assert!(
            !pages.iter().any(|page| page.contains(comment.as_str())),
            "a page has the comment text: {comment}"
        );
    }
}

#[test]
fn has_no_api_class_with_params_or_empty_fields() {
    for class in api_classes() {
        let url = class["docsUrl"].as_str().unwrap();
        assert!(
            Path::new(url)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("html")),
            "{url}"
        );
        assert_no_params_or_empty_fields(&class);
    }
}

#[test]
#[ignore = "needs the installed Arma Reforger Tools: set REFORGER_WORKBENCH_DOCS, then run `cargo nextest run --run-ignored only`"]
fn has_a_class_line_for_every_class_file_of_the_installed_workbench_docs() {
    let facts = import_facts();
    let classes = api_classes();

    for (source, folder, saved_count) in [
        ("enfusion", "EnfusionScriptAPI", facts.enfusion_classes),
        ("arma", "ArmaReforgerScriptAPIPublic", facts.arma_classes),
    ] {
        let mut expected: Vec<String> = fs::read_dir(workbench_docs().join(folder).join("html"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| {
                name.starts_with("interface")
                    && Path::new(name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
                    && !name.ends_with("-members.html")
            })
            .collect();
        let mut files: Vec<String> = classes
            .iter()
            .filter(|class| class["source"] == source)
            .map(|class| {
                let url = class["docsUrl"].as_str().unwrap();
                url.rsplit_once('/').unwrap().1.to_owned()
            })
            .collect();

        expected.sort_unstable();
        files.sort_unstable();
        assert_eq!(files, expected, "{source}: {}", rerun_import_hint());
        assert_eq!(saved_count, expected.len(), "{source}");
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap()
}

fn import_facts() -> ImportFacts {
    serde_json::from_str(&read("src/import-facts.json")).unwrap()
}

fn workbench_docs() -> PathBuf {
    std::env::var_os("REFORGER_WORKBENCH_DOCS")
        .map(PathBuf::from)
        .expect("REFORGER_WORKBENCH_DOCS is not set")
}

fn rerun_import_hint() -> String {
    format!(
        "the last import read Arma Reforger Tools build {}. When the installed build is newer, \
         run `cargo xtask import`.",
        import_facts().tools_buildid
    )
}

fn api_classes() -> Vec<Value> {
    read("src/api-docs/classes.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn page_headers() -> Vec<(String, String)> {
    let headers: Vec<(String, String)> = markdown_files(&root().join("src/wiki/pages"))
        .iter()
        .map(|file| header(file))
        .collect();
    assert!(headers.iter().all(|(title, _)| !title.is_empty()));
    headers
}

fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(markdown_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "md") {
            files.push(path);
        }
    }
    files
}

fn header(file: &Path) -> (String, String) {
    let text = fs::read_to_string(file).unwrap();
    let lines: Vec<&str> = text.lines().take(4).collect();
    assert_eq!(lines[0], "---", "{}", file.display());
    assert_eq!(lines[3], "---", "{}", file.display());
    (
        lines[1].strip_prefix("title: ").unwrap().to_owned(),
        lines[2].strip_prefix("url: ").unwrap().to_owned(),
    )
}

fn without_code(text: &str) -> String {
    let mut out = String::new();
    let mut in_block = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if in_block {
            continue;
        }
        let mut in_span = false;
        let mut ticks = 0;
        for c in line.chars() {
            if c == '`' {
                ticks += 1;
                continue;
            }
            if ticks > 0 {
                in_span = !in_span;
                ticks = 0;
            }
            if !in_span {
                out.push(c);
            }
        }
        out.push('\n');
    }
    out
}

fn assert_no_params_or_empty_fields(value: &Value) {
    match value {
        Value::Object(fields) => {
            assert!(!fields.contains_key("params"), "{value}");
            for field in fields.values() {
                assert!(
                    field != &Value::String(String::new()) && field != &Value::Array(Vec::new()),
                    "{value}"
                );
                assert_no_params_or_empty_fields(field);
            }
        }
        Value::Array(items) => items.iter().for_each(assert_no_params_or_empty_fields),
        _ => {}
    }
}
