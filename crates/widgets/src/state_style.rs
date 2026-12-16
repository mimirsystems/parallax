// Ported from longbridge/gpui-kit crates/base/src/state_style.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Added: the part × state table (`State`, `StyleSheet`) and the motion override (`Customize`) every widget shares,
// generalising gpui-base's per-widget semantic style structs. See docs/widgets-styling.md.

//! App overrides for a widget's look: a style per part and per (part, state), layered in one fixed order, and the
//! `Customize` builder type widgets take their `<Widget>Motion` overrides with. See docs/widgets-styling.md.

use gpui::{Refineable as _, StyleRefinement, Styled, prelude::FluentBuilder};

/// An app's change to a widget value built from the theme (its `<Widget>Motion`): `.motion(|m| m.open(spring))`.
/// `Fn`, not `FnOnce`: a list or a toast host applies its one override to every row or toast it draws.
pub(crate) type Customize<T> = std::rc::Rc<dyn Fn(T) -> T>;

/// The styling contract's builders on a widget, one signature everywhere (docs/widgets-styling.md): `part`,
/// `part_state` and, when the widget animates, `motion`. Arguments: the widget type, its part enum, the path of its
/// `StyleSheet` field, the `part_state` doc (which states the widget sets), then optionally its motion type, the path
/// of its `Option<Customize<…>>` field and the `motion` doc.
macro_rules! stylable {
    ($ty:ty, $part:ty, $($parts:ident).+, $states:literal $(,)?) => {
        impl $ty {
            /// Styles `part` in every state, over the theme's look.
            pub fn part(
                mut self,
                part: $part,
                build: impl FnOnce($crate::StateStyle) -> $crate::StateStyle,
            ) -> Self {
                self.$($parts).+ = self.$($parts).+.part(part, build);
                self
            }

            #[doc = $states]
            pub fn part_state(
                mut self,
                part: $part,
                state: $crate::State,
                build: impl FnOnce($crate::StateStyle) -> $crate::StateStyle,
            ) -> Self {
                self.$($parts).+ = self.$($parts).+.part_state(part, state, build);
                self
            }
        }
    };
    (
        $ty:ty, $part:ty, $($parts:ident).+, $states:literal,
        $motion_ty:ty, $($motion:ident).+, $motion_doc:literal $(,)?
    ) => {
        $crate::state_style::stylable!($ty, $part, $($parts).+, $states);

        impl $ty {
            #[doc = $motion_doc]
            pub fn motion(mut self, build: impl Fn($motion_ty) -> $motion_ty + 'static) -> Self {
                self.$($motion).+ = Some(std::rc::Rc::new(build));
                self
            }
        }
    };
}
pub(crate) use stylable;

/// A state a part style can key on. One list for every widget; each widget documents which it sets.
///
/// Declaration order is the layering order: a later state wins over an earlier one where both set a field, and
/// `Disabled` is last. Add a state where it belongs in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum State {
    /// The pointer is over it (never set by a touch).
    Hovered,
    /// A pointer or finger is pressing it.
    Pressed,
    /// It has focus, from any input (a text field's caret shows).
    Focused,
    /// It has keyboard focus, shown with a ring.
    FocusVisible,
    /// Chosen or toggled on (a toggle button, the active row).
    Selected,
    /// A check box, switch or radio is on.
    Checked,
    /// A check box is indeterminate (mixed).
    Mixed,
    /// The popup it controls is open, or it is the open popup.
    Open,
    /// Its value fails validation.
    Invalid,
    /// Waiting on work it started (a loading button): inert but focusable.
    Busy,
    /// It shows its value but takes no edits (a read-only text field).
    ReadOnly,
    /// Content scrolls under it (an app bar over a scrolled list: Material 3's scrolled-under tint).
    ScrolledUnder,
    /// It ignores input.
    Disabled,
}

/// Styles for a widget's parts: one per part, and one per (part, state). `P` is the widget's `<Widget>Part` enum.
///
/// One type holds an app's styles for one widget (built with `.part(…)` and `.part_state(…)` on the widget) and the
/// theme's sheet for every widget of a kind (`theme.styles`, [`ThemeStyles`](crate::ThemeStyles)), like Flutter's
/// component themes and MUI's `styleOverrides`. A widget layers its theme look, then the theme's sheet, then the
/// app's instance styles (docs/widgets-styling.md).
#[derive(Clone, Debug)]
pub struct StyleSheet<P> {
    // (part, state or none for the part's base style, style); a few rows, so a list beats a map.
    rows: Vec<(P, Option<State>, StyleRefinement)>,
}

impl<P> Default for StyleSheet<P> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<P: Copy + Eq> StyleSheet<P> {
    /// Refines `part` in every state.
    pub fn part(self, part: P, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.push(part, None, build)
    }

    /// Refines `part` while the widget is in `state`.
    pub fn part_state(
        self,
        part: P,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.push(part, Some(state), build)
    }

    fn push(
        mut self,
        part: P,
        state: Option<State>,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.rows
            .push((part, state, build(StateStyle::default()).into_refinement()));
        self
    }

    /// `part`'s style with the states in `active` (in any order): its base style, then each active state's in
    /// [`State`] order, `Disabled` last. Rows for one key apply in the order the app gave them.
    pub fn resolve(&self, part: P, active: &[State]) -> StyleRefinement {
        let mut active = active.to_vec();
        active.sort();
        let keyed = |state: Option<State>| {
            self.rows
                .iter()
                .filter(move |(p, s, _)| *p == part && *s == state)
                .map(|(_, _, style)| style)
        };
        resolve_style(keyed(None).chain(active.into_iter().flat_map(|state| keyed(Some(state)))))
    }

    /// `style` as `part`'s base row: a widget's GPUI `Styled` instance style, layered after the theme's sheet and
    /// before the app's part rows when it styles the element `part` is drawn on.
    pub(crate) fn instance(part: P, style: &StyleRefinement) -> Self {
        Self {
            rows: vec![(part, None, style.clone())],
        }
    }

    /// These rows, then `over`'s: where both style a key, `over` wins (an app's per-instance styles over a shared set).
    pub fn then(&self, over: &Self) -> Self {
        Self {
            rows: self.rows.iter().chain(&over.rows).cloned().collect(),
        }
    }

    /// `part`'s rows, in every state, as `to` of another widget: an app's style for this widget's part carried onto
    /// the widget that draws it (a calendar day drawn by a `Button` takes the day's styles as `ButtonPart::Surface`).
    pub(crate) fn forward<Q: Copy>(&self, part: P, to: Q) -> StyleSheet<Q> {
        StyleSheet {
            rows: self
                .rows
                .iter()
                .filter(|(p, _, _)| *p == part)
                .map(|(_, state, style)| (to, *state, style.clone()))
                .collect(),
        }
    }

    /// `part`'s style for one `state` alone, for a state GPUI applies itself while painting (`.group_active`,
    /// `.focus_visible`, `.hover`).
    pub fn state_style(&self, part: P, state: State) -> StyleRefinement {
        resolve_style(
            self.rows
                .iter()
                .filter(|(p, s, _)| *p == part && *s == Some(state))
                .map(|(_, _, style)| style),
        )
    }
}

/// A semantic-state style builder.
///
/// Visual modifiers come from GPUI's [`Styled`] trait. Unlike a bare
/// [`StyleRefinement`], this wrapper also supports [`FluentBuilder`] helpers
/// such as `when`, `when_some`, and `when_none`.
#[derive(Default)]
pub struct StateStyle {
    refinement: StyleRefinement,
}

impl StateStyle {
    /// The style as the plain refinement it builds (for a widget outside this crate that layers states itself).
    pub fn into_refinement(self) -> StyleRefinement {
        self.refinement
    }
}

impl Styled for StateStyle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.refinement
    }
}

impl FluentBuilder for StateStyle {}

/// Resolves the final style of a control from the semantic-state styles that are currently active.
///
/// The layering order is fixed for every control: the part's base style, then value states such as `checked`,
/// `pressed`, `selected`, or `focused`, then `disabled`, which is always resolved last. Callers pass their active
/// states in that order; inactive states are simply omitted from the iterator. (gpui-base's `instance` argument is
/// the first item here: a part's base style.)
fn resolve_style<'a>(
    active_states: impl IntoIterator<Item = &'a StyleRefinement>,
) -> StyleRefinement {
    let mut style = StyleRefinement::default();
    for state in active_states {
        style.refine(state);
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(build: impl FnOnce(StateStyle) -> StateStyle) -> StyleRefinement {
        build(StateStyle::default()).into_refinement()
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Part {
        Surface,
        Label,
    }

    /// The part × state table: a part's base style, then its active states in `State` order (disabled last),
    /// whatever order the widget lists them in; another part's rows never apply.
    #[test]
    fn part_styles_layer_base_then_states_in_order() {
        let styles = StyleSheet::default()
            .part_state(Part::Surface, State::Disabled, |s| s.opacity(0.5))
            .part(Part::Surface, |s| s.opacity(0.9).border_1())
            .part_state(Part::Surface, State::Hovered, |s| s.opacity(0.8))
            .part_state(Part::Surface, State::Pressed, |s| s.opacity(0.7))
            .part(Part::Label, |s| s.opacity(0.1));
        // (name, active states, expected opacity)
        let rows: [(&str, &[State], f32); 5] = [
            ("base style alone", &[], 0.9),
            ("a state over the base", &[State::Hovered], 0.8),
            (
                "the later state wins",
                &[State::Pressed, State::Hovered],
                0.7,
            ),
            ("disabled last", &[State::Disabled, State::Pressed], 0.5),
            ("an unstyled state changes nothing", &[State::Open], 0.9),
        ];
        for (name, active, opacity) in rows {
            let style = styles.resolve(Part::Surface, active);
            assert_eq!(style.opacity, Some(opacity), "{name}");
            assert!(
                style.border_widths.left.is_some(),
                "{name}: the base style's other fields stay"
            );
        }
        assert_eq!(
            styles.resolve(Part::Label, &[State::Hovered]).opacity,
            Some(0.1)
        );
        assert_eq!(
            styles.state_style(Part::Surface, State::Pressed).opacity,
            Some(0.7)
        );
        assert_eq!(
            styles.state_style(Part::Label, State::Pressed).opacity,
            None
        );
    }

    /// Layering (`then`) and forwarding (`forward`) as rows: (name, styles, part asked, states, expected opacity).
    #[test]
    fn part_styles_layer_and_forward() {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Other {
            Surface,
        }
        let shared = StyleSheet::default()
            .part(Part::Surface, |s| s.opacity(0.9).border_1())
            .part_state(Part::Surface, State::Pressed, |s| s.opacity(0.7))
            .part(Part::Label, |s| s.opacity(0.1));
        let own = StyleSheet::default().part(Part::Surface, |s| s.opacity(0.8));
        let layered = shared.then(&own);
        let forwarded = shared.forward(Part::Surface, Other::Surface);
        let rows: [(&str, StyleRefinement, Option<f32>); 6] = [
            (
                "then: the later set wins",
                layered.resolve(Part::Surface, &[]),
                Some(0.8),
            ),
            (
                "then: an earlier state row still layers over the base",
                layered.resolve(Part::Surface, &[State::Pressed]),
                Some(0.7),
            ),
            (
                "then: other parts kept",
                layered.resolve(Part::Label, &[]),
                Some(0.1),
            ),
            (
                "forward: the base row",
                forwarded.resolve(Other::Surface, &[]),
                Some(0.9),
            ),
            (
                "forward: every state row",
                forwarded.state_style(Other::Surface, State::Pressed),
                Some(0.7),
            ),
            (
                "forward: only the named part",
                shared
                    .forward(Part::Label, Other::Surface)
                    .state_style(Other::Surface, State::Pressed),
                None,
            ),
        ];
        for (name, style, opacity) in rows {
            assert_eq!(style.opacity, opacity, "{name}");
        }
        assert!(
            layered
                .resolve(Part::Surface, &[])
                .border_widths
                .left
                .is_some(),
            "then: the shared base's other fields stay"
        );
    }

    /// G14: a part's material per state, already expressible: a slider thumb that turns to glass while pressed
    /// (dragged) and back. (name, active states, the thumb's backdrop)
    #[test]
    fn a_part_turns_to_glass_in_a_state() {
        use crate::SliderPart;
        use gpui::{Backdrop, BackdropMaterial};
        let lens = BackdropMaterial::clear();
        let styles = StyleSheet::default()
            .part(SliderPart::Thumb, |s| s.opacity(1.))
            .part_state(SliderPart::Thumb, State::Pressed, |s| s.backdrop(lens));
        let rows: [(&str, &[State], Option<Backdrop>); 3] = [
            ("at rest: solid", &[], None),
            (
                "pressed: glass",
                &[State::Pressed],
                Some(Backdrop::Material(lens)),
            ),
            (
                "pressed while focused: still glass",
                &[State::FocusVisible, State::Pressed],
                Some(Backdrop::Material(lens)),
            ),
        ];
        for (name, active, backdrop) in rows {
            let style = styles.resolve(SliderPart::Thumb, active);
            assert_eq!(style.backdrop, backdrop, "{name}");
            assert_eq!(style.opacity, Some(1.), "{name}: the base row stays");
        }
    }

    /// gpui-base's four `resolve_style` tests as rows: (name, instance, active states, expected opacity).
    #[test]
    fn resolve_style_layers_states_over_the_instance() {
        let instance = state(|style| style.opacity(0.9).border_1());
        let checked = state(|style| style.opacity(0.8));
        let disabled = state(|style| style.opacity(0.5));
        let rows: [(&str, Vec<&StyleRefinement>, f32); 3] = [
            (
                "instance_style_is_the_baseline_when_no_state_is_active",
                vec![],
                0.9,
            ),
            (
                "an_active_state_overrides_the_instance_style",
                vec![&checked],
                0.8,
            ),
            (
                "later_states_override_earlier_states",
                vec![&checked, &disabled],
                0.5,
            ),
        ];
        for (name, states, opacity) in rows {
            let resolved = resolve_style(std::iter::once(&instance).chain(states));
            assert_eq!(resolved.opacity, Some(opacity), "{name}");
            // states_only_override_the_fields_they_set
            assert_eq!(resolved.border_widths, instance.border_widths, "{name}");
        }
    }
}
