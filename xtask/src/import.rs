use std::env;
use std::path::{Path, PathBuf};

use crate::doxygen::{self, ApiFolder};
use crate::import_facts::ImportFacts;
use crate::knowledge::{self, PageFile};
use crate::tools_build::installed_tools_buildid;
use crate::wiki_export;
use crate::wikitext;
use crate::{Error, Result};

const DOCS_VAR: &str = "REFORGER_WORKBENCH_DOCS";

pub fn run() -> Result<()> {
    let repo = repo_root();
    let docs = docs_path()?;
    let tools_buildid = installed_tools_buildid(&docs)?;
    let enfusion = ApiFolder::enfusion(&docs);
    let arma = ApiFolder::arma(&docs);

    let mut pages = wiki_pages(&export_path(&repo))?;
    let wiki_pages = pages.len();
    pages.extend(doxygen::read_engine_pages(&enfusion)?);
    let engine_pages = pages.len() - wiki_pages;
    let changes = knowledge::write_pages(&repo.join("src/wiki/pages"), &pages)?;
    println!(
        "Pages: {wiki_pages} wiki pages and {engine_pages} engine pages. \
         {} written, {} deleted, {} unchanged.",
        changes.written, changes.deleted, changes.unchanged
    );

    let mut lines = String::new();
    let enfusion_classes = add_class_lines(&enfusion, &mut lines)?;
    let arma_classes = add_class_lines(&arma, &mut lines)?;
    let classes_path = repo.join("src/api-docs/classes.jsonl");
    let written = knowledge::write_if_changed(&classes_path, &lines)?;
    println!(
        "{}: {}.",
        classes_path.display(),
        if written { "written" } else { "unchanged" }
    );

    let facts = ImportFacts {
        tools_buildid,
        wiki_pages,
        engine_pages,
        enfusion_classes,
        arma_classes,
    };
    let facts_path = facts_path(&repo);
    let written =
        knowledge::write_if_changed(&facts_path, &(serde_json::to_string_pretty(&facts)? + "\n"))?;
    println!(
        "{}: Arma Reforger Tools build {}, {}.",
        facts_path.display(),
        facts.tools_buildid,
        if written { "written" } else { "unchanged" }
    );
    Ok(())
}

pub fn print_export_steps() -> Result<()> {
    let export = export_path(&repo_root());
    let titles = wiki_export::reforger_titles(&export)?;
    println!(
        "To renew {}:\n\
         1. Open https://community.bistudio.com/wiki/Special:Export in a browser.\n\
         2. Paste the {} titles below into the page list. To get new pages too, also add the \
            category \"Arma Reforger\" with \"Add pages from category\".\n\
         3. Turn on \"Include only the current revision\" and \"Save as file\", then click Export.\n\
         4. Save the file as {}, then run `cargo xtask import`.\n",
        export.display(),
        titles.len(),
        export.display()
    );
    println!("{}", titles.join("\n"));
    Ok(())
}

fn add_class_lines(folder: &ApiFolder, lines: &mut String) -> Result<usize> {
    let classes = doxygen::read_classes(folder)?;
    println!("API classes from {}: {}", folder.public_name, classes.len());
    for class in &classes {
        lines.push_str(&serde_json::to_string(class)?);
        lines.push('\n');
    }
    Ok(classes.len())
}

pub fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_owned()
}

pub fn export_path(repo: &Path) -> PathBuf {
    repo.join("src/wiki/source/export.xml")
}

pub fn docs_path() -> Result<PathBuf> {
    env::var_os(DOCS_VAR)
        .map(PathBuf::from)
        .ok_or(Error::DocsPathNotSet)
}

pub fn facts_path(repo: &Path) -> PathBuf {
    repo.join("src/import-facts.json")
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
