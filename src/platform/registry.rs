use super::wide;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

/// A text value from HKEY_LOCAL_MACHINE.
pub fn text(key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buffer = [0u16; 256];
    let mut bytes = size_of_val(&buffer) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    let end = buffer.iter().position(|&c| c == 0)?;
    (result == 0).then(|| String::from_utf16_lossy(&buffer[..end]).trim().to_string())
}

pub fn board_name() -> String {
    text(r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardProduct").unwrap_or_default()
}
