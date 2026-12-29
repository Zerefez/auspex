//! The kind of processor that a program or Windows is made for.

use windows_sys::Win32::System::SystemInformation::{
    IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64, IMAGE_FILE_MACHINE_I386,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    /// 32 bits.
    X86,
    /// 64 bits, from Intel or AMD.
    X64,
    Arm64,
}

impl Machine {
    /// What this program is made for. Windows also runs programs that are made for others.
    pub const OF_PROGRAM: Machine = if cfg!(target_arch = "x86") {
        Machine::X86
    } else if cfg!(target_arch = "aarch64") {
        Machine::Arm64
    } else {
        Machine::X64
    };

    /// What Windows itself is made for.
    pub fn of_windows() -> Self {
        let (mut program, mut windows) = (0, 0);
        let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut program, &mut windows) } != 0;
        match windows {
            IMAGE_FILE_MACHINE_I386 if ok => Machine::X86,
            IMAGE_FILE_MACHINE_AMD64 if ok => Machine::X64,
            IMAGE_FILE_MACHINE_ARM64 if ok => Machine::Arm64,
            _ => Machine::OF_PROGRAM,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::registry;

    #[test]
    fn knows_what_windows_is_made_for() {
        let key = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
        let expected = match registry::text(key, "PROCESSOR_ARCHITECTURE").unwrap().as_str() {
            "x86" => Machine::X86,
            "AMD64" => Machine::X64,
            "ARM64" => Machine::Arm64,
            other => panic!("Windows for {other}"),
        };
        assert_eq!(Machine::of_windows(), expected);
    }
}
