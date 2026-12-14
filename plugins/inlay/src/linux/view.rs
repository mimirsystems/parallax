//! One kind's picture on screen: a role-less `wl_surface` on GPUI's connection (docs/native-view-wayland.md), whose
//! buffers any thread commits through [`Frames`]. Dmabufs are shown without a copy, each made into a `wl_buffer` once;
//! pixels are drawn into shared memory. The last picture is kept, and shown again whenever GPUI brings the view back,
//! because a hidden view loses its buffer.

use std::ffi::c_void;
use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;

use parallax::gpui::{
    App, BackgroundExecutor, Bounds, DevicePixels, LiveImageDmabuf, LiveImageDmabufPlane,
    LiveImageFrame, NativeView, Size, Task, Window, point, size,
};
use parallax::linux::{Committed, NativeViewBuffers};
use wayland_client::protocol::{wl_buffer, wl_callback, wl_shm, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1 as params;

use super::hub::{DmabufFormat, Events, Hub, Line, Wire};
use crate::life::ScreenProximity;
use crate::{PictureForGlassChanged, TakePictureForGlass};

/// GPUI places a view a moment after the inlay hears it is in sight; a picture that came too early is tried again
/// after this.
const AGAIN: Duration = Duration::from_millis(16);
/// Buffers of the current size kept for reuse: past what any producer rotates through.
const KEPT: usize = 12;
/// How long a picture for glass waits for the GPU that draws it, in milliseconds: past any frame that is on its way.
const DRAWN_WITHIN: i32 = 100;

/// All of a picture, in fractions.
const WHOLE: Bounds<f32> = Bounds {
    origin: point(0., 0.),
    size: size(1., 1.),
};

/// What the view tells its kind, from any thread and with no lock held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// The first picture since the view was made or reset is on screen: the kind's `first_frame_drawn`.
    Drawn,
    /// The compositor is ready for another picture.
    Next,
    /// The compositor refused a dmabuf: send pixels from now on.
    Refused,
}

/// Dropped when neither the compositor nor the glass over the view reads the picture: what gives a buffer back to its
/// producer.
pub type Hold = Box<dyn Send>;

/// A picture in memory the GPU drew it into.
pub struct Dmabuf<'a> {
    pub size: Size<i32>,
    pub format: DmabufFormat,
    pub planes: Vec<Plane<'a>>,
}

pub struct Plane<'a> {
    pub fd: BorrowedFd<'a>,
    pub offset: u32,
    pub stride: u32,
}

/// The fourth byte of a pixel [`Frames::draw`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha {
    /// Nothing: the picture covers what is behind it.
    Opaque,
    /// Alpha, the colours multiplied by it.
    Premultiplied,
}

/// The main thread's end: the surface `NativeView::new` takes, and the view's comings and goings. Dropped after the
/// `NativeView`, as the engine drops a kind.
pub struct View {
    frames: Frames,
    proxy: NonNull<c_void>,
    background: BackgroundExecutor,
    _again: Task<()>,
}

/// Commits pictures to a [`View`], from any thread: dmabufs of what [`gpu`](super::gpu) says, or pixels. One that arrives while the view is hidden waits for it.
#[derive(Clone)]
pub struct Frames(Arc<Inner>);

struct Inner {
    wire: Arc<Wire>,
    surface: wl_surface::WlSurface,
    state: Mutex<State>,
    /// Wakes the main thread to try a picture again.
    missed: async_channel::Sender<()>,
    told: Box<dyn Fn(Told) + Send + Sync>,
}

struct State {
    /// Where pictures go: `None` until GPUI has the surface, and after the kind is dropped.
    view: Option<NativeViewBuffers>,
    proximity: ScreenProximity,
    buffers: Vec<Buffer>,
    /// The buffer that shows, or will once the view does.
    latest: Option<u64>,
    /// The next buffer's id.
    next: u64,
    drawn: Drawn,
    pace: Pace,
    /// What of each picture the view shows, in fractions.
    part: Bounds<f32>,
    /// Hears of each new picture, for the glass over the view.
    changed: Option<PictureForGlassChanged>,
}

/// Whether `Told::Drawn` has been said.
#[derive(PartialEq)]
enum Drawn {
    No,
    Said,
}

/// Whether the compositor still owes a frame callback.
#[derive(PartialEq)]
enum Pace {
    Idle,
    Asked,
}

struct Buffer {
    id: u64,
    size: Size<i32>,
    memory: Memory,
    /// `None` while the compositor is still importing the dmabuf.
    proxy: Option<wl_buffer::WlBuffer>,
    reader: Reader,
    hold: Option<SharedHold>,
}

/// The compositor's and the glass's: the last one to drop it gives the buffer back.
type SharedHold = Arc<Mutex<Hold>>;

#[derive(Clone, Copy, PartialEq)]
enum Reader {
    Free,
    Compositor,
}

enum Memory {
    /// Locked by who writes it or copies it for glass.
    Shared(Arc<Mutex<Mapping>>, Alpha),
    Direct(Key),
}

/// The same dmabuf again: its planes by inode, which no other dmabuf takes while the descriptors are held.
struct Key {
    format: DmabufFormat,
    planes: Vec<(u64, u32, u32)>,
    held: Vec<OwnedFd>,
}

/// Which buffer an event is about.
#[derive(Clone)]
struct Tag {
    inner: Weak<Inner>,
    id: u64,
}

impl View {
    /// `told` is called from any thread.
    pub fn new(
        window: &Window,
        cx: &mut App,
        told: impl Fn(Told) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let wire = Hub::of(window, cx)?;
        let surface = wire.compositor.create_surface(&wire.queue, ());
        let proxy = NonNull::new(surface.id().as_ptr().cast()).ok_or("no wl_surface")?;
        let (missed, again) = async_channel::bounded(1);
        let frames = Frames(Arc::new(Inner {
            wire,
            surface,
            state: Mutex::new(State {
                view: None,
                proximity: ScreenProximity::Far,
                buffers: Vec::new(),
                latest: None,
                next: 0,
                drawn: Drawn::No,
                pace: Pace::Idle,
                part: WHOLE,
                changed: None,
            }),
            missed,
            told: Box::new(told),
        }));
        let inner = Arc::downgrade(&frames.0);
        let task = cx.spawn(async move |cx| {
            while again.recv().await.is_ok() {
                cx.background_executor().timer(AGAIN).await;
                let Some(inner) = inner.upgrade() else {
                    return;
                };
                inner.show();
            }
        });
        Ok(Self {
            frames,
            proxy,
            background: cx.background_executor().clone(),
            _again: task,
        })
    }

    /// What `NativeView::new` takes: `InlayImplementedInRust::view`.
    pub fn proxy(&self) -> NonNull<c_void> {
        self.proxy
    }

    pub fn frames(&self) -> Frames {
        self.frames.clone()
    }

    /// `InlayImplementedInRust::attached`.
    pub fn native_view_attached(&self, view: &NativeView) {
        let buffers = NativeViewBuffers::of(view);
        self.frames.0.state().view = buffers;
    }

    /// Shows only `part` of each picture (fractions), stretched over the view.
    pub fn part(&self, part: Bounds<f32>) {
        let mut state = self.frames.0.state();
        state.part = part;
        if let Some(view) = &state.view {
            view.set_part(part);
        }
        state.say_changed();
    }

    /// `InlayImplementedInRust::picture_for_glass`: the picture that shows, a dmabuf as it is and pixels as a small copy.
    pub fn picture_for_glass(&self, changed: PictureForGlassChanged) -> TakePictureForGlass {
        self.frames.0.state().changed = Some(changed);
        let (frames, background) = (self.frames(), self.background.clone());
        Box::new(move |wanted| {
            let taken = frames.0.state().latest_for_glass(wanted);
            let background = background.clone();
            Box::pin(async move { background.spawn(async move { taken?.frame() }).await })
        })
    }

    /// `InlayImplementedInRust::screen_proximity_changed`. `Visible` also comes when GPUI paints again a view it had
    /// left out.
    pub fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        let inner = &self.frames.0;
        let freed = {
            let mut state = inner.state();
            state.proximity = proximity;
            // GPUI takes the buffer off a hidden view, and mutter may then never say it is free. A frame callback
            // asked of it may never come either.
            for buffer in &mut state.buffers {
                buffer.reader = Reader::Free;
            }
            state.pace = Pace::Idle;
            state.let_go()
        };
        drop(freed);
        if proximity == ScreenProximity::Visible {
            inner.show();
        }
    }

    /// `InlayImplementedInRust::reset_for_next_inlay`: the next inlay must not see this one's picture.
    pub fn reset_for_next_inlay(&self) {
        let inner = &self.frames.0;
        let mut state = inner.state();
        (state.latest, state.drawn) = (None, Drawn::No);
        state.say_changed();
        let freed = state.let_go();
        drop(state);
        drop(freed);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let inner = &self.frames.0;
        let line = inner.wire.line();
        let mut state = inner.state();
        state.view = None;
        let buffers = std::mem::take(&mut state.buffers);
        drop(state);
        if let Line::Open(connection) = &*line {
            for proxy in buffers.iter().filter_map(|buffer| buffer.proxy.as_ref()) {
                proxy.destroy();
            }
            inner.surface.destroy();
            connection.flush().ok();
        }
        drop(line);
        drop(buffers);
    }
}

/// Buffers of pictures that were still being made when the view went.
impl Drop for Inner {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        if state.buffers.is_empty() {
            return;
        }
        if let Line::Open(connection) = &*self.wire.line() {
            for proxy in state.buffers.iter().filter_map(|it| it.proxy.as_ref()) {
                proxy.destroy();
            }
            connection.flush().ok();
        }
    }
}

/// The same view.
impl PartialEq for Frames {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Frames {
    /// Shows a picture the GPU drew, without a copy. `hold` is dropped once the compositor is done with it.
    pub fn show(&self, picture: Dmabuf, hold: Hold) {
        let inner = &self.0;
        let Some(direct) = &inner.wire.dmabuf else {
            return (inner.told)(Told::Refused);
        };
        let mut planes = Vec::with_capacity(picture.planes.len());
        let mut held = Vec::with_capacity(picture.planes.len());
        for plane in &picture.planes {
            let file = plane.fd.try_clone_to_owned().map(File::from);
            let Ok((file, node)) = file.and_then(|file| file.metadata().map(|node| (file, node)))
            else {
                return log::error!("inlay: a dmabuf whose descriptor cannot be read");
            };
            planes.push((node.ino(), plane.offset, plane.stride));
            held.push(file.into());
        }
        let freed = {
            let line = inner.wire.line();
            let Line::Open(connection) = &*line else {
                return;
            };
            let mut state = inner.state();
            let known = state.buffers.iter_mut().find(|buffer| {
                buffer.size == picture.size
                    && matches!(&buffer.memory, Memory::Direct(key)
                        if key.format == picture.format && key.planes == planes)
            });
            let past = match known {
                Some(buffer) => {
                    let past = buffer.hold.replace(Arc::new(Mutex::new(hold)));
                    let id = buffer.id;
                    state.latest = Some(id);
                    past
                }
                None => {
                    let id = state.take_id();
                    let params = direct
                        .global
                        .create_params(&inner.wire.queue, inner.tag(id));
                    let modifier = picture.format.modifier;
                    for (index, plane) in picture.planes.iter().enumerate() {
                        params.add(
                            plane.fd,
                            index as u32,
                            plane.offset,
                            plane.stride,
                            (modifier >> 32) as u32,
                            modifier as u32,
                        );
                    }
                    let Size { width, height } = picture.size;
                    // Not `create_immed`, whose failure may end the whole app's connection. The answer shows it.
                    params.create(width, height, picture.format.fourcc, params::Flags::empty());
                    connection.flush().ok();
                    state.buffers.push(Buffer {
                        id,
                        size: picture.size,
                        memory: Memory::Direct(Key {
                            format: picture.format,
                            planes,
                            held,
                        }),
                        proxy: None,
                        reader: Reader::Free,
                        hold: Some(Arc::new(Mutex::new(hold))),
                    });
                    state.latest = Some(id);
                    None
                }
            };
            state.say_changed();
            (past, state.let_go())
        };
        drop(freed);
        inner.show();
    }

    /// Shows a picture `draw` writes: `size.width * 4` bytes a row, blue, green, red, then [`Alpha`]. What the memory
    /// holds before is not defined.
    pub fn draw(
        &self,
        size: Size<i32>,
        alpha: Alpha,
        draw: impl FnOnce(&mut [u8]),
    ) -> Result<(), String> {
        let inner = &self.0;
        // Taken out of the list, so drawing holds no lock.
        let free = {
            let mut state = inner.state();
            let latest = state.latest;
            let at = state.buffers.iter().position(|buffer| {
                buffer.size == size
                    && buffer.reader == Reader::Free
                    && Some(buffer.id) != latest
                    && matches!(buffer.memory, Memory::Shared(_, made) if made == alpha)
            });
            at.map(|at| state.buffers.swap_remove(at))
        };
        let buffer = match free {
            Some(buffer) => buffer,
            None => inner.share(size, alpha)?,
        };
        if let Memory::Shared(mapping, _) = &buffer.memory {
            draw(locked(mapping).bytes());
        }
        let freed = {
            let mut state = inner.state();
            state.latest = Some(buffer.id);
            state.buffers.push(buffer);
            state.say_changed();
            state.let_go()
        };
        drop(freed);
        inner.show();
        Ok(())
    }
}

impl State {
    fn take_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// The holds on pictures that are neither read nor the latest, to drop outside the lock: their producers may
    /// answer at once.
    fn let_go(&mut self) -> Vec<SharedHold> {
        let latest = self.latest;
        self.buffers
            .iter_mut()
            .filter(|buffer| buffer.reader == Reader::Free && Some(buffer.id) != latest)
            .filter_map(|buffer| buffer.hold.take())
            .collect()
    }

    fn say_changed(&self) {
        if let Some(changed) = &self.changed {
            changed.send();
        }
    }

    /// What the view shows, held for a picture of which `wanted` is enough. `None` while it shows nothing, or if its
    /// descriptors can't be doubled.
    fn latest_for_glass(&self, wanted: Size<DevicePixels>) -> Option<Taken> {
        let buffer = (self.buffers.iter()).find(|buffer| Some(buffer.id) == self.latest)?;
        let (size, part) = (buffer.size, self.part);
        Some(match &buffer.memory {
            Memory::Shared(mapping, alpha) => Taken::Pixels {
                memory: mapping.clone(),
                alpha: *alpha,
                size,
                part,
                wanted,
            },
            Memory::Direct(key) => {
                let planes = key.held.iter().zip(&key.planes);
                let planes = planes.map(|(fd, &(_, offset, stride))| {
                    Ok(LiveImageDmabufPlane {
                        fd: fd.try_clone()?,
                        offset,
                        stride,
                    })
                });
                let planes = planes.collect::<std::io::Result<Vec<_>>>().ok()?;
                let DmabufFormat { fourcc, modifier } = key.format;
                let size = size.map(DevicePixels);
                let dmabuf = LiveImageDmabuf::new(size, fourcc, modifier, planes);
                Taken::Dmabuf(dmabuf, part, buffer.hold.clone())
            }
        })
    }
}

/// A picture on its way to the glass, off the main thread.
enum Taken {
    Dmabuf(LiveImageDmabuf, Bounds<f32>, Option<SharedHold>),
    Pixels {
        memory: Arc<Mutex<Mapping>>,
        alpha: Alpha,
        size: Size<i32>,
        part: Bounds<f32>,
        wanted: Size<DevicePixels>,
    },
}

impl Taken {
    fn frame(self) -> Option<LiveImageFrame> {
        match self {
            Self::Dmabuf(dmabuf, part, hold) => {
                for plane in &dmabuf.planes {
                    let mut drawn = libc::pollfd {
                        fd: plane.fd.as_raw_fd(),
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    // Readable once the GPU has drawn it (linux/dma-buf.h's implicit fences), which the compositor waits
                    // for and GPUI's renderer does not. A driver without such fences says so at once.
                    // SAFETY: one descriptor, open for the whole call.
                    unsafe { libc::poll(&raw mut drawn, 1, DRAWN_WITHIN) };
                }
                Some(LiveImageFrame::from_dmabuf(dmabuf, Box::new(hold)).part(part))
            }
            Self::Pixels {
                memory,
                alpha,
                size,
                part,
                wanted,
            } => {
                // How many pixels each way make one of the copy.
                let across = size.width as f32 * part.size.width / wanted.width.0 as f32;
                let down = size.height as f32 * part.size.height / wanted.height.0 as f32;
                let step = (across.min(down) as usize).max(1);
                let (copied, mut pixels) = {
                    let mut mapping = locked(&memory);
                    shrunk(mapping.bytes(), size.map(|side| side as usize), step)
                };
                if alpha == Alpha::Opaque {
                    pixels
                        .iter_mut()
                        .skip(3)
                        .step_by(4)
                        .for_each(|alpha| *alpha = 255);
                }
                let bytes_per_row = copied.width as u32 * 4;
                let copied = copied.map(|side| DevicePixels(side as i32));
                let frame = LiveImageFrame::bgra8(copied, bytes_per_row, pixels);
                let frame = frame.inspect_err(|error| log::error!("inlay: no glass: {error}"));
                Some(frame.ok()?.part(part))
            }
        }
    }
}

/// `pixels` (four bytes each, rows without gaps) with each `step` by `step` of them averaged into one; what is left
/// over at the right and bottom edge goes.
fn shrunk(pixels: &[u8], from: Size<usize>, step: usize) -> (Size<usize>, Vec<u8>) {
    let step = step.min(from.width).min(from.height);
    let to = size(from.width / step, from.height / step);
    if step == 1 {
        return (to, pixels.to_vec());
    }
    let mut sums = vec![0u32; to.width * 4];
    let mut out = Vec::with_capacity(to.width * to.height * 4);
    for rows in pixels.chunks_exact(from.width * 4 * step) {
        sums.fill(0);
        for row in rows.chunks_exact(from.width * 4) {
            for (sum, block) in sums
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(row.chunks_exact(step * 4))
            {
                for pixel in block.as_chunks::<4>().0 {
                    for (sum, value) in sum.iter_mut().zip(pixel) {
                        *sum += u32::from(*value);
                    }
                }
            }
        }
        let count = (step * step) as u32;
        out.extend(sums.iter().map(|sum| (sum / count) as u8));
    }
    (to, out)
}

/// Plain bytes: what a panic left is still whole.
fn locked(mapping: &Mutex<Mapping>) -> MutexGuard<'_, Mapping> {
    mapping.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        // Plain values: what a panic left is still whole.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tag(self: &Arc<Self>, id: u64) -> Tag {
        Tag {
            inner: Arc::downgrade(self),
            id,
        }
    }

    /// A new buffer in shared memory.
    fn share(self: &Arc<Self>, size: Size<i32>, alpha: Alpha) -> Result<Buffer, String> {
        let stride = size.width.checked_mul(4).filter(|stride| *stride > 0);
        let length = stride.and_then(|stride| stride.checked_mul(size.height));
        let (Some(stride), Some(length)) = (stride, length.filter(|length| *length > 0)) else {
            return Err(format!("no picture is {}x{}", size.width, size.height));
        };
        let (mapping, fd) = Mapping::new(length as usize).map_err(|error| error.to_string())?;
        let line = self.wire.line();
        let Line::Open(_) = &*line else {
            return Err("the app is quitting".into());
        };
        let id = self.state().take_id();
        let queue = &self.wire.queue;
        let pool = self.wire.shm.create_pool(fd.as_fd(), length, queue, ());
        let format = match alpha {
            Alpha::Opaque => wl_shm::Format::Xrgb8888,
            Alpha::Premultiplied => wl_shm::Format::Argb8888,
        };
        let tag = OnceLock::from(self.tag(id));
        let proxy = pool.create_buffer(0, size.width, size.height, stride, format, queue, tag);
        // The buffer keeps the pool's memory.
        pool.destroy();
        Ok(Buffer {
            id,
            size,
            memory: Memory::Shared(Arc::new(Mutex::new(mapping)), alpha),
            proxy: Some(proxy),
            reader: Reader::Free,
            hold: None,
        })
    }

    /// Commits the latest picture, if there is one and the view is in sight.
    fn show(self: &Arc<Self>) {
        let line = self.wire.line();
        let Line::Open(connection) = &*line else {
            return;
        };
        let mut guard = self.state();
        let state = &mut *guard;
        if state.proximity != ScreenProximity::Visible {
            return;
        }
        let Some(view) = &state.view else {
            return;
        };
        let latest = state.latest;
        let Some(buffer) = state
            .buffers
            .iter_mut()
            .find(|buffer| Some(buffer.id) == latest)
        else {
            return;
        };
        // Still importing: its answer comes back here.
        let Some(proxy) = &buffer.proxy else {
            return;
        };
        if state.pace == Pace::Idle {
            self.surface.frame(&self.wire.queue, Arc::downgrade(self));
            state.pace = Pace::Asked;
        }
        let shown = match view.commit_buffer(&self.surface, proxy, buffer.size) {
            Committed::Attached => {
                buffer.reader = Reader::Compositor;
                std::mem::replace(&mut state.drawn, Drawn::Said) == Drawn::No
            }
            Committed::NotShown => {
                // Full: the main thread already has it to do.
                self.missed.try_send(()).ok();
                return;
            }
            Committed::OtherSurface => {
                return log::error!("inlay: the view's buffers belong to another surface");
            }
        };
        let size = buffer.size;
        // Buffers of a past size, or of a producer's past pool, go once nothing reads them.
        let spare = state.buffers.len().saturating_sub(KEPT);
        let mut old = 0;
        let gone: Vec<Buffer> = state
            .buffers
            .extract_if(.., |buffer| {
                let idle = buffer.reader == Reader::Free
                    && buffer.proxy.is_some()
                    && Some(buffer.id) != latest;
                let goes = idle && (buffer.size != size || old < spare);
                old += usize::from(goes);
                goes
            })
            .collect();
        drop(guard);
        for proxy in gone.iter().filter_map(|buffer| buffer.proxy.as_ref()) {
            proxy.destroy();
        }
        connection.flush().ok();
        drop(line);
        drop(gone);
        if shown {
            (self.told)(Told::Drawn);
        }
    }
}

/// Shared memory the compositor reads, mapped here.
struct Mapping {
    start: NonNull<u8>,
    length: usize,
}

// SAFETY: plain memory this value alone points to.
unsafe impl Send for Mapping {}

impl Mapping {
    fn new(length: usize) -> std::io::Result<(Self, OwnedFd)> {
        // SAFETY: a valid name; a negative result is checked.
        let raw = unsafe { libc::memfd_create(c"parallax-inlay".as_ptr(), libc::MFD_CLOEXEC) };
        if raw < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: a fresh descriptor this function owns.
        let file = File::from(unsafe { OwnedFd::from_raw_fd(raw) });
        file.set_len(length as u64)?;
        // SAFETY: maps the whole file, shared; MAP_FAILED is checked.
        let start = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                raw,
                0,
            )
        };
        if start == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        let start = NonNull::new(start.cast()).ok_or(std::io::ErrorKind::OutOfMemory)?;
        Ok((Self { start, length }, file.into()))
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: the mapping, `length` bytes long, alive as long as `self` and borrowed with it. The compositor only
        // reads, and only buffers it has released are written.
        unsafe { std::slice::from_raw_parts_mut(self.start.as_ptr(), self.length) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `new`, unmapped once.
        unsafe { libc::munmap(self.start.as_ptr().cast(), self.length) };
    }
}

impl Dispatch<wl_callback::WlCallback, Weak<Inner>> for Events {
    fn event(
        _: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        inner: &Weak<Inner>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(inner) = inner.upgrade() {
            inner.state().pace = Pace::Idle;
            (inner.told)(Told::Next);
        }
    }
}

/// The tag is set when the buffer is made, or right after for one the compositor makes.
impl Dispatch<wl_buffer::WlBuffer, OnceLock<Tag>> for Events {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        tag: &OnceLock<Tag>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wl_buffer::Event::Release = event else {
            return;
        };
        let Some((inner, id)) = tag
            .get()
            .and_then(|tag| Some((tag.inner.upgrade()?, tag.id)))
        else {
            return;
        };
        let freed = {
            let mut state = inner.state();
            if let Some(buffer) = state.buffers.iter_mut().find(|buffer| buffer.id == id) {
                buffer.reader = Reader::Free;
            }
            state.let_go()
        };
        drop(freed);
    }
}

impl Dispatch<params::ZwpLinuxBufferParamsV1, Tag> for Events {
    fn event(
        _: &mut Self,
        made: &params::ZwpLinuxBufferParamsV1,
        event: params::Event,
        tag: &Tag,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(inner) = tag.inner.upgrade() else {
            if let params::Event::Created { buffer } = event {
                buffer.destroy();
            }
            return made.destroy();
        };
        match event {
            params::Event::Created { buffer: proxy } => {
                if let Some(slot) = proxy.data::<OnceLock<Tag>>() {
                    slot.set(tag.clone()).ok();
                }
                let mut state = inner.state();
                match state.buffers.iter_mut().find(|buffer| buffer.id == tag.id) {
                    Some(buffer) => buffer.proxy = Some(proxy),
                    // The view went in the meantime.
                    None => proxy.destroy(),
                }
                let latest = state.latest == Some(tag.id);
                drop(state);
                if latest {
                    inner.show();
                }
            }
            params::Event::Failed => {
                let refused = {
                    let mut state = inner.state();
                    let at = state.buffers.iter().position(|buffer| buffer.id == tag.id);
                    at.map(|at| state.buffers.swap_remove(at))
                };
                drop(refused);
                (inner.told)(Told::Refused);
            }
            _ => {}
        }
        made.destroy();
    }

    event_created_child!(Events, params::ZwpLinuxBufferParamsV1, [
        params::EVT_CREATED_OPCODE => (wl_buffer::WlBuffer, OnceLock::new()),
    ]);
}
