//! Some of Windows can only be reached through COM objects. Such an object starts with a
//! pointer to a table of functions, in the order that Microsoft documents.

use std::ffi::c_void;
use std::ptr::{null, null_mut, NonNull};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};

pub type This = *mut c_void;
pub type Out = *mut *mut c_void;
/// The place of a function that is not used here.
pub type Skipped = usize;

/// Every table starts like this.
#[repr(C)]
pub struct Base {
    query: unsafe extern "system" fn(This, *const GUID, Out) -> HRESULT,
    add_reference: Skipped,
    release: unsafe extern "system" fn(This) -> u32,
}

/// Lets a thread use COM for as long as it runs.
pub fn use_on_this_thread() {
    unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
}

/// Lets a thread use the older objects of File Explorer, until this is dropped.
pub struct Apartment {
    /// Not on a thread that already uses the others, which must go on as it was.
    is_new: bool,
}

impl Apartment {
    pub fn enter() -> Self {
        Apartment { is_new: unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0 }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.is_new {
            unsafe { CoUninitialize() };
        }
    }
}

/// An object with the table `T`, let go of when it is dropped.
pub struct Object<T>(NonNull<*const T>);

impl<T> Object<T> {
    /// # Safety
    /// `T` must be the table that `interface` stands for, and start with `Base`.
    pub unsafe fn create(class: &GUID, interface: &GUID) -> Option<Self> {
        Self::from(|out| CoCreateInstance(class, null_mut(), CLSCTX_ALL, interface, out))
    }

    /// # Safety
    /// What `hand_out` gives must have the table `T`, which must start with `Base`.
    pub unsafe fn from(hand_out: impl FnOnce(Out) -> HRESULT) -> Option<Self> {
        let mut object = null_mut();
        let result = hand_out(&mut object);
        NonNull::new(object.cast()).filter(|_| result >= 0).map(Object)
    }

    /// The same object with other functions.
    ///
    /// # Safety
    /// `U` must be the table that `interface` stands for, and start with `Base`.
    pub unsafe fn query<U>(&self, interface: &GUID) -> Option<Object<U>> {
        Object::from(|out| (self.base().query)(self.this(), interface, out))
    }

    pub fn this(&self) -> This {
        self.0.as_ptr().cast()
    }

    pub fn table(&self) -> &T {
        unsafe { &**self.0.as_ptr() }
    }

    fn base(&self) -> &Base {
        unsafe { &*(self.table() as *const T).cast() }
    }
}

impl<T> Drop for Object<T> {
    fn drop(&mut self) {
        unsafe { (self.base().release)(self.this()) };
    }
}
