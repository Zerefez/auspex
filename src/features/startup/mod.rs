//! Starts the widget at sign-in, through Windows Task Scheduler.
//!
//! The widget needs administrator rights, and a task can give them without a prompt
//! each time. The task runs a copy in Program Files: only an administrator can change
//! files there, so no other program can swap it for something else.

use crate::platform::{paths, tasks};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

const TASK: &str = "zervitor";

pub fn is_enabled() -> bool {
    tasks::run(&["/Query", "/TN", TASK]).is_ok()
}

pub fn enable() -> Result<()> {
    let program = install()?;
    let plan = std::env::temp_dir().join(format!("zervitor-{}.xml", std::process::id()));
    std::fs::write(&plan, tasks::to_utf16_file(&task_plan(&program)))?;
    let result = tasks::run(&["/Create", "/F", "/TN", TASK, "/XML", &plan.to_string_lossy()]);
    let _ = std::fs::remove_file(&plan);
    result
}

/// Leaves the copy in Program Files, since this program may be running from it.
pub fn disable() -> Result<()> {
    tasks::run(&["/Delete", "/F", "/TN", TASK])
}

/// Starts at sign-in in place of another program, if this task starts that one.
pub fn replace(task: &str, program: &Path) -> Result<()> {
    if !tasks::plans().iter().any(|(name, plan)| is_for(name, plan, task, program)) {
        return Ok(());
    }
    enable()?;
    tasks::run(&["/Delete", "/F", "/TN", task])
}

fn is_for(name: &str, plan: &str, task: &str, program: &Path) -> bool {
    let command = format!("<Command>{}</Command>", escape(&program.to_string_lossy()));
    name.strip_prefix('\\') == Some(task) && plan.to_lowercase().contains(&command.to_lowercase())
}

fn install() -> Result<PathBuf> {
    let folder = paths::own_folder().ok_or(Error::other("no Program Files folder"))?;
    let target = folder.join("zervitor.exe");
    let current = std::env::current_exe()?;
    if current != target {
        std::fs::create_dir_all(&folder)?;
        std::fs::copy(current, &target)?;
    }
    Ok(target)
}

/// No time limit, since Windows otherwise ends a task after three days. The priority is the one
/// for programs that the user works with. Without it, a task comes after everything else.
fn task_plan(program: &Path) -> String {
    let variable = |name| std::env::var(name).unwrap_or_default();
    let user = escape(&format!(r"{}\{}", variable("USERDOMAIN"), variable("USERNAME")));
    let program = escape(&program.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author">
    <UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel>
  </Principal></Principals>
  <Settings>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{program}</Command></Exec></Actions>
</Task>"#
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_belongs_to_the_program_that_it_starts() {
        let program = Path::new(r"C:\Program Files\this & that\one.exe");
        let plan = task_plan(program);
        assert!(is_for(r"\one", &plan, "one", Path::new(r"c:\program files\This & That\one.exe")));
        assert!(!is_for(r"\folder\one", &plan, "one", program));
        assert!(!is_for(r"\one", &plan, "one", Path::new(r"C:\Other\one.exe")));
    }
}
