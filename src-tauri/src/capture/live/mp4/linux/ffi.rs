//! The small part of the GStreamer 1.x C ABI needed by the recording worker.
use std::{
    ffi::{c_char, c_int, c_uint, c_void, CStr},
    ptr,
    sync::OnceLock,
};

pub(super) type Ptr = *mut c_void;

#[repr(C)]
pub(super) struct GError {
    domain: u32,
    code: c_int,
    message: *mut c_char,
}

// GST_BUFFER_{PTS,DTS,DURATION} and GST_MESSAGE_TYPE are C macros, not
// exported functions. Mirror only the public prefixes from gstminiobject.h,
// gstbuffer.h and gstmessage.h. GType is pointer-sized on Linux.
#[repr(C)]
struct MiniObject {
    type_id: usize,
    refcount: c_int,
    lockstate: c_int,
    flags: c_uint,
    copy: Ptr,
    dispose: Ptr,
    free: Ptr,
    priv_uint: c_uint,
    priv_pointer: Ptr,
}

#[repr(C)]
pub(super) struct Buffer {
    mini_object: MiniObject,
    pool: Ptr,
    pub(super) pts: u64,
    pub(super) dts: u64,
    pub(super) duration: u64,
}

#[repr(C)]
pub(super) struct Message {
    mini_object: MiniObject,
    pub(super) kind: c_uint,
}

macro_rules! functions {
    ($($name:ident: ($($arg:ty),*) $(-> $ret:ty)?;)+) => {
        pub(super) struct Api {
            $(pub(super) $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+
        }

        impl Api {
            unsafe fn resolve(library: Ptr) -> Result<Self, String> {
                Ok(Self {
                    $($name: {
                        let name = concat!(stringify!($name), "\0");
                        let symbol = unsafe { libc::dlsym(library, name.as_ptr().cast()) };
                        if symbol.is_null() {
                            return Err(concat!("Missing GStreamer symbol: ", stringify!($name)).into());
                        }
                        // SAFETY: POSIX dlsym; signatures below match the 1.x headers.
                        unsafe {
                            std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(symbol)
                        }
                    },)+
                })
            }
        }
    };
}

functions! {
    gst_init_check: (*mut c_int, *mut *mut *mut c_char, *mut *mut GError) -> c_int;
    gst_element_factory_find: (*const c_char) -> Ptr;
    gst_parse_launch: (*const c_char, *mut *mut GError) -> Ptr;
    gst_bin_get_by_name: (Ptr, *const c_char) -> Ptr;
    gst_element_get_bus: (Ptr) -> Ptr;
    gst_element_set_state: (Ptr, c_int) -> c_int;
    gst_bus_timed_pop_filtered: (Ptr, u64, c_uint) -> *mut Message;
    gst_message_parse_error: (*mut Message, *mut *mut GError, *mut *mut c_char);
    gst_buffer_new_allocate: (Ptr, usize, Ptr) -> *mut Buffer;
    gst_buffer_fill: (*mut Buffer, usize, *const c_void, usize) -> usize;
    gst_app_src_get_current_level_bytes: (Ptr) -> u64;
    gst_app_src_push_buffer: (Ptr, *mut Buffer) -> c_int;
    gst_app_src_end_of_stream: (Ptr) -> c_int;
    gst_object_unref: (Ptr);
    gst_mini_object_ref: (Ptr) -> Ptr;
    gst_mini_object_unref: (Ptr);
    g_error_free: (*mut GError);
}

impl Api {
    pub(super) fn get() -> Result<&'static Self, String> {
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        API.get_or_init(Self::load).as_ref().map_err(Clone::clone)
    }

    fn load() -> Result<Self, String> {
        // On Linux dlsym also searches libgstapp's dependencies (core and GLib).
        // Pin one handle once initialized: GTypes and plugins are process-wide,
        // potentially shared with WebKit. Never call gst_deinit on their behalf.
        unsafe {
            let library = libc::dlopen(
                c"libgstapp-1.0.so.0".as_ptr(),
                libc::RTLD_NOW | libc::RTLD_LOCAL,
            );
            if library.is_null() {
                return Err("GStreamer 1.x with libgstapp is unavailable".into());
            }
            let api = Self::resolve(library).inspect_err(|_| {
                libc::dlclose(library);
            })?;
            let mut error = ptr::null_mut();
            if (api.gst_init_check)(ptr::null_mut(), ptr::null_mut(), &mut error) == 0 {
                return Err(api.take_error(error));
            }
            Ok(api)
        }
    }

    pub(super) fn has_element(&self, name: &CStr) -> bool {
        unsafe {
            let factory = (self.gst_element_factory_find)(name.as_ptr());
            if factory.is_null() {
                return false;
            }
            (self.gst_object_unref)(factory);
            true
        }
    }

    /// # Safety
    /// Pass null or transfer one live GError returned by GStreamer.
    pub(super) unsafe fn take_error(&self, error: *mut GError) -> String {
        if error.is_null() {
            return "GStreamer operation failed".into();
        }
        unsafe {
            let message = if (*error).message.is_null() {
                format!("GStreamer error {}:{}", (*error).domain, (*error).code)
            } else {
                CStr::from_ptr((*error).message).to_string_lossy().into_owned()
            };
            (self.g_error_free)(error);
            message
        }
    }
}
