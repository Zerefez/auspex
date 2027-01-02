//! Reads fan speeds from the motherboard's sensor chip, or from the firmware of a laptop. It never
//! sets a fan speed.

use super::board::{index_of, Header};
use super::counters::{ite_count, nuvoton_count, nuvoton_speed};
use super::detect::{detect, Found, Layout};
use super::{BoardFans, LaptopFans};
use crate::platform::{is_laptop, registry, BusLock, PawnIo};

const MODULE: &[u8] = include_bytes!("../../../modules/LpcIO.bin");

const NUVOTON_COUNTS: [u16; 7] = [0x4B0, 0x4B2, 0x4B4, 0x4B6, 0x4B8, 0x4BA, 0x4CC];
const NUVOTON_EC_FIRST: u16 = 0x140;
const NUVOTON_EC_FANS: usize = 16;
/// (high byte, low byte)
const ITE_COUNTS: [(u8, u8); 6] = [(0x18, 0x0D), (0x19, 0x0E), (0x1A, 0x0F), (0x81, 0x80), (0x83, 0x82), (0x4D, 0x4C)];

pub struct FanChip {
    pawn: PawnIo,
    isa: BusLock,
    found: Found,
}

impl FanChip {
    pub fn open() -> Result<Self, String> {
        let isa = BusLock::isa().ok_or("could not open the shared motherboard lock")?;
        let mut problems = Vec::new();
        for slot in 0..2 {
            let pawn = PawnIo::load(MODULE)?;
            let result = {
                let _bus = isa.take().ok_or("another tool is holding the motherboard lock")?;
                detect(&pawn, slot)
            };
            match result {
                Ok(found) => return Ok(FanChip { pawn, isa, found }),
                Err(why) => problems.extend(why),
            }
        }
        Err(if problems.is_empty() { "no sensor chip answered".into() } else { problems.join("; ") })
    }

    pub fn name(&self) -> &str {
        &self.found.name
    }

    /// The speeds at these headers, in rpm. 0 means stopped or empty. The chip is slow, so this
    /// asks for no more than what is needed.
    pub fn speeds<const N: usize>(&self, headers: [Option<usize>; N]) -> [Option<f64>; N] {
        let Some(_bus) = self.isa.take() else { return [None; N] };
        headers.map(|header| self.speed(header?))
    }

    /// The bus must be taken.
    fn speed(&self, header: usize) -> Option<f64> {
        match self.found.layout {
            Layout::Nuvoton { fans } => {
                let first = *NUVOTON_COUNTS[..fans].get(header)?;
                nuvoton_count(self.banked(first)?, self.banked(first + 1)?)
            }
            Layout::NuvotonEc => {
                let first = (NUVOTON_EC_FIRST..).step_by(2).take(NUVOTON_EC_FANS).nth(header)?;
                nuvoton_speed(self.paged(first)?, self.paged(first + 1)?)
            }
            Layout::Ite { fans } => {
                let (high, low) = *ITE_COUNTS[..fans].get(header)?;
                ite_count(self.indexed(high)?, self.indexed(low)?)
            }
        }
    }

    fn put(&self, offset: u16, value: u8) -> Option<()> {
        self.pawn.run("ioctl_pio_outb", &[u64::from(self.found.base + offset), u64::from(value)])
    }

    fn take(&self, offset: u16) -> Option<u8> {
        self.pawn.get("ioctl_pio_inb", &[u64::from(self.found.base + offset)]).map(|v| v as u8)
    }

    fn indexed(&self, register: u8) -> Option<u8> {
        self.put(5, register)?;
        self.take(6)
    }

    /// NCT677x and NCT679x: the bank is chosen through register 0x4E.
    fn banked(&self, register: u16) -> Option<u8> {
        let [bank, index] = register.to_be_bytes();
        self.put(5, 0x4E)?;
        self.put(6, bank)?;
        self.indexed(index)
    }

    /// NCT668x: the page has its own port, shared with the board's firmware.
    fn paged(&self, register: u16) -> Option<u8> {
        const FREE: u8 = 0xFF;
        const ATTEMPTS: usize = 50;
        let [page, index] = register.to_be_bytes();
        (0..ATTEMPTS).find(|_| self.take(4) == Some(FREE))?;
        self.put(4, page)?;
        let value = self.indexed(index);
        self.put(4, FREE)?;
        value
    }
}

pub struct FanMonitor {
    chip: Option<FanChip>,
    in_laptop: bool,
    laptop: Option<LaptopFans>,
    cpu: Option<usize>,
    pump: Option<usize>,
}

impl FanMonitor {
    pub fn open() -> Self {
        let board = registry::board_name();
        FanMonitor {
            chip: FanChip::open().ok(),
            in_laptop: is_laptop(),
            laptop: LaptopFans::open().ok(),
            cpu: index_of(&board, Header::Cpu),
            pump: index_of(&board, Header::Pump),
        }
    }

    pub fn works(&self) -> bool {
        self.chip.is_some() || self.laptop.is_some()
    }

    pub fn read(&self) -> BoardFans {
        if let Some(laptop) = &self.laptop {
            return laptop.read();
        }
        let headers = [self.cpu, self.pump];
        let [cpu, pump] = self.chip.as_ref().map_or([None; 2], |chip| chip.speeds(headers));
        BoardFans { cpu, pump, in_laptop: self.in_laptop, ..Default::default() }
    }
}
