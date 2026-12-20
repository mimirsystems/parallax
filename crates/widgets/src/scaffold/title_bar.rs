// Ported from longbridge/gpui-kit crates/component/src/title_bar.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Kept: `TITLE_BAR_HEIGHT` (34) and the start padding (`TITLE_BAR_LEFT_PADDING`: 80 on macOS, clear of the traffic
// lights, 12 elsewhere) as `ScaffoldTokens` fields; `title_bar_options` (a transparent title bar, traffic lights at 9, 9)
// and `window_options`' `app_owns_titlebar_drag`; `window_button_layout` (the desktop's layout on Linux, else minimize,
// maximize and close at the end) and `supported_buttons`; the controls drawn only while the window is client-decorated
// on Linux, as `WindowControlArea`s on Windows and never on macOS or the web; Linux's press and click handlers;
// double click zooms (Linux) or runs the title bar's double-click action (macOS); a press that no control took moves
// the window on the first drag (`should_move`), the right button opens the window menu on Linux.
// Changed: the bar paints the theme's ground or bar material, per look (the gradient and border colours are gpui-kit's theme's); the button
// icons are parallax-icons' (`minus`, `maximize`, `minimize`, `x`); `should_move` is an enum; on Linux the bar is
// libadwaita's header bar (its height and side padding, `ScaffoldTokens`) with its round window controls (values from
// libadwaita `_header-bar.scss` and `_buttons.scss` @ 1.10.0, third_party/libadwaita/PORTED.md).
// Dropped: per-button corner radii, the fullscreen inset, the button-layout change subscription, `on_close_window`,
// test support, the text-selection hand-off (parallax-widgets has no global selection).

//! The window's own title bar, drawn by the [`crate::Scaffold`] when the window is client-decorated (Linux without
//! server decorations) or its chrome is [`WindowChrome::Client`]: a drag region, the window controls and, on macOS,
//! room for the traffic lights. See docs/widgets-scaffold.md.

use gpui::{
    AnyElement, App, Bounds, Decorations, ElementId, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _,
    TitlebarOptions, Window, WindowButton, WindowButtonLayout, WindowControlArea, WindowOptions,
    div, point, prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme as _, scaffold::ScaffoldTokens, theme_tokens::MaterialExt as _, window_corner_radii,
};

/// Who draws a desktop window's title bar. `parallax::app` picks one per target from a visible table; a window opened
/// by the app takes [`WindowChrome::options`] into its `WindowOptions` and tells its [`crate::Scaffold`] the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowChrome {
    /// The OS draws it (server-side decorations). A Linux compositor that refuses them leaves the window
    /// client-decorated, and the Scaffold then draws the bar anyway.
    #[default]
    Native,
    /// The app draws it: the content runs under a transparent title bar (macOS keeps its traffic lights, inset at the
    /// start; Windows and Linux get Parallax's window controls).
    Client,
}

impl WindowChrome {
    /// This chrome's part of a window's options: a transparent title bar and the app owning its drag for
    /// [`WindowChrome::Client`] (gpui-kit's `TitleBar::window_options`), client decorations on Linux.
    pub fn options(self, options: WindowOptions) -> WindowOptions {
        match self {
            WindowChrome::Native => options,
            WindowChrome::Client => WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: options.titlebar.and_then(|titlebar| titlebar.title),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(9.), px(9.))),
                }),
                window_decorations: Some(gpui::WindowDecorations::Client),
                app_owns_titlebar_drag: true,
                ..options
            },
        }
    }

    /// Whether the Scaffold draws a title bar in `window`: client chrome on a desktop target, or a window the platform
    /// left client-decorated (it has no title bar otherwise). An app reads it to put its menus in the bar
    /// ([`crate::Scaffold::title_bar_child`]) or, without one, above its content.
    pub fn draws_bar(self, window: &Window) -> bool {
        let desktop = !cfg!(any(
            target_os = "ios",
            target_os = "android",
            target_family = "wasm"
        ));
        let client = matches!(window.window_decorations(), Decorations::Client { .. });
        desktop && (self == WindowChrome::Client || client)
    }
}

/// What the window's own title bar paints, per look (`ScaffoldTokens::title_bar_fill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarFill {
    /// Nothing of its own: the Scaffold's ground shows through.
    Ground,
    /// The bar material (`theme.material.bar`), as libadwaita's header bar.
    Bar,
}

/// Where a press on the bar is: one that no control took moves the window on its first drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Idle,
    MovesWindow,
}

/// The window buttons on each side: the desktop's layout on Linux, else minimize, maximize and close at the end
/// (gpui-kit's fallback, which is `WindowButtonLayout::linux_default`'s too).
fn button_layout(cx: &App) -> WindowButtonLayout {
    let fallback = WindowButtonLayout {
        left: [None; gpui::MAX_BUTTONS_PER_SIDE],
        right: [
            Some(WindowButton::Minimize),
            Some(WindowButton::Maximize),
            Some(WindowButton::Close),
        ],
    };
    cfg_select! {
        target_os = "linux" => cx.button_layout().unwrap_or(fallback),
        _ => {
            let _ = cx;
            fallback
        }
    }
}

/// One side's buttons the window manager honours (a tiling compositor may support neither minimize nor maximize).
fn controls(
    side: [Option<WindowButton>; gpui::MAX_BUTTONS_PER_SIDE],
    tokens: &ScaffoldTokens,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let drawn = !cfg!(any(target_os = "macos", target_family = "wasm"))
        && (!cfg!(target_os = "linux")
            || matches!(window.window_decorations(), Decorations::Client { .. }));
    let supported = window.window_controls();
    let buttons: Vec<WindowButton> = side
        .into_iter()
        .flatten()
        .filter(|button| match button {
            WindowButton::Minimize => supported.minimize,
            WindowButton::Maximize => supported.maximize,
            WindowButton::Close => true,
        })
        .collect();
    if !drawn || buttons.is_empty() {
        return None;
    }
    let colors = cx.theme().colors;
    let maximized = window.is_maximized();
    let linux = cfg!(target_os = "linux");
    Some(
        div()
            .flex()
            .flex_row()
            .h_full()
            .flex_none()
            .items_center()
            // libadwaita's `windowcontrols { border-spacing: 3px }`.
            .when(linux, |this| this.gap(px(3.)))
            .children(buttons.into_iter().map(|button| {
                // Button → (icon, caption area).
                let (icon, area) = match button {
                    WindowButton::Minimize => ("minus", WindowControlArea::Min),
                    WindowButton::Maximize if maximized => ("minimize", WindowControlArea::Max),
                    WindowButton::Maximize => ("maximize", WindowControlArea::Max),
                    WindowButton::Close => ("x", WindowControlArea::Close),
                };
                let base = div()
                    .id(button.id())
                    .group("window-control")
                    .flex()
                    .items_center()
                    .justify_center();
                // The button's look per desktop. Linux: libadwaita's window controls (`_header-bar.scss` @ 1.10.0), a
                // 34 px button holding a 24 px circle of the foreground at 10 %, 15 % hovered, 30 % pressed, around a
                // 16 px icon. Windows: a full-height caption button, filled while hovered, close in the danger colour.
                let look = match linux {
                    true => base.size(px(34.)).child(
                        div()
                            .id("circle")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(24.))
                            .rounded_full()
                            .bg(colors.foreground.opacity(0.1))
                            .group_hover("window-control", |s| {
                                s.bg(colors.foreground.opacity(0.15))
                            })
                            .group_active("window-control", |s| {
                                s.bg(colors.foreground.opacity(0.3))
                            })
                            .child(
                                parallax_icons::icon(icon)
                                    .size(px(16.))
                                    .color(colors.foreground),
                            ),
                    ),
                    false => base
                        .w(tokens.title_bar_height)
                        .h_full()
                        .hover(move |style| {
                            style.bg(match button {
                                WindowButton::Close => colors.danger,
                                WindowButton::Minimize | WindowButton::Maximize => {
                                    colors.secondary_hover
                                }
                            })
                        })
                        .child(
                            parallax_icons::icon(icon)
                                .size(cx.theme().size.nav.icon_size * 0.75)
                                .color(colors.foreground),
                        ),
                };
                look.when(cfg!(target_os = "windows"), |this| {
                    this.window_control_area(area)
                })
                .when(linux, |this| {
                    this.on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        match button {
                            WindowButton::Minimize => window.minimize_window(),
                            WindowButton::Maximize => window.zoom_window(),
                            WindowButton::Close => window.remove_window(),
                        }
                    })
                })
            }))
            .into_any_element(),
    )
}

/// The title bar strip: its fill (`tokens.title_bar_fill`), a drag region, the window controls; `children` sit in the
/// drag region.
/// Its press state is keyed by the scaffold's `id`, so two scaffolds' bars never share it.
pub(crate) fn title_bar(
    id: &ElementId,
    tokens: &ScaffoldTokens,
    children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let press = window.use_keyed_state((id.clone(), "title-bar"), cx, |_, _| Press::Idle);
    let children_bounds = window.use_keyed_state((id.clone(), "title-bar-children"), cx, |_, _| {
        Vec::<Bounds<Pixels>>::new()
    });
    let layout = button_layout(cx);
    let start = controls(layout.left, tokens, window, cx);
    let end = controls(layout.right, tokens, window, cx);
    let is_linux = cfg!(target_os = "linux");
    let is_macos = cfg!(target_os = "macos");
    // macOS keeps its traffic lights on the left; elsewhere the bar's own padding.
    let start_padding: Pixels = match is_macos {
        true => tokens.traffic_light_inset,
        false => tokens.title_bar_padding,
    };
    let border = cx.theme().colors.border;
    let fill = match tokens.title_bar_fill {
        TitleBarFill::Ground => None,
        TitleBarFill::Bar => Some(cx.theme().material.bar),
    };
    // A fill reaches the window's top corners, which GPUI's rectangular clip would leave square.
    let corners = window_corner_radii(window, cx);
    div()
        .id("scaffold-title-bar")
        .when_some(fill, |this, fill| {
            this.material(fill)
                .rounded_tl(corners.top_left)
                .rounded_tr(corners.top_right)
        })
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .h(tokens.title_bar_height)
        .pl(start_padding)
        .when(is_linux, |this| this.pr(tokens.title_bar_padding))
        .border_b(tokens.title_bar_border_width)
        .border_color(border)
        // A double click on the bar itself (gpui-kit's `on_double_click` is a click of count 2); one that lands on a
        // `title_bar_child` (a button, a menu trigger) belongs to that control, so the click's position is checked
        // against the children's bounds.
        .on_click({
            let children_bounds = children_bounds.clone();
            move |event, window, cx| {
                let on_child = event.mouse_position().is_some_and(|position| {
                    children_bounds
                        .read(cx)
                        .iter()
                        .any(|bounds| bounds.contains(&position))
                });
                match (event.click_count() == 2 && !on_child, is_linux, is_macos) {
                    (true, true, _) => window.zoom_window(),
                    (true, false, true) => window.titlebar_double_click(),
                    (true, false, false) | (false, _, _) => {}
                }
            }
        })
        .on_mouse_down_out(window.listener_for(&press, |press, _, _, _| *press = Press::Idle))
        .on_mouse_down(
            MouseButton::Left,
            // A control that took the press (a button, a focusable select) prevents the default; its click must not
            // turn into a window move on the smallest motion.
            window.listener_for(&press, |press, _, window, _| {
                *press = match window.default_prevented() {
                    true => Press::Idle,
                    false => Press::MovesWindow,
                };
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            window.listener_for(&press, |press, _, _, _| *press = Press::Idle),
        )
        .on_mouse_move(window.listener_for(
            &press,
            |press, event: &gpui::MouseMoveEvent, window, _| {
                let moves =
                    *press == Press::MovesWindow && event.pressed_button == Some(MouseButton::Left);
                *press = Press::Idle;
                if moves {
                    window.start_window_move();
                }
            },
        ))
        .children(start)
        .child(
            div()
                .on_children_prepainted({
                    let children_bounds = children_bounds.clone();
                    move |bounds, _, cx| children_bounds.update(cx, |stored, _| *stored = bounds)
                })
                .id("scaffold-title-bar-drag")
                .flex()
                .flex_row()
                .items_center()
                .h_full()
                .flex_1()
                .min_w_0()
                .window_control_area(WindowControlArea::Drag)
                .when(is_linux, |this| {
                    this.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position)
                    })
                })
                .children(children),
        )
        .children(end)
        .into_any_element()
}
