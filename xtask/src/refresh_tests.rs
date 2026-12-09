use super::*;

#[test]
fn says_that_the_api_docs_need_the_import_when_the_installed_build_is_another_one() {
    let saved = ImportFacts {
        tools_buildid: 26_600_000,
        wiki_pages: 0,
        engine_pages: 0,
        enfusion_classes: 0,
        arma_classes: 0,
    };

    assert_eq!(
        docs_line(&saved, 26_634_956),
        "The API docs are from Arma Reforger Tools build 26600000, but build 26634956 is \
         installed. The import in step 3 updates them."
    );
}

#[test]
fn says_that_the_api_docs_are_current_when_the_installed_build_is_the_saved_one() {
    let saved = ImportFacts {
        tools_buildid: 26_634_956,
        wiki_pages: 0,
        engine_pages: 0,
        enfusion_classes: 0,
        arma_classes: 0,
    };

    assert_eq!(
        docs_line(&saved, 26_634_956),
        "The API docs are from the installed Arma Reforger Tools build 26634956."
    );
}

#[test]
fn gives_only_the_age_of_an_export_of_30_days_or_less() {
    assert_eq!(
        export_line(30),
        "src/wiki/source/export.xml is 30 days old."
    );
}

#[test]
fn names_the_wiki_export_skill_when_the_export_is_older_than_30_days() {
    assert_eq!(
        export_line(31),
        "src/wiki/source/export.xml is 31 days old. To get the current wiki pages, save a new \
         one with the developer skill `wiki-export` (.claude/skills/wiki-export/), then run \
         `cargo xtask refresh` again."
    );
}

#[test]
fn counts_full_days_since_the_export_was_saved() {
    let saved = SystemTime::UNIX_EPOCH;
    let now = saved + Duration::from_hours(3 * 24) + Duration::from_mins(10);

    assert_eq!(days_between(saved, now), 3);
}
