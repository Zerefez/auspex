//! What the user picked, kept in a file.

use super::autostart::{Entry, Place};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

/// A program to pause whenever nobody uses it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
    pub key: String,
    /// The names of its files, to see whether it runs without looking at every process.
    pub files: Vec<String>,
}

/// A program that the user closed, to stay closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Closed {
    pub key: String,
    pub name: String,
    /// What to open to start it again.
    pub start: String,
    /// What does not start it any more, as it was before.
    pub switched_off: Vec<Entry>,
}

impl Closed {
    /// Switches on again whatever was switched off for it.
    pub fn start_again(&self) {
        // One that is gone was removed with its program, or by the user.
        self.switched_off.iter().for_each(|entry| drop(entry.switch_on()));
    }
}

#[derive(Debug, Default)]
pub struct Book {
    file: Option<PathBuf>,
    pub marked: Vec<Marked>,
    pub closed: Vec<Closed>,
}

impl Book {
    /// Anything missing or unreadable is left out.
    pub fn open(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| fs::read_to_string(file).ok()).unwrap_or_default();
        Book { file, ..Self::parse(&text) }
    }

    /// The old file stays until the new one is complete.
    pub fn save(&self) -> std::io::Result<()> {
        let file = self.file.as_ref().ok_or(std::io::ErrorKind::NotFound)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = file.with_extension("new");
        let mut complete = File::create(&new)?;
        complete.write_all(self.to_text().as_bytes())?;
        // Windows writes it to the disk later, and a power cut would leave nothing.
        complete.sync_all()?;
        drop(complete);
        fs::rename(new, file)
    }

    /// What it is about: the programs in here are always listed on their own.
    pub fn keys(&self) -> Vec<&str> {
        let marked = self.marked.iter().map(|marked| marked.key.as_str());
        marked.chain(self.closed.iter().map(|closed| closed.key.as_str())).collect()
    }

    pub fn is_marked(&self, key: &str) -> bool {
        self.marked.iter().any(|marked| marked.key == key)
    }

    pub fn mark(&mut self, marked: Marked) {
        self.unmark(&marked.key);
        self.marked.push(marked);
    }

    pub fn unmark(&mut self, key: &str) {
        self.marked.retain(|marked| marked.key != key);
    }

    pub fn closed(&self, key: &str) -> Option<&Closed> {
        self.closed.iter().find(|closed| closed.key == key)
    }

    /// What was switched off the last time is still off, and only the old record knows how it
    /// was before.
    pub fn close(&mut self, mut closed: Closed) {
        if let Some(before) = self.forget(&closed.key) {
            let is_new = |entry: &Entry| before.switched_off.iter().all(|old| !old.is_same(entry));
            closed.switched_off.retain(is_new);
            closed.switched_off.splice(0..0, before.switched_off);
        }
        self.closed.push(closed);
    }

    pub fn forget(&mut self, key: &str) -> Option<Closed> {
        let place = self.closed.iter().position(|closed| closed.key == key)?;
        Some(self.closed.remove(place))
    }

    /// One thing on each line, with tabs in between, which no path can contain. An entry
    /// belongs to the closed program above it.
    fn parse(text: &str) -> Self {
        let mut book = Book::default();
        for line in text.lines() {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["pause", key, ref files @ ..] => {
                    let files = files.iter().filter(|file| !file.is_empty()).map(|file| file.to_string()).collect();
                    book.mark(Marked { key: key.into(), files });
                }
                ["closed", key, name, start] => {
                    let (key, name, start) = (key.into(), name.into(), start.into());
                    book.close(Closed { key, name, start, switched_off: Vec::new() });
                }
                ["off", place, name, note] => {
                    let place = Place::ALL.into_iter().find(|known| known.name() == place);
                    let entry = place.zip(from_hex(note)).map(|(place, note)| Entry { place, name: name.into(), note });
                    if let Some((closed, entry)) = book.closed.last_mut().zip(entry) {
                        closed.switched_off.push(entry);
                    }
                }
                _ => {}
            }
        }
        book
    }

    fn to_text(&self) -> String {
        let mut lines = Vec::new();
        for Marked { key, files } in &self.marked {
            lines.push(format!("pause\t{key}\t{}\n", files.join("\t")));
        }
        for Closed { key, name, start, switched_off } in &self.closed {
            lines.push(format!("closed\t{key}\t{name}\t{start}\n"));
            for Entry { place, name, note } in switched_off {
                lines.push(format!("off\t{}\t{name}\t{}\n", place.name(), to_hex(note)));
            }
        }
        lines.concat()
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let pairs = (0..text.len()).step_by(2).map(|at| text.get(at..at + 2));
    pairs.map(|pair| u8::from_str_radix(pair?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Place = Place::ALL[0];
    const OTHER: Place = Place::ALL[1];

    fn entry(place: Place, name: &str, note: &[u8]) -> Entry {
        Entry { place, name: name.into(), note: note.into() }
    }

    fn closed(key: &str, switched_off: Vec<Entry>) -> Closed {
        Closed { key: key.into(), name: "Some Name".into(), start: r"C:\Apps\Start.exe".into(), switched_off }
    }

    #[test]
    fn everything_comes_back_from_the_file() {
        let mut book = Book::default();
        book.mark(Marked { key: r"c:\one.exe".into(), files: vec!["one.exe".into(), "two.exe".into()] });
        book.mark(Marked { key: r"c:\new.exe".into(), files: Vec::new() });
        let entries = Place::ALL.map(|place| entry(place, r"\Any Name", &[2, 0, 255]));
        book.close(closed("a", entries.into()));
        book.close(closed("b", vec![entry(OTHER, "No note", &[])]));
        book.close(closed("c", Vec::new()));
        let again = Book::parse(&book.to_text());
        assert_eq!((again.marked, again.closed), (book.marked, book.closed));
    }

    #[test]
    fn nonsense_is_left_out() {
        let text = "hello\n\npause\noff\tstore\tToo early\t\nclosed\ta\tA\tstart\n\
                    off\tnowhere\tX\t\noff\tstore\tY\tzz\noff\tstore\tZ\t0\noff\tstore\tGood\t\n";
        let book = Book::parse(&text.replace("store", ONE.name()));
        assert!(book.marked.is_empty());
        assert_eq!(book.closed.len(), 1);
        assert_eq!(book.closed[0].switched_off, [entry(ONE, "Good", &[])]);
    }

    #[test]
    fn closing_twice_keeps_how_it_was_at_first() {
        let mut book = Book::default();
        book.close(closed("a", vec![entry(ONE, "A", &[2])]));
        // It came back and was switched on again, by itself or by the user.
        let again = vec![entry(ONE, "A", &[6]), entry(OTHER, "A", &[])];
        book.close(closed("a", again));
        assert_eq!(book.closed.len(), 1);
        assert_eq!(book.closed[0].switched_off, [entry(ONE, "A", &[2]), entry(OTHER, "A", &[])]);
        assert!(book.forget("a").is_some() && book.forget("a").is_none());
    }

    #[test]
    fn the_file_is_replaced_as_a_whole() {
        let folder = std::env::temp_dir().join(format!("zervitor-book-{}", std::process::id()));
        let file = folder.join("inside").join("programs.txt");
        let mut book = Book::open(Some(file.clone()));
        assert!(book.keys().is_empty());
        for key in ["a", "b"] {
            book.mark(Marked { key: key.into(), files: Vec::new() });
            book.save().unwrap();
        }
        assert_eq!(Book::open(Some(file.clone())).keys(), ["a", "b"]);
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
        assert!(Book::default().save().is_err());
    }
}
