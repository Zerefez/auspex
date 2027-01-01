//! Takes back what Zervitor changed on this PC, and removes it.

use crate::app::files;
use crate::features::{programs, startup};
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
    // What the user has closed would otherwise never start again. Paused programs wake by
    // themselves as soon as Zervitor ends.
    programs::start_all_again(files::programs());
    let settings = files::settings();
    let choices = files::programs().into_iter().flat_map(|file| [file.with_extension("new"), file]);
    choices.chain([settings.clone()]).try_for_each(|file| remove(&file))?;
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
