//! `pdf_view` on the browser's own PDF viewer in an `<iframe>` (docs/inlay-media-web.md). The viewer tells the page
//! around it nothing: no `opened`, `page` or `link`, and it asks for a password itself.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use parallax::gpui::{App, SharedString, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{Error, InlayEventSender, InlayImplementedInRust, LiveInlays};
use web_sys::HtmlIFrameElement;

use crate::{PdfViewEvent, PdfViewProps};
use parallax_inlay::web::{self as dom, Listener};

pub fn pdf_view(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let frame: HtmlIFrameElement = dom::element("pdf_view", "iframe", &[("style", dom::FILL)])?;
    Ok(Rc::new_cyclic(|this: &Weak<View>| {
        let this = this.clone();
        View {
            event_sender,
            _loaded: Listener::new(&frame, "load", move |_| {
                if let Some(view) = this.upgrade()
                    && view.asked.get()
                {
                    view.event_sender.first_frame_drawn();
                }
            }),
            frame,
            props: RefCell::default(),
            asked: Cell::new(false),
        }
    }))
}

struct View {
    event_sender: InlayEventSender,
    frame: HtmlIFrameElement,
    props: RefCell<PdfViewProps>,
    /// The frame has a document to load, not the empty page it starts with.
    asked: Cell<bool>,
    _loaded: Listener,
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.frame)
    }

    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = self.props.borrow();
        // False on a phone's browser, which would download the file instead. An older browser doesn't say.
        let viewer = web_sys::window()
            .and_then(|page| dom::get(&page.navigator(), "pdfViewerEnabled").as_bool())
            .unwrap_or(true);
        self.asked.set(viewer && !props.document_address.is_empty());
        if !viewer {
            let why = SharedString::new_static("this browser has no PDF viewer of its own");
            PdfViewEvent::LoadingFailed(why).send_to_app(&self.event_sender);
            return Some(());
        }
        if props.document_address.is_empty() {
            self.frame.remove_attribute("src").ok();
            return Some(());
        }
        // PDF's open parameters (RFC 8118): another page of the same document is a step within it, not a load.
        let (file, _) = props
            .document_address
            .split_once('#')
            .unwrap_or((&props.document_address, ""));
        self.frame.set_src(&format!(
            "{file}#page={}",
            props.page_index.max(0).saturating_add(1)
        ));
        Some(())
    }
}
