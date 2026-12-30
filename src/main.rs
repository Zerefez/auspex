#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    zervitor::app::run();
}

#[cfg(not(windows))]
fn main() {}
