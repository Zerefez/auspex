//! What runs on this PC, and what each process costs.

use super::Handle;
use std::ptr::null_mut;
use windows_sys::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessInformation, SYSTEM_INFORMATION_CLASS,
};
use windows_sys::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_ACCESS_DENIED, ERROR_SUCCESS, FILETIME, STATUS_INFO_LENGTH_MISMATCH,
    STILL_ACTIVE, UNICODE_STRING,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TokenUIAccess, TOKEN_INFORMATION_CLASS, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, IsProcessCritical, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    TerminateProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

/// Windows gives the number of an ended process to a new one, so the start time is part of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Identity {
    pub number: u32,
    /// In steps of 100 ns.
    pub started: u64,
}

impl Identity {
    /// The number of a parent that has ended can belong to a newer process.
    pub fn is_parent_of(self, process: &Process) -> bool {
        self.number == process.parent && self.started <= process.id.started
    }
}

pub struct Process {
    pub id: Identity,
    pub parent: u32,
    pub session: u32,
    /// How long it has kept a processor busy so far, in steps of 100 ns.
    pub busy_time: u64,
    /// RAM that no other process shares, in bytes.
    pub memory: u64,
    /// Bytes read and written so far, on disks, networks and devices.
    pub traffic: u64,
}

/// Windows' record of a process. Microsoft documents only some of the fields, but Task Manager
/// and many other tools have relied on the others for decades.
#[repr(C)]
struct Record {
    next: u32,
    threads: u32,
    private_working_set: u64,
    hard_faults: u32,
    most_threads: u32,
    cycles: u64,
    started: u64,
    user_time: u64,
    kernel_time: u64,
    name: UNICODE_STRING,
    priority: i32,
    number: usize,
    parent: usize,
    handles: u32,
    session: u32,
    unique_key: usize,
    virtual_sizes: [usize; 2],
    page_faults: u32,
    working_sets: [usize; 2],
    quotas: [usize; 4],
    page_file: [usize; 3],
    operations: [u64; 3],
    transferred: [u64; 3],
}

/// The start of a record in the short list that newer versions of Windows have.
#[repr(C)]
struct ShortRecord {
    next: u32,
    number: usize,
    parent: usize,
    sequence: u64,
    name: UNICODE_STRING,
}
const SHORT_LIST: SYSTEM_INFORMATION_CLASS = 252;

/// Every process that runs a file with one of these names, which are in lower case: its
/// number, and the place of the name. The short list takes Windows a fiftieth of the work of
/// the full one.
pub fn with_file_names(names: &[&str]) -> Vec<(u32, usize)> {
    let mut found = Vec::new();
    let mut add = |number: usize, name: &UNICODE_STRING| {
        if name.Buffer.is_null() {
            return;
        }
        let units = unsafe { std::slice::from_raw_parts(name.Buffer, name.Length as usize / 2) };
        let letters = || char::decode_utf16(units.iter().copied()).flat_map(|c| c.unwrap_or('?').to_lowercase());
        let places = names.iter().enumerate().filter(|(_, wanted)| letters().eq(wanted.chars()));
        found.extend(places.map(|(place, _)| (number as u32, place)));
    };
    if let Some(buffer) = read_records(SHORT_LIST, 64 << 10) {
        each(&buffer, |record: &ShortRecord| record.next, |record| add(record.number, &record.name));
    } else if let Some(buffer) = read_records(SystemProcessInformation, 1 << 20) {
        each(&buffer, |record: &Record| record.next, |record| add(record.number, &record.name));
    }
    found
}

/// Goes through the records, each of which says how far away the next one is.
fn each<T>(buffer: &[u64], next: fn(&T) -> u32, mut visit: impl FnMut(&T)) {
    let mut offset = 0;
    loop {
        let record = unsafe { &*buffer.as_ptr().byte_add(offset).cast::<T>() };
        visit(record);
        match next(record) {
            0 => return,
            distance => offset += distance as usize,
        }
    }
}

/// Every process, including the services of Windows. Empty if Windows does not say.
pub fn list() -> Vec<Process> {
    let Some(buffer) = read_records(SystemProcessInformation, 1 << 20) else { return Vec::new() };
    let mut all = Vec::new();
    let add = |record: &Record| {
        // One that has ended stays in the list for a while.
        if record.threads == 0 {
            return;
        }
        all.push(Process {
            id: Identity { number: record.number as u32, started: record.started },
            parent: record.parent as u32,
            session: record.session,
            busy_time: record.user_time + record.kernel_time,
            memory: record.private_working_set,
            traffic: record.transferred.iter().sum(),
        });
    };
    each(&buffer, |record: &Record| record.next, add);
    all
}

/// In steps of eight bytes, which is how the records are aligned.
fn read_records(list: SYSTEM_INFORMATION_CLASS, expected_bytes: usize) -> Option<Vec<u64>> {
    const STEP: usize = size_of::<u64>();
    let mut buffer = vec![0u64; expected_bytes / STEP];
    loop {
        let mut needed = 0;
        let bytes = (buffer.len() * STEP) as u32;
        let status = unsafe { NtQuerySystemInformation(list, buffer.as_mut_ptr().cast(), bytes, &mut needed) };
        match status {
            0 => return Some(buffer),
            // More may have started by the next try.
            STATUS_INFO_LENGTH_MISMATCH => buffer = vec![0; needed.max(bytes) as usize / STEP * 5 / 4],
            _ => return None,
        }
    }
}

/// `None` if it is protected from this program, or if its number now belongs to another process.
pub fn open(id: Identity, rights: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
    let handle = unsafe { OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, 0, id.number) };
    let handle = (!handle.is_null()).then(|| Handle(handle))?;
    let mut times = [FILETIME::default(); 4];
    let [started, ended, kernel, user] = &mut times;
    let known = unsafe { GetProcessTimes(handle.0, started, ended, kernel, user) } != 0;
    let started = u64::from(started.dwHighDateTime) << 32 | u64::from(started.dwLowDateTime);
    (known && started == id.started).then_some(handle)
}

/// What a process must be opened with, to end it.
pub const MAY_END: PROCESS_ACCESS_RIGHTS = PROCESS_TERMINATE;

/// At once, without saving anything.
pub fn end(process: &Handle) {
    unsafe { TerminateProcess(process.0, 1) };
}

pub fn has_ended(process: &Handle) -> bool {
    let mut code = STILL_ACTIVE as u32;
    unsafe { GetExitCodeProcess(process.0, &mut code) != 0 && code != STILL_ACTIVE as u32 }
}

/// Also true for one that is protected from this program.
pub fn is_running(id: Identity) -> bool {
    // Windows gives another reason for one that is gone, and none if its number has a new owner.
    let is_protected = || unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    unsafe { SetLastError(ERROR_SUCCESS) };
    open(id, 0).map_or_else(is_protected, |process| !has_ended(&process))
}

/// What does not change while a process runs.
pub struct Traits {
    pub path: String,
    /// It has more rights than programs normally get, or serves people who can't see the screen.
    pub privileged: bool,
    /// Windows stops with a blue screen when it ends.
    pub critical: bool,
}

/// `None` if Windows does not say, as for the ones it protects the most.
pub fn traits(process: &Handle) -> Option<Traits> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let mut critical = 0;
    let known = unsafe {
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut length) != 0
            && IsProcessCritical(process.0, &mut critical) != 0
    };
    let mut token = null_mut();
    if !known || unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Handle(token);
    Some(Traits {
        path: String::from_utf16_lossy(&buffer[..length as usize]),
        privileged: flag(&token, TokenElevation)? || flag(&token, TokenUIAccess)?,
        critical: critical != 0,
    })
}

/// What Windows calls a program from its own store, to start it with. `None` for all others.
pub fn store_name(process: &Handle) -> Option<String> {
    let mut letters = [0u16; 256];
    let mut length = letters.len() as u32;
    let result = unsafe { GetApplicationUserModelId(process.0, &mut length, letters.as_mut_ptr()) };
    let end = letters.iter().position(|&letter| letter == 0)?;
    (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&letters[..end]))
}

fn flag(token: &Handle, which: TOKEN_INFORMATION_CLASS) -> Option<bool> {
    let (mut value, mut bytes) = (0u32, 0);
    let size = size_of_val(&value) as u32;
    let known = unsafe { GetTokenInformation(token.0, which, (&raw mut value).cast(), size, &mut bytes) } != 0;
    known.then_some(value != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;
    use std::os::windows::io::AsRawHandle;
    use std::process::{Child, Command, Stdio};
    use windows_sys::Win32::Security::*;

    /// It waits for a key that never comes.
    fn start_something() -> (Child, Identity) {
        let mut command = Command::new("cmd.exe");
        let child = command.args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let id = list().into_iter().map(|process| process.id).find(|id| id.number == child.id()).unwrap();
        (child, id)
    }

    #[test]
    fn the_record_has_the_layout_of_windows() {
        let places = [
            offset_of!(Record, started),
            offset_of!(Record, number),
            offset_of!(Record, session),
            offset_of!(Record, transferred),
            size_of::<Record>(),
        ];
        let with_64_bits = [0x20, 0x50, 0x64, 0xE8, 0x100];
        let with_32_bits = [0x20, 0x44, 0x50, 0xA0, 0xB8];
        assert_eq!(places, if cfg!(target_pointer_width = "64") { with_64_bits } else { with_32_bits });
    }

    #[test]
    fn finds_this_test() {
        let own = std::process::id();
        let all = list();
        let own = all.iter().find(|process| process.id.number == own).expect("this test runs");
        assert!(own.memory > 100_000);
        let handle = open(own.id, 0).expect("it is our own");
        let traits = traits(&handle).expect("it is our own");
        assert_eq!(std::path::Path::new(&traits.path), std::env::current_exe().unwrap());
        assert!(!traits.critical);
        assert_eq!(store_name(&handle), None);
    }

    #[test]
    fn finds_this_test_by_its_file() {
        let file = std::env::current_exe().unwrap();
        let name = file.file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(with_file_names(&["no such file.exe", &name]).contains(&(std::process::id(), 1)));
        assert!(with_file_names(&["no such file.exe"]).is_empty());
    }

    #[test]
    fn notices_the_end_of_a_process() {
        let (mut child, id) = start_something();
        let process = open(id, MAY_END).unwrap();
        assert!(is_running(id) && !has_ended(&process));
        end(&process);
        child.wait().unwrap();
        assert!(!is_running(id) && has_ended(&process));
    }

    #[test]
    fn protected_is_not_the_same_as_gone() {
        let (mut child, id) = start_something();
        // From now on, nobody may open it.
        unsafe {
            let (mut nobody, mut rules) = (ACL::default(), SECURITY_DESCRIPTOR::default());
            assert!(InitializeAcl(&mut nobody, size_of::<ACL>() as u32, ACL_REVISION) != 0);
            assert!(InitializeSecurityDescriptor((&raw mut rules).cast(), 1) != 0);
            assert!(SetSecurityDescriptorDacl((&raw mut rules).cast(), 1, &nobody, 0) != 0);
            let handle = child.as_raw_handle();
            assert!(SetKernelObjectSecurity(handle, DACL_SECURITY_INFORMATION, (&raw mut rules).cast()) != 0);
        }
        assert!(is_running(id));
        child.kill().unwrap();
        child.wait().unwrap();
        // Other programs can keep it known to Windows for a while, so this asks for one that never was.
        assert!(!is_running(Identity { number: u32::MAX - 3, started: 1 }));
    }

    #[test]
    fn a_reused_number_is_not_the_same_process() {
        let before = Identity { number: std::process::id(), started: 1 };
        assert!(open(before, 0).is_none() && !is_running(before));
    }
}
