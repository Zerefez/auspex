//! What a program file says about itself.

use super::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    /// Often the program's name.
    pub description: String,
    pub maker: String,
}

/// Empty where the file says nothing.
pub fn read(path: &str) -> FileInfo {
    let path = wide(path);
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), null_mut()) };
    let mut data = vec![0u8; size as usize];
    if size == 0 || unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return FileInfo::default();
    }
    // The texts are filed under a language, and only the file knows under which.
    let Some(&[language, letters]) = value::<[u16; 2]>(&data, r"\VarFileInfo\Translation").and_then(<[_]>::first)
    else {
        return FileInfo::default();
    };
    let text = |name| {
        let letters = value::<u16>(&data, &format!(r"\StringFileInfo\{language:04x}{letters:04x}\{name}"));
        let letters = letters.unwrap_or_default();
        let end = letters.iter().position(|&letter| letter == 0).unwrap_or(letters.len());
        String::from_utf16_lossy(&letters[..end]).trim().to_string()
    };
    FileInfo { description: text("FileDescription"), maker: text("CompanyName") }
}

/// A part of the data. Windows counts texts in letters, and everything else in bytes.
fn value<'a, T>(data: &'a [u8], name: &str) -> Option<&'a [T]> {
    let (mut start, mut length) = (null_mut(), 0u32);
    let found = unsafe { VerQueryValueW(data.as_ptr().cast(), wide(name).as_ptr(), &mut start, &mut length) } != 0;
    let count = if size_of::<T>() == size_of::<u16>() { length as usize } else { length as usize / size_of::<T>() };
    let start = start as *const T;
    (found && !start.is_null() && count > 0).then(|| unsafe { std::slice::from_raw_parts(start, count) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_file_of_windows() {
        let file = crate::platform::paths::system_folder().join("cmd.exe");
        assert_eq!(read(file.to_str().unwrap()).maker, "Microsoft Corporation");
    }

    #[test]
    fn a_missing_file_says_nothing() {
        assert_eq!(read(r"C:\no such folder\none.exe"), FileInfo::default());
    }
}
