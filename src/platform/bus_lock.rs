use super::{wide, Handle};
use std::ptr::null;
use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::*;

/// The system-wide locks that HWiNFO, FanControl and others also use. Without them,
/// two tools can disturb each other's readings.
pub struct BusLock(Handle);

pub struct BusGuard<'a>(&'a BusLock);

impl BusLock {
    pub fn pci() -> Option<Self> {
        Self::open(r"Global\Access_PCI")
    }

    pub fn isa() -> Option<Self> {
        Self::open(r"Global\Access_ISABUS.HTP.Method")
    }

    pub fn open(name: &str) -> Option<Self> {
        let name = wide(name);
        let mut handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // Another tool made it with narrower rights, so ask only for what is needed.
            handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
        }
        (!handle.is_null()).then_some(BusLock(Handle(handle)))
    }

    /// `None` means another tool held it too long, and this sample should be skipped.
    pub fn take(&self) -> Option<BusGuard<'_>> {
        const PATIENCE_MS: u32 = 200;
        let result = unsafe { WaitForSingleObject(self.0 .0, PATIENCE_MS) };
        (result == WAIT_OBJECT_0 || result == WAIT_ABANDONED).then_some(BusGuard(self))
    }
}

impl Drop for BusGuard<'_> {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0 .0 .0) };
    }
}
