//! Starts the widget at sign-in, through Windows Task Scheduler.
//!
//! The widget needs administrator rights, and a task can give them without a prompt
//! each time. The task runs a copy in Program Files: only an administrator can change
//! files there, so no other program can swap it for something else.

use crate::platform::{paths, wide};
use std::io::{Error, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const TASK: &str = "edge-monitor";

pub fn is_enabled() -> bool {
    schtasks(&["/Query", "/TN", TASK]).is_ok()
}

pub fn enable() -> Result<()> {
    let program = install()?;
    let plan = std::env::temp_dir().join(format!("edge-monitor-{}.xml", std::process::id()));
    std::fs::write(&plan, utf16_file(&task_plan(&program)))?;
    let result = schtasks(&["/Create", "/F", "/TN", TASK, "/XML", &plan.to_string_lossy()]);
    let _ = std::fs::remove_file(&plan);
    result
}

/// Leaves the copy in Program Files, since this program may be running from it.
pub fn disable() -> Result<()> {
    schtasks(&["/Delete", "/F", "/TN", TASK])
}

fn install() -> Result<PathBuf> {
    let folder = paths::program_files().ok_or(Error::other("no Program Files folder"))?.join("edge-monitor");
    let target = folder.join("edge-monitor.exe");
    let current = std::env::current_exe()?;
    if current != target {
        std::fs::create_dir_all(&folder)?;
        std::fs::copy(current, &target)?;
    }
    Ok(target)
}

fn schtasks(arguments: &[&str]) -> Result<()> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let tool = paths::system_folder().join("schtasks.exe");
    let output = Command::new(tool).args(arguments).creation_flags(NO_WINDOW).output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()))
}

/// No time limit, since Windows otherwise ends a task after three days.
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
  </Settings>
  <Actions Context="Author"><Exec><Command>{program}</Command></Exec></Actions>
</Task>"#
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Task Scheduler only reads its own format as UTF-16 with a byte order mark.
fn utf16_file(text: &str) -> Vec<u8> {
    const BYTE_ORDER_MARK: u16 = 0xFEFF;
    let letters = wide(text);
    let letters = &letters[..letters.len() - 1];
    std::iter::once(&BYTE_ORDER_MARK).chain(letters).flat_map(|unit| unit.to_le_bytes()).collect()
}
