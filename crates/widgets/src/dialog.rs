// Ported from longbridge/gpui-kit crates/base/src/dialog.rs, alert_dialog.rs and sheet.rs @ 57db94a. Copyright 2024 -
// 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Also ports the dialog and sheet stack of crates/component/src/root.rs (`WindowState::open_dialog`, `close_dialog`,
// `close_all_dialogs`, `open_sheet_at`, `schedule_initial_focus`, removal after the exit transition) as the `Modals`
// root plugin, and component's dialog/dialog.rs and sheet.rs layout: a fixed header (title, close button,
// description), a scrolling body, a fixed footer; `width` (448 px), the sheet `size` (350 px), the close button,
// `overlay_closable`, the full-window occluding layer, the input shield while closing (`!closing && on_ok`), the
// sheet's border and radius on its inner edge only, and `window_safe_insets` (window_border.rs).
// Changed: one `Dialog` builder for all three: `AlertDialog` is `DialogKind::Alert` (its role, scrim, drag and close
// button defaults are a row of one table) and a sheet is a dialog presented at a window edge (`Presentation::Sheet`),
// so focus, Escape, back, scrim and close order live once; the open state is the plugin's stack, not a
// `DialogHandle` or an `open` flag; the look comes from the theme (scrim material, surface, border, radius, shadow,
// padding, sizes).
// Added: open and close animated with parallax-motion (fade, sheets slide), focus returns where it was, platform back
// closes the top dialog (Flutter's `ModalRoute` popped by back, `PopScope` as `on_cancel`), bottom sheet detents.
//
// The bottom sheet's drag and detents: Ported from flutter/flutter packages/flutter/lib/src/material/bottom_sheet.dart
// and packages/flutter/lib/src/widgets/draggable_scrollable_sheet.dart @ 3.50.1. Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE. Kept: `BottomSheet._handleDragUpdate`, `_handleDragEnd`'s decision
// (`_kMinFlingVelocity`, `_kCloseProgressThreshold`), `_defaultScrollControlDisabledMaxHeightRatio`, the drag anywhere
// on the sheet (`enableDrag`); `_SnappingSimulation._getSnapSize` (snap by position and fling direction) and the
// scroll hand-off of `_DraggableScrollableSheetScrollPosition` (the body's drag grows the sheet before it scrolls; at
// the scroll's top a drag down moves the sheet). Dropped: the widgets, their animation controllers (parallax-motion's
// `Motion` springs to the detent), drag handle states, `onDragStart`/`onDragEnd`, the controller's listenables.
// Detent and backdrop behaviour after gorhom/react-native-bottom-sheet (MIT) and UIKit's
// `UISheetPresentationController`, as API only: no code copied (see docs/widgets-dialog.md, Parity).
// Dropped from gpui-kit: the trigger, backdrop and popup part elements and their macros (a dialog opens from any
// control's handler; the scrim and surface are the theme's), `dismiss_below_y` (a custom title bar's strip), the text
// selection scopes, `DialogClose`'s focus anchor (a close button dispatches `Cancel` from inside the focused dialog).

//! Modal dialogs, alert dialogs and sheets, mounted by [`crate::Root`] above the window's content. See
//! docs/widgets-dialog.md.

use crate::i18n::{Text, text};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use web_time::Instant;

use gpui::{
    AccessibleAction, AnyElement, App, BackGestureEvent, BackGesturePhase, Bounds, Context,
    Corners, DefiniteLength, Edges, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, NavigationDirection,
    ParentElement, Pixels, Point, Render, Role, ScrollEvent, ScrollHandle, ScrollSource,
    SharedString, Size, StatefulInteractiveElement as _, StyleRefinement, Styled as _, TouchEvent,
    TouchId, TouchPhase, WeakEntity, WeakFocusHandle, Window, anchored, canvas, deferred, div,
    point, prelude::FluentBuilder as _, px,
};
use parallax_motion::{
    Motion, Release, Transition,
    navigator::{self, BACK_KEYS},
};

use crate::{
    ActiveTheme as _, Button, ButtonVariant, ControlSize, Customize, Error, FocusTrapElement as _,
    LayoutDirection, Material, MotionTokens, Placement, Root, RootPlugin, State, StyleSheet,
    StyledExt as _,
    actions::{Cancel, Confirm},
    glass::{Arrival, arrive_material, detent_material},
    measure::measure,
    pointer::press_by_touch,
    positioner::frame_insets,
    scaffold::window_corner_radii,
    surface::{Child, SurfaceTier},
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
};

const CONTEXT: &str = "Dialog";

/// Deferred paint priority of the bottom dialog; each one above it adds one. Below popups and tooltips, so a menu
/// or tooltip opened from a dialog shows over it.
pub const DIALOG_PRIORITY: usize = 10;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
    ]);
    // The platform's back keys close the top dialog, as they pop a navigator's page (parallax-motion's table).
    cx.bind_keys(
        BACK_KEYS
            .iter()
            .map(|key| KeyBinding::new(key, navigator::Back, Some(CONTEXT))),
    );
    Root::register_plugin(cx, |_, _| Modals::default());
}

/// Which kind of modal: its accessibility role and how it may be dismissed unless the app says otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    /// A dialog (`Role::Dialog`): the scrim closes it, a bottom sheet drags closed, it has a close button.
    #[default]
    Dialog,
    /// An alert dialog (`Role::AlertDialog`): asks for a decision, so neither the scrim nor a drag closes it and it
    /// has no close button; its footer's buttons answer.
    Alert,
}

/// One kind's defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KindRow {
    role: Role,
    scrim_closes: bool,
    drag_closes: bool,
    close_button: bool,
}

impl DialogKind {
    /// Kind → role and dismissal defaults (gpui-kit's `overlay_closable` and `close_button`, Flutter's
    /// `barrierDismissible` and `enableDrag`). Extend with a row per new kind.
    const fn row(self) -> KindRow {
        match self {
            DialogKind::Dialog => KindRow {
                role: Role::Dialog,
                scrim_closes: true,
                drag_closes: true,
                close_button: true,
            },
            DialogKind::Alert => KindRow {
                role: Role::AlertDialog,
                scrim_closes: false,
                drag_closes: false,
                close_button: false,
            },
        }
    }
}

/// Where the surface shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    /// Centred in the window's visible area, fading in.
    #[default]
    Center,
    /// Along a window edge, sliding in from it. `Left` and `Right` mean start and end: mirrored in right-to-left
    /// layout. A `Bottom` sheet rests at detents and drags between them.
    Sheet(Placement),
}

/// A height a bottom sheet rests at (UIKit's detent, gorhom's snap point, Flutter's snap size). Its height counts
/// the sheet's safe-area padding; it never exceeds the visible window (below the top safe area).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detent {
    /// A fraction of the visible window's height (gorhom's `"50%"`).
    Fraction(f32),
    /// A fixed height (gorhom's number, UIKit's `.custom`).
    Height(Pixels),
    /// The sheet's content height (gorhom's `enableDynamicSizing`, Flutter's unsized sheet).
    FitContent,
}

impl Detent {
    /// UIKit's `.medium()`: half the visible height.
    pub const MEDIUM: Detent = Detent::Fraction(0.5);
    /// UIKit's `.large()`: all of it.
    pub const LARGE: Detent = Detent::Fraction(1.);
}

/// What a bottom sheet does while the on-screen keyboard shows (gorhom's `keyboardBehavior`). In every mode the
/// sheet sits on the keyboard, never under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardBehavior {
    /// Stays at its detent, lifted above the keyboard.
    #[default]
    Interactive,
    /// Rises to its largest detent while the keyboard shows.
    Extend,
    /// Takes all the height above the keyboard while it shows.
    FillParent,
}

/// Why a dialog closed, as `on_close` hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CloseReason {
    /// Escape, the close button, or a control that dispatched [`Cancel`].
    Cancel,
    /// Enter, or a control that dispatched [`Confirm`].
    Confirm,
    /// A press on the scrim.
    ScrimPress,
    /// A bottom sheet dragged or flung down.
    Drag,
    /// The platform's back: Android's back button or predictive back swipe, iOS's edge swipe, the browser's back
    /// button, a Back key or mouse button.
    Back,
}

/// A dialog's or sheet's pieces, for [`Dialog::part`] and [`Dialog::part_state`] (docs/widgets-styling.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DialogPart {
    /// The dimming layer over the window.
    Scrim,
    /// The dialog or sheet box: fill, border, radius, shadow, padding, size. GPUI's [`Styled`](gpui::Styled) on the [`Dialog`]
    /// styles it too.
    Surface,
    /// A bottom sheet's grabber (its hit area; the bar is its child).
    Grabber,
    /// The fixed top: grabber, title row, description.
    Header,
    /// The title text.
    Title,
    /// The description text.
    Description,
    /// The close (×) button's box.
    CloseButton,
    /// The scrolling middle.
    Body,
    /// The fixed bottom row of controls.
    Footer,
}

/// The transitions a dialog or sheet runs; defaults from `theme.motion`. Change them with [`Dialog::motion`]. Reduce
/// motion still applies (parallax-motion's table).
#[derive(Clone)]
#[non_exhaustive]
pub struct DialogMotion {
    /// Appearing: a dialog's fade, a sheet's slide (`theme.motion.dialog`, else `open`).
    pub enter: Transition,
    /// Leaving (`theme.motion.dialog`, else `close`).
    pub exit: Transition,
    /// A bottom sheet settling at a detent after a drag, a snap or the keyboard (`theme.motion.sheet`).
    pub snap: Transition,
}

impl DialogMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            enter: motion.dialog.clone().unwrap_or_else(|| motion.open.clone()),
            exit: motion
                .dialog
                .clone()
                .unwrap_or_else(|| motion.close.clone()),
            snap: motion.sheet.clone(),
        }
    }

    /// Appearing.
    pub fn enter(mut self, transition: impl Into<Transition>) -> Self {
        self.enter = transition.into();
        self
    }

    /// Leaving.
    pub fn exit(mut self, transition: impl Into<Transition>) -> Self {
        self.exit = transition.into();
        self
    }

    /// Settling at a detent.
    pub fn snap(mut self, transition: impl Into<Transition>) -> Self {
        self.snap = transition.into();
        self
    }
}

type Decision = Rc<dyn Fn(&mut Window, &mut App) -> bool>;
type Closed = Rc<dyn Fn(CloseReason, &mut Window, &mut App)>;
type DetentChanged = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a dialog shows and how it answers, built by the closure given to [`Modals::open`] on every render.
pub struct Dialog {
    kind: DialogKind,
    presentation: Presentation,
    title: Option<SharedString>,
    description: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    close_on_escape: bool,
    /// `None` takes the kind's row.
    close_on_scrim_press: Option<bool>,
    drag_to_close: Option<bool>,
    close_button: Option<bool>,
    /// `None`: shown while the sheet drags.
    grabber: Option<bool>,
    /// `None` takes the theme's `size.dialogs`.
    width: Option<Pixels>,
    size: Option<DefiniteLength>,
    /// `None`: one `FitContent`, at most 9/16 of the visible height (or `size`).
    detents: Option<Vec<Detent>>,
    start_detent: usize,
    largest_undimmed_detent: Option<usize>,
    keyboard: KeyboardBehavior,
    detached: bool,
    children: Vec<Child>,
    footer: Vec<AnyElement>,
    header: Option<AnyElement>,
    close_icon: Option<AnyElement>,
    style: StyleRefinement,
    parts: StyleSheet<DialogPart>,
    motion: Option<Customize<DialogMotion>>,
    on_ok: Decision,
    on_cancel: Decision,
    on_close: Closed,
    on_detent_change: Option<DetentChanged>,
    tier: SurfaceTier,
}

impl Dialog {
    fn new() -> Self {
        Self {
            kind: DialogKind::Dialog,
            presentation: Presentation::Center,
            title: None,
            description: None,
            accessibility_id: None,
            close_on_escape: true,
            close_on_scrim_press: None,
            drag_to_close: None,
            close_button: None,
            grabber: None,
            width: None,
            size: None,
            detents: None,
            start_detent: 0,
            largest_undimmed_detent: None,
            keyboard: KeyboardBehavior::Interactive,
            detached: false,
            children: Vec::new(),
            footer: Vec::new(),
            header: None,
            close_icon: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            on_ok: Rc::new(|_, _| true),
            on_cancel: Rc::new(|_, _| true),
            on_close: Rc::new(|_, _, _| {}),
            on_detent_change: None,
            tier: SurfaceTier::Ground,
        }
    }

    /// The tier the dialog or sheet floats over (Ground by default); it paints the next one up, and controls inside
    /// take `tier.up()` (docs/widgets-surface.md).
    pub fn tier(mut self, tier: SurfaceTier) -> Self {
        self.tier = tier;
        self
    }

    /// Content built when the dialog renders, given the tier inside it (`tier.up()`): hand it to the controls.
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(SurfaceTier, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.children.push(Child::on_tier(content));
        self
    }

    /// An alert dialog: `Role::AlertDialog`; neither the scrim nor a drag closes it, and it has no close button
    /// (each can be turned back on). With no footer and no content of its own to press it gets an OK button, which
    /// answers like Enter (`CloseReason::Confirm`, through `on_ok`).
    pub fn alert(mut self) -> Self {
        self.kind = DialogKind::Alert;
        self
    }

    /// A sheet along `edge` of the window instead of a centred dialog.
    pub fn sheet(mut self, edge: Placement) -> Self {
        self.presentation = Presentation::Sheet(edge);
        self
    }

    /// The heading, and the dialog's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Text under the title, and the dialog's accessible description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the dialog's node; its close button gets this id
    /// with `-close` appended, a bottom sheet's grabber `-grabber`.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Whether Escape closes it (`true` by default).
    pub fn close_on_escape(mut self, value: bool) -> Self {
        self.close_on_escape = value;
        self
    }

    /// Whether a press on the scrim closes it (by default a dialog's does, an alert's does not).
    pub fn close_on_scrim_press(mut self, value: bool) -> Self {
        self.close_on_scrim_press = Some(value);
        self
    }

    /// Whether a bottom sheet drags closed below its smallest detent (gorhom's `enablePanDownToClose`; by default a
    /// dialog's does, an alert's does not).
    pub fn drag_to_close(mut self, value: bool) -> Self {
        self.drag_to_close = Some(value);
        self
    }

    /// Whether a bottom sheet shows its grabber (UIKit's `prefersGrabberVisible`, Material 3's drag handle). By
    /// default it does while the sheet drags (it closes by drag or has more than one detent).
    pub fn grabber(mut self, value: bool) -> Self {
        self.grabber = Some(value);
        self
    }

    /// Whether a close (×) button sits at the end of the title row (by default a dialog has one, an alert does
    /// not). It closes like Escape (`CloseReason::Cancel`, through `on_cancel`).
    pub fn close_button(mut self, value: bool) -> Self {
        self.close_button = Some(value);
        self
    }

    /// A centred dialog's width (the theme's `size.dialogs.width` by default), at most the visible window less
    /// `size.overlay_margin` on each side.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// A sheet's size across its edge: a side sheet's width (the theme's `size.dialogs.sheet_size` by default), a
    /// top or bottom sheet's height (by default its content's, at most 9/16 of the visible window, Flutter's rule).
    /// A fraction is of the visible window. For a bottom sheet it is its one detent.
    pub fn size(mut self, size: impl Into<DefiniteLength>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// A bottom sheet's detents, smallest first (UIKit's `detents`, gorhom's `snapPoints`). It rests at one, a
    /// drag or fling moves it to another, and below the smallest it closes if it drags closed.
    pub fn detents(mut self, detents: impl IntoIterator<Item = Detent>) -> Self {
        self.detents = Some(detents.into_iter().collect());
        self
    }

    /// The detent a bottom sheet opens at (gorhom's `index`; the smallest by default).
    pub fn start_detent(mut self, index: usize) -> Self {
        self.start_detent = index;
        self
    }

    /// Up to this detent the sheet is non-modal: no dimming, and the content behind takes input (UIKit's
    /// `largestUndimmedDetentIdentifier`). Above it the scrim fades in until the next detent (gorhom's backdrop
    /// `appearsOnIndex`).
    pub fn largest_undimmed_detent(mut self, index: usize) -> Self {
        self.largest_undimmed_detent = Some(index);
        self
    }

    /// What a bottom sheet does while the on-screen keyboard shows.
    pub fn keyboard_behavior(mut self, behavior: KeyboardBehavior) -> Self {
        self.keyboard = behavior;
        self
    }

    /// A floating bottom sheet: kept the overlay margin off the window's edges, rounded and bordered all round
    /// (gorhom's `detached`; UIKit's sheets float when not `prefersEdgeAttachedInCompactHeight`).
    pub fn detached(mut self, value: bool) -> Self {
        self.detached = value;
        self
    }

    /// Controls along the bottom, end-aligned (Cancel, OK); they wrap onto more rows when the window is narrow and
    /// stay at the visible bottom of a bottom sheet at any detent.
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(element.into_any_element());
        self
    }

    /// The app's own header content in place of the title text (the title still names the dialog for screen
    /// readers); the close button stays at its end.
    pub fn header(mut self, element: impl IntoElement) -> Self {
        self.header = Some(element.into_any_element());
        self
    }

    /// The close button's icon in place of the icon set's "x".
    pub fn close_icon(mut self, element: impl IntoElement) -> Self {
        self.close_icon = Some(element.into_any_element());
        self
    }

    /// Runs on Enter or [`Confirm`]; returning `false` keeps the dialog open.
    pub fn on_ok(mut self, handler: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_ok = Rc::new(handler);
        self
    }

    /// Runs on Escape, [`Cancel`], the close button, a scrim press, a drag down or back; returning `false` keeps
    /// the dialog open (Flutter's `PopScope(canPop: false)`).
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_cancel = Rc::new(handler);
        self
    }

    /// Runs once the dialog closes itself (not on [`Modals::close`]), with the reason.
    pub fn on_close(
        mut self,
        handler: impl Fn(CloseReason, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Rc::new(handler);
        self
    }

    /// Runs when a bottom sheet heads for another detent (gorhom's `onChange`), with its index; also once with the
    /// start detent.
    pub fn on_detent_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_detent_change = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    Dialog,
    DialogPart,
    parts,
    "Refines `part` while the dialog is in `state`: `Open` until it starts closing, `Pressed` while a bottom sheet is dragged.",
    DialogMotion,
    motion,
    "Changes the dialog's transitions, starting from the theme's.",
);

impl gpui::Styled for Dialog {
    /// The surface's style ([`DialogPart::Surface`]), over the theme's.
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements.into_iter().map(Child::Built));
    }
}

pub(crate) type Builder = Rc<dyn Fn(Dialog, &mut Window, &mut App) -> Dialog>;

/// Told when the app closes the layer with [`Modals::close`] or [`Modals::close_all`], which skip `on_close`.
pub(crate) type AppClosed = Rc<dyn Fn(&mut Window, &mut App)>;

/// One layer of the stack, for as long as it lives: what a widget that opened a sheet closes it by
/// ([`Modals::close_id`]), so it never closes a dialog opened over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DialogId(usize);

/// A layer's lifecycle. Closed is the layer gone from the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Opened; focus moves to its first control after its first frame.
    Opening,
    Open,
    /// Fading or sliding out; removed once its reveal reaches zero. It no longer answers: no decision, no
    /// `on_close`, no input.
    Closing,
}

/// A bottom sheet's drag in progress: where it began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    start_y: Pixels,
    start_reveal: f32,
}

/// What holds a bottom sheet: one value for the mouse and the finger, so a mouse drag cannot start while a finger is
/// on the sheet and a finger's drag always has where it began.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SheetDrag {
    /// The mouse drags it by its grabber or header (followed anywhere in the window).
    Mouse(Drag),
    /// A finger, as [`SheetTouch`] tracks it; `SheetTouch::Idle` is the sheet at rest.
    Touch(SheetTouch),
    /// The gesture that opened it holds it ([`Modals::open_held`]: the Scaffold's edge swipe opening its drawer).
    Opener,
}

impl SheetDrag {
    const IDLE: SheetDrag = SheetDrag::Touch(SheetTouch::Idle);

    /// Where the sheet's drag began, while the mouse or a finger moves the sheet.
    fn moving(self) -> Option<Drag> {
        match self {
            SheetDrag::Mouse(drag) | SheetDrag::Touch(SheetTouch::Dragging { drag, .. }) => {
                Some(drag)
            }
            // The opener moves `reveal` itself; it began closed.
            SheetDrag::Opener => Some(Drag {
                start_y: px(0.),
                start_reveal: 0.,
            }),
            SheetDrag::Touch(
                SheetTouch::Idle | SheetTouch::Pending { .. } | SheetTouch::Scrolling { .. },
            ) => None,
        }
    }
}

/// What a layer's last render resolved, read by its gesture listeners.
#[derive(Clone)]
struct Resolved {
    /// The surface's size along its sheet axis (a bottom sheet: its largest detent): what `reveal` 1 means.
    extent: Pixels,
    /// The detents' heights, ascending (other surfaces: `[extent]`).
    snaps: Vec<Pixels>,
    /// A drag below the smallest detent closes it.
    closable: bool,
    on_cancel: Decision,
    on_close: Closed,
    motion: DialogMotion,
}

/// Sizes measured at the last paint: the surface (a side or top sheet's extent) and, for `Detent::FitContent`, the
/// heights of its parts, which do not depend on the sheet's own height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Measured {
    surface: Size<Pixels>,
    header: Pixels,
    content: Pixels,
    footer: Pixels,
}

/// Records its (relative) parent's height with `set`, for the next frame's detents.
fn measure_height(measured: &Rc<Cell<Measured>>, set: fn(&mut Measured, Pixels)) -> AnyElement {
    let measured = measured.clone();
    measure(move |bounds, _, _| {
        let mut sizes = measured.get();
        set(&mut sizes, bounds.size.height);
        measured.replace(sizes) != sizes
    })
    .into_any_element()
}

/// One open (or closing) dialog or sheet.
struct Layer {
    /// Stable for the layer's life: keys its elements and its close requests.
    id: usize,
    focus: FocusHandle,
    previous_focus: Option<WeakFocusHandle>,
    build: Builder,
    stage: Stage,
    /// 0 (gone) to 1 (at `extent`): opacity, how far a sheet has slid in, a bottom sheet's height.
    reveal: Motion<f32>,
    /// Where `reveal` is heading at rest (`None` before the first render): moved when the detent or the geometry
    /// changes.
    target: Option<f32>,
    /// A bottom sheet's detent (`None` until the first render picks the start detent).
    detent: Option<usize>,
    /// The detent `on_detent_change` last heard.
    reported: Option<usize>,
    resolved: Rc<RefCell<Option<Resolved>>>,
    measured: Rc<Cell<Measured>>,
    /// A bottom sheet's mouse or finger (a finger between its drag and the body's scroll).
    drag: SheetDrag,
    /// The body's scroll, kept across renders.
    body: ScrollHandle,
    /// The widget that opened it, told when the app closes it ([`Modals::open_tracked`]).
    app_closed: Option<AppClosed>,
}

/// The window's stack of dialogs and sheets (a [`RootPlugin`], registered by [`crate::init`]). Open one with
/// [`Modals::open`]; the newest is on top and modal.
#[derive(Default)]
pub struct Modals {
    layers: Vec<Layer>,
    next_id: usize,
}

impl Modals {
    fn entity(window: &Window, cx: &App) -> Result<Entity<Self>, Error> {
        Root::read(window, cx)?
            .plugin::<Self>()
            .ok_or(Error::NoRoot)
    }

    /// Opens a dialog on top of the window's stack. `build` runs on every render, so the dialog follows app state.
    /// Focus moves into it (its first control after the first frame) and returns where it was when it closes.
    pub fn open(
        window: &mut Window,
        cx: &mut App,
        build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
    ) -> Result<(), Error> {
        Self::push(window, cx, Rc::new(build), SheetDrag::IDLE, None).map(|_| ())
    }

    /// Opens a widget's own dialog (an adaptive overlay's sheet): the widget closes it by the returned id, and
    /// `app_closed` tells it when the app closes it instead, so it never thinks a gone sheet is still up.
    pub(crate) fn open_tracked(
        window: &mut Window,
        cx: &mut App,
        build: Builder,
        app_closed: AppClosed,
    ) -> Result<DialogId, Error> {
        Self::push(window, cx, build, SheetDrag::IDLE, Some(app_closed))
    }

    /// Opens a side sheet held closed by the gesture opening it (the Scaffold's edge swipe): it follows
    /// [`Modals::hold_to`] until [`Modals::hold_release`] opens or closes it.
    pub(crate) fn open_held(
        window: &mut Window,
        cx: &mut App,
        build: Builder,
    ) -> Result<(), Error> {
        Self::push(window, cx, build, SheetDrag::Opener, None).map(|_| ())
    }

    /// Moves the held sheet ([`Modals::open_held`]) to `travel` along its opening direction, at `now`
    /// (Flutter `DrawerController._move`: `value += delta / _width`).
    pub(crate) fn hold_to(
        window: &Window,
        cx: &mut App,
        travel: Pixels,
        now: Instant,
    ) -> Result<(), Error> {
        Self::entity(window, cx)?.update(cx, |modals, cx| {
            let Some(layer) = modals.layers.last_mut() else {
                return;
            };
            let extent = layer
                .resolved
                .borrow()
                .as_ref()
                .map(|resolved| resolved.extent);
            if layer.drag != SheetDrag::Opener || layer.stage == Stage::Closing {
                return;
            }
            // Before its first frame the sheet's width is unknown: it stays closed until then.
            let reveal = match extent {
                Some(extent) if extent > px(0.) => (travel / extent).clamp(0., 1.),
                Some(_) | None => 0.,
            };
            layer.reveal.track(reveal, now);
            cx.notify();
        });
        Ok(())
    }

    /// Lets the held sheet go at `now`: Flutter `DrawerController._settle`. A fling faster than `min_fling_velocity`
    /// (px/s) opens or closes it by its direction; slower, it opens if at least half shows, else closes.
    pub(crate) fn hold_release(
        window: &mut Window,
        cx: &mut App,
        min_fling_velocity: f32,
        now: Instant,
    ) -> Result<(), Error> {
        Self::entity(window, cx)?.update(cx, |modals, cx| {
            let Some(layer) = modals.layers.last_mut() else {
                return;
            };
            if layer.drag != SheetDrag::Opener {
                return;
            }
            layer.drag = SheetDrag::IDLE;
            let id = layer.id;
            let resolved = layer.resolved.borrow().clone();
            let (extent, enter) = match resolved {
                Some(resolved) => (resolved.extent, resolved.motion.enter),
                None => (px(0.), DialogMotion::from_theme(&cx.theme().motion).enter),
            };
            // Measure the velocity heading open; closing below retargets with it.
            layer.reveal.release(Release::To(1., enter), now);
            let velocity = layer.reveal.velocity() * f32::from(extent);
            let opens = match velocity.abs() >= min_fling_velocity {
                true => velocity > 0.,
                false => layer.reveal.value() >= 0.5,
            };
            match opens {
                // At rest open: the render keeps heading there.
                true => layer.target = Some(1.),
                false => modals.close_layer(id, window, cx),
            }
            cx.notify();
        });
        Ok(())
    }

    fn push(
        window: &mut Window,
        cx: &mut App,
        build: Builder,
        drag: SheetDrag,
        app_closed: Option<AppClosed>,
    ) -> Result<DialogId, Error> {
        let modals = Self::entity(window, cx)?;
        let previous_focus = window.focused(cx).map(|handle| handle.downgrade());
        let reduce_motion = cx.theme().motion.reduce_motion;
        Ok(modals.update(cx, |modals, cx| {
            let id = modals.next_id;
            let focus = cx.focus_handle().tab_stop(false);
            focus.focus(window, cx);
            modals.layers.push(Layer {
                id,
                focus,
                previous_focus,
                build,
                stage: Stage::Opening,
                reveal: Motion::new(0.).with_reduce_motion(reduce_motion),
                target: None,
                detent: None,
                reported: None,
                resolved: Rc::default(),
                measured: Rc::default(),
                drag,
                body: ScrollHandle::new(),
                app_closed,
            });
            modals.next_id += 1;
            cx.notify();
            DialogId(id)
        }))
    }

    /// Closes the newest open dialog, without asking its `on_cancel` or telling its `on_close` (the app closed it).
    /// A widget's own sheet (`Modals::open_tracked`) still hears of it, so the widget closes with it.
    pub fn close(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let modals = Self::entity(window, cx)?;
        let told = modals.update(cx, |modals, cx| {
            let (id, told) = modals
                .top()
                .map(|layer| (layer.id, layer.app_closed.clone()))?;
            modals.close_layer(id, window, cx);
            told
        });
        // Deferred: the app may close it from inside the widget's own update, which the widget's answer updates again.
        if let Some(told) = told {
            window.defer(cx, move |window, cx| told(window, cx));
        }
        Ok(())
    }

    /// Closes every open dialog, newest first, without asking or telling them (component's `close_all_dialogs`).
    /// Focus goes back to where it was before the oldest opened. Widgets' own sheets still hear of it, as in
    /// [`Modals::close`].
    pub fn close_all(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let modals = Self::entity(window, cx)?;
        let told: Vec<AppClosed> = modals.update(cx, |modals, cx| {
            let mut told = Vec::new();
            // Newest first: each hands focus to the one below, the oldest to what had it before.
            while let Some((id, app_closed)) = modals
                .top()
                .map(|layer| (layer.id, layer.app_closed.clone()))
            {
                told.extend(app_closed);
                modals.close_layer(id, window, cx);
            }
            told
        });
        for told in told {
            window.defer(cx, move |window, cx| told(window, cx));
        }
        Ok(())
    }

    /// Closes the widget's own dialog `id` ([`Modals::open_tracked`]) wherever it is in the stack, without telling
    /// anyone (the widget is closing it). Nothing when it is gone or already closing.
    pub(crate) fn close_id(id: DialogId, window: &mut Window, cx: &mut App) -> Result<(), Error> {
        Self::entity(window, cx)?.update(cx, |modals, cx| modals.close_layer(id.0, window, cx));
        Ok(())
    }

    /// Moves the newest open bottom sheet to detent `index` (gorhom's `snapToIndex`; clamped to its detents),
    /// by its `DialogMotion::snap`.
    pub fn snap_to(window: &mut Window, cx: &mut App, index: usize) -> Result<(), Error> {
        let modals = Self::entity(window, cx)?;
        modals.update(cx, |modals, cx| {
            if let Some(id) = modals.top().map(|layer| layer.id) {
                modals.snap_layer(id, index, cx);
            }
        });
        Ok(())
    }

    /// The newest open bottom sheet's detent.
    pub fn detent(&self) -> Option<usize> {
        self.top().and_then(|layer| layer.detent)
    }

    /// How many dialogs are open (closing ones not counted).
    pub fn open_count(&self) -> usize {
        self.layers
            .iter()
            .filter(|layer| layer.stage != Stage::Closing)
            .count()
    }

    fn top(&self) -> Option<&Layer> {
        self.layers
            .iter()
            .rev()
            .find(|layer| layer.stage != Stage::Closing)
    }

    fn layer_mut(&mut self, id: usize) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    fn snap_layer(&mut self, id: usize, index: usize, cx: &mut Context<Self>) {
        if let Some(layer) = self.layer_mut(id)
            && layer.stage != Stage::Closing
            && layer.drag.moving().is_none()
        {
            let count = layer
                .resolved
                .borrow()
                .as_ref()
                .map_or(1, |resolved| resolved.snaps.len());
            layer.detent = Some(index.min(count.saturating_sub(1)));
            cx.notify();
        }
    }

    /// Starts the layer's exit and gives focus back. The dialog's `on_close` runs after, from the caller.
    fn close_layer(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let theme_exit = DialogMotion::from_theme(&cx.theme().motion).exit;
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let close = layer
            .resolved
            .borrow()
            .as_ref()
            .map_or(theme_exit, |resolved| resolved.motion.exit.clone());
        if layer.stage == Stage::Closing {
            return;
        }
        layer.stage = Stage::Closing;
        layer.drag = SheetDrag::IDLE;
        layer.reveal.to(0., close);
        let had_focus = layer.focus.contains_focused(window, cx) || window.focused(cx).is_none();
        let previous = layer
            .previous_focus
            .as_ref()
            .and_then(WeakFocusHandle::upgrade);
        if had_focus {
            match previous {
                Some(previous) => previous.focus(window, cx),
                None => window.blur(cx),
            }
        }
        cx.notify();
    }

    /// Asks the dialog's decision, then closes it and tells `on_close`. A layer already closing does not answer
    /// (gpui-kit's `!closing`): a second Enter or click during its exit runs neither `on_ok` nor `on_close` again.
    fn request_close(
        modals: &WeakEntity<Self>,
        id: usize,
        reason: CloseReason,
        decide: &Decision,
        closed: &Closed,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let answers = modals
            .read_with(cx, |modals, _| {
                modals
                    .layers
                    .iter()
                    .any(|layer| layer.id == id && layer.stage != Stage::Closing)
            })
            .unwrap_or(false);
        if !answers || !decide(window, cx) {
            return false;
        }
        _ = modals.update(cx, |modals, cx| modals.close_layer(id, window, cx));
        closed(reason, window, cx);
        true
    }

    /// Moves focus from a new dialog's container to its first control, after its first frame (component's
    /// `schedule_initial_focus`). A control the app focused meanwhile keeps focus.
    fn focus_first_control(container: FocusHandle, window: &mut Window, cx: &mut App) {
        window.defer(cx, move |window, cx| {
            if !container.is_focused(window) {
                return;
            }
            let mut visited = Vec::new();
            window.focus_next(cx);
            while !container.contains_focused(window, cx) {
                let focused = window.focused(cx);
                if visited.contains(&focused) {
                    container.focus(window, cx);
                    break;
                }
                visited.push(focused);
                window.focus_next(cx);
            }
        });
    }

    /// The mouse begins dragging the sheet at `y` (not while a finger is on it).
    fn mouse_drag_start(&mut self, id: usize, y: Pixels) {
        if let Some(layer) = self.layer_mut(id)
            && layer.stage != Stage::Closing
            && layer.drag == SheetDrag::IDLE
        {
            layer.drag = SheetDrag::Mouse(Drag {
                start_y: y,
                start_reveal: layer.reveal.value(),
            });
        }
    }

    fn drag_move(&mut self, id: usize, y: Pixels, now: Instant, cx: &mut Context<Self>) {
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let extent = layer
            .resolved
            .borrow()
            .as_ref()
            .map_or(px(0.), |resolved| resolved.extent);
        let Some(drag) = layer.drag.moving() else {
            return;
        };
        if extent <= px(0.) {
            return;
        }
        // Flutter's `_handleDragUpdate`: value -= primaryDelta / childHeight.
        let progress = drag.start_reveal - (y - drag.start_y) / extent;
        layer.reveal.track(progress.clamp(0., 1.), now);
        cx.notify();
    }

    /// Ends a drag (the mouse's, or a finger's whose [`SheetTouch`] already moved on): [`sheet_settle`] picks a
    /// detent, or closing, which goes through the dialog's `on_cancel` like Escape (vetoed, the sheet returns to its
    /// detent).
    fn drag_end(modals: &Entity<Self>, id: usize, now: Instant, window: &mut Window, cx: &mut App) {
        let settle = modals.update(cx, |modals, cx| {
            let layer = modals.layer_mut(id)?;
            if let SheetDrag::Mouse(_) = layer.drag {
                layer.drag = SheetDrag::IDLE;
            }
            let resolved = layer.resolved.borrow().clone()?;
            let snap = resolved.motion.snap.clone();
            let extent = resolved.extent.max(px(1.));
            // Measure the release velocity, heading back to the detent; another one below retargets with it.
            let detent = layer.detent.unwrap_or(0).min(resolved.snaps.len() - 1);
            let back = resolved.snaps[detent] / extent;
            layer.reveal.release(Release::To(back, snap.clone()), now);
            let velocity_down = -layer.reveal.velocity() * f32::from(extent);
            let settle = sheet_settle(
                extent * layer.reveal.value(),
                velocity_down,
                &resolved.snaps,
                resolved.closable,
            );
            if let SheetSettle::Detent(index) = settle {
                layer.detent = Some(index);
                let target = resolved.snaps[index] / extent;
                layer.target = Some(target);
                layer.reveal.to(target, snap);
            }
            cx.notify();
            Some((settle, resolved))
        });
        if let Some((SheetSettle::Close, resolved)) = settle {
            Self::request_close(
                &modals.downgrade(),
                id,
                CloseReason::Drag,
                &resolved.on_cancel,
                &resolved.on_close,
                window,
                cx,
            );
        }
    }
}

/// Where a released bottom sheet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetSettle {
    Close,
    Detent(usize),
}

/// Flutter `BottomSheet`'s `_kMinFlingVelocity`: logical pixels per second.
#[allow(non_upper_case_globals)]
const _kMinFlingVelocity: f32 = 700.;
/// Flutter `BottomSheet`'s `_kCloseProgressThreshold`.
#[allow(non_upper_case_globals)]
const _kCloseProgressThreshold: f32 = 0.5;
/// Flutter `BottomSheet`'s `_defaultScrollControlDisabledMaxHeightRatio`: an unsized top or bottom sheet's tallest,
/// as a fraction of the visible window.
#[allow(non_upper_case_globals)]
const _defaultScrollControlDisabledMaxHeightRatio: f32 = 9. / 16.;
/// `Tolerance.defaultTolerance.velocity` at one logical pixel (`1 / (0.050 * devicePixelRatio)`): slower than this
/// a released `DraggableScrollableSheet` snaps to the nearest size, faster in the fling's direction.
const SNAP_TOLERANCE_VELOCITY: f32 = 1. / 0.050;

/// Flutter `_SnappingSimulation._getSnapSize`: the snap size after `position`, or the one before if closer (at rest)
/// or flung toward (`initial_velocity` negative: shrinking). Returns its index.
#[allow(non_snake_case)]
fn _getSnapSize(position: Pixels, initial_velocity: f32, pixel_snap_sizes: &[Pixels]) -> usize {
    let Some(index_of_next_size) = pixel_snap_sizes.iter().position(|size| *size >= position)
    else {
        return pixel_snap_sizes.len().saturating_sub(1);
    };
    if index_of_next_size == 0 {
        return 0;
    }
    let next_size = pixel_snap_sizes[index_of_next_size];
    let previous_size = pixel_snap_sizes[index_of_next_size - 1];
    if initial_velocity.abs() <= SNAP_TOLERANCE_VELOCITY {
        // If velocity is zero, snap to the nearest snap size with the minimum velocity.
        if position - previous_size < next_size - position {
            return index_of_next_size - 1;
        }
        return index_of_next_size;
    }
    // Snap forward or backward depending on current velocity.
    if initial_velocity < 0. {
        index_of_next_size - 1
    } else {
        index_of_next_size
    }
}

/// A released bottom sheet at `position` (its height) moving down at `velocity_down`: between detents
/// `DraggableScrollableSheet`'s snap; at or below the smallest, `BottomSheet._handleDragEnd`'s close rule on the part
/// of it shown, if it drags closed (a downward fling faster than `_kMinFlingVelocity` closes; otherwise a sheet shown
/// less than `_kCloseProgressThreshold` closes and the rest springs back open).
pub(crate) fn sheet_settle(
    position: Pixels,
    velocity_down: f32,
    snaps: &[Pixels],
    closable: bool,
) -> SheetSettle {
    let smallest = snaps.first().copied().unwrap_or(position);
    if position <= smallest {
        let progress = if smallest > px(0.) {
            position / smallest
        } else {
            1.
        };
        let closes = velocity_down > _kMinFlingVelocity || progress < _kCloseProgressThreshold;
        return if closable && closes {
            SheetSettle::Close
        } else {
            SheetSettle::Detent(0)
        };
    }
    SheetSettle::Detent(_getSnapSize(position, -velocity_down, snaps))
}

/// A finger on a bottom sheet: Flutter's vertical drag on the whole sheet, handing off with the body's scroll as
/// `DraggableScrollableSheet` does. `at` is where the finger is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SheetTouch {
    Idle,
    /// Down on the sheet, within the touch slop.
    Pending {
        touch: TouchId,
        start: Point<Pixels>,
        /// When it went down: the drag's velocity counts from there, as Flutter's tracker does.
        since: Instant,
        at: Point<Pixels>,
        in_body: bool,
    },
    /// The sheet follows the finger; `drag` is where its drag began.
    Dragging {
        touch: TouchId,
        at: Point<Pixels>,
        in_body: bool,
        drag: Drag,
    },
    /// The body's scroll has the finger; at the scroll's top a move down hands it back to the sheet.
    Scrolling {
        touch: TouchId,
        at: Point<Pixels>,
    },
}

/// The body's touch pan reaches the sheet as scroll events, which carry no touch id: this one stands for it.
const BODY_PAN: TouchId = TouchId(u64::MAX);

/// What happened to a finger, with what the sheet needs to decide.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SheetInput {
    /// `on_sheet`: the touch began on the sheet and is the sheet's (a control inside keeps its own).
    Down {
        touch: TouchId,
        at: Point<Pixels>,
        now: Instant,
        on_sheet: bool,
        in_body: bool,
    },
    Move {
        touch: TouchId,
        at: Point<Pixels>,
        now: Instant,
        slop: Pixels,
        /// The body is scrolled to its top (or does not scroll).
        body_at_top: bool,
        /// The sheet is at its largest detent.
        sheet_full: bool,
        /// How much of the sheet shows now (0 to 1): where a drag that starts here begins.
        reveal: f32,
    },
    Up {
        touch: TouchId,
    },
}

/// What the sheet does about it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SheetAction {
    None,
    /// Begin dragging at `from` at `since` (where and when the finger went down: the slop is not lost) and follow
    /// to `to`; `pin_body` holds the body's scroll at its top while the sheet moves.
    Start {
        from: Pixels,
        since: Instant,
        to: Pixels,
        pin_body: bool,
    },
    Follow {
        to: Pixels,
        pin_body: bool,
    },
    /// Release the sheet: it settles by [`sheet_settle`].
    End,
}

impl SheetTouch {
    fn touch(self) -> Option<TouchId> {
        self.finger().map(|(touch, _)| touch)
    }

    /// The tracked finger and where it is.
    fn finger(self) -> Option<(TouchId, Point<Pixels>)> {
        match self {
            SheetTouch::Idle => None,
            SheetTouch::Pending { touch, at, .. }
            | SheetTouch::Dragging { touch, at, .. }
            | SheetTouch::Scrolling { touch, at } => Some((touch, at)),
        }
    }

    /// State × input → next state and action. Another finger while one is tracked is ignored. The body's drag
    /// grows the sheet to its largest detent before it scrolls (UIKit's `prefersScrollingExpandsWhenScrolledToEdge`),
    /// and at the scroll's top a drag down moves the sheet.
    fn next(self, input: SheetInput) -> (SheetTouch, SheetAction) {
        use SheetAction as A;
        use SheetTouch as S;
        let same = |touch| self.touch() == Some(touch);
        match (self, input) {
            (
                S::Idle,
                SheetInput::Down {
                    touch,
                    at,
                    now,
                    on_sheet: true,
                    in_body,
                },
            ) => (
                S::Pending {
                    touch,
                    start: at,
                    since: now,
                    at,
                    in_body,
                },
                A::None,
            ),
            (
                S::Idle,
                SheetInput::Down {
                    on_sheet: false, ..
                },
            ) => (S::Idle, A::None),
            (S::Idle, SheetInput::Move { .. } | SheetInput::Up { .. }) => (S::Idle, A::None),
            (
                S::Pending {
                    touch: pending,
                    start,
                    since,
                    in_body,
                    ..
                },
                SheetInput::Move {
                    touch,
                    at,
                    slop,
                    body_at_top,
                    sheet_full,
                    reveal,
                    ..
                },
            ) if same(touch) => {
                let moved = at - start;
                let sheet_moves = !in_body
                    || (body_at_top && moved.y > px(0.))
                    || (!sheet_full && moved.y < px(0.));
                if moved.x.abs().max(moved.y.abs()) <= slop {
                    (
                        S::Pending {
                            touch: pending,
                            start,
                            since,
                            at,
                            in_body,
                        },
                        A::None,
                    )
                } else if moved.y.abs() < moved.x.abs() {
                    // A sideways drag is not the sheet's.
                    (S::Idle, A::None)
                } else if sheet_moves {
                    let drag = Drag {
                        start_y: start.y,
                        start_reveal: reveal,
                    };
                    (
                        S::Dragging {
                            touch,
                            at,
                            in_body,
                            drag,
                        },
                        A::Start {
                            from: start.y,
                            since,
                            to: at.y,
                            pin_body: in_body,
                        },
                    )
                } else {
                    (S::Scrolling { touch, at }, A::None)
                }
            }
            (
                S::Dragging {
                    at: last,
                    in_body,
                    drag,
                    ..
                },
                SheetInput::Move {
                    touch,
                    at,
                    sheet_full,
                    ..
                },
            ) if same(touch) => {
                if in_body && sheet_full && at.y < last.y {
                    // All the way up and still going: the body scrolls from here.
                    (S::Scrolling { touch, at }, A::End)
                } else {
                    (
                        S::Dragging {
                            touch,
                            at,
                            in_body,
                            drag,
                        },
                        A::Follow {
                            to: at.y,
                            pin_body: in_body,
                        },
                    )
                }
            }
            (
                S::Scrolling { at: last, .. },
                SheetInput::Move {
                    touch,
                    at,
                    now,
                    body_at_top,
                    reveal,
                    ..
                },
            ) if same(touch) => {
                if body_at_top && at.y > last.y {
                    (
                        S::Dragging {
                            touch,
                            at,
                            in_body: true,
                            drag: Drag {
                                start_y: last.y,
                                start_reveal: reveal,
                            },
                        },
                        A::Start {
                            from: last.y,
                            since: now,
                            to: at.y,
                            pin_body: true,
                        },
                    )
                } else {
                    (S::Scrolling { touch, at }, A::None)
                }
            }
            (S::Dragging { .. }, SheetInput::Up { touch }) if same(touch) => (S::Idle, A::End),
            (S::Pending { .. } | S::Scrolling { .. }, SheetInput::Up { touch }) if same(touch) => {
                (S::Idle, A::None)
            }
            // Another finger, or a down while one is tracked.
            (
                S::Pending { .. } | S::Dragging { .. } | S::Scrolling { .. },
                SheetInput::Down { .. } | SheetInput::Move { .. } | SheetInput::Up { .. },
            ) => (self, A::None),
        }
    }
}

/// Where a layer's host sits, as insets from the window's edges, and the padding its surface adds on its own edge.
/// `visible` is the window less what the system covers (`Window::fully_visible_bounds`: safe area, on-screen
/// keyboard, the browser's visual viewport). A dialog stays inside it, so it centres in the space above the keyboard
/// (gpui-kit's `window_safe_insets`). A sheet reaches back under the safe area on its own edge and pads its content
/// by it, as a Flutter sheet fills to the screen edge around a `SafeArea`; something covering more than the safe area
/// there (the keyboard) lifts the sheet above it instead.
fn host_insets(
    viewport: Size<Pixels>,
    visible: Bounds<Pixels>,
    safe_area: Edges<Pixels>,
    edge: Option<Placement>,
) -> (Edges<Pixels>, Edges<Pixels>) {
    let mut host = Edges {
        top: visible.top(),
        right: viewport.width - visible.right(),
        bottom: viewport.height - visible.bottom(),
        left: visible.left(),
    };
    let mut pad = Edges::default();
    if let Some(edge) = edge {
        let covered = *edge_of(&mut host, edge);
        if covered <= *edge_of(&mut safe_area.clone(), edge) {
            *edge_of(&mut host, edge) = px(0.);
            *edge_of(&mut pad, edge) = covered;
        }
    }
    (host, pad)
}

/// The side of `edges` along `edge`.
fn edge_of(edges: &mut Edges<Pixels>, edge: Placement) -> &mut Pixels {
    match edge {
        Placement::Top => &mut edges.top,
        Placement::Bottom => &mut edges.bottom,
        Placement::Left => &mut edges.left,
        Placement::Right => &mut edges.right,
    }
}

/// A bottom sheet's detent heights, ascending, in a host `max` tall. `natural` is its content's height. With no
/// detents given it has one: its content, at most 9/16 of `max` (or `size`). While the keyboard shows,
/// `FillParent` takes all of `max`.
fn detent_heights(
    detents: Option<&[Detent]>,
    size: Option<Pixels>,
    natural: Pixels,
    max: Pixels,
    keyboard_fills: bool,
) -> Vec<Pixels> {
    if keyboard_fills {
        return vec![max];
    }
    let default = [size.map_or(Detent::FitContent, Detent::Height)];
    let detents = detents.filter(|detents| !detents.is_empty());
    let cap = match (detents, size) {
        (None, None) => max * _defaultScrollControlDisabledMaxHeightRatio,
        (Some(_) | None, _) => max,
    };
    let detents = detents.unwrap_or(&default);
    let mut heights: Vec<Pixels> = detents
        .iter()
        .map(|detent| {
            let height = match *detent {
                Detent::Fraction(fraction) => max * fraction,
                Detent::Height(height) => height,
                Detent::FitContent => natural,
            };
            // A NaN detent would sort last and become the sheet's extent, then panic a later clamp.
            if f32::from(height).is_finite() {
                height.clamp(px(0.), cap)
            } else {
                px(0.)
            }
        })
        .collect();
    heights.sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
    heights
}

/// How a dialog's host lays out its surface.
type HostLayout = fn(gpui::Div) -> gpui::Div;
/// A sheet's border and corner radius on its inner edge.
type InnerEdge = fn(gpui::Stateful<gpui::Div>, Pixels, Pixels) -> gpui::Stateful<gpui::Div>;
/// A sheet's corners on the window's edge, given the window's corner radii.
type OuterEdge = fn(gpui::Stateful<gpui::Div>, Corners<Pixels>) -> gpui::Stateful<gpui::Div>;

/// One sheet edge's row.
struct SheetRow {
    /// How the host lays out the surface.
    layout: HostLayout,
    /// How far the closed surface sits from its place, as a fraction of its extent (x, y).
    slide: (f32, f32),
    /// Border and rounded corners only on the edge facing the content (component's sheet.rs).
    inner: InnerEdge,
    /// The corners on the window's edge, rounded as the window's frame is (square unless client-decorated).
    outer: OuterEdge,
}

/// Edge → its row. Extend with a row per edge.
fn sheet_row(edge: Placement) -> SheetRow {
    match edge {
        Placement::Bottom => SheetRow {
            layout: |host| host.flex_col().justify_end().items_center(),
            slide: (0., 1.),
            inner: |surface, border, radius| surface.border_t(border).rounded_t(radius),
            outer: |surface, c| surface.rounded_bl(c.bottom_left).rounded_br(c.bottom_right),
        },
        Placement::Top => SheetRow {
            layout: |host| host.flex_col().justify_start().items_center(),
            slide: (0., -1.),
            inner: |surface, border, radius| surface.border_b(border).rounded_b(radius),
            outer: |surface, c| surface.rounded_tl(c.top_left).rounded_tr(c.top_right),
        },
        Placement::Left => SheetRow {
            layout: |host| host.flex_row().justify_start(),
            slide: (-1., 0.),
            inner: |surface, border, radius| surface.border_r(border).rounded_r(radius),
            outer: |surface, c| surface.rounded_tl(c.top_left).rounded_bl(c.bottom_left),
        },
        Placement::Right => SheetRow {
            layout: |host| host.flex_row().justify_end(),
            slide: (1., 0.),
            inner: |surface, border, radius| surface.border_l(border).rounded_l(radius),
            outer: |surface, c| surface.rounded_tr(c.top_right).rounded_br(c.bottom_right),
        },
    }
}

/// How dimmed the scrim is (0–1) for a bottom sheet `height` tall: none up to the largest undimmed detent, then
/// fading in until the next one (gorhom's backdrop `appearsOnIndex`), full without an undimmed detent.
fn dim(height: Pixels, snaps: &[Pixels], largest_undimmed: Option<usize>) -> f32 {
    let Some(undimmed) = largest_undimmed.and_then(|index| snaps.get(index)) else {
        return 1.;
    };
    let Some(next) = snaps.iter().find(|snap| *snap > undimmed) else {
        return 0.;
    };
    ((height - *undimmed) / (*next - *undimmed)).clamp(0., 1.)
}

impl RootPlugin for Modals {
    fn has_open_layers(&self, _: &App) -> bool {
        !self.layers.is_empty()
    }
}

/// The window's areas for this frame, inside its frame: a client-decorated window's transparent shadow room is not
/// the app's to dim or cover (the Scaffold's window_frame.rs).
#[derive(Clone, Copy)]
struct Area {
    /// Where the frame starts in the window; every other field is relative to it.
    origin: Point<Pixels>,
    viewport: Size<Pixels>,
    visible: Bounds<Pixels>,
    safe_area: Edges<Pixels>,
    /// The frame's corner radii, which the scrim follows.
    corners: Corners<Pixels>,
}

/// A layer's geometry for this frame.
struct Geometry {
    edge: Option<Placement>,
    host: Edges<Pixels>,
    pad: Edges<Pixels>,
    host_size: Size<Pixels>,
    /// A bottom sheet: its detent heights and the one it rests at (the keyboard may override it).
    snaps: Vec<Pixels>,
    resting: usize,
}

impl Geometry {
    fn resolve(dialog: &Dialog, layer: &Layer, area: Area, window: &Window, cx: &App) -> Geometry {
        let edge = match dialog.presentation {
            Presentation::Center => None,
            // Start and end swap in right-to-left layout (component's `physical_placement`).
            Presentation::Sheet(edge) => Some(LayoutDirection::global(cx).mirror(edge)),
        };
        let (host, pad) = host_insets(area.viewport, area.visible, area.safe_area, edge);
        let host_size = Size {
            width: area.viewport.width - host.left - host.right,
            height: area.viewport.height - host.top - host.bottom,
        };
        let measured = layer.measured.get();
        let keyboard = area.viewport.height - area.visible.bottom() > area.safe_area.bottom;
        let detent = layer.detent.unwrap_or(dialog.start_detent);
        let (snaps, resting) = match edge {
            Some(Placement::Bottom) => {
                // Padding, header, gap, content, then the footer and its gap if there is one.
                let size_tokens = cx.theme().size;
                let gap = size_tokens.control(ControlSize::Medium).gap;
                let bottom_pad = if dialog.detached { px(0.) } else { pad.bottom };
                let footer = if dialog.footer.is_empty() {
                    px(0.)
                } else {
                    measured.footer + gap
                };
                let natural = size_tokens.overlay_padding * 2.
                    + pad.top
                    + bottom_pad
                    + measured.header
                    + gap
                    + measured.content
                    + footer;
                let size = dialog
                    .size
                    .map(|size| size.to_pixels(host_size.height.into(), window.rem_size()));
                let fills = keyboard && dialog.keyboard == KeyboardBehavior::FillParent;
                let snaps = detent_heights(
                    dialog.detents.as_deref(),
                    size,
                    natural,
                    host_size.height,
                    fills,
                );
                let last = snaps.len() - 1;
                let resting = match (keyboard, dialog.keyboard) {
                    (true, KeyboardBehavior::Extend) => last,
                    (true, KeyboardBehavior::FillParent) => 0,
                    (true, KeyboardBehavior::Interactive) | (false, _) => detent.min(last),
                };
                (snaps, resting)
            }
            Some(Placement::Top) => (vec![measured.surface.height], 0),
            Some(Placement::Left | Placement::Right) => (vec![measured.surface.width], 0),
            None => (vec![px(1.)], 0),
        };
        Geometry {
            edge,
            host,
            pad,
            host_size,
            snaps,
            resting,
        }
    }

    fn extent(&self) -> Pixels {
        self.snaps.last().copied().unwrap_or_default()
    }
}

impl Render for Modals {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.top().map(|layer| layer.id);
        let entity = cx.entity();
        let viewport = window.viewport_size();
        let frame = frame_insets(
            window.window_decorations(),
            window.client_inset().unwrap_or(px(0.)),
        );
        let origin = point(frame.left, frame.top);
        let inner = Bounds::new(
            origin,
            Size {
                width: viewport.width - frame.left - frame.right,
                height: viewport.height - frame.top - frame.bottom,
            },
        );
        let visible = window.fully_visible_bounds().intersect(&inner);
        let area = Area {
            origin,
            viewport: inner.size,
            visible: Bounds::new(visible.origin - origin, visible.size),
            safe_area: window.insets().safe_area,
            corners: window_corner_radii(window, cx),
        };
        let mut rendered = Vec::with_capacity(self.layers.len());
        for (index, layer) in self.layers.iter_mut().enumerate() {
            if layer.stage == Stage::Opening {
                layer.stage = Stage::Open;
                Self::focus_first_control(layer.focus.clone(), window, cx);
            }
            let mut dialog = (layer.build)(Dialog::new(), window, cx);
            let inner = dialog.tier.up();
            let children: Vec<AnyElement> = std::mem::take(&mut dialog.children)
                .into_iter()
                .map(|child| child.build(inner, window, cx))
                .collect();
            let theme_motion = DialogMotion::from_theme(&cx.theme().motion);
            let motion = match dialog.motion.take() {
                Some(customize) => customize(theme_motion),
                None => theme_motion,
            };
            let geometry = Geometry::resolve(&dialog, layer, area, window, cx);
            let extent = geometry.extent();
            let closing = layer.stage == Stage::Closing;
            // Head for the resting detent whenever it or the geometry moves (a snap, the keyboard, content that
            // grew), unless a finger holds the sheet or it is leaving.
            if !closing && layer.drag.moving().is_none() {
                let target = if extent > px(0.) {
                    geometry.snaps[geometry.resting] / extent
                } else {
                    1.
                };
                let first = layer.target.is_none();
                if layer
                    .target
                    .is_none_or(|current| (current - target).abs() > 1e-4)
                {
                    layer.target = Some(target);
                    layer.reveal.to(
                        target,
                        if first { &motion.enter } else { &motion.snap }.clone(),
                    );
                }
                if layer.detent.is_none() {
                    layer.detent = Some(geometry.resting);
                }
            }
            if geometry.edge == Some(Placement::Bottom)
                && layer.reported != layer.detent
                && let (Some(detent), Some(changed)) =
                    (layer.detent, dialog.on_detent_change.clone())
            {
                layer.reported = Some(detent);
                window.defer(cx, move |window, cx| changed(detent, window, cx));
            }
            let row = dialog.kind.row();
            let closable = dialog.drag_to_close.unwrap_or(row.drag_closes);
            let previous_extent = layer.resolved.borrow().as_ref().map(|r| r.extent);
            if previous_extent != Some(extent) {
                // A measured size moved the geometry: lay out again with it.
                window.request_animation_frame();
            }
            *layer.resolved.borrow_mut() = Some(Resolved {
                extent,
                snaps: geometry.snaps.clone(),
                closable,
                on_cancel: dialog.on_cancel.clone(),
                on_close: dialog.on_close.clone(),
                motion,
            });
            let reveal = layer.reveal.sample(window, cx);
            // A closing layer is drawn until it has faded or slid out (at once if it never showed).
            if closing && reveal <= 0. {
                continue;
            }
            rendered.push(LayerView {
                children,
                index,
                id: layer.id,
                dialog,
                geometry,
                focus: layer.focus.clone(),
                reveal,
                detent: layer.detent.unwrap_or(0),
                measured: layer.measured.clone(),
                body: layer.body.clone(),
                drag: layer.drag,
                topmost: top == Some(layer.id),
                closing,
                tier: window.material_tier(),
            });
        }
        // Drop the layers whose exit finished; their focus went back when they began closing.
        self.layers
            .retain(|layer| layer.stage != Stage::Closing || layer.reveal.value() > 0.);
        div().children(
            rendered
                .into_iter()
                .map(|view| view.render(&entity, area, cx)),
        )
    }
}

/// One layer's values for this frame.
struct LayerView {
    /// The dialog's children, built on its inner tier.
    children: Vec<AnyElement>,
    index: usize,
    id: usize,
    dialog: Dialog,
    geometry: Geometry,
    focus: FocusHandle,
    reveal: f32,
    detent: usize,
    measured: Rc<Cell<Measured>>,
    body: ScrollHandle,
    drag: SheetDrag,
    topmost: bool,
    closing: bool,
    /// How much of a backdrop material the window draws (a glass dialog fades where it draws none).
    tier: gpui::MaterialTier,
}

impl LayerView {
    fn render(self, modals: &Entity<Modals>, area: Area, cx: &mut App) -> AnyElement {
        let LayerView {
            children,
            index,
            id,
            mut dialog,
            geometry,
            focus,
            reveal,
            detent,
            measured,
            body,
            drag,
            topmost,
            closing,
            tier,
        } = self;
        let (mouse_dragging, dragging) =
            (matches!(drag, SheetDrag::Mouse(_)), drag.moving().is_some());
        let parts = cx
            .theme()
            .styles
            .dialog
            .of(dialog.presentation)
            .then(&dialog.parts);
        // The states the parts key on, one list for the whole dialog.
        let states: Vec<State> = [(!closing, State::Open), (dragging, State::Pressed)]
            .into_iter()
            .filter_map(|(on, state)| on.then_some(state))
            .collect();
        let style = |part| parts.resolve(part, &states);
        let theme = cx.theme();
        // The surface paints the tier above the one it floats over; its text and lines resolve against it.
        let (colors, size, radius) = (theme.colors_on(dialog.tier.up()), theme.size, theme.radius);
        // Presentation → surface role: a centred dialog is `surface`, a sheet `sheet`.
        let surface = match dialog.presentation {
            Presentation::Center => theme.material.surface,
            Presentation::Sheet(_) => theme.material.sheet,
        };
        let surface = theme.material_on(surface, dialog.tier);
        let (scrim, shadow) = (theme.material.scrim, theme.shadow.lg.clone());
        let sheet_full = theme
            .material
            .glass
            .sheet_full
            .map(|full| theme.material_on(full, dialog.tier));
        let body_metrics = size.control(ControlSize::Medium);
        let (title_role, body_role, scale) =
            (theme.text.title, theme.text.body, cx.text_scale_factor());
        let row = dialog.kind.row();
        let weak = modals.downgrade();
        let Geometry {
            edge,
            pad,
            host,
            host_size,
            snaps,
            ..
        } = geometry;
        let extent = snaps.last().copied().unwrap_or_default();
        let bottom = edge == Some(Placement::Bottom);
        let height = extent * reveal.clamp(0., 1.);
        // G16: a bottom sheet with a material for its largest detent (`GlassTokens::sheet_full`) blends from the
        // partial detents' material to it as the sheet is dragged up; the table is one row per detent.
        let surface = match (bottom, sheet_full) {
            (true, Some(full)) if snaps.len() > 1 => {
                let rows: Vec<Material> = (1..=snaps.len())
                    .map(|detent| if detent == snaps.len() { full } else { surface })
                    .collect();
                detent_material(&rows, &snaps, height)
            }
            (true, _) | (false, _) => surface,
        };
        // G19: a centred glass dialog arrives, unfaded; a solid one fades. A sheet slides in instead.
        let Arrival {
            material: surface,
            surface: opacity,
            content: content_opacity,
        } = match edge {
            None => arrive_material(surface, reveal, tier),
            Some(_) => Arrival {
                material: surface,
                surface: 1.,
                content: 1.,
            },
        };
        let dimmed = if bottom {
            dim(height, &snaps, dialog.largest_undimmed_detent)
        } else {
            1.
        };
        // Up to the largest undimmed detent the sheet is non-modal: the content behind takes input.
        let modal = dimmed > 0.;
        // Only the top open layer answers: one below is covered by the top's scrim, a closing one is leaving.
        let answers = topmost && !closing;
        let scrim_closes =
            dialog.close_on_scrim_press.unwrap_or(row.scrim_closes) && answers && modal;
        let close_button = dialog.close_button.unwrap_or(row.close_button);
        let drag_closes = bottom && dialog.drag_to_close.unwrap_or(row.drag_closes);
        // An alert that a pointer has no way out of gets an OK, which answers as Enter does.
        let needs_ok = dialog.kind == DialogKind::Alert
            && dialog.footer.is_empty()
            && children.is_empty()
            && !close_button
            && !drag_closes
            && !dialog.close_on_scrim_press.unwrap_or(row.scrim_closes);
        let draggable = bottom && (drag_closes || snaps.len() > 1);
        let grabber = bottom && dialog.grabber.unwrap_or(draggable);
        let (on_ok, on_cancel, on_close) = (dialog.on_ok, dialog.on_cancel, dialog.on_close);
        let close_with = {
            let (weak, on_cancel, on_close) = (weak.clone(), on_cancel.clone(), on_close.clone());
            Rc::new(
                move |reason: CloseReason, window: &mut Window, cx: &mut App| {
                    Modals::request_close(&weak, id, reason, &on_cancel, &on_close, window, cx);
                },
            )
        };

        let hidden = 1. - reveal.clamp(0., 1.);
        let sheet = edge.map(sheet_row);
        let detached = bottom && dialog.detached;
        let margin = size.overlay_margin;
        // A bottom sheet grows and shrinks between its detents with its footer at the visible bottom; below the
        // smallest it slides (with its gap, when detached) off the edge.
        let smallest = snaps.first().copied().unwrap_or_default();
        let gap = if detached {
            margin + pad.bottom
        } else {
            px(0.)
        };
        let (layout, slide) = match (&sheet, bottom) {
            (Some(row), true) => {
                let below = if smallest > px(0.) {
                    (smallest - height).max(px(0.)) / smallest
                } else {
                    hidden
                };
                (row.layout, point(px(0.), (smallest + gap) * below))
            }
            (Some(row), false) => (
                row.layout,
                point(
                    extent * (row.slide.0 * hidden),
                    extent * (row.slide.1 * hidden),
                ),
            ),
            (None, _) => (
                (|host: gpui::Div| host.items_center().justify_center()) as HostLayout,
                point(px(0.), px(0.)),
            ),
        };

        // Platform back closes the top layer: Android's back and predictive back, iOS's edge swipe, the browser's
        // back button (back gestures), a mouse's back button.
        let back = answers.then(|| {
            let close_with = close_with.clone();
            move |event: &BackGestureEvent, window: &mut Window, cx: &mut App| {
                if event.phase == BackGesturePhase::Committed {
                    close_with(CloseReason::Back, window, cx);
                }
            }
        });
        let back_button = answers.then(|| {
            let close_with = close_with.clone();
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                close_with(CloseReason::Back, window, cx);
            }
        });
        let navigate_back = MouseButton::Navigate(NavigationDirection::Back);

        // The scrim takes every press, wheel and hover over the content behind (gpui-kit's occluding layer), unless
        // the sheet is non-modal at its detent.
        let scrim_layer = div()
            .id(("dialog-scrim", id))
            .debug_selector(move || format!("scrim-{id}"))
            .absolute()
            .inset_0()
            .rounded_tl(area.corners.top_left)
            .rounded_tr(area.corners.top_right)
            .rounded_bl(area.corners.bottom_left)
            .rounded_br(area.corners.bottom_right)
            .material(scrim)
            .opacity(reveal.min(1.) * dimmed)
            .refine_style(&style(DialogPart::Scrim))
            .when(modal, |this| {
                this.occlude()
                    .when_some(back.clone(), |this, back| this.on_back_gesture(back))
                    .on_any_mouse_down({
                        let close_with = close_with.clone();
                        move |event, window, cx| {
                            cx.stop_propagation();
                            // Button → why it closes, if it does.
                            let reason = match event.button {
                                MouseButton::Left if scrim_closes => Some(CloseReason::ScrimPress),
                                MouseButton::Navigate(NavigationDirection::Back) if answers => {
                                    Some(CloseReason::Back)
                                }
                                _ => None,
                            };
                            if let Some(reason) = reason {
                                close_with(reason, window, cx);
                            }
                        }
                    })
            });

        let handle = grabber.then(|| {
            drag_handle(
                modals,
                id,
                (detent, snaps.len()),
                dialog.accessibility_id.clone(),
                mouse_dragging && draggable,
                &style(DialogPart::Grabber),
                cx,
            )
        });
        let close_icon_size = cx.theme().size.control(ControlSize::Small).icon_size;
        let close = close_button.then(|| {
            let close_with = close_with.clone();
            // A press here is the button's, not the start of a mouse drag on the header.
            div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .refine_style(&style(DialogPart::CloseButton))
                .child(
                    Button::new(("dialog-close", id))
                        .debug_selector(move || format!("dialog-close-{id}"))
                        .when_some(dialog.accessibility_id.clone(), |this, dialog_id| {
                            this.accessibility_id(SharedString::from(format!("{dialog_id}-close")))
                        })
                        .accessibility_label(text(Text::Close))
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        // Last in Tab order, as Radix places `Dialog.Close`: focus opens on the content.
                        .tab_index(1)
                        // The icon set's "x" at the button's icon size (`theme.size.control(Small).icon_size`), as the
                        // title bar's close button: a font's "×" glyph sits small and below the title's line.
                        .icon(dialog.close_icon.unwrap_or_else(|| {
                            parallax_icons::icon("x")
                                .size(close_icon_size)
                                .into_any_element()
                        }))
                        .on_click(move |_, window, cx| close_with(CloseReason::Cancel, window, cx)),
                )
        });
        let title = dialog.header.or_else(|| {
            dialog.title.clone().map(|title| {
                div()
                    .typeset(title_role, scale)
                    .refine_style(&style(DialogPart::Title))
                    .child(title)
                    .into_any_element()
            })
        });
        let title_row = (title.is_some() || close.is_some()).then(|| {
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(body_metrics.gap)
                .child(div().flex_1().children(title))
                .children(close)
        });
        // Title, close button and description stay put.
        let header = div()
            .relative()
            .flex()
            .flex_col()
            .gap(body_metrics.gap)
            .children(handle)
            .children(title_row)
            .when_some(dialog.description.clone(), |this, text| {
                this.child(
                    div()
                        .text_color(colors.muted_foreground)
                        .refine_style(&style(DialogPart::Description))
                        .child(text),
                )
            })
            .refine_style(&style(DialogPart::Header))
            .opacity(content_opacity)
            .child(measure_height(&measured, |sizes, height| {
                sizes.header = height
            }));
        // The body scrolls between the fixed header and footer (component's `flex_1 overflow_hidden` +
        // `overflow_y_scrollbar`). In a draggable sheet it does not overscroll at its top: the sheet takes that drag.
        let body = div()
            .id(("dialog-body", id))
            .debug_selector(move || format!("dialog-body-{id}"))
            .track_scroll(&body)
            .overflow_y_scroll()
            .when(draggable, |this| {
                // A mouse drags the sheet by everything but its body (selecting text, a slider).
                this.overscroll(gpui::overscroll::Overscroll::None)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .when(draggable && answers, |this| {
                let modals = modals.clone();
                this.on_scroll(move |event: &ScrollEvent, window, cx| {
                    if event.source != ScrollSource::Touch {
                        return;
                    }
                    let now = cx.background_executor().now();
                    let slop = window.gesture_tuning().touch_slop;
                    let delta = event.delta.pixel_delta(window.line_height());
                    let phase = event.touch_phase;
                    let start = event.position;
                    let input = move |layer: &Layer| {
                        // A pan's events name where it began; the finger is there plus the deltas so far.
                        let finger = match layer.drag {
                            SheetDrag::Touch(touch) => touch.finger(),
                            SheetDrag::Mouse(_) | SheetDrag::Opener => None,
                        };
                        let at = finger.map_or(start, |(_, at)| at) + point(px(0.), delta.y);
                        match phase {
                            TouchPhase::Started => SheetInput::Down {
                                touch: BODY_PAN,
                                at: start,
                                now,
                                on_sheet: true,
                                in_body: true,
                            },
                            TouchPhase::Moved => sheet_move(layer, BODY_PAN, at, now, slop),
                            TouchPhase::Ended | TouchPhase::Cancelled => {
                                SheetInput::Up { touch: BODY_PAN }
                            }
                        }
                    };
                    sheet_input(&modals, id, input, now, window, cx);
                })
            })
            .flex_grow(1.)
            .flex_shrink(1.)
            .min_h_0()
            .refine_style(&style(DialogPart::Body))
            .opacity(content_opacity)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(body_metrics.gap)
                    .children(children)
                    .child(measure_height(&measured, |sizes, height| {
                        sizes.content = height
                    })),
            );
        if needs_ok {
            dialog.footer.push(
                Button::new(("dialog-ok", id))
                    .debug_selector(move || format!("dialog-ok-{id}"))
                    .when_some(dialog.accessibility_id.clone(), |this, dialog_id| {
                        this.accessibility_id(SharedString::from(format!("{dialog_id}-ok")))
                    })
                    .accessibility_label(text(Text::Ok))
                    .child(text(Text::Ok))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(Confirm { secondary: false }), cx)
                    })
                    .into_any_element(),
            );
        }
        // Footer buttons wrap onto more rows when they do not fit (Flutter's `OverflowBar` in `AlertDialog`).
        let footer = (!dialog.footer.is_empty()).then(|| {
            div()
                .relative()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_end()
                .gap(body_metrics.gap)
                .children(dialog.footer)
                .refine_style(&style(DialogPart::Footer))
                .opacity(content_opacity)
                .child(measure_height(&measured, |sizes, height| {
                    sizes.footer = height
                }))
        });

        let padding = size.overlay_padding;
        let metrics = size.dialogs;
        let surface = div()
            .id(("dialog", id))
            .debug_selector(move || format!("dialog-{id}"))
            .role(row.role)
            .when_some(dialog.accessibility_id, |this, id| {
                this.accessibility_id(id)
            })
            .when_some(dialog.title, |this, title| this.aria_label(title))
            .when_some(dialog.description, |this, text| this.aria_description(text))
            // Modal tells assistive technology that content outside the dialog is inert (patch 0110 hides it).
            // Only the topmost dialog is, so a stacked alert leaves the one below out of reach too.
            .aria_modal(topmost && modal)
            .relative()
            .left(slide.x)
            .top(slide.y)
            .opacity(opacity)
            .flex()
            .flex_col()
            .gap(body_metrics.gap)
            .map(|this| match edge {
                // A dialog keeps the overlay margin from every visible edge.
                None => this
                    .w(dialog.width.unwrap_or(metrics.width))
                    .max_w(host_size.width - margin * 2.)
                    .max_h(host_size.height - margin * 2.),
                Some(Placement::Bottom) => this
                    .w_full()
                    .max_w(
                        metrics
                            .sheet_max_width
                            .min(host_size.width - if detached { margin * 2. } else { px(0.) }),
                    )
                    .h(height.clamp(smallest, extent))
                    .when(detached, |this| this.mb(margin + pad.bottom)),
                Some(Placement::Top) => {
                    this.w_full()
                        .max_w(metrics.sheet_max_width)
                        .map(|this| match dialog.size {
                            Some(length) => this.h(length).max_h(host_size.height),
                            None => this.max_h(
                                host_size.height * _defaultScrollControlDisabledMaxHeightRatio,
                            ),
                        })
                }
                Some(Placement::Left | Placement::Right) => this
                    .h_full()
                    .w(dialog.size.unwrap_or(metrics.sheet_size.into()))
                    .max_w(host_size.width),
            })
            .material(surface)
            .text_color(colors.surface_foreground)
            .typeset(body_role, scale)
            .border_color(colors.border)
            .map(|this| match (&sheet, detached) {
                (Some(row), false) => (row.outer)(
                    (row.inner)(this, size.border_width, radius.lg),
                    area.corners,
                ),
                (Some(_), true) | (None, _) => this.border(size.border_width).rounded(radius.lg),
            })
            .shadow(shadow)
            .pt(padding + pad.top)
            .pr(padding + pad.right)
            .pb(padding + if detached { px(0.) } else { pad.bottom })
            .pl(padding + pad.left)
            .refine_style(&dialog.style)
            .refine_style(&style(DialogPart::Surface))
            .occlude()
            .key_context(CONTEXT)
            .when_some(back, |this, back| this.on_back_gesture(back))
            .when_some(back_button, |this, listener| {
                this.on_mouse_down(navigate_back, listener)
            })
            .when(answers, |this| {
                let close_with = close_with.clone();
                this.on_action(move |_: &navigator::Back, window, cx| {
                    close_with(CloseReason::Back, window, cx)
                })
                .on_action(move |_: &Confirm, window, cx| {
                    Modals::request_close(
                        &weak,
                        id,
                        CloseReason::Confirm,
                        &on_ok,
                        &on_close,
                        window,
                        cx,
                    );
                })
            })
            .when(answers && dialog.close_on_escape, |this| {
                let close_with = close_with.clone();
                this.on_action(move |_: &Cancel, window, cx| {
                    close_with(CloseReason::Cancel, window, cx)
                })
            })
            .when(draggable && answers, |this| {
                let mouse = modals.clone();
                let modals = modals.clone();
                this.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    if !press_by_touch(window) {
                        mouse.update(cx, |modals, cx| {
                            modals.mouse_drag_start(id, event.position.y);
                            cx.notify();
                        })
                    }
                })
                .on_touch(move |event: &TouchEvent, window, cx| {
                    let now = event
                        .timestamp
                        .unwrap_or_else(|| cx.background_executor().now());
                    let slop = window.gesture_tuning().touch_slop;
                    let (touch, at) = (event.id, event.position);
                    let input = move |layer: &Layer| match event.phase {
                        TouchPhase::Started => SheetInput::Down {
                            touch,
                            at,
                            now,
                            on_sheet: true,
                            in_body: false,
                        },
                        TouchPhase::Moved => sheet_move(layer, touch, at, now, slop),
                        TouchPhase::Ended | TouchPhase::Cancelled => SheetInput::Up { touch },
                    };
                    sheet_input(&modals, id, input, now, window, cx);
                })
            })
            .child(header)
            .child(body)
            .children(footer)
            .child(measure(move |bounds, window, _| {
                let mut sizes = measured.get();
                sizes.surface = bounds.size;
                // Flutter's `ModalRoute` takes back while it is the top route (patch 0100): Android routes back
                // to the app, the web traps the browser's back button.
                if answers {
                    window.set_framework_handles_back(true);
                }
                measured.replace(sizes) != sizes
            }))
            // While it leaves, nothing inside takes a press (gpui-kit's input shield).
            .when(closing, |this| {
                this.child(div().absolute().inset_0().occlude())
            })
            .track_focus(&focus);
        // A non-modal sheet lets Tab leave it. The trap keeps the surface's id, so a sheet dragged across its
        // largest undimmed detent stays the same element (its finger, its state) as it turns modal.
        let surface = if modal {
            surface
                .focus_trap(("dialog", id), &focus)
                .into_any_element()
        } else {
            crate::focus_trap::release_focus_trap(&focus, cx);
            surface.into_any_element()
        };

        let host = layout(
            div()
                .absolute()
                .left(host.left)
                .top(host.top)
                .w(host_size.width)
                .h(host_size.height)
                .flex(),
        )
        .child(surface);
        let layer = div()
            .absolute()
            .top(area.origin.y)
            .left(area.origin.x)
            .w(area.viewport.width)
            .h(area.viewport.height)
            .child(scrim_layer)
            .child(host);

        deferred(anchored().position(point(px(0.), px(0.))).child(layer))
            .with_priority(DIALOG_PRIORITY + index)
            .into_any_element()
    }
}

/// Feeds one finger input to a bottom sheet's [`SheetTouch`] and acts on the answer. Fingers reach it from the
/// surface's `on_touch` (touches no control inside takes: header, grabber, padding) and from the body's touch pan
/// (its scroll events), so the body's scroll keeps its own gesture.
fn sheet_input(
    modals: &Entity<Modals>,
    id: usize,
    input: impl FnOnce(&Layer) -> SheetInput,
    now: Instant,
    window: &mut Window,
    cx: &mut App,
) {
    let outcome = modals.update(cx, |modals, _| {
        let layer = modals.layer_mut(id)?;
        let input = input(layer);
        // A finger while the mouse drags the sheet is ignored.
        let SheetDrag::Touch(touch) = layer.drag else {
            return Some((SheetAction::None, layer.body.clone()));
        };
        let (next, action) = touch.next(input);
        layer.drag = SheetDrag::Touch(next);
        Some((action, layer.body.clone()))
    });
    let Some((action, body)) = outcome else {
        return;
    };
    let pin = |pin_body: bool| {
        if pin_body {
            body.set_offset(point(body.offset().x, px(0.)));
        }
    };
    match action {
        SheetAction::None => {}
        SheetAction::Start {
            from,
            since,
            to,
            pin_body,
        } => {
            modals.update(cx, |modals, cx| {
                modals.drag_move(id, from, since, cx);
                modals.drag_move(id, to, now, cx);
            });
            pin(pin_body);
        }
        SheetAction::Follow { to, pin_body } => {
            modals.update(cx, |modals, cx| modals.drag_move(id, to, now, cx));
            pin(pin_body);
        }
        SheetAction::End => Modals::drag_end(modals, id, now, window, cx),
    }
}

/// What a finger move tells the sheet, beside where the finger is.
fn sheet_move(
    layer: &Layer,
    touch: TouchId,
    at: Point<Pixels>,
    now: Instant,
    slop: Pixels,
) -> SheetInput {
    let full = layer.resolved.borrow().as_ref().is_some_and(|resolved| {
        resolved.extent * layer.reveal.value() >= resolved.extent - px(0.5)
    });
    SheetInput::Move {
        touch,
        at,
        now,
        slop,
        body_at_top: layer.body.offset().y >= px(-0.5),
        sheet_full: full,
        reveal: layer.reveal.value(),
    }
}

/// A bottom sheet's grabber: its hit area is the theme's touch-target minimum. A finger drags the whole sheet
/// ([`sheet_touch_listener`]); a mouse drags it by this grabber and the header, and while it does it is followed
/// anywhere in the window; released, the sheet settles by [`sheet_settle`]. Screen readers hear it as UIKit's
/// adjustable grabber: Increment and Decrement move between detents.
fn drag_handle(
    modals: &Entity<Modals>,
    id: usize,
    (detent, detents): (usize, usize),
    dialog_id: Option<SharedString>,
    mouse_dragging: bool,
    style: &StyleRefinement,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let bar = size.control(ControlSize::Small);
    // (screen reader action, detent it moves to). Extend with a row per action.
    let steps = [
        (AccessibleAction::Increment, detent + 1),
        (AccessibleAction::Decrement, detent.saturating_sub(1)),
    ];
    let handle = div()
        .id("sheet-handle")
        .debug_selector(move || format!("sheet-handle-{id}"))
        .role(Role::Slider)
        .aria_label(text(Text::SheetGrabber))
        .when_some(dialog_id, |this, dialog_id| {
            this.accessibility_id(SharedString::from(format!("{dialog_id}-grabber")))
        })
        .aria_numeric_value(detent as f64)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(detents.saturating_sub(1) as f64)
        .aria_numeric_value_step(1.)
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(size.min_touch_target)
        .child(
            div()
                .w(bar.height)
                .h(size.focus_ring_width * 2.)
                .rounded(radius.full)
                .bg(colors.border),
        )
        .refine_style(style);
    let handle = steps.into_iter().fold(handle, |this, (action, to)| {
        let modals = modals.clone();
        this.on_a11y_action(action, move |_, _, cx| {
            modals.update(cx, |modals, cx| modals.snap_layer(id, to, cx));
        })
    });
    handle
        .when(mouse_dragging, |this| {
            let modals = modals.clone();
            this.child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let (moving, ending) = (modals.clone(), modals.clone());
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                                let now = cx.background_executor().now();
                                moving.update(cx, |modals, cx| {
                                    modals.drag_move(id, event.position.y, now, cx)
                                });
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() {
                                let now = cx.background_executor().now();
                                Modals::drag_end(&ending, id, now, window, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
