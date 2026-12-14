//! `pdf_view` on Windows (docs/inlay-windows.md): the viewer (viewer.rs) draws into a swap chain on a thread of its own,
//! and the view shows that in a visual on GPUI's DirectComposition device.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;

use parallax::gpui::{
    App, ClipboardItem, NativeViewTabStops, Pixels, PlatformInput, ScrollTowards, Size, Window,
};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScrollableEdges, TakePictureForGlass, windows,
};

use crate::PdfViewProps;
use crate::hand;
use crate::viewer::{self, Order};

/// What the viewer's thread leaves to the main one.
enum Told {
    Picture(windows::SwapChain),
    Copied(String),
}

pub fn pdf_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let shown = windows::View::new("pdf_view", &event_sender, window)?;
    let (orders, ordered) = mpsc::channel();
    let (tell, told) = async_channel::unbounded();
    let says = event_sender.clone();
    let scrollable = ScrollableEdges::default();
    let scrolls = scrollable.clone();
    std::thread::Builder::new()
        .name("parallax-pdf".into())
        .spawn(move || {
            let mut canvas = windows::Canvas::default();
            let draw = |bytes: &[u8], size: [u32; 2]| {
                let stride = size[0] as usize * 4;
                let drawn = canvas.draw(windows::Pixels {
                    bytes,
                    stride,
                    size,
                });
                match drawn {
                    Ok(None) => {}
                    Ok(Some(swap_chain)) => {
                        tell.try_send(Told::Picture(swap_chain)).ok();
                    }
                    Err(error) => log::error!("inlay-pdf: cannot show the page: {error}"),
                }
            };
            let copy = |text| {
                tell.try_send(Told::Copied(text)).ok();
            };
            viewer::run(says, &ordered, &scrolls, draw, copy);
        })
        .map_err(|error| Error::CreationFailed("pdf_view", error.to_string()))?;
    let view = Rc::new(View {
        event_sender,
        shown,
        orders,
        props: RefCell::default(),
        scale: Cell::new(1.),
        scrollable,
    });
    let alive = Rc::downgrade(&view);
    cx.spawn(async move |cx| {
        // Ends with the viewer's thread, whose end of the channel it is.
        while let Ok(told) = told.recv().await {
            match told {
                Told::Picture(swap_chain) => {
                    if let Some(view) = alive.upgrade() {
                        view.show(&swap_chain);
                    }
                }
                Told::Copied(text) => {
                    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
                }
            }
        }
    })
    .detach();
    Ok(view)
}

struct View {
    event_sender: InlayEventSender,
    shown: windows::View,
    orders: mpsc::Sender<Order>,
    props: RefCell<PdfViewProps>,
    scale: Cell<f32>,
    scrollable: ScrollableEdges,
}

impl View {
    /// The viewer's thread ends once the view's `orders` goes.
    fn tell(&self, order: Order) {
        self.orders.send(order).ok();
    }

    fn show(&self, swap_chain: &windows::SwapChain) {
        let shown = (self.shown.show_swap_chain(swap_chain)).and_then(|()| self.shown.commit());
        match shown {
            Ok(()) => self.event_sender.first_frame_drawn(),
            Err(error) => log::error!("inlay-pdf: cannot show the document: {error}"),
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
        Some(())
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.scale.set(scale);
        let size =
            [size.width, size.height].map(|length| (f32::from(length) * scale).round() as u32);
        self.tell(Order::Size(size, f64::from(scale)));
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
            self.tell(order);
        }
        used
    }
}
