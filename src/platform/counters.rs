//! Numbers that Windows itself keeps, by the English names of its performance counters.

use super::{wide, Library};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PDH_MORE_DATA,
};

type OpenQuery = unsafe extern "system" fn(PCWSTR, usize, *mut PDH_HQUERY) -> u32;
type AddCounter = unsafe extern "system" fn(PDH_HQUERY, PCWSTR, usize, *mut PDH_HCOUNTER) -> u32;
type Collect = unsafe extern "system" fn(PDH_HQUERY) -> u32;
type Format =
    unsafe extern "system" fn(PDH_HCOUNTER, PDH_FMT, *mut u32, *mut u32, *mut PDH_FMT_COUNTERVALUE_ITEM_W) -> u32;

/// `PDH_FMT_NOCAP100`, which windows-sys leaves out. Without it nothing gets above 100 %.
const NOT_CAPPED: PDH_FMT = 0x8000;

/// The values are averages since the reading before, so after a longer break they are old.
const LONGEST_GAP: Duration = Duration::from_secs(5);

/// The name of each part that Windows counts, such as a processor, and its value.
pub type Values = Vec<(String, f64)>;

/// Counters that are read together.
pub struct Counters {
    query: PDH_HQUERY,
    counters: Vec<PDH_HCOUNTER>,
    last: Option<Instant>,
    collect: Collect,
    format: Format,
    close: Collect,
    /// Last, so it is unloaded after `close` was called. Few PCs need it, so it isn't linked.
    _library: Library,
}

impl Counters {
    /// Nothing if this Windows lacks one of them.
    pub fn open(paths: &[&str]) -> Option<Self> {
        let library = Library::from_system("pdh.dll")?;
        // SAFETY: the types follow the Windows headers.
        let (open, add, collect, format, close) = unsafe {
            (
                library.function::<OpenQuery>(c"PdhOpenQueryW")?,
                library.function::<AddCounter>(c"PdhAddEnglishCounterW")?,
                library.function::<Collect>(c"PdhCollectQueryData")?,
                library.function::<Format>(c"PdhGetFormattedCounterArrayW")?,
                library.function::<Collect>(c"PdhCloseQuery")?,
            )
        };
        let mut query = null_mut();
        if unsafe { open(null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut all = Counters { query, counters: Vec::new(), last: None, collect, format, close, _library: library };
        for path in paths {
            let mut counter = null_mut();
            if unsafe { add(query, wide(path).as_ptr(), 0, &mut counter) } != 0 {
                return None;
            }
            all.counters.push(counter);
        }
        Some(all)
    }

    /// The values of each counter, in the order they were opened with. Nothing the first time
    /// and after a break.
    pub fn read(&mut self) -> Option<Vec<Values>> {
        if unsafe { (self.collect)(self.query) } != 0 {
            self.last = None;
            return None;
        }
        self.last.replace(Instant::now()).filter(|before| before.elapsed() < LONGEST_GAP)?;
        Some(self.counters.iter().map(|counter| self.values(*counter)).collect())
    }

    fn values(&self, counter: PDH_HCOUNTER) -> Values {
        let (mut bytes, mut count) = (0, 0);
        let kind = PDH_FMT_DOUBLE | NOT_CAPPED;
        if unsafe { (self.format)(counter, kind, &mut bytes, &mut count, null_mut()) } != PDH_MORE_DATA {
            return Values::new();
        }
        // The names are behind the items, in the same memory.
        let room = (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
        let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); room];
        if unsafe { (self.format)(counter, kind, &mut bytes, &mut count, items.as_mut_ptr()) } != 0 {
            return Values::new();
        }
        let valid = |item: &&PDH_FMT_COUNTERVALUE_ITEM_W| {
            matches!(item.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)
        };
        // SAFETY: Windows filled in `count` items as numbers, and `items` still holds the names.
        let read =
            |item: &PDH_FMT_COUNTERVALUE_ITEM_W| unsafe { (text(item.szName), item.FmtValue.Anonymous.doubleValue) };
        items.iter().take(count as usize).filter(valid).map(read).collect()
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { (self.close)(self.query) };
    }
}

/// # Safety
/// `start` must point to text that ends with a zero.
unsafe fn text(start: PCWSTR) -> String {
    let length = (0..).take_while(|i| *start.add(*i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(start, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_needs_two_readings() {
        // Has a value for every processor, also for those that are asleep.
        let mut counters = Counters::open(&[r"\Processor Information(*)\Processor Frequency"]).unwrap();
        assert!(counters.read().is_none());
        let values = counters.read().unwrap().remove(0);
        assert!(values.iter().any(|(name, _)| name == "0,0"), "{values:?}");
    }

    #[test]
    fn a_value_from_before_a_break_is_left_out() {
        let mut counters = Counters::open(&[r"\Processor Information(*)\Processor Frequency"]).unwrap();
        counters.read();
        counters.last = Instant::now().checked_sub(LONGEST_GAP);
        assert!(counters.read().is_none());
        assert!(counters.read().is_some());
    }

    #[test]
    fn an_unknown_counter_is_not_an_error() {
        assert!(Counters::open(&[r"\No Such Thing(*)\Power"]).is_none());
    }
}
