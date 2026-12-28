#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    edge_monitor::app::run();
}

#[cfg(not(windows))]
fn main() {}
