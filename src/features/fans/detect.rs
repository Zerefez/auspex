//! Finds the motherboard's sensor chip at one of its two possible addresses.

use crate::platform::PawnIo;

#[derive(Clone, Copy)]
pub enum Layout {
    Nuvoton { fans: usize },
    NuvotonEc,
    Ite { fans: usize },
}

pub struct Found {
    pub name: String,
    pub base: u16,
    pub layout: Layout,
}

/// `Some` when a chip answered but can't be used, `None` when nothing answered.
type Problem = Option<String>;

const REG_DEVICE: u64 = 0x07;
const REG_ID: u64 = 0x20;
const REG_OPTIONS: u64 = 0x28;
const REG_ENABLED: u64 = 0x30;
const REG_BASE: u64 = 0x60;
const NUVOTON_MONITOR: u64 = 0x0B;
const ITE_MONITOR: u64 = 0x04;

pub fn detect(pawn: &PawnIo, slot: u64) -> Result<Found, Problem> {
    let config = Config::select(pawn, slot)?;
    match config.find_nuvoton()? {
        Some(found) => Ok(found),
        None => config.find_ite(),
    }
}

/// The chip's configuration registers, which open with a key.
struct Config<'a> {
    pawn: &'a PawnIo,
    slot: u64,
    /// Some boards leave a second chip open. Closing it would hide it until a
    /// reboot, so only what was opened here is closed again.
    already_open: bool,
}

impl<'a> Config<'a> {
    fn select(pawn: &'a PawnIo, slot: u64) -> Result<Self, Problem> {
        pawn.run("ioctl_select_slot", &[slot]).ok_or(None)?;
        let mut config = Config { pawn, slot, already_open: false };
        config.already_open = slot == 1 && config.word(REG_ID).is_ok_and(answered);
        Ok(config)
    }

    fn port(&self) -> u64 {
        if self.slot == 0 {
            0x2E
        } else {
            0x4E
        }
    }

    fn send(&self, keys: &[u64]) -> Result<(), Problem> {
        if self.already_open {
            return Ok(());
        }
        keys.iter().try_for_each(|&key| self.pawn.run("ioctl_pio_outb", &[self.port(), key])).ok_or(None)
    }

    fn word(&self, register: u64) -> Result<u16, Problem> {
        self.pawn.get("ioctl_superio_inw", &[register]).map(|v| v as u16).ok_or(None)
    }

    fn byte(&self, register: u64) -> Result<u8, Problem> {
        self.pawn.get("ioctl_superio_inb", &[register]).map(|v| v as u8).ok_or(None)
    }

    fn write(&self, register: u64, value: u64) -> Result<(), Problem> {
        self.pawn.run("ioctl_superio_outb", &[register, value]).ok_or(None)
    }

    /// Selects the monitoring part and reads its address twice, to be sure.
    fn monitor_base(&self, device: u64) -> Result<Option<u16>, Problem> {
        self.pawn.run("ioctl_find_bars", &[]).ok_or(None)?;
        self.write(REG_DEVICE, device)?;
        let (first, second) = (self.word(REG_BASE)?, self.word(REG_BASE)?);
        let base = first & 0xFFF8;
        Ok((first == second && (0x100..0x1000).contains(&base)).then_some(base))
    }

    fn find_nuvoton(&self) -> Result<Option<Found>, Problem> {
        self.send(&[0x87, 0x87])?;
        let result = self.read_nuvoton();
        self.send(&[0xAA])?;
        result
    }

    fn read_nuvoton(&self) -> Result<Option<Found>, Problem> {
        let id = self.word(REG_ID)?;
        let Some((name, layout)) = nuvoton(id) else { return Ok(None) };
        let base = self.monitor_base(NUVOTON_MONITOR)?;
        if self.byte(REG_ENABLED)? & 1 == 0 {
            return Err(Some(format!("Nuvoton {name}: monitoring is off in the BIOS")));
        }
        if id >= 0xC803 && matches!(layout, Layout::Nuvoton { .. }) {
            self.unlock_monitor()?;
        }
        let base = base.ok_or_else(|| Some(format!("Nuvoton {name}: no valid address")))?;
        Ok(Some(Found { name: format!("Nuvoton {name}"), base, layout }))
    }

    /// Newer chips can hide the readings after sleep. Clearing this one bit is what
    /// HWiNFO and Linux do too; it does not touch the fans.
    fn unlock_monitor(&self) -> Result<(), Problem> {
        const LOCK: u8 = 0x10;
        let options = self.byte(REG_OPTIONS)?;
        if options & LOCK == 0 {
            return Ok(());
        }
        self.write(REG_OPTIONS, u64::from(options & !LOCK))
    }

    fn find_ite(&self) -> Result<Found, Problem> {
        self.send(&[0x87, 0x01, 0x55, if self.slot == 0 { 0x55 } else { 0xAA }])?;
        let result = self.read_ite();
        if self.slot == 0 {
            self.write(0x02, 0x02)?;
        }
        result
    }

    fn read_ite(&self) -> Result<Found, Problem> {
        let id = self.word(REG_ID)?;
        if !answered(id) {
            return Err(None);
        }
        let fans = ite_fans(id).ok_or_else(|| Some(format!("unknown chip {id:04X}")))?;
        let base = self.monitor_base(ITE_MONITOR)?.ok_or_else(|| Some(format!("ITE IT{id:04X}: no valid address")))?;
        Ok(Found { name: format!("ITE IT{id:04X}"), base, layout: Layout::Ite { fans } })
    }
}

fn answered(id: u16) -> bool {
    id != 0 && id != 0xFFFF
}

fn nuvoton(id: u16) -> Option<(&'static str, Layout)> {
    Some(match id {
        0xC560..=0xC56F => ("NCT6779D", Layout::Nuvoton { fans: 5 }),
        0xC803 => ("NCT6791D", Layout::Nuvoton { fans: 6 }),
        0xC911 | 0xC913 => ("NCT6792D", Layout::Nuvoton { fans: 6 }),
        0xD121 => ("NCT6793D", Layout::Nuvoton { fans: 6 }),
        0xD352 => ("NCT6795D", Layout::Nuvoton { fans: 6 }),
        0xD423 | 0xD42A => ("NCT6796D", Layout::Nuvoton { fans: 7 }),
        0xD451 => ("NCT6797D", Layout::Nuvoton { fans: 7 }),
        0xD42B => ("NCT6798D", Layout::Nuvoton { fans: 7 }),
        0xD802 => ("NCT6799D", Layout::Nuvoton { fans: 7 }),
        0xD806 => ("NCT6701D", Layout::Nuvoton { fans: 7 }),
        0xC732 => ("NCT6683D", Layout::NuvotonEc),
        0xD440 | 0xD441 => ("NCT6686D", Layout::NuvotonEc),
        0xD592 => ("NCT6687D", Layout::NuvotonEc),
        _ => return None,
    })
}

fn ite_fans(id: u16) -> Option<usize> {
    match id {
        0x8620 | 0x8628 | 0x8686 | 0x8688 | 0x8689 | 0x8696 => Some(6),
        0x8613 | 0x8625 | 0x8655 | 0x8665 | 0x8728 => Some(5),
        0x8733 | 0x8695 | 0x8771 | 0x8772 | 0x8790 => Some(3),
        _ => None,
    }
}
