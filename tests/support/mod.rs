use std::fs;
use std::path::Path;

pub struct WikiPage {
    pub title: String,
    pub text: String,
}

pub fn reforger_wiki_pages() -> Vec<WikiPage> {
    let export = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wiki/source/export.xml"),
    )
    .unwrap();
    export
        .split("<page>")
        .skip(1)
        .filter(|page| between(page, "<ns>", "</ns>") == "5050")
        .map(|page| WikiPage {
            title: unescape(between(page, "<title>", "</title>")),
            text: unescape(text_of(page)),
        })
        .collect()
}

fn text_of(page: &str) -> &str {
    let Some((_, tag_and_text)) = page.split_once("<text") else {
        return "";
    };
    let (tag, text) = tag_and_text.split_once('>').unwrap();
    if tag.ends_with('/') {
        return "";
    }
    text.split_once("</text>").unwrap().0
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.split_once(start).unwrap().1.split_once(end).unwrap().0
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&amp;", "&")
}
