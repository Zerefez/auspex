//! Finds the graphics cards among the PCI devices, and what they are called.

use super::{Kind, Maker};
use crate::features::format::product;
use crate::platform::sysfs;
use std::path::{Path, PathBuf};

pub struct Card {
    pub folder: PathBuf,
    /// Such as "0000:01:00.0".
    pub address: String,
    pub name: String,
    /// The one that the kernel uses for it.
    pub driver: String,
    /// Part of the CPU, and so part of the CPU's power too.
    pub built_in: bool,
    /// Its own memory, in bytes. Zero if the kernel does not say.
    memory: u64,
}

impl Card {
    fn all_in(devices: &Path) -> Vec<Card> {
        sysfs::folder(devices).into_iter().filter_map(|(address, folder)| Card::open(address, folder)).collect()
    }

    pub fn find(kind: Kind) -> Option<Card> {
        Card::find_in(Path::new(DEVICES), kind)
    }

    fn find_in(devices: &Path, kind: Kind) -> Option<Card> {
        let fits = |card: &Card| match kind {
            Kind::Main => true,
            Kind::Separate => !card.built_in,
            Kind::BuiltIn => card.built_in,
        };
        let shows_start = |card: &Card| sysfs::number(card.folder.join("boot_vga")) == Some(1.0);
        let cards = Card::all_in(devices).into_iter().filter(fits);
        cards.max_by_key(|card| (!card.built_in, card.memory, shows_start(card)))
    }

    /// Whether there is built-in graphics besides a separate card.
    pub fn has_both_kinds() -> bool {
        let cards = Card::all_in(Path::new(DEVICES));
        cards.iter().any(|card| card.built_in) && cards.iter().any(|card| !card.built_in)
    }

    fn open(address: String, folder: PathBuf) -> Option<Self> {
        const DISPLAY: u32 = 0x03;
        /// Set aside for a virtual PC, which then has the card for itself.
        const GIVEN_AWAY: &str = "vfio-pci";
        if sysfs::hex(folder.join("class"))? >> 16 != DISPLAY {
            return None;
        }
        let driver = std::fs::read_link(folder.join("driver")).ok()?.file_name()?.to_string_lossy().into_owned();
        // What a virtual PC or a server has for a screen is no graphics card.
        let maker = Maker::from_id(sysfs::hex(folder.join("vendor"))?);
        if driver == GIVEN_AWAY || maker == Maker::Other {
            return None;
        }
        Some(Card {
            built_in: is_built_in(&folder, &address, maker),
            memory: sysfs::number(folder.join("mem_info_vram_total")).unwrap_or_default() as u64,
            name: name(&folder, maker),
            address,
            folder,
            driver,
        })
    }

    /// One whose files are in this folder, to test with.
    #[cfg(test)]
    pub fn of(folder: PathBuf) -> Self {
        let (address, name, driver) = Default::default();
        Card { folder, address, name, driver, built_in: false, memory: 0 }
    }

    /// Laptops switch a card off while nothing needs it, and asking it anything would wake it.
    pub fn is_asleep(&self) -> bool {
        is_asleep(&self.folder)
    }
}

/// How a card of a laptop comes to sleep: nobody asks it anything for a few seconds. The kernel
/// keeps one with a screen awake anyway.
pub fn could_sleep(folder: &Path) -> bool {
    let has_screen = |card: &Path| {
        let outputs = sysfs::folder(card);
        outputs.iter().any(|(_, output)| sysfs::text(output.join("status")).as_deref() == Some("connected"))
    };
    let may_sleep = sysfs::text(folder.join("power/control")).as_deref() == Some("auto");
    may_sleep && !sysfs::folder(folder.join("drm")).iter().any(|(_, card)| has_screen(card))
}

const DEVICES: &str = "/sys/bus/pci/devices";

fn is_asleep(folder: &Path) -> bool {
    sysfs::text(folder.join("power/runtime_status")).is_some_and(|status| status == "suspended")
}

fn is_built_in(folder: &Path, address: &str, maker: Maker) -> bool {
    match maker {
        // It has had this place in every chip.
        Maker::Intel => address.ends_with(":00:02.0"),
        // The second byte of what they tell about themselves is 1 for cards, and more for chips
        // that are both. Only cards are ever asleep on their own.
        Maker::Amd if !is_asleep(folder) => {
            std::fs::read(folder.join("gpu_metrics")).is_ok_and(|facts| facts.get(2).is_some_and(|kind| *kind >= 2))
        }
        _ => false,
    }
}

fn name(folder: &Path, maker: Maker) -> String {
    /// From the drivers, with the exact name of each card.
    const OF_AMD: &str = "/usr/share/libdrm/amdgpu.ids";
    /// From the system, where cards with the same chip share a name.
    const OF_ALL: [&str; 2] = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"];
    let id = |file: &str| sysfs::hex(folder.join(file)).unwrap_or_default();
    let (vendor, device, revision) = (id("vendor"), id("device"), id("revision"));
    let read = |file: &str| std::fs::read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).ok();
    let exact = || amd_name(&read(OF_AMD)?, device, revision);
    let shared = || OF_ALL.iter().find_map(|file| pci_name(&read(file)?, vendor, device));
    let found = Some(maker).filter(|maker| *maker == Maker::Amd).and_then(|_| exact()).or_else(shared);
    found.map_or(maker.any_card().into(), |name| product(&name))
}

/// From lines like "747E, C8, AMD Radeon RX 7800 XT", with tabs between them.
fn amd_name(list: &str, device: u32, revision: u32) -> Option<String> {
    list.lines().filter(|line| !line.starts_with('#')).find_map(|line| {
        let mut parts = line.splitn(3, ',').map(str::trim);
        let mut is = |id| parts.next().and_then(|text| u32::from_str_radix(text, 16).ok()) == Some(id);
        (is(device) && is(revision)).then(|| parts.next().map(String::from)).flatten()
    })
}

/// The makers start a line, and their devices follow with a tab. Most have the chip's name and
/// then that of the card: "a780  Raptor Lake-S GT1 [UHD Graphics 770]".
fn pci_name(list: &str, vendor: u32, device: u32) -> Option<String> {
    let (vendor, device) = (format!("{vendor:04x}  "), format!("\t{device:04x}  "));
    let of_vendor = list.lines().skip_while(|line| !line.starts_with(&vendor)).skip(1);
    let mut devices = of_vendor.take_while(|line| line.starts_with(['\t', '#']));
    let name = devices.find_map(|line| line.strip_prefix(&device))?;
    let in_brackets = name.split_once('[').and_then(|(_, rest)| rest.split_once(']'));
    Some(in_brackets.map_or(name, |(name, _)| name).trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sysfs::Sample;
    use std::os::unix::fs::symlink;

    fn with_driver(sample: &Sample, address: &str, driver: &str) {
        symlink(format!("../../drivers/{driver}"), sample.path().join(address).join("driver")).unwrap();
    }

    #[test]
    fn a_separate_card_comes_before_a_built_in_one() {
        let pc = Sample::new(&[
            ("0000:00:14.0/class", "0x0c0330"),
            ("0000:00:14.0/vendor", "0x8086"),
            ("0000:01:00.0/class", "0x030000"),
            ("0000:01:00.0/vendor", "0x10de"),
            ("0000:0d:00.0/class", "0x030000"),
            ("0000:0d:00.0/vendor", "0x1002"),
            ("0000:0d:00.0/mem_info_vram_total", "536870912"),
            ("0000:0d:00.0/boot_vga", "1"),
        ]);
        std::fs::write(pc.path().join("0000:0d:00.0/gpu_metrics"), [0x78, 0x00, 0x02, 0x01]).unwrap();
        with_driver(&pc, "0000:01:00.0", "nvidia");
        with_driver(&pc, "0000:0d:00.0", "amdgpu");
        let address = |kind| Card::find_in(pc.path(), kind).map(|card| card.address);
        assert_eq!(address(Kind::Main).as_deref(), Some("0000:01:00.0"));
        assert_eq!(address(Kind::Separate).as_deref(), Some("0000:01:00.0"));
        assert_eq!(address(Kind::BuiltIn).as_deref(), Some("0000:0d:00.0"));
    }

    #[test]
    fn what_is_no_graphics_card_for_this_pc_is_left_out() {
        let pc = Sample::new(&[
            ("0000:00:02.0/class", "0x030000"),
            ("0000:00:02.0/vendor", "0x1af4"),
            ("0000:01:00.0/class", "0x030000"),
            ("0000:01:00.0/vendor", "0x10de"),
            ("0000:02:00.0/class", "0x030000"),
            ("0000:02:00.0/vendor", "0x1002"),
        ]);
        with_driver(&pc, "0000:00:02.0", "virtio-pci");
        with_driver(&pc, "0000:01:00.0", "vfio-pci");
        assert!(Card::all_in(pc.path()).is_empty(), "a virtual one, one that is given away, and one without a driver");
    }

    #[test]
    fn names_come_from_lists() {
        let amd = "# List\n1.0.0\n747E,\t00,\tAMD Radeon RX 7700 XT\n747E,\tC8,\tAMD Radeon RX 7800 XT\n";
        assert_eq!(amd_name(amd, 0x747E, 0xC8).as_deref(), Some("AMD Radeon RX 7800 XT"));
        assert_eq!(amd_name(amd, 0x747E, 0x01), None);
        let all = "10de  NVIDIA Corporation\n\t2f04  GB205 [GeForce RTX 5070]\n\t\t1043 1234  Other\n\
                   8086  Intel Corporation\n\ta780  Raptor Lake-S GT1 [UHD Graphics 770]\n\t2f04  Plain name\n";
        assert_eq!(pci_name(all, 0x10DE, 0x2F04).as_deref(), Some("GeForce RTX 5070"));
        assert_eq!(pci_name(all, 0x8086, 0xA780).as_deref(), Some("UHD Graphics 770"));
        assert_eq!(pci_name(all, 0x8086, 0x2F04).as_deref(), Some("Plain name"));
        assert_eq!(pci_name(all, 0x10DE, 0xA780), None);
    }
}
