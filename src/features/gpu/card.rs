//! Reads any graphics card through the Windows graphics kernel, as Task Manager does.
//! It needs no library from the maker, which would cost far more memory.

use super::{Kind, Maker, GIB};
use crate::features::format::product;
use crate::platform::Device;
use std::mem::zeroed;
use std::time::Instant;
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Foundation::LUID;

/// Where a card is plugged in: bus, device and function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot(pub u32, pub u32, pub u32);

impl Slot {
    /// As NVIDIA's tools want it, such as "0000:01:00.0".
    pub fn address(self) -> String {
        let Slot(bus, device, function) = self;
        format!("0000:{bus:02x}:{device:02x}.{function}")
    }
}

/// What every maker's driver tells Windows, and quickly.
#[derive(Default)]
pub struct Vitals {
    pub celsius: Option<f64>,
    pub fan_rpm: Option<f64>,
    /// Power as a part of the card's limit, from 0 to 1.
    pub power_share: Option<f64>,
}

pub struct Card {
    adapter: Adapter,
    pub name: String,
    pub maker: Maker,
    pub slot: Slot,
    /// Part of the CPU, and so part of the CPU's power too.
    pub built_in: bool,
    /// Its own memory, in bytes.
    pub memory: u64,
    pub max_fan_rpm: Option<f64>,
    pub can_sleep: bool,
    device: Option<Device>,
    /// The parts that draw and compute. Asking about the others is slow.
    engines: Vec<u32>,
    all_engines: u32,
    memory_segments: Vec<u32>,
    before: Option<(Instant, Vec<i64>)>,
}

impl Card {
    pub fn all() -> Vec<Card> {
        Adapter::all().into_iter().filter_map(Card::open).collect()
    }

    pub fn find(kind: Kind) -> Option<Card> {
        let fits = |card: &Card| match kind {
            Kind::Main => true,
            Kind::Separate => !card.built_in,
            Kind::BuiltIn => card.built_in,
        };
        Card::all().into_iter().filter(fits).max_by_key(|card| (!card.built_in, card.memory))
    }

    /// Whether there is built-in graphics besides a separate card.
    pub fn has_both_kinds() -> bool {
        let cards = Card::all();
        cards.iter().any(|card| card.built_in) && cards.iter().any(|card| !card.built_in)
    }

    fn open(adapter: Adapter) -> Option<Self> {
        const RENDERS: u32 = 1;
        const SOFTWARE: u32 = 1 << 2;
        const HYBRID_SEPARATE: u32 = 1 << 4;
        const HYBRID_BUILT_IN: u32 = 1 << 5;
        const VIRTUAL_DISPLAY: u32 = 1 << 6;
        let kind: D3DKMT_ADAPTERTYPE = adapter.info(KMTQAITYPE_ADAPTERTYPE)?;
        let kind = unsafe { kind.Anonymous.Value };
        if kind & RENDERS == 0 || kind & (SOFTWARE | VIRTUAL_DISPLAY) != 0 {
            return None;
        }
        let text: D3DKMT_ADAPTERREGISTRYINFO = adapter.info(KMTQAITYPE_ADAPTERREGISTRYINFO)?;
        let ids: D3DKMT_QUERY_DEVICE_IDS = adapter.info(KMTQAITYPE_PHYSICALADAPTERDEVICEIDS)?;
        let place: D3DKMT_ADAPTERADDRESS = adapter.info(KMTQAITYPE_ADAPTERADDRESS)?;
        let sizes: D3DKMT_SEGMENTSIZEINFO = adapter.info(KMTQAITYPE_GETSEGMENTSIZE)?;
        let counts = adapter.statistics(D3DKMT_QUERYSTATISTICS_ADAPTER, 0)?;
        let counts = unsafe { counts.QueryResult.AdapterInformation };
        let maker = Maker::from_id(ids.DeviceIds.VendorID);
        let memory = sizes.DedicatedVideoMemorySize;
        // Older drivers do not have these.
        let limits = adapter.info::<D3DKMT_ADAPTER_PERFDATACAPS>(KMTQAITYPE_ADAPTERPERFDATA_CAPS);
        let built_in =
            kind & HYBRID_BUILT_IN != 0 || (maker == Maker::Intel && place.BusNumber == 0) || memory < 1 << 30;
        Some(Card {
            name: product(&until_zero(&text.AdapterString)),
            maker,
            slot: Slot(place.BusNumber, place.DeviceNumber, place.FunctionNumber),
            built_in,
            memory,
            max_fan_rpm: limits.map(|limits| f64::from(limits.MaxFanRPM)).filter(|rpm| *rpm > 0.0),
            can_sleep: !built_in && kind & HYBRID_SEPARATE != 0,
            device: adapter.registry_path().and_then(|path| Device::from_registry_path(&path)),
            engines: (0..counts.NodeCount).filter(|node| adapter.counts_as_load(*node)).collect(),
            all_engines: counts.NodeCount,
            memory_segments: (0..counts.NbSegments).filter(|segment| adapter.is_own_memory(*segment)).collect(),
            before: None,
            adapter,
        })
    }

    /// Windows counts this itself, so a sleeping card is not asked.
    /// `None` means that the card is gone, for example after a driver update.
    pub fn memory_gib(&self) -> Option<f64> {
        let resident = self.memory_segments.iter().map(|s| Some(self.adapter.segment(*s)?.BytesResident));
        let resident: u64 = resident.sum::<Option<_>>()?;
        Some(resident as f64 / GIB)
    }

    /// Windows passes this question on to the card's driver.
    pub fn vitals(&self) -> Vitals {
        let mut vitals = Vitals::default();
        // Older drivers do not have these either.
        if let Some(now) = self.adapter.info::<D3DKMT_ADAPTER_PERFDATA>(KMTQAITYPE_ADAPTERPERFDATA) {
            let tenths = |value: u32| (value > 0).then(|| f64::from(value) / 10.0);
            vitals.celsius = tenths(now.Temperature);
            vitals.power_share = tenths(now.Power).map(|percent| percent / 100.0);
            // Without a top speed, zero means "unknown" and not "standing still".
            let fan_rpm = Some(f64::from(now.FanRPM));
            vitals.fan_rpm = fan_rpm.filter(|rpm| *rpm > 0.0 || self.max_fan_rpm.is_some());
        }
        vitals
    }

    pub fn is_asleep(&self) -> bool {
        !self.built_in && self.device.as_ref().is_some_and(Device::is_asleep)
    }

    /// All parts that draw and compute share one clock. In built-in graphics the others share it
    /// too, and idle Intel graphics only tells it for some of them.
    pub fn megahertz(&self) -> Option<f64> {
        let others = if self.built_in { 0..self.all_engines } else { 0..0 };
        let engines = self.engines.first().copied().into_iter().chain(others);
        let hertz = engines.into_iter().find_map(|engine| self.adapter.frequency(engine))?;
        Some(hertz as f64 / 1e6)
    }

    /// The average since the last time. `None` if that was only a moment ago, or too long ago to
    /// say anything about now. This is slow, and now and then very slow.
    pub fn load(&mut self) -> Option<f64> {
        let times = self.engines.iter().map(|e| self.adapter.running_time(*e)).collect::<Option<Vec<_>>>()?;
        let now = Instant::now();
        let (then, before) = self.before.replace((now, times.clone()))?;
        busiest(&before, &times, now.duration_since(then).as_secs_f64())
    }
}

/// Percent of the time that the busiest engine worked, like Task Manager. Engine
/// times are in steps of 100 ns.
fn busiest(before: &[i64], now: &[i64], seconds: f64) -> Option<f64> {
    const SHORTEST: f64 = 0.05;
    const LONGEST: f64 = 15.0;
    let most = before.iter().zip(now).map(|(before, now)| now - before).max()?;
    (SHORTEST..LONGEST).contains(&seconds).then(|| (most as f64 / 1e7 / seconds * 100.0).clamp(0.0, 100.0))
}

fn until_zero(text: &[u16]) -> String {
    String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or_default())
}

/// The kernel's handle to a card.
struct Adapter {
    handle: u32,
    id: LUID,
}

impl Adapter {
    fn all() -> Vec<Adapter> {
        let mut request = D3DKMT_ENUMADAPTERS2::default();
        // The first call only says how many there can be.
        if unsafe { D3DKMTEnumAdapters2(&mut request) } != 0 {
            return Vec::new();
        }
        let mut list = vec![D3DKMT_ADAPTERINFO::default(); request.NumAdapters as usize];
        request.pAdapters = list.as_mut_ptr();
        if unsafe { D3DKMTEnumAdapters2(&mut request) } != 0 {
            return Vec::new();
        }
        list.truncate(request.NumAdapters as usize);
        list.iter().map(|found| Adapter { handle: found.hAdapter, id: found.AdapterLuid }).collect()
    }

    /// `T` must be the structure that belongs to `question`. All of them are plain numbers.
    fn info<T: Copy>(&self, question: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
        let mut answer: T = unsafe { zeroed() };
        self.ask(question, &mut answer).then_some(answer)
    }

    fn ask<T: Copy>(&self, question: KMTQUERYADAPTERINFOTYPE, answer: &mut T) -> bool {
        let mut request = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.handle,
            Type: question,
            pPrivateDriverData: std::ptr::from_mut(answer).cast(),
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        unsafe { D3DKMTQueryAdapterInfo(&mut request) == 0 }
    }

    fn registry_path(&self) -> Option<String> {
        const MOST: usize = 512;
        let (mut text, mut length) = ([0u16; MOST], MOST as u32);
        let mut request = D3DKMT_QUERY_PHYSICAL_ADAPTER_PNP_KEY {
            PhysicalAdapterIndex: 0,
            PnPKeyType: D3DKMT_PNP_KEY_HARDWARE,
            pDest: text.as_mut_ptr(),
            pCchDest: &mut length,
        };
        self.ask(KMTQAITYPE_PHYSICALADAPTERPNPKEY, &mut request).then(|| until_zero(&text))
    }

    fn statistics(&self, kind: D3DKMT_QUERYSTATISTICS_TYPE, index: u32) -> Option<D3DKMT_QUERYSTATISTICS> {
        let mut request: D3DKMT_QUERYSTATISTICS = unsafe { zeroed() };
        request.Type = kind;
        request.AdapterLuid = self.id;
        // Every kind of question keeps its number in the same place.
        request.Anonymous.QueryNode.NodeId = index;
        // Windows writes the answer into the request, although the binding says `const`.
        (unsafe { D3DKMTQueryStatistics(std::ptr::from_mut(&mut request)) } == 0).then_some(request)
    }

    fn running_time(&self, node: u32) -> Option<i64> {
        let answer = self.statistics(D3DKMT_QUERYSTATISTICS_NODE, node)?;
        Some(unsafe { answer.QueryResult.NodeInformation.GlobalInformation.RunningTime })
    }

    /// In hertz.
    fn frequency(&self, node: u32) -> Option<u64> {
        let mut data = D3DKMT_NODE_PERFDATA { NodeOrdinal: node, ..Default::default() };
        self.ask(KMTQAITYPE_NODEPERFDATA, &mut data).then_some(data.Frequency).filter(|hertz| *hertz > 0)
    }

    fn segment(&self, segment: u32) -> Option<D3DKMT_QUERYSTATISTICS_SEGMENT_INFORMATION> {
        let answer = self.statistics(D3DKMT_QUERYSTATISTICS_SEGMENT, segment)?;
        Some(unsafe { answer.QueryResult.SegmentInformation })
    }

    /// An aperture is a window to the PC's own memory.
    fn is_own_memory(&self, segment: u32) -> bool {
        self.segment(segment).is_some_and(|s| s.Aperture == 0)
    }

    /// Makers name their compute engines themselves.
    fn counts_as_load(&self, node: u32) -> bool {
        let mut data: D3DKMT_NODEMETADATA = unsafe { zeroed() };
        data.NodeOrdinalAndAdapterIndex = node;
        if !self.ask(KMTQAITYPE_NODEMETADATA, &mut data) {
            return node == 0;
        }
        let name = data.NodeData.FriendlyName;
        let name = until_zero(&name);
        let kind = data.NodeData.EngineType;
        kind == DXGK_ENGINE_TYPE_3D
            || (kind == DXGK_ENGINE_TYPE_OTHER && (name.contains("Compute") || name.contains("3D")))
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.handle }) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_is_that_of_the_busiest_engine() {
        assert_eq!(busiest(&[0, 100], &[2_500_000, 5_000_100], 1.0), Some(50.0));
        assert_eq!(busiest(&[0], &[20_000_000], 1.0), Some(100.0));
        assert_eq!(busiest(&[0], &[1], 0.0), None);
        assert_eq!(busiest(&[0], &[36_000_000_000], 7_200.0), None, "half the time of a long game");
        assert_eq!(busiest(&[], &[], 1.0), None);
    }
}
