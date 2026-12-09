# workbench_close closes Workbench like the X button, and Workbench asks about unsaved work

The Tool `workbench_close` is the only code that stops Workbench. It sends the normal close message (WM_CLOSE) to the main window of Workbench, the same as the X button, and waits until the process ends. It never stops Workbench by force and never saves work itself. The Workbench bridge still never starts or stops Workbench (ADR 0009).

Workbench knows each unsaved change in each editor, and the API does not. A test on Workbench 1.9 (issue #109) showed it:

- **A normal close asks.** With unsaved work in the Script Editor, the World Editor, or the Particle Editor, Workbench shows "Do you want to save changes?" with Yes, No, and Cancel, one editor at a time. Yes saved the script to disk. With no unsaved work, Workbench closed in less than 5 seconds with no question.
- **Cancel keeps Workbench open.** Cancel stops the whole close, and the unsaved work stays.
- **The main window has a fixed title.** Its title is `Enfusion Workbench - <mod>`. `Process.CloseMainWindow()` uses the last active window instead, and after the Script Editor was active, it closed only the Script Editor.

## Considered

- **Save with the API, then `Workbench.Exit(0)`.** `WBModuleDef.Save()` did not save Script Editor tabs, returned `false` also when nothing changed, and opened editors that were closed. In the World Editor with an unnamed world, it opened the modal window "Save world as", and the NET API stopped answering until a person clicked Cancel. `Workbench.Exit(0)` closed Workbench at once and lost unsaved work with no question.
- **Save with the menu action "Save All" in each open editor, then `Exit(0)`.** The API cannot see which editor is open or has changes, and `ExecuteAction` returns `true` also when it saved nothing. An unnamed world can still block Workbench with "Save world as".
- **Close only when nothing is unsaved.** The API cannot see unsaved work.

## Consequences

- When there is unsaved work, the user must answer in Workbench. The Tool waits 30 seconds. When Workbench still runs, the answer names the question windows and says that Workbench waits for the user.
- A second close message while a question is open does nothing, so a second call of the Tool is safe.
- The Tool finds Workbench by its process name and the title of its main window, through PowerShell. It works only when Workbench runs on the same Windows computer (ADR 0006).
