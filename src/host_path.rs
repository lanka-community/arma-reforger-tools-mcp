use std::path::PathBuf;

pub fn host_path(raw: &str) -> PathBuf {
    let raw = raw.trim().trim_matches(['"', '\'']);
    let converted = if cfg!(windows) {
        windows_from_wsl(raw)
    } else {
        wsl_from_windows(raw)
    };
    PathBuf::from(converted.unwrap_or_else(|| raw.to_owned()))
}

pub fn windows_path(raw: &str) -> String {
    let raw = raw.trim().trim_matches(['"', '\'']);
    windows_from_wsl(raw).unwrap_or_else(|| raw.to_owned())
}

fn wsl_from_windows(path: &str) -> Option<String> {
    let mut chars = path.chars();
    let drive = chars.next().filter(char::is_ascii_alphabetic)?;
    let rest = chars.as_str().strip_prefix(':')?;
    if !(rest.is_empty() || rest.starts_with(['\\', '/'])) {
        return None;
    }
    Some(format!(
        "/mnt/{}{}",
        drive.to_ascii_lowercase(),
        rest.replace('\\', "/")
    ))
}

fn windows_from_wsl(path: &str) -> Option<String> {
    let mut chars = path.strip_prefix("/mnt/")?.chars();
    let drive = chars.next().filter(char::is_ascii_alphabetic)?;
    let rest = chars.as_str();
    if !(rest.is_empty() || rest.starts_with('/')) {
        return None;
    }
    let rest = if rest.is_empty() { "\\" } else { rest };
    Some(format!(
        "{}:{}",
        drive.to_ascii_uppercase(),
        rest.replace('/', "\\")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_a_wsl_path_and_a_windows_path_in_windows_form() {
        assert_eq!(windows_path("/mnt/d/DownloadedMods"), r"D:\DownloadedMods");
        assert_eq!(windows_path(r" 'D:\DownloadedMods' "), r"D:\DownloadedMods");
    }

    #[test]
    fn turns_a_windows_path_into_a_wsl_path() {
        for (windows, wsl) in [
            (
                r"D:\Games\steamapps\common\Arma Reforger",
                "/mnt/d/Games/steamapps/common/Arma Reforger",
            ),
            (
                "C:/Users/me/Documents/My Games/ArmaReforgerWorkbench",
                "/mnt/c/Users/me/Documents/My Games/ArmaReforgerWorkbench",
            ),
            (r"E:\", "/mnt/e/"),
        ] {
            assert_eq!(wsl_from_windows(windows).as_deref(), Some(wsl));
        }
    }

    #[test]
    fn turns_a_wsl_path_into_a_windows_path() {
        for (wsl, windows) in [
            (
                "/mnt/d/Games/steamapps/common/Arma Reforger",
                r"D:\Games\steamapps\common\Arma Reforger",
            ),
            ("/mnt/c", r"C:\"),
        ] {
            assert_eq!(windows_from_wsl(wsl).as_deref(), Some(windows));
        }
    }

    #[test]
    fn keeps_a_path_that_has_no_drive() {
        for path in ["/home/me/game", "relative/game", "/mnt/data/game", "DD:\\x"] {
            assert_eq!(wsl_from_windows(path), None, "{path}");
            assert_eq!(windows_from_wsl(path), None, "{path}");
        }
    }

    #[test]
    fn removes_quotes_and_spaces_around_the_value() {
        assert_eq!(
            host_path("  \"/home/me/game\" "),
            PathBuf::from("/home/me/game")
        );
    }
}
