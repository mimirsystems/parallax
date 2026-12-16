//! The system's GStreamer, as far as the video and camera kinds need it: pipelines from a description, their messages,
//! and pictures out of an `appsink` into a view. Opened at run time (library.rs), declared by hand from the 1.28
//! headers; the functions and the few struct fields read here are unchanged since 1.24, the oldest with dmabuf formats
//! in caps.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::fd::{AsRawFd, BorrowedFd, RawFd};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::Duration;

use parallax::gpui::{Size, size};

use super::{Alpha, Dmabuf, DmabufFormat, Frames, Plane};

type Ptr = *mut c_void;
type Text = *const c_char;

crate::system_library! {
    /// GStreamer's C functions.
    Gst from [
        "libgstreamer-1.0.so.0",
        "libgstapp-1.0.so.0",
        "libgstvideo-1.0.so.0",
        "libgstallocators-1.0.so.0",
        "libgobject-2.0.so.0",
        "libglib-2.0.so.0",
    ];
    g_free: unsafe extern "C" fn(Ptr);
    g_error_free: unsafe extern "C" fn(*mut GError);
    g_object_set: unsafe extern "C" fn(Ptr, Text, ...);
    g_list_free: unsafe extern "C" fn(*mut GList);
    g_signal_connect_data: unsafe extern "C" fn(Ptr, Text, *const c_void, Ptr, Option<unsafe extern "C" fn(Ptr, Ptr)>, c_int) -> u64;
    g_value_get_boxed: unsafe extern "C" fn(Ptr) -> Ptr;
    g_object_class_find_property: unsafe extern "C" fn(Ptr, Text) -> Ptr;
    gst_init_check: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char, *mut *mut GError) -> c_int;
    gst_parse_launch: unsafe extern "C" fn(Text, *mut *mut GError) -> Ptr;
    gst_object_ref_sink: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_object_unref: unsafe extern "C" fn(Ptr);
    gst_bin_get_by_name: unsafe extern "C" fn(Ptr, Text) -> Ptr;
    gst_element_set_state: unsafe extern "C" fn(Ptr, c_int) -> c_int;
    gst_element_get_bus: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_element_seek: unsafe extern "C" fn(Ptr, f64, c_int, c_int, c_int, i64, c_int, i64) -> c_int;
    gst_element_query: unsafe extern "C" fn(Ptr, Ptr) -> c_int;
    gst_element_query_position: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int;
    gst_element_query_duration: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int;
    gst_query_new_buffering: unsafe extern "C" fn(c_int) -> Ptr;
    gst_query_parse_buffering_range: unsafe extern "C" fn(Ptr, *mut c_int, *mut i64, *mut i64, *mut i64);
    gst_query_add_allocation_meta: unsafe extern "C" fn(Ptr, usize, Ptr);
    gst_bus_set_sync_handler: unsafe extern "C" fn(Ptr, Option<unsafe extern "C" fn(Ptr, Ptr, Ptr) -> c_int>, Ptr, Option<unsafe extern "C" fn(Ptr)>);
    gst_message_get_structure: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_message_parse_error: unsafe extern "C" fn(Ptr, *mut *mut GError, *mut *mut c_char);
    gst_message_parse_buffering: unsafe extern "C" fn(Ptr, *mut c_int);
    gst_message_parse_tag: unsafe extern "C" fn(Ptr, *mut Ptr);
    gst_tag_list_get_string_index: unsafe extern "C" fn(Ptr, Text, u32, *mut *mut c_char) -> c_int;
    gst_mini_object_ref: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_mini_object_unref: unsafe extern "C" fn(Ptr);
    gst_caps_from_string: unsafe extern "C" fn(Text) -> Ptr;
    gst_caps_get_structure: unsafe extern "C" fn(Ptr, u32) -> Ptr;
    gst_structure_get_name: unsafe extern "C" fn(Ptr) -> Text;
    gst_structure_get_value: unsafe extern "C" fn(Ptr, Text) -> Ptr;
    gst_structure_get_int: unsafe extern "C" fn(Ptr, Text, *mut c_int) -> c_int;
    gst_structure_get_fraction: unsafe extern "C" fn(Ptr, Text, *mut c_int, *mut c_int) -> c_int;
    gst_structure_get_string: unsafe extern "C" fn(Ptr, Text) -> Text;
    gst_structure_new_empty: unsafe extern "C" fn(Text) -> Ptr;
    gst_structure_set: unsafe extern "C" fn(Ptr, Text, ...);
    gst_structure_free: unsafe extern "C" fn(Ptr);
    gst_sample_get_buffer: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_sample_get_caps: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_buffer_peek_memory: unsafe extern "C" fn(Ptr, u32) -> Ptr;
    gst_buffer_find_memory: unsafe extern "C" fn(Ptr, usize, usize, *mut u32, *mut u32, *mut usize) -> c_int;
    gst_buffer_map: unsafe extern "C" fn(Ptr, *mut MapInfo, c_int) -> c_int;
    gst_buffer_unmap: unsafe extern "C" fn(Ptr, *mut MapInfo);
    gst_memory_get_sizes: unsafe extern "C" fn(Ptr, *mut usize, *mut usize) -> usize;
    gst_filename_to_uri: unsafe extern "C" fn(Text, *mut *mut GError) -> *mut c_char;
    gst_device_provider_factory_get_by_name: unsafe extern "C" fn(Text) -> Ptr;
    gst_device_provider_get_devices: unsafe extern "C" fn(Ptr) -> *mut GList;
    gst_device_get_properties: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_app_sink_set_callbacks: unsafe extern "C" fn(Ptr, *mut SinkCallbacks, Ptr, Option<unsafe extern "C" fn(Ptr)>);
    gst_app_sink_set_caps: unsafe extern "C" fn(Ptr, Ptr);
    gst_app_sink_pull_preroll: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_app_sink_pull_sample: unsafe extern "C" fn(Ptr) -> Ptr;
    gst_buffer_get_video_meta: unsafe extern "C" fn(Ptr) -> *const VideoMeta;
    gst_video_meta_api_get_type: unsafe extern "C" fn() -> usize;
    gst_video_dma_drm_fourcc_from_string: unsafe extern "C" fn(Text, *mut u64) -> u32;
    gst_video_dma_drm_fourcc_to_string: unsafe extern "C" fn(u32, u64) -> *mut c_char;
    gst_is_dmabuf_memory: unsafe extern "C" fn(Ptr) -> c_int;
    gst_dmabuf_memory_get_fd: unsafe extern "C" fn(Ptr) -> RawFd;
}

#[repr(C)]
pub(crate) struct GError {
    domain: u32,
    code: c_int,
    message: *mut c_char,
}

#[repr(C)]
pub(crate) struct GList {
    data: Ptr,
    next: *mut GList,
    prev: *mut GList,
}

/// `GstMapInfo`.
#[repr(C)]
pub(crate) struct MapInfo {
    memory: Ptr,
    flags: c_int,
    data: *mut u8,
    size: usize,
    maxsize: usize,
    user_data: [Ptr; 4],
    reserved: [Ptr; 4],
}

/// `GstVideoMeta`, up to what is read.
#[repr(C)]
pub(crate) struct VideoMeta {
    meta: [usize; 2],
    buffer: Ptr,
    flags: c_int,
    format: c_int,
    id: c_int,
    width: u32,
    height: u32,
    n_planes: u32,
    offset: [usize; 4],
    stride: [c_int; 4],
}

/// `GstAppSinkCallbacks`.
#[repr(C)]
pub(crate) struct SinkCallbacks {
    eos: Option<unsafe extern "C" fn(Ptr, Ptr)>,
    new_preroll: Option<unsafe extern "C" fn(Ptr, Ptr) -> c_int>,
    new_sample: Option<unsafe extern "C" fn(Ptr, Ptr) -> c_int>,
    new_event: Option<unsafe extern "C" fn(Ptr, Ptr) -> c_int>,
    propose_allocation: Option<unsafe extern "C" fn(Ptr, Ptr, Ptr) -> c_int>,
    reserved: [Ptr; 2],
}

/// `GstMessage`'s type: past the 64 bytes of its `GstMiniObject`.
const MESSAGE_TYPE: usize = 64;
const FORMAT_TIME: c_int = 3;
const FORMAT_PERCENT: c_int = 5;
/// `GST_FORMAT_PERCENT_MAX`.
const PERCENT_MAX: f64 = 1_000_000.;
const SEEK_FLUSH: c_int = 1;
const SEEK_ACCURATE: c_int = 2;
const SEEK_SET: c_int = 1;
const SEEK_NONE: c_int = 0;
const MAP_READ: c_int = 1;
const TYPE_STRING: usize = 64;
const FLOW_OK: c_int = 0;
const BUS_DROP: c_int = 0;

/// `DRM_FORMAT_MOD_INVALID`: "whatever the driver chose", which caps have no name for.
const MODIFIER_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

/// The dmabuf formats asked of decoders: 8 and 10 bit YUV, as hardware decoders write them, and RGB.
const FOURCCS: [&[u8; 4]; 3] = [b"NV12", b"P010", b"XR24"];

/// The opened library. A static because GStreamer itself is one per process; never changed once set.
static GST: OnceLock<Result<Gst, String>> = OnceLock::new();

/// Whether GStreamer is here, or what is missing. Cheap: it is opened, not started.
pub fn available() -> Result<(), String> {
    open().map(|_| ())
}

fn open() -> Result<&'static Gst, String> {
    GST.get_or_init(Gst::open).as_ref().map_err(String::clone)
}

/// Starts GStreamer. The first time reads its plugins, which can take a second.
fn start() -> Result<&'static Gst, String> {
    let gst = open()?;
    let mut error = std::ptr::null_mut();
    // SAFETY: no arguments; safe to call again.
    let started =
        unsafe { (gst.gst_init_check)(std::ptr::null_mut(), std::ptr::null_mut(), &mut error) };
    match started {
        0 => Err(why(error)),
        _ => Ok(gst),
    }
}

/// The library, for code that only runs on what it made.
#[expect(
    clippy::expect_used,
    reason = "every `Element` and `Sample` was made by the opened library"
)]
fn gst() -> &'static Gst {
    open().expect("the library that made this value is open")
}

/// `None` when the text holds a NUL.
fn c(text: &str) -> Option<CString> {
    CString::new(text).ok()
}

/// Takes GLib's string.
fn taken(text: *mut c_char) -> Option<String> {
    let text = NonNull::new(text)?;
    // SAFETY: a NUL-terminated string this function now owns, freed once.
    unsafe {
        let copy = CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned();
        (gst().g_free)(text.as_ptr().cast());
        Some(copy)
    }
}

/// Takes GLib's error.
fn why(error: *mut GError) -> String {
    let Some(error) = NonNull::new(error) else {
        return "no reason given".into();
    };
    // SAFETY: an error this function now owns, freed once.
    unsafe {
        let text = CStr::from_ptr(error.as_ref().message)
            .to_string_lossy()
            .into_owned();
        (gst().g_error_free)(error.as_ptr());
        text
    }
}

/// The URI of a file path; anything with a scheme is one already.
pub fn uri(source: &str) -> Result<String, String> {
    if source.contains("://") {
        return Ok(source.into());
    }
    let path = std::path::absolute(source).map_err(|error| error.to_string())?;
    let path = c(&path.to_string_lossy()).ok_or("the path holds a NUL")?;
    let mut error = std::ptr::null_mut();
    // SAFETY: a valid string; the result is taken, or the error is.
    let made = unsafe { (open()?.gst_filename_to_uri)(path.as_ptr(), &mut error) };
    taken(made).ok_or_else(|| why(error))
}

/// `GstState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Null = 1,
    Ready = 2,
    Paused = 3,
    Playing = 4,
}

/// What a state change came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Done,
    /// `async-done` follows.
    Async,
    /// A live source: no picture while paused, and no waiting for its buffer to fill.
    Live,
    Failed,
}

/// The messages the kinds act on.
#[derive(Debug)]
pub enum Message {
    Ended,
    Failed(String),
    /// Percent.
    Buffering(i32),
    /// A state change or seek finished.
    Settled,
    /// `image-orientation`: how to turn the picture ("rotate-90").
    Turned(String),
}

/// A property's value.
pub enum Value<'a> {
    Bool(bool),
    Int(i32),
    Double(f64),
    Text(&'a str),
}

/// An element or a pipeline. Any thread may use it: GStreamer locks its own.
pub struct Element(NonNull<c_void>);

// SAFETY: GstElement's functions are safe from any thread, and the reference count is atomic.
unsafe impl Send for Element {}
// SAFETY: as above.
unsafe impl Sync for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: the reference this value holds.
        unsafe { (gst().gst_object_unref)(self.0.as_ptr()) };
    }
}

impl Element {
    /// Makes the element or pipeline `description` names, as `gst-launch-1.0` reads it. Never on the main thread.
    pub fn launch(description: &str) -> Result<Self, String> {
        let gst = start()?;
        let mut error = std::ptr::null_mut();
        let text = c(description).ok_or("a NUL in the pipeline")?;
        // SAFETY: a valid string; the new element's floating reference becomes this value's.
        let made = unsafe {
            let made = (gst.gst_parse_launch)(text.as_ptr(), &mut error);
            match made.is_null() {
                true => made,
                false => (gst.gst_object_ref_sink)(made),
            }
        };
        match NonNull::new(made) {
            // A missing plugin gives both: a pipeline without it, and the error.
            Some(made) if !error.is_null() => {
                drop(Self(made));
                Err(why(error))
            }
            Some(made) => Ok(Self(made)),
            None => Err(why(error)),
        }
    }

    /// The element `name=` names inside this pipeline.
    pub fn child(&self, name: &CStr) -> Option<Self> {
        // SAFETY: a bin; the result is a new reference.
        let found = unsafe { (gst().gst_bin_get_by_name)(self.0.as_ptr(), name.as_ptr()) };
        NonNull::new(found).map(Self)
    }

    /// Sets a property. `name` is one the element has, of the value's type.
    pub fn set(&self, name: &CStr, value: Value) {
        let (set, object) = (gst().g_object_set, self.0.as_ptr());
        let end = std::ptr::null::<c_char>();
        // SAFETY: GObject reads one value of the property's own type, then the end.
        unsafe {
            match value {
                Value::Bool(value) => set(object, name.as_ptr(), c_int::from(value), end),
                Value::Int(value) => set(object, name.as_ptr(), value, end),
                Value::Double(value) => set(object, name.as_ptr(), value, end),
                Value::Text(value) => {
                    if let Some(value) = c(value) {
                        set(object, name.as_ptr(), value.as_ptr(), end);
                    }
                }
            }
        }
    }

    /// Gives a property an element.
    pub fn plug(&self, name: &CStr, element: &Element) {
        // SAFETY: as in `set`, for a property that holds an element; the property takes its own reference.
        unsafe {
            (gst().g_object_set)(
                self.0.as_ptr(),
                name.as_ptr(),
                element.0.as_ptr(),
                std::ptr::null::<c_char>(),
            )
        };
    }

    pub fn state(&self, state: State) -> Change {
        // SAFETY: a live element.
        match unsafe { (gst().gst_element_set_state)(self.0.as_ptr(), state as c_int) } {
            0 => Change::Failed,
            2 => Change::Async,
            3 => Change::Live,
            _ => Change::Done,
        }
    }

    /// Plays on from `at` at `rate`.
    pub fn seek(&self, at: Duration, rate: f64) -> bool {
        // SAFETY: a live element. Backwards plays from 0 up to `at`.
        let done = unsafe {
            let (at, flags) = (at.as_nanos() as i64, SEEK_FLUSH | SEEK_ACCURATE);
            let seek = gst().gst_element_seek;
            match rate < 0. {
                true => seek(
                    self.0.as_ptr(),
                    rate,
                    FORMAT_TIME,
                    flags,
                    SEEK_SET,
                    0,
                    SEEK_SET,
                    at,
                ),
                false => seek(
                    self.0.as_ptr(),
                    rate,
                    FORMAT_TIME,
                    flags,
                    SEEK_SET,
                    at,
                    SEEK_NONE,
                    -1,
                ),
            }
        };
        done != 0
    }

    pub fn position(&self) -> Option<Duration> {
        self.time(gst().gst_element_query_position)
    }

    /// `None` for a live stream.
    pub fn duration(&self) -> Option<Duration> {
        self.time(gst().gst_element_query_duration)
    }

    fn time(&self, query: unsafe extern "C" fn(Ptr, c_int, *mut i64) -> c_int) -> Option<Duration> {
        let mut time = -1;
        // SAFETY: a live element, and a time to write.
        let known = unsafe { query(self.0.as_ptr(), FORMAT_TIME, &mut time) } != 0;
        let time = u64::try_from(time).ok().filter(|_| known)?;
        Some(Duration::from_nanos(time))
    }

    /// How far the source has loaded, of 1.
    pub fn buffered(&self) -> Option<f64> {
        let mut stop = -1;
        // SAFETY: a new query, read and let go; every pointer is null or a place to write.
        let known = unsafe {
            let query = (gst().gst_query_new_buffering)(FORMAT_PERCENT);
            let known = (gst().gst_element_query)(self.0.as_ptr(), query) != 0;
            if known {
                (gst().gst_query_parse_buffering_range)(
                    query,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut stop,
                    std::ptr::null_mut(),
                );
            }
            (gst().gst_mini_object_unref)(query);
            known
        };
        (known && stop >= 0).then(|| stop as f64 / PERCENT_MAX)
    }

    /// `hear` gets the pipeline's messages, on whichever of its threads sends them: pass them on, don't act there.
    pub fn listen(&self, hear: impl Fn(Message) + Send + Sync + 'static) {
        type Hear = Box<dyn Fn(Message) + Send + Sync>;
        unsafe extern "C" fn handler(_: Ptr, message: Ptr, hear: Ptr) -> c_int {
            // SAFETY: the boxed closure given below, kept until the handler goes; the bus gives the message away to a
            // handler that answers `BUS_DROP`.
            unsafe {
                if let Some(message) = read(message) {
                    (*hear.cast::<Hear>())(message);
                }
                (gst().gst_mini_object_unref)(message);
            }
            BUS_DROP
        }
        unsafe extern "C" fn free(hear: Ptr) {
            // SAFETY: the box leaked below, once.
            drop(unsafe { Box::from_raw(hear.cast::<Hear>()) });
        }
        let hear: Box<Hear> = Box::new(Box::new(hear));
        // SAFETY: the pipeline's bus, a new reference let go after; the closure is freed by `free`.
        unsafe {
            let bus = (gst().gst_element_get_bus)(self.0.as_ptr());
            (gst().gst_bus_set_sync_handler)(
                bus,
                Some(handler),
                Box::into_raw(hear).cast(),
                Some(free),
            );
            (gst().gst_object_unref)(bus);
        }
    }

    /// For an `appsink`: `hear` gets each picture, its first while paused included, on a streaming thread.
    pub fn pictures(&self, hear: impl Fn(Sample) + Send + Sync + 'static) {
        type Hear = Box<dyn Fn(Sample) + Send + Sync>;
        unsafe extern "C" fn preroll(sink: Ptr, hear: Ptr) -> c_int {
            // SAFETY: the sink and closure of `pictures`.
            unsafe { pass((gst().gst_app_sink_pull_preroll)(sink), hear) }
        }
        unsafe extern "C" fn sample(sink: Ptr, hear: Ptr) -> c_int {
            // SAFETY: as above.
            unsafe { pass((gst().gst_app_sink_pull_sample)(sink), hear) }
        }
        unsafe fn pass(sample: Ptr, hear: Ptr) -> c_int {
            if let Some(sample) = NonNull::new(sample) {
                // SAFETY: the closure of `pictures`, alive while the sink has its callbacks.
                unsafe { (*hear.cast::<Hear>())(Sample(sample)) };
            }
            FLOW_OK
        }
        /// Says that this reads strides from the buffer, so decoders need not copy into tight rows.
        unsafe extern "C" fn allocation(_: Ptr, query: Ptr, _: Ptr) -> c_int {
            // SAFETY: the sink's allocation query, writable here.
            unsafe {
                (gst().gst_query_add_allocation_meta)(
                    query,
                    (gst().gst_video_meta_api_get_type)(),
                    std::ptr::null_mut(),
                )
            };
            1
        }
        unsafe extern "C" fn free(hear: Ptr) {
            // SAFETY: the box leaked below, once.
            drop(unsafe { Box::from_raw(hear.cast::<Hear>()) });
        }
        let hear: Box<Hear> = Box::new(Box::new(hear));
        let mut callbacks = SinkCallbacks {
            eos: None,
            new_preroll: Some(preroll),
            new_sample: Some(sample),
            new_event: None,
            propose_allocation: Some(allocation),
            reserved: [std::ptr::null_mut(); 2],
        };
        // SAFETY: an appsink, which copies the callbacks; the closure is freed by `free`.
        unsafe {
            (gst().gst_app_sink_set_callbacks)(
                self.0.as_ptr(),
                &mut callbacks,
                Box::into_raw(hear).cast(),
                Some(free),
            )
        };
    }

    /// For an `appsink`: the pictures it takes, as caps. Counts from the next start of the stream.
    pub fn take(&self, caps: &str) {
        let Some(caps) = c(caps) else {
            return;
        };
        // SAFETY: an appsink, which takes its own reference to the caps.
        unsafe {
            let caps = (gst().gst_caps_from_string)(caps.as_ptr());
            if !caps.is_null() {
                (gst().gst_app_sink_set_caps)(self.0.as_ptr(), caps);
                (gst().gst_mini_object_unref)(caps);
            }
        }
    }

    /// For a `playbin3`: request headers for its http source, each time it makes one.
    pub fn headers(&self, headers: Vec<(String, String)>) {
        type Headers = Vec<(CString, CString)>;
        unsafe extern "C" fn setup(_: Ptr, source: Ptr, headers: Ptr) {
            // SAFETY: the source being set up (its class is the first word of every GObject), and the headers kept
            // with the connection; the property copies the structure.
            unsafe {
                let class = *source.cast::<Ptr>();
                let name = c"extra-headers".as_ptr();
                if (gst().g_object_class_find_property)(class, name).is_null() {
                    return;
                }
                let all = (gst().gst_structure_new_empty)(name);
                for (header, value) in &*headers.cast::<Headers>() {
                    (gst().gst_structure_set)(
                        all,
                        header.as_ptr(),
                        TYPE_STRING,
                        value.as_ptr(),
                        std::ptr::null::<c_char>(),
                    );
                }
                (gst().g_object_set)(source, name, all, std::ptr::null::<c_char>());
                (gst().gst_structure_free)(all);
            }
        }
        unsafe extern "C" fn free(headers: Ptr, _: Ptr) {
            // SAFETY: the box leaked below, once.
            drop(unsafe { Box::from_raw(headers.cast::<Headers>()) });
        }
        let headers: Headers = headers
            .iter()
            .filter_map(|(name, value)| Some((c(name)?, c(value)?)))
            .collect();
        // SAFETY: the signal's own signature; the headers are freed by `free`.
        unsafe {
            (gst().g_signal_connect_data)(
                self.0.as_ptr(),
                c"source-setup".as_ptr(),
                setup as *const c_void,
                Box::into_raw(Box::new(headers)).cast(),
                Some(free),
                0,
            )
        };
    }
}

/// What a message says, if a kind acts on it.
///
/// # Safety
/// `message` is a live `GstMessage`.
unsafe fn read(message: Ptr) -> Option<Message> {
    let gst = gst();
    // SAFETY: the caller's; each parser is for the type just read.
    unsafe {
        match *message.cast::<u8>().add(MESSAGE_TYPE).cast::<u32>() {
            0x1 => Some(Message::Ended),
            0x2 => {
                let mut error = std::ptr::null_mut();
                (gst.gst_message_parse_error)(message, &mut error, std::ptr::null_mut());
                Some(Message::Failed(why(error)))
            }
            0x10 => {
                let (mut tags, mut value) = (std::ptr::null_mut(), std::ptr::null_mut());
                (gst.gst_message_parse_tag)(message, &mut tags);
                let name = c"image-orientation".as_ptr();
                (gst.gst_tag_list_get_string_index)(tags, name, 0, &mut value);
                (gst.gst_mini_object_unref)(tags);
                taken(value).map(Message::Turned)
            }
            0x20 => {
                let mut percent = 0;
                (gst.gst_message_parse_buffering)(message, &mut percent);
                Some(Message::Buffering(percent))
            }
            0x8000 => missing(message),
            0x20_0000 => Some(Message::Settled),
            _ => None,
        }
    }
}

/// The message `decodebin3` drops a stream with when no plugin decodes it: an error only once no stream is left, so a
/// video would go on as its sound alone. Without its sound or its subtitles one still shows.
///
/// # Safety
/// `message` is a live element message.
unsafe fn missing(message: Ptr) -> Option<Message> {
    let gst = gst();
    // SAFETY: the caller's; the structure, its strings and its caps live as long as the message, and `detail` is the
    // missing decoder's caps, or the name of an element.
    unsafe {
        let said = (gst.gst_message_get_structure)(message);
        if said.is_null() {
            return None;
        }
        let is = |field: &CStr, value: &CStr| {
            let found = (gst.gst_structure_get_string)(said, field.as_ptr());
            !found.is_null() && CStr::from_ptr(found) == value
        };
        // Every pointer below can be null on a malformed message (no `detail`, an empty caps):
        // CStr::from_ptr on null is UB, and this runs on the bus thread.
        let said_name = (gst.gst_structure_get_name)(said);
        if said_name.is_null()
            || CStr::from_ptr(said_name) != c"missing-plugin"
            || !is(c"type", c"decoder")
        {
            return None;
        }
        let detail = (gst.gst_structure_get_value)(said, c"detail".as_ptr());
        if detail.is_null() {
            return None;
        }
        let caps = (gst.g_value_get_boxed)(detail);
        if caps.is_null() {
            return None;
        }
        let caps_structure = (gst.gst_caps_get_structure)(caps, 0);
        if caps_structure.is_null() {
            return None;
        }
        let stream_name = (gst.gst_structure_get_name)(caps_structure);
        if stream_name.is_null() {
            return None;
        }
        let stream = CStr::from_ptr(stream_name);
        let name = (gst.gst_structure_get_string)(said, c"name".as_ptr());
        let name = match name.is_null() {
            true => stream.to_string_lossy(),
            false => CStr::from_ptr(name).to_string_lossy(),
        };
        match stream.to_bytes().starts_with(b"video/") {
            true => Some(Message::Failed(format!(
                "GStreamer has no plugin for it: {name}"
            ))),
            false => {
                log::warn!(
                    "inlay: GStreamer has no plugin for a stream, which is left out: {name}"
                );
                None
            }
        }
    }
}

/// One picture, kept alive by this value.
pub struct Sample(NonNull<c_void>);

// SAFETY: an immutable sample with an atomic reference count.
unsafe impl Send for Sample {}
// SAFETY: as above.
unsafe impl Sync for Sample {}

impl Clone for Sample {
    fn clone(&self) -> Self {
        // SAFETY: a live sample; the new value holds the new reference.
        unsafe { (gst().gst_mini_object_ref)(self.0.as_ptr()) };
        Self(self.0)
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        // SAFETY: the reference this value holds.
        unsafe { (gst().gst_mini_object_unref)(self.0.as_ptr()) };
    }
}

impl Sample {
    /// The first structure of its caps, alive as long as the sample.
    fn caps(&self) -> Ptr {
        // SAFETY: a live sample, whose caps and their structure it holds.
        unsafe {
            let caps = (gst().gst_sample_get_caps)(self.0.as_ptr());
            match caps.is_null() {
                true => caps,
                false => (gst().gst_caps_get_structure)(caps, 0),
            }
        }
    }

    /// In the picture's own pixels.
    pub fn size(&self) -> Option<Size<i32>> {
        let (caps, mut width, mut height) = (self.caps(), 0, 0);
        // SAFETY: a structure, checked, and two numbers to write.
        let known = !caps.is_null()
            && unsafe {
                (gst().gst_structure_get_int)(caps, c"width".as_ptr(), &mut width) != 0
                    && (gst().gst_structure_get_int)(caps, c"height".as_ptr(), &mut height) != 0
            };
        (known && width > 0 && height > 0).then(|| size(width, height))
    }

    /// As it is to be shown: its width by the shape of its pixels.
    pub fn shown(&self) -> Option<Size<f64>> {
        let Size { width, height } = self.size()?;
        let (mut over, mut under) = (1, 1);
        // SAFETY: the structure `size` just read.
        unsafe {
            let name = c"pixel-aspect-ratio".as_ptr();
            (gst().gst_structure_get_fraction)(self.caps(), name, &mut over, &mut under)
        };
        let wide = f64::from(width) * f64::from(over.max(1)) / f64::from(under.max(1));
        Some(size(wide, f64::from(height)))
    }

    /// Shows it: its dmabuf as it is, or a copy of its `BGRx` pixels.
    pub fn show(&self, frames: &Frames) {
        let Some(size) = self.size() else {
            return;
        };
        if let Some(picture) = self.dmabuf(size) {
            return frames.show(picture, Box::new(self.clone()));
        }
        self.pixels(4, |pixels, stride| {
            let row = size.width as usize * 4;
            let drawn = frames.draw(size, Alpha::Opaque, |into| {
                for (into, from) in into.chunks_exact_mut(row).zip(pixels.chunks(stride)) {
                    into.copy_from_slice(&from[..row]);
                }
            });
            if let Err(error) = drawn {
                log::error!("inlay: a picture was not drawn: {error}");
            }
        });
    }

    fn dmabuf(&self, size: Size<i32>) -> Option<Dmabuf<'_>> {
        let gst = gst();
        let mut modifier = 0;
        // SAFETY: the structure, buffer, memories and meta of a live sample, which keeps them and their descriptors
        // for as long as the result borrows it.
        unsafe {
            let named = (gst.gst_structure_get_string)(self.caps(), c"drm-format".as_ptr());
            if named.is_null() {
                return None;
            }
            let fourcc = (gst.gst_video_dma_drm_fourcc_from_string)(named, &mut modifier);
            let buffer = (gst.gst_sample_get_buffer)(self.0.as_ptr());
            let meta = (gst.gst_buffer_get_video_meta)(buffer).as_ref()?;
            let planes = (0..meta.n_planes.min(4) as usize)
                .map(|plane| {
                    let (mut index, mut length, mut skip, mut start) = (0, 0, 0, 0);
                    let offset = meta.offset[plane];
                    let found = (gst.gst_buffer_find_memory)(
                        buffer,
                        offset,
                        1,
                        &mut index,
                        &mut length,
                        &mut skip,
                    );
                    let memory = (gst.gst_buffer_peek_memory)(buffer, index);
                    if found == 0 || (gst.gst_is_dmabuf_memory)(memory) == 0 {
                        return None;
                    }
                    (gst.gst_memory_get_sizes)(memory, &mut start, std::ptr::null_mut());
                    Some(Plane {
                        fd: BorrowedFd::borrow_raw((gst.gst_dmabuf_memory_get_fd)(memory)),
                        offset: u32::try_from(start + skip).ok()?,
                        stride: u32::try_from(meta.stride[plane]).ok()?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Dmabuf {
                size,
                format: DmabufFormat { fourcc, modifier },
                planes,
            })
        }
    }

    /// Reads its first plane: the bytes and the length of a row, at least `size.width * pixel`. Nothing when it can't
    /// be read or is shorter than its size.
    pub fn pixels<R>(&self, pixel: usize, read: impl FnOnce(&[u8], usize) -> R) -> Option<R> {
        let Size { width, height } = self.size()?;
        let (row, height) = (width as usize * pixel, height as usize);
        self.bytes(|bytes, meta| {
            let (start, stride) = match meta {
                Some(meta) => (meta.offset[0], usize::try_from(meta.stride[0]).ok()?),
                // Video without a layout of its own has rows padded to 4 bytes.
                None => (0, row.next_multiple_of(4)),
            };
            let needed = stride.checked_mul(height - 1)?.checked_add(row)?;
            let bytes = bytes.get(start..)?;
            (stride >= row && bytes.len() >= needed).then(|| read(bytes, stride))
        })?
    }

    fn bytes<R>(&self, read: impl FnOnce(&[u8], Option<&VideoMeta>) -> R) -> Option<R> {
        let gst = gst();
        // SAFETY: a live sample's buffer, mapped to read, read and unmapped; `MapInfo` is plain data GStreamer fills.
        unsafe {
            let buffer = (gst.gst_sample_get_buffer)(self.0.as_ptr());
            let mut map = std::mem::zeroed::<MapInfo>();
            if buffer.is_null() || (gst.gst_buffer_map)(buffer, &mut map, MAP_READ) == 0 {
                return None;
            }
            let bytes = match map.data.is_null() {
                true => &[],
                false => std::slice::from_raw_parts(map.data, map.size),
            };
            let result = read(bytes, (gst.gst_buffer_get_video_meta)(buffer).as_ref());
            (gst.gst_buffer_unmap)(buffer, &mut map);
            Some(result)
        }
    }
}

/// A camera PipeWire shows.
pub struct Camera {
    /// What `pipewiresrc target-object` takes.
    pub serial: String,
    /// Where libcamera says it is: "front", "back" or "external".
    pub location: Option<String>,
}

/// The cameras on a PipeWire connection (the portal's), in PipeWire's order. Never on the main thread.
pub fn cameras(connection: BorrowedFd) -> Result<Vec<Camera>, String> {
    let gst = start()?;
    let mut cameras = Vec::new();
    // SAFETY: the provider and its devices are new references, each let go once, as are the list and each device's
    // properties, whose strings are copied; the provider duplicates the descriptor.
    unsafe {
        let name = c"pipewiredeviceprovider".as_ptr();
        let provider = (gst.gst_device_provider_factory_get_by_name)(name);
        if provider.is_null() {
            return Err("GStreamer has no PipeWire plugin".into());
        }
        let end = std::ptr::null::<c_char>();
        (gst.g_object_set)(provider, c"fd".as_ptr(), connection.as_raw_fd(), end);
        let devices = (gst.gst_device_provider_get_devices)(provider);
        let mut at = devices;
        while let Some(link) = at.as_ref() {
            let properties = (gst.gst_device_get_properties)(link.data);
            if !properties.is_null() {
                let text = |key: &CStr| {
                    let value = (gst.gst_structure_get_string)(properties, key.as_ptr());
                    (!value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy().into_owned())
                };
                if text(c"media.class").as_deref() == Some("Video/Source")
                    && let Some(serial) = text(c"object.serial")
                {
                    cameras.push(Camera {
                        serial,
                        location: text(c"api.libcamera.location"),
                    });
                }
                (gst.gst_structure_free)(properties);
            }
            (gst.gst_object_unref)(link.data);
            at = link.next;
        }
        (gst.g_list_free)(devices);
        (gst.gst_object_unref)(provider);
    }
    Ok(cameras)
}

/// An `appsink`'s caps for a view that takes `formats`: the GPU's own pictures where the decoder makes them, else
/// pixels to copy. No formats: pixels only.
pub fn caps(formats: &[DmabufFormat]) -> String {
    const PIXELS: &str = "video/x-raw,format=BGRx";
    let Ok(gst) = open() else {
        return PIXELS.into();
    };
    let names: Vec<String> = formats
        .iter()
        .filter(|format| {
            FOURCCS
                .iter()
                .any(|code| u32::from_le_bytes(**code) == format.fourcc)
                && format.modifier != MODIFIER_INVALID
        })
        // SAFETY: plain numbers; the string is taken.
        .filter_map(|format| unsafe {
            taken((gst.gst_video_dma_drm_fourcc_to_string)(
                format.fourcc,
                format.modifier,
            ))
        })
        .collect();
    match names.is_empty() {
        true => PIXELS.into(),
        false => format!(
            "video/x-raw(memory:DMABuf),format=DMA_DRM,drm-format=(string){{{}}};{PIXELS}",
            names.join(",")
        ),
    }
}
