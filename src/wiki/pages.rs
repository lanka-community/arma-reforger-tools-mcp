use std::collections::HashMap;

use super::sections::{Section, sections};
use super::{Error, Result};

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/wiki_pages.rs"));

const WIKI_URL: &str = "https://community.bistudio.com/wiki/";

pub(super) struct Pages {
    pages: Vec<Page>,
    by_title: HashMap<String, usize>,
}

pub(super) enum Source {
    BistudioWiki,
    Enfusion,
}

pub(super) struct Page {
    pub(super) title: String,
    pub(super) url: String,
    pub(super) source: Source,
    pub(super) content: &'static str,
    pub(super) sections: Vec<Section>,
}

impl Pages {
    pub(super) fn load() -> Result<Self> {
        let pages = FILES
            .iter()
            .map(|(path, text)| parse_page(path, text))
            .collect::<Result<Vec<_>>>()?;
        let by_title = pages
            .iter()
            .enumerate()
            .map(|(index, page)| (title_key(&page.title), index))
            .collect();
        Ok(Self { pages, by_title })
    }

    pub(super) fn all(&self) -> &[Page] {
        &self.pages
    }

    pub(super) fn find(&self, title: &str) -> Option<&Page> {
        let index = self.by_title.get(&title_key(title))?;
        self.pages.get(*index)
    }

    pub(super) fn closest_titles(&self, title: &str, limit: usize) -> Vec<&str> {
        let query = title_key(title);
        let mut scored: Vec<(f64, &str)> = self
            .pages
            .iter()
            .map(|page| (title_score(&query, &page.title), page.title.as_str()))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored
            .into_iter()
            .take(limit)
            .map(|(_, title)| title)
            .collect()
    }
}

fn parse_page(path: &'static str, text: &'static str) -> Result<Page> {
    let bad_header = || Error::BadPageHeader { path };
    let rest = text.strip_prefix("---\ntitle: ").ok_or_else(bad_header)?;
    let (title, rest) = rest.split_once("\nurl: ").ok_or_else(bad_header)?;
    let (url, content) = rest.split_once("\n---\n").ok_or_else(bad_header)?;
    let source = if url.starts_with(WIKI_URL) {
        Source::BistudioWiki
    } else {
        Source::Enfusion
    };
    let content = content.strip_prefix('\n').unwrap_or(content);
    Ok(Page {
        title: title.to_owned(),
        url: url.to_owned(),
        source,
        content,
        sections: sections(content),
    })
}

fn title_key(title: &str) -> String {
    title
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn bigrams(text: &str) -> HashMap<(char, char), u32> {
    let mut counts = HashMap::new();
    for pair in text.chars().zip(text.chars().skip(1)) {
        *counts.entry(pair).or_insert(0) += 1;
    }
    counts
}

fn similarity(a: &str, b: &str) -> f64 {
    let pairs_a = bigrams(a);
    let pairs_b = bigrams(b);
    let shared: u32 = pairs_a
        .iter()
        .map(|(pair, count)| (*count).min(pairs_b.get(pair).copied().unwrap_or(0)))
        .sum();
    let total: u32 = pairs_a.values().chain(pairs_b.values()).sum();
    if total == 0 {
        return 0.0;
    }
    2.0 * f64::from(shared) / f64::from(total)
}

fn title_score(query: &str, title: &str) -> f64 {
    let key = title_key(title);
    let without_namespace = key.split_once(':').map_or(key.as_str(), |(_, rest)| rest);
    similarity(query, &key).max(similarity(query, without_namespace))
}
