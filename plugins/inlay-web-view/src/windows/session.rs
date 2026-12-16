//! The page behind a `web_session`: its environment and composition controller, made asynchronously on the main thread,
//! its settings, scripts and events. WebView2's handlers run from GPUI's own message loop, so they only emit.
//!
//! Ported from tauri-apps/wry src/webview2/mod.rs @ eb9c719f957bb43c5d5507647ee56ebde6d76801 (settings, scripts, IPC,
//! page load, navigation and new-window handlers, script results). Copyright (c) 2020-2023 Ngo Iok Ui & Tauri Programme
//! within The Commons Conservancy. MIT, see third_party/wry/LICENSE.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use parallax::gpui::{NativeViewFocusAnswer, NativeViewFocusExit, SharedString};
use parallax_inlay::WireReader;
use parallax_inlay::{InlayEventSender, InlayImplementedInRust, LiveInlays, ScrollableEdges};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, ContentLoadingEventHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, CursorChangedEventHandler,
    DOMContentLoadedEventHandler, DocumentTitleChangedEventHandler, ExecuteScriptCompletedHandler,
    ExecuteScriptWithResultCompletedHandler, FocusChangedEventHandler, HistoryChangedEventHandler,
    MoveFocusRequestedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    SourceChangedEventHandler, WebMessageReceivedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{E_POINTER, HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{HCURSOR, SetCursor};
use windows::core::{Error, HSTRING, IUnknown, Interface as _, PWSTR, Result};

use super::View;
use super::screencast::Screencast;
use crate::session::{self, PAGE, SETTINGS};
use crate::{
    JavascriptResult, JavascriptToEvaluate, WebPageState, WebSessionCommand, WebSessionEvent,
    WebSessionProps,
};

/// `window.parallax.postMessage(text)`, as wry adds `window.ipc`. A string always: numbers are the scroll script's.
const BRIDGE: &str = "Object.defineProperty(window, 'parallax', { value: Object.freeze({ postMessage: s => window.chrome.webview.postMessage(String(s)) }) });";

/// The page's load.
#[derive(Clone, Copy, PartialEq)]
enum Load {
    Idle,
    Started,
    /// The document has begun to come.
    Content,
    /// WebView2's page about an error comes, not the app's.
    ErrorPage,
}

impl Load {
    /// WebView2 says no more of a load's progress than these steps.
    fn progress(self) -> f64 {
        match self {
            Load::Started => 0.1,
            Load::Content | Load::ErrorPage => 0.5,
            Load::Idle => 1.0,
        }
    }
}

pub struct Session {
    this: Weak<Session>,
    event_sender: InlayEventSender,
    /// The window it was made in, WebView2's parent until a view in another shows it.
    hwnd: HWND,
    props: RefCell<WebSessionProps>,
    life: RefCell<Life>,
    /// The views that show it. The last one has the page; the one before gets it back.
    shown: RefCell<Vec<Weak<View>>>,
    load: Cell<Load>,
    first: RefCell<First>,
    /// The pointer is over the page: its cursor is the one to show.
    over: Cell<bool>,
    /// The page has the window's keyboard.
    focused: Cell<bool>,
    /// The ids of the scripts run in every page.
    scripts: RefCell<Vec<HSTRING>>,
    /// WebView2's own user agent, kept once the app sets another: WebView2 takes an empty one for no change.
    agent: RefCell<Option<HSTRING>>,
    /// The page's pictures for the glass over its view, once there is a page.
    pub screencast: RefCell<Option<Rc<Screencast>>>,
    /// Which ways the page can scroll under the pointer.
    pub scrollable: ScrollableEdges,
}

/// The session's first page.
enum First {
    /// Not there yet: scripts wait for it.
    Coming(Vec<JavascriptToEvaluate>),
    /// The page has content, so a view that shows it has a first frame.
    Shown,
}

enum Life {
    /// Waits for its first props: `private` is read when the page is made.
    New,
    /// WebView2 is on its way; commands wait for it.
    Starting(Vec<WebSessionCommand>),
    /// The page is there, and its first load waits for the scripts that run in it. Commands wait for that load, which
    /// would undo theirs.
    Opening(Page, Vec<WebSessionCommand>),
    Ready(Page),
    /// WebView2 could not start (no runtime); `failed` said why.
    Failed,
}

#[derive(Clone)]
struct Page {
    composition: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
}

impl Session {
    pub fn new(event_sender: InlayEventSender, hwnd: HWND) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            event_sender,
            hwnd,
            props: RefCell::default(),
            life: RefCell::new(Life::New),
            shown: RefCell::default(),
            load: Cell::new(Load::Idle),
            first: RefCell::new(First::Coming(Vec::new())),
            over: Cell::new(false),
            focused: Cell::new(false),
            scripts: RefCell::default(),
            agent: RefCell::default(),
            screencast: RefCell::default(),
            scrollable: ScrollableEdges::default(),
        })
    }

    fn fail(&self, why: impl ToString) {
        WebSessionEvent::LoadingFailed(why.to_string().into()).send_to_app(&self.event_sender);
    }

    /// Runs a call on the page, if there is one; what WebView2 refuses is logged.
    fn page(&self, call: impl FnOnce(&Page) -> Result<()>) {
        let page = match &*self.life.borrow() {
            // Cloned out: a call may come back through a handler.
            Life::Opening(page, _) | Life::Ready(page) => page.clone(),
            Life::New | Life::Starting(_) | Life::Failed => return,
        };
        if let Err(error) = call(&page) {
            log::error!("inlay-web-view: {error}");
        }
    }

    /// Closes a page being discarded: dropping its COM references alone leaks the
    /// WebView2 controller (and its browser process) — `Close()` is the teardown.
    fn close_page(page: &Page) {
        // SAFETY: plain call on a live controller, as in `Drop for Session`.
        unsafe { page.controller.Close().ok() };
    }

    fn start(&self) {
        // A restart discards the old page: close it instead of dropping it live.
        if let Life::Opening(page, _) | Life::Ready(page) =
            self.life.replace(Life::Starting(Vec::new()))
        {
            Self::close_page(&page);
        }
        // Of a page whose browser ended: the next one knows none of them.
        self.scripts.take();
        let this = self.this.clone();
        let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                let Some(session) = this.upgrade() else {
                    return Ok(());
                };
                let made = result
                    .and_then(|()| environment.ok_or_else(|| Error::from(E_POINTER)))
                    .and_then(|environment| session.make_page(&environment));
                if let Err(error) = made {
                    session.give_up(&error);
                }
                Ok(())
            },
        ));
        let options = CoreWebView2EnvironmentOptions::default();
        // SAFETY: the options are this function's own until they become a COM object; the default (null) browser folder
        // is the installed runtime.
        let started = unsafe {
            // Removes the "mini menu": https://github.com/tauri-apps/wry/issues/535
            options.set_additional_browser_arguments(
                "--disable-features=msWebOOUI,msPdfOOUI".to_owned(),
            );
            CreateCoreWebView2EnvironmentWithOptions(
                windows::core::PCWSTR::null(),
                &data_folder(),
                &ICoreWebView2EnvironmentOptions::from(options),
                &made,
            )
        };
        if let Err(error) = started {
            self.give_up(&error);
        }
    }

    /// As wry's `create_controller`, with visual hosting's controller.
    fn make_page(&self, environment: &ICoreWebView2Environment) -> Result<()> {
        let this = self.this.clone();
        let made = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
            move |result, composition| {
                let composition =
                    match result.and_then(|()| composition.ok_or_else(|| Error::from(E_POINTER))) {
                        Ok(composition) => composition,
                        Err(error) => {
                            if let Some(session) = this.upgrade() {
                                session.give_up(&error);
                            }
                            return Ok(());
                        }
                    };
                let controller: ICoreWebView2Controller = composition.cast()?;
                let Some(session) = this.upgrade() else {
                    // Dropped while its page was being made.
                    // SAFETY: plain call on a live controller.
                    return unsafe { controller.Close() };
                };
                // SAFETY: plain call on a live controller.
                let ready = unsafe { controller.CoreWebView2() }.and_then(|webview| {
                    session.open(Page {
                        composition,
                        controller,
                        webview,
                    })
                });
                if let Err(error) = ready {
                    session.give_up(&error);
                }
                Ok(())
            },
        ));
        // SAFETY: `hwnd` is GPUI's window, which outlives the app's use of it on this thread; WebView2 refuses a closed
        // one.
        unsafe {
            let environment: ICoreWebView2Environment10 = environment.cast()?;
            let options = environment.CreateCoreWebView2ControllerOptions()?;
            options.SetIsInPrivateModeEnabled(self.props.borrow().private_browsing)?;
            environment
                .CreateCoreWebView2CompositionControllerWithOptions(self.hwnd, &options, &made)
        }
    }

    /// No first page comes: what waited for it hears so.
    fn refuse_scripts(&self, why: &str) {
        let waiting = match &mut *self.first.borrow_mut() {
            First::Coming(waiting) => std::mem::take(waiting),
            First::Shown => return,
        };
        for JavascriptToEvaluate { id, .. } in waiting {
            let value = SharedString::from(why.to_owned());
            let ok = false;
            WebSessionEvent::JavascriptEvaluated(JavascriptResult {
                id,
                json_or_error_message: value,
                succeeded: ok,
            })
            .send_to_app(&self.event_sender);
        }
    }

    fn give_up(&self, error: &Error) {
        let waited = match self.life.replace(Life::Failed) {
            Life::Starting(waited) => waited,
            Life::Opening(page, waited) => {
                Self::close_page(&page);
                waited
            }
            Life::Ready(page) => {
                Self::close_page(&page);
                Vec::new()
            }
            Life::New | Life::Failed => Vec::new(),
        };
        for command in waited {
            if let WebSessionCommand::EvaluateJavascript(script) = command {
                self.hold(script);
            }
        }
        self.refuse_scripts("WebView2 is not running");
        self.fail(format!("WebView2 cannot start: {error}"));
        self.with_view(|view| {
            view.event_sender.view_failed(error.to_string());
        });
    }

    /// The page is there: its view, its scripts, then its first load. A page that fails
    /// to open is closed here, not dropped live for the caller to leak.
    fn open(&self, page: Page) -> Result<()> {
        let opened = self.open_page(&page);
        if opened.is_err() {
            Self::close_page(&page);
        }
        opened
    }

    fn open_page(&self, page: &Page) -> Result<()> {
        self.listen(page)?;
        self.set(page)?;
        let this = self.this.clone();
        let pictures = Screencast::new(&page.webview, move || {
            if let Some(session) = this.upgrade() {
                session.with_view(View::changed);
            }
        })
        .inspect_err(|error| log::warn!("inlay-web-view: no glass over the page: {error}"));
        self.screencast.replace(pictures.ok());
        let (waited, stale) = match self.life.replace(Life::New) {
            Life::Starting(waited) => (waited, None),
            Life::Opening(old, _) | Life::Ready(old) => (Vec::new(), Some(old)),
            Life::New | Life::Failed => (Vec::new(), None),
        };
        if let Some(old) = stale {
            Self::close_page(&old);
        }
        self.life.replace(Life::Opening(page.clone(), waited));
        self.with_view(|view| self.show(view));
        self.add_scripts(page, true)
    }

    /// The first load has begun: everything that waited for it.
    fn opened(&self) {
        let (page, waited) = match &mut *self.life.borrow_mut() {
            Life::Opening(page, waited) => (page.clone(), std::mem::take(waited)),
            Life::New | Life::Starting(_) | Life::Ready(_) | Life::Failed => return,
        };
        self.life.replace(Life::Ready(page));
        for command in waited {
            self.page(|page| self.run(page, command));
        }
    }

    /// As wry's `set_webview_settings`.
    fn set(&self, page: &Page) -> Result<()> {
        let props = self.props.borrow();
        // SAFETY: plain calls on the live page's settings. The casts fail on a runtime older than the setting.
        unsafe {
            let settings = page.webview.Settings()?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetAreDevToolsEnabled(props.developer_tools_enabled)?;
            settings.SetIsScriptEnabled(props.javascript_enabled)?;
            if let Ok(settings) = settings.cast::<ICoreWebView2Settings2>() {
                let mut own = self.agent.borrow_mut();
                match &props.user_agent {
                    Some(user_agent) => {
                        if own.is_none() {
                            *own = Some(read(|out| settings.UserAgent(out))?.into());
                        }
                        settings.SetUserAgent(&HSTRING::from(user_agent.as_ref()))?;
                    }
                    // Not touched when the app never did: setting it takes the client hints away.
                    None => {
                        if let Some(own) = own.take() {
                            settings.SetUserAgent(&own)?;
                        }
                    }
                }
            }
            if let Ok(settings) = settings.cast::<ICoreWebView2Settings6>() {
                settings.SetIsSwipeNavigationEnabled(props.swipe_navigation_enabled)?;
            }
        }
        Ok(())
    }

    /// Replaces the scripts run in every page, then loads the page when `load`: WebView2 runs only scripts added before
    /// a navigation starts.
    fn add_scripts(&self, page: &Page, load: bool) -> Result<()> {
        let past = self.scripts.take();
        let sources: Vec<HSTRING> = [BRIDGE, session::scrollable_edges_script()]
            .into_iter()
            .chain(
                self.props
                    .borrow()
                    .scripts_run_before_page
                    .iter()
                    .map(AsRef::as_ref),
            )
            .map(HSTRING::from)
            .collect();
        for id in past {
            // SAFETY: plain call on a live webview.
            unsafe { page.webview.RemoveScriptToExecuteOnDocumentCreated(&id) }?;
        }
        let last = sources.len() - 1;
        for (index, source) in sources.iter().enumerate() {
            let this = self.this.clone();
            let added = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
                move |result, id| {
                    let Some(session) = this.upgrade() else {
                        return Ok(());
                    };
                    match result {
                        Ok(()) => session.scripts.borrow_mut().push(HSTRING::from(id)),
                        Err(error) => session.fail(format!("a script was refused: {error}")),
                    }
                    if load && index == last {
                        session.load();
                        session.opened();
                    }
                    Ok(())
                },
            ));
            // SAFETY: plain call on a live webview.
            unsafe {
                page.webview
                    .AddScriptToExecuteOnDocumentCreated(source, &added)
            }?;
        }
        Ok(())
    }

    /// The page the props name.
    fn load(&self) {
        let (url, html) = {
            let props = self.props.borrow();
            (props.url.clone(), props.html.clone())
        };
        self.page(|page| {
            match html {
                // SAFETY: plain call on a live webview.
                Some(html) => {
                    let html = HSTRING::from(html.as_ref());
                    if let Err(error) = unsafe { page.webview.NavigateToString(&html) } {
                        self.fail(format!("the page's text was refused: {error}"));
                    }
                }
                None if url.is_empty() => {}
                None => self.navigate(page, &url),
            }
            Ok(())
        });
    }

    fn navigate(&self, page: &Page, url: &str) {
        // SAFETY: plain call on a live webview. A string that is no URL is refused.
        if let Err(error) = unsafe { page.webview.Navigate(&HSTRING::from(session::address(url))) }
        {
            self.fail(format!("{url}: {error}"));
        }
    }

    fn run(&self, page: &Page, command: WebSessionCommand) -> Result<()> {
        // SAFETY: plain calls on a live webview.
        unsafe {
            match command {
                WebSessionCommand::LoadUrl(url) => {
                    self.navigate(page, &url);
                    Ok(())
                }
                WebSessionCommand::GoBack => page.webview.GoBack(),
                WebSessionCommand::GoForward => page.webview.GoForward(),
                WebSessionCommand::Reload => page.webview.Reload(),
                WebSessionCommand::StopLoading => page.webview.Stop(),
                WebSessionCommand::EvaluateJavascript(script) => match self.hold(script) {
                    Some(script) => self.evaluate(page, script),
                    None => Ok(()),
                },
            }
        }
    }

    /// As wry's `execute_script`.
    fn evaluate(
        &self,
        page: &Page,
        JavascriptToEvaluate { id, source }: JavascriptToEvaluate,
    ) -> Result<()> {
        let source = HSTRING::from(source.as_ref());
        let this = self.this.clone();
        let answer = move |ok: bool, value: String| {
            if let Some(session) = this.upgrade() {
                let value = value.into();
                WebSessionEvent::JavascriptEvaluated(JavascriptResult {
                    id,
                    json_or_error_message: value,
                    succeeded: ok,
                })
                .send_to_app(&session.event_sender);
            }
        };
        match page.webview.cast::<ICoreWebView2_21>() {
            Ok(webview) => {
                let done = ExecuteScriptWithResultCompletedHandler::create(Box::new(
                    move |error, result| {
                        let (ok, value) = match error.and_then(|()| read_result(result)) {
                            Ok(answer) => answer,
                            Err(error) => (false, error.to_string()),
                        };
                        answer(ok, value);
                        Ok(())
                    },
                ));
                // SAFETY: plain call on a live webview.
                unsafe { webview.ExecuteScriptWithResult(&source, &done) }
            }
            // An older runtime answers "null" for a script that threw.
            Err(_) => {
                let done = ExecuteScriptCompletedHandler::create(Box::new(move |error, json| {
                    match error {
                        Ok(()) => answer(true, json),
                        Err(error) => answer(false, error.to_string()),
                    }
                    Ok(())
                }));
                // SAFETY: plain call on a live webview.
                unsafe { page.webview.ExecuteScript(&source, &done) }
            }
        }
    }

    fn tell_state(&self) {
        self.page(|page| {
            let (mut back, mut forward) = Default::default();
            // SAFETY: plain getters on a live webview; the out pointers outlive the calls.
            let state = unsafe {
                page.webview.CanGoBack(&mut back)?;
                page.webview.CanGoForward(&mut forward)?;
                WebPageState {
                    url: read(|out| page.webview.Source(out))?.into(),
                    title: read(|out| page.webview.DocumentTitle(out))?.into(),
                    can_go_back: back.as_bool(),
                    can_go_forward: forward.as_bool(),
                    is_loading: self.load.get() != Load::Idle,
                }
            };
            WebSessionEvent::PageStateChanged(state).send_to_app(&self.event_sender);
            Ok(())
        });
    }

    fn loads(&self, load: Load) {
        self.load.set(load);
        WebSessionEvent::LoadingProgressChanged(load.progress()).send_to_app(&self.event_sender);
        self.tell_state();
    }

    /// The document has content: its view can drop its placeholder, and the scripts that waited for it run.
    fn content(&self) {
        let waiting = match self.first.replace(First::Shown) {
            First::Coming(waiting) => waiting,
            First::Shown => Vec::new(),
        };
        self.with_view(|view| {
            // A new document has none, and may have a style of its own there.
            if view.insets() != Default::default() {
                self.inset(view);
            }
            view.event_sender.first_frame_drawn();
        });
        for script in waiting {
            self.page(|page| self.evaluate(page, script));
        }
    }

    fn is_drawn(&self) -> bool {
        matches!(*self.first.borrow(), First::Shown)
    }

    /// Has `script` wait for the first page, or gives it back when that is there.
    fn hold(&self, script: JavascriptToEvaluate) -> Option<JavascriptToEvaluate> {
        match &mut *self.first.borrow_mut() {
            First::Coming(waiting) => {
                waiting.push(script);
                None
            }
            First::Shown => Some(script),
        }
    }

    /// True when the app takes links with `url`'s scheme, and was given this one.
    fn external(&self, url: &str) -> bool {
        let external = session::external(&self.props.borrow().url_schemes_sent_to_app, url);
        if external {
            WebSessionEvent::LinkSentToApp(url.to_owned().into()).send_to_app(&self.event_sender);
        }
        external
    }

    /// As wry's `attach_handlers` and `attach_ipc_handler`. The handlers live as long as the page, so their
    /// registration tokens are dropped.
    fn listen(&self, page: &Page) -> Result<()> {
        let Page {
            composition,
            controller,
            webview,
        } = page;
        let mut token = 0;
        // Each handler, its session while that lives.
        macro_rules! on {
            ($handler:ident, |$session:ident, $args:ident| $body:expr) => {{
                let this = self.this.clone();
                $handler::create(Box::new(move |_, $args| {
                    let Some($session) = this.upgrade() else {
                        return Ok(());
                    };
                    $body
                }))
            }};
        }
        // A link with one of the app's schemes, in the page or a frame of it.
        let starting = |frame: bool| {
            on!(NavigationStartingEventHandler, |session, args| {
                let Some(args) = args else { return Ok(()) };
                // SAFETY: plain calls on the event's live arguments.
                let url = unsafe { read(|out| args.Uri(out)) }?;
                if session.external(&url) {
                    if !frame {
                        session.refuse_scripts("opened outside");
                    }
                    // SAFETY: as above.
                    return unsafe { args.SetCancel(true) };
                }
                if !frame {
                    session.loads(Load::Started);
                }
                Ok(())
            })
        };
        // SAFETY: plain registrations on the live page; every handler is a COM object WebView2 keeps.
        unsafe {
            webview.add_NavigationStarting(&starting(false), &mut token)?;
            webview.add_FrameNavigationStarting(&starting(true), &mut token)?;
            webview.add_ContentLoading(
                &on!(ContentLoadingEventHandler, |session, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut refused = Default::default();
                    args.IsErrorPage(&mut refused)?;
                    session.loads(match refused.as_bool() {
                        true => Load::ErrorPage,
                        false => Load::Content,
                    });
                    Ok(())
                }),
                &mut token,
            )?;
            webview.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
                &on!(DOMContentLoadedEventHandler, |session, _args| {
                    if session.load.get() == Load::Content {
                        session.content();
                    }
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_NavigationCompleted(
                &on!(NavigationCompletedEventHandler, |session, args| {
                    session.loads(Load::Idle);
                    let Some(args) = args else { return Ok(()) };
                    let (mut ok, mut status) = Default::default();
                    args.IsSuccess(&mut ok)?;
                    args.WebErrorStatus(&mut status)?;
                    // Cancelled: another navigation, `stop` or an external link took over.
                    if ok.as_bool() {
                        session.content();
                    } else if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                        let why = format!("the page did not load (WebView2 error {})", status.0);
                        session.refuse_scripts(&why);
                        session.fail(why);
                    }
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_SourceChanged(
                &on!(SourceChangedEventHandler, |session, _args| {
                    session.tell_state();
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_HistoryChanged(
                &on!(HistoryChangedEventHandler, |session, _args| {
                    session.tell_state();
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_DocumentTitleChanged(
                &on!(DocumentTitleChangedEventHandler, |session, _args| {
                    session.tell_state();
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_WebMessageReceived(
                &on!(WebMessageReceivedEventHandler, |session, args| {
                    let Some(args) = args else { return Ok(()) };
                    if let Ok(edges) = read(|out| args.WebMessageAsJson(out))?.parse() {
                        session.scrollable.set_bits(edges);
                        return Ok(());
                    }
                    let text = read(|out| args.TryGetWebMessageAsString(out))?;
                    WebSessionEvent::PageMessageReceived(text.into())
                        .send_to_app(&session.event_sender);
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_NewWindowRequested(
                &on!(NewWindowRequestedEventHandler, |session, args| {
                    let Some(args) = args else { return Ok(()) };
                    let url = read(|out| args.Uri(out))?;
                    args.SetHandled(true)?;
                    WebSessionEvent::LinkSentToApp(url.into()).send_to_app(&session.event_sender);
                    Ok(())
                }),
                &mut token,
            )?;
            webview.add_ProcessFailed(
                &on!(ProcessFailedEventHandler, |session, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = Default::default();
                    args.ProcessFailedKind(&mut kind)?;
                    match kind {
                        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                            session.fail("WebView2 ended; it starts again with the session's page");
                            session.refuse_scripts("the page is gone");
                            session.first.replace(First::Coming(Vec::new()));
                            session.start();
                        }
                        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                            session.fail("the page's process ended; it is loaded again");
                            session.page(|page| page.webview.Reload());
                        }
                        // WebView2 starts its other processes again by itself.
                        _ => {}
                    }
                    Ok(())
                }),
                &mut token,
            )?;
            for focused in [true, false] {
                let turned = on!(FocusChangedEventHandler, |session, _args| {
                    session.focused.set(focused);
                    Ok(())
                });
                match focused {
                    true => controller.add_GotFocus(&turned, &mut token),
                    false => controller.add_LostFocus(&turned, &mut token),
                }?;
            }
            controller.add_MoveFocusRequested(
                &on!(MoveFocusRequestedEventHandler, |session, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut reason = Default::default();
                    args.Reason(&mut reason)?;
                    args.SetHandled(true)?;
                    let end = match reason {
                        COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT => NativeViewFocusExit::PastLastPart,
                        COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS => {
                            NativeViewFocusExit::BeforeFirstPart
                        }
                        // The page never asks to be focused from code.
                        _ => return Ok(()),
                    };
                    session.with_view(|view| view.event_sender.tab_went_past_end(end));
                    Ok(())
                }),
                &mut token,
            )?;
            composition.add_CursorChanged(
                &on!(CursorChangedEventHandler, |session, _args| {
                    session.show_cursor();
                    Ok(())
                }),
                &mut token,
            )?;
        }
        Ok(())
    }

    /// The view that shows the session, if any.
    fn with_view(&self, tell: impl FnOnce(&View)) {
        let view = self.shown.borrow().last().and_then(Weak::upgrade);
        if let Some(view) = view {
            tell(&view);
        }
    }

    /// By address: also true of a view that is being dropped.
    pub fn shows(&self, view: &View) -> bool {
        let shown = self.shown.borrow();
        shown
            .last()
            .is_some_and(|last| std::ptr::eq(last.as_ptr(), view))
    }

    /// `view` shows the page from here on, whichever did before.
    pub fn show(&self, view: &View) {
        self.forget(view);
        self.shown.borrow_mut().push(view.this.clone());
        view.changed();
        if matches!(*self.life.borrow(), Life::Failed) {
            view.event_sender.view_failed("WebView2 is not running");
            return;
        }
        self.dress(view);
        self.page(|page| {
            // SAFETY: plain calls on a live page; the visual is on the device of the tree GPUI put it in. WebView2 adds
            // its content under the visual, a change that shows only once the device commits, and GPUI commits only for
            // its own frames.
            unsafe {
                page.controller.SetParentWindow(view.hwnd)?;
                page.controller.SetBounds(view.bounds())?;
                page.composition.SetRootVisualTarget(&view.shown.visual)?;
                view.shown.commit()?;
                page.controller.SetIsVisible(view.visible.get())?;
            }
            if self.is_drawn() {
                view.event_sender.first_frame_drawn();
            }
            Ok(())
        });
    }

    /// By address: `view` may be on its way out.
    fn forget(&self, view: &View) {
        self.shown
            .borrow_mut()
            .retain(|shown| shown.strong_count() > 0 && !std::ptr::eq(shown.as_ptr(), view));
    }

    /// `view` goes. The page lives on, in the view before it or hidden.
    pub fn leave(&self, view: &View) {
        let had = self.shows(view);
        self.forget(view);
        if !had {
            return;
        }
        // WebView2 does not say it gives the keyboard back when it is hidden, and GPUI takes it only when its window is
        // activated.
        if self.focused.get() {
            // SAFETY: GPUI's own window, on its thread. A closed one is refused, and needs no keyboard.
            unsafe { SetFocus(Some(view.hwnd)) }.ok();
        }
        let before = self.shown.borrow().last().and_then(Weak::upgrade);
        if let Some(before) = before {
            return self.show(&before);
        }
        self.page(|page| {
            // SAFETY: plain calls on a live page.
            unsafe {
                page.controller.SetIsVisible(false)?;
                page.composition.SetRootVisualTarget(None::<&IUnknown>)
            }
        });
    }

    /// The view's `transparent` and `insets`.
    pub fn dress(&self, view: &View) {
        if !self.shows(view) {
            return;
        }
        self.page(|page| {
            let alpha = if view.transparent() { 0 } else { 255 };
            let color = COREWEBVIEW2_COLOR {
                A: alpha,
                R: 255,
                G: 255,
                B: 255,
            };
            // SAFETY: plain call on a live controller.
            unsafe {
                page.controller
                    .cast::<ICoreWebView2Controller2>()?
                    .SetDefaultBackgroundColor(color)
            }
        });
        self.inset(view);
    }

    fn inset(&self, view: &View) {
        let insets = view.insets();
        let script = session::inset(insets);
        // Nothing set and nothing to take back: the page keeps its own style.
        if insets == Default::default() && !self.is_drawn() {
            return;
        }
        self.page(|page| {
            let done = ExecuteScriptCompletedHandler::create(Box::new(|result, _| result));
            // SAFETY: plain call on a live webview.
            unsafe { page.webview.ExecuteScript(&HSTRING::from(script), &done) }
        });
    }

    pub fn place(&self, view: &View) {
        if self.shows(view) {
            // SAFETY: plain call on a live controller.
            self.page(|page| unsafe { page.controller.SetBounds(view.bounds()) });
        }
    }

    pub fn reveal(&self, view: &View) {
        if self.shows(view) {
            // SAFETY: plain call on a live controller.
            self.page(|page| unsafe { page.controller.SetIsVisible(view.visible.get()) });
        }
    }

    /// Gives the page the keyboard, where `reason` says: WebView2 takes the window's focus and reads the keys itself;
    /// taking it back is the window's job.
    pub fn focus(
        &self,
        view: &View,
        reason: COREWEBVIEW2_MOVE_FOCUS_REASON,
    ) -> NativeViewFocusAnswer {
        let mut answer = NativeViewFocusAnswer::NothingToFocus;
        if self.shows(view) {
            self.page(|page| {
                // SAFETY: plain call on a live controller.
                unsafe { page.controller.MoveFocus(reason) }?;
                answer = NativeViewFocusAnswer::TookFocus;
                Ok(())
            });
        }
        answer
    }

    /// Sends a mouse event at `at`, device px in the page, as the page's own window would have had it.
    pub fn mouse(
        &self,
        kind: COREWEBVIEW2_MOUSE_EVENT_KIND,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
        data: u32,
        [x, y]: [i32; 2],
    ) {
        self.over.set(kind != COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE);
        // SAFETY: plain call on a live controller.
        self.page(|page| unsafe {
            page.composition
                .SendMouseInput(kind, keys, data, POINT { x, y })
        });
    }

    /// The page's cursor, over GPUI's, which GPUI sets on every move.
    pub fn show_cursor(&self) {
        if !self.over.get() {
            return;
        }
        self.page(|page| {
            let mut cursor = HCURSOR::default();
            // SAFETY: a plain getter and a system call with the cursor WebView2 gave.
            unsafe {
                page.composition.Cursor(&mut cursor)?;
                SetCursor(Some(cursor));
            }
            Ok(())
        });
    }
}

impl InlayImplementedInRust for Session {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if matches!(*self.life.borrow(), Life::New) {
            self.start();
            return Some(());
        }
        // While it starts, `open` reads the props when it is ready.
        self.page(|page| {
            if mask & SETTINGS != 0 {
                self.set(page)?;
            }
            let load = mask & PAGE != 0;
            if mask & WebSessionProps::SCRIPTS_RUN_BEFORE_PAGE != 0 {
                self.add_scripts(page, load)?;
            } else if load {
                self.load();
            }
            Ok(())
        });
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let command = WebSessionCommand::read_from(index, from)?;
        if let Life::Starting(waiting) | Life::Opening(_, waiting) = &mut *self.life.borrow_mut() {
            waiting.push(command);
            return Some(());
        }
        if matches!(*self.life.borrow(), Life::Failed)
            && let WebSessionCommand::EvaluateJavascript(script) = command
        {
            self.hold(script);
            self.refuse_scripts("WebView2 is not running");
            return Some(());
        }
        self.page(|page| self.run(page, command));
        Some(())
    }
}

/// Ends the page: WebView2 keeps its processes until then.
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: plain call on a live controller.
        self.page(|page| unsafe { page.controller.Close() });
    }
}

/// Where WebView2 keeps cookies and caches: by the app's name in the person's local data. Its default, next to the
/// executable, is read-only for an installed app.
fn data_folder() -> HSTRING {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    match session::folder(local) {
        Some(folder) => HSTRING::from(folder.join("WebView2").as_path()),
        None => HSTRING::new(),
    }
}

/// A string WebView2 allocates.
///
/// # Safety
/// `get` fills its argument with a string from the COM allocator, or leaves it null.
unsafe fn read(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut text = PWSTR::null();
    get(&mut text)?;
    Ok(take_pwstr(text))
}

/// Whether the script ended well, with its value as JSON or its error.
fn read_result(result: Option<ICoreWebView2ExecuteScriptResult>) -> Result<(bool, String)> {
    let result = result.ok_or_else(|| Error::from(E_POINTER))?;
    let mut ok = Default::default();
    // SAFETY: plain getters on a live result; the out pointers outlive the calls.
    unsafe {
        result.Succeeded(&mut ok)?;
        let value = match ok.as_bool() {
            true => read(|out| result.ResultAsJson(out))?,
            false => {
                let error = result.Exception()?;
                read(|out| error.Message(out))?
            }
        };
        Ok((ok.as_bool(), value))
    }
}
