use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::NonNull;

#[link(name = "dl")]
extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlclose(library: *mut c_void) -> c_int;
}

/// A library that is only on some PCs, so it can't be linked.
pub struct Library(NonNull<c_void>);

// SAFETY: the address is only a name for the library, which any thread may use.
unsafe impl Send for Library {}

impl Library {
    /// Looks where the system keeps its libraries, as for any program.
    pub fn from_system(name: &CStr) -> Option<Self> {
        const RESOLVE_NOW: c_int = 2;
        NonNull::new(unsafe { dlopen(name.as_ptr(), RESOLVE_NOW) }).map(Library)
    }

    /// # Safety
    /// `F` must be the function's real type, and must not be used after the library.
    pub unsafe fn function<F: Copy>(&self, name: &CStr) -> Option<F> {
        let found = NonNull::new(dlsym(self.0.as_ptr(), name.as_ptr()))?;
        assert_eq!(size_of::<F>(), size_of_val(&found));
        Some(std::mem::transmute_copy(&found))
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { dlclose(self.0.as_ptr()) };
    }
}
