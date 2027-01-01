//! Releases have no program for Linux yet, so there is nothing to look for or to install.

use super::{Status, Version};
use std::io::{Error, Result};

pub fn first_status() -> Status {
    Status::ByHand
}

pub fn latest() -> Result<Version> {
    Err(Error::other("Releases have no Zervitor for Linux yet."))
}

pub fn install(_version: Version) -> Result<()> {
    Err(Error::other("Releases have no Zervitor for Linux yet."))
}
