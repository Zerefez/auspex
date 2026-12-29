use super::{wide, Handle, Machine};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;

const LOAD_MODULE: u32 = 0x821;
const CALL_FUNCTION: u32 = 0x841;

/// A signed sensor module, loaded into the PawnIO driver through its own handle.
pub struct PawnIo(Handle);

impl PawnIo {
    /// Whether it could bring sensors to this PC. It has no 32-bit version, and its sensor
    /// modules refuse to work on ARM.
    pub fn is_possible() -> bool {
        Machine::OF_PROGRAM == Machine::X64 && Machine::of_windows() == Machine::X64
    }

    /// Whether the driver is there, even if this program may not use it.
    pub fn is_installed() -> bool {
        !matches!(open_device(), Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND))
    }

    pub fn load(module: &[u8]) -> Result<Self, String> {
        let pawn = PawnIo(open_driver()?);
        pawn.control(LOAD_MODULE, module, &mut [])
            .map_err(|code| format!("PawnIO refused the sensor module (Windows error {code})"))?;
        Ok(pawn)
    }

    /// Calls a module function that returns nothing.
    pub fn run(&self, function: &str, arguments: &[u64]) -> Option<()> {
        self.control(CALL_FUNCTION, &request(function, arguments), &mut []).ok().map(|_| ())
    }

    /// Calls a module function that returns one value.
    pub fn get(&self, function: &str, arguments: &[u64]) -> Option<u64> {
        let mut out = [0u64; 1];
        let count = self.control(CALL_FUNCTION, &request(function, arguments), &mut out).ok()?;
        (count == 1).then_some(out[0])
    }

    /// Returns how many values came back, or the Windows error code.
    fn control(&self, action: u32, input: &[u8], output: &mut [u64]) -> Result<usize, u32> {
        const DEVICE_TYPE: u32 = 41394 << 16;
        let mut bytes = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                self.0 .0,
                DEVICE_TYPE | (action << 2),
                input.as_ptr().cast(),
                input.len() as u32,
                output.as_mut_ptr().cast(),
                size_of_val(output) as u32,
                &mut bytes,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(unsafe { GetLastError() });
        }
        Ok(bytes as usize / size_of::<u64>())
    }
}

fn open_driver() -> Result<Handle, String> {
    open_device().map_err(|code| match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => "PawnIO is not installed (https://pawnio.eu)".into(),
        ERROR_ACCESS_DENIED => "PawnIO needs administrator rights".into(),
        code => format!("could not open PawnIO (Windows error {code})"),
    })
}

/// Fails with a Windows error code.
fn open_device() -> Result<Handle, u32> {
    let path = wide(r"\\?\GLOBALROOT\Device\PawnIO");
    let access = GENERIC_READ | GENERIC_WRITE;
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let raw = unsafe { CreateFileW(path.as_ptr(), access, share, null(), OPEN_EXISTING, 0, null_mut()) };
    if raw != INVALID_HANDLE_VALUE {
        return Ok(Handle(raw));
    }
    Err(unsafe { GetLastError() })
}

/// A 32-byte function name followed by the arguments.
fn request(function: &str, arguments: &[u64]) -> Vec<u8> {
    let mut buffer = vec![0u8; 32];
    buffer[..function.len()].copy_from_slice(function.as_bytes());
    arguments.iter().for_each(|a| buffer.extend_from_slice(&a.to_le_bytes()));
    buffer
}
