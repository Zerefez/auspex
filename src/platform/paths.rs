use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramFiles, FOLDERID_Startup,
    SHGetKnownFolderPath,
};

pub fn system_folder() -> PathBuf {
    let mut buffer = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    OsString::from_wide(&buffer[..length.min(buffer.len())]).into()
}

pub fn program_files() -> Option<PathBuf> {
    known_folder(&FOLDERID_ProgramFiles)
}

/// Only an administrator can change files here, so no other program can swap them.
pub fn own_folder() -> Option<PathBuf> {
    program_files().map(|folder| folder.join("zervitor"))
}

pub fn local_app_data() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

/// The name of the user's own folder, which no other user of this PC has.
pub fn user() -> Option<String> {
    Some(known_folder(&FOLDERID_Profile)?.file_name()?.to_string_lossy().into_owned())
}

/// What is in here starts when this user signs in.
pub fn startup() -> Option<PathBuf> {
    known_folder(&FOLDERID_Startup)
}

/// What is in here starts whoever signs in.
pub fn common_startup() -> Option<PathBuf> {
    known_folder(&FOLDERID_CommonStartup)
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut text = null_mut();
    let result = unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut text) };
    let path = (result == 0).then(|| unsafe {
        let length = (0..).take_while(|&i| *text.add(i) != 0).count();
        OsString::from_wide(std::slice::from_raw_parts(text, length)).into()
    });
    unsafe { CoTaskMemFree(text.cast()) };
    path
}
