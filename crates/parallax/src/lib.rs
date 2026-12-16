//! Facade crate: the one crate apps and plugins depend on (docs/facade.md). It re-exports GPUI (`parallax::gpui`, not
//! wrapped) and the Parallax crates under short names, and starts the app with the platform behaviour table applied
//! (docs/behaviour.md).

/// Our GPUI fork (`parallax-gpui`), whole. GPUI's macros (`actions!`, `#[derive(IntoElement)]`, `#[gpui::test]`) find
/// it through this crate, so an app needs no `gpui` dependency or `use parallax::gpui;` (patch 0123).
pub use gpui;

mod observe;
pub use observe::{TestSupportExt, TestTextExt};
/// UI integration tests: render a view in a headless window, click, type, scroll and drag it, and query what it
/// painted (docs/test-kit.md). Ported from GPUI Kit's test kit. Run them with `#[parallax::gpui::test]`.
#[cfg(feature = "test-support")]
pub mod test;

/// The OS extension traits on GPUI elements (text selection, formatters).
pub use ::parallax_ext as ext;
/// Icons as editable SVG path data, stroked crisply; morph pairs.
pub use ::parallax_icons as icons;
/// Motion: curves, springs, implicit and layout transitions, the navigator, heroes.
pub use ::parallax_motion as motion;
/// The target → platform table and the platform behaviour table.
pub use ::parallax_platform as platform;
/// The widget library and its theme.
pub use ::parallax_widgets as widgets;

/// Android hooks an app may call (JNI, surfaces, sharing).
#[cfg(target_os = "android")]
pub use ::parallax_android as android;
/// The web's semantics tree switch (docs/web-a11y.md).
#[cfg(target_family = "wasm")]
pub use ::parallax_web as web;

/// Linux backend items: a Wayland native view's buffers (docs/native-view-wayland.md).
#[cfg(target_os = "linux")]
pub mod linux {
    pub use gpui_linux::{Committed, NativeViewBuffers};
}

/// Windows backend items: GPUI's DirectComposition device for hosted visuals (docs/native-view-webview2.md) and a native
/// view's UI Automation provider (docs/desktop-a11y-native-views.md).
#[cfg(target_os = "windows")]
pub mod windows {
    pub use gpui_windows::{
        composition_device, on_composition_device_changed, set_native_view_automation_provider,
    };
}

/// What an app writes daily: GPUI's prelude and core types, the common widgets and theme, the extension traits of
/// widgets, motion and ext, and [`run`]. `use parallax::prelude::*;`. To extend: add an item every example or
/// template imports, or a trait whose methods apps call daily.
pub mod prelude {
    pub use crate::{app, app_fixed, run, run_with_window_when_shown};
    pub use ::parallax_ext::text_field_a11y::TextFieldA11yExt;
    pub use ::parallax_motion::{
        Animatable, AnimateExt, AnimateListExt, AnimatedLayoutExt, Chain, Curve, Curves,
        ImplicitExt, LayoutExt, Lerp, MotionExt,
    };
    pub use ::parallax_widgets::{
        A11yDisabledExt, ActiveTheme, AppBar, Appearance, Button, ButtonVariant, Checkbox,
        Disableable, FocusTrapElement, MenuBuilder, Root, Scaffold, Selectable, StyledExt, Switch,
        Theme,
    };
    pub use gpui::prelude::*;
    pub use gpui::{
        AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, FocusHandle,
        Focusable, Hsla, KeyBinding, Pixels, SharedString, Stateful, Subscription, Task, Window,
        WindowOptions, actions, div, hsla, px, rems, rgb, size,
    };
}

/// The error [`run`] and [`set_platform_gesture_tuning`] return: no GPUI platform or behaviour row for this target.
pub use ::parallax_platform::Error;

/// `android_main!`'s path to parallax-android on every target (it expands to nothing off Android).
#[doc(hidden)]
pub use ::parallax_android as __android;

// Pre-0.4.0 names, removed no earlier than 0.6.0 (docs/facade.md). rustc warns when a `use` names the module itself;
// paths through it (`parallax::parallax_widgets::Theme`) compile without a warning.
#[deprecated(since = "0.4.0", note = "use `parallax::android`")]
pub mod parallax_android {
    pub use ::parallax_android::*;
}
#[deprecated(since = "0.4.0", note = "use `parallax::ext`")]
pub mod parallax_ext {
    pub use ::parallax_ext::*;
}
#[deprecated(since = "0.4.0", note = "use `parallax::motion`")]
pub mod parallax_motion {
    pub use ::parallax_motion::*;
}
#[deprecated(since = "0.4.0", note = "use `parallax::platform`")]
pub mod parallax_platform {
    pub use ::parallax_platform::*;
}
#[deprecated(since = "0.4.0", note = "use `parallax::web`")]
#[cfg(target_family = "wasm")]
pub mod parallax_web {
    pub use ::parallax_web::*;
}
#[deprecated(since = "0.4.0", note = "use `parallax::widgets`")]
pub mod parallax_widgets {
    pub use ::parallax_widgets::*;
}

use std::{cell::RefCell, rc::Rc};

use platform::behaviour::{TuningSource, current_behaviour};

mod app;
mod app_opened;
pub mod native_island;
#[doc(hidden)]
pub mod visibility_lifecycle;
pub use app::{AppBody, app, app_fixed};
#[doc(hidden)]
pub use app::{app_launch, open_app_window, open_app_window_as};
#[doc(hidden)]
pub use app_opened::links_opened;
pub use app_opened::{
    AppAction, AppOpened, OpenedBy, deliver_app_opened, on_app_opened, set_payload_reader,
};

/// Who set the app's gesture tuning last: a GPUI global, so it lives in the app's own state. Unset until the
/// platform row or the app sets the tuning.
struct TuningOwner(TuningSource);

impl gpui::Global for TuningOwner {}

/// Sets the current target's row of the platform behaviour table (Flutter's per-platform gesture feel) as GPUI's
/// gesture tuning, for windows opened after it, with the touch slop the device reports (Android) resolved in, and
/// records the platform as its owner. [`run`] and [`android_main!`] call it before the app's `launch`; an app
/// overrides the tuning afterwards with [`set_gesture_tuning`] (docs/behaviour.md).
pub fn set_platform_gesture_tuning(cx: &mut gpui::App) -> Result<(), platform::Error> {
    let behaviour = current_behaviour()?;
    let reported_touch_slop = cfg_select! {
        target_os = "android" => android::touch_slop(),
        _ => None,
    };
    cx.set_gesture_tuning(behaviour.gesture_tuning(reported_touch_slop));
    cx.set_global(TuningOwner(TuningSource::Platform));
    Ok(())
}

/// The app's own gesture tuning: `cx.set_gesture_tuning` (windows opened afterwards use it), recording the app as its
/// owner, so a device touch slop change (Android, a density change) never overrides it. Use it rather than
/// `cx.set_gesture_tuning`, which the platform may retune (docs/behaviour.md).
pub fn set_gesture_tuning(cx: &mut gpui::App, tuning: gpui::GestureTuning) {
    cx.set_gesture_tuning(tuning);
    cx.set_global(TuningOwner(TuningSource::App));
}

/// [`set_platform_gesture_tuning`], logging why when the platform keeps its own tuning (no row for this target); the
/// row's page transitions as every navigator's defaults (`PageTransitions`, docs/motion-page-transitions.md); and
/// the navigator's back keys (the platform's Back key, not Escape). What [`run`] and [`android_main!`] call; public only for the macro.
/// The theme's row is the app's: it builds the theme once from `platform::behaviour::device_behaviour()`, which
/// probes the device's primary input ([`app`] does so for its window).
#[doc(hidden)]
pub fn apply_platform_behaviour(cx: &mut gpui::App) {
    if let Err(error) = set_platform_gesture_tuning(cx) {
        log::warn!("keeping the platform's gesture tuning: {error}");
    }
    match current_behaviour() {
        Ok(behaviour) => behaviour.page_transitions.set(cx),
        Err(error) => log::warn!("navigators keep Flutter's fallback page transitions: {error}"),
    }
    motion::navigator::bind_back_keys(cx);
    // The app's language follows the OS's (docs/i18n.md); the platform tells `Language::set_system` when it changes.
    widgets::i18n::Language::follow_system(cx);
    // The text field toolbar's Share: Android's share sheet (iOS's edit menu has its own).
    #[cfg(target_os = "android")]
    {
        cx.set_global(widgets::text_field::ShareText(|text| {
            if let Err(error) = android::share_text(text) {
                log::error!("cannot share the selected text: {error}");
            }
        }));
        // Widgets follow the OS layout direction from the first view's report; later changes arrive
        // through device_layout_direction_changed.
        if let Some(rtl) = android::layout_direction() {
            device_layout_direction_changed(cx, rtl);
        }
    }
}

/// What the facade hears from parallax-android ([`android_main!`], native islands); public only for the macro.
#[cfg(target_os = "android")]
#[doc(hidden)]
pub const ANDROID_HOOKS: android::Hooks = android::Hooks {
    touch_slop_changed: device_touch_slop_changed,
    layout_direction_changed: device_layout_direction_changed,
    urls_opened: links_opened,
    locales_changed: widgets::i18n::Language::set_system,
};

/// The OS layout direction changed (`nativeLayoutDirection`): the widgets' global follows it, which
/// redraws every window. What [`android_main!`] hands parallax-android; public only for the macro.
#[doc(hidden)]
pub fn device_layout_direction_changed(cx: &mut gpui::App, rtl: bool) {
    let direction = if rtl {
        widgets::LayoutDirection::Rtl
    } else {
        widgets::LayoutDirection::Ltr
    };
    direction.set_global(cx);
}

/// An Activity's view reported a new device touch slop, `touch_slop`, while the app runs (Android, a density change):
/// sets the behaviour row's new slop on the app's tuning (windows opened later) and on that Activity's `window`'s
/// own tuning (`None` before it opens), while the platform owns the tuning (`Behaviour::retune`). What
/// [`android_main!`] hands parallax-android; public only for the macro.
#[doc(hidden)]
pub fn device_touch_slop_changed(
    cx: &mut gpui::App,
    window: Option<gpui::AnyWindowHandle>,
    touch_slop: gpui::Pixels,
) {
    let reported = Some(touch_slop);
    let behaviour = match current_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => return log::warn!("keeping the platform's gesture tuning: {error}"),
    };
    // Unset: the row was never applied (it failed, logged), so no tuning is the platform's to change.
    let Some(&TuningOwner(source)) = cx.try_global::<TuningOwner>() else {
        return;
    };
    if let Some(tuning) = behaviour.retune(source, cx.gesture_tuning(), reported) {
        log::info!(
            "parallax: gesture tuning's touch slop now {:?}",
            tuning.touch_slop
        );
        cx.set_gesture_tuning(tuning);
    }
    if let Some(window) = window {
        let retuned = window.update(cx, |_, window, _| {
            if let Some(tuning) = behaviour.retune(source, window.gesture_tuning(), reported) {
                window.set_gesture_tuning(tuning);
            }
        });
        if let Err(error) = retuned {
            log::warn!("cannot retune a closing window: {error}");
        }
    }
}

/// Desktop, iOS and web entry point: runs `launch` on the current target's GPUI platform, after applying its
/// platform behaviour row. Returns when the app quits (on the web, once the browser runs it). Android starts from
/// [`android_main!`] instead. On iOS `launch` runs before a scene connects, also in a background start; a window it
/// opens then shows once the scene comes. [`run_with_window_when_shown`] opens it only then.
///
/// On the web the platform carries parallax-web's semantics tree, and its switch is the app's global
/// (`parallax::web::set_semantics_mode`, docs/web-a11y.md); GPUI's HTTP client is the browser's fetch, so images by
/// URL load (an app may set its own in `launch`).
pub fn run(launch: impl FnOnce(&mut gpui::App) + 'static) -> Result<(), platform::Error> {
    #[cfg(target_family = "wasm")]
    let semantics = web::Semantics::new();
    let platform = cfg_select! {
        target_family = "wasm" => platform::web_platform(&semantics),
        _ => platform::current_platform(false)?,
    };
    let links = Rc::new(RefCell::new(Links::BeforeLaunch(Vec::new())));
    let app = gpui::Application::with_platform(platform);
    app.on_open_urls({
        let links = links.clone();
        move |urls| match &mut *links.borrow_mut() {
            Links::BeforeLaunch(held) => held.extend(urls),
            Links::Launched(cx) => cx
                .spawn(async move |cx| cx.update(|cx| links_opened(cx, urls)))
                .detach(),
        }
    });
    app.run(move |cx| {
        #[cfg(target_family = "wasm")]
        {
            cx.set_global(semantics);
            let fetch = gpui_web::FetchHttpClient::new(cx.foreground_executor().to_send());
            cx.set_http_client(std::sync::Arc::new(fetch));
        }
        apply_platform_behaviour(cx);
        if let Links::BeforeLaunch(held) = links.replace(Links::Launched(cx.to_async())) {
            links_opened(cx, held);
        }
        launch(cx)
    });
    Ok(())
}

/// Where [`run`] sends links that opened the app (`on_open_urls`): held until GPUI launched, since macOS brings a
/// cold start's link before it finished launching, then to [`on_app_opened`]'s handler on GPUI's next turn.
enum Links {
    BeforeLaunch(Vec<String>),
    Launched(gpui::AsyncApp),
}

/// When [`run_with_window_when_shown`] opens the window, per target. iOS starts an app in the background (a push, a
/// background task) with no scene to show a window in, and connects one when the person opens the app; GPUI's
/// `Foreground` is that moment (patch 0223). Android has `android_main!`, whose `open_window` runs per Activity. To
/// change a target's: its row.
#[allow(dead_code, reason = "each target builds one variant")]
enum WindowOpens {
    /// Right after `launch`.
    AfterLaunch,
    /// On the first `AppLifecyclePhase::Foreground`.
    WhenForeground,
}

const WINDOW_OPENS: WindowOpens = cfg_select! {
    target_os = "ios" => WindowOpens::WhenForeground,
    _ => WindowOpens::AfterLaunch,
};

/// [`run`] with the app's setup and its window apart, as [`android_main!`] takes them: `launch` runs once per process,
/// also when the OS starts the app with nothing on screen; `open_window` runs once, when the app is first shown. On
/// the desktop and the web that is right after `launch`; on iOS, when a scene connects, which a background start
/// waits for until the person opens the app (docs/run-without-a-window.md). An app that reaches people while closed
/// (notifications, background tasks, location) starts this way.
///
/// ```ignore
/// fn main() -> Result<(), parallax::Error> {
///     parallax::run_with_window_when_shown(launch, open_window)
/// }
/// ```
pub fn run_with_window_when_shown(
    launch: impl FnOnce(&mut gpui::App) + 'static,
    open_window: impl FnOnce(&mut gpui::App) + 'static,
) -> Result<(), platform::Error> {
    run(move |cx| {
        launch(cx);
        match WINDOW_OPENS {
            WindowOpens::AfterLaunch => open_window(cx),
            WindowOpens::WhenForeground => {
                let mut open_window = Some(open_window);
                cx.on_app_lifecycle(move |phase, cx| {
                    if phase == gpui::AppLifecyclePhase::Foreground
                        && let Some(open_window) = open_window.take()
                    {
                        open_window(cx);
                    }
                })
                .detach();
            }
        }
    })
}

/// Android entry point: `parallax_android::android_main!`, applying the platform behaviour row before `launch` and
/// again, per window, when the device's touch slop changes (the facade's job: `parallax_android`'s own macro can't
/// read the table, which `parallax_platform` builds on it).
///
/// Both functions are required. `launch` sets the app up (keys, globals) once per process, as desktop GPUI's
/// launch does; `open_window` opens one window and runs for every `ParallaxActivity`, the first one's right after
/// `launch` (docs/android-multi-window.md). The desktop equivalent is
/// [`run_with_window_when_shown`]`(launch, open_window)`.
#[macro_export]
macro_rules! android_main {
    ($launch:expr, $open_window:expr) => {
        $crate::__android::android_main!(
            |cx: &mut $crate::gpui::App| {
                $crate::apply_platform_behaviour(cx);
                ($launch)(cx)
            },
            $open_window,
            $crate::ANDROID_HOOKS
        );
    };
}
