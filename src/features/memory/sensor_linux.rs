use super::{MemoryReading, GIB};
use crate::design_system::Tone;
use crate::platform::sysfs;
use std::path::Path;

/// How much RAM Linux can use, in bytes. Zero if it does not say.
pub fn usable() -> u64 {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    kib_in(&text, "MemTotal").map_or(0, |kib| kib as u64 * 1024)
}

pub fn read_memory() -> MemoryReading {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let usable = kib_in(&text, "MemTotal");
    // What files take can be had back at any time, so it does not count as used.
    let used = usable.zip(kib_in(&text, "MemAvailable")).map(|(usable, available)| usable - available);
    let gib = |kib: f64| kib * 1024.0 / GIB;
    let installed = installed(Path::new("/sys/devices/system/memory")).map(|bytes| bytes / GIB);
    MemoryReading {
        used: used.map(gib),
        usable: usable.map(gib),
        installed: installed.or(usable.map(gib)),
        tone: Tone::Cool,
    }
}

fn kib_in(meminfo: &str, name: &str) -> Option<f64> {
    let mut facts = meminfo.lines().filter_map(|line| line.split_once(':'));
    let (_, value) = facts.find(|(key, _)| *key == name)?;
    value.trim().strip_suffix("kB")?.trim().parse().ok()
}

/// In bytes. The kernel lists the memory in blocks, with what it keeps for itself.
fn installed(memory: &Path) -> Option<f64> {
    let block = u64::from_str_radix(&sysfs::text(memory.join("block_size_bytes"))?, 16).ok()?;
    let is_block = |name: &str| name.strip_prefix("memory").is_some_and(|number| number.parse::<u32>().is_ok());
    let blocks = sysfs::folder(memory).iter().filter(|(name, _)| is_block(name)).count() as u64;
    (blocks > 0).then(|| (blocks * block) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;

    #[test]
    fn meminfo_counts_in_kib() {
        let text =
            "MemTotal:       32701828 kB\nMemFree:  100 kB\nMemAvailable:   17180432 kB\nHugePages_Total:       0\n";
        assert_eq!(kib_in(text, "MemTotal"), Some(32701828.0));
        assert_eq!(kib_in(text, "MemAvailable"), Some(17180432.0));
        assert_eq!(kib_in(text, "HugePages_Total"), None);
        assert_eq!(kib_in("", "MemTotal"), None);
    }

    #[test]
    fn installed_memory_is_all_blocks() {
        let memory = Sample::new(&[
            ("block_size_bytes", "40000000"),
            ("memory0/state", "online"),
            ("memory12/state", "online"),
            ("power/control", "auto"),
        ]);
        assert_eq!(installed(memory.path()), Some(2.0 * GIB));
        assert_eq!(installed(Path::new("/no such folder")), None);
    }

    #[test]
    fn this_pc_has_memory() {
        let reading = read_memory();
        assert!(reading.percent().is_some_and(|percent| (0.1..100.0).contains(&percent)));
        assert!(reading.installed >= reading.usable);
    }
}
