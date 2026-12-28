//! Reads any graphics card through the Windows graphics kernel, as Task Manager does.
//! It needs no library from the maker, which would cost far more memory.

use crate::features::format::product;
use std::mem::zeroed;
use std::time::Instant;
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Foundation::LUID;

pub const GIB: f64 = (1u64 << 30) as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl Maker {
    fn from_id(id: u32) -> Self {
        match id {
            0x10DE => Maker::Nvidia,
            0x1002 => Maker::Amd,
            0x8086 => Maker::Intel,
            _ => Maker::Other,
        }
    }
}

/// Which card to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one that games use: a separate card before a built-in one, then by memory.
    Main,
    Separate,
    BuiltIn,
}

/// Where a card is plugged in: bus, device and function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot(pub u32, pub u32, pub u32);

/// What every maker's driver tells Windows.
#[derive(Default)]
pub struct Vitals {
    pub celsius: Option<f64>,
    pub load: Option<f64>,
    pub memory_gib: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub max_fan_rpm: Option<f64>,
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
    /// The parts that draw and compute. Asking about the others is slow.
    engines: Vec<u32>,
    memory_segments: Vec<u32>,
    before: Option<(Instant, Vec<i64>)>,
    load: Option<f64>,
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
        Some(Card {
            name: product(&until_zero(&text.AdapterString)),
            maker,
            slot: Slot(place.BusNumber, place.DeviceNumber, place.FunctionNumber),
            built_in: kind & HYBRID_BUILT_IN != 0
                || (maker == Maker::Intel && place.BusNumber == 0)
                || memory < 1 << 30,
            memory,
            engines: (0..counts.NodeCount).filter(|node| adapter.counts_as_load(*node)).collect(),
            memory_segments: (0..counts.NbSegments).filter(|segment| adapter.is_own_memory(*segment)).collect(),
            before: None,
            load: None,
            adapter,
        })
    }

    /// `None` means that the card is gone, for example after a driver update.
    ///
    /// The load is slow to read here, and now and then very slow, so it is optional.
    /// Without it the last one stays, and the next one is the average since then.
    pub fn read(&mut self, with_load: bool) -> Option<Vitals> {
        if with_load {
            self.load = self.read_load()?;
        }
        let resident = self.memory_segments.iter().map(|s| Some(self.adapter.segment(*s)?.BytesResident));
        let resident: u64 = resident.sum::<Option<_>>()?;
        let mut vitals = Vitals { load: self.load, memory_gib: Some(resident as f64 / GIB), ..Default::default() };
        // Older drivers do not have these.
        if let Some(now) = self.adapter.info::<D3DKMT_ADAPTER_PERFDATA>(KMTQAITYPE_ADAPTERPERFDATA) {
            let tenths = |value: u32| (value > 0).then(|| f64::from(value) / 10.0);
            vitals.celsius = tenths(now.Temperature);
            vitals.power_share = tenths(now.Power).map(|percent| percent / 100.0);
            let limits = self.adapter.info::<D3DKMT_ADAPTER_PERFDATACAPS>(KMTQAITYPE_ADAPTERPERFDATA_CAPS);
            vitals.max_fan_rpm = limits.map(|l| f64::from(l.MaxFanRPM)).filter(|rpm| *rpm > 0.0);
            // Without a top speed, zero means "unknown" and not "standing still".
            let fan_rpm = Some(f64::from(now.FanRPM));
            vitals.fan_rpm = fan_rpm.filter(|rpm| *rpm > 0.0 || vitals.max_fan_rpm.is_some());
        }
        Some(vitals)
    }

    /// All parts that draw and compute share one clock.
    pub fn megahertz(&self) -> Option<f64> {
        let hertz = self.adapter.frequency(*self.engines.first()?)?;
        Some(hertz as f64 / 1e6)
    }

    /// The outer `None` means that the card is gone, the inner one that it is too early.
    #[allow(clippy::option_option)]
    fn read_load(&mut self) -> Option<Option<f64>> {
        let times = self.engines.iter().map(|e| self.adapter.running_time(*e)).collect::<Option<Vec<_>>>()?;
        let now = Instant::now();
        let before = self.before.replace((now, times.clone()));
        Some(before.and_then(|(then, before)| busiest(&before, &times, now.duration_since(then).as_secs_f64())))
    }
}

/// Percent of the time that the busiest engine worked, like Task Manager. Engine
/// times are in steps of 100 ns.
fn busiest(before: &[i64], now: &[i64], seconds: f64) -> Option<f64> {
    const SHORTEST: f64 = 0.05;
    let most = before.iter().zip(now).map(|(before, now)| now - before).max()?;
    (seconds >= SHORTEST).then(|| (most as f64 / 1e7 / seconds * 100.0).clamp(0.0, 100.0))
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
        assert_eq!(busiest(&[], &[], 1.0), None);
    }
}
