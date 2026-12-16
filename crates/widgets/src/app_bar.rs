//! An app bar (top navigation bar): leading item (a back button when the linked navigator can pop), title, actions,
//! and a large title that collapses into the bar as content scrolls (UIKit's `prefersLargeTitles`, Flutter's
//! `CupertinoSliverNavigationBar` and `SliverAppBar`, Material 3's `LargeTopAppBar`, React Navigation's header).
//! Written for Parallax: gpui-kit's toolbar.rs and title_bar.rs are a desktop toolbar and window title bar, not a
//! scroll-linked navigation bar; the behaviour follows the sources above (docs/widgets-navigation.md).

use crate::i18n::{Text, text};
use gpui::{
    AnyElement, App, Div, Entity, Hsla, InteractiveElement, Interactivity, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div,
    prelude::FluentBuilder as _, px, transparent_black,
};
use parallax_motion::{Motion, Transition, navigator::Navigator};

use crate::{
    ActiveTheme as _, Button, ButtonVariant, Customize, LayoutDirection, MotionTokens, State,
    StyleSheet, StyledExt as _,
    glass::scroll_edge_material,
    scroll_link::{ScrollBehavior, ScrollLink, ScrollSource},
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
};

/// An app bar's pieces, for [`AppBar::part`] and [`AppBar::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AppBarPart {
    /// The whole bar, safe area included: background, bottom border. GPUI's [`Styled`] on the bar styles it too.
    Root,
    /// The toolbar row: leading item, title, actions.
    Bar,
    /// The box holding the leading item (the back button).
    Leading,
    /// The back button the bar shows when its navigator can pop.
    BackButton,
    /// The toolbar title.
    Title,
    /// The box holding the actions.
    Actions,
    /// The large title's row.
    LargeTitle,
}

/// The transitions an app bar runs; defaults from `theme.motion`. Change them with [`AppBar::motion`]. The collapse
/// itself follows the scroll and runs no transition.
#[derive(Clone)]
#[non_exhaustive]
pub struct AppBarMotion {
    /// The background changing as content scrolls under the bar (`theme.motion.bar`).
    pub tint: Transition,
    /// The toolbar title fading in once the large title has collapsed, and out again (`theme.motion.bar`).
    pub title: Transition,
}

impl AppBarMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            tint: motion.bar.clone(),
            title: motion.bar.clone(),
        }
    }

    /// The scrolled-under tint's transition.
    pub fn tint(mut self, transition: impl Into<Transition>) -> Self {
        self.tint = transition.into();
        self
    }

    /// The toolbar title's fade.
    pub fn title(mut self, transition: impl Into<Transition>) -> Self {
        self.title = transition.into();
        self
    }
}

/// The bar's geometry for one scroll position: pure, so the collapse is a table test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// How much of the toolbar row shows (it slides up under the safe area as `EnterAlways` hides it).
    pub bar: Pixels,
    /// How much of the large title's row shows.
    pub large: Pixels,
    /// Content scrolls under the toolbar.
    pub scrolled_under: bool,
    /// The toolbar title shows (no large title, or the large title has collapsed).
    pub toolbar_title: bool,
}

/// The layout of a bar with toolbar height `bar` and large title height `large` (zero without one), `collapsed` by
/// the scroll link, its content scrolled `offset` from the top.
pub(crate) fn layout(bar: Pixels, large: Pixels, collapsed: Pixels, offset: Pixels) -> Layout {
    let large_shown = (large - collapsed).max(px(0.));
    Layout {
        bar: bar - (collapsed - large).max(px(0.)),
        large: large_shown,
        scrolled_under: offset > large,
        toolbar_title: large_shown <= px(0.),
    }
}

/// How far `behavior` lets a bar collapse: the large title for `ExitUntilCollapsed`, everything for `EnterAlways`.
fn collapse_limit(behavior: ScrollBehavior, bar: Pixels, large: Pixels) -> Pixels {
    match behavior {
        ScrollBehavior::Pinned => px(0.),
        ScrollBehavior::EnterAlways => bar + large,
        ScrollBehavior::ExitUntilCollapsed => large,
    }
}

/// Per-bar state kept across frames: the scroll link, the tint and the toolbar title's opacity.
struct AppBarState {
    link: ScrollLink,
    tint: Motion<Hsla>,
    tint_target: Hsla,
    /// How far content is scrolled under the bar, 0 to 1: what G17's blur fade follows (`motion.tint`'s transition).
    under: Motion<f32>,
    title: Motion<f32>,
    title_target: f32,
}

/// A top navigation bar.
///
/// - Leading: the app's element ([`AppBar::leading`]), else a back button while [`AppBar::navigator`]'s navigator can
///   pop; it calls the navigator's `maybe_pop`, so pop guards hold, as the platform back gesture and key do.
/// - Title: text ([`AppBar::title`]) or the app's element ([`AppBar::title_content`]), a heading for screen readers
///   ([`AppBar::heading_level`], 1 by default); with [`AppBar::large_title`], a large title under the toolbar
///   collapses into it as the content scrolls ([`AppBar::scroll`], [`ScrollBehavior`]).
/// - Actions: the app's elements at the end ([`AppBar::action`]).
///
/// The bar pads itself by the window's top safe area (status bar, notch) and side insets, and tints itself while
/// content scrolls under it (`State::ScrolledUnder`). Node ids: the heading is `<id>-title`, the back button
/// `<id>-back`. A view showing the bar redraws when the navigator changes only if it observes it
/// (`cx.observe(&navigator, |_, _, cx| cx.notify())`).
#[derive(IntoElement)]
pub struct AppBar {
    id: SharedString,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<AppBarPart>,
    motion: Option<Customize<AppBarMotion>>,
    title: Option<SharedString>,
    title_content: Option<AnyElement>,
    large_title: bool,
    flexible: Option<FlexibleTitle>,
    heading_level: usize,
    leading: Option<AnyElement>,
    navigator: Option<Entity<Navigator>>,
    back_label: SharedString,
    back_icon: Option<AnyElement>,
    actions: Vec<AnyElement>,
    scroll: ScrollSource,
    behavior: ScrollBehavior,
    safe_area: bool,
}

impl AppBar {
    /// A bar with no title, pinned.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            title: None,
            title_content: None,
            large_title: false,
            flexible: None,
            heading_level: 1,
            leading: None,
            navigator: None,
            back_label: text(Text::Back).into(),
            back_icon: None,
            actions: Vec::new(),
            scroll: ScrollSource::None,
            behavior: ScrollBehavior::Pinned,
            safe_area: true,
        }
    }

    /// The title: the bar's heading and its accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The app's own element in place of the title text (in the toolbar and the large title); [`AppBar::title`]
    /// stays the heading's name.
    pub fn title_content(mut self, content: impl IntoElement) -> Self {
        self.title_content = Some(content.into_any_element());
        self
    }

    /// Shows the title large under the toolbar, collapsing into it as the content scrolls (with
    /// [`ScrollBehavior::ExitUntilCollapsed`], which this also sets).
    pub fn large_title(mut self, large_title: bool) -> Self {
        self.large_title = large_title;
        if large_title {
            self.behavior = ScrollBehavior::ExitUntilCollapsed;
        }
        self
    }

    /// One title that shrinks from `title.expanded_scale` times its toolbar size into the toolbar as the content
    /// scrolls, rising from under it (Flutter's `SliverAppBar` with a `FlexibleSpaceBar` title), in place of the large
    /// title's cross-fade. It follows the scroll offset ([`AppBar::scroll`], [`AppBar::scroll_offset`]) directly, so
    /// reduce motion leaves it as is. Sets [`AppBar::large_title`]: the large title's row is the room it shrinks out of.
    pub fn flexible_title(self, title: FlexibleTitle) -> Self {
        let mut bar = self.large_title(true);
        bar.flexible = Some(title);
        bar
    }

    /// The title heading's level, from 1 (`aria-level`).
    pub fn heading_level(mut self, level: usize) -> Self {
        self.heading_level = level.max(1);
        self
    }

    /// The leading item, in place of the automatic back button.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// The navigator the back button pops; the button shows while it can pop.
    pub fn navigator(mut self, navigator: &Entity<Navigator>) -> Self {
        self.navigator = Some(navigator.clone());
        self
    }

    /// The back button's accessible name ("Back" by default; iOS reads the previous page's title).
    pub fn back_label(mut self, label: impl Into<SharedString>) -> Self {
        self.back_label = label.into();
        self
    }

    /// The back button's icon in place of the drawn chevron.
    pub fn back_icon(mut self, icon: impl IntoElement) -> Self {
        self.back_icon = Some(icon.into_any_element());
        self
    }

    /// Adds an action at the end of the toolbar.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Links the bar to a GPUI scroll handle (the content's `track_scroll`).
    pub fn scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = ScrollSource::Handle(handle.clone());
        self
    }

    /// Links the bar to an offset the app reads from any other scroller: distance scrolled from the top.
    pub fn scroll_offset(mut self, offset: Pixels) -> Self {
        self.scroll = ScrollSource::Offset(offset);
        self
    }

    /// How the bar answers its scroll ([`ScrollBehavior::Pinned`] unless [`AppBar::large_title`] set otherwise).
    pub fn scroll_behavior(mut self, behavior: ScrollBehavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// The [`crate::Scaffold`]'s wiring: links the bar to the body's scroll unless the app linked it to its own, and
    /// shows `menu` (the drawer's button) as the leading item unless the app set one or the navigator can pop.
    pub(crate) fn in_scaffold(
        mut self,
        body: &ScrollHandle,
        menu: Option<AnyElement>,
        cx: &App,
    ) -> Self {
        if let ScrollSource::None = self.scroll {
            self.scroll = ScrollSource::Handle(body.clone());
        }
        let can_pop = self
            .navigator
            .as_ref()
            .is_some_and(|navigator| navigator.read(cx).can_pop());
        if self.leading.is_none() && !can_pop {
            self.leading = menu;
        }
        self
    }

    /// Whether the bar pads itself by the window's safe area (on by default). Turn it off for a bar that does not
    /// touch the window's edge, inside a frame that is already clear of it.
    pub fn safe_area(mut self, safe_area: bool) -> Self {
        self.safe_area = safe_area;
        self
    }
}

crate::state_style::stylable!(
    AppBar,
    AppBarPart,
    parts,
    "Refines `part` while in `state`: `ScrolledUnder`.",
    AppBarMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for AppBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for AppBar {
    /// Children are actions.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements);
    }
}

impl InteractiveElement for AppBar {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for AppBar {}

/// A back chevron drawn with a path (the web's embedded fonts have no arrow glyph), pointing to the start edge.
fn chevron(size: Pixels, stroke: Pixels, color: Hsla, rtl: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let points = [(0.625, 0.2), (0.325, 0.5), (0.625, 0.8)];
            crate::part_draw::stroke_polyline(window, bounds, &points, rtl, stroke, color);
        },
    )
    .size(size)
}

impl RenderOnce for AppBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, nav) = (theme.colors, theme.size, theme.size.nav);
        let (title_role, large_role, bar_material, edge_fade) = (
            theme.text.title,
            theme.text.display,
            theme.material.bar,
            theme.material.glass.edge_fade,
        );
        let parts = theme
            .styles
            .app_bar
            .then(&StyleSheet::instance(AppBarPart::Root, &self.style))
            .then(&self.parts);
        let reduce_motion = theme.motion.reduce_motion;
        let motion = AppBarMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let scale = cx.text_scale_factor();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let safe = match self.safe_area {
            true => window.insets().safe_area,
            false => gpui::Edges::default(),
        };

        let bar_height = nav.app_bar_height;
        let large_height = match self.large_title {
            true => nav.large_title_height,
            false => px(0.),
        };
        let offset = self.scroll.offset();
        let limit = collapse_limit(self.behavior, bar_height, large_height);
        // The tint and the toolbar title's opacity for a layout: what their motions head for.
        let looks = |layout: Layout| {
            let tint = match layout.scrolled_under {
                true => colors.secondary,
                false => bar_material.background(),
            };
            (tint, if layout.toolbar_title { 1. } else { 0. })
        };
        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| {
                // A bar starts where its first layout puts it, without a fade.
                let (tint, title) = looks(layout(bar_height, large_height, px(0.), offset));
                AppBarState {
                    link: ScrollLink {
                        last: offset,
                        collapsed: px(0.),
                    },
                    tint: Motion::new(tint).with_reduce_motion(reduce_motion),
                    tint_target: tint,
                    under: Motion::new(
                        if layout(bar_height, large_height, px(0.), offset).scrolled_under {
                            1.
                        } else {
                            0.
                        },
                    )
                    .with_reduce_motion(reduce_motion),
                    title: Motion::new(title).with_reduce_motion(reduce_motion),
                    title_target: title,
                }
            },
        );
        let (layout, tint, title_opacity, under) = state.update(cx, |state, cx| {
            state.link = state.link.step(self.behavior, offset, limit);
            let layout = layout(bar_height, large_height, state.link.collapsed, offset);
            let (tint, title) = looks(layout);
            if state.tint_target != tint {
                state.tint_target = tint;
                state.tint.to(tint, motion.tint.clone());
                let under = if layout.scrolled_under { 1. } else { 0. };
                state.under.to(under, motion.tint.clone());
            }
            if state.title_target != title {
                state.title_target = title;
                state.title.to(title, motion.title.clone());
            }
            (
                layout,
                state.tint.sample(window, cx),
                state.title.sample(window, cx),
                state.under.sample(window, cx),
            )
        });

        let states: Vec<State> = layout
            .scrolled_under
            .then_some(State::ScrolledUnder)
            .into_iter()
            .collect();
        let title_id: SharedString = format!("{}-title", self.id).into();
        let back_id: SharedString = format!("{}-back", self.id).into();
        let title_text = self.title.clone().unwrap_or_default();
        let heading_level = self.heading_level;
        // One heading node: the large title while it shows, else the toolbar title.
        let heading = |element: Stateful<Div>, is_heading: bool| {
            element.when(is_heading, |this| {
                this.accessibility_id(title_id.clone())
                    .role(Role::Heading)
                    .aria_level(heading_level)
                    .aria_label(title_text.clone())
            })
        };

        let can_pop = self
            .navigator
            .as_ref()
            .is_some_and(|navigator| navigator.read(cx).can_pop());
        let leading = match (self.leading, can_pop, self.navigator) {
            (Some(leading), _, _) => Some(leading),
            (None, true, Some(navigator)) => Some(
                Button::new(back_id.clone())
                    .accessibility_id(back_id)
                    .accessibility_label(self.back_label)
                    .variant(ButtonVariant::Ghost)
                    .child(match self.back_icon {
                        Some(icon) => icon,
                        None => {
                            chevron(nav.icon_size, size.focus_ring_width, colors.foreground, rtl)
                                .into_any_element()
                        }
                    })
                    .on_click(move |_, window, cx| {
                        navigator.update(cx, |navigator, cx| navigator.maybe_pop(window, cx));
                    })
                    .refine_style(&parts.resolve(AppBarPart::BackButton, &states))
                    .into_any_element(),
            ),
            (None, _, _) => None,
        };

        // The title content is the app's element, shown once: in the large title while it shows, else the toolbar.
        let (toolbar_content, mut large_content) = match (
            self.title_content,
            layout.toolbar_title || self.flexible.is_some(),
        ) {
            (Some(content), true) => (Some(content), None),
            (Some(content), false) => (None, Some(content)),
            (None, _) => (None, None),
        };

        let toolbar_child = match toolbar_content {
            Some(content) => content,
            None => title_text.clone().into_any_element(),
        };
        // The flexible title: scaled by its place, and lowered into the large title's row, unclipped (the bar clips).
        let flexible = self.flexible.map(|flexible| {
            let line = title_role.size * scale * title_role.line_height;
            flexible.place(layout.large, large_height, line)
        });
        let toolbar_title = heading(
            div()
                .id("toolbar-title")
                .flex()
                .items_center()
                .when(nav.center_title, |this| this.justify_center())
                .min_w_0()
                .typeset(title_role, scale)
                .map(|this| match flexible {
                    None => this
                        .overflow_hidden()
                        .opacity(title_opacity)
                        .child(toolbar_child),
                    Some((title_scale, below)) => this.child(
                        div()
                            .relative()
                            .top(below)
                            .min_w_0()
                            .truncate()
                            .typeset(title_role, scale * title_scale)
                            .child(toolbar_child),
                    ),
                })
                .refine_style(&parts.resolve(AppBarPart::Title, &states)),
            !self.large_title || layout.toolbar_title || flexible.is_some(),
        );
        let side = |id: &'static str, part: AppBarPart, children: Vec<AnyElement>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(size.control(crate::ControlSize::Medium).gap)
                .when(nav.center_title, |this| this.flex_1().flex_basis(px(0.)))
                .when(!nav.center_title, |this| this.flex_none())
                .when(part == AppBarPart::Actions, |this| this.justify_end())
                .children(children)
                .refine_style(&parts.resolve(part, &states))
        };
        let bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(size.overlay_offset)
            .px(size.overlay_offset)
            .h(bar_height)
            // `EnterAlways` slides the row up out of the bar, which clips it.
            .mt(layout.bar - bar_height)
            .child(side(
                "leading",
                AppBarPart::Leading,
                leading.into_iter().collect(),
            ))
            .child(toolbar_title.when(!nav.center_title, |this| this.flex_1()))
            .child(side("actions", AppBarPart::Actions, self.actions))
            .refine_style(&parts.resolve(AppBarPart::Bar, &states));

        let large = self.large_title.then(|| {
            // The flexible title draws itself from the toolbar: the large row is only the room it shrinks out of.
            let large_title = match flexible {
                None => Some(heading(
                    div()
                        .id("large-title")
                        .flex()
                        .items_end()
                        .h(large_height)
                        // The large title slides up under the toolbar as it collapses.
                        .mt(layout.large - large_height)
                        .px(size.overlay_padding)
                        .pb(size.overlay_offset)
                        .typeset(large_role, scale)
                        .child(match large_content.take() {
                            Some(content) => content,
                            None => title_text.clone().into_any_element(),
                        }),
                    !layout.toolbar_title,
                )),
                Some(_) => None,
            };
            div()
                .flex_none()
                .h(layout.large)
                .overflow_hidden()
                .children(large_title)
                .refine_style(&parts.resolve(AppBarPart::LargeTitle, &states))
        });

        self.base
            .flex()
            .flex_col()
            .flex_none()
            .overflow_hidden()
            .pt(safe.top)
            .pl(safe.left)
            .pr(safe.right)
            .h(safe.top + layout.bar + layout.large)
            .material(scroll_edge_material(
                bar_material,
                safe.top + layout.bar + layout.large,
                true,
                edge_fade,
                under,
            ))
            .bg(tint)
            .text_color(colors.foreground)
            // A bar `EnterAlways` has hidden keeps no line behind.
            .when(layout.bar > px(0.), |this| this.border_b(size.border_width))
            .border_color(match layout.scrolled_under {
                true => colors.border,
                false => transparent_black(),
            })
            .child(bar)
            .children(large)
            .refine_style(&parts.resolve(AppBarPart::Root, &states))
    }
}

#[cfg(test)]
mod tests;

mod flexible;
pub use flexible::FlexibleTitle;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;
