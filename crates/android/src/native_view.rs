//! Native views on Android: the app's `View` or `SurfaceControl` under GPUI's surface, showing through the hole the
//! wgpu renderer cuts (patch 0047). This side decides; Java's `NativeViews` acts (lays a View out, moves a
//! SurfaceControl with GPUI's frame, moves Android focus) and its `NativeViewTouchDispatcher` forwards touches. How it
//! fits together: docs/native-view-android.md.

use std::{
    any::Any,
    cell::{Cell, OnceCell, RefCell},
    ffi::c_void,
    ptr::NonNull,
    rc::{Rc, Weak},
};

use gpui::{
    DevicePixels, NativeViewA11yNode, NativeViewFocusAnswer, NativeViewFocusEntry, NativeViewId,
    Pixels, Point, Scene, ScrollTowards, Window, native_view_placement::background, point,
};
use jni::{
    JNIEnv,
    objects::{GlobalRef, JClass, JIntArray, JObject, JValue},
};

use crate::{
    Error,
    a11y::{Importance, Stitched},
    activity_window::ActivityWindow,
    native_view_placement::{self, GroupPlacement, Placement, placements},
};

/// One attached view. Kept alive by the `NativeView`'s attachment; dropping it removes the view from the Activity.
struct AttachedView {
    id: NativeViewId,
    /// The view's key in Java's `NativeViews`.
    handle: i32,
    /// The Activity's `NativeViews`, which removes the view on drop. Weak: an app keeping its `NativeView` past the
    /// Activity must not keep the Activity alive (Java's `NativeViews` holds it).
    host: Weak<GlobalRef>,
    placement: Cell<Placement>,
    /// The Android `View` accessibility services read in its placeholder's place (docs/android-a11y.md#native-views);
    /// `None` for a `SurfaceControl` or an `in_surface` View, which only a graft makes readable.
    a11y_view: Option<GlobalRef>,
}

/// Removing the view from the Activity's hierarchy is freeing what `attach` added. Nothing to remove once the
/// Activity is gone.
impl Drop for AttachedView {
    fn drop(&mut self) {
        let Some(host) = self.host.upgrade() else {
            return;
        };
        let detached = with_env(|env| {
            env.call_method(host.as_obj(), "detach", "(I)V", &[JValue::Int(self.handle)])?
                .v()
        });
        if let Err(error) = detached {
            log::error!(
                "parallax: cannot remove native view {}: {error}",
                self.handle
            );
        }
    }
}

/// One Activity's native views. Main thread only.
#[derive(Default)]
pub(crate) struct NativeViews {
    /// Java's `NativeViews`, sent once the Activity's view exists (`nativeViewCreated`). The one strong reference: it
    /// goes with the Activity's window.
    host: OnceCell<Rc<GlobalRef>>,
    views: RefCell<Vec<Weak<AttachedView>>>,
    /// The scroll groups of the last scene, as Java has them.
    groups: RefCell<Vec<GroupPlacement>>,
    next_handle: Cell<i32>,
    /// The underlay's colour as Java last set it ([`native_view_placement::argb`]).
    background: Cell<i32>,
    /// The Views GPUI's last accessibility tree stitches in, by placeholder node.
    stitched: RefCell<Stitched>,
}

impl NativeViews {
    pub(crate) fn created(&self, host: GlobalRef) {
        if self.host.set(Rc::new(host)).is_err() {
            log::error!("parallax: a second NativeViews for one Activity ignored");
        }
    }

    /// Runs `f` on the Activity's `ParallaxActivityHost`: itself, or what `ParallaxNativeIslandView` added to someone
    /// else's.
    pub(crate) fn with_parallax_host<R>(
        &self,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> Result<R, jni::errors::Error>,
    ) -> Result<R, Error> {
        let native_views = self.host.get().ok_or(Error::NoActivityForWindow)?;
        with_env(|env| {
            let host = env
                .call_method(
                    native_views.as_obj(),
                    "host",
                    "()Lio/github/xuckless/parallax/ParallaxActivityHost;",
                    &[],
                )?
                .l()?;
            f(env, &host)
        })
    }

    /// `PlatformWindow::attach_native_view`: hands the app's object to Java, hidden until a frame places it.
    ///
    /// # Safety
    /// `view` is a live JNI reference (local or global), valid for this call, to an `android.view.View` without a
    /// parent, an `android.view.SurfaceControl` or an `InSurface` ([`in_surface`]).
    pub(crate) unsafe fn attach(
        &self,
        id: NativeViewId,
        view: NonNull<c_void>,
    ) -> Option<Box<dyn Any>> {
        let host = self.host.get()?;
        // SAFETY: the caller passes a live JNI reference; `JObject` frees nothing on drop.
        let object = unsafe { JObject::from_raw(view.as_ptr().cast()) };
        let handle = self.next_handle.replace(self.next_handle.get() + 1);
        let attached = with_env(|env| {
            let args = [JValue::Int(handle), JValue::Object(&object)];
            env.call_method(host.as_obj(), "attach", "(ILjava/lang/Object;)Z", &args)?
                .z()
        });
        match attached {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                log::error!("parallax: cannot attach a native view: {error}");
                return None;
            }
        }
        log::info!("parallax: native view {handle} attached");
        let a11y_view = with_env(|env| {
            let view = env
                .call_method(
                    host.as_obj(),
                    "a11yView",
                    "(I)Landroid/view/View;",
                    &[JValue::Int(handle)],
                )?
                .l()?;
            (!view.is_null())
                .then(|| env.new_global_ref(view))
                .transpose()
        });
        let a11y_view = a11y_view.unwrap_or_else(|error| {
            log::error!("parallax: native view {handle} stays out of accessibility: {error}");
            None
        });
        let view = Rc::new(AttachedView {
            id,
            handle,
            host: Rc::downgrade(host),
            placement: Cell::new(Placement::Hidden),
            a11y_view,
        });
        self.views.borrow_mut().push(Rc::downgrade(&view));
        Some(Box::new(view))
    }

    /// Before the renderer draws `scene`: every view the scene moves, resizes, restacks, shows or hides goes to Java
    /// in one call, which places it with this frame, with the scroll groups and the colour under the views. A scroll
    /// step moves only its group. A frame that changes nothing costs nothing.
    pub(crate) fn place(&self, scene: &Scene) {
        self.views
            .borrow_mut()
            .retain(|view| view.strong_count() > 0);
        let (groups, placed) = placements(&scene.native_views);
        // Nothing is committed yet: placements, groups and background are recorded only
        // once Java has taken them, so a failed call is retried by the next identical
        // frame instead of leaving the views misplaced until something else changes.
        let pending: Vec<(Rc<AttachedView>, Placement)> = self
            .attached()
            .iter()
            .filter_map(|view| {
                // Hidden too when the content mask leaves none of it.
                let next = scene
                    .native_views
                    .iter()
                    .zip(&placed)
                    .find(|(painted, _)| painted.id == view.id)
                    .and_then(|(_, placement)| *placement)
                    .unwrap_or(Placement::Hidden);
                (view.placement.get() != next).then(|| (Rc::clone(view), next))
            })
            .collect();
        let records: Vec<i32> = pending
            .iter()
            .flat_map(|(view, next)| next.record(view.handle))
            .collect();
        let regrouped = *self.groups.borrow() != groups;
        let group_records: Vec<i32> = groups.iter().flat_map(|group| group.record()).collect();
        let background = native_view_placement::argb(background(&scene.native_views));
        let recoloured = self.background.get() != background;
        let Some(host) = self
            .host
            .get()
            .filter(|_| recoloured || regrouped || !records.is_empty())
        else {
            return;
        };
        let placed = with_env(|env| {
            let [groups, views] = [&group_records, &records].map(|ints| {
                let array = env.new_int_array(ints.len() as i32)?;
                env.set_int_array_region(&array, 0, ints)?;
                Ok::<_, jni::errors::Error>(array)
            });
            let (groups, views) = (groups?, views?);
            let args = [
                JValue::Int(background),
                JValue::Object(&groups),
                JValue::Object(&views),
            ];
            env.call_method(host.as_obj(), "place", "(I[I[I)V", &args)?
                .v()
        });
        match placed {
            Ok(()) => {
                for (view, next) in &pending {
                    view.placement.set(*next);
                }
                self.groups.replace(groups);
                self.background.replace(background);
            }
            Err(error) => log::error!("parallax: cannot place native views: {error}"),
        }
    }

    /// GPUI's surface was recreated: Java moved the child surfaces to it, hidden, so the next frame places every view
    /// again.
    pub(crate) fn surface_replaced(&self) {
        for view in self.views.borrow().iter().filter_map(Weak::upgrade) {
            view.placement.set(Placement::Hidden);
        }
        self.groups.borrow_mut().clear();
    }

    /// Java's handle of view `id`, or -1 for none (or a view not attached here).
    pub(crate) fn handle(&self, id: Option<NativeViewId>) -> i32 {
        self.views
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .find(|view| Some(view.id) == id)
            .map_or(-1, |view| view.handle)
    }

    /// The view Java knows by `handle`; -1 is none.
    pub(crate) fn id(&self, handle: i32) -> Option<NativeViewId> {
        self.attached()
            .iter()
            .find(|view| view.handle == handle)
            .map(|view| view.id)
    }

    /// `PlatformWindow::a11y_native_views`, before each accessibility tree update: the placeholders that stand for
    /// Views from now on. A View whose placeholder came is made important for accessibility, one whose placeholder
    /// went is hidden again ([`Stitched::importance_changes`]).
    pub(crate) fn set_a11y_nodes(&self, nodes: &[NativeViewA11yNode]) {
        let views = self.attached();
        let next = Stitched(
            nodes
                .iter()
                .filter_map(|node| {
                    let view = views
                        .iter()
                        .find(|view| view.id == node.view && view.a11y_view.is_some())?;
                    Some((node.node_id, view.handle))
                })
                .collect(),
        );
        let changes = self.stitched.borrow().importance_changes(&next);
        let Some(host) = self.host.get() else {
            return;
        };
        // Committed per successful call: a change Java refused is re-derived (and
        // retried) next update, instead of being recorded as done.
        let mut applied = self.stitched.borrow().clone();
        for (handle, importance) in changes {
            let set = with_env(|env| {
                let args = [JValue::Int(handle), JValue::Int(importance as i32)];
                env.call_method(
                    host.as_obj(),
                    "setImportantForAccessibility",
                    "(II)V",
                    &args,
                )?
                .v()
            });
            match set {
                Ok(()) => match importance {
                    Importance::Auto => {
                        applied
                            .0
                            .extend(next.0.iter().filter(|(_, h)| *h == handle).cloned());
                    }
                    Importance::NoHideDescendants => {
                        applied.0.retain(|(_, h)| *h != handle);
                    }
                },
                Err(error) => {
                    log::error!(
                        "parallax: cannot set native view {handle}'s accessibility: {error}"
                    )
                }
            }
        }
        self.stitched.replace(applied);
    }

    /// The View accessibility `node` stands for, which its parent's node info adds as a real child
    /// (`addChild(View)`), so TalkBack reads the View's own tree in reading order (docs/android-a11y.md#native-views).
    pub(crate) fn a11y_view(&self, node: &accesskit_consumer::NodeRef) -> Option<GlobalRef> {
        let handle = self.stitched.borrow().view_at(node)?;
        self.attached()
            .into_iter()
            .find(|view| view.handle == handle)?
            .a11y_view
            .clone()
    }

    fn attached(&self) -> Vec<Rc<AttachedView>> {
        self.views
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    }

    /// Whether what view `id` shows at `position`, in pixels of GPUI's view, can still scroll towards an edge.
    pub(crate) fn can_scroll_towards(
        &self,
        id: NativeViewId,
        position: Point<Pixels>,
        towards: ScrollTowards,
    ) -> bool {
        let Some(host) = self.host.get() else {
            return false;
        };
        // NativeViewScrollers' numbers.
        let towards = match towards {
            ScrollTowards::Top => 0,
            ScrollTowards::Bottom => 1,
            ScrollTowards::Left => 2,
            ScrollTowards::Right => 3,
        };
        let args = [
            JValue::Int(self.handle(Some(id))),
            JValue::Float(position.x.into()),
            JValue::Float(position.y.into()),
            JValue::Int(towards),
        ];
        with_env(|env| {
            env.call_method(host.as_obj(), "canScrollTowards", "(IFFI)Z", &args)?
                .z()
        })
        .unwrap_or_else(|error| {
            log::error!("parallax: cannot ask a native view where it can scroll: {error}");
            false
        })
    }

    /// `PlatformWindow::set_focused_native_view`: Android focus (keys, Back, the IME) goes into view `id`'s View, or
    /// back to GPUI's view for `None`. A View that takes it by itself is told to GPUI
    /// ([`ActivityWindow::focus_native_view`]).
    pub(crate) fn focus(
        &self,
        view: Option<(NativeViewId, NativeViewFocusEntry)>,
    ) -> NativeViewFocusAnswer {
        let Some(host) = self.host.get() else {
            return NativeViewFocusAnswer::NothingToFocus;
        };
        let handle = self.handle(view.map(|(id, _)| id));
        // `View.FOCUS_*`, or 0 for the part that had focus before.
        let direction = match view.map_or(NativeViewFocusEntry::default(), |(_, entry)| entry) {
            NativeViewFocusEntry::AtPartFocusedBefore => 0,
            NativeViewFocusEntry::AtFirstPart => 2,
            NativeViewFocusEntry::AtLastPart => 1,
        };
        let focused = with_env(|env| {
            let arguments = [JValue::Int(handle), JValue::Int(direction)];
            env.call_method(host.as_obj(), "focus", "(II)Z", &arguments)?
                .z()
        });
        match focused {
            Ok(true) => NativeViewFocusAnswer::TookFocus,
            Ok(false) => NativeViewFocusAnswer::NothingToFocus,
            Err(error) => {
                log::error!("parallax: cannot move focus to native view {handle}: {error}");
                NativeViewFocusAnswer::NothingToFocus
            }
        }
    }
}

/// Runs `f` with the JNI env of the main thread, where every caller runs. A Java exception becomes the error, cleared.
fn with_env<R>(f: impl FnOnce(&mut JNIEnv) -> Result<R, jni::errors::Error>) -> Result<R, Error> {
    let shell = crate::host::shell()?;
    let mut env = shell.vm.get_env()?;
    let result = env.with_local_frame(8, |env| f(env));
    if result.is_err() && env.exception_check()? {
        env.exception_describe()?;
        env.exception_clear()?;
    }
    Ok(result?)
}

/// The Activity showing `window`, and its native views.
pub(crate) fn activity_window(window: &Window) -> Result<Rc<ActivityWindow>, Error> {
    crate::host::shell()?
        .window_for(window.window_handle())
        .ok_or(Error::NoActivityForWindow)
}

/// Runs `f` with the main thread's JNI env and the Android `Activity` showing `window`: the `Context` an app builds
/// its native views with (a `WebView`, a `SurfaceView`). Call it on the main thread, where GPUI runs.
///
/// # Errors
/// [`Error::NoActivityForWindow`] for a window no Activity shows, [`Error::Jni`] when Java fails.
pub fn with_activity<R>(
    window: &Window,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> R,
) -> Result<R, Error> {
    with_activity_of(&*activity_window(window)?, f)
}

/// Where GPUI's view of `window` is in its Activity's content view (`android.R.id.content`), in pixels: zero in an
/// Activity of Parallax's own, the island's place in one of another app's. For a plugin that lays Android Views out
/// over a point of GPUI's.
///
/// # Errors
/// [`Error::NoActivityForWindow`] for a window no Activity shows, [`Error::Jni`] when Java fails.
pub fn gpui_view_position_in_activity_content(
    window: &Window,
) -> Result<Point<DevicePixels>, Error> {
    let window = activity_window(window)?;
    let native_views = window.native_views.host.get();
    let native_views = native_views.ok_or(Error::NoActivityForWindow)?;
    with_env(|env| {
        let position: JIntArray = env
            .call_method(native_views.as_obj(), "positionInContent", "()[I", &[])?
            .l()?
            .into();
        let mut at = [0; 2];
        env.get_int_array_region(&position, 0, &mut at)?;
        Ok(point(DevicePixels(at[0]), DevicePixels(at[1])))
    })
}

/// Runs `f` with the main thread's JNI env and the app's own `Context` (`getApplicationContext`), for what outlives
/// every Activity: its class loader, a player, a service. Call it on the main thread, where GPUI runs. With no
/// Activity (an app started without a window), the `Application` the shell holds (docs/run-without-a-window.md).
///
/// # Errors
/// [`Error::NoActivityForWindow`] before any Activity or `ParallaxStartWithoutWindow` ran, [`Error::Jni`] when Java
/// fails.
pub fn with_application<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> R) -> Result<R, Error> {
    let shell = crate::host::shell()?;
    let Some(newest) = shell.newest_window() else {
        let application = shell.application.get().ok_or(Error::NoActivityForWindow)?;
        let mut env = shell.vm.get_env()?;
        return Ok(f(&mut env, application.as_obj()));
    };
    with_activity_of(&newest, |env, activity| {
        let application = env
            .call_method(
                activity,
                "getApplicationContext",
                "()Landroid/content/Context;",
                &[],
            )?
            .l()?;
        let result = f(env, &application);
        env.delete_local_ref(application)?;
        Ok(result)
    })?
}

/// [`with_activity`] for an Activity's window as the backend holds it.
pub(crate) fn with_activity_of<R>(
    activity_window: &ActivityWindow,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> R,
) -> Result<R, Error> {
    let host = activity_window
        .native_views
        .host
        .get()
        .ok_or(Error::NoActivityForWindow)?;
    let shell = crate::host::shell()?;
    let mut env = shell.vm.get_env()?;
    let context = match env
        .call_method(host.as_obj(), "context", "()Landroid/content/Context;", &[])
        .and_then(|value| value.l())
    {
        Ok(context) => context,
        Err(error) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            return Err(Error::Jni(error));
        }
    };
    let result = f(&mut env, &context);
    env.delete_local_ref(context)?;
    Ok(result)
}

/// Wraps `view` (an `android.view.View` without a parent) so `NativeView::new` hosts it in a surface of its own
/// (`SurfaceControlViewHost`, API 34+), placed with GPUI's frame instead of a frame behind it. Opt-in, for views
/// without text input (video, a map): the hosted View is its own window, so focus, the IME and accessibility don't
/// reach it (docs/native-view-android-hosting.md). Below API 34 the View is hosted as an ordinary one. Pass the
/// returned object to `NativeView::new` in place of the View.
///
/// # Errors
/// [`Error::Jni`] when Java fails.
pub fn in_surface<'local>(
    env: &mut JNIEnv<'local>,
    view: &JObject,
) -> Result<JObject<'local>, Error> {
    // By the app's class loader: by its name alone, with no Java of the app's on the stack (a GPUI callback), JNI asks
    // Android's, which has no class of an app.
    let context = env
        .call_method(view, "getContext", "()Landroid/content/Context;", &[])?
        .l()?;
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string("io.github.xuckless.parallax.InSurface")?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(env.new_object(
        JClass::from(class),
        "(Landroid/view/View;)V",
        &[JValue::Object(view)],
    )?)
}
