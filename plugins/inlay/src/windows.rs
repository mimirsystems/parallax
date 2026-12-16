//! What the Windows kinds share (docs/inlay-windows.md): a visual in GPUI's DirectComposition tree that holds a view's
//! picture, and a swap chain for pictures made on the CPU. For kinds' own crates; apps have no use for it.

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use parallax::gpui::{Bounds, LiveImageFrame, Window, point, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{E_FAIL, HANDLE, HMODULE, HWND, S_OK};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_FLAG, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectComposition::{IDCompositionDevice, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIFactory2, IDXGIKeyedMutex, IDXGISwapChain1,
};
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFShutdown, MFStartup};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{Error as ComError, IUnknown, Interface as _, Result};
use windows_numerics::Matrix3x2;

use crate::{Error, InlayEventSender, PictureForGlassChanged, TakePictureForGlass};

/// GPUI's window behind `window`.
///
/// # Errors
/// [`Error::CreationFailed`] for `kind` when it is no Win32 window.
pub fn hwnd(kind: &'static str, window: &Window) -> std::result::Result<HWND, Error> {
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(HWND(handle.hwnd.get() as _)),
        _ => Err(Error::CreationFailed(kind, "not a Win32 window".into())),
    }
}

/// A view in GPUI's DirectComposition tree. Main thread only, as GPUI's device is.
pub struct View {
    pub device: IDCompositionDevice,
    /// What GPUI places and clips, and what a kind that renders into a visual itself is given.
    pub visual: IDCompositionVisual,
    /// Holds the content [`show`](Self::show) is given, placed in `visual` by [`place`](Self::place).
    picture: IDCompositionVisual,
    for_glass: Rc<ForGlass>,
    /// While it lives, GPUI's composition-device callback (never removed) tells the view's inlay.
    _watched: Rc<()>,
}

/// What the glass over a view that shows a [`SwapChain`] has of it.
struct ForGlass {
    shown: RefCell<Option<SwapChain>>,
    /// What of it the view shows.
    part: Cell<Bounds<f32>>,
    copy: RefCell<CopyForGlass>,
    /// Once the view is in a window.
    changed: OnceCell<PictureForGlassChanged>,
}

impl ForGlass {
    fn say_changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed.send();
        }
    }

    fn take(&self) -> Option<LiveImageFrame> {
        let shown = self.shown.borrow().clone()?;
        let mut copy = self.copy.borrow_mut();
        match shown.copy_to(&mut copy) {
            Ok(true) => {}
            // Being written just now: the copy has the picture before that, and the next one is due.
            Ok(false) => self.say_changed(),
            Err(error) => {
                log::error!("inlay: no glass over a view: {error}");
                return None;
            }
        }
        Some(copy.frame()?.part(self.part.get()))
    }
}

impl View {
    /// # Errors
    /// [`Error::CreationFailed`] for `kind` when the window has no DirectComposition device.
    pub fn new(
        kind: &'static str,
        event_sender: &InlayEventSender,
        window: &Window,
    ) -> std::result::Result<Self, Error> {
        let refused = |why: String| Error::CreationFailed(kind, why);
        // Visuals join only a tree of their own device: the window's.
        let device = parallax::windows::composition_device(window)
            .ok_or_else(|| refused("the window has no DirectComposition device".into()))?;
        // SAFETY: plain creation on a live device, on its own (the main) thread; `picture` is added to `visual` once.
        let (visual, picture) = unsafe {
            (|| {
                let (visual, picture) = (device.CreateVisual()?, device.CreateVisual()?);
                visual.AddVisual(&picture, true, None)?;
                Ok((visual, picture))
            })()
        }
        .map_err(|error: ComError| refused(error.to_string()))?;
        // A lost GPU device gives GPUI a new DirectComposition device, which these visuals can't join: the inlay gets
        // another view. GPUI calls this inside its recovery, so it only sends an event.
        let watched = Rc::new(());
        let alive = Rc::downgrade(&watched);
        let event_sender = event_sender.clone();
        let watching = parallax::windows::on_composition_device_changed(window, move || {
            if alive.strong_count() > 0 {
                event_sender.graphics_device_lost();
            }
        });
        if !watching {
            log::warn!("inlay: cannot watch the composition device; a lost GPU blanks `{kind}`");
        }
        Ok(Self {
            device,
            visual,
            picture,
            for_glass: Rc::new(ForGlass {
                shown: RefCell::default(),
                part: Cell::new(Bounds::new(point(0., 0.), size(1., 1.))),
                copy: RefCell::default(),
                changed: OnceCell::new(),
            }),
            _watched: watched,
        })
    }

    /// For [`InlayImplementedInRust::view`](crate::InlayImplementedInRust::view).
    pub fn pointer(&self) -> Option<NonNull<c_void>> {
        NonNull::new(self.visual.as_raw())
    }

    /// Shows `swap_chain`, which has a picture in it by now.
    ///
    /// # Errors
    /// DirectComposition's refusal.
    pub fn show_swap_chain(&self, swap_chain: &SwapChain) -> Result<()> {
        self.show(Some(&swap_chain.chain.cast()?))?;
        swap_chain.shown().changed = self.for_glass.changed.get().cloned();
        self.for_glass.shown.replace(Some(swap_chain.clone()));
        self.for_glass.say_changed();
        Ok(())
    }

    /// What of the [`SwapChain`] the view shows once it is [placed](Self::place), in fractions: for the glass over it.
    /// A negative width mirrors it.
    pub fn part(&self, part: Bounds<f32>) {
        self.for_glass.part.set(part);
        self.for_glass.say_changed();
    }

    /// `InlayImplementedInRust::picture_for_glass` of a kind that shows a [`SwapChain`].
    pub fn picture_for_glass(&self, changed: PictureForGlassChanged) -> TakePictureForGlass {
        if let Some(shown) = &*self.for_glass.shown.borrow() {
            shown.shown().changed = Some(changed.clone());
        }
        self.for_glass.changed.set(changed).ok();
        let for_glass = self.for_glass.clone();
        Box::new(move |_| Box::pin(std::future::ready(for_glass.take())))
    }

    /// Shows `content` (a surface), or nothing.
    ///
    /// # Errors
    /// DirectComposition's refusal: content it does not take.
    pub fn show(&self, content: Option<&IUnknown>) -> Result<()> {
        // SAFETY: plain call on a live visual, which keeps a reference of its own.
        unsafe { self.picture.SetContent(content) }
    }

    /// Shows the swap chain or surface behind a DirectComposition handle.
    ///
    /// # Errors
    /// DirectComposition's refusal: a handle of something else.
    pub fn show_handle(&self, handle: HANDLE) -> Result<()> {
        // SAFETY: the system checks the handle; the surface it makes keeps what is behind it.
        let surface = unsafe { self.device.CreateSurfaceFromHandle(handle) }?;
        self.show(Some(&surface))
    }

    /// The content's top left in the view, device px, and its scale (negative mirrors it).
    ///
    /// # Errors
    /// DirectComposition's refusal of either.
    pub fn place(&self, offset: [f32; 2], scale: [f32; 2]) -> Result<()> {
        // SAFETY: plain calls on a live visual; the matrix outlives its call.
        unsafe {
            self.picture.SetOffsetX2(offset[0])?;
            self.picture.SetOffsetY2(offset[1])?;
            self.picture
                .SetTransform2(&Matrix3x2::scale(scale[0], scale[1]))
        }
    }

    /// Makes the changes since the last commit visible: GPUI commits only for its own frames. Inside
    /// [`resize`](crate::InlayImplementedInRust::resize) leave it to GPUI, whose frame then changes with them.
    ///
    /// # Errors
    /// The device is lost; another view is on its way.
    pub fn commit(&self) -> Result<()> {
        // SAFETY: plain call on GPUI's live device, on the main thread GPUI commits it from.
        unsafe { self.device.Commit() }
    }
}

/// A device that decodes video, or a software one where the hardware has none (a virtual machine), safe to use from
/// several threads.
///
/// # Errors
/// Direct3D's refusal of both.
pub fn direct3d_device() -> Result<ID3D11Device> {
    const KINDS: [(D3D_DRIVER_TYPE, D3D11_CREATE_DEVICE_FLAG); 2] = [
        (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
        (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)),
    ];
    let mut refused = ComError::from(E_FAIL);
    for (driver, flag) in KINDS {
        let mut device = None;
        // SAFETY: plain creation; the out pointer outlives the call.
        let made = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flag | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        }
        .and_then(|()| device.ok_or_else(|| ComError::from(E_FAIL)));
        match made {
            Ok(device) => {
                // SAFETY: plain call on a live device. Its answer is whether it was protected before.
                let _ = unsafe {
                    device
                        .cast::<ID3D10Multithread>()?
                        .SetMultithreadProtected(true)
                };
                return Ok(device);
            }
            Err(error) => refused = error,
        }
    }
    Err(refused)
}

/// Media Foundation, started for this thread in a multithreaded apartment of its own, until dropped.
/// `PhantomData<Rc<()>>` pins it to this thread (`*const ()` is `Send`, so it would not):
/// moving it would run `MFShutdown`/`CoUninitialize` on the wrong thread.
pub struct MediaFoundation(PhantomData<std::rc::Rc<()>>);

impl MediaFoundation {
    /// # Errors
    /// COM's or Media Foundation's refusal (Windows N without its media pack).
    pub fn start() -> Result<Self> {
        // SAFETY: plain starts, undone by `Drop` on this same thread, which the `!Send` marker keeps it on.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            MFStartup(MF_VERSION, MFSTARTUP_FULL).inspect_err(|_| CoUninitialize())?;
        }
        Ok(Self(PhantomData))
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: undoes the two starts, in reverse.
        unsafe {
            MFShutdown().ok();
            CoUninitialize();
        }
    }
}

/// A picture made on the CPU: 32-bit BGRA rows, top first, `stride` bytes apart. Its alpha is 255: see [`SwapChain`].
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub bytes: &'a [u8],
    pub stride: usize,
    pub size: [u32; 2],
}

/// A copy of what a view shows, in a texture of the kind's device that GPUI's reads for the glass over the view.
#[derive(Default)]
pub struct CopyForGlass(Option<Shared>);

struct Shared {
    device: ID3D11Device,
    texture: ID3D11Texture2D,
    /// Its key is 0, as `LiveImageFrame::from_d3d11_texture` has it.
    mutex: IDXGIKeyedMutex,
    size: [u32; 2],
}

impl CopyForGlass {
    /// `draw` writes all of the copy, of this size and 32-bit BGRA, with alpha. `false` while GPUI reads the one before:
    /// that stays, to be tried again.
    ///
    /// # Errors
    /// Direct3D's refusal, or `draw`'s. There is no copy then.
    pub fn write(
        &mut self,
        device: &ID3D11Device,
        size: [u32; 2],
        draw: impl FnOnce(&ID3D11Texture2D) -> Result<()>,
    ) -> Result<bool> {
        let before = self.0.take();
        let shared = match before.filter(|made| made.size == size && made.device == *device) {
            Some(shared) => shared,
            None => Shared::new(device, size)?,
        };
        // SAFETY: plain calls on a live mutex, released by the thread that acquired it. A timeout is a success code, so
        // the mutex is taken only when the call says exactly `S_OK`.
        let drawn = unsafe {
            let mutex = &shared.mutex;
            let acquired = (mutex.vtable().AcquireSync)(mutex.as_raw(), 0, 0);
            if acquired == S_OK {
                let drawn = draw(&shared.texture);
                mutex.ReleaseSync(0)?;
                drawn.map(|()| true)
            } else {
                acquired.ok().map(|()| false)
            }
        }?;
        self.0 = Some(shared);
        Ok(drawn)
    }

    pub fn frame(&self) -> Option<LiveImageFrame> {
        let shared = self.0.as_ref()?;
        Some(LiveImageFrame::from_d3d11_texture(shared.texture.clone()))
    }
}

impl Shared {
    fn new(device: &ID3D11Device, size: [u32; 2]) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size[0],
            Height: size[1],
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32,
        };
        let mut texture = None;
        // SAFETY: plain creation; the descriptor and the out pointer outlive the call.
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
        let texture = texture.ok_or_else(|| ComError::from(E_FAIL))?;
        Ok(Self {
            device: device.clone(),
            mutex: texture.cast()?,
            texture,
            size,
        })
    }
}

/// A swap chain for a [`View::show_swap_chain`], 32-bit BGRA. It shows opaque, but the glass over it reads its alpha:
/// write 255. Clones are the same one. One thread draws; `device` may be used by others.
#[derive(Clone)]
pub struct SwapChain {
    chain: IDXGISwapChain1,
    pub context: ID3D11DeviceContext,
    /// Locked by who presents or resizes it, or copies it for glass.
    shown: Arc<Mutex<Shown>>,
}

struct Shown {
    size: [u32; 2],
    /// It has shown a picture of this size.
    presented: bool,
    changed: Option<PictureForGlassChanged>,
}

impl SwapChain {
    /// As examples/native-view/src/windows/content.rs makes its own.
    ///
    /// # Errors
    /// DXGI's refusal: a size with no area, a lost device.
    pub fn new(device: &ID3D11Device, size: [u32; 2]) -> Result<Self> {
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: size[0],
            Height: size[1],
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        // SAFETY: plain creation; `device` and `desc` are live for the call.
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            Ok(Self {
                chain: factory.CreateSwapChainForComposition(device, &desc, None)?,
                context: device.GetImmediateContext()?,
                shown: Arc::new(Mutex::new(Shown {
                    size,
                    presented: false,
                    changed: None,
                })),
            })
        }
    }

    /// The next picture, of this size, to write all of. Drop it before the next call.
    ///
    /// # Errors
    /// DXGI's refusal: a lost device.
    pub fn buffer(&self, size: [u32; 2]) -> Result<ID3D11Texture2D> {
        let mut shown = self.shown();
        // SAFETY: plain calls on a live swap chain; with a buffer still held the resize fails, and that is all.
        unsafe {
            if shown.size != size {
                let [width, height] = size;
                let flags = DXGI_SWAP_CHAIN_FLAG(0);
                self.chain
                    .ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, flags)?;
                (shown.size, shown.presented) = (size, false);
            }
            self.chain.GetBuffer(0)
        }
    }

    /// Shows the picture at the next vertical sync.
    ///
    /// # Errors
    /// DXGI's refusal: a lost device.
    pub fn present(&self) -> Result<()> {
        let mut shown = self.shown();
        // SAFETY: plain call on a live swap chain.
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)) }.ok()?;
        shown.presented = true;
        if let Some(changed) = &shown.changed {
            changed.send();
        }
        Ok(())
    }

    /// Plain values: what a panic left is still whole.
    fn shown(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Copies the picture that shows. `false` when that can't be had just now: the main thread waits for neither the
    /// one that draws nor the display.
    fn copy_to(&self, copy: &mut CopyForGlass) -> Result<bool> {
        let Ok(shown) = self.shown.try_lock() else {
            return Ok(false);
        };
        if !shown.presented {
            return Ok(false);
        }
        // SAFETY: plain calls on a live swap chain and its device, whose context is protected from other threads. Of two
        // flipped buffers the first is the next to draw and the second the last one presented, which can be read (as
        // Chromium's d3d_image_backing_factory.cc reads its front buffer). It is dropped before the lock is.
        unsafe {
            let presented: ID3D11Texture2D = self.chain.GetBuffer(1)?;
            copy.write(&self.context.GetDevice()?, shown.size, |to| {
                self.context.CopyResource(to, &presented);
                Ok(())
            })
        }
    }
}

/// A [`SwapChain`] that shows [`Pixels`], on a device of its own. Any one thread.
#[derive(Default)]
pub struct Canvas(Option<SwapChain>);

impl Canvas {
    /// Presents `pixels`. Returns the swap chain when it is a new one, for a [`View::show_swap_chain`] on the main thread: at
    /// the first picture, and after a lost GPU.
    ///
    /// # Errors
    /// Direct3D's refusal, or pixels that don't fill their size.
    pub fn draw(&mut self, pixels: Pixels) -> Result<Option<SwapChain>> {
        let [width, height] = pixels.size;
        let row = width as usize * 4;
        let filled = height.checked_sub(1).is_some_and(|last| {
            let needed = last as usize * pixels.stride + row;
            row > 0 && row <= pixels.stride && pixels.bytes.len() >= needed
        });
        if !filled {
            return Err(ComError::new(E_FAIL, "pixels that don't fill their size"));
        }
        if let Some(screen) = &self.0 {
            match upload(screen, pixels) {
                Err(error)
                    if [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET]
                        .contains(&error.code()) => {}
                drawn => return drawn.map(|()| None),
            }
        }
        let screen = SwapChain::new(&direct3d_device()?, pixels.size)?;
        let screen = self.0.insert(screen);
        upload(screen, pixels)?;
        Ok(Some(screen.clone()))
    }
}

/// `pixels` fill their size: [`Canvas::draw`] checked.
fn upload(screen: &SwapChain, pixels: Pixels) -> Result<()> {
    let buffer = screen.buffer(pixels.size)?;
    let (bytes, stride) = (pixels.bytes.as_ptr().cast(), pixels.stride as u32);
    // SAFETY: the bytes hold every row the call reads, and outlive it.
    unsafe {
        screen
            .context
            .UpdateSubresource(&buffer, 0, None, bytes, stride, 0);
    }
    drop(buffer);
    screen.present()
}
