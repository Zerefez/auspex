//! Which programs play or record sound right now.

use super::com::{self, Base, Object, Out, Skipped, This};
use std::ffi::c_void;
use std::ptr::{from_ref, null};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows_sys::core::{GUID, HRESULT, PCWSTR};
use windows_sys::Win32::Foundation::{E_NOINTERFACE, S_OK};
use windows_sys::Win32::Media::Audio::{eAll, AudioSessionStateActive, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows_sys::Win32::System::Com::CLSCTX_ALL;

const DEVICES: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
#[repr(C)]
struct Devices {
    base: Base,
    list: unsafe extern "system" fn(This, i32, u32, Out) -> HRESULT,
    skipped: [Skipped; 2],
    tell: unsafe extern "system" fn(This, This) -> HRESULT,
    stop_telling: unsafe extern "system" fn(This, This) -> HRESULT,
}

#[repr(C)]
struct List {
    base: Base,
    count: unsafe extern "system" fn(This, *mut u32) -> HRESULT,
    item: unsafe extern "system" fn(This, u32, Out) -> HRESULT,
}

#[repr(C)]
struct Device {
    base: Base,
    activate: unsafe extern "system" fn(This, *const GUID, u32, *const c_void, Out) -> HRESULT,
}

const SESSIONS: GUID = GUID::from_u128(0x77aa99a0_1bd6_484f_8bc7_2c654c9a9b6f);
#[repr(C)]
struct Sessions {
    base: Base,
    skipped: [Skipped; 2],
    list: unsafe extern "system" fn(This, Out) -> HRESULT,
}

/// One program on one device.
const SESSION: GUID = GUID::from_u128(0xbfb7ff88_7239_4fc9_8fa2_07c950be9c6d);
#[repr(C)]
struct Session {
    base: Base,
    state: unsafe extern "system" fn(This, *mut i32) -> HRESULT,
    skipped: [Skipped; 10],
    process: unsafe extern "system" fn(This, *mut u32) -> HRESULT,
}

impl Object<List> {
    fn items<T>(&self) -> impl Iterator<Item = Object<T>> + '_ {
        let mut count = 0;
        unsafe { (self.table().count)(self.this(), &mut count) };
        (0..count).filter_map(|i| unsafe { Object::from(|out| (self.table().item)(self.this(), i, out)) })
    }
}

/// Asks who plays or records. Windows takes long to list the devices, so this keeps them until
/// one of them comes or goes. After any failure it starts anew the next time, since the sound
/// service of Windows may have restarted and forgotten this.
#[derive(Default)]
pub struct Listener {
    source: Option<Source>,
    devices: Vec<Object<Device>>,
    /// How many changes there had been, and when.
    listed: Option<(u32, Instant)>,
}

impl Listener {
    /// The numbers of the processes. Empty if nothing plays, or on a PC without sound.
    pub fn active(&mut self) -> Vec<u32> {
        com::use_on_this_thread();
        if self.source.is_none() {
            self.source = Source::open();
        }
        let Some(source) = &self.source else { return Vec::new() };
        if !source.is_current(self.listed) {
            // Before the list, so that a change in the meantime is not missed.
            let now = (CHANGES.load(Ordering::Acquire), Instant::now());
            let Some(devices) = source.devices() else {
                *self = Listener::default();
                return Vec::new();
            };
            (self.listed, self.devices) = (Some(now), devices);
        }
        let (mut active, mut failed) = (Vec::new(), false);
        for device in &self.devices {
            let activate =
                |out| unsafe { (device.table().activate)(device.this(), &SESSIONS, CLSCTX_ALL, null(), out) };
            let Some(sessions) = (unsafe { Object::<Sessions>::from(activate) }) else {
                failed = true;
                continue;
            };
            let list = unsafe { Object::<List>::from(|out| (sessions.table().list)(sessions.this(), out)) };
            let sessions = list.iter().flat_map(|list| list.items::<Base>());
            active.extend(sessions.filter_map(|session| active_process(&session)));
        }
        if failed {
            *self = Listener::default();
        }
        active
    }
}

/// Where the devices come from.
struct Source {
    all: Object<Devices>,
    /// Whether Windows says when a device comes or goes.
    tells: bool,
}

impl Source {
    fn open() -> Option<Self> {
        let all = unsafe { Object::<Devices>::create(&MMDeviceEnumerator, &DEVICES) }?;
        let tells = unsafe { (all.table().tell)(all.this(), WATCHER.this()) } >= 0;
        Some(Source { all, tells })
    }

    fn is_current(&self, listed: Option<(u32, Instant)>) -> bool {
        /// In case that Windows ever forgets to tell. Nobody may be paused while it plays.
        const LONGEST: Duration = Duration::from_secs(60);
        self.tells
            && listed.is_some_and(|(changes, at)| changes == CHANGES.load(Ordering::Acquire) && at.elapsed() < LONGEST)
    }

    /// `None` if Windows did not answer, which is not the same as no device.
    fn devices(&self) -> Option<Vec<Object<Device>>> {
        let list = |out| unsafe { (self.all.table().list)(self.all.this(), eAll, DEVICE_STATE_ACTIVE, out) };
        unsafe { Object::<List>::from(list) }.map(|list| list.items().collect())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if self.tells {
            unsafe { (self.all.table().stop_telling)(self.all.this(), WATCHER.this()) };
        }
    }
}

/// How often a device has come or gone since Zervitor started.
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// What Windows calls when something about the devices changes, on a thread of its own. It is
/// always there, so nobody has to count who uses it.
static WATCHER: Watcher = Watcher(&WatcherTable {
    query: give_watcher,
    add_reference: count_nothing,
    release: count_nothing,
    state_changed: on_state,
    added: on_device,
    removed: on_device,
    default_changed: on_default,
    property_changed: on_property,
});

#[repr(C)]
struct Watcher(&'static WatcherTable);

impl Watcher {
    fn this(&'static self) -> This {
        from_ref(self).cast_mut().cast()
    }
}

const ANY_OBJECT: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const WATCHER_ID: GUID = GUID::from_u128(0x7991eec9_7e89_4d85_8390_6c703cec60c0);
#[repr(C)]
struct WatcherTable {
    query: unsafe extern "system" fn(This, *const GUID, Out) -> HRESULT,
    add_reference: extern "system" fn(This) -> u32,
    release: extern "system" fn(This) -> u32,
    state_changed: extern "system" fn(This, PCWSTR, u32) -> HRESULT,
    added: extern "system" fn(This, PCWSTR) -> HRESULT,
    removed: extern "system" fn(This, PCWSTR) -> HRESULT,
    default_changed: extern "system" fn(This, i32, i32, PCWSTR) -> HRESULT,
    property_changed: extern "system" fn(This, PCWSTR, Property) -> HRESULT,
}

/// Not used, but its size matters to 32-bit Windows.
#[repr(C)]
struct Property(GUID, u32);

extern "system" fn on_device(_: This, _device: PCWSTR) -> HRESULT {
    CHANGES.fetch_add(1, Ordering::Release);
    S_OK
}

extern "system" fn on_state(this: This, device: PCWSTR, _state: u32) -> HRESULT {
    on_device(this, device)
}

/// All devices are asked, so it does not matter which one is the usual one.
extern "system" fn on_default(_: This, _flow: i32, _role: i32, _device: PCWSTR) -> HRESULT {
    S_OK
}

extern "system" fn on_property(_: This, _device: PCWSTR, _property: Property) -> HRESULT {
    S_OK
}

extern "system" fn count_nothing(_: This) -> u32 {
    1
}

unsafe extern "system" fn give_watcher(this: This, wanted: *const GUID, out: Out) -> HRESULT {
    let is = |id: &GUID| {
        let wanted = &*wanted;
        (wanted.data1, wanted.data2, wanted.data3, wanted.data4) == (id.data1, id.data2, id.data3, id.data4)
    };
    let fits = is(&ANY_OBJECT) || is(&WATCHER_ID);
    *out = if fits { this } else { std::ptr::null_mut() };
    if fits {
        S_OK
    } else {
        E_NOINTERFACE
    }
}

fn active_process(session: &Object<Base>) -> Option<u32> {
    let session = unsafe { session.query::<Session>(&SESSION) }?;
    let (mut state, mut process) = (0, 0);
    unsafe {
        (session.table().state)(session.this(), &mut state);
        (session.table().process)(session.this(), &mut process);
    }
    (state == AudioSessionStateActive && process != 0).then_some(process)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_makes_the_list_of_devices_old() {
        let mut listener = Listener::default();
        listener.active();
        // There may be no sound at all where this runs.
        if listener.listed.is_none() || listener.source.as_ref().is_none_or(|source| !source.tells) {
            return;
        }
        let source = listener.source.as_ref().unwrap();
        let now = Some((CHANGES.load(Ordering::Acquire), Instant::now()));
        assert!(source.is_current(now) && !source.is_current(None));
        on_device(WATCHER.this(), null());
        assert!(!source.is_current(now));
        let old = listener.listed;
        listener.active();
        assert!(listener.listed != old);
    }

    #[test]
    fn windows_gets_only_what_it_may_call() {
        let ask = |id: &GUID| {
            let mut out = std::ptr::null_mut();
            (unsafe { give_watcher(WATCHER.this(), id, &mut out) }, out)
        };
        assert_eq!([ask(&ANY_OBJECT), ask(&WATCHER_ID)], [(S_OK, WATCHER.this()); 2]);
        assert_eq!(ask(&SESSION), (E_NOINTERFACE, std::ptr::null_mut()));
    }
}
