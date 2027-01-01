//! Takes back what Zervitor changed on this PC, and removes it.

use crate::app::files;
use crate::features::startup;
use crate::platform::{paths, process};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};

/// The file of this program, if the user has put it there and no package manager.
fn own_program() -> Option<PathBuf> {
    let program = process::own_file().ok()?;
    program.starts_with(paths::home()?).then_some(program)
}

pub fn question() -> &'static str {
    if own_program().is_some() {
        "This also removes its settings."
    } else {
        "This removes its settings and no longer starts it at sign-in. \
         The program itself goes with what you installed it with."
    }
}

pub fn run() -> Result<()> {
    startup::disable()?;
    let settings = files::settings();
    remove(&settings)?;
    if let Some(folder) = settings.parent() {
        // Anything else in there is not from Zervitor, and then the folder stays.
        let _ = std::fs::remove_dir(folder);
    }
    own_program().map_or(Ok(()), |program| remove(&program))
}

fn remove(file: &Path) -> Result<()> {
    match std::fs::remove_file(file) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}
