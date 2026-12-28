//! Which programs play or record sound right now.

use super::com::{self, Base, Object, Out, Skipped, This};
use std::ffi::c_void;
use std::ptr::null;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Media::Audio::{eAll, AudioSessionStateActive, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows_sys::Win32::System::Com::CLSCTX_ALL;

const DEVICES: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
#[repr(C)]
struct Devices {
    base: Base,
    list: unsafe extern "system" fn(This, i32, u32, Out) -> HRESULT,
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

/// The numbers of the processes. Empty if nothing plays, or on a PC without sound.
pub fn active() -> Vec<u32> {
    com::use_on_this_thread();
    let Some(devices) = (unsafe { Object::<Devices>::create(&MMDeviceEnumerator, &DEVICES) }) else {
        return Vec::new();
    };
    let list = |out| unsafe { (devices.table().list)(devices.this(), eAll, DEVICE_STATE_ACTIVE, out) };
    let mut active = Vec::new();
    for device in unsafe { Object::<List>::from(list) }.iter().flat_map(|list| list.items::<Device>()) {
        let activate = |out| unsafe { (device.table().activate)(device.this(), &SESSIONS, CLSCTX_ALL, null(), out) };
        let Some(sessions) = (unsafe { Object::<Sessions>::from(activate) }) else { continue };
        let list = unsafe { Object::<List>::from(|out| (sessions.table().list)(sessions.this(), out)) };
        active.extend(list.iter().flat_map(|list| list.items::<Base>()).filter_map(|session| active_process(&session)));
    }
    active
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
