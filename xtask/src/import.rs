use std::env;
use std::path::{Path, PathBuf};

use crate::doxygen::{self, ApiFolder};
use crate::knowledge::{self, PageFile};
use crate::wiki_export;
use crate::wikitext;
use crate::{Error, Result};

const DOCS_VAR: &str = "REFORGER_WORKBENCH_DOCS";
pub const EXPORT_XML: &str = "src/wiki/source/export.xml";

pub fn run() -> Result<()> {
    let repo = repo_root();
    let docs = env::var_os(DOCS_VAR)
        .map(PathBuf::from)
        .ok_or(Error::DocsPathNotSet)?;
    let enfusion = ApiFolder::enfusion(&docs);
    let arma = ApiFolder::arma(&docs);

    let mut pages = wiki_pages(&export_path(&repo))?;
    let wiki_count = pages.len();
    pages.extend(doxygen::read_engine_pages(&enfusion)?);
    let engine_count = pages.len() - wiki_count;
    let changes = knowledge::write_pages(&repo.join("src/wiki/pages"), &pages)?;
    println!(
        "Pages: {wiki_count} wiki pages and {engine_count} engine pages. \
         {} written, {} deleted, {} unchanged.",
        changes.written, changes.deleted, changes.unchanged
    );

    let mut lines = String::new();
    for folder in [enfusion, arma] {
        let classes = doxygen::read_classes(&folder)?;
        println!("API classes from {}: {}", folder.public_name, classes.len());
        for class in classes {
            lines.push_str(&serde_json::to_string(&class)?);
            lines.push('\n');
        }
    }
    let classes_path = repo.join("src/api-docs/classes.jsonl");
    let written = knowledge::write_if_changed(&classes_path, &lines)?;
    println!(
        "{}: {}.",
        classes_path.display(),
        if written { "written" } else { "unchanged" }
    );
    Ok(())
}

pub fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_owned()
}

pub fn export_path(repo: &Path) -> PathBuf {
    repo.join(EXPORT_XML)
}

fn wiki_pages(export: &Path) -> Result<Vec<PageFile>> {
    let mut pages = Vec::new();
    for page in wiki_export::reforger_pages(export)? {
        let markdown = wikitext::to_markdown(&page.wikitext).map_err(|source| Error::Wikitext {
            title: page.title.clone(),
            source,
        })?;
        if markdown.trim().is_empty() {
            continue;
        }
        let url = wikitext::page_url(&page.title);
        let name = page.title.replace(' ', "_");
        pages.push(PageFile::new(page.title, url, &name, &markdown));
    }
    Ok(pages)
}
