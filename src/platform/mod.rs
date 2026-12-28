//! Small safe wrappers around the Windows calls that several features need.

mod bus_lock;
pub mod download;
mod handle;
pub mod hash;
mod library;
pub mod paths;
mod pawnio;
pub mod process;
pub mod registry;
pub mod screen;
pub mod thread;

pub use bus_lock::BusLock;
pub use handle::Handle;
pub use library::Library;
pub use pawnio::PawnIo;

/// Text the way Windows wants it: UTF-16 with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
