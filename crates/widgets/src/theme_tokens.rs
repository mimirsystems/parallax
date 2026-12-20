// Ported from longbridge/gpui-kit crates/base/src/theme_tokens.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: serde/JsonSchema, the spacing scale (widgets read sizes per control instead; the type ramp is
// theme_text.rs), the font families (`.SystemUIFont`, a per-OS mono font: a platform default picked silently).
// Added: hover and active roles, danger, overlay scrim, control metrics, the touch-target minimum, motion and
// material rows.

//! The theme's token groups: plain data, read by every widget. How to add a token: docs/widgets-theme.md.

use std::time::Duration;

use gpui::{BackdropMaterial, BoxShadow, Hsla, Pixels, Styled, hsla, point, px, transparent_black};
use parallax_motion::{Curves, ReduceMotion, Spring, Timing, Transition};

use crate::{glass::GlassTokens, text_field::CursorBlink};

/// Colour roles. Widgets name a role, never a colour; a preset fills every role.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ColorTokens {
    /// The window's background.
    pub background: Hsla,
    /// Text and icons on `background`.
    pub foreground: Hsla,
    /// Raised surfaces: popovers, menus, dialogs, sheets.
    pub surface: Hsla,
    /// Text on `surface`.
    pub surface_foreground: Hsla,
    /// The main action.
    pub primary: Hsla,
    /// Text and icons on `primary`.
    pub primary_foreground: Hsla,
    /// `primary` under a hovering pointer.
    pub primary_hover: Hsla,
    /// `primary` while pressed.
    pub primary_active: Hsla,
    /// A quieter action.
    pub secondary: Hsla,
    /// Text and icons on `secondary`.
    pub secondary_foreground: Hsla,
    /// `secondary` under a hovering pointer.
    pub secondary_hover: Hsla,
    /// `secondary` while pressed.
    pub secondary_active: Hsla,
    /// Quiet backgrounds (disabled controls, tracks) and their text.
    pub muted: Hsla,
    /// Text on `muted`.
    pub muted_foreground: Hsla,
    /// What a pointer or focus lights up (a ghost button's hover, a menu row).
    pub accent: Hsla,
    /// Text and icons on `accent`.
    pub accent_foreground: Hsla,
    /// Destructive actions and errors.
    pub danger: Hsla,
    /// Text and icons on `danger`.
    pub danger_foreground: Hsla,
    /// `danger` under a hovering pointer.
    pub danger_hover: Hsla,
    /// `danger` while pressed.
    pub danger_active: Hsla,
    /// Lines around controls and surfaces.
    pub border: Hsla,
    /// A text field's outline.
    pub input: Hsla,
    /// The focus ring.
    pub ring: Hsla,
    /// The scrim behind a modal overlay (dialog, sheet).
    pub overlay: Hsla,
    /// Behind selected text: translucent, painted under the glyphs.
    pub selection: Hsla,
    /// The colour of drop shadows.
    pub shadow: Hsla,
}

impl ColorTokens {
    /// The neutral light palette: gpui-base's default light palette (itself gpui-component's Default Light).
    pub const NEUTRAL_LIGHT: ColorTokens = ColorTokens {
        background: hsla(0., 0., 1., 1.),
        foreground: hsla(0., 0., 0.039, 1.),
        surface: hsla(0., 0., 1., 1.),
        surface_foreground: hsla(0., 0., 0.039, 1.),
        primary: hsla(0., 0., 0.09, 1.),
        primary_foreground: hsla(0., 0., 0.98, 1.),
        primary_hover: hsla(0., 0., 0.2, 1.),
        primary_active: hsla(0., 0., 0.28, 1.),
        secondary: hsla(0., 0., 0.961, 1.),
        secondary_foreground: hsla(0., 0., 0.09, 1.),
        secondary_hover: hsla(0., 0., 0.92, 1.),
        secondary_active: hsla(0., 0., 0.898, 1.),
        muted: hsla(0., 0., 0.961, 1.),
        muted_foreground: hsla(0., 0., 0.451, 1.),
        accent: hsla(0., 0., 0.961, 1.),
        accent_foreground: hsla(0., 0., 0.09, 1.),
        danger: hsla(0., 0.842, 0.602, 1.),
        danger_foreground: hsla(0., 0., 0.98, 1.),
        danger_hover: hsla(0., 0.842, 0.55, 1.),
        danger_active: hsla(0., 0.842, 0.5, 1.),
        border: hsla(0., 0., 0.898, 1.),
        input: hsla(0., 0., 0.898, 1.),
        ring: hsla(0., 0., 0.639, 1.),
        overlay: hsla(0., 0., 0., 0.5),
        // gpui-base's rgb(0x55a0fc) at 0.3.
        selection: hsla(0.5917, 0.968, 0.661, 0.3),
        shadow: hsla(0., 0., 0., 0.1),
    };

    /// The neutral dark palette: gpui-base's default dark palette.
    pub const NEUTRAL_DARK: ColorTokens = ColorTokens {
        background: hsla(0., 0., 0.039, 1.),
        foreground: hsla(0., 0., 0.98, 1.),
        surface: hsla(0., 0., 0.07, 1.),
        surface_foreground: hsla(0., 0., 0.98, 1.),
        primary: hsla(0., 0., 0.98, 1.),
        primary_foreground: hsla(0., 0., 0.09, 1.),
        primary_hover: hsla(0., 0., 0.88, 1.),
        primary_active: hsla(0., 0., 0.8, 1.),
        secondary: hsla(0., 0., 0.149, 1.),
        secondary_foreground: hsla(0., 0., 0.98, 1.),
        secondary_hover: hsla(0., 0., 0.2, 1.),
        secondary_active: hsla(0., 0., 0.24, 1.),
        muted: hsla(0., 0., 0.149, 1.),
        muted_foreground: hsla(0., 0., 0.639, 1.),
        accent: hsla(0., 0., 0.149, 1.),
        accent_foreground: hsla(0., 0., 0.98, 1.),
        danger: hsla(0., 0.906, 0.708, 1.),
        danger_foreground: hsla(0., 0., 0.09, 1.),
        danger_hover: hsla(0., 0.906, 0.65, 1.),
        danger_active: hsla(0., 0.906, 0.6, 1.),
        border: hsla(0., 0., 0.149, 1.),
        input: hsla(0., 0., 47. / 255., 1.),
        ring: hsla(0., 0., 0.451, 1.),
        overlay: hsla(0., 0., 0., 0.6),
        // gpui-base's rgb(0x1d4ed8) at 0.3.
        selection: hsla(0.6215, 0.763, 0.48, 0.3),
        shadow: hsla(0., 0., 0., 0.4),
    };
}

/// How big a control is: one row of [`SizeTokens::controls`] each, in this order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// The compact row.
    Small,
    /// The default row.
    #[default]
    Medium,
    /// The roomy row.
    Large,
}

/// A control size's metrics: its visible height, inner padding, gap between children and icon size (its label's text
/// is `theme.text.control(size)`). An app changes a copy of a preset's (`theme.size.control(size)`), so a new field is
/// not a break.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ControlMetrics {
    /// The control's visible height (its hit area is still at least `SizeTokens::min_touch_target`).
    pub height: Pixels,
    /// Space between the control's edge and its content, left and right.
    pub padding_x: Pixels,
    /// Space between the control's children (an icon and its label).
    pub gap: Pixels,
    /// The box of an icon beside the label (a button's `Icon` part, a select's caret).
    pub icon_size: Pixels,
}

/// Sizes: control metrics per [`ControlSize`], the touch-target minimum, lines and overlay spacing.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SizeTokens {
    /// Small, medium and large, in [`ControlSize`] order. Read with [`SizeTokens::control`].
    pub controls: [ControlMetrics; 3],
    /// The smallest box a control takes so a finger can hit it: crates/platform's behaviour table row
    /// (`Behaviour::min_touch_target`, Material's 48, Cupertino's 44, macOS's 36). The visible control may be smaller;
    /// the rest is transparent hit area, as Flutter's `MaterialTapTargetSize.padded`.
    pub min_touch_target: Pixels,
    /// Border width of outlined controls and surfaces.
    pub border_width: Pixels,
    /// The focus ring's width.
    pub focus_ring_width: Pixels,
    /// Gap between a trigger and the popup it opens.
    pub overlay_offset: Pixels,
    /// Distance a popup keeps from the window edge (gpui-base's `WINDOW_MARGIN`).
    pub overlay_margin: Pixels,
    /// Inner padding of popovers, menus and dialogs.
    pub overlay_padding: Pixels,
    /// Check boxes, radios, switches and sliders: small, medium and large, in [`ControlSize`] order. Read with
    /// [`SizeTokens::toggle`].
    pub toggles: [ToggleMetrics; 3],
    /// The tallest a select's or combobox's list grows before it scrolls (gpui-kit's 20 rem menu).
    pub list_max_height: Pixels,
    /// The widest a menu grows before its labels truncate (gpui-kit's 31.25 rem).
    pub menu_max_width: Pixels,
    /// The tallest a menu grows before it scrolls, room allowing (gpui-kit's 28.125 rem).
    pub menu_max_height: Pixels,
    /// The widest a tooltip grows before its text wraps (gpui-kit's 200 px tooltip).
    pub tooltip_max_width: Pixels,
    /// Dialog and sheet sizes.
    pub dialogs: DialogMetrics,
    /// App bars, tab bars, tabs and segmented controls (docs/widgets-navigation.md).
    pub nav: NavMetrics,
}

/// Dialog and sheet sizes (dialog.rs); each still fits the window's visible area.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct DialogMetrics {
    /// A centred dialog's width (gpui-kit component `Dialog`'s 448 px).
    pub width: Pixels,
    /// A side sheet's width (gpui-kit component `Sheet`'s 350 px).
    pub sheet_size: Pixels,
    /// The widest a top or bottom sheet grows, centred beyond it (Flutter Material 3 `BottomSheet`'s 640 px).
    pub sheet_max_width: Pixels,
}

/// How a bottom tab bar sits on the screen (tab_bar.rs); a rail is always docked. To add a shape: a variant and its
/// arm in the tab bar's layout.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum TabBarShape {
    /// Edge to edge, down through the bottom safe area (Material's navigation bar, iOS before 26).
    Docked,
    /// A capsule as wide as its items, centred, `margin` above the screen's bottom edge whatever the safe area
    /// (iOS 26's floating bar). Each item is `item_width` wide and sits `inset` inside the capsule.
    Floating {
        /// The gap under the capsule, to the screen's bottom edge.
        margin: Pixels,
        /// Each item's width.
        item_width: Pixels,
        /// The gap between the capsule and its items.
        inset: Pixels,
    },
}

/// The sizes of the navigation chrome (app_bar.rs, tab_bar.rs, tabs.rs, segmented.rs). Heights are the visible bar,
/// without the safe area the bar adds below or above it; each item's hit area is still at least `min_touch_target`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct NavMetrics {
    /// An app bar's toolbar row (Material's 56 px small top app bar; iOS's is 44).
    pub app_bar_height: Pixels,
    /// The large title's row under it while expanded (iOS's 52 px `prefersLargeTitles` row).
    pub large_title_height: Pixels,
    /// Whether the toolbar title is centred (iOS) or sits at the start after the leading item (Material).
    pub center_title: bool,
    /// A bottom tab bar's height (Material's 80 px navigation bar; iOS's is 49) and a navigation rail's width
    /// (Material's 80).
    pub tab_bar_height: Pixels,
    /// Whether the bottom tab bar is docked to the edge or floats as a capsule.
    pub tab_bar_shape: TabBarShape,
    /// A navigation rail's width.
    pub rail_width: Pixels,
    /// A collapsed wide navigation rail's width (Material 3 Expressive's 96, `NavigationRailCollapsedTokens`).
    pub wide_rail_width: Pixels,
    /// An expanded wide navigation rail's width (Material 3 Expressive's 220 least width,
    /// `NavigationRailExpandedTokens.ContainerWidthMinimum`).
    pub wide_rail_expanded_width: Pixels,
    /// A tab bar item's icon box (Material's 24 px icons; its label is `theme.text.caption`).
    pub icon_size: Pixels,
    /// The pill behind a selected tab bar item's icon (Material 3's 64 × 32 active indicator).
    pub item_indicator_width: Pixels,
    /// The selected item's pill height.
    pub item_indicator_height: Pixels,
    /// A tab bar item's badge: its height and least width (Material 3's 16 px large badge).
    pub badge_size: Pixels,
    /// A tab's height in a tab row (Material's 48) and the selected tab's underline thickness (Material 3's 3).
    pub tab_height: Pixels,
    /// The selected tab's underline thickness.
    pub tab_indicator_thickness: Pixels,
    /// A segmented control's height (iOS's 32) and the gap between its track and the sliding thumb (iOS's 2).
    pub segmented_height: Pixels,
    /// The gap between a segmented control's track and its thumb.
    pub segmented_inset: Pixels,
}

impl NavMetrics {
    /// The neutral preset: Material 3's sizes where it has one, iOS's large title and segmented control.
    pub const NEUTRAL: NavMetrics = NavMetrics {
        app_bar_height: px(56.),
        large_title_height: px(52.),
        center_title: false,
        tab_bar_height: px(80.),
        tab_bar_shape: TabBarShape::Docked,
        rail_width: px(80.),
        wide_rail_width: px(96.),
        wide_rail_expanded_width: px(220.),
        icon_size: px(24.),
        item_indicator_width: px(64.),
        item_indicator_height: px(32.),
        badge_size: px(16.),
        tab_height: px(48.),
        tab_indicator_thickness: px(3.),
        segmented_height: px(32.),
        segmented_inset: px(2.),
    };
}

/// The visible sizes of the toggles (checkbox.rs, radio.rs, switch.rs, slider.rs); each control's hit area is still at
/// least `min_touch_target`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ToggleMetrics {
    /// A check box's or radio's box.
    pub indicator: Pixels,
    /// A check box's mark and a radio's dot.
    pub mark: Pixels,
    /// The line width of a check box's tick and dash.
    pub mark_stroke: Pixels,
    /// A switch's track.
    pub switch_width: Pixels,
    /// A switch's track height.
    pub switch_height: Pixels,
    /// Gap between a switch's track and its thumb.
    pub switch_inset: Pixels,
    /// A slider's track thickness.
    pub slider_track: Pixels,
    /// A slider thumb's diameter.
    pub slider_thumb: Pixels,
}

impl SizeTokens {
    /// The metrics of `size`.
    pub fn control(&self, size: ControlSize) -> ControlMetrics {
        // The variants are the array's indices, in order.
        self.controls[size as usize]
    }

    /// The toggle sizes of `size`.
    pub fn toggle(&self, size: ControlSize) -> ToggleMetrics {
        // The variants are the array's indices, in order.
        self.toggles[size as usize]
    }

    /// The neutral preset's sizes with `min_touch_target` from the platform behaviour row.
    pub const fn neutral(min_touch_target: Pixels) -> Self {
        SizeTokens {
            controls: [
                ControlMetrics {
                    height: px(28.),
                    padding_x: px(10.),
                    gap: px(6.),
                    icon_size: px(14.),
                },
                ControlMetrics {
                    height: px(36.),
                    padding_x: px(16.),
                    gap: px(8.),
                    icon_size: px(16.),
                },
                ControlMetrics {
                    height: px(44.),
                    padding_x: px(20.),
                    gap: px(8.),
                    icon_size: px(18.),
                },
            ],
            min_touch_target,
            border_width: px(1.),
            focus_ring_width: px(2.),
            overlay_offset: px(4.),
            overlay_margin: px(8.),
            overlay_padding: px(12.),
            // gpui-component's sizes (switch.rs:205-214): 28 × 16, 36 × 20 and 44 × 24 switches; boxes, marks and
            // slider parts scaled to match.
            toggles: [
                toggle(14., 6., 2., 28., 16., 2., 4., 12.),
                toggle(16., 8., 2., 36., 20., 2., 6., 16.),
                toggle(20., 10., 2.5, 44., 24., 2., 8., 20.),
            ],
            list_max_height: px(320.),
            menu_max_width: px(500.),
            menu_max_height: px(450.),
            tooltip_max_width: px(200.),
            dialogs: DialogMetrics {
                width: px(448.),
                sheet_size: px(350.),
                sheet_max_width: px(640.),
            },
            nav: NavMetrics::NEUTRAL,
        }
    }
}

#[allow(clippy::too_many_arguments)]
const fn toggle(
    indicator: f32,
    mark: f32,
    mark_stroke: f32,
    switch_width: f32,
    switch_height: f32,
    switch_inset: f32,
    slider_track: f32,
    slider_thumb: f32,
) -> ToggleMetrics {
    ToggleMetrics {
        indicator: px(indicator),
        mark: px(mark),
        mark_stroke: px(mark_stroke),
        switch_width: px(switch_width),
        switch_height: px(switch_height),
        switch_inset: px(switch_inset),
        slider_track: px(slider_track),
        slider_thumb: px(slider_thumb),
    }
}

/// Corner radii.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RadiusTokens {
    /// Small parts: check boxes, menu and option rows, tabs.
    pub sm: Pixels,
    /// Controls: buttons, text fields, tooltips, segmented controls.
    pub md: Pixels,
    /// Surfaces: cards, dialogs, menus, popovers, lists, toasts.
    pub lg: Pixels,
    /// Pills and circles: switches, slider thumbs, badges, avatars, progress bars.
    pub full: Pixels,
}

impl RadiusTokens {
    /// gpui-base's default radii.
    pub const NEUTRAL: RadiusTokens = RadiusTokens {
        sm: px(3.),
        md: px(6.),
        lg: px(8.),
        full: px(9999.),
    };
}

/// Drop shadows by elevation.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ShadowTokens {
    /// Slightly raised: cards, tooltips, a segmented thumb.
    pub sm: Vec<BoxShadow>,
    /// Floating: menus, popovers, select lists.
    pub md: Vec<BoxShadow>,
    /// Above everything: dialogs, toasts.
    pub lg: Vec<BoxShadow>,
}

impl ShadowTokens {
    /// gpui-base's three elevations in `color`.
    pub fn elevations(color: Hsla) -> Self {
        Self {
            sm: vec![box_shadow(0., 1., 2., 0., color)],
            md: vec![box_shadow(0., 4., 8., -2., color)],
            lg: vec![box_shadow(0., 12., 24., -4., color)],
        }
    }
}

fn box_shadow(x: f32, y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// How widgets move: parallax-motion transitions for opening, closing and hover, and how they answer the OS
/// reduce-motion setting. Widgets animate with a `parallax_motion::Motion` (`MotionKind::Motion`), whose
/// reduce-motion row is `Reduced::Jump`: under reduced motion every open, close and hover lands at once.
#[derive(Clone)]
#[non_exhaustive]
pub struct MotionTokens {
    /// A popup, popover or dialog appearing.
    pub open: Transition,
    /// A popup, popover or dialog going away.
    pub close: Transition,
    /// A dialog's or sheet's appearing and going away, where it differs from a popup's: GNOME springs its dialogs but
    /// reveals popovers on a timed curve. `None`: dialogs use `open` and `close` like every popup.
    pub dialog: Option<Transition>,
    /// A bottom sheet settling at a detent after a drag or `Modals::snap_to`, from the release velocity.
    pub sheet: Transition,
    /// A control's colour following the pointer.
    pub hover: Transition,
    /// A switch's or slider's thumb moving to its new value (a drag follows the finger without it).
    pub toggle: Transition,
    /// A shape or size change that follows a press or a toggle at once: a button group's pressed item growing, a
    /// floating toolbar collapsing into its FAB (Material's `FastSpatial` spring, damping ratio 0.6, stiffness 800).
    pub fast_spatial: Transition,
    /// A time dial's hand turning to a picked value or the other mode (Flutter's `_kDialAnimateDuration`, 200 ms on
    /// `standardEasing`, time_picker.dart @ 3.50.1; no look changes it yet).
    pub dial: Transition,
    /// A selection indicator moving to the new item: a tab's underline, a segmented control's thumb, a tab bar's
    /// pill (Material's 300 ms emphasized tab indicator; iOS's segment thumb is a spring of about the same length).
    pub indicator: Transition,
    /// An app bar's scrolled-under tint and its toolbar title fading in as the large title collapses.
    pub bar: Transition,
    /// Whether widgets follow the OS (`System`), always reduce or never do.
    pub reduce_motion: ReduceMotion,
    /// How long the pointer or keyboard focus rests on a trigger before its tooltip shows (gpui-base's
    /// `TooltipDefaults::show_delay`).
    pub tooltip_show_delay: Duration,
    /// How long a tooltip stays after the pointer leaves; entering another trigger meanwhile switches at once
    /// (gpui-base's `TooltipDefaults::grace_period`).
    pub tooltip_grace_period: Duration,
    /// How long a tooltip a long press showed stays after the finger lifts (Flutter's `Tooltip` show duration).
    pub tooltip_touch_duration: Duration,
    /// How long after a finger went down a mouse press still counts as that finger's tap (the emulated mouse events of a
    /// tap, a double tap included, arrive within twice GPUI's multi-tap interval).
    pub touch_press_memory: Duration,
    /// A swiped row settling open, closed or off its edge after the finger lifts (keeps the fling's velocity).
    pub swipe: Transition,
    /// A refresh indicator moving to where it rests while refreshing (Flutter's `_kIndicatorSnapDuration`).
    pub refresh_snap: Transition,
    /// A refresh indicator going away when the refresh is done or cancelled (`_kIndicatorScaleDuration`).
    pub refresh_dismiss: Transition,
    /// A scroll view going to its top when the status bar is tapped (iOS): Flutter's `Scaffold.handleStatusBarTap`.
    pub scroll_to_top: Transition,
    /// A focused text field's caret blink (gpui-base's `CursorBlink`): `CursorBlink::Steady` for none.
    pub caret_blink: CursorBlink,
}

impl MotionTokens {
    /// The neutral preset: short timed fades (Material's 150 ms in, 75–100 ms out), following the OS; gpui-base's
    /// tooltip delays (500 ms to show, 300 ms grace), Flutter's 1.5 s touch tooltip and its 500 ms caret blink.
    pub fn neutral() -> Self {
        MotionTokens {
            open: Timing::new(Duration::from_millis(150), Curves::EASE_OUT).into(),
            close: Timing::new(Duration::from_millis(100), Curves::EASE_IN).into(),
            dialog: None,
            // A critically damped spring that never overshoots, as UIKit's sheet and gorhom's
            // (`overshootClamping`) settle; it keeps the release velocity.
            sheet: Spring {
                overshoot_clamping: true,
                ..Spring::with_duration(Duration::from_millis(300), 1.)
            }
            .into(),
            hover: Timing::new(Duration::from_millis(100), Curves::EASE).into(),
            toggle: Timing::new(Duration::from_millis(150), Curves::EASE_OUT).into(),
            // The same short timed move as `toggle`: the neutral look does not bounce; Material's spring is a look's.
            fast_spatial: Timing::new(Duration::from_millis(150), Curves::EASE_OUT).into(),
            // Flutter's dial turn: `_kDialAnimateDuration` on `standardEasing` (`Curves.fastOutSlowIn`).
            dial: Timing::new(Duration::from_millis(200), Curves::FAST_OUT_SLOW_IN).into(),
            indicator: Timing::new(Duration::from_millis(250), Curves::EASE_OUT).into(),
            bar: Timing::new(Duration::from_millis(150), Curves::EASE).into(),
            reduce_motion: ReduceMotion::System,
            tooltip_show_delay: Duration::from_millis(500),
            tooltip_grace_period: Duration::from_millis(300),
            tooltip_touch_duration: Duration::from_millis(1500),
            touch_press_memory: gpui::GestureTuning::default().multi_tap_interval * 2,
            swipe: Spring::SNAPPY.into(),
            refresh_snap: Timing::new(Duration::from_millis(150), Curves::EASE_OUT).into(),
            refresh_dismiss: Timing::new(Duration::from_millis(200), Curves::EASE_IN).into(),
            // Flutter's scaffold.dart `handleStatusBarTap` @ 3.50.1: `animateTo(0.0, duration: 1000 ms, curve:
            // Curves.easeOutCirc)`: a long, fast-starting glide, so a long way up still reads as one move.
            scroll_to_top: Timing::new(Duration::from_millis(1000), Curves::EASE_OUT_CIRC).into(),
            caret_blink: CursorBlink::default(),
        }
    }
}

/// What a surface is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Material {
    /// One opaque or translucent colour.
    Solid(Hsla),
    /// Glass or frost drawn from what is behind the surface (fork patch 0150, docs/material.md). How much of it
    /// draws is the window's material tier; the Solid tier, a GPU that draws no backdrops and reduced transparency
    /// draw its `fallback` colour.
    Backdrop(BackdropMaterial),
}

impl Material {
    /// The colour the surface shows at its plainest: a solid's colour, a backdrop's fallback.
    pub fn fill(self) -> Hsla {
        match self {
            Material::Solid(tint) => tint,
            Material::Backdrop(material) => material.fallback,
        }
    }

    /// The colour painted as the surface's background: a solid's colour, none for a backdrop, which paints itself
    /// (an app bar's scrolled-under tint fades in over it from here).
    pub fn background(self) -> Hsla {
        match self {
            Material::Solid(tint) => tint,
            Material::Backdrop(_) => transparent_black(),
        }
    }

    /// The house finish over `colour`: the owner's glass shader's `GLASS` row, its milk tinted toward `colour`,
    /// which is also what the Solid tier draws.
    pub const fn frosted(colour: Hsla) -> Self {
        Material::Backdrop(BackdropMaterial::glass().tint(colour).fallback(colour))
    }
}

/// Paints a surface with its theme material, so an app's own surface wears the same solid or glass as the widgets':
///
/// ```ignore
/// use parallax::prelude::*;
///
/// div().material(cx.theme().material.bar).p_3().child("A bar")
/// ```
pub trait MaterialExt: Styled + Sized {
    /// `material` as this element's surface: a solid as its background, a backdrop as GPUI's `Style.backdrop`.
    fn material(self, material: Material) -> Self {
        match material {
            Material::Solid(tint) => self.bg(tint),
            Material::Backdrop(material) => self.backdrop(material),
        }
    }
}

impl<E: Styled> MaterialExt for E {}

/// Materials by surface role: every surface widget paints its role, so a look changes a role once for every widget
/// that shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MaterialTokens {
    /// A centred dialog and the default for raised surfaces a role below does not name.
    pub surface: Material,
    /// The scrim behind a modal overlay.
    pub scrim: Material,
    /// App bars and tab bars at rest (an app bar tints over it while content scrolls under it).
    pub bar: Material,
    /// Sheets: a dialog presented from an edge.
    pub sheet: Material,
    /// Menus and select lists.
    pub menu: Material,
    /// Popovers and date picker popups.
    pub popover: Material,
    /// Tooltips.
    pub tooltip: Material,
    /// A neutral toast (a toast with a status paints its status colour).
    pub toast: Material,
    /// A sidebar or navigation rail beside content (for apps and looks; no widget draws one yet).
    pub sidebar: Material,
    /// The lens over a control: a slider's thumb, a segmented control's thumb.
    pub control: Material,
    /// What a look does with its glass besides drawing it: merging, glow, morph, sheet detents, scroll edge and
    /// indicator stretch (docs/widgets-glass.md).
    pub glass: GlassTokens,
}

impl MaterialTokens {
    /// The neutral preset's materials: the house frosted finish over each raised surface and bar (each `solid`
    /// role's colour, so the Solid tier looks as `solid` does), the scrim and control thumbs solid.
    pub const fn frosted(colors: &ColorTokens) -> Self {
        let solid = Self::solid(colors);
        MaterialTokens {
            surface: Material::frosted(colors.surface),
            bar: Material::frosted(colors.background),
            sheet: Material::frosted(colors.surface),
            menu: Material::frosted(colors.surface),
            popover: Material::frosted(colors.surface),
            tooltip: Material::frosted(colors.surface),
            toast: Material::frosted(colors.foreground),
            sidebar: Material::frosted(colors.background),
            ..solid
        }
    }

    /// Solid tints of the palette: `surface` for raised surfaces, `overlay` for the scrim, `background` for bars,
    /// the sidebar and control thumbs, `foreground` for a neutral toast (Material's inverse snack bar).
    pub const fn solid(colors: &ColorTokens) -> Self {
        let raised = Material::Solid(colors.surface);
        let ground = Material::Solid(colors.background);
        MaterialTokens {
            surface: raised,
            scrim: Material::Solid(colors.overlay),
            bar: ground,
            sheet: raised,
            menu: raised,
            popover: raised,
            tooltip: raised,
            toast: Material::Solid(colors.foreground),
            sidebar: ground,
            control: ground,
            glass: GlassTokens::NEUTRAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// gpui-base's `default_colors_are_the_light_palette_and_both_palettes_are_readable`, minus the `Default`
    /// row (there is no default palette: the app picks one).
    #[test]
    fn both_palettes_are_readable() {
        let rows = [
            ("light", ColorTokens::NEUTRAL_LIGHT),
            ("dark", ColorTokens::NEUTRAL_DARK),
        ];
        for (name, colors) in rows {
            let contrast = (colors.foreground.l - colors.background.l).abs();
            assert!(contrast > 0.9, "{name}: foreground on background");
            let on_primary = (colors.primary_foreground.l - colors.primary.l).abs();
            assert!(on_primary > 0.8, "{name}: text on primary");
            assert_eq!(colors.primary.a, 1., "{name}: primary is opaque");
        }
        assert_eq!(ColorTokens::NEUTRAL_LIGHT.background.l, 1.);
    }

    #[test]
    fn control_rows_follow_the_size_order() {
        let sizes = SizeTokens::neutral(px(48.));
        let heights = [ControlSize::Small, ControlSize::Medium, ControlSize::Large]
            .map(|size| sizes.control(size).height);
        assert_eq!(heights, [px(28.), px(36.), px(44.)]);
    }

    /// The neutral preset's materials (owner: the house frosted finish by default): (role, frosted or solid). Every
    /// role falls back to its `solid` colour, so a GPU that draws no backdrops shows the solid preset.
    #[test]
    fn neutral_materials_frost_raised_surfaces_and_fall_back_to_solid() {
        let colors = ColorTokens::NEUTRAL_DARK;
        let (frosted, solid) = (
            MaterialTokens::frosted(&colors),
            MaterialTokens::solid(&colors),
        );
        let rows = [
            ("surface", frosted.surface, solid.surface, true),
            ("scrim", frosted.scrim, solid.scrim, false),
            ("bar", frosted.bar, solid.bar, true),
            ("sheet", frosted.sheet, solid.sheet, true),
            ("menu", frosted.menu, solid.menu, true),
            ("popover", frosted.popover, solid.popover, true),
            ("tooltip", frosted.tooltip, solid.tooltip, true),
            ("toast", frosted.toast, solid.toast, true),
            ("sidebar", frosted.sidebar, solid.sidebar, true),
            ("control", frosted.control, solid.control, false),
        ];
        for (role, material, solid, glass) in rows {
            assert_eq!(matches!(material, Material::Backdrop(_)), glass, "{role}");
            assert_eq!(
                material.fill(),
                solid.fill(),
                "{role}: the Solid tier's colour"
            );
            let expected = match glass {
                true => transparent_black(),
                false => solid.fill(),
            };
            assert_eq!(
                material.background(),
                expected,
                "{role}: the background it paints"
            );
        }
    }

    /// A material on an element (G30, G14's paint half): a solid is its background, a backdrop is GPUI's
    /// `Style.backdrop` with no background of its own. (name, material, background, backdrop)
    #[test]
    fn a_material_paints_as_a_background_or_a_backdrop() {
        let colour = hsla(0.5, 0.5, 0.5, 1.);
        let glass = BackdropMaterial::glass();
        let rows = [
            ("solid", Material::Solid(colour), Some(colour), None),
            (
                "backdrop",
                Material::Backdrop(glass),
                None,
                Some(gpui::Backdrop::Material(glass)),
            ),
        ];
        for (name, material, background, backdrop) in rows {
            let style = crate::StateStyle::default()
                .material(material)
                .into_refinement();
            assert_eq!(style.background, background.map(Into::into), "{name}");
            assert_eq!(style.backdrop, backdrop, "{name}");
        }
    }
}
