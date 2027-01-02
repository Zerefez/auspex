//! Small safe wrappers around the Windows calls that several features need.

mod bus_lock;
mod com;
pub mod counters;
mod device;
pub mod download;
pub mod file_info;
mod handle;
pub mod hash;
mod host;
pub mod input;
mod library;
pub mod link;
mod machine;
pub mod paths;
pub mod pause;
mod pawnio;
pub mod process;
pub mod processes;
pub mod registry;
pub mod screen;
pub mod sound;
pub mod tasks;
pub mod thread;
pub mod windows;
pub mod wmi;

pub use bus_lock::BusLock;
pub use device::{is_laptop, Device};
pub use handle::Handle;
pub use host::{Bitmap, Host, Part};
pub use library::Library;
pub use machine::Machine;
pub use pawnio::PawnIo;

/// Text the way Windows wants it: UTF-16 with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
