//! `map_view` on Linux (docs/inlay-linux.md): MapLibre Native (map.rs) on a thread of its own, its frames shown in a
//! Wayland surface of the view's.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use ashpd::desktop::location::{Accuracy, CreateSessionOptions, LocationProxy};
use futures::StreamExt as _;
use futures::future::{Either, select};
use parallax::gpui::{
    App, BackgroundExecutor, NativeView, NativeViewTabStops, Pixels, PlatformInput, Size, Window,
};
use parallax_inlay::WireReader;
use parallax_inlay::linux::{self, Told, Worker};
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass,
};

use crate::hand;
use crate::map::{self, Order};
use crate::screen::Screen;
use crate::{MapCoordinate, MapViewCommand, MapViewProps};

pub fn map_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let (tell, told) = async_channel::unbounded();
    // One is enough: the map waits for the last picture's.
    let (next, ready) = mpsc::sync_channel(1);
    let refused = Arc::<AtomicBool>::default();
    let shown = {
        let (event_sender, tell, refused) = (event_sender.clone(), tell.clone(), refused.clone());
        linux::View::new(window, cx, move |told| match told {
            Told::Drawn => event_sender.first_frame_drawn(),
            Told::Next => {
                next.try_send(()).ok();
            }
            Told::Refused => {
                // The other pictures already on their way are refused too.
                if !refused.swap(true, Ordering::Relaxed) {
                    tell.try_send(Order::Anew).ok();
                }
            }
        })
        .map_err(Error::WindowRefusedView)?
    };
    let formats = linux::gpu(window, cx).map_or_else(Vec::new, |gpu| gpu.formats);
    let screen = Screen::new(shown.frames(), &formats, ready, refused);
    let map = Worker::new("parallax-map", cx, move |orders, to| {
        map::run(event_sender, screen, to, &orders);
    });
    let view = Rc::new(View {
        shown,
        map: map.map_err(|error| Error::CreationFailed("map_view", error))?,
        tell,
        props: RefCell::default(),
        place: RefCell::default(),
        background: cx.background_executor().clone(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        while let Ok(order) = told.recv().await {
            let Some(view) = alive.upgrade() else {
                return;
            };
            view.map.send(order);
        }
    })
    .detach();
    Ok(view)
}

struct View {
    shown: linux::View,
    map: Worker<Order>,
    /// What other threads and tasks have for the map.
    tell: async_channel::Sender<Order>,
    props: RefCell<MapViewProps>,
    /// Where the person is, while the app wants it shown: the portal's session ends once this goes.
    place: RefCell<Option<async_channel::Sender<()>>>,
    background: BackgroundExecutor,
}

impl View {
    fn locate(&self) {
        let wanted = self.props.borrow().show_user_location;
        let mut place = self.place.borrow_mut();
        match (wanted, place.is_some()) {
            (true, false) => {
                let (held, dropped) = async_channel::bounded(1);
                let tell = self.tell.clone();
                let located = async move {
                    if let Err(error) = locate(tell, dropped).await {
                        log::warn!("inlay-map: the desktop does not say where this is: {error}");
                    }
                };
                self.background.spawn(located).detach();
                *place = Some(held);
            }
            (false, true) => {
                *place = None;
                self.map.send(Order::Here(None));
            }
            (true, true) | (false, false) => {}
        }
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn native_view_attached(&self, view: &NativeView) {
        self.shown.native_view_attached(view);
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        Some(self.shown.picture_for_glass(changed))
    }

    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = Box::new(self.props.borrow().clone());
        self.map.send(Order::Props(mask, props));
        self.locate();
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let MapViewCommand::AnimateCameraTo(camera) = MapViewCommand::read_from(index, from)?;
        self.map.send(Order::AnimateCameraTo(camera));
        Some(())
    }

    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.shown.screen_proximity_changed(proximity);
        self.map
            .send(Order::Seen(proximity != ScreenProximity::Far));
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        let size = [size.width, size.height].map(|length| f32::from(length).round() as u32);
        self.map.send(Order::Size(size, f64::from(scale)));
    }

    fn tab_stops(&self) -> NativeViewTabStops {
        NativeViewTabStops::OneTabStop
    }

    fn handle_input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, &self.props.borrow());
        let used = order.is_some();
        if let Some(order) = order {
            self.map.send(order);
        }
        used
    }
}

/// Tells where the person is, as the desktop's portal says once they let it, until `dropped` closes.
async fn locate(
    tell: async_channel::Sender<Order>,
    dropped: async_channel::Receiver<()>,
) -> Result<(), ashpd::Error> {
    let portal = LocationProxy::new().await?;
    let session = portal
        .create_session(
            CreateSessionOptions::default()
                .set_accuracy(Accuracy::Exact)
                .set_distance_threshold(STEP),
        )
        .await?;
    let mut places = std::pin::pin!(portal.receive_location_updated().await?);
    let answer = match portal.start(&session, None, Default::default()).await {
        Ok(request) => request.response(),
        Err(error) => Err(error),
    };
    while answer.is_ok() {
        let dropped = std::pin::pin!(dropped.recv());
        let Either::Left((Some(at), _)) = select(places.next(), dropped).await else {
            break;
        };
        let here = MapCoordinate {
            latitude: at.latitude(),
            longitude: at.longitude(),
        };
        tell.try_send(Order::Here(Some(here))).ok();
    }
    session.close().await?;
    answer
}

/// The person moved, in metres.
const STEP: u32 = 5;
