//! Compares the widget's sensors with HWiNFO, side by side.
//!
//! Run it with HWiNFO open and "Shared Memory Support" on. It takes a minute, puts
//! full load on the CPU for the middle third, and saves `report.txt` beside itself.
//!
//! There is no HWiNFO on Linux, where it only prints what the widget reads.

#[cfg(windows)]
mod comparison;
#[cfg(windows)]
mod cost;
#[cfg(windows)]
mod hwinfo;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod load;
#[cfg(windows)]
mod sensors;

#[cfg(target_os = "linux")]
fn main() {
    print!("{}", linux::describe());
}

#[cfg(windows)]
fn main() {
    let note =
        hwinfo::wait_until_shared().map_or_else(|why| format!("Nothing to compare: {why}\n"), |()| String::new());
    let report = note + &run();
    println!("{report}");
    let saved = std::env::current_exe().and_then(|exe| std::fs::write(exe.with_file_name("report.txt"), &report));
    if let Err(why) = saved {
        eprintln!("Could not save report.txt: {why}");
    }
    println!("This window closes in 10 seconds.");
    std::thread::sleep(std::time::Duration::from_secs(10));
}

#[cfg(windows)]
fn run() -> String {
    use std::time::{Duration, Instant};
    const SECONDS: u64 = 60;
    const BUSY: std::ops::Range<u64> = 20..40;

    zervitor::platform::thread::go_first();
    let mut sensors = sensors::Sensors::open();
    let mut rows = comparison::rows();
    let mut load = None;
    let widget = cost::WidgetCost::start();
    sensors.read();
    println!("Measuring for {SECONDS} seconds...");
    let start = Instant::now();
    for second in 1..=SECONDS {
        std::thread::sleep(Duration::from_secs(second).saturating_sub(start.elapsed()));
        if BUSY.contains(&second) {
            load.get_or_insert_with(load::CpuLoad::start);
        } else {
            load = None;
        }
        let ours = sensors.read();
        // Requested clocks jump many times a second when idle, so two tools can only
        // be compared while the load holds them still.
        let steady = (BUSY.start + 4..BUSY.end).contains(&second);
        let theirs = hwinfo::read().unwrap_or_default();
        rows.iter_mut().for_each(|row| row.add(&ours, &theirs, steady));
    }
    let widget = widget.and_then(|w| w.describe()).unwrap_or("The widget was not running".into());
    format!("{}\n{}\n{widget}\n", sensors.describe(), comparison::table(&rows))
}
