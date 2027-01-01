//! Downloads with `curl` or `wget`. Every usual Linux has at least one of them.

use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::process::{Command, Output};

pub fn to_file(address: &str, file: &Path) -> Result<()> {
    let file = file.to_string_lossy();
    run(
        &["--location", "--max-time", "300", "--output", &file, address],
        &["--quiet", "--output-document", &file, address],
    )
    .map(drop)
}

pub fn text(address: &str) -> Result<String> {
    let output = run(&["--location", "--max-time", "30", address], &["--quiet", "--output-document", "-", address])?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Where the browser ends up with an address. It can be sent on several times, for example
/// after a project on GitHub got a new name.
pub fn destination(address: &str) -> Result<String> {
    let output = run(
        &[
            "--head",
            "--location",
            "--max-time",
            "30",
            "--output",
            "/dev/null",
            "--write-out",
            "%{url_effective}",
            address,
        ],
        &["--spider", "--server-response", address],
    )?;
    let place = String::from_utf8_lossy(&output.stdout);
    if !place.is_empty() {
        return Ok(place.into_owned());
    }
    // Wget only tells where it was sent, among everything else.
    let log = String::from_utf8_lossy(&output.stderr);
    Ok(last_place(&log).unwrap_or(address).into())
}

fn last_place(log: &str) -> Option<&str> {
    let mut places = log.lines().filter_map(|line| line.trim().strip_prefix("Location: "));
    places.next_back()?.split(' ').next()
}

fn run(for_curl: &[&str], for_wget: &[&str]) -> Result<Output> {
    // `-q` comes first and skips the user's settings for curl.
    let curl = ["-q", "--fail", "--silent", "--show-error", "--proto", "=https", "--connect-timeout", "20"];
    let wget = ["--no-config", "--tries=1", "--timeout=30"];
    let output = match Command::new("curl").args(curl).args(for_curl).output() {
        // In English, whatever the user speaks.
        Err(why) if why.kind() == ErrorKind::NotFound => {
            Command::new("wget").env("LC_ALL", "C").args(wget).args(for_wget).output()
        }
        result => result,
    };
    let output = output.map_err(|why| match why.kind() {
        ErrorKind::NotFound => Error::other("This needs curl or wget, and neither is installed."),
        _ => why,
    })?;
    if output.status.success() {
        return Ok(output);
    }
    let why = String::from_utf8_lossy(&output.stderr);
    Err(Error::other(format!("The download failed. {}", why.lines().last().unwrap_or_default().trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wget_says_where_it_was_sent() {
        let log = "  HTTP/1.1 301 Moved Permanently\n  Location: https://a.org/new/latest\nLocation: https://a.org/new/latest [following]\n  \
                   HTTP/1.1 302 Found\n  Location: https://a.org/new/tag/v1.2.3\nLocation: https://a.org/new/tag/v1.2.3 [following]\n  HTTP/1.1 200 OK\n";
        assert_eq!(last_place(log), Some("https://a.org/new/tag/v1.2.3"));
        assert_eq!(last_place("  HTTP/1.1 200 OK"), None);
    }
}
