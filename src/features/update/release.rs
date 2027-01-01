//! Every release on GitHub has the program and a list of checksums.

use super::Version;
use crate::platform::{download, hash};
use std::io::{Error, Result};
use std::path::Path;

const RELEASES: &str = "https://github.com/Zerefez/zervitor/releases";

/// The newest version there is. GitHub redirects "latest" to the page of that version.
pub fn latest() -> Result<Version> {
    let page = download::destination(&format!("{RELEASES}/latest"))?;
    let tag = page.rsplit_once("/tag/v").map(|(_, version)| version.trim());
    tag.and_then(Version::parse).ok_or(Error::other("GitHub did not name a version."))
}

/// Downloads the program that has this name in the release, and checks it.
pub fn fetch(version: Version, name: &str, file: &Path) -> Result<()> {
    let release = format!("{RELEASES}/download/v{version}");
    let checksums = download::text(&format!("{release}/SHA256SUMS.txt"))?;
    let expected = checksum_of(name, &checksums).ok_or(Error::other("This version has no checksum."))?;
    download::to_file(&format!("{release}/{name}"), file)?;
    if hash::sha256(&std::fs::read(file)?).as_deref() == Some(expected) {
        return Ok(());
    }
    Err(Error::other("The download is not the expected file, so it was not used."))
}

/// Finds a file in the output of `sha256sum`.
fn checksum_of<'a>(name: &str, checksums: &'a str) -> Option<&'a str> {
    let lines = checksums.lines().filter_map(|line| line.split_once(' '));
    lines.into_iter().find(|(_, file)| file.trim_start_matches([' ', '*']) == name).map(|(checksum, _)| checksum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_checksum() {
        let list = "dd44  zervitor-arm64.exe\naa11  zervitor.exe\nbb22  sensor_test.exe\ncc33 *other.exe\n";
        assert_eq!(checksum_of("zervitor.exe", list), Some("aa11"));
        assert_eq!(checksum_of("zervitor-arm64.exe", list), Some("dd44"));
        assert_eq!(checksum_of("sensor_test.exe", list), Some("bb22"));
        assert_eq!(checksum_of("other.exe", list), Some("cc33"));
        assert_eq!(checksum_of("test.exe", list), None);
        assert_eq!(checksum_of("zervitor.exe", "Not Found"), None);
    }
}
