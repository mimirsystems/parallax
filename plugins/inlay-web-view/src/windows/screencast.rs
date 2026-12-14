//! The page's pictures for the glass over its view: the DevTools protocol's screencast, the one way WebView2 has that
//! says when the page changed. `CapturePreview` doesn't, and Windows.Graphics.Capture takes no DirectComposition visual.
//! The page sends one picture and, once that is acknowledged and something changed, the next: nothing while no glass
//! takes them. Pictures are JPEGs, so a transparent page has a ground of its own in them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use base64::Engine as _;
use parallax::gpui::{
    BackgroundExecutor, DevicePixels, Image, ImageFormat, LiveImageFrame, Size, SvgRenderer,
};
use serde::Deserialize;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
    take_pwstr,
};
use windows::core::{HSTRING, PWSTR, Result, w};

pub struct Screencast {
    webview: ICoreWebView2,
    /// Its pictures come for as long as it is kept.
    _pictures: ICoreWebView2DevToolsProtocolEventReceiver,
    newest: Rc<RefCell<Option<Newest>>>,
    /// The size it was started for.
    started: Cell<Option<Size<DevicePixels>>>,
}

/// The newest picture, as the protocol has it.
struct Newest {
    json: String,
    /// The page waits for that before the next one.
    acknowledged: bool,
}

/// `Page.screencastFrame`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Picture {
    data: String,
    session_id: i64,
}

impl Screencast {
    /// Tells `changed` of each picture that comes.
    pub fn new(webview: &ICoreWebView2, changed: impl Fn() + 'static) -> Result<Rc<Self>> {
        let newest = Rc::new(RefCell::new(None));
        let keeps = newest.clone();
        let heard = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut json = PWSTR::null();
                // SAFETY: plain getter on live arguments; its string is the caller's to free, as `take_pwstr` does.
                unsafe { args.ParameterObjectAsJson(&mut json) }?;
                keeps.replace(Some(Newest {
                    json: take_pwstr(json),
                    acknowledged: false,
                }));
                changed();
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: plain calls on a live webview; the out pointer outlives its call.
        let pictures = unsafe {
            let pictures = webview.GetDevToolsProtocolEventReceiver(w!("Page.screencastFrame"))?;
            pictures.add_DevToolsProtocolEventReceived(&heard, &mut token)?;
            pictures
        };
        Ok(Rc::new(Self {
            webview: webview.clone(),
            _pictures: pictures,
            newest,
            started: Cell::default(),
        }))
    }

    fn call(&self, method: &'static str, parameters: serde_json::Value) {
        let done =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
                if let Err(error) = result {
                    log::warn!("inlay-web-view: no glass over the page: {method}: {error}");
                }
                Ok(())
            }));
        let (name, parameters) = (HSTRING::from(method), HSTRING::from(parameters.to_string()));
        // SAFETY: plain call on a live webview; the strings outlive it.
        let called = unsafe {
            self.webview
                .CallDevToolsProtocolMethod(&name, &parameters, &done)
        };
        if let Err(error) = called {
            log::warn!("inlay-web-view: no glass over the page: {method}: {error}");
        }
    }

    /// The newest picture, at most as large as `wanted`; the same one again while the page stands still.
    pub async fn take(
        self: Rc<Self>,
        wanted: Size<DevicePixels>,
        background: BackgroundExecutor,
        svg_renderer: SvgRenderer,
    ) -> Option<LiveImageFrame> {
        if self.started.replace(Some(wanted)) != Some(wanted) {
            self.call(
                "Page.startScreencast",
                serde_json::json!({
                    "format": "jpeg",
                    "maxWidth": wanted.width.0,
                    "maxHeight": wanted.height.0,
                    "maxFramesInFlight": 1,
                }),
            );
        }
        let (picture, acknowledge) = {
            let mut newest = self.newest.borrow_mut();
            let newest = newest.as_mut()?;
            let picture = serde_json::from_str::<Picture>(&newest.json)
                .inspect_err(|error| log::warn!("inlay-web-view: no glass over the page: {error}"));
            let before = std::mem::replace(&mut newest.acknowledged, true);
            (picture.ok()?, !before)
        };
        if acknowledge {
            let parameters = serde_json::json!({ "sessionId": picture.session_id });
            self.call("Page.screencastFrameAck", parameters);
        }
        let frame = background.spawn(async move { decode(&picture.data, svg_renderer) });
        frame
            .await
            .inspect_err(|error| log::warn!("inlay-web-view: no glass over the page: {error:#}"))
            .ok()
    }
}

fn decode(data: &str, svg_renderer: SvgRenderer) -> anyhow::Result<LiveImageFrame> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
    let image = Image::from_bytes(ImageFormat::Jpeg, bytes).to_image_data(svg_renderer)?;
    let size = image.size(0);
    let pixels = image.as_bytes(0).unwrap_or_default().to_vec();
    Ok(LiveImageFrame::bgra8(
        size,
        size.width.0 as u32 * 4,
        pixels,
    )?)
}
