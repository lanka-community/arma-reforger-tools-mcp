use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::Result;
use super::error::NoStart;
use super::steam::{App, SteamUser};
use crate::host_path::windows_path;

const PROJECTS_LINE: &str = "Projects {";

pub(super) fn list_file_path(gproj: &str) -> String {
    windows_path(gproj).replace('\\', "/")
}

pub(super) fn same_gproj(a: &str, b: &str) -> bool {
    list_file_path(a).eq_ignore_ascii_case(&list_file_path(b))
}

pub(super) fn add_to_list(documents: &Path, user: SteamUser, file_path: &str) -> Result<PathBuf> {
    let list = documents.join("profile").join(format!(
        ".projectList_app{}_user{}.conf",
        App::Game.id(),
        user.steam_id()
    ));
    let failed = |err| NoStart::ListWriteFailed {
        list: list.clone(),
        err,
    };
    let text = match fs::read_to_string(&list) {
        Ok(text) => Some(text),
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(err) => return Err(failed(err).into()),
    };
    let Some(new_text) = with_entry(text.as_deref(), file_path) else {
        return Err(NoStart::ListUnknown { list }.into());
    };
    let temp = list.with_extension("conf.tmp");
    fs::create_dir_all(documents.join("profile")).map_err(failed)?;
    fs::write(&temp, new_text).map_err(failed)?;
    fs::rename(&temp, &list).map_err(failed)?;
    Ok(list)
}

fn with_entry(text: Option<&str>, file_path: &str) -> Option<String> {
    let Some(text) = text else {
        return Some(format!(
            "WBProjectList {{\n {PROJECTS_LINE}\n{} }}\n}}",
            entry(file_path, "\n")
        ));
    };
    let line_end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        start += line.len();
        if line.trim() == PROJECTS_LINE && line.ends_with('\n') {
            let (head, tail) = text.split_at_checked(start)?;
            return Some(format!("{head}{}{tail}", entry(file_path, line_end)));
        }
    }
    None
}

fn entry(file_path: &str, line_end: &str) -> String {
    format!("  WBProjectListItem {{{line_end}   FilePath \"{file_path}\"{line_end}  }}{line_end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_path_in_the_form_of_the_project_list() {
        for gproj in [
            r"D:\Mods\Lanka Core\addon.gproj",
            "/mnt/d/Mods/Lanka Core/addon.gproj",
            "D:/Mods/Lanka Core/addon.gproj",
        ] {
            assert_eq!(
                list_file_path(gproj),
                "D:/Mods/Lanka Core/addon.gproj",
                "{gproj}"
            );
        }
    }

    #[test]
    fn finds_the_same_gproj_in_another_form() {
        assert!(same_gproj(
            "D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj",
            "/mnt/d/armareforgerworkbench/BridgeTest/addon.gproj"
        ));
        assert!(!same_gproj(
            "D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj",
            "D:/ArmaReforgerWorkbench/Other/addon.gproj"
        ));
    }

    #[test]
    fn puts_the_new_entry_first_as_add_existing_does_in_workbench_1_6() {
        let workbench_1_6_list_before = "WBProjectList {\n Projects {\n  WBProjectListItem {\n   FilePath \"D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj\"\n  }\n }\n}";
        let workbench_1_6_list_after_add_existing = "WBProjectList {\n Projects {\n  WBProjectListItem {\n   FilePath \"D:/ArmaReforgerWorkbench/Issue97ListTest/addon.gproj\"\n  }\n  WBProjectListItem {\n   FilePath \"D:/ArmaReforgerWorkbench/BridgeTest/addon.gproj\"\n  }\n }\n}";

        assert_eq!(
            with_entry(
                Some(workbench_1_6_list_before),
                "D:/ArmaReforgerWorkbench/Issue97ListTest/addon.gproj"
            )
            .as_deref(),
            Some(workbench_1_6_list_after_add_existing)
        );
    }

    #[test]
    fn keeps_windows_line_ends() {
        assert_eq!(
            with_entry(
                Some("WBProjectList {\r\n Projects {\r\n }\r\n}"),
                "D:/A/addon.gproj"
            )
            .as_deref(),
            Some(
                "WBProjectList {\r\n Projects {\r\n  WBProjectListItem {\r\n   FilePath \"D:/A/addon.gproj\"\r\n  }\r\n }\r\n}"
            )
        );
    }

    #[test]
    fn changes_no_list_of_an_unknown_form() {
        for text in ["", "WBProjectList {\n}", "WBProjectList {\n Projects {"] {
            assert_eq!(with_entry(Some(text), "D:/A/addon.gproj"), None, "{text:?}");
        }
    }
}
