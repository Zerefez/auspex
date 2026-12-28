//! Shortcuts: small files that stand for a program somewhere else.

use super::com::{Apartment, Base, Object, Skipped, This};
use super::wide;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows_sys::Win32::System::Com::STGM_READ;
use windows_sys::Win32::UI::Shell::ShellLink;

const LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
#[repr(C)]
struct Link {
    base: Base,
    path: unsafe extern "system" fn(This, *mut u16, i32, *mut WIN32_FIND_DATAW, u32) -> HRESULT,
    skipped: [Skipped; 6],
    arguments: unsafe extern "system" fn(This, *mut u16, i32) -> HRESULT,
}

const FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
#[repr(C)]
struct File {
    base: Base,
    skipped: [Skipped; 2],
    load: unsafe extern "system" fn(This, *const u16, u32) -> HRESULT,
}

/// What it starts: the path of a file, and the arguments. `None` if that is not a file, or if
/// the shortcut can't be read.
pub fn target(shortcut: &Path) -> Option<(String, String)> {
    let shortcut = wide(shortcut.to_str()?);
    let _apartment = Apartment::enter();
    let link = unsafe { Object::<Link>::create(&ShellLink, &LINK) }?;
    let file = unsafe { link.query::<File>(&FILE) }?;
    if unsafe { (file.table().load)(file.this(), shortcut.as_ptr(), STGM_READ) } < 0 {
        return None;
    }
    let path = text(|start, length| unsafe { (link.table().path)(link.this(), start, length, null_mut(), 0) });
    let arguments = text(|start, length| unsafe { (link.table().arguments)(link.this(), start, length) });
    (!path.is_empty()).then_some((path, arguments))
}

fn text(read: impl FnOnce(*mut u16, i32) -> HRESULT) -> String {
    let mut letters = [0u16; 1024];
    let result = read(letters.as_mut_ptr(), letters.len() as i32);
    let end = letters.iter().position(|&letter| letter == 0 || result < 0).unwrap_or(letters.len());
    String::from_utf16_lossy(&letters[..end])
}
