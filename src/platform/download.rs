//! Downloads with the `curl` that is part of Windows.

use super::paths;
use std::io::{Error, Result};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub fn to_file(address: &str, file: &Path) -> Result<()> {
    curl(&["--location", "--max-time", "300", "--output", &file.to_string_lossy(), address]).map(drop)
}

pub fn text(address: &str) -> Result<String> {
    curl(&["--location", "--max-time", "30", address])
}

/// Where the browser ends up with an address. It can be sent on several times, for example
/// after a project on GitHub got a new name.
pub fn destination(address: &str) -> Result<String> {
    curl(&["--head", "--location", "--max-time", "30", "--output", "NUL", "--write-out", "%{url_effective}", address])
}

fn curl(arguments: &[&str]) -> Result<String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    // `-q` comes first and skips the user's settings for curl. Any program can change
    // those, and this one runs as administrator.
    let always = ["-q", "--fail", "--silent", "--show-error", "--proto", "=https", "--connect-timeout", "20"];
    let program = paths::system_folder().join("curl.exe");
    let output = Command::new(program).args(always).args(arguments).creation_flags(NO_WINDOW).output()?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(Error::other(format!("The download failed. {}", String::from_utf8_lossy(&output.stderr).trim())))
}
