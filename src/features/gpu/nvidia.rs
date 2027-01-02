//! What Windows does not know about an NVIDIA card, or is slow to tell.
//!
//! The usual library for this, NVML, takes 20 MB. NVAPI is small and has the load.
//! Only on laptops where Windows does not know the power, NVML is loaded while the card is awake.
//! The power limit only comes from `nvidia-smi`, which runs once and is gone again.

use super::card::Slot;
use crate::platform::{paths, Library};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr::null_mut;

/// Finds a function by the number it has in NVIDIA's public `nvapi_interface.h`.
type Find = extern "C" fn(u32) -> *const c_void;
type Simple = extern "C" fn() -> i32;
type ListCards = extern "C" fn(*mut [Handle; MOST_CARDS], *mut u32) -> i32;
type BusOf = extern "C" fn(Handle, *mut u32) -> i32;
type LoadOf = extern "C" fn(Handle, *mut Loads) -> i32;
type Handle = *mut c_void;

const LIBRARY: &str = if cfg!(target_pointer_width = "64") { "nvapi64.dll" } else { "nvapi.dll" };
const MOST_CARDS: usize = 64;

#[repr(C)]
struct Loads {
    version: u32,
    flags: u32,
    /// Whether it exists, and percent. The first is the graphics engine.
    engines: [[u32; 2]; 8],
}

pub struct NvidiaDriver {
    card: Handle,
    load: LoadOf,
    unload: Simple,
    /// Last, so it is unloaded after `unload` was called.
    _library: Library,
}

// SAFETY: the handle is only a name for the card, and one thread uses it at a time.
unsafe impl Send for NvidiaDriver {}

impl NvidiaDriver {
    pub fn open(slot: Slot) -> Option<Self> {
        let library = Library::from_system(LIBRARY)?;
        // SAFETY: the numbers and types follow NVIDIA's public headers.
        let (start, unload, list, bus_of, load) = unsafe {
            let find: Find = library.function(c"nvapi_QueryInterface")?;
            (
                numbered::<Simple>(find, 0x0150_E828)?,
                numbered::<Simple>(find, 0xD22B_DD7E)?,
                numbered::<ListCards>(find, 0xE5AC_921F)?,
                numbered::<BusOf>(find, 0x1BE0_B8E5)?,
                numbered::<LoadOf>(find, 0x60DE_D2ED)?,
            )
        };
        if start() != 0 {
            return None;
        }
        let mut driver = NvidiaDriver { card: null_mut(), load, unload, _library: library };
        let (mut cards, mut count) = ([null_mut(); MOST_CARDS], 0);
        if list(&mut cards, &mut count) != 0 {
            return None;
        }
        driver.card = cards.into_iter().take(count as usize).find(|card| {
            let mut bus = 0;
            bus_of(*card, &mut bus) == 0 && bus == slot.0
        })?;
        Some(driver)
    }

    pub fn load(&self) -> Option<f64> {
        const VERSION: u32 = 1 << 16;
        let mut loads = Loads { version: VERSION | size_of::<Loads>() as u32, flags: 0, engines: [[0; 2]; 8] };
        let ok = (self.load)(self.card, &mut loads) == 0;
        let [exists, percent] = loads.engines[0];
        (ok && exists != 0).then(|| f64::from(percent))
    }
}

impl Drop for NvidiaDriver {
    fn drop(&mut self) {
        (self.unload)();
    }
}

/// # Safety
/// `F` must be the type of the function with this number.
unsafe fn numbered<F: Copy>(find: Find, number: u32) -> Option<F> {
    let found = find(number);
    assert_eq!(size_of::<F>(), size_of_val(&found));
    (!found.is_null()).then(|| std::mem::transmute_copy(&found))
}

/// The watts that Windows calls 100 %.
pub fn full_power(slot: Slot, share: f64) -> Option<f64> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new(paths::system_folder().join("nvidia-smi.exe"))
        .arg(format!("--id={}", slot.address()))
        .args(["--query-gpu=power.draw,power.limit,power.default_limit", "--format=csv,noheader,nounits"])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    from_answer(&String::from_utf8_lossy(&output.stdout), share)
}

/// A changed limit leaves two candidates, and what the card draws right now tells which
/// one it is. Laptops often have no limit at all, and then the draw has to do.
fn from_answer(answer: &str, share: f64) -> Option<f64> {
    let mut watts = answer.trim().split(',').map(|n| n.trim().parse::<f64>().ok());
    let estimate = watts.next().flatten().filter(|_| share > 0.0).map(|draw| draw / share);
    let limits = watts.flatten();
    match estimate {
        Some(estimate) => {
            limits.min_by(|a, b| (a - estimate).abs().total_cmp(&(b - estimate).abs())).or(Some(estimate))
        }
        None => limits.into_iter().next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_structure_has_the_size_nvidia_documents() {
        assert_eq!(size_of::<Loads>(), 72);
    }

    #[test]
    fn full_power_is_the_limit_that_fits() {
        assert_eq!(from_answer("34.13, 250.00, 250.00\r\n", 0.137), Some(250.0));
        assert_eq!(from_answer("100.0, 200.00, 250.00", 0.398), Some(250.0));
        assert_eq!(from_answer("100.0, 200.00, 250.00", 0.502), Some(200.0));
        assert_eq!(from_answer("20.0, [N/A], [N/A]", 0.25), Some(80.0));
        assert_eq!(from_answer("[N/A], 250.00, 250.00", 0.1), Some(250.0));
        assert_eq!(from_answer("No devices were found", 0.1), None);
    }
}
