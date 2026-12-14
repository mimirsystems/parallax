//! `map_view` on Windows (docs/inlay-windows.md): MapLibre Native (map.rs) on a thread of its own, its frames shown in a
//! visual on GPUI's DirectComposition device.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use ::windows::Devices::Geolocation::{Geolocator, PositionChangedEventArgs};
use ::windows::Foundation::TypedEventHandler;
use ::windows::core::{Ref, Result as Com};
use parallax::gpui::{App, NativeViewTabStops, Pixels, PlatformInput, Size, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass, windows,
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
    let shown = windows::View::new("map_view", &event_sender, window)?;
    let (orders, ordered) = mpsc::channel();
    let (shows, showed) = async_channel::unbounded();
    let orders = Arc::new(orders);
    let (says, to) = (event_sender.clone(), Arc::downgrade(&orders));
    std::thread::Builder::new()
        .name("parallax-map".into())
        .spawn(move || match Screen::new(shows) {
            Ok(screen) => map::run(says, screen, to, &ordered),
            Err(why) => says.view_failed(why),
        })
        .map_err(|error| Error::CreationFailed("map_view", error.to_string()))?;
    let view = Rc::new(View {
        event_sender,
        shown,
        orders,
        props: RefCell::default(),
        place: RefCell::default(),
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |_| {
        // The map has one swap chain for life, or ends without.
        if let Ok(swap_chain) = showed.recv().await
            && let Some(view) = alive.upgrade()
        {
            view.show(&swap_chain);
        }
    })
    .detach();
    Ok(view)
}

struct View {
    event_sender: InlayEventSender,
    shown: windows::View,
    /// The thread ends once this and `place`'s go.
    orders: Arc<mpsc::Sender<Order>>,
    props: RefCell<MapViewProps>,
    /// Where the person is, while the app wants it shown.
    place: RefCell<Option<Located>>,
}

impl View {
    fn tell(&self, order: Order) {
        // The thread ended: it said why.
        self.orders.send(order).ok();
    }

    fn show(&self, swap_chain: &windows::SwapChain) {
        let shown = (self.shown.show_swap_chain(swap_chain)).and_then(|()| self.shown.commit());
        match shown {
            Ok(()) => self.event_sender.first_frame_drawn(),
            Err(error) => log::error!("inlay-map: cannot show the map: {error}"),
        }
    }

    fn locate(&self) {
        let wanted = self.props.borrow().show_user_location;
        let mut place = self.place.borrow_mut();
        match (wanted, place.is_some()) {
            (true, false) => match Located::new(self.orders.clone()) {
                Ok(located) => *place = Some(located),
                Err(error) => log::warn!("inlay-map: Windows does not say where this is: {error}"),
            },
            (false, true) => {
                *place = None;
                self.tell(Order::Here(None));
            }
            (true, true) | (false, false) => {}
        }
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        Some(self.shown.picture_for_glass(changed))
    }

    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        self.tell(Order::Props(mask, Box::new(self.props.borrow().clone())));
        self.locate();
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let MapViewCommand::AnimateCameraTo(camera) = MapViewCommand::read_from(index, from)?;
        self.tell(Order::AnimateCameraTo(camera));
        Some(())
    }

    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.tell(Order::Seen(proximity != ScreenProximity::Far));
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        let size = [size.width, size.height].map(|length| f32::from(length).round() as u32);
        self.tell(Order::Size(size, f64::from(scale)));
    }

    fn tab_stops(&self) -> NativeViewTabStops {
        NativeViewTabStops::OneTabStop
    }

    fn handle_input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, &self.props.borrow());
        let used = order.is_some();
        if let Some(order) = order {
            self.tell(order);
        }
        used
    }
}

/// Windows tells where the person is until this is dropped. Until the app has their leave, it tells nothing.
struct Located {
    locator: Geolocator,
    token: i64,
}

impl Located {
    fn new(orders: Arc<mpsc::Sender<Order>>) -> Com<Self> {
        let locator = Geolocator::new()?;
        // Windows wants a step or an interval with its events, in metres.
        locator.SetMovementThreshold(5.)?;
        let moved = TypedEventHandler::new(move |_, args: Ref<'_, PositionChangedEventArgs>| {
            let at = args.ok()?.Position()?.Coordinate()?.Point()?.Position()?;
            let here = MapCoordinate {
                latitude: at.Latitude,
                longitude: at.Longitude,
            };
            orders.send(Order::Here(Some(here))).ok();
            Ok(())
        });
        let token = locator.PositionChanged(&moved)?;
        Ok(Self { locator, token })
    }
}

impl Drop for Located {
    fn drop(&mut self) {
        if let Err(error) = self.locator.RemovePositionChanged(self.token) {
            log::warn!("inlay-map: {error}");
        }
    }
}
