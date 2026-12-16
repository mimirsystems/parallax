//! Where a map draws on Linux: MapLibre renders with Vulkan into dmabufs, which the compositor shows without a copy.
//! Where it cannot (another GPU than the compositor's, or one that shares nothing), its pixels are read back and drawn.

use std::cell::Cell;
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use maplibre_native_ffi::{
    AcquiredFrameHandle, DmaBufFormat, DmaBufRingDescriptor, GpuSync, GpuSyncKind, LogicalSize,
    MapHandle, OffscreenDescriptor, RenderSessionAttachOptions, RenderSessionCapabilityFlag,
    RenderSessionHandle, Result, TextureReadbackResult,
};
use parallax::gpui::size;
use parallax_inlay::linux::{Alpha, Dmabuf, DmabufFormat, Frames, Plane};

/// One on screen, one ready, one being drawn, as MapLibre's guide advises.
const BUFFERS: u32 = 3;
/// A compositor that does not answer for this long does not show the view: the map goes on without it.
const REFRESH: Duration = Duration::from_millis(50);

pub struct Screen {
    frames: Frames,
    /// What the compositor takes as dmabufs, best first. Empty where it takes none.
    formats: Vec<DmaBufFormat>,
    /// Says when the compositor is ready for another picture.
    ready: Receiver<()>,
    /// The compositor refused a dmabuf.
    refused: Arc<AtomicBool>,
    held: Held,
    shown: Cell<Shown>,
}

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Nothing,
    Something,
}

/// The frames the compositor may still read.
#[derive(Clone, Default)]
struct Held(Arc<Mutex<Vec<AcquiredFrameHandle>>>);

/// Gives a frame back to its ring, when the compositor is done with it.
struct Lease(Held, u64);

impl Screen {
    pub fn new(
        frames: Frames,
        formats: &[DmabufFormat],
        ready: Receiver<()>,
        refused: Arc<AtomicBool>,
    ) -> Self {
        let formats = formats.iter().map(|format| DmaBufFormat {
            fourcc: format.fourcc,
            modifier: format.modifier,
        });
        Self {
            frames,
            formats: formats.collect(),
            ready,
            refused,
            held: Held::default(),
            shown: Cell::new(Shown::Nothing),
        }
    }

    pub fn attach(
        &self,
        map: &MapHandle,
        logical_size: LogicalSize,
        options: &RenderSessionAttachOptions,
    ) -> Result<RenderSessionHandle> {
        // A recreated session has drawn nothing yet, whatever the last one showed:
        // has_drawn must not demand frames before the style loads or misreport a
        // first-frame failure as a lost GPU.
        self.shown.set(Shown::Nothing);
        if !self.formats.is_empty() && !self.refused.load(Ordering::Relaxed) {
            let ring = DmaBufRingDescriptor {
                logical_size,
                buffer_count: BUFFERS,
                formats: self.formats.clone(),
            };
            let (session, attached) = map.attach_dma_buf_ring(&ring, None, options)?;
            match attached.wait() {
                Ok(()) => return Ok(session),
                Err(error) => {
                    log::info!("inlay-map: the map is copied to the screen: {error}");
                    // A map has one session at a time.
                    if let Ok((released, _)) = session.release() {
                        released.wait().ok();
                    }
                }
            }
        }
        let offscreen = OffscreenDescriptor { logical_size };
        let (session, attached) = map.attach_offscreen(&offscreen, options, None)?;
        attached.wait()?;
        Ok(session)
    }

    /// MapLibre resizes only once it has every frame back. One given up is never drawn into again, so it can stay on
    /// screen until the first of the new size.
    pub fn resize(&self, session: &RenderSessionHandle, size: LogicalSize) -> Result<()> {
        for frame in self.held.frames().drain(..) {
            frame.discard().map_err(|refused| refused.error)?;
        }
        session.discarding().resize(size)
    }

    pub fn has_drawn(&self) -> bool {
        self.shown.get() == Shown::Something
    }

    /// Shows the newest frame, when there is one.
    pub fn show(&mut self, session: &RenderSessionHandle) -> std::result::Result<(), String> {
        let said = |error: maplibre_native_ffi::Error| error.to_string();
        let offers = session.get_capabilities().map_err(said)?.flags;
        if offers.contains(RenderSessionCapabilityFlag::FRAME_ACQUISITION) {
            let Some(frame) = session.acquire_frame().map_err(said)? else {
                return Ok(());
            };
            self.wait();
            self.lend(frame).map_err(said)?;
        } else {
            let picture = session.read_texture().map_err(said)?.wait().map_err(said)?;
            self.wait();
            self.draw(&picture)?;
        }
        self.shown.set(Shown::Something);
        Ok(())
    }

    /// For the compositor to be done with the last picture, so a map that always has more to draw keeps its pace.
    fn wait(&self) {
        if self.has_drawn() {
            self.ready.recv_timeout(REFRESH).ok();
        }
    }

    fn lend(&self, frame: AcquiredFrameHandle) -> Result<()> {
        let buffer = frame.view()?.get_dma_buf()?.clone();
        let lease = Lease(self.held.clone(), frame.id());
        self.held.frames().push(frame);
        let planes = buffer.planes.iter().map(|plane| Plane {
            // SAFETY: the session keeps a frame's descriptors open until it is given back, which only `lease` and this
            // thread do, and `show` copies them before it lets go of that.
            fd: unsafe { BorrowedFd::borrow_raw(plane.fd) },
            offset: plane.offset,
            stride: plane.stride,
        });
        let picture = Dmabuf {
            size: size(buffer.width as i32, buffer.height as i32),
            format: DmabufFormat {
                fourcc: buffer.fourcc,
                modifier: buffer.modifier,
            },
            planes: planes.collect(),
        };
        self.frames.show(picture, Box::new(lease));
        Ok(())
    }

    /// Copies MapLibre's red, green, blue and alpha into the compositor's order.
    fn draw(&self, picture: &TextureReadbackResult) -> std::result::Result<(), String> {
        let info = &picture.info;
        let row = info.width as usize * 4;
        let size = size(info.width as i32, info.height as i32);
        self.frames.draw(size, Alpha::Premultiplied, |pixels| {
            let rows = picture.data.chunks(info.stride.max(1) as usize);
            for (to, from) in pixels.chunks_mut(row).zip(rows) {
                let pixels = to.as_chunks_mut().0.iter_mut();
                for (to, [red, green, blue, alpha]) in pixels.zip(from.as_chunks().0) {
                    *to = [*blue, *green, *red, *alpha];
                }
            }
        })
    }
}

impl Held {
    fn frames(&self) -> MutexGuard<'_, Vec<AcquiredFrameHandle>> {
        // Handles only: what a panic left is still whole.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let Self(held, id) = self;
        let frame = {
            let mut frames = held.frames();
            // Given up at a resize.
            let Some(at) = frames.iter().position(|frame| frame.id() == *id) else {
                return;
            };
            frames.swap_remove(at)
        };
        let done = GpuSync {
            kind: GpuSyncKind::CpuComplete,
            ..Default::default()
        };
        // SAFETY: the compositor has said it no longer reads the buffer, and this kind of sync names no graphics object.
        if let Err(refused) = unsafe { frame.release(&done) } {
            log::warn!("inlay-map: {refused:?}");
        }
    }
}
