//! Prints how Zervitor sees the programs on this PC, and changes nothing:
//!
//!     cargo run --example programs

#[cfg(windows)]
use std::time::{Duration, Instant};
#[cfg(windows)]
use zervitor::features::programs::{families, start_entries, Entry, Family, Limits, Part, Scanner};

#[cfg(not(windows))]
fn main() {
    eprintln!("Zervitor does not look after programs here yet.");
}

#[cfg(windows)]
fn main() {
    let mut scanner = Scanner::default();
    let start = Instant::now();
    scanner.scan();
    let first = start.elapsed();
    std::thread::sleep(Duration::from_secs(2));
    let start = Instant::now();
    let parts = scanner.scan();
    let second = start.elapsed();

    let mut families = families(&parts, &[]);
    families.sort_by_key(|family| (family.limits(&scanner.synced), std::cmp::Reverse(family.memory())));
    println!("{:<10} {:>7} {:>6}  {:<13} {:>5}  Program", "Limits", "MB", "Cores", "Used for", "Parts");
    for family in &families {
        let Family { key, parts, started, .. } = family;
        let megabytes = family.memory() as f64 / 1e6;
        let (limits, used_for) = (format!("{:?}", family.limits(&scanner.synced)), format!("{:?}", family.used_for()));
        let name = family.name();
        let any = |has: fn(&Part) -> bool| parts.iter().any(|part| has(part));
        let facts = [
            (any(|part| part.privileged), " administrator"),
            (any(|part| part.critical), " critical"),
            (any(|part| part.has_hotkeys), " hotkeys"),
            (!started.is_empty(), " started others"),
        ];
        let facts: String = facts.into_iter().filter(|(is, _)| *is).map(|(_, text)| text).collect();
        println!(
            "{limits:<10} {megabytes:>7.0} {:>6.2}  {used_for:<13} {:>5}  {name} | {key}{facts}",
            family.cores(),
            parts.len()
        );
    }

    println!("\nWhat Zervitor would switch off when one of them is closed:");
    let start = Instant::now();
    for family in families.iter().filter(|family| family.limits(&scanner.synced) != Limits::LeftAlone) {
        for Entry { place, name, .. } in start_entries(&family.traces(&parts)) {
            println!("{:<30} {:<12} {name}", family.name(), place.name());
        }
    }
    println!("Looking for them took {:.0?}.", start.elapsed());

    println!("\nThe first look took {first:.0?}, the next one {second:.1?}.");
}
