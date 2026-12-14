//! A camera on a thread of its own: each picture is drawn for the preview, offered to the code scanner, and written
//! when the app wants a photo.
//!
//! Ported from microsoft/Windows-classic-samples
//! Samples/Win7Samples/multimedia/mediafoundation/MFCaptureD3D/{preview.cpp,device.cpp,BufferLock.h} @
//! 434f6002bdf9cf9829406c3ff2b33387982d6168. Copyright (c) Microsoft Corporation. MIT, see
//! third_party/windows-classic-samples/LICENSE.

use std::sync::mpsc::{self, TryRecvError, TrySendError};

use parallax_inlay::InlayEventSender;
use parallax_inlay::windows::{Canvas, MediaFoundation, Pixels, SwapChain};
use windows::Devices::Enumeration::{DeviceInformation, Panel};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::{Error, HSTRING, Interface as _, PWSTR, Result};

use super::photo;
use crate::scan::{self, Frame};
use crate::{BarcodeFormat, CameraFacing, CameraSessionEvent, CameraSessionProps};

const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// What the camera's thread hears.
pub enum Order {
    Props(Box<CameraSessionProps>),
    Photo,
    End,
}

/// What it draws into: a new one when the camera is another, or the GPU was lost.
pub struct Picture {
    pub swap_chain: SwapChain,
    pub size: [u32; 2],
    pub mirrored: bool,
}

/// The main thread's handle. Dropping it closes the camera and ends the thread.
pub struct Capture(mpsc::Sender<Order>);

impl Capture {
    pub fn start(
        event_sender: InlayEventSender,
        pictures: async_channel::Sender<Picture>,
    ) -> std::io::Result<Self> {
        let (to, orders) = mpsc::channel();
        std::thread::Builder::new()
            .name("parallax-camera".into())
            .spawn(move || match MediaFoundation::start() {
                Ok(_started) => Thread::new(event_sender, pictures).run(&orders),
                Err(error) => fail(
                    &event_sender,
                    format!("Media Foundation cannot start: {error}"),
                ),
            })?;
        Ok(Self(to))
    }

    pub fn tell(&self, order: Order) {
        // The thread ended: it said why.
        self.0.send(order).ok();
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.tell(Order::End);
    }
}

/// Windows has no zoom every camera follows, so it is of the picture: the middle of it, closer.
pub fn zoom(props: &CameraSessionProps) -> f64 {
    // NaN is 1 too.
    props.zoom_factor.max(1.)
}

fn fail(event_sender: &InlayEventSender, why: String) {
    CameraSessionEvent::CameraFailed(why.into()).send_to_app(event_sender);
}

struct Thread {
    event_sender: InlayEventSender,
    pictures: async_channel::Sender<Picture>,
    props: CameraSessionProps,
    camera: Option<Open>,
    canvas: Canvas,
    photo: bool,
    /// The scanner's inbox, which holds one picture: the ones that come while it looks are not scanned.
    scanner: Option<mpsc::SyncSender<(Frame, Vec<BarcodeFormat>)>>,
}

/// A camera that runs.
struct Open {
    reader: IMFSourceReader,
    size: [u32; 2],
    stride: i32,
    mirrored: bool,
}

impl Thread {
    fn new(event_sender: InlayEventSender, pictures: async_channel::Sender<Picture>) -> Self {
        Self {
            event_sender,
            pictures,
            props: CameraSessionProps::default(),
            camera: None,
            canvas: Canvas::default(),
            photo: false,
            scanner: None,
        }
    }

    fn run(&mut self, orders: &mpsc::Receiver<Order>) {
        loop {
            // A closed camera has nothing to do until it hears more.
            let order = match &self.camera {
                Some(_) => orders.try_recv(),
                None => orders.recv().map_err(|_| TryRecvError::Disconnected),
            };
            match order {
                Err(TryRecvError::Disconnected) | Ok(Order::End) => return,
                Err(TryRecvError::Empty) => {
                    if let Err(error) = self.frame() {
                        self.camera = None;
                        self.photo = false;
                        fail(&self.event_sender, format!("the camera stopped: {error}"));
                    }
                }
                Ok(Order::Props(props)) => self.set(*props),
                Ok(Order::Photo) => match &self.camera {
                    Some(_) => self.photo = true,
                    None => fail(&self.event_sender, "the camera is off".into()),
                },
            }
        }
    }

    fn set(&mut self, props: CameraSessionProps) {
        if props.torch_on && !self.props.torch_on {
            log::warn!("inlay-camera: Media Foundation has no torch on Windows");
        }
        let turned = props.facing != self.props.facing;
        self.props = props;
        if turned || !self.props.running {
            self.camera = None;
            // Not of whatever the camera sees when it starts again.
            if std::mem::take(&mut self.photo) {
                fail(
                    &self.event_sender,
                    "the camera stopped before the photo was taken".into(),
                );
            }
        }
        if self.props.running && self.camera.is_none() {
            // Before the new camera's first picture: another size is another swap chain to the view.
            self.canvas = Canvas::default();
            match Open::new(self.props.facing) {
                Ok(camera) => self.camera = Some(camera),
                Err(error) if error.code() == E_ACCESSDENIED => fail(
                    &self.event_sender,
                    "Windows' privacy settings don't let desktop apps use the camera".into(),
                ),
                Err(error) => fail(&self.event_sender, format!("no camera opens: {error}")),
            }
        }
    }

    /// As the sample's `OnReadSample`, without its callback: this thread has nothing else to do, so it waits.
    fn frame(&mut self) -> Result<()> {
        let Some(camera) = &self.camera else {
            return Ok(());
        };
        let (mut flags, mut sample) = (0, None);
        // SAFETY: the out pointers outlive the call, on a live reader made without a callback.
        unsafe {
            camera
                .reader
                .ReadSample(STREAM, 0, None, Some(&mut flags), None, Some(&mut sample))
        }?;
        let ended = MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0;
        if flags & ended as u32 != 0 {
            return Err(MF_E_END_OF_STREAM.into());
        }
        // None: the stream has a gap there.
        let Some(sample) = sample else {
            return Ok(());
        };
        let bytes = camera.read(&sample)?;
        let pixels = Pixels {
            bytes: &bytes,
            stride: camera.size[0] as usize * 4,
            size: camera.size,
        };
        if let Some(swap_chain) = self.canvas.draw(pixels)? {
            let picture = Picture {
                swap_chain,
                size: camera.size,
                mirrored: camera.mirrored,
            };
            self.pictures.try_send(picture).ok();
        }
        let zoomed = crop(pixels, zoom(&self.props));
        if std::mem::take(&mut self.photo) {
            match photo::write(zoomed) {
                Ok(path) => {
                    CameraSessionEvent::PhotoCaptured(path.into()).send_to_app(&self.event_sender)
                }
                Err(error) => fail(
                    &self.event_sender,
                    format!("cannot write the photo: {error}"),
                ),
            }
        }
        if !self.props.scanned_barcode_formats.is_empty() {
            self.scan(zoomed);
        }
        Ok(())
    }

    fn scan(&mut self, pixels: Pixels) {
        let event_sender = &self.event_sender;
        let scanner = self.scanner.get_or_insert_with(|| {
            let (to, frames) = mpsc::sync_channel(1);
            let event_sender = event_sender.clone();
            // Not started: the next picture finds the inbox closed, and tries again.
            std::thread::Builder::new()
                .name("parallax-scan".into())
                .spawn(move || {
                    scan::run(&frames, |code| {
                        CameraSessionEvent::BarcodeScanned(code).send_to_app(&event_sender)
                    })
                })
                .ok();
            to
        });
        let sent = scanner.try_send((
            Frame::new(pixels.bytes, pixels.stride, pixels.size),
            self.props.scanned_barcode_formats.clone(),
        ));
        if let Err(TrySendError::Disconnected(_)) = sent {
            self.scanner = None;
        }
    }
}

/// The middle of `pixels`, `zoom` times closer.
fn crop(pixels: Pixels, zoom: f64) -> Pixels {
    let size = pixels
        .size
        .map(|length| ((f64::from(length) / zoom) as u32).max(1));
    let [x, y] = [0, 1].map(|axis| (pixels.size[axis] - size[axis]) as usize / 2);
    Pixels {
        bytes: pixels
            .bytes
            .get(y * pixels.stride + x * 4..)
            .unwrap_or_default(),
        size,
        ..pixels
    }
}

impl Open {
    /// As the sample's `SetDevice`, with Media Foundation's own converters in place of the sample's.
    fn new(facing: CameraFacing) -> Result<Self> {
        let (device, mirrored) = find(facing)?;
        // SAFETY: plain calls on live objects; the out pointers outlive theirs.
        unsafe {
            let source: IMFMediaSource = device.ActivateObject()?;
            Self::read_from(&source, mirrored).inspect_err(|_| {
                // The source reader shuts down the media source by default, but we might not have gotten that far.
                source.Shutdown().ok();
            })
        }
    }

    fn read_from(source: &IMFMediaSource, mirrored: bool) -> Result<Self> {
        // SAFETY: plain calls on live objects; the out pointers outlive theirs.
        unsafe {
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 1)?;
            let attributes = attributes.ok_or_else(Error::empty)?;
            attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromMediaSource(source, &attributes)?;

            // The camera's best picture that is still smooth, and no more than a preview can show.
            let best = (0..)
                .map_while(|index| reader.GetNativeMediaType(STREAM, index).ok())
                .filter_map(|native| {
                    let [width, height] = pair(native.GetUINT64(&MF_MT_FRAME_SIZE).ok()?);
                    let [frames, seconds] = pair(native.GetUINT64(&MF_MT_FRAME_RATE).ok()?);
                    let area = u64::from(width) * u64::from(height);
                    let smooth = frames >= 24 * seconds.max(1);
                    Some(((area <= 1920 * 1080, smooth, area), native))
                })
                .max_by_key(|(worth, _)| *worth);
            if let Some((_, native)) = best {
                reader
                    .cast::<IMFSourceReaderEx>()?
                    .SetNativeMediaType(STREAM, &native)?;
            }

            let wanted = MFCreateMediaType()?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(STREAM, None, &wanted)?;
            let given = reader.GetCurrentMediaType(STREAM)?;
            let size = pair(given.GetUINT64(&MF_MT_FRAME_SIZE)?);
            // As the sample's `GetDefaultStride`.
            let stride = match given.GetUINT32(&MF_MT_DEFAULT_STRIDE) {
                Ok(stride) => stride as i32,
                Err(_) => MFGetStrideForBitmapInfoHeader(MFVideoFormat_RGB32.data1, size[0])?,
            };
            Ok(Self {
                reader,
                size,
                stride,
                mirrored,
            })
        }
    }

    /// A sample's rows, top first and without gaps, opaque: a camera leaves the fourth byte as it was. As the sample's `VideoBufferLock`.
    fn read(&self, sample: &IMFSample) -> Result<Vec<u8>> {
        let [width, height] = self.size.map(|length| length as usize);
        let row = width * 4;
        let mut bytes = Vec::with_capacity(row * height);
        // SAFETY: both locks hold the buffer's memory in place until the matching unlock, and the first row is
        // `height` rows of `row` bytes, `stride` apart, as the negotiated media type says. The one-dimensional lock's
        // length is checked against that; a bottom-up picture's first row is the last in memory.
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut copy = |first: *const u8, stride: isize| {
                for y in 0..height {
                    let line = std::slice::from_raw_parts(first.offset(y as isize * stride), row);
                    bytes.extend_from_slice(line);
                }
            };
            match buffer.cast::<IMF2DBuffer>() {
                Ok(flat) => {
                    let (mut first, mut stride) = (std::ptr::null_mut(), 0);
                    flat.Lock2D(&mut first, &mut stride)?;
                    copy(first, stride as isize);
                    flat.Unlock2D()?;
                }
                Err(_) => {
                    let (mut data, mut length) = (std::ptr::null_mut(), 0);
                    buffer.Lock(&mut data, None, Some(&mut length))?;
                    let stride = self.stride as isize;
                    let gap = stride.unsigned_abs();
                    let whole = height > 0 && length as usize >= gap * (height - 1) + row;
                    if whole {
                        let first = match stride < 0 {
                            true => data.add(gap * (height - 1)),
                            false => data,
                        };
                        copy(first, stride);
                    }
                    buffer.Unlock()?;
                    if !whole {
                        return Err(MF_E_BUFFERTOOSMALL.into());
                    }
                }
            }
        }
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(bytes)
    }
}

/// Media Foundation's packed sizes and ratios.
fn pair(packed: u64) -> [u32; 2] {
    [(packed >> 32) as u32, packed as u32]
}

/// The camera on `facing`'s side, or the first one: a desktop's has no side. And whether it faces the person, as one
/// without a side does.
fn find(facing: CameraFacing) -> Result<(IMFActivate, bool)> {
    let wanted = match facing {
        CameraFacing::Back => Panel::Back,
        CameraFacing::Front => Panel::Front,
    };
    let mut cameras: Vec<(IMFActivate, Panel)> = cameras()?
        .into_iter()
        .map(|camera| {
            let panel = panel(&camera).unwrap_or(Panel::Unknown);
            (camera, panel)
        })
        .collect();
    if cameras.is_empty() {
        return Err(Error::new(
            MF_E_NO_CAPTURE_DEVICES_AVAILABLE,
            "no camera is connected",
        ));
    }
    let index = cameras
        .iter()
        .position(|(_, panel)| *panel == wanted)
        .unwrap_or(0);
    let (camera, panel) = cameras.swap_remove(index);
    Ok((camera, panel != Panel::Back))
}

fn cameras() -> Result<Vec<IMFActivate>> {
    // SAFETY: plain calls; the out pointers outlive theirs. The array is the caller's: each item is moved out once, and
    // then its memory is freed.
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.ok_or_else(Error::empty)?;
        attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )?;
        let (mut devices, mut count) = (std::ptr::null_mut(), 0);
        MFEnumDeviceSources(&attributes, &mut devices, &mut count)?;
        let cameras = (0..count as usize)
            .filter_map(|index| devices.add(index).read())
            .collect();
        CoTaskMemFree(Some(devices.cast()));
        Ok(cameras)
    }
}

/// Where the camera sits in the device, which a webcam doesn't say.
fn panel(camera: &IMFActivate) -> Result<Panel> {
    let (mut link, mut length) = (PWSTR::null(), 0);
    // SAFETY: the out pointers outlive the call, which makes a string of `length` characters for the caller to free.
    let link = unsafe {
        camera.GetAllocatedString(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            &mut link,
            &mut length,
        )?;
        let text = HSTRING::from_wide(link.as_wide());
        CoTaskMemFree(Some(link.as_ptr().cast()));
        text
    };
    DeviceInformation::CreateFromIdAsync(&link)?
        .join()?
        .EnclosureLocation()?
        .Panel()
}
