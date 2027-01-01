//! Who plays or records, asked of the sound server the way PulseAudio began it. PipeWire
//! answers the same way.

use super::Library;
use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// No sound server takes longer, unless it hangs.
const PATIENCE: Duration = Duration::from_millis(300);

/// What follows `c_int` in both of the lists below, up to the properties. Only the sizes matter.
#[repr(C)]
struct Format {
    sample: [u32; 3],
    channels: [u32; 33],
}

#[repr(C)]
struct Playing {
    _index: u32,
    _name: *const c_char,
    _numbers: [u32; 3],
    _format: Format,
    _volume: [u32; 33],
    _delays: [u64; 2],
    _texts: [*const c_char; 2],
    _is_muted: c_int,
    properties: *const c_void,
    is_waiting: c_int,
}

#[repr(C)]
struct Recording {
    _index: u32,
    _name: *const c_char,
    _numbers: [u32; 3],
    _format: Format,
    _delays: [u64; 2],
    _texts: [*const c_char; 2],
    properties: *const c_void,
    is_waiting: c_int,
}

type OnPlaying = extern "C" fn(*mut c_void, *const Playing, c_int, *mut c_void);
type OnRecording = extern "C" fn(*mut c_void, *const Recording, c_int, *mut c_void);

struct Pulse {
    loop_new: unsafe extern "C" fn() -> *mut c_void,
    loop_free: unsafe extern "C" fn(*mut c_void),
    loop_api: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    loop_prepare: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    loop_poll: unsafe extern "C" fn(*mut c_void) -> c_int,
    loop_dispatch: unsafe extern "C" fn(*mut c_void) -> c_int,
    context_new: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    context_connect: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *const c_void) -> c_int,
    context_state: unsafe extern "C" fn(*mut c_void) -> c_int,
    context_disconnect: unsafe extern "C" fn(*mut c_void),
    context_unref: unsafe extern "C" fn(*mut c_void),
    list_playing: unsafe extern "C" fn(*mut c_void, OnPlaying, *mut c_void) -> *mut c_void,
    list_recording: unsafe extern "C" fn(*mut c_void, OnRecording, *mut c_void) -> *mut c_void,
    operation_unref: unsafe extern "C" fn(*mut c_void),
    property: unsafe extern "C" fn(*const c_void, *const c_char) -> *const c_char,
    _library: Library,
}

// SAFETY: it only has addresses of functions, and each use has a connection of its own.
unsafe impl Sync for Pulse {}

impl Pulse {
    fn find() -> Option<&'static Self> {
        static PULSE: OnceLock<Option<Pulse>> = OnceLock::new();
        PULSE.get_or_init(Self::load).as_ref()
    }

    fn load() -> Option<Self> {
        let library = Library::from_system(c"libpulse.so.0")?;
        // SAFETY: these are the types from pulse/mainloop.h, context.h, introspect.h and proplist.h.
        unsafe {
            Some(Pulse {
                loop_new: library.function(c"pa_mainloop_new")?,
                loop_free: library.function(c"pa_mainloop_free")?,
                loop_api: library.function(c"pa_mainloop_get_api")?,
                loop_prepare: library.function(c"pa_mainloop_prepare")?,
                loop_poll: library.function(c"pa_mainloop_poll")?,
                loop_dispatch: library.function(c"pa_mainloop_dispatch")?,
                context_new: library.function(c"pa_context_new")?,
                context_connect: library.function(c"pa_context_connect")?,
                context_state: library.function(c"pa_context_get_state")?,
                context_disconnect: library.function(c"pa_context_disconnect")?,
                context_unref: library.function(c"pa_context_unref")?,
                list_playing: library.function(c"pa_context_get_sink_input_info_list")?,
                list_recording: library.function(c"pa_context_get_source_output_info_list")?,
                operation_unref: library.function(c"pa_operation_unref")?,
                property: library.function(c"pa_proplist_gets")?,
                _library: library,
            })
        }
    }

    /// Lets the library work until `is_done`. Whether that came in time.
    fn run(&self, main_loop: *mut c_void, until: Instant, is_done: impl Fn() -> bool) -> bool {
        const MICROSECONDS: c_int = 20_000;
        while !is_done() {
            let has_failed = unsafe {
                (self.loop_prepare)(main_loop, MICROSECONDS) < 0
                    || (self.loop_poll)(main_loop) < 0
                    || (self.loop_dispatch)(main_loop) < 0
            };
            if has_failed || Instant::now() >= until {
                return false;
            }
        }
        true
    }
}

/// What the lists are gathered in.
struct Found {
    property: unsafe extern "C" fn(*const c_void, *const c_char) -> *const c_char,
    processes: HashSet<u32>,
    lists_left: u32,
}

impl Found {
    /// # Safety
    /// `found` must come from `active`, and `properties` from the library.
    unsafe fn add(found: *mut c_void, properties: Option<(*const c_void, c_int)>) {
        const PROCESS: &CStr = c"application.process.id";
        let found = &mut *found.cast::<Found>();
        let Some((properties, is_waiting)) = properties else {
            found.lists_left = found.lists_left.saturating_sub(1);
            return;
        };
        let process = (found.property)(properties, PROCESS.as_ptr());
        if is_waiting == 0 && !process.is_null() {
            found.processes.extend(CStr::from_ptr(process).to_str().ok().and_then(|text| text.parse::<u32>().ok()));
        }
    }
}

extern "C" fn on_playing(_: *mut c_void, one: *const Playing, _: c_int, found: *mut c_void) {
    unsafe { Found::add(found, one.as_ref().map(|one| (one.properties, one.is_waiting))) };
}

extern "C" fn on_recording(_: *mut c_void, one: *const Recording, _: c_int, found: *mut c_void) {
    unsafe { Found::add(found, one.as_ref().map(|one| (one.properties, one.is_waiting))) };
}

/// The processes that play or record now, by the numbers that they see themselves.
pub fn active() -> HashSet<u32> {
    Pulse::find().map(ask).unwrap_or_default()
}

fn ask(pulse: &Pulse) -> HashSet<u32> {
    const NO_START: c_int = 1;
    const READY: c_int = 4;
    let until = Instant::now() + PATIENCE;
    let mut found = Found { property: pulse.property, processes: HashSet::new(), lists_left: 2 };
    // SAFETY: everything is used in the order that the library wants, and freed once at the end,
    // after which it does not know `found` any more.
    unsafe {
        let main_loop = (pulse.loop_new)();
        let context = (pulse.context_new)((pulse.loop_api)(main_loop), c"Zervitor".as_ptr());
        let state = || (pulse.context_state)(context);
        let is_settled = || state() >= READY;
        let is_ready = (pulse.context_connect)(context, null(), NO_START, null()) >= 0
            && pulse.run(main_loop, until, is_settled)
            && state() == READY;
        if is_ready {
            let to: *mut c_void = (&raw mut found).cast();
            let asked =
                [(pulse.list_playing)(context, on_playing, to), (pulse.list_recording)(context, on_recording, to)];
            let lists_left = &raw const found.lists_left;
            pulse.run(main_loop, until, || lists_left.read() == 0);
            asked.into_iter().filter(|it| !it.is_null()).for_each(|it| (pulse.operation_unref)(it));
        }
        (pulse.context_disconnect)(context);
        (pulse.context_unref)(context);
        (pulse.loop_free)(main_loop);
    }
    found.processes
}
