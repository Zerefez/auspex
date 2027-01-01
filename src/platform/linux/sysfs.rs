//! The files in which the kernel says what it knows, one fact in each.

use std::path::{Path, PathBuf};

pub fn text(file: impl AsRef<Path>) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.trim().into()).filter(|text: &String| !text.is_empty())
}

pub fn number(file: impl AsRef<Path>) -> Option<f64> {
    text(file)?.parse().ok()
}

/// A number such as "0x10de".
pub fn hex(file: impl AsRef<Path>) -> Option<u32> {
    u32::from_str_radix(text(file)?.trim_start_matches("0x"), 16).ok()
}

/// What is in a folder, by name. The order on the disk is a different one on each PC.
pub fn folder(path: impl AsRef<Path>) -> Vec<(String, PathBuf)> {
    let entries = std::fs::read_dir(path).into_iter().flatten().flatten();
    let mut entries: Vec<_> =
        entries.map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path())).collect();
    entries.sort();
    entries
}

/// A folder with such files, to test with the values of other PCs.
#[cfg(test)]
pub struct Sample(PathBuf);

#[cfg(test)]
impl Sample {
    pub fn new(files: &[(&str, &str)]) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let name = format!("zervitor-test-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let sample = Sample(std::env::temp_dir().join(name));
        files.iter().for_each(|(name, text)| sample.write(name, text));
        sample
    }

    pub fn write(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        std::fs::create_dir_all(file.parent().expect("it is in the folder")).expect("the folder can be made");
        std::fs::write(file, format!("{text}\n")).expect("the file can be written");
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl Drop for Sample {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
