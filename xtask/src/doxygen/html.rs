use std::fs;
use std::path::Path;

use scraper::{Html, Selector};

use crate::{Error, Result};

pub const DOCS_URL: &str = "https://community.bistudio.com/wikidata/external-data/arma-reforger/";

pub fn read_html(path: &Path) -> Result<Html> {
    let bytes = fs::read(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?;
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|err| err.into_bytes().into_iter().map(char::from).collect());
    Ok(Html::parse_document(&text))
}

pub fn selector(css: &'static str) -> Result<Selector> {
    Selector::parse(css).map_err(|_| Error::BadSelector(css))
}

pub fn parent_row(row: &str) -> Option<String> {
    let trimmed = row.strip_suffix('_')?;
    let (parent, _) = trimmed.rsplit_once('_')?;
    (parent != "row").then(|| format!("{parent}_"))
}
