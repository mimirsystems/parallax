//! Where a map draws on Windows: MapLibre renders with Vulkan into Direct3D textures it shares, on the GPU GPUI's own
//! device prefers, and each is copied into a swap chain the view shows.

use std::result::Result as Outcome;

use maplibre_native_ffi::{
    DxgiSharedTextureRingDescriptor, GpuSync, GpuSyncKind, LogicalSize, MapHandle,
    RenderSessionAttachOptions, RenderSessionHandle, VulkanDeviceHandle, VulkanDeviceOptions,
};
use parallax_inlay::windows::{SwapChain, direct3d_device};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_QUERY_DESC, D3D11_QUERY_EVENT, ID3D11Device1, ID3D11Query, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::{BOOL, Error, Interface as _, Result};

/// One on screen, one ready, one being drawn, as MapLibre's guide advises.
const TEXTURES: u32 = 3;

pub struct Screen {
    vulkan: VulkanDeviceHandle,
    device: ID3D11Device1,
    /// Signals when the GPU has done a copy.
    copied: ID3D11Query,
    swap_chain: Option<SwapChain>,
    /// For the swap chain, once its first frame is in it. `None` from then on.
    shows: Option<async_channel::Sender<SwapChain>>,
}

impl Screen {
    pub fn new(shows: async_channel::Sender<SwapChain>) -> Outcome<Self, String> {
        let (device, copied, gpu) =
            direct3d().map_err(|error| format!("no Direct3D device: {error}"))?;
        // The textures can be shared only on one GPU.
        let options = VulkanDeviceOptions {
            device_luid: Some(&gpu),
            ..Default::default()
        };
        let vulkan = VulkanDeviceHandle::create(Some(&options))
            .map_err(|error| format!("MapLibre needs a GPU with Vulkan: {error}"))?;
        Ok(Self {
            vulkan,
            device,
            copied,
            swap_chain: None,
            shows: Some(shows),
        })
    }

    pub fn attach(
        &self,
        map: &MapHandle,
        size: LogicalSize,
        options: &RenderSessionAttachOptions,
    ) -> maplibre_native_ffi::Result<RenderSessionHandle> {
        let ring = DxgiSharedTextureRingDescriptor {
            logical_size: size,
            texture_count: TEXTURES,
        };
        let (session, attached) =
            map.attach_dxgi_shared_texture_ring(&ring, Some(&self.vulkan), options)?;
        attached.wait()?;
        Ok(session)
    }

    pub fn resize(
        &self,
        session: &RenderSessionHandle,
        size: LogicalSize,
    ) -> maplibre_native_ffi::Result<()> {
        session.discarding().resize(size)
    }

    pub fn has_drawn(&self) -> bool {
        self.shows.is_none()
    }

    /// Shows the newest frame, when there is one.
    pub fn show(&mut self, session: &RenderSessionHandle) -> Outcome<(), String> {
        let said = |error: maplibre_native_ffi::Error| error.to_string();
        let Some(frame) = session.acquire_frame().map_err(said)? else {
            return Ok(());
        };
        let copied = {
            let view = frame.view().map_err(said)?;
            let texture = view.get_dxgi_shared_texture().map_err(said)?;
            let size = [texture.width, texture.height];
            self.copy(HANDLE(texture.handle), size)
        };
        let done = GpuSync {
            kind: GpuSyncKind::CpuComplete,
            ..Default::default()
        };
        // SAFETY: the copy has finished, or never started, and this kind of sync names no graphics object.
        unsafe { frame.release(&done) }.map_err(|error| format!("{error:?}"))?;
        copied.map_err(|error| error.to_string())?;
        let Some(screen) = &self.swap_chain else {
            return Ok(());
        };
        // Waits for the display, so a map that always has more to draw keeps its pace.
        screen.present().map_err(|error| error.to_string())?;
        if let Some(shows) = self.shows.take() {
            shows.try_send(screen.clone()).ok();
        }
        Ok(())
    }

    /// Copies a finished frame into the swap chain, and waits until that is done.
    fn copy(&mut self, frame: HANDLE, size: [u32; 2]) -> Result<()> {
        let screen = match &mut self.swap_chain {
            Some(screen) => &*screen,
            none => none.insert(SwapChain::new(&self.device.cast()?, size)?),
        };
        let buffer = screen.buffer(size)?;
        let mut done = BOOL(0);
        // SAFETY: MapLibre keeps the handle open while the frame is acquired, and both textures are BGRA of one size on
        // one device; `done` outlives the calls that write it.
        unsafe {
            let texture: ID3D11Texture2D = self.device.OpenSharedResource1(frame)?;
            screen.context.CopyResource(&buffer, &texture);
            screen.context.End(&self.copied);
            while !done.as_bool() {
                screen.context.GetData(
                    &self.copied,
                    Some((&raw mut done).cast()),
                    size_of::<BOOL>() as u32,
                    0,
                )?;
                std::thread::yield_now();
            }
        }
        Ok(())
    }
}

/// The device, a query on it, and its GPU's name (LUID) as Vulkan spells it.
fn direct3d() -> Result<(ID3D11Device1, ID3D11Query, [u8; 8])> {
    let device = direct3d_device()?;
    let event = D3D11_QUERY_DESC {
        Query: D3D11_QUERY_EVENT,
        MiscFlags: 0,
    };
    let mut query = None;
    // SAFETY: plain calls on a live device; the out pointer and `event` outlive theirs.
    let gpu = unsafe {
        device.CreateQuery(&event, Some(&mut query))?;
        device
            .cast::<IDXGIDevice>()?
            .GetAdapter()?
            .GetDesc()?
            .AdapterLuid
    };
    let [low, high] = [gpu.LowPart.to_le_bytes(), gpu.HighPart.to_le_bytes()];
    let mut luid = [0; 8];
    luid[..4].copy_from_slice(&low);
    luid[4..].copy_from_slice(&high);
    Ok((device.cast()?, query.ok_or_else(Error::empty)?, luid))
}
