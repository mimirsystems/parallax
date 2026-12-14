//! Pictures of the views made in Rust (Windows, Linux, the web), for the glass over them to refract
//! (docs/live-images.md). A kind says how a picture is taken and when there is something new; this decides when to take
//! one: only while glass reaches the view, one at a time, at most 30 a second, and always one after the last change.

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{App, DevicePixels, LiveImage, LiveImageFrame, NativeView, Size};

use crate::host::InlayImplementedInRust;

/// From one picture to the next at least: 30 a second, half of what a view moves at, behind glass.
const BETWEEN_PICTURES: Duration = Duration::from_millis(33);

/// Says that a view shows something new, from any thread. Costs nothing while no glass is over the view.
#[derive(Clone, Debug)]
pub struct PictureForGlassChanged(async_channel::Sender<()>);

impl PictureForGlassChanged {
    pub fn send(&self) {
        // Full: the next picture is due already. Closed: the view went.
        self.0.try_send(()).ok();
    }
}

/// Takes a picture of all of the view as it is now, on the main thread: about this size is enough. `None` while there is
/// nothing to show or it can't be read, and the glass then has its fallback colour.
pub type TakePictureForGlass =
    Box<dyn Fn(Size<DevicePixels>) -> Pin<Box<dyn Future<Output = Option<LiveImageFrame>>>>>;

/// Gives `view`, which `rust` implements, its picture for glass, if the kind has one.
pub(crate) fn take_pictures_for_glass(
    view: &NativeView,
    rust: &dyn InlayImplementedInRust,
    cx: &mut App,
) {
    let (changed, changes) = async_channel::bounded(1);
    let changed = PictureForGlassChanged(changed);
    let Some(take) = rust.picture_for_glass(changed.clone()) else {
        return;
    };
    let image = LiveImage::new();
    view.set_picture_for_glass(Some(image.clone()), cx);
    let take = Rc::new(take);
    let size = Rc::new(Cell::new(Size::default()));
    // Running while glass is over the view.
    let taking = RefCell::new(None);
    view.on_picture_for_glass_wanted(move |request, _, cx| {
        let Some(request) = request else {
            drop(taking.take());
            return image.clear();
        };
        size.set(request.size);
        changed.send();
        taking.borrow_mut().get_or_insert_with(|| {
            let (take, size, image) = (take.clone(), size.clone(), image.clone());
            let changes = changes.clone();
            cx.spawn(async move |cx| {
                while changes.recv().await.is_ok() {
                    // Counts from here, not from when the picture is there.
                    let next = cx.background_executor().timer(BETWEEN_PICTURES);
                    match take(size.get()).await {
                        Some(picture) => image.show(picture),
                        None => image.clear(),
                    }
                    next.await;
                }
            })
        });
    });
}
