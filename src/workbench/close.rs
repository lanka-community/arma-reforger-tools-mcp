use std::time::Instant;

use tokio::process::Command;

use super::Result;
use super::error::NoClose;
use super::settings::{Settings, Starter};

const WINDOWS_TYPE: &str = r#"$ids = @(Get-Process -Name 'ArmaReforgerWorkbench*' -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
if ($ids.Count -eq 0) { 'not-running'; exit }
Add-Type @'
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class ReforgerWindows {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public class Window { public IntPtr Handle; public string Title; public bool Owned; }
  public static List<Window> Visible(int[] pids) {
    var found = new List<Window>();
    EnumWindows((h, l) => {
      uint pid;
      GetWindowThreadProcessId(h, out pid);
      if (Array.IndexOf(pids, (int)pid) < 0 || !IsWindowVisible(h)) return true;
      var title = new StringBuilder(512);
      GetWindowText(h, title, 512);
      found.Add(new Window { Handle = h, Title = title.ToString(), Owned = GetWindow(h, 4) != IntPtr.Zero });
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
'@
$windows = [ReforgerWindows]::Visible([int[]]$ids)
"#;

const CLOSE_STEPS: &str = r"$main = @($windows | Where-Object { -not $_.Owned -and $_.Title -like 'Enfusion Workbench*' })
if ($main.Count -eq 0) { 'no-window'; exit }
foreach ($window in $main) { [void][ReforgerWindows]::PostMessage($window.Handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
'asked'
";

const QUESTION_STEPS: &str = r"'running'
$windows | Where-Object { $_.Owned } | ForEach-Object { 'question ' + $_.Title }
";

const RUNNING_SCRIPT: &str = "if (Get-Process -Name 'ArmaReforgerWorkbench*' -ErrorAction \
                              SilentlyContinue) { 'running' } else { 'not-running' }";

pub(super) enum Outcome {
    NotRunning,

    Ended,

    Waiting { questions: Vec<String> },
}

#[derive(Debug, PartialEq, Eq)]
enum Request {
    NotRunning,

    Asked,

    NoMainWindow,
}

pub(super) async fn close(settings: &Settings) -> Result<Outcome> {
    match ask_to_close(&settings.starter).await? {
        Request::NotRunning => return Ok(Outcome::NotRunning),
        Request::NoMainWindow => return Err(NoClose::NoMainWindow.into()),
        Request::Asked => {}
    }
    let deadline = Instant::now() + settings.close_timeout;
    loop {
        tokio::time::sleep(settings.poll_interval).await;
        if !runs(&settings.starter).await? {
            return Ok(Outcome::Ended);
        }
        if Instant::now() >= deadline {
            return match questions(&settings.starter).await? {
                Some(questions) => Ok(Outcome::Waiting { questions }),
                None => Ok(Outcome::Ended),
            };
        }
    }
}

async fn ask_to_close(starter: &Starter) -> Result<Request> {
    match starter {
        Starter::PowerShell => {
            let output = powershell(&format!("{WINDOWS_TYPE}{CLOSE_STEPS}")).await?;
            Ok(request(&output).ok_or(NoClose::UnknownOutput { output })?)
        }
        #[cfg(test)]
        Starter::Test(windows) => Ok(windows.workbench_close.ask_to_close()),
    }
}

async fn runs(starter: &Starter) -> Result<bool> {
    match starter {
        Starter::PowerShell => {
            let output = powershell(RUNNING_SCRIPT).await?;
            match output.trim() {
                "running" => Ok(true),
                "not-running" => Ok(false),
                _ => Err(NoClose::UnknownOutput { output }.into()),
            }
        }
        #[cfg(test)]
        Starter::Test(windows) => Ok(windows.workbench_close.runs()),
    }
}

async fn questions(starter: &Starter) -> Result<Option<Vec<String>>> {
    match starter {
        Starter::PowerShell => {
            let output = powershell(&format!("{WINDOWS_TYPE}{QUESTION_STEPS}")).await?;
            Ok(question_titles(&output))
        }
        #[cfg(test)]
        Starter::Test(windows) => Ok(windows.workbench_close.questions()),
    }
}

async fn powershell(script: &str) -> Result<String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(script)
        .output()
        .await
        .map_err(|err| NoClose::PowerShellFailed { err })?;
    let text = String::from_utf8_lossy(&output.stdout).replace('\r', "");
    if output.status.success() {
        Ok(text)
    } else {
        Err(NoClose::UnknownOutput {
            output: format!("{text}{}", String::from_utf8_lossy(&output.stderr)),
        }
        .into())
    }
}

fn request(output: &str) -> Option<Request> {
    match output
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())?
    {
        "not-running" => Some(Request::NotRunning),
        "asked" => Some(Request::Asked),
        "no-window" => Some(Request::NoMainWindow),
        _ => None,
    }
}

fn question_titles(output: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = output.lines().map(str::trim).collect();
    if !lines.contains(&"running") {
        return None;
    }
    Some(
        lines
            .iter()
            .filter_map(|line| line.strip_prefix("question "))
            .map(ToOwned::to_owned)
            .collect(),
    )
}

#[cfg(test)]
pub(super) enum OnClose {
    Ends { after_polls: usize },

    Asks(Vec<String>),

    HasNoMainWindow,
}

#[cfg(test)]
pub(super) struct FakeClose {
    pub(super) running: std::sync::atomic::AtomicBool,

    pub(super) requests: std::sync::atomic::AtomicUsize,

    on_close: OnClose,

    polls: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl FakeClose {
    pub(super) fn new(running: bool, on_close: OnClose) -> Self {
        Self {
            running: std::sync::atomic::AtomicBool::new(running),
            requests: std::sync::atomic::AtomicUsize::new(0),
            on_close,
            polls: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn ask_to_close(&self) -> Request {
        use std::sync::atomic::Ordering;

        if !self.running.load(Ordering::SeqCst) {
            return Request::NotRunning;
        }
        if let OnClose::HasNoMainWindow = self.on_close {
            return Request::NoMainWindow;
        }
        self.requests.fetch_add(1, Ordering::SeqCst);
        Request::Asked
    }

    fn runs(&self) -> bool {
        use std::sync::atomic::Ordering;

        let polls = self.polls.fetch_add(1, Ordering::SeqCst) + 1;
        if let OnClose::Ends { after_polls } = self.on_close
            && polls >= after_polls
        {
            self.running.store(false, Ordering::SeqCst);
        }
        self.running.load(Ordering::SeqCst)
    }

    fn questions(&self) -> Option<Vec<String>> {
        match &self.on_close {
            OnClose::Asks(questions) => Some(questions.clone()),
            OnClose::Ends { .. } | OnClose::HasNoMainWindow => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answer_of_the_close_script() {
        let powershell_5_1_with_add_type_output = "\nasked\n";

        assert_eq!(
            request(powershell_5_1_with_add_type_output),
            Some(Request::Asked)
        );
        assert_eq!(request("not-running\n"), Some(Request::NotRunning));
        assert_eq!(request("no-window\n"), Some(Request::NoMainWindow));
        assert_eq!(request("Add-Type : error\n"), None);
    }

    #[test]
    fn reads_the_questions_of_workbench_1_9_from_the_window_list() {
        let workbench_1_9_with_two_questions =
            "running\nquestion World editor - closing\nquestion Particle editor\n";

        assert_eq!(
            question_titles(workbench_1_9_with_two_questions),
            Some(vec![
                "World editor - closing".to_owned(),
                "Particle editor".to_owned()
            ])
        );
        assert_eq!(question_titles("running\n"), Some(Vec::new()));
        assert_eq!(question_titles("not-running\n"), None);
    }
}
