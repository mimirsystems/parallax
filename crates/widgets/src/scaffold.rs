// Slot geometry and keyboard avoidance: Ported from flutter/flutter packages/flutter/lib/src/material/scaffold.dart
// (`_ScaffoldLayout.performLayout`: app bar on top, bottom bar at the bottom, the body between; `contentBottom` as the
// larger of the keyboard (`minInsets.bottom`, kept only with `resizeToAvoidBottomInset`, default true) and the bottom
// widgets; `ScaffoldState.build`'s `removeTopPadding: appBar != null`, `removeBottomPadding: bottomNavigationBar != null`)
// and packages/flutter/lib/src/widgets/safe_area.dart (`SafeArea.build`: each edge padded by the window's padding)
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Changed: GPUI has no `MediaQuery` whose padding a bar consumes, so the Scaffold pads each body edge no bar covers;
// a scrolling body pads inside its scroll (as Flutter's `ListView` reads the padding into its `SliverPadding`), so the
// content scrolls under the home indicator and the keyboard, which the text field's reveal (patch 0111) expects; a
// fixed body is resized above the keyboard. The bottom bar is left out while the keyboard covers it (Flutter lays it
// out under the keyboard, unseen). Dropped: the floating action button and its animator, persistent footer buttons,
// the material banner, bottom sheets (parallax's are `Dialog` sheets), the end drawer, `extendBody`,
// `extendBodyBehindAppBar`, `ScaffoldMessenger` (parallax's `Toasts` host is the Root's), restoration.
//
// The edge swipe: Ported from flutter/flutter packages/flutter/lib/src/material/drawer.dart @ 3.50.1
// (`DrawerController`: `_kEdgeDragWidth`, `_kMinFlingVelocity`, `_kWidth`, the drag area widened by the window's
// padding on the drawer's side, `_move` and `_settle`, the direction factor for right to left). Changed: the drawer is
// a `Dialog` side sheet (scrim, focus trap, Escape and back come with it), held by the swipe while it opens
// (`Modals::open_held`); the swipe competes for the touch drag as `Horizontal` (docs/touch-drag-axis.md), by pointer
// type rather than Flutter's "not on desktop" platform rule (AGENTS.md: behaviour by pointer type, never by OS).
// Dropped: the drag to close an open drawer, `drawerCallback`, `DrawerAlignment.end`, the history entry (the dialog's
// back handling replaces it).

//! The app's page shell: paints the theme's ground and sets the base text, keeps content clear of the safe area,
//! the keyboard and the window's title bar, and lays out an app bar, a body (scrolling by default), a bottom bar and a
//! drawer that opens from the leading edge by a swipe. Builds on [`crate::Root`], which hosts its overlays. See
//! docs/widgets-scaffold.md.

mod title_bar;
mod window_frame;

pub use title_bar::{TitleBarFill, WindowChrome};
pub use window_frame::window_corner_radii;

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Pixels, PointerDevice, RenderOnce, ScrollHandle, SharedString, StyleRefinement,
    Styled, TouchDragKind, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, AppBar, Button, ButtonVariant, Dialog, DialogPart, LayoutDirection, Modals,
    Placement, ScrollView, Scrollbars, Space, StyledExt as _, TouchHold, TouchPointer, VStack,
    dialog::Builder, on_touch_pointer, slider::elastic::ElasticBase, surface::SurfaceTier,
    theme_text::Typeset as _,
};

/// Flutter `DrawerController`'s `_kEdgeDragWidth`: the strip at the leading edge a swipe opens the drawer from.
#[allow(non_upper_case_globals)]
const _kEdgeDragWidth: f32 = 20.;
/// Flutter `DrawerController`'s `_kMinFlingVelocity`, px/s: a release faster than this opens or closes by direction.
#[allow(non_upper_case_globals)]
const _kMinFlingVelocity: f32 = 365.;
/// Flutter `Drawer`'s `_kWidth` (the Material spec's drawer width).
#[allow(non_upper_case_globals)]
const _kWidth: f32 = 304.;

/// The title bar's (height, side padding) per desktop. On Linux the bar stands in for the header bar GNOME's
/// compositor leaves to the app: libadwaita's `headerbar.titlebar` (46 high, 7 px at the sides, `_header-bar.scss` @
/// 1.10.0). Elsewhere it is client chrome the app asked for: gpui-kit's `TITLE_BAR_HEIGHT` and start padding. To change a
/// desktop's bar: its row.
const TITLE_BAR: (f32, f32) = match cfg!(target_os = "linux") {
    true => (46., 7.),
    false => (34., 12.),
};

/// The Scaffold's look values, in `theme.layout.scaffold`. Precedence: an instance's own setter > these > the derived
/// default ([`ScaffoldTokens::derive`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ScaffoldTokens {
    /// A scrolling body's margin around its content: [`Space::Group`], the padding inside a container, as Material's
    /// 16 dp compact-window margin.
    pub body_margin: Space,
    /// The gap between a scrolling body's children: [`Space::Section`], since a page's children are sections.
    pub body_gap: Space,
    /// The drawer's width: Flutter's `_kWidth`, 304.
    pub drawer_width: Pixels,
    /// The least of the window an open drawer leaves showing: T (44), so the scrim beside it stays a touch target that
    /// taps it closed.
    pub drawer_scrim_min: Pixels,
    /// The strip a swipe opens the drawer from, past the safe area: Flutter's `_kEdgeDragWidth`, 20.
    pub edge_drag_width: Pixels,
    /// The release speed, px/s, past which the swipe's direction decides: Flutter's `_kMinFlingVelocity`, 365.
    pub min_fling_velocity: f32,
    /// The window title bar's height: libadwaita's header bar on Linux (46), gpui-kit's `TITLE_BAR_HEIGHT` (34)
    /// elsewhere (`TITLE_BAR`).
    pub title_bar_height: Pixels,
    /// The title bar's padding at its sides: libadwaita's 7 on Linux, gpui-kit's 12 (`TITLE_BAR_LEFT_PADDING` off
    /// macOS) elsewhere.
    pub title_bar_padding: Pixels,
    /// The title bar's start padding on macOS, clear of the traffic lights: gpui-kit's 80.
    pub traffic_light_inset: Pixels,
    /// A client-decorated window's corner radius while it floats: libadwaita's `--window-radius`, 15
    /// (`_common.scss` @ 1.10.0, GNOME's own windows). Square while tiled or maximized.
    pub window_radius: Pixels,
    /// The room around a client-decorated window for its shadow and resize band: gpui-kit's `SHADOW_SIZE`, 20, which
    /// holds libadwaita's shadow (14 px blur, 5 px spread).
    pub window_inset: Pixels,
    /// What the window's own title bar paints: the ground (default) or the bar material (Donux: libadwaita's header
    /// bar colour).
    pub title_bar_fill: TitleBarFill,
    /// The width of the line under the window's own title bar, in `colors.border`: 1. 0 turns the line off.
    pub title_bar_border_width: Pixels,
}

impl ScaffoldTokens {
    /// The derived defaults from the widgets' base numbers `base` (T for the scrim strip) and the ported constants.
    pub fn derive(base: &ElasticBase) -> Self {
        Self {
            body_margin: Space::Group,
            body_gap: Space::Section,
            drawer_width: px(_kWidth),
            drawer_scrim_min: px(base.target),
            edge_drag_width: px(_kEdgeDragWidth),
            min_fling_velocity: _kMinFlingVelocity,
            title_bar_height: px(TITLE_BAR.0),
            title_bar_padding: px(TITLE_BAR.1),
            traffic_light_inset: px(80.),
            window_radius: px(15.),
            window_inset: px(20.),
            title_bar_fill: TitleBarFill::Ground,
            title_bar_border_width: px(1.),
        }
    }
}

/// How the body sits between the bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    /// In the Scaffold's scroll view: elastic, with the scrollbar it asks for and overscroll, the iOS status-bar tap.
    Scrolls(Scrollbars),
    /// Fills the room between the bars and never scrolls: full-height layouts (a `Split`, a navigation shell).
    Fixed,
}

/// Where the leading edge's swipe is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum EdgeSwipe {
    Idle,
    /// It won the touch drag at `start_x` and holds the drawer open by how far it has come.
    Opening {
        start_x: Pixels,
    },
}

/// A Scaffold's state across frames.
struct ScaffoldState {
    /// The body's scroll, unless the app gave its own.
    body: ScrollHandle,
    edge: TouchHold,
    swipe: EdgeSwipe,
}

/// Builds the drawer's content on every render of the open drawer, given the surface tier inside it.
type DrawerContent = Rc<dyn Fn(SurfaceTier, &mut Window, &mut App) -> AnyElement>;

/// The app's page shell (Flutter's `Scaffold`): the theme's ground and base text, the app bar, the body, the bottom
/// bar and the drawer, clear of the safe area, the keyboard and the window's own title bar.
///
/// ```text
/// Scaffold::new("home")
///     .app_bar(AppBar::new("bar").title("Inbox").flexible_title(FlexibleTitle::DEFAULT))
///     .bottom_bar(tab_bar)
///     .drawer(|tier, _, _| NavigationDrawer::new("nav").items(items).into_any_element())
///     .child(Section::new("Today").child(…))
/// ```
///
/// The body scrolls by default and is the window's primary scroll view: the app bar's title collapses with it and an
/// iOS status-bar tap scrolls it to the top. [`Scaffold::fixed`] makes it a fixed frame for layouts that scroll their
/// own parts. With a drawer, the app bar shows a menu button and a swipe from the leading edge drags the drawer open.
#[derive(IntoElement)]
pub struct Scaffold {
    id: ElementId,
    style: StyleRefinement,
    app_bar: Option<AppBar>,
    bottom_bar: Option<AnyElement>,
    drawer: Option<DrawerContent>,
    drawer_label: SharedString,
    drawer_width: Option<Pixels>,
    body: Vec<AnyElement>,
    kind: Body,
    resize_to_avoid_bottom_inset: bool,
    chrome: WindowChrome,
    title_bar: Vec<AnyElement>,
    scroll: Option<ScrollHandle>,
    body_margin: Option<Pixels>,
}

impl Scaffold {
    /// An empty shell with a scrolling body.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            app_bar: None,
            bottom_bar: None,
            drawer: None,
            drawer_label: text(Text::OpenNavigationMenu).into(),
            drawer_width: None,
            body: Vec::new(),
            kind: Body::Scrolls(Scrollbars::Auto),
            resize_to_avoid_bottom_inset: true,
            chrome: WindowChrome::Native,
            title_bar: Vec::new(),
            scroll: None,
            body_margin: None,
        }
    }

    /// The bar on top. Unless the app links it elsewhere ([`AppBar::scroll`]), it follows the body's scroll, so a
    /// flexible or large title collapses as the body scrolls.
    pub fn app_bar(mut self, bar: AppBar) -> Self {
        self.app_bar = Some(bar);
        self
    }

    /// The bar at the bottom: a [`crate::BottomAppBar`] or a [`crate::TabBar`] (each pads itself by the safe area).
    pub fn bottom_bar(mut self, bar: impl IntoElement) -> Self {
        self.bottom_bar = Some(bar.into_any_element());
        self
    }

    /// The drawer's content (a [`crate::NavigationDrawer`]), built on every render of the open drawer with the tier
    /// inside it: read app state through an entity so it stays current. It opens as a start-edge sheet from the app
    /// bar's menu button or a swipe from the leading edge.
    pub fn drawer(
        mut self,
        content: impl Fn(SurfaceTier, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.drawer = Some(Rc::new(content));
        self
    }

    /// The menu button's accessible name (default "Open navigation menu", Flutter's `openAppDrawerTooltip`).
    pub fn drawer_label(mut self, label: impl Into<SharedString>) -> Self {
        self.drawer_label = label.into();
        self
    }

    /// The drawer's width in place of the theme's ([`ScaffoldTokens::drawer_width`]).
    pub fn drawer_width(mut self, width: Pixels) -> Self {
        self.drawer_width = Some(width);
        self
    }

    /// A body that fills the room between the bars and never scrolls: for full-height layouts (a `Split`, a navigation
    /// shell) that scroll their own parts. It keeps clear of the safe area and the keyboard, with no margin.
    pub fn fixed(mut self) -> Self {
        self.kind = Body::Fixed;
        self
    }

    /// When a scrolling body's scrollbar shows (default `Auto`, the pointer type's row), as
    /// [`ScrollView::scrollbar`]. A fixed body has none, so this does nothing after [`Scaffold::fixed`].
    pub fn scrollbar(mut self, scrollbars: Scrollbars) -> Self {
        self.kind = match self.kind {
            Body::Scrolls(_) => Body::Scrolls(scrollbars),
            Body::Fixed => Body::Fixed,
        };
        self
    }

    /// Whether the body keeps clear of the on-screen keyboard (default true, Flutter's `resizeToAvoidBottomInset`).
    pub fn resize_to_avoid_bottom_inset(mut self, avoid: bool) -> Self {
        self.resize_to_avoid_bottom_inset = avoid;
        self
    }

    /// Who draws the desktop window's title bar: give the window's own (`WindowChrome::options` opened it). The
    /// Scaffold draws its bar for [`WindowChrome::Client`], and for any window the platform left client-decorated.
    pub fn window_chrome(mut self, chrome: WindowChrome) -> Self {
        self.chrome = chrome;
        self
    }

    /// Adds an element to the window title bar's drag region (a title, a search field), when the Scaffold draws one.
    pub fn title_bar_child(mut self, child: impl IntoElement) -> Self {
        self.title_bar.push(child.into_any_element());
        self
    }

    /// Scrolls the body with the app's handle (to read or set its offset).
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    /// A scrolling body's margin in place of the theme's ([`ScaffoldTokens::body_margin`]).
    pub fn body_margin(mut self, margin: Pixels) -> Self {
        self.body_margin = Some(margin);
        self
    }
}

impl Styled for Scaffold {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Scaffold {
    /// Children are the body.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

/// The drawer as a start-edge sheet `width` wide (the dialog mirrors it in right to left). Edge to edge as Material's
/// `Drawer`: no close button (Escape, back and the scrim close it) and no padding at the sides or bottom, so the
/// content's rows reach the sheet's edges; the top keeps the dialog's padding, and the leading edge pads only by the
/// safe area (a landscape notch).
fn drawer_sheet(content: DrawerContent, width: Pixels) -> Builder {
    Rc::new(move |dialog: Dialog, window, _| {
        let content = content.clone();
        let safe = window.insets().safe_area;
        dialog
            .sheet(Placement::Left)
            .size(width)
            .close_button(false)
            .part(DialogPart::Surface, move |s| {
                s.pl(safe.left).pr(safe.right).pb_0()
            })
            .accessibility_id("scaffold-drawer")
            .content(move |tier, window, cx| content(tier, window, cx))
    })
}

/// Lets `state` follow a touch drag from the leading edge strip (`strip` wide from the scaffold's `bounds`): the swipe
/// holds the drawer `sheet` open by how far it has come and settles it at the release.
fn edge_swipe(
    state: Entity<ScaffoldState>,
    sheet: Builder,
    strip: Pixels,
    rtl: bool,
    min_fling_velocity: f32,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let sheet = sheet.clone();
            // Flutter's `_directionFactor`: a start drawer opens rightwards in left to right, leftwards in right to left.
            let direction = if rtl { -1. } else { 1. };
            let (from, to) = match rtl {
                false => (bounds.left(), bounds.left() + strip),
                true => (bounds.right() - strip, bounds.right()),
            };
            on_touch_pointer(
                window,
                &state,
                TouchDragKind::Horizontal,
                |state| &mut state.edge,
                move |_, event, _| {
                    let at = event.start_position;
                    at.x >= from && at.x <= to && bounds.contains(&at)
                },
                move |state, pointer, window, cx| {
                    let now = cx.background_executor().now();
                    // (swipe, pointer) → what the drawer does. A step the swipe did not start is ignored.
                    let done = match (state.swipe, pointer) {
                        (EdgeSwipe::Idle, TouchPointer::Down(at)) => {
                            state.swipe = EdgeSwipe::Opening { start_x: at.x };
                            Modals::open_held(window, cx, sheet.clone())
                        }
                        (EdgeSwipe::Opening { start_x }, TouchPointer::Move(at)) => {
                            Modals::hold_to(window, cx, (at.x - start_x) * direction, now)
                        }
                        (EdgeSwipe::Opening { .. }, TouchPointer::Up) => {
                            state.swipe = EdgeSwipe::Idle;
                            Modals::hold_release(window, cx, min_fling_velocity, now)
                        }
                        (EdgeSwipe::Idle, TouchPointer::Move(_) | TouchPointer::Up)
                        | (EdgeSwipe::Opening { .. }, TouchPointer::Down(_)) => Ok(()),
                    };
                    if let Err(error) = done {
                        log::error!("scaffold: cannot open the drawer: {error}");
                    }
                },
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

impl RenderOnce for Scaffold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tokens = theme.layout.scaffold;
        let (ground, foreground, body_text) = (
            theme.ground(SurfaceTier::Ground),
            theme.colors.foreground,
            theme.text.body,
        );
        let icon_size = theme.size.nav.icon_size;
        let margin = self
            .body_margin
            .unwrap_or_else(|| tokens.body_margin.px(window, cx));
        let gap = tokens.body_gap;
        let scale = cx.text_scale_factor();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let insets = window.insets();
        let (safe, keyboard) = (insets.safe_area, insets.ime.bottom);
        let viewport = window.viewport_size();
        // No swipe opens a second drawer over an open dialog.
        let modal_open = crate::Root::read(window, cx)
            .ok()
            .and_then(|root| root.plugin::<Modals>())
            .is_some_and(|modals| modals.read(cx).open_count() > 0);

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ScaffoldState {
            body: ScrollHandle::new(),
            edge: TouchHold::IDLE,
            swipe: EdgeSwipe::Idle,
        });
        let handle = self
            .scroll
            .clone()
            .unwrap_or_else(|| state.read(cx).body.clone());

        // The drawer: as wide as the theme says, leaving the scrim a touch target beside it.
        let sheet = self.drawer.clone().map(|content| {
            let width = self
                .drawer_width
                .unwrap_or(tokens.drawer_width)
                .min(viewport.width - tokens.drawer_scrim_min)
                .max(px(0.));
            drawer_sheet(content, width)
        });
        let menu = sheet.clone().map(|sheet| {
            Button::new(SharedString::from(format!("{}-menu", self.id)))
                .accessibility_label(self.drawer_label.clone())
                .variant(ButtonVariant::Ghost)
                .child(
                    parallax_icons::icon("menu")
                        .size(icon_size)
                        .color(foreground),
                )
                .on_click(move |_, window, cx| {
                    let sheet = sheet.clone();
                    if let Err(error) = Modals::open(window, cx, move |dialog, window, cx| {
                        sheet(dialog, window, cx)
                    }) {
                        log::error!("scaffold: cannot open the drawer: {error}");
                    }
                })
                .into_any_element()
        });

        let has_app_bar = self.app_bar.is_some();
        let title_bar = self
            .chrome
            .draws_bar(window)
            .then(|| title_bar::title_bar(&self.id, &tokens, self.title_bar, window, cx));
        let app_bar = self.app_bar.map(|bar| bar.in_scaffold(&handle, menu, cx));
        // Flutter's `contentBottom`: the keyboard covers the bottom bar (left out) and the body ends above it.
        let keyboard_up = self.resize_to_avoid_bottom_inset && keyboard > px(0.);
        let bottom_bar = self.bottom_bar.filter(|_| !keyboard_up);
        // Each body edge no bar keeps clear (Flutter's `removeTopPadding` / `removeBottomPadding` and `SafeArea`).
        let top = match has_app_bar || title_bar.is_some() {
            true => px(0.),
            false => safe.top,
        };
        let bottom = match (keyboard_up, bottom_bar.is_some()) {
            (true, _) => keyboard.max(safe.bottom),
            (false, true) => px(0.),
            (false, false) => safe.bottom,
        };
        let body = match self.kind {
            Body::Scrolls(scrollbars) => {
                ScrollView::new(SharedString::from(format!("{}-body", self.id)))
                    .track_scroll(&handle)
                    .scrollbar(scrollbars)
                    .flex_1()
                    .child(
                        VStack::new(gap)
                            .pt(top + margin)
                            .pb(bottom + margin)
                            .pl(safe.left + margin)
                            .pr(safe.right + margin)
                            .children(self.body),
                    )
                    .into_any_element()
            }
            Body::Fixed => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .pt(top)
                .pb(bottom)
                .pl(safe.left)
                .pr(safe.right)
                .children(self.body)
                .into_any_element(),
        };
        // Flutter's edge drag area: `_kEdgeDragWidth` plus the window's padding on the drawer's side.
        let strip = tokens.edge_drag_width + if rtl { safe.right } else { safe.left };

        let root = div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(ground)
            .text_color(foreground)
            .typeset(body_text, scale)
            // A tap on the inert background (nothing under it took focus) puts the focused text input away on touch:
            // tap outside to dismiss (Flutter's `EditableText` does so only in a mobile browser).
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                let touch = window
                    .pointer_source()
                    .is_some_and(|source| source.device == PointerDevice::Touch);
                if touch && !window.default_prevented() {
                    window.blur(cx);
                }
            })
            .children(title_bar)
            .children(app_bar)
            .child(body)
            .children(bottom_bar)
            .when_some(sheet.filter(|_| !modal_open), |this, sheet| {
                this.child(edge_swipe(
                    state,
                    sheet,
                    strip,
                    rtl,
                    tokens.min_fling_velocity,
                ))
            })
            .refine_style(&self.style);
        // A client-decorated window (GNOME) gets its frame from the Scaffold: the root rounds, outlines and casts the
        // shadow, the backdrop holds the room for it and the resize band.
        let root = window_frame::frame(root, window, cx).into_any_element();
        window_frame::backdrop(root, &tokens, window)
    }
}
