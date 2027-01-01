//! Linux has drivers for the sensors, so there is never one to install.

use std::io::{Error, Result};
use std::thread::JoinHandle;

pub fn is_possible() -> bool {
    false
}

pub fn is_installed() -> bool {
    true
}

/// Nothing offers this here.
pub fn install(on_done: impl FnOnce() + Send + 'static) -> JoinHandle<Result<()>> {
    std::thread::spawn(move || {
        on_done();
        Err(Error::other("Linux needs no driver from Zervitor."))
    })
}
