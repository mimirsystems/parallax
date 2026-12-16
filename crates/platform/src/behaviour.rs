// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7): the per-TargetPlatform
// defaults of (under packages/flutter/lib/src/) widgets/scroll_configuration.dart,
// widgets/feedback.dart, widgets/text_selection.dart, cupertino/picker.dart, material/app.dart, material/constants.dart,
// cupertino/constants.dart; Android's touch slop from engine/src/flutter/shell/platform/android/io/flutter/embedding/
// android/FlutterView.java; the desktop embedders' missing touch slop from engine/src/flutter/shell/platform/embedder/
// embedder.h; desktop tap targets read from material/theme_data.dart; the browser OS detection of
// engine/src/flutter/lib/web_ui/lib/ui_web/src/ui_web/browser_detection.dart and foundation/_platform_web.dart; the
// text selection rules of widgets/text_selection.dart (TextSelectionGestureDetectorBuilder,
// TextSelectionGestureDetector, TextSelectionOverlay), material/text_selection.dart (_kHandleSize) and
// material/magnifier.dart (TextMagnifier.adaptiveMagnifierConfiguration); the max length enforcement of
// services/text_formatter.dart (LengthLimitingTextInputFormatter.getDefaultMaxLengthEnforcement); the named densities,
// their 4 px interval and the per-platform default of material/theme_data.dart (VisualDensity).
// Ledger rows: third_party/flutter/PORTED.md.
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Target → platform behaviour: Flutter's `TargetPlatform` defaults as one table. How to read, extend and override
//! it: `docs/behaviour.md`.

#![allow(
    non_upper_case_globals,
    reason = "Flutter's constant names, kept so Flutter changes diff in"
)]

/// GPUI's haptic kinds (Flutter's `HapticFeedback` calls), the one type the table's haptics rows hold.
pub use gpui::Haptic;
use gpui::{
    GestureTuning, Pixels, PointerDevice, ScrollDecelerationRate, ScrollPhysics, TouchDragKind,
    VelocityTrackerKind, px, slops,
};

use parallax_motion::{
    PageTransition, PageTransitions,
    navigator::{BackGestureStyle, EdgeSwipe},
};

use crate::{Error, Target, device_input::DeviceInput};

// Flutter's gesture constants (gestures/constants.dart), slop rules (`gpui::slops`) and scroll physics
// (`gpui::ScrollPhysics`) are GPUI's, the one copy; this table holds only what Flutter picks per platform.

// material/constants.dart and cupertino/constants.dart.
/// Material's smallest tap target for a touch, 48 logical pixels.
pub const kMinInteractiveDimension: Pixels = px(48.0);
/// Cupertino's smallest tap target for a touch, 44 logical pixels.
pub const kMinInteractiveDimensionCupertino: Pixels = px(44.0);
/// Apple's minimum touch hit area on macOS 27, 36 pt on each axis ("Bring Touch to your Mac app",
/// <https://developer.apple.com/videos/play/tech-talks/111468/>, "Expand hit targets for touch"). Flutter has no macOS
/// touch value (its 44 is Cupertino's, for iOS).
pub const APPLE_MACOS_MIN_TOUCH_TARGET: Pixels = px(36.0);

/// What a scrollable shows past its edge: GPUI's `Overscroll` (bounce, Material 3's stretch, Material 2's glow, or a
/// hard stop), the one copy, re-exported so a row reads as data.
pub use gpui::overscroll::Overscroll;

/// What several fingers on one scroll view do to it: GPUI's own type, re-exported so a row reads as data.
pub use gpui::MultitouchDragStrategy;

/// How a device is mainly pointed at: a touch screen or a fine pointer (mouse, trackpad). Read once at start (the
/// row's, filled from the device by [`device_behaviour`]), never re-chosen when a hybrid laptop switches between touch and mouse, so nothing reflows mid-use (owner
/// decision, 2026-12-08). Picks the row's [`VisualDensity`] ([`PrimaryInput::density`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PrimaryInput {
    /// A touch screen first: phones and tablets.
    Touch,
    /// A mouse or trackpad first: desktops and laptops.
    FinePointer,
}

impl PrimaryInput {
    /// `VisualDensity.defaultDensityForPlatform`, keyed by what Flutter's switch stands for: mobile platforms
    /// (touch) get `standard`, desktop platforms (a fine pointer) `compact`.
    pub const fn density(self) -> VisualDensity {
        // Input → density. Add a row with a new input.
        match self {
            PrimaryInput::Touch => VisualDensity::Standard,
            PrimaryInput::FinePointer => VisualDensity::Compact,
        }
    }
}

/// Flutter's named `VisualDensity` values: how much room a layout gives, in whole steps of
/// [`VisualDensity::INTERVAL`] (Flutter's horizontal and vertical are equal in each named density).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualDensity {
    /// `VisualDensity.standard`: (0, 0).
    Standard,
    /// `VisualDensity.comfortable`: (-1, -1).
    Comfortable,
    /// `VisualDensity.compact`: (-2, -2).
    Compact,
}

impl VisualDensity {
    /// `baseSizeAdjustment`'s interval: "The Material Design guidelines say to increment/decrement sizes in terms of
    /// four pixel increments."
    pub const INTERVAL: Pixels = px(4.0);

    /// The density's step, `horizontal` and `vertical` alike.
    pub const fn step(self) -> f32 {
        // Density → step. Add a row with a new named density.
        match self {
            VisualDensity::Standard => 0.0,
            VisualDensity::Comfortable => -1.0,
            VisualDensity::Compact => -2.0,
        }
    }

    /// `baseSizeAdjustment`: the step times [`VisualDensity::INTERVAL`], on each axis.
    pub fn base_size_adjustment(self) -> Pixels {
        Self::INTERVAL * self.step()
    }
}

/// The haptic Flutter's widgets play per event, `None` for none. Each is a `gpui::Haptic` (Flutter's `HapticFeedback`
/// calls), which the platform plays (`docs/haptics.md`). Fields may be added in any release: read them, or change a
/// copy of a row's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Haptics {
    /// `Feedback.forTap` (Android plays a click sound, no haptic).
    pub tap: Option<Haptic>,
    /// `Feedback.forLongPress`. GPUI plays it when an element claims a long press (`GestureTuning::long_press_haptic`).
    pub long_press: Option<Haptic>,
    /// A text selection handle moves a character (`SelectionOverlay.selectionEndpoints`).
    pub selection_handle_drag: Option<Haptic>,
    /// A picker's selected item changes (`CupertinoPicker._handleHapticFeedback`).
    pub picker_item: Option<Haptic>,
}

/// Where a row's touch slop (the embedder's `DeviceGestureSettings.touchSlop`) comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchSlop {
    /// The embedder sends none: `gpui::slops` falls back to Flutter's `kTouchSlop`.
    Unset,
    /// The platform reports its own at runtime, in logical pixels (Android's embedding sends
    /// `ViewConfiguration.getScaledTouchSlop()` as `physicalTouchSlop`; `DeviceGestureSettings.fromView` divides it by
    /// the density). `fallback` holds until the platform has reported one.
    Device {
        /// The slop used until the platform reports one, in logical pixels.
        fallback: Pixels,
    },
}

impl TouchSlop {
    /// The `touchSlop` `gpui::slops` takes, given what the platform reported (`None`: nothing yet).
    /// Non-finite or negative values are ignored so a corrupt platform metric never poisons gesture slops.
    pub fn resolve(self, reported: Option<Pixels>) -> Option<Pixels> {
        match self {
            TouchSlop::Unset => None,
            TouchSlop::Device { fallback } => {
                let valid = reported.filter(|slop| {
                    let value = slop.as_f32();
                    value.is_finite() && value >= 0.0
                });
                Some(valid.unwrap_or(fallback))
            }
        }
    }
}

/// One row of [`TABLE`]: everything Flutter decides from a `TargetPlatform`. Fields are added as Flutter's defaults
/// are ported, in any release: read them, or change a copy of a row's ([`current_behaviour`]).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Behaviour {
    /// The target this row is for (the web takes its host OS's row, [`web_behaviour`]).
    pub target: Target,
    /// The embedder's `DeviceGestureSettings.touchSlop`, [`TouchSlop::resolve`]d with the platform's reported value.
    /// `gpui::slops` turns it into the hit, pan and scale slops per pointer kind.
    pub touch_slop: TouchSlop,
    /// `ScrollBehavior.getScrollPhysics`.
    pub scroll_physics: ScrollPhysics,
    /// `ScrollBehavior.velocityTrackerBuilder`: which velocity estimate a fling starts from.
    pub velocity_tracker: VelocityTrackerKind,
    /// `ScrollBehavior.buildOverscrollIndicator` (bouncing physics shows none: the physics overscrolls).
    pub overscroll: Overscroll,
    /// `ScrollBehavior.getMultitouchDragStrategy`: how several fingers drag one scroll view.
    pub multitouch_drag_strategy: MultitouchDragStrategy,
    /// The haptic Flutter's widgets play per event.
    pub haptics: Haptics,
    /// Smallest tap target a control should have for a touch: Material's 48 or Cupertino's 44 (the set `.adaptive`
    /// widgets pick per platform, padded as Flutter pads for touch: `MaterialTapTargetSize.padded`). On desktop
    /// Flutter shrink-wraps for every pointer; Parallax keeps the touch size there, since a pointer's kind decides
    /// (AGENTS.md, "Desktop touch"). macOS takes Apple's own touch value instead: Flutter has none for a macOS touch.
    pub min_touch_target: Pixels,
    /// Who handles text selection gestures and draws the overlay: Flutter's rules, ported in `parallax-ext`
    /// (`parallax_ext::text_selection`), or the platform's own (iOS's `UITextInteraction`).
    pub text_selection: TextSelectionControls,
    /// `PageTransitionsTheme._defaultBuilders`: the navigator's page transition, how a back gesture moves it
    /// (`PredictiveBackRoute` on Android, Cupertino's controller elsewhere), and whether Cupertino's edge drag is on
    /// (the drag `CupertinoPageTransitionsBuilder` brings, unless the platform swipes itself: iOS's UIKit swipe).
    /// The facade sets it as `PageTransitions`' global; docs/motion-page-transitions.md.
    pub page_transitions: PageTransitions,
    /// `LengthLimitingTextInputFormatter.getDefaultMaxLengthEnforcement`: how a text field with a max length treats
    /// an IME's composing text past it (`parallax_widgets::text_field`).
    pub max_length: MaxLengthEnforcement,
    /// `EditableText`'s `shouldChangeUndoStack`: whether a text field's undo history records a change made while an
    /// IME composes (`parallax_widgets::text_field`).
    pub composing_undo: ComposingUndo,
    /// What the device is mainly pointed with, which picks its layout density ([`PrimaryInput::density`]): mobile
    /// platforms touch, desktop platforms a fine pointer, as `VisualDensity.defaultDensityForPlatform` splits them;
    /// [`device_behaviour`] fills it from the device (`DeviceInput`: a touch laptop is `Touch`). Kept for the whole run.
    pub primary_input: PrimaryInput,
}

/// Flutter's `MaxLengthEnforcement`, without `none` (a field that does not enforce has no max length).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxLengthEnforcement {
    /// Never past the limit, composing or not.
    Enforced,
    /// Composing text may pass the limit; the result is cut to it when composition ends.
    TruncateAfterCompositionEnds,
}

/// Whether a change while an IME composes is an undo step: Flutter's `shouldChangeUndoStack` per platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposingUndo {
    /// A change while composing is not pushed.
    Skipped,
    /// Pushed, its composing range dropped (`undoStackModifier`), so undo never restarts the IME: Android's
    /// keyboards (Gboard) compose whole words, which would otherwise never be history.
    Kept,
}

/// Who handles a text field's selection gestures (tap, double tap, long press, handles) on a target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextSelectionControls {
    /// The platform's native selection UI (iOS: `UITextInteraction`); `parallax_ext::text_selection` is not used.
    Native,
    /// Flutter's selection behaviour with these per-platform rules, run by `parallax_ext::text_selection`.
    Flutter(SelectionRules),
}

/// Flutter's per-`TargetPlatform` text selection choices: each field names the `switch (defaultTargetPlatform)` in
/// widgets/text_selection.dart it comes from. `parallax_ext::text_selection` reads them; docs/text-selection.md.
/// Fields may be added in any release: read them, or change a copy of a row's.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SelectionRules {
    /// `onTapDown` places the caret on desktop; `onSingleTapUp` does on mobile.
    pub tap_selects_on: TapEdge,
    /// Shift + tap or drag: `_extendSelection` (the base stays) or, on Apple platforms, `_expandSelection` (grows
    /// from the nearer end; a shift drag that inverts reverts to the selection the tap started from).
    pub shift_select: ShiftSelect,
    /// `onSingleLongTapStart` / `onSingleLongTapMoveUpdate`.
    pub long_press: LongPressSelects,
    /// `_TextSelectionGestureDetectorState._getEffectiveConsecutiveTapCount`.
    pub tap_count: TapCount,
    /// `onDragSelectionStart` / `onDragSelectionUpdate` for a finger.
    pub touch_drag: TouchDragSelects,
    /// The recognizer `TextSelectionGestureDetector` builds for drags, which sets the slop a drag needs to start:
    /// GPUI's `TouchDragKind` (`Horizontal`: `TapAndHorizontalDragGestureRecognizer`, `Pan`:
    /// `TapAndPanGestureRecognizer`), the drag a field competes for (`Window::compete_for_touch_drag`).
    pub drag_recognizer: TouchDragKind,
    /// `onTripleTapDown` / three-tap drags in a multi-line field (a single-line field selects all).
    pub triple_tap: TextBoundaryKind,
    /// `onSecondaryTap`.
    pub secondary_tap: SecondaryTap,
    /// `TextSelectionOverlay._handleSelection{Start,End}HandleDragUpdate`.
    pub handle_drag: HandleDrag,
    /// `TextMagnifier.adaptiveMagnifierConfiguration`: the loupe shown while selecting by touch.
    pub magnifier: MagnifierKind,
    /// `TextSelectionControls.getHandleSize`. Flutter's desktop controls draw no handles (size zero); a touch
    /// needs them, and the pointer decides (AGENTS.md, "Desktop touch"), so desktop rows take Material's.
    pub handle_size: Pixels,
    /// Material `TextField._handleSelectionChanged`: a drag hides the toolbar on desktop.
    pub drag_toolbar: DragToolbar,
    /// `EditableTextState.selectAllEnabled`: when the toolbar offers Select all.
    pub select_all: SelectAllButton,
}

/// Whether a drag that changes the selection hides the text toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragToolbar {
    /// Mobile: a drag leaves the toolbar as it is.
    Keeps,
    /// Desktop: a drag that changes the selection hides it.
    Hides,
}

/// When the text toolbar offers Select all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectAllButton {
    /// Android, Linux, Windows: while the text is not empty and not all selected.
    UnlessAllSelected,
    /// macOS: never.
    Never,
}

/// Which edge of a tap places the caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapEdge {
    /// The pointer going down (desktop).
    Down,
    /// The pointer coming up (mobile).
    Up,
}

/// What shift + tap or drag does to a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftSelect {
    /// `_extendSelection`: the base stays, the extent moves.
    Extend,
    /// `_expandSelection` (Apple): grows from the nearer end.
    AppleExpand,
}

/// What a long press in a text field selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongPressSelects {
    /// Select the word, then word by word as the press moves.
    Word,
    /// Apple: a focused field moves the caret to the press (the floating cursor); an unfocused one selects words.
    AppleCaretWhenFocused,
}

/// How consecutive taps count past three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapCount {
    /// Android, Linux: a fourth tap starts again at one.
    Cycle,
    /// Apple: past three, the count holds at three.
    Hold,
    /// Windows: past three, double and triple alternate.
    Alternate,
}

/// What a finger drag in a text field does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchDragSelects {
    /// Android: a finger drag moves the caret, only in a focused field.
    CaretWhenFocused,
    /// Desktop: a drag by any pointer selects from where it started.
    Range,
}

/// What a triple tap selects in a multi-line field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextBoundaryKind {
    /// The paragraph under the tap.
    Paragraph,
    /// The line under the tap.
    Line,
}

/// What a secondary (right) tap in a text field does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryTap {
    /// Non-Apple: an unfocused field places the caret; the toolbar toggles.
    CaretWhenUnfocused,
    /// Apple: selects the word unless the tap is on the selection; the toolbar shows.
    AppleSelectWord,
}

/// How a dragged selection handle moves past the other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleDrag {
    /// The dragged handle stays on its side: a drag past the other handle is ignored.
    Ordered,
    /// Apple: the dragged handle becomes the extent, so handles may cross.
    AppleExtent,
}

/// The loupe shown while selecting by touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagnifierKind {
    /// No loupe.
    None,
    /// Material's `TextMagnifier` (Android 12's loupe).
    Material,
}

/// Material's handle (`_kHandleSize`, material/text_selection.dart), which every Flutter-ruled row draws.
pub const kHandleSize: Pixels = px(22.0);

/// Android's and Fuchsia's arms of each `defaultTargetPlatform` switch.
const ANDROID_SELECTION: SelectionRules = SelectionRules {
    tap_selects_on: TapEdge::Up,
    shift_select: ShiftSelect::Extend,
    long_press: LongPressSelects::Word,
    tap_count: TapCount::Cycle,
    touch_drag: TouchDragSelects::CaretWhenFocused,
    drag_recognizer: TouchDragKind::Horizontal,
    triple_tap: TextBoundaryKind::Paragraph,
    secondary_tap: SecondaryTap::CaretWhenUnfocused,
    handle_drag: HandleDrag::Ordered,
    magnifier: MagnifierKind::Material,
    handle_size: kHandleSize,
    drag_toolbar: DragToolbar::Keeps,
    select_all: SelectAllButton::UnlessAllSelected,
};

/// Windows' arms; Linux and macOS differ in a few.
const WINDOWS_SELECTION: SelectionRules = SelectionRules {
    tap_selects_on: TapEdge::Down,
    shift_select: ShiftSelect::Extend,
    long_press: LongPressSelects::Word,
    tap_count: TapCount::Alternate,
    touch_drag: TouchDragSelects::Range,
    drag_recognizer: TouchDragKind::Pan,
    triple_tap: TextBoundaryKind::Paragraph,
    secondary_tap: SecondaryTap::CaretWhenUnfocused,
    handle_drag: HandleDrag::Ordered,
    magnifier: MagnifierKind::None,
    handle_size: kHandleSize,
    drag_toolbar: DragToolbar::Hides,
    select_all: SelectAllButton::UnlessAllSelected,
};

const NO_HAPTICS: Haptics = Haptics {
    tap: None,
    long_press: None,
    selection_handle_drag: None,
    picker_item: None,
};

/// iOS's and macOS's builder, `CupertinoPageTransitionsBuilder`; the edge drag per row.
const CUPERTINO_SWIPED_BY_THE_PLATFORM: PageTransitions = PageTransitions {
    transition: PageTransition::Cupertino,
    back_gesture: BackGestureStyle::Follow,
    edge_swipe: EdgeSwipe::Off,
};

/// Windows' and Linux's builder, `ZoomPageTransitionsBuilder`: no back gesture of their own, so no swipe.
const ZOOM: PageTransitions = PageTransitions {
    transition: PageTransition::Zoom,
    back_gesture: BackGestureStyle::Follow,
    edge_swipe: EdgeSwipe::Off,
};

/// Target → behaviour, one row per Flutter `TargetPlatform` (the web has none: it takes its host OS's row, as Flutter
/// web does). To add a target: a row here with each value from the Flutter function its field names.
pub const TABLE: [Behaviour; 5] = [
    Behaviour {
        target: Target::Android,
        // Android's embedding sends `ViewConfiguration.getScaledTouchSlop()` (FlutterView.sendViewportMetricsToFlutter);
        // parallax-android reports it. Until it has: AOSP's `config_viewConfigurationTouchSlop`, 8 dp.
        touch_slop: TouchSlop::Device { fallback: px(8.0) },
        scroll_physics: ScrollPhysics::Clamping,
        velocity_tracker: VelocityTrackerKind::LeastSquares,
        overscroll: Overscroll::Stretch,
        multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
        haptics: Haptics {
            long_press: Some(Haptic::Vibrate),
            selection_handle_drag: Some(Haptic::SelectionClick),
            ..NO_HAPTICS
        },
        min_touch_target: kMinInteractiveDimension,
        text_selection: TextSelectionControls::Flutter(ANDROID_SELECTION),
        page_transitions: PageTransitions {
            transition: PageTransition::PredictiveBack,
            back_gesture: BackGestureStyle::Predictive,
            edge_swipe: EdgeSwipe::Off,
        },
        max_length: MaxLengthEnforcement::Enforced,
        composing_undo: ComposingUndo::Kept,
        primary_input: PrimaryInput::Touch,
    },
    Behaviour {
        target: Target::Ios,
        touch_slop: TouchSlop::Unset,
        scroll_physics: ScrollPhysics::Bouncing {
            deceleration_rate: ScrollDecelerationRate::Normal,
        },
        velocity_tracker: VelocityTrackerKind::IOSScrollViewFling,
        overscroll: Overscroll::Bounce,
        multitouch_drag_strategy: MultitouchDragStrategy::AverageBoundaryPointers,
        haptics: Haptics {
            long_press: Some(Haptic::HeavyImpact),
            picker_item: Some(Haptic::SelectionClick),
            ..NO_HAPTICS
        },
        min_touch_target: kMinInteractiveDimensionCupertino,
        // iOS keeps UIKit's own selection (AGENTS.md, Decisions: "iOS text selection").
        text_selection: TextSelectionControls::Native,
        // UIKit's own edge swipe (upstream's `UIScreenEdgePanGestureRecognizer`) stands in for Cupertino's drag.
        page_transitions: CUPERTINO_SWIPED_BY_THE_PLATFORM,
        max_length: MaxLengthEnforcement::TruncateAfterCompositionEnds,
        composing_undo: ComposingUndo::Skipped,
        primary_input: PrimaryInput::Touch,
    },
    Behaviour {
        target: Target::MacOs,
        // The desktop embedders (macOS, Windows, Linux) send window metrics through the embedder API, whose
        // `FlutterWindowMetricsEvent` (shell/platform/embedder/embedder.h) has no touch slop: a touch or pen gets
        // `kTouchSlop` / `kPanSlop`, a mouse the precise-pointer slops (`computeHitSlop`, `computePanSlop`).
        touch_slop: TouchSlop::Unset,
        scroll_physics: ScrollPhysics::Bouncing {
            deceleration_rate: ScrollDecelerationRate::Fast,
        },
        velocity_tracker: VelocityTrackerKind::MacOSScrollViewFling,
        overscroll: Overscroll::Bounce,
        multitouch_drag_strategy: MultitouchDragStrategy::AverageBoundaryPointers,
        haptics: NO_HAPTICS,
        min_touch_target: APPLE_MACOS_MIN_TOUCH_TARGET,
        text_selection: TextSelectionControls::Flutter(SelectionRules {
            shift_select: ShiftSelect::AppleExpand,
            long_press: LongPressSelects::AppleCaretWhenFocused,
            tap_count: TapCount::Hold,
            secondary_tap: SecondaryTap::AppleSelectWord,
            handle_drag: HandleDrag::AppleExtent,
            select_all: SelectAllButton::Never,
            ..WINDOWS_SELECTION
        }),
        page_transitions: PageTransitions {
            edge_swipe: EdgeSwipe::Cupertino,
            ..CUPERTINO_SWIPED_BY_THE_PLATFORM
        },
        max_length: MaxLengthEnforcement::TruncateAfterCompositionEnds,
        composing_undo: ComposingUndo::Skipped,
        primary_input: PrimaryInput::FinePointer,
    },
    Behaviour {
        target: Target::Windows,
        touch_slop: TouchSlop::Unset,
        scroll_physics: ScrollPhysics::Clamping,
        velocity_tracker: VelocityTrackerKind::LeastSquares,
        overscroll: Overscroll::None,
        multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
        haptics: NO_HAPTICS,
        min_touch_target: kMinInteractiveDimension,
        text_selection: TextSelectionControls::Flutter(WINDOWS_SELECTION),
        page_transitions: ZOOM,
        max_length: MaxLengthEnforcement::Enforced,
        composing_undo: ComposingUndo::Skipped,
        primary_input: PrimaryInput::FinePointer,
    },
    Behaviour {
        target: Target::Linux,
        touch_slop: TouchSlop::Unset,
        scroll_physics: ScrollPhysics::Clamping,
        velocity_tracker: VelocityTrackerKind::LeastSquares,
        overscroll: Overscroll::None,
        multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
        haptics: NO_HAPTICS,
        min_touch_target: kMinInteractiveDimension,
        text_selection: TextSelectionControls::Flutter(SelectionRules {
            tap_count: TapCount::Cycle,
            triple_tap: TextBoundaryKind::Line,
            ..WINDOWS_SELECTION
        }),
        page_transitions: ZOOM,
        max_length: MaxLengthEnforcement::TruncateAfterCompositionEnds,
        composing_undo: ComposingUndo::Skipped,
        primary_input: PrimaryInput::FinePointer,
    },
];

impl Behaviour {
    /// The values GPUI's touch recognizer and scroll containers take: the row's touch slop (resolved with
    /// `reported_touch_slop`, what the platform reported, `None` for nothing), physics, tracker, overscroll,
    /// multi-finger drag strategy and long-press haptic; the rest are Flutter's constants, which `GestureTuning::default()` holds. Pass it, or a
    /// changed copy, to `App::set_gesture_tuning` (patch 0014) before opening a window.
    pub fn gesture_tuning(&self, reported_touch_slop: Option<Pixels>) -> GestureTuning {
        // `GestureTuning` is `#[non_exhaustive]` (patch 0125): fields are set on a copy of the default.
        let mut tuning = GestureTuning::default();
        tuning.touch_slop = self.hit_slop(reported_touch_slop);
        tuning.scroll_physics = self.scroll_physics;
        tuning.min_fling_velocity = self.scroll_physics.min_fling_velocity();
        tuning.max_fling_velocity = self.scroll_physics.max_fling_velocity();
        tuning.velocity_tracker = self.velocity_tracker;
        tuning.overscroll = self.overscroll;
        tuning.multitouch_drag_strategy = self.multitouch_drag_strategy;
        tuning.long_press_haptic = self.haptics.long_press;
        tuning
    }

    /// `current` after the platform's reported touch slop changed to `reported` (Android: a density change): with the
    /// row's new hit slop when the platform owns the tuning; `None` when the slop stays or the app owns it (the app's
    /// tuning always wins, even one equal to the platform's). Hidden: the facade calls it when Android's slop changes.
    #[doc(hidden)]
    pub fn retune(
        &self,
        source: TuningSource,
        current: GestureTuning,
        reported: Option<Pixels>,
    ) -> Option<GestureTuning> {
        match source {
            TuningSource::App => None,
            TuningSource::Platform => {
                let mut tuning = current;
                tuning.touch_slop = self.hit_slop(reported);
                (tuning.touch_slop != current.touch_slop).then_some(tuning)
            }
        }
    }

    fn hit_slop(&self, reported_touch_slop: Option<Pixels>) -> Pixels {
        slops(
            PointerDevice::Touch,
            self.touch_slop.resolve(reported_touch_slop),
        )
        .hit
    }
}

/// Who set the app's gesture tuning last, so who may change it: the facade records `Platform` when it applies the
/// row and `App` when the app sets its own (`parallax::set_gesture_tuning`). [`Behaviour::retune`] reads it. Hidden:
/// only the facade keeps it.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuningSource {
    /// The facade applied the behaviour row's tuning.
    Platform,
    /// The app set its own.
    App,
}

/// `target`'s row; the web, which has none, and an unlisted target are [`Error::UnsupportedTarget`].
pub fn behaviour(target: Option<Target>) -> Result<&'static Behaviour, Error> {
    TABLE
        .iter()
        .find(|row| Some(row.target) == target)
        .ok_or(Error::UnsupportedTarget)
}

/// The web's behaviour on a `host` OS: Flutter web takes the host's row, but its embedder never sets
/// `physicalTouchSlop`, so the slops are Flutter's (`kTouchSlop`, `kPanSlop`) even on Android. A browser has no UIKit
/// swipe for the navigator, so Cupertino's edge drag is on wherever the transition is Cupertino's (as in Flutter
/// web, where `CupertinoPageTransitionsBuilder` brings its drag).
pub fn web_behaviour(host: Target) -> Result<Behaviour, Error> {
    let row = behaviour(Some(host))?;
    let transitions = row.page_transitions;
    Ok(Behaviour {
        touch_slop: TouchSlop::Unset,
        page_transitions: transitions.with_transition(transitions.transition, false),
        // `kIsWeb` wins over the host in `getDefaultMaxLengthEnforcement`.
        max_length: MaxLengthEnforcement::TruncateAfterCompositionEnds,
        // `shouldChangeUndoStack` follows `defaultTargetPlatform`: the host's row.
        ..*row
    })
}

/// The current target's row. On the web: [`web_behaviour`] of the browser's host OS, read from `navigator` as Flutter
/// web's `BrowserDetection.operatingSystem` does (no window, as in a worker: Flutter's unknown OS). Pure table, cheap
/// to call anywhere; [`device_behaviour`] adds the device's primary input.
pub fn current_behaviour() -> Result<Behaviour, Error> {
    cfg_select! {
        target_family = "wasm" => {
            let navigator = web_sys::window().map(|window| window.navigator());
            let platform = navigator.as_ref().and_then(|nav| nav.platform().ok());
            let user_agent = navigator.as_ref().and_then(|nav| nav.user_agent().ok());
            let max_touch_points = navigator.as_ref().map_or(0, |nav| nav.max_touch_points());
            web_behaviour(detect_operating_system(
                platform.as_deref().unwrap_or_default(),
                user_agent.as_deref().unwrap_or_default(),
                max_touch_points,
            ))
        }
        _ => behaviour(crate::CURRENT_TARGET).copied(),
    }
}

/// [`current_behaviour`] with its `primary_input` filled from the device ([`DeviceInput::probe`]; the row's value
/// when the probe finds nothing). It asks the OS: call it once at start, where the row is handed to the theme
/// (`Theme::neutral`), so the density is chosen once per device.
pub fn device_behaviour() -> Result<Behaviour, Error> {
    let row = current_behaviour()?;
    Ok(Behaviour {
        primary_input: DeviceInput::probe().primary_input(row.primary_input),
        ..row
    })
}

/// `BrowserDetection.detectOperatingSystem` then `_operatingSystemToTargetPlatform` (foundation/_platform_web.dart),
/// which resolves an unknown OS to Android. Rules run in order; the first match wins.
#[cfg(any(target_family = "wasm", test))]
fn detect_operating_system(platform: &str, user_agent: &str, max_touch_points: i32) -> Target {
    let lower = platform.to_lowercase();
    // (rule, target). To extend: add a row where Flutter adds a branch, in the same position.
    let rules: [(bool, Target); 6] = [
        // iDevices requesting a "desktop site" spoof a Mac; more than 2 touch points means a touch device.
        (
            platform.starts_with("Mac") && max_touch_points > 2,
            Target::Ios,
        ),
        (platform.starts_with("Mac"), Target::MacOs),
        (
            ["iphone", "ipad", "ipod"]
                .iter()
                .any(|device| lower.contains(device)),
            Target::Ios,
        ),
        // Android reports itself as "Linux armv8l" in navigator.platform, so the user agent decides.
        (user_agent.contains("Android"), Target::Android),
        (platform.starts_with("Linux"), Target::Linux),
        (platform.starts_with("Win"), Target::Windows),
    ];
    rules
        .iter()
        .find(|(matches, _)| *matches)
        .map_or(Target::Android, |(_, target)| *target)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const BOUNCING: ScrollPhysics = ScrollPhysics::Bouncing {
        deceleration_rate: ScrollDecelerationRate::Normal,
    };
    const BOUNCING_FAST: ScrollPhysics = ScrollPhysics::Bouncing {
        deceleration_rate: ScrollDecelerationRate::Fast,
    };

    #[test]
    fn page_transitions_table() {
        use BackGestureStyle::{Follow, Predictive};
        use EdgeSwipe::{Cupertino, Off};
        use PageTransition as T;
        // (row with its Flutter source, behaviour, transition, back gesture style, edge drag). page_transitions_theme_test
        // 'Default PageTransitionsTheme platform', 'predictive back is the default on Android', 'Default
        // PageTransitionsTheme builds a CupertinoPageTransition' (iOS, macOS).
        let rows = [
            (
                "android: PredictiveBackPageTransitionsBuilder, PredictiveBackRoute",
                behaviour(Some(Target::Android)).copied(),
                T::PredictiveBack,
                Predictive,
                Off,
            ),
            (
                "ios: CupertinoPageTransitionsBuilder, its drag replaced by UIKit's edge swipe",
                behaviour(Some(Target::Ios)).copied(),
                T::Cupertino,
                Follow,
                Off,
            ),
            (
                "macos: CupertinoPageTransitionsBuilder with its edge drag",
                behaviour(Some(Target::MacOs)).copied(),
                T::Cupertino,
                Follow,
                Cupertino,
            ),
            (
                "windows: ZoomPageTransitionsBuilder",
                behaviour(Some(Target::Windows)).copied(),
                T::Zoom,
                Follow,
                Off,
            ),
            (
                "linux: ZoomPageTransitionsBuilder",
                behaviour(Some(Target::Linux)).copied(),
                T::Zoom,
                Follow,
                Off,
            ),
            (
                "web on an ios host: Cupertino with its edge drag (no UIKit swipe in a browser)",
                web_behaviour(Target::Ios),
                T::Cupertino,
                Follow,
                Cupertino,
            ),
            (
                "web on an android host: the android row",
                web_behaviour(Target::Android),
                T::PredictiveBack,
                Predictive,
                Off,
            ),
        ];
        for (name, row, transition, back_gesture, edge_swipe) in rows {
            let row = row.expect("the target has a row");
            assert_eq!(
                row.page_transitions,
                PageTransitions {
                    transition,
                    back_gesture,
                    edge_swipe,
                },
                "{name}"
            );
        }
    }

    #[test]
    fn behaviour_table() {
        #[derive(Clone, Copy)]
        struct Expected {
            touch_slop: f32,
            pan_slop: f32,
            min_fling: f32,
            max_fling: f32,
            physics: ScrollPhysics,
            overscroll: Overscroll,
            multitouch_drag_strategy: MultitouchDragStrategy,
            long_press: Option<Haptic>,
            velocity_tracker: VelocityTrackerKind,
            min_touch_target: f32,
        }
        let android = Expected {
            touch_slop: 8.,
            pan_slop: 16.,
            min_fling: 50.,
            max_fling: 8000.,
            physics: ScrollPhysics::Clamping,
            overscroll: Overscroll::Stretch,
            multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
            long_press: Some(Haptic::Vibrate),
            velocity_tracker: VelocityTrackerKind::LeastSquares,
            min_touch_target: 48.,
        };
        // (row name with its Flutter sources, behaviour, touch slop the platform reported, expected values)
        let rows = [
            (
                "android before the device reports: config_viewConfigurationTouchSlop's 8 dp, getScrollPhysics \
                 clamping, least squares, MaterialScrollBehavior stretch, Feedback.forLongPress vibrate, \
                 kMinInteractiveDimension",
                behaviour(Some(Target::Android)).copied(),
                None,
                android,
            ),
            (
                "android with the device's slop: getScaledTouchSlop over the density (FlutterView.java, \
                 DeviceGestureSettings.fromView), pan slop twice it",
                behaviour(Some(Target::Android)).copied(),
                Some(px(10.5)),
                Expected {
                    touch_slop: 10.5,
                    pan_slop: 21.,
                    ..android
                },
            ),
            (
                "web on an android host: the android row with Flutter's kTouchSlop and kPanSlop (Flutter web never \
                 sets physicalTouchSlop)",
                web_behaviour(Target::Android),
                None,
                Expected {
                    touch_slop: 18.,
                    pan_slop: 36.,
                    ..android
                },
            ),
            (
                "ios: kTouchSlop, kPanSlop, BouncingScrollPhysics minFlingVelocity kMinFlingVelocity * 2, \
                 Feedback.forLongPress heavyImpact, kMinInteractiveDimensionCupertino",
                behaviour(Some(Target::Ios)).copied(),
                None,
                Expected {
                    touch_slop: 18.,
                    pan_slop: 36.,
                    min_fling: 100.,
                    max_fling: 8000.,
                    physics: BOUNCING,
                    overscroll: Overscroll::Bounce,
                    multitouch_drag_strategy: MultitouchDragStrategy::AverageBoundaryPointers,
                    long_press: Some(Haptic::HeavyImpact),
                    velocity_tracker: VelocityTrackerKind::IOSScrollViewFling,
                    min_touch_target: 44.,
                },
            ),
            (
                "macos: kTouchSlop, BouncingScrollPhysics(fast) maxFlingVelocity kMaxFlingVelocity * 8, \
                 no Feedback, Apple's macOS 27 36 pt touch target",
                behaviour(Some(Target::MacOs)).copied(),
                None,
                Expected {
                    touch_slop: 18.,
                    pan_slop: 36.,
                    min_fling: 100.,
                    max_fling: 64000.,
                    physics: BOUNCING_FAST,
                    overscroll: Overscroll::Bounce,
                    multitouch_drag_strategy: MultitouchDragStrategy::AverageBoundaryPointers,
                    long_press: None,
                    velocity_tracker: VelocityTrackerKind::MacOSScrollViewFling,
                    min_touch_target: 36.,
                },
            ),
            (
                "windows: kTouchSlop, ClampingScrollPhysics, no overscroll indicator, kMinInteractiveDimension",
                behaviour(Some(Target::Windows)).copied(),
                None,
                Expected {
                    touch_slop: 18.,
                    pan_slop: 36.,
                    min_fling: 50.,
                    max_fling: 8000.,
                    physics: ScrollPhysics::Clamping,
                    overscroll: Overscroll::None,
                    multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
                    long_press: None,
                    velocity_tracker: VelocityTrackerKind::LeastSquares,
                    min_touch_target: 48.,
                },
            ),
            (
                "linux: kTouchSlop whatever is reported (its embedder sends none), ClampingScrollPhysics, no overscroll indicator, kMinInteractiveDimension",
                behaviour(Some(Target::Linux)).copied(),
                Some(px(8.)),
                Expected {
                    touch_slop: 18.,
                    pan_slop: 36.,
                    min_fling: 50.,
                    max_fling: 8000.,
                    physics: ScrollPhysics::Clamping,
                    overscroll: Overscroll::None,
                    multitouch_drag_strategy: MultitouchDragStrategy::LatestPointer,
                    long_press: None,
                    velocity_tracker: VelocityTrackerKind::LeastSquares,
                    min_touch_target: 48.,
                },
            ),
        ];
        for (name, found, reported, expected) in rows {
            let row = found.expect("every row's target has a behaviour");
            let tuning = row.gesture_tuning(reported);
            assert_eq!(tuning.touch_slop, px(expected.touch_slop), "{name}");
            assert_eq!(
                slops(PointerDevice::Pen, row.touch_slop.resolve(reported)).pan,
                px(expected.pan_slop),
                "{name}"
            );
            assert_eq!(tuning.min_fling_velocity, expected.min_fling, "{name}");
            assert_eq!(tuning.max_fling_velocity, expected.max_fling, "{name}");
            assert_eq!(
                tuning.multi_tap_interval,
                Duration::from_millis(300),
                "{name}"
            );
            assert_eq!(
                tuning.multi_tap_min_interval,
                Duration::from_millis(40),
                "{name}"
            );
            assert_eq!(
                tuning.long_press_duration,
                Duration::from_millis(500),
                "{name}"
            );
            assert_eq!(tuning.scroll_physics, expected.physics, "{name}");
            assert_eq!(tuning.overscroll, expected.overscroll, "{name}");
            assert_eq!(
                tuning.multitouch_drag_strategy, expected.multitouch_drag_strategy,
                "{name}"
            );
            assert_eq!(tuning.long_press_haptic, expected.long_press, "{name}");
            assert_eq!(tuning.velocity_tracker, expected.velocity_tracker, "{name}");
            assert_eq!(
                row.min_touch_target,
                px(expected.min_touch_target),
                "{name}"
            );
        }
        // Errors are not `PartialEq` on Android (they carry OS errors).
        assert!(
            matches!(behaviour(Some(Target::Web)), Err(Error::UnsupportedTarget)),
            "web: no row of its own"
        );
    }

    /// Desktop touch (AGENTS.md, "Desktop touch"): a desktop row gives a touch or pen Flutter's touch slops and a
    /// mouse the precise-pointer ones, and GPUI's touch recognizer, which judges every touch and pen, takes the
    /// touch hit slop. Each row runs its pointer through the row's physics (`behaviour_table`); a touch drag scrolls
    /// on every row, as Flutter's `ScrollBehavior.dragDevices` holds touch and stylus on every platform (the
    /// desktop rows' trace replay, `tests/trace_replay.rs`).
    #[test]
    fn desktop_pointer_slops_table() {
        use PointerDevice::{Mouse, Pen, Touch};
        // One row per pointer, each on another desktop target (the slops follow the pointer, not the target).
        // (row name with its Flutter sources, target, pointer, expected hit / pan / scale slop)
        let rows = [
            (
                "macos touch: computeHitSlop's kTouchSlop, kPanSlop, kScaleSlop",
                Target::MacOs,
                Touch,
                [18., 36., 18.],
            ),
            (
                "windows pen: stylus slops are touch's",
                Target::Windows,
                Pen,
                [18., 36., 18.],
            ),
            (
                "linux mouse: kPrecisePointer slops",
                Target::Linux,
                Mouse,
                [1., 2., 1.],
            ),
        ];
        for (name, target, device, [hit, pan, scale]) in rows {
            let row = behaviour(Some(target)).expect("every desktop target has a row");
            let found = slops(device, row.touch_slop.resolve(None));
            assert_eq!(
                [found.hit, found.pan, found.scale],
                [px(hit), px(pan), px(scale)],
                "{name}"
            );
            assert_eq!(
                row.gesture_tuning(None).touch_slop,
                slops(Touch, row.touch_slop.resolve(None)).hit,
                "{name}: the touch recognizer takes the touch hit slop"
            );
        }
    }

    #[test]
    fn text_selection_table() {
        use TextSelectionControls::{Flutter, Native};
        // (row name with its Flutter switches, target, expected), every field spelled out: a row states what the
        // target's Flutter switches return, never what another row holds.
        let rows = [
            (
                "android: tap up selects, extend, long press word, taps cycle, finger drag moves the caret, horizontal \
                 drag, paragraphs, Material magnifier, a drag keeps the toolbar",
                Target::Android,
                Flutter(SelectionRules {
                    tap_selects_on: TapEdge::Up,
                    shift_select: ShiftSelect::Extend,
                    long_press: LongPressSelects::Word,
                    tap_count: TapCount::Cycle,
                    touch_drag: TouchDragSelects::CaretWhenFocused,
                    drag_recognizer: TouchDragKind::Horizontal,
                    triple_tap: TextBoundaryKind::Paragraph,
                    secondary_tap: SecondaryTap::CaretWhenUnfocused,
                    handle_drag: HandleDrag::Ordered,
                    magnifier: MagnifierKind::Material,
                    handle_size: px(22.),
                    drag_toolbar: DragToolbar::Keeps,
                    select_all: SelectAllButton::UnlessAllSelected,
                }),
            ),
            (
                "ios: UITextInteraction (AGENTS.md, iOS text selection)",
                Target::Ios,
                Native,
            ),
            (
                "macos: tap down selects, Apple expand, long press caret when focused, taps hold at 3, secondary tap \
                 selects the word, handles cross, no magnifier, no Select all",
                Target::MacOs,
                Flutter(SelectionRules {
                    tap_selects_on: TapEdge::Down,
                    shift_select: ShiftSelect::AppleExpand,
                    long_press: LongPressSelects::AppleCaretWhenFocused,
                    tap_count: TapCount::Hold,
                    touch_drag: TouchDragSelects::Range,
                    drag_recognizer: TouchDragKind::Pan,
                    triple_tap: TextBoundaryKind::Paragraph,
                    secondary_tap: SecondaryTap::AppleSelectWord,
                    handle_drag: HandleDrag::AppleExtent,
                    magnifier: MagnifierKind::None,
                    handle_size: px(22.),
                    drag_toolbar: DragToolbar::Hides,
                    select_all: SelectAllButton::Never,
                }),
            ),
            (
                "windows: tap down selects, double and triple alternate, pan drag, paragraphs, no magnifier",
                Target::Windows,
                Flutter(SelectionRules {
                    tap_selects_on: TapEdge::Down,
                    shift_select: ShiftSelect::Extend,
                    long_press: LongPressSelects::Word,
                    tap_count: TapCount::Alternate,
                    touch_drag: TouchDragSelects::Range,
                    drag_recognizer: TouchDragKind::Pan,
                    triple_tap: TextBoundaryKind::Paragraph,
                    secondary_tap: SecondaryTap::CaretWhenUnfocused,
                    handle_drag: HandleDrag::Ordered,
                    magnifier: MagnifierKind::None,
                    handle_size: px(22.),
                    drag_toolbar: DragToolbar::Hides,
                    select_all: SelectAllButton::UnlessAllSelected,
                }),
            ),
            (
                "linux: tap down selects, taps cycle, pan drag, triple tap selects a line, no magnifier",
                Target::Linux,
                Flutter(SelectionRules {
                    tap_selects_on: TapEdge::Down,
                    shift_select: ShiftSelect::Extend,
                    long_press: LongPressSelects::Word,
                    tap_count: TapCount::Cycle,
                    touch_drag: TouchDragSelects::Range,
                    drag_recognizer: TouchDragKind::Pan,
                    triple_tap: TextBoundaryKind::Line,
                    secondary_tap: SecondaryTap::CaretWhenUnfocused,
                    handle_drag: HandleDrag::Ordered,
                    magnifier: MagnifierKind::None,
                    handle_size: px(22.),
                    drag_toolbar: DragToolbar::Hides,
                    select_all: SelectAllButton::UnlessAllSelected,
                }),
            ),
        ];
        for (name, target, expected) in rows {
            let row = behaviour(Some(target)).expect("every row's target has a behaviour");
            assert_eq!(row.text_selection, expected, "{name}");
        }
    }

    #[test]
    fn retune_table() {
        let android = behaviour(Some(Target::Android)).expect("android has a row");
        let ios = behaviour(Some(Target::Ios)).expect("ios has a row");
        let tuning = |touch_slop: f32| {
            let mut tuning = android.gesture_tuning(None);
            tuning.touch_slop = px(touch_slop);
            tuning
        };
        use TuningSource::{App, Platform};
        // (row name, behaviour, who owns the tuning, current tuning, reported slop now, expected slop or no change)
        let rows = [
            (
                "android: the first report replaces the 8 dp fallback",
                android,
                Platform,
                tuning(8.),
                Some(10.5),
                Some(10.5),
            ),
            (
                "android: a density change moves the device slop",
                android,
                Platform,
                tuning(10.5),
                Some(8.),
                Some(8.),
            ),
            (
                "android: the same logical slop after a density change, no change",
                android,
                Platform,
                tuning(8.),
                Some(8.),
                None,
            ),
            (
                "android: the app's own slop wins",
                android,
                App,
                tuning(12.),
                Some(10.5),
                None,
            ),
            (
                "android: the app set the platform's own value, still app-owned",
                android,
                App,
                tuning(8.),
                Some(10.5),
                None,
            ),
            (
                "android: a platform-owned window the app retuned keeps its other values",
                android,
                Platform,
                {
                    let mut retuned = tuning(8.);
                    retuned.long_press_haptic = None;
                    retuned
                },
                Some(10.5),
                Some(10.5),
            ),
            (
                "ios: its embedder sends no slop, a report changes nothing",
                ios,
                Platform,
                ios.gesture_tuning(None),
                Some(8.),
                None,
            ),
        ];
        for (name, row, source, current, reported, expected) in rows {
            let retuned = row.retune(source, current, reported.map(px));
            assert_eq!(
                retuned.map(|tuning| tuning.touch_slop),
                expected.map(px),
                "{name}"
            );
            if let Some(retuned) = retuned {
                let mut restored = retuned;
                restored.touch_slop = current.touch_slop;
                assert_eq!(restored, current, "{name}: only the touch slop changes");
            }
        }
    }

    /// text_formatter_test.dart's "get enforcement from target platform" group, plus the rows it leaves implicit.
    #[test]
    fn max_length_table() {
        use MaxLengthEnforcement::{Enforced, TruncateAfterCompositionEnds};
        let rows = [
            (
                "with TargetPlatform.windows",
                behaviour(Some(Target::Windows)).copied(),
                Enforced,
            ),
            (
                "with TargetPlatform.macOS",
                behaviour(Some(Target::MacOs)).copied(),
                TruncateAfterCompositionEnds,
            ),
            (
                "android",
                behaviour(Some(Target::Android)).copied(),
                Enforced,
            ),
            (
                "ios",
                behaviour(Some(Target::Ios)).copied(),
                TruncateAfterCompositionEnds,
            ),
            (
                "linux",
                behaviour(Some(Target::Linux)).copied(),
                TruncateAfterCompositionEnds,
            ),
            (
                "web on windows: kIsWeb wins",
                web_behaviour(Target::Windows),
                TruncateAfterCompositionEnds,
            ),
        ];
        for (name, row, expected) in rows {
            // `Error` is not comparable on Android (it carries OS errors), so compare the value only.
            assert_eq!(row.ok().map(|row| row.max_length), Some(expected), "{name}");
        }
    }

    /// editable_text.dart's `shouldChangeUndoStack` (its switch on `defaultTargetPlatform`): composing text is history
    /// on Android only; the web follows its host.
    #[test]
    fn composing_undo_table() {
        use ComposingUndo::{Kept, Skipped};
        let rows = [
            ("android", behaviour(Some(Target::Android)).copied(), Kept),
            ("ios", behaviour(Some(Target::Ios)).copied(), Skipped),
            ("macos", behaviour(Some(Target::MacOs)).copied(), Skipped),
            (
                "windows",
                behaviour(Some(Target::Windows)).copied(),
                Skipped,
            ),
            ("linux", behaviour(Some(Target::Linux)).copied(), Skipped),
            ("web on android", web_behaviour(Target::Android), Kept),
            ("web on macos", web_behaviour(Target::MacOs), Skipped),
        ];
        for (name, row, expected) in rows {
            assert_eq!(
                row.ok().map(|row| row.composing_undo),
                Some(expected),
                "{name}"
            );
        }
    }

    #[test]
    fn detect_operating_system_table() {
        // (row name, navigator.platform, navigator.userAgent, navigator.maxTouchPoints, target)
        let rows = [
            (
                "mac",
                "MacIntel",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
                0,
                Target::MacOs,
            ),
            (
                "ipad requesting a desktop site",
                "MacIntel",
                "Mozilla/5.0 (Macintosh)",
                5,
                Target::Ios,
            ),
            (
                "iphone",
                "iPhone",
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)",
                5,
                Target::Ios,
            ),
            (
                "ipad",
                "iPad",
                "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X)",
                5,
                Target::Ios,
            ),
            (
                "android reports linux",
                "Linux armv8l",
                "Mozilla/5.0 (Linux; Android 14; Pixel 8)",
                5,
                Target::Android,
            ),
            (
                "linux",
                "Linux x86_64",
                "Mozilla/5.0 (X11; Linux x86_64)",
                0,
                Target::Linux,
            ),
            (
                "windows",
                "Win32",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
                0,
                Target::Windows,
            ),
            (
                "unknown resolves to android",
                "FreeBSD amd64",
                "Mozilla/5.0 (X11; FreeBSD amd64)",
                0,
                Target::Android,
            ),
        ];
        for (name, platform, user_agent, max_touch_points, expected) in rows {
            assert_eq!(
                detect_operating_system(platform, user_agent, max_touch_points),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn touch_slop_rejects_invalid_reported_values() {
        let slop = TouchSlop::Device { fallback: px(8.0) };
        let rows = [
            ("none uses fallback", None, px(8.0)),
            ("valid reported wins", Some(px(12.0)), px(12.0)),
            ("zero reported is valid", Some(px(0.0)), px(0.0)),
            ("negative uses fallback", Some(px(-1.0)), px(8.0)),
            ("nan uses fallback", Some(px(f32::NAN)), px(8.0)),
            ("inf uses fallback", Some(px(f32::INFINITY)), px(8.0)),
        ];
        for (name, reported, expected) in rows {
            assert_eq!(slop.resolve(reported), Some(expected), "{name}");
        }
    }
}
