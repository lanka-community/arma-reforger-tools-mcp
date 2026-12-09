use std::path::Path;

use super::*;

#[test]
fn script_gets_the_titles_and_the_export_path_in_place_of_the_input_name() {
    let template = "async (page) => {\n  const { titles, exportPath } = WIKI_EXPORT_INPUT;\n};\n";
    let titles = vec![
        "Arma Reforger:Modding".to_owned(),
        "Arma Reforger:A \"quoted\" title".to_owned(),
    ];

    let script = script(
        template,
        &titles,
        Path::new("/repo/src/wiki/source/export.xml"),
    )
    .unwrap();

    assert_eq!(
        script,
        "async (page) => {\n  const { titles, exportPath } = \
         {\"titles\":[\"Arma Reforger:Modding\",\"Arma Reforger:A \\\"quoted\\\" title\"],\
         \"exportPath\":\"/repo/src/wiki/source/export.xml\"};\n};\n"
    );
}

#[test]
fn script_fails_when_the_template_has_no_input_name() {
    let error = script("async (page) => {};\n", &[], Path::new("/x.xml")).unwrap_err();

    assert!(matches!(error, Error::NoScriptInput));
}

#[test]
fn the_skill_script_has_the_input_name_once() {
    let template = fs::read_to_string(template_path(&repo_root())).unwrap();

    assert_eq!(template.matches(INPUT_NAME).count(), 1);
}

#[test]
fn lost_titles_are_the_titles_before_that_the_new_export_does_not_have() {
    let before = ["A", "B", "C"].map(str::to_owned);
    let after = ["C", "A", "D"].map(str::to_owned);

    assert_eq!(lost_titles(&before, &after), vec!["B".to_owned()]);
}
