#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    auspex::app::run();
}

#[cfg(not(windows))]
fn main() {}
