//! Windows Task Scheduler, which starts programs at sign-in or at a given time.

use super::paths;
use std::io::{Error, Result};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// Lets the tool of Windows do the work.
pub fn run(arguments: &[&str]) -> Result<()> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let tool = paths::system_folder().join("schtasks.exe");
    let output = Command::new(tool).args(arguments).creation_flags(NO_WINDOW).output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()))
}

/// The name and the plan of each task that did not come with Windows. The plan is in XML.
pub fn plans() -> Vec<(String, String)> {
    let mut plans = Vec::new();
    add_plans(&paths::system_folder().join("Tasks"), "", &mut plans);
    plans
}

/// `name` is that of the folder. Only an administrator gets to see what is inside.
fn add_plans(folder: &Path, name: &str, plans: &mut Vec<(String, String)>) {
    const OF_WINDOWS: &str = r"\Microsoft";
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = format!(r"{name}\{}", entry.file_name().to_string_lossy());
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && name != OF_WINDOWS {
            add_plans(&entry.path(), &name, plans);
        } else if !is_folder {
            plans.extend(std::fs::read(entry.path()).ok().map(|bytes| (name, from_utf16_file(&bytes))));
        }
    }
}

/// Task Scheduler writes and reads its plans as UTF-16 with a byte order mark.
const BYTE_ORDER_MARK: u16 = 0xFEFF;

pub fn to_utf16_file(text: &str) -> Vec<u8> {
    std::iter::once(BYTE_ORDER_MARK).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect()
}

fn from_utf16_file(bytes: &[u8]) -> String {
    let units = bytes.as_chunks().0.iter().copied().map(u16::from_le_bytes);
    let units: Vec<_> = units.skip_while(|&unit| unit == BYTE_ORDER_MARK).collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_survives_the_way_to_a_file() {
        let plan = "<Command>C:\\Größe\\日本.exe</Command>";
        let file = to_utf16_file(plan);
        assert_eq!(file[..4], [0xFF, 0xFE, b'<', 0]);
        assert_eq!(from_utf16_file(&file), plan);
    }
}
