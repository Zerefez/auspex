use super::{paths, wide};
use std::ffi::CStr;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// A library that is only on some PCs, so it can't be linked.
pub struct Library(HMODULE);

impl Library {
    /// Only from the system folder, so a stray copy beside the program is never loaded.
    pub fn from_system(name: &str) -> Option<Self> {
        let path = wide(paths::system_folder().join(name).to_str()?);
        let library = unsafe { LoadLibraryW(path.as_ptr()) };
        (!library.is_null()).then(|| Library(library))
    }

    /// # Safety
    /// `F` must be the function's real type, and must not be used after the library.
    pub unsafe fn function<F: Copy>(&self, name: &CStr) -> Option<F> {
        let found = GetProcAddress(self.0, name.to_bytes_with_nul().as_ptr())?;
        assert_eq!(size_of::<F>(), size_of_val(&found));
        Some(std::mem::transmute_copy(&found))
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}
