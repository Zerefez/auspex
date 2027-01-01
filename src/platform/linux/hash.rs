use std::io::Write;
use std::process::{Command, Stdio};

/// In lower-case hex, the way checksums are published.
pub fn sha256(data: &[u8]) -> Option<String> {
    let mut tool = Command::new("sha256sum").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
    // It reads all of this before it says anything. Dropping the other end tells it that this is all.
    let is_written = tool.stdin.take()?.write_all(data).is_ok();
    let output = tool.wait_with_output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let hash = text.split(' ').next()?;
    (is_written && output.status.success() && hash.len() == 64).then(|| hash.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_a_published_value() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc").as_deref(), Some(abc));
    }
}
