//! Takes back what Zervitor changed on this PC, and removes it.

use crate::app::files;
use crate::features::update::own_program;
use crate::features::{driver, programs, startup};
use std::io::{ErrorKind, Result};
use std::path::Path;

pub fn question() -> String {
    let what = if own_program().is_some() {
        "This also removes its settings."
    } else {
        "This removes its settings and no longer starts it at sign-in. \
         The program itself goes with what you installed it with."
    };
    let password = if driver::was_allowed() { " It needs your password to hide the CPU power again." } else { "" };
    format!("{what}{password}")
}

pub fn run() -> Result<()> {
    // First, because the user can still change their mind here.
    driver::uninstall()?;
    startup::disable()?;
    startup::remove_from_menu()?;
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
