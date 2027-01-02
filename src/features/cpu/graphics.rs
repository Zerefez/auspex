//! The graphics built into an Intel chip. Its own driver tells neither its temperature nor its
//! power, but the chip around it does.

use super::registers::GraphicsTemperature;
use crate::platform::{BusLock, PawnIo};

const MODULE: &[u8] = include_bytes!("../../../modules/IntelMCHBAR.bin");

/// Another tool can be in the way for a moment, but a module that refuses this chip always will.
const TRIES: u32 = 3;

pub struct Thermometer {
    /// Nothing if Intel doesn't say where this chip keeps it.
    place: Option<GraphicsTemperature>,
    pawn: Option<PawnIo>,
    tries_left: u32,
}

impl Thermometer {
    /// Costs nothing until it is read.
    pub fn new(model: u32) -> Self {
        Thermometer { place: GraphicsTemperature::of(model), pawn: None, tries_left: TRIES }
    }

    pub fn celsius(&mut self, max_celsius: f64) -> Option<f64> {
        let place = self.place?;
        if self.pawn.is_none() && self.tries_left > 0 {
            self.tries_left -= 1;
            self.pawn = load();
        }
        let raw = self.pawn.as_ref()?.get("ioctl_read_dword", &[place.address()])?;
        place.celsius(raw as u32, max_celsius)
    }
}

/// While it loads, the module asks the PCI bus where the registers are.
fn load() -> Option<PawnIo> {
    let pci = BusLock::pci()?;
    let _bus = pci.take()?;
    PawnIo::load(MODULE).ok()
}
