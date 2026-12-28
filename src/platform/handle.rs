use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};

/// Closes a Windows handle when it goes out of scope.
pub struct Handle(pub HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
