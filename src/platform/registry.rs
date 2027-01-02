//! The registry, where Windows and many programs keep their settings.

use super::wide;
use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS, WIN32_ERROR};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_ROUTINE_FLAGS, REG_VALUE_TYPE, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

/// A text value for the whole PC.
pub fn text(key: &str, name: &str) -> Option<String> {
    Key::open(Root::Pc, key)?.text(name)
}

pub fn board_name() -> String {
    of_firmware("BaseBoardProduct")
}

pub fn pc_maker() -> String {
    of_firmware("SystemManufacturer")
}

fn of_firmware(name: &str) -> String {
    text(r"HARDWARE\DESCRIPTION\System\BIOS", name).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// For whoever is signed in.
    User,
    /// For everyone who uses the PC.
    Pc,
}

/// Holds values and other keys, like a folder.
pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn check(result: WIN32_ERROR) -> Result<()> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(Error::from_raw_os_error(result as i32))
    }
}

impl Root {
    fn key(self) -> HKEY {
        match self {
            Root::User => HKEY_CURRENT_USER,
            Root::Pc => HKEY_LOCAL_MACHINE,
        }
    }
}

impl Key {
    /// Only for reading. `None` if there is no such key.
    pub fn open(root: Root, path: &str) -> Option<Self> {
        let mut key = null_mut();
        let result = unsafe { RegOpenKeyExW(root.key(), wide(path).as_ptr(), 0, KEY_READ, &mut key) };
        (result == ERROR_SUCCESS).then_some(Key(key))
    }

    /// Makes the key if there is none.
    pub fn open_to_change(root: Root, path: &str) -> Result<Self> {
        const RIGHTS: u32 = KEY_READ | KEY_SET_VALUE;
        const STAYS: u32 = REG_OPTION_NON_VOLATILE;
        let (path, mut key) = (wide(path), null_mut());
        let kind = null_mut();
        check(unsafe {
            RegCreateKeyExW(root.key(), path.as_ptr(), 0, kind, STAYS, RIGHTS, null(), &mut key, null_mut())
        })?;
        Ok(Key(key))
    }

    /// The names of the keys inside.
    pub fn keys(&self) -> Vec<String> {
        names(|i, name, length| unsafe {
            RegEnumKeyExW(self.0, i, name, length, null(), null_mut(), null_mut(), null_mut())
        })
    }

    /// The names of the values.
    pub fn values(&self) -> Vec<String> {
        names(|i, name, length| unsafe {
            RegEnumValueW(self.0, i, name, length, null(), null_mut(), null_mut(), null_mut())
        })
    }

    /// With the likes of "%windir%" filled in.
    pub fn text(&self, name: &str) -> Option<String> {
        let data = self.value(name, RRF_RT_REG_SZ)?;
        let letters = data.as_chunks().0.iter().copied().map(u16::from_le_bytes);
        let letters: Vec<_> = letters.take_while(|&letter| letter != 0).collect();
        Some(String::from_utf16_lossy(&letters).trim().to_string())
    }

    pub fn number(&self, name: &str) -> Option<u32> {
        let data = self.value(name, RRF_RT_REG_DWORD)?;
        Some(u32::from_le_bytes(data.try_into().ok()?))
    }

    pub fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        self.value(name, RRF_RT_REG_BINARY)
    }

    fn value(&self, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let name = wide(name);
        let mut data = vec![0u8; 512];
        loop {
            let mut length = data.len() as u32;
            let start = data.as_mut_ptr().cast();
            match unsafe { RegGetValueW(self.0, null(), name.as_ptr(), kind, null_mut(), start, &mut length) } {
                ERROR_SUCCESS => {
                    data.truncate(length as usize);
                    return Some(data);
                }
                ERROR_MORE_DATA => data = vec![0; data.len() * 4],
                _ => return None,
            }
        }
    }

    pub fn set_number(&self, name: &str, number: u32) -> Result<()> {
        self.set(name, REG_DWORD, &number.to_le_bytes())
    }

    pub fn set_bytes(&self, name: &str, bytes: &[u8]) -> Result<()> {
        self.set(name, REG_BINARY, bytes)
    }

    fn set(&self, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<()> {
        let length = data.len() as u32;
        check(unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, kind, data.as_ptr(), length) })
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        check(unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()) })
    }
}

/// `get` writes the name with a number to a place with room for so many letters.
fn names(get: impl Fn(u32, *mut u16, *mut u32) -> WIN32_ERROR) -> Vec<String> {
    /// Windows does not allow more.
    const LONGEST: usize = 16_384;
    let mut letters = vec![0u16; LONGEST];
    let mut names = Vec::new();
    loop {
        let mut length = LONGEST as u32;
        if get(names.len() as u32, letters.as_mut_ptr(), &mut length) != ERROR_SUCCESS {
            return names;
        }
        names.push(String::from_utf16_lossy(&letters[..length as usize]));
    }
}

/// A key to try things with, gone again when it is dropped.
#[cfg(test)]
pub struct TestKey {
    pub path: String,
    pub key: Key,
}

#[cfg(test)]
impl TestKey {
    /// The name keeps tests apart that run at the same time.
    pub fn new(name: &str) -> Self {
        let path = format!(r"Software\zervitor-test-{name}-{}", std::process::id());
        assert!(Key::open(Root::User, &path).is_none());
        TestKey { key: Key::open_to_change(Root::User, &path).unwrap(), path }
    }
}

#[cfg(test)]
impl Drop for TestKey {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Registry::RegDeleteKeyW;
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&self.path).as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_as_they_were() {
        let test = TestKey::new("values");
        let (key, path) = (&test.key, test.path.clone());
        let long = vec![7u8; 3000];
        key.set_bytes("Bytes", &long).unwrap();
        key.set_bytes("Empty", &[]).unwrap();
        key.set_number("Number", 0xDEAD_BEEF).unwrap();
        let again = Key::open(Root::User, &path).unwrap();
        assert_eq!(again.values(), ["Bytes", "Empty", "Number"]);
        assert_eq!((again.bytes("Bytes"), again.bytes("Empty")), (Some(long), Some(Vec::new())));
        // A value of another kind is not what was asked for.
        assert_eq!((again.number("Number"), again.number("Bytes")), (Some(0xDEAD_BEEF), None));
        key.remove("Number").unwrap();
        assert_eq!(again.number("Number"), None);
        assert!(Key::open(Root::User, "Software").unwrap().keys().iter().any(|name| path.ends_with(name)));
        drop(again);
        drop(test);
        assert!(Key::open(Root::User, &path).is_none());
    }

    #[test]
    fn reads_what_windows_says_about_itself() {
        let windows = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(text(windows, "ProductName").is_some_and(|name| name.starts_with("Windows")));
        assert_eq!(text(windows, "No such value"), None);
    }
}
