//! `pdf_view` on Linux (docs/inlay-linux.md): the viewer (viewer.rs) draws on a thread of its own into memory a Wayland
//! surface of the view's shows.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{
    App, ClipboardItem, NativeView, NativeViewTabStops, Pixels, PlatformInput, ScrollTowards, Size,
    Window, size,
};
use parallax_inlay::WireReader;
use parallax_inlay::linux::{self, Alpha, Told, Worker};
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, ScrollableEdges, TakePictureForGlass,
};

use crate::PdfViewProps;
use crate::hand;
use crate::viewer::{self, Order};

pub fn pdf_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let says = event_sender.clone();
    let scrollable = ScrollableEdges::default();
    let scrolls = scrollable.clone();
    let shown = linux::View::new(window, cx, move |told| match told {
        Told::Drawn => event_sender.first_frame_drawn(),
        // It draws when something changes, and never with the GPU.
        Told::Next | Told::Refused => {}
    })
    .map_err(Error::WindowRefusedView)?;
    let frames = shown.frames();
    let (copies, copied) = async_channel::unbounded();
    let viewer = Worker::new("parallax-pdf", cx, move |orders, _| {
        let draw = |bytes: &[u8], [width, height]: [u32; 2]| {
            let size = size(width as i32, height as i32);
            let drawn = frames.draw(size, Alpha::Opaque, |pixels| pixels.copy_from_slice(bytes));
            if let Err(why) = drawn {
                log::error!("inlay-pdf: cannot show the page: {why}");
            }
        };
        let copy = |text| {
            copies.try_send(text).ok();
        };
        viewer::run(says, &orders, &scrolls, draw, copy);
    });
    let viewer = viewer.map_err(|error| Error::CreationFailed("pdf_view", error))?;
    cx.spawn(async move |cx| {
        // Ends with the viewer's thread, whose end of the channel it is.
        while let Ok(text) = copied.recv().await {
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
        }
    })
    .detach();
    Ok(Rc::new(View {
        shown,
        viewer,
        props: RefCell::default(),
        scale: Cell::new(1.),
        scrollable,
    }))
}

struct View {
    shown: linux::View,
    viewer: Worker<Order>,
    props: RefCell<PdfViewProps>,
    scale: Cell<f32>,
    scrollable: ScrollableEdges,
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
        self.viewer.send(Order::Props(mask, props));
        Some(())
    }

    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.shown.screen_proximity_changed(proximity);
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.scale.set(scale);
        let size =
            [size.width, size.height].map(|length| (f32::from(length) * scale).round() as u32);
        self.viewer.send(Order::Size(size, f64::from(scale)));
    }

    fn can_scroll_towards(&self, towards: ScrollTowards) -> bool {
        self.scrollable.contains(towards)
    }

    fn tab_stops(&self) -> NativeViewTabStops {
        NativeViewTabStops::OneTabStop
    }

    fn handle_input(&self, input: &PlatformInput) -> bool {
        let order = hand::order(input, self.scale.get());
        let used = order.is_some();
        if let Some(order) = order {
            self.viewer.send(order);
        }
        used
    }
}
