//! Load, power and fan speed of an AMD card, through the library in its driver. It is small,
//! and only loaded on a PC with such a card.

use super::card::Slot;
use crate::platform::Library;
use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr::null_mut;
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapAlloc};

type Context = *mut c_void;
type Allocate = extern "system" fn(i32) -> *mut c_void;
type Create = extern "C" fn(Allocate, i32, *mut Context) -> i32;
type Destroy = extern "C" fn(Context) -> i32;
type Count = extern "C" fn(Context, *mut i32) -> i32;
type List = extern "C" fn(Context, *mut AdapterInfo, i32) -> i32;
type Query = extern "C" fn(Context, i32, *mut Log) -> i32;

const FAN_RPM: usize = 14;
const FAN_PERCENT: usize = 15;
const GRAPHICS_LOAD: usize = 19;
const CHIP_POWER: usize = 23;
const GRAPHICS_POWER: usize = 30;
const BOARD_POWER: usize = 73;

#[repr(C)]
struct Log {
    size: i32,
    /// Whether a sensor exists, and its value.
    sensors: [[i32; 2]; 256],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AdapterInfo {
    size: i32,
    index: i32,
    id: [u8; 256],
    bus: i32,
    device: i32,
    function: i32,
    vendor: i32,
    names: [[u8; 256]; 2],
    present: i32,
    exists: i32,
    paths: [[u8; 256]; 3],
    display: i32,
}

#[derive(Clone, Copy, Default)]
pub struct AmdReading {
    pub load: Option<f64>,
    pub watts: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub fan_percent: Option<f64>,
}

pub struct AmdDriver {
    context: Context,
    index: i32,
    built_in: bool,
    query: Query,
    destroy: Destroy,
    /// Last, so it is unloaded after `destroy` was called.
    _library: Library,
}

// SAFETY: the context belongs to this value, which only one thread uses at a time.
unsafe impl Send for AmdDriver {}

extern "system" fn allocate(size: i32) -> *mut c_void {
    unsafe { HeapAlloc(GetProcessHeap(), 0, size.max(0) as usize) }
}

impl AmdDriver {
    pub fn open(slot: Slot, built_in: bool) -> Option<Self> {
        const ALL_ADAPTERS: i32 = 0;
        let library = Library::from_system("atiadlxx.dll")?;
        // SAFETY: the types follow AMD's public header.
        let (create, destroy, count, list, query): (Create, Destroy, Count, List, Query) = unsafe {
            (
                library.function(c"ADL2_Main_Control_Create")?,
                library.function(c"ADL2_Main_Control_Destroy")?,
                library.function(c"ADL2_Adapter_NumberOfAdapters_Get")?,
                library.function(c"ADL2_Adapter_AdapterInfo_Get")?,
                library.function(c"ADL2_New_QueryPMLogData_Get")?,
            )
        };
        let mut context = null_mut();
        if create(allocate, ALL_ADAPTERS, &mut context) != 0 {
            return None;
        }
        let mut driver = AmdDriver { context, index: 0, built_in, query, destroy, _library: library };
        driver.index = driver.find(slot, count, list)?;
        Some(driver)
    }

    /// The library lists a card once for every screen it can have.
    fn find(&self, slot: Slot, count: Count, list: List) -> Option<i32> {
        let mut total = 0;
        if count(self.context, &mut total) != 0 {
            return None;
        }
        let mut found: Vec<AdapterInfo> = vec![unsafe { zeroed() }; usize::try_from(total).ok()?];
        if list(self.context, found.as_mut_ptr(), size_of_val(found.as_slice()) as i32) != 0 {
            return None;
        }
        let place = |a: &AdapterInfo| Slot(a.bus as u32, a.device as u32, a.function as u32);
        found.iter().find(|a| place(a) == slot).map(|a| a.index)
    }

    pub fn read(&self) -> AmdReading {
        let mut log: Log = unsafe { zeroed() };
        log.size = size_of::<Log>() as i32;
        if (self.query)(self.context, self.index, &mut log) != 0 {
            return AmdReading::default();
        }
        let sensor = |which: usize| (log.sensors[which][0] != 0).then(|| f64::from(log.sensors[which][1]));
        AmdReading {
            load: sensor(GRAPHICS_LOAD),
            // For a built-in chip, "chip" means the whole CPU.
            watts: if self.built_in {
                sensor(GRAPHICS_POWER)
            } else {
                sensor(BOARD_POWER).or_else(|| sensor(CHIP_POWER))
            },
            fan_rpm: sensor(FAN_RPM),
            fan_percent: sensor(FAN_PERCENT),
        }
    }
}

impl Drop for AmdDriver {
    fn drop(&mut self) {
        (self.destroy)(self.context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_have_the_size_amd_documents() {
        assert_eq!(size_of::<AdapterInfo>(), 1572);
        assert_eq!(size_of::<Log>(), 2052);
    }
}
