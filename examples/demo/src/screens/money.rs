//! Money ("Pay anyone"): the balance as a counter that counts up on open and after every payment, the APY line,
//! Send / Add money pills, a payment card under glass that leans toward the pointer and drifts as the page scrolls,
//! a spending budget (ButtonGroup range, LevelBar) and the Activity / Requests / Cards lists under a Segmented.
//!
//! Sending: a bottom sheet (recipient Combobox, an amount keypad of ButtonGroups, a note), then the OS's own alert to
//! confirm (parallax-system; a widget dialog where the OS has none), then a success burst (the arrow morphs into a
//! check, confetti flies) while the balance counts down. The store's world is fixed; this session's payments live
//! here.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use parallax::gpui::BackdropMaterial;
use parallax::gpui::{
    Animation, AnimationExt as _, AnyElement, AppContext as _, Bounds, BoxShadow, Context, Entity,
    FontWeight, Hsla, Image, ImageFormat, ImageSource, InteractiveElement as _, IntoElement,
    MouseMoveEvent, ObjectFit, ParentElement as _, Pixels, Render, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, WeakEntity,
    Window, canvas, div, img, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, relative, rgb,
};
use parallax::icons::{Icon, icon};
use parallax::motion::{
    AnimateExt as _, Chain as _, Controlled as _, ImplicitExt as _, Spring, Timing,
};
use parallax::widgets::actions::{Cancel, Confirm};
use parallax::widgets::button::elastic::Variant;
use parallax::widgets::generic::{self, Combobox, TextField};
use parallax::widgets::{
    ActiveTheme as _, Appearance, Avatar, AvatarSize, Button, ButtonGroup, ButtonGroupKind,
    ButtonGroupSelection, ButtonVariant, ControlSize, Dialog, LevelBar, MenuBuilder as _, MenuItem,
    Modals, Placement, ScrollView, SegmentItem, SegmentedControl, SplitButton, Text,
};
use parallax_inlay::InlayScrollGroup;
use parallax_inlay_controls::{Switch, SwitchInlayExt as _};
use parallax_style::aliases::EASE_OUT;
use parallax_style::choreo::{KeyframesExt as _, keyframes};
use parallax_style::scroll::scroll_value;
use parallax_system::{Alert, AlertButton, alert};

use crate::art::{Art, Style};
use crate::data::{
    self, Activity, Badge, MONEY_BUDGETS, MONEY_CARDS, MONEY_REQUESTS, Party, UserId,
};
use crate::post;
use crate::state::{self, Paraphrase};
use crate::theme::Palette;

/// The lists under the Segmented. To add one: a variant, a row and its arm in `render`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Activity,
    Requests,
    Cards,
}

const LISTS: [(List, &str); 3] = [
    (List::Activity, "Activity"),
    (List::Requests, "Requests"),
    (List::Cards, "Cards"),
];

/// A colour picked from the palette: a table row's tint.
type Tint = fn(&Palette) -> Hsla;

/// A merchant's tile by its kind: (kind, icon, tint). Unknown kinds take the first row. To add one: a row.
const MERCHANTS: [(&str, &str, Tint); 6] = [
    ("Food & Drink", "coffee", |p| p.accent),
    ("Transfer", "landmark", |p| p.repost),
    ("Subscriptions", "croissant", |p| p.gold),
    ("Creator payout", "sparkles", |p| p.accent),
    ("Software", "code", |p| p.like),
    ("Direct deposit", "building-2", |p| p.repost),
];

/// The keypad's rows; "<" deletes.
const KEYS: [[&str; 3]; 4] = [
    ["1", "2", "3"],
    ["4", "5", "6"],
    ["7", "8", "9"],
    [".", "0", "<"],
];

/// The card art's seed (the carbon-and-Tube art palette) and the card's shape (ISO/IEC 7810 ID-1).
const CARD_SEED: u64 = 12;
const CARD_ASPECT: f32 = 1.586;
const CARD_RADIUS: f32 = 18.;
/// The card's white mark: the brand kit's mark with its greys turned to white at falling strength (the greys read
/// muddy on the card's colour). A row per grey: (its fill, the white that replaces it).
const CARD_MARK_FILLS: [(&str, &str); 2] = [
    ("#8A8A8A", "#FFFFFF\" fill-opacity=\"0.7"),
    ("#3D3D3D", "#FFFFFF\" fill-opacity=\"0.42"),
];
/// The EMV chip's contact lines, as fractions of the chip: rows (top, left, width) and full-height columns (left).
const EMV_ROWS: [(f32, f32, f32); 5] = [
    (0.33, 0., 0.36),
    (0.67, 0., 0.36),
    (0.33, 0.64, 0.36),
    (0.67, 0.64, 0.36),
    (0.5, 0.36, 0.28),
];
const EMV_COLUMNS: [f32; 2] = [0.36, 0.64];
/// Confetti: (angle in turns, distance px, tint). To add a piece: a row.
const CONFETTI: [(f32, f32, Tint); 12] = [
    (0.02, 150., |p| p.accent),
    (0.10, 120., |p| p.gold),
    (0.18, 160., |p| p.repost),
    (0.26, 110., |p| p.like),
    (0.34, 150., |p| p.accent),
    (0.42, 125., |p| p.gold),
    (0.50, 165., |p| p.repost),
    (0.58, 115., |p| p.like),
    (0.66, 155., |p| p.accent),
    (0.74, 120., |p| p.gold),
    (0.82, 150., |p| p.repost),
    (0.90, 130., |p| p.like),
];
/// How long the success burst shows.
const BURST: Duration = Duration::from_millis(2600);

/// A payment made this session.
#[derive(Clone)]
struct Payment {
    to: UserId,
    cents: i64,
    note: SharedString,
}

/// The balance counter: it rests at zero for the first frame, then counts to the balance.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Count {
    Opening,
    Counted,
}

/// Where a send is.
enum Flow {
    Idle,
    /// The success burst for payment number `key`.
    Sent {
        key: usize,
        payment: Payment,
    },
}

pub struct Money {
    pub app: Entity<Paraphrase>,
    list: List,
    /// The budget's range, a row of `MONEY_BUDGETS`.
    range: usize,
    sent: Vec<Payment>,
    paid: HashSet<usize>,
    frozen: Vec<bool>,
    count: Count,
    flow: Flow,
    /// Open the send sheet on the first render (the `send` route).
    send_on_open: bool,
    /// Where the pointer is over the card, -1..1 each way; 0 at rest.
    tilt: [f32; 2],
    card_bounds: Rc<Cell<Bounds<Pixels>>>,
    card_art: Art,
    card_mark: Arc<Image>,
    scroll: ScrollHandle,
}

impl Money {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Money {
            app,
            list: List::Activity,
            range: 1,
            sent: Vec::new(),
            paid: HashSet::new(),
            frozen: MONEY_CARDS.iter().map(|card| card.3).collect(),
            count: Count::Opening,
            flow: Flow::Idle,
            send_on_open: false,
            tilt: [0., 0.],
            card_bounds: Rc::new(Cell::new(Bounds::default())),
            card_art: Art::sized(Style::Mesh, CARD_SEED, CARD_ASPECT, 680.),
            card_mark: Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                CARD_MARK_FILLS
                    .iter()
                    .fold(
                        include_str!("../../../../assets/brand/mark.svg").to_string(),
                        |svg, (from, to)| svg.replace(from, to),
                    )
                    .into_bytes(),
            )),
            scroll: ScrollHandle::new(),
        }
    }

    /// Money with the send sheet open (the `send` route).
    pub fn sending(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        Money {
            send_on_open: true,
            ..Self::new(app, cx)
        }
    }

    fn balance(&self, cx: &Context<Self>) -> i64 {
        let store = &self.app.read(cx).store;
        store.balance_cents - self.sent.iter().map(|p| p.cents).sum::<i64>()
    }

    /// The send sheet, over the window.
    fn open_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let money = cx.entity().downgrade();
        let sheet = cx.new(|_| SendSheet {
            money,
            to: None,
            digits: String::new(),
            note: SharedString::default(),
        });
        // A bottom sheet on a phone, as X's, as tall as its content (the default 9/16 cap hides the keypad's last row
        // and Review); a centred dialog beside the side bar.
        let compact = crate::nav::compact(window);
        let opened = Modals::open(window, cx, move |dialog, _, _| {
            let dialog = dialog.title("Send money").child(sheet.clone());
            match compact {
                true => dialog
                    .sheet(Placement::Bottom)
                    .detents([parallax::widgets::dialog::Detent::FitContent]),
                false => dialog.width(px(420.)),
            }
        });
        if let Err(error) = opened {
            log::error!("paraphrase: cannot open the send sheet: {error}");
        }
    }

    /// Asks the OS to confirm `payment` (a widget dialog where it has no alert), then sends it.
    fn confirm(&mut self, payment: Payment, window: &mut Window, cx: &mut Context<Self>) {
        // The sheet goes first: only one modal at a time.
        Modals::close(window, cx).ok();
        let store = self.app.read(cx).store.clone();
        let name = store.user(payment.to).name;
        let title: SharedString = format!("Send {} to {name}?", data::money(payment.cents)).into();
        let message: SharedString = match payment.note.is_empty() {
            true => "Money arrives instantly.".into(),
            false => format!("“{}” · Money arrives instantly.", payment.note).into(),
        };
        let asked = alert(
            window,
            cx,
            Alert::new(title.clone())
                .message(message.clone())
                .button(AlertButton::cancel("Cancel"))
                .button(AlertButton::new("Send")),
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = asked.await;
            this.update_in(cx, |money, window, cx| match answer {
                Ok(Some(1)) => money.send(payment, window, cx),
                Ok(_) => {}
                // No OS alert here (Linux): the widget dialog asks instead.
                Err(_) => {
                    let me = cx.entity().downgrade();
                    let opened = Modals::open(window, cx, move |dialog: Dialog, _, _| {
                        let (me, payment) = (me.clone(), payment.clone());
                        dialog
                            .alert()
                            .title(title.clone())
                            .description(message.clone())
                            .footer(
                                Button::new("send-cancel")
                                    .label("Cancel")
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(Box::new(Cancel), cx)
                                    }),
                            )
                            .footer(Button::new("send-confirm").label("Send").on_click(
                                |_, window, cx| {
                                    window
                                        .dispatch_action(Box::new(Confirm { secondary: false }), cx)
                                },
                            ))
                            .on_ok(move |window, cx| {
                                me.update(cx, |money, cx| money.send(payment.clone(), window, cx))
                                    .is_ok()
                            })
                    });
                    if let Err(error) = opened {
                        log::error!("paraphrase: cannot ask to confirm: {error}");
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Sends `payment`: the balance counts down and the success burst plays.
    fn send(&mut self, payment: Payment, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.sent.len();
        self.sent.insert(0, payment.clone());
        self.flow = Flow::Sent { key, payment };
        self.list = List::Activity;
        state::toast("Payment sent", window, cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BURST).await;
            this.update(cx, |money, cx| {
                if matches!(money.flow, Flow::Sent { key: k, .. } if k == key) {
                    money.flow = Flow::Idle;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The balance: dollars big, cents raised, counting; the APY under it.
    fn balance_block(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let target = match self.count {
            Count::Opening => 0.,
            Count::Counted => self.balance(cx) as f32,
        };
        // The app's reduce-motion setting over the OS's: the balance jumps.
        let shown = match cx.theme().motion.reduce_motion.resolve(cx.reduce_motion()) {
            true => target,
            false => window.animated(
                "money-balance",
                target,
                Timing::new(Duration::from_millis(1100), EASE_OUT),
                cx,
            ),
        };
        let text = data::money(shown.round() as i64);
        let (dollars, cents) = text.split_once('.').unwrap_or((&text, "00"));
        div()
            .px(px(16.))
            .pt(px(20.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .id("balance")
                    .role(Role::Label)
                    .aria_label(SharedString::from(format!(
                        "Balance {}",
                        data::money(self.balance(cx))
                    )))
                    .flex()
                    .items_start()
                    .child(
                        Text::body(dollars.to_string())
                            .text_size(px(48.))
                            .line_height(px(54.))
                            .font_weight(FontWeight::BOLD)
                            .tabular(),
                    )
                    .child(
                        div().pt(px(6.)).pl(px(3.)).child(
                            Text::body(cents.to_string())
                                .text_size(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .tabular(),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon("trending-up").size(px(15.)).color(palette.repost))
                    .child(Text::caption("6.00% APY").text_color(palette.repost))
                    .child(icon("info").size(px(14.)).color(palette.repost)),
            )
            .into_any_element()
    }

    /// Send Money (the bright pill) and Add Money (the quiet one).
    fn pills(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let pill = |id: &'static str, label: &'static str, bg: Hsla, fg: Hsla| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .flex_1()
                .h(px(44.))
                .rounded_full()
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.opacity(0.88))
                .child(
                    Text::body(label)
                        .font_weight(FontWeight::BOLD)
                        .text_color(fg),
                )
        };
        div()
            .px(px(16.))
            .pt(px(20.))
            .flex()
            .gap(px(12.))
            .child(
                pill("send-money", "Send Money", palette.text, palette.ground)
                    .on_click(cx.listener(|money, _, window, cx| money.open_send(window, cx))),
            )
            .child(
                pill("add-money", "Add Money", palette.raised, palette.text).on_click(
                    |_, window, cx| state::toast("Linked bank: Checking 4242", window, cx),
                ),
            )
            .into_any_element()
    }

    /// The card: a Tube-to-pink ID-1 face, shaded toward the bottom, with a specular sheen that leans toward the
    /// pointer and drifts as the page scrolls; the face's content moves a little with the pointer. Two separate glass
    /// chips (View Cards opens the Cards list), the white mark, an EMV chip, the contactless glyph, the holder and the
    /// last four. Highlights are gradients over the rounded face, not stacked discs (they banded) and not shadows
    /// (content masks are square, so a blur would leak past the corners).
    fn card(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let holder: SharedString = store.user(store.me).name.to_uppercase().into();
        let reduce = cx.theme().motion.reduce_motion.resolve(cx.reduce_motion());
        let [tx, ty] = match reduce {
            true => [0., 0.],
            false => [
                window.animated("card-tilt-x", self.tilt[0], Spring::GENTLE, cx),
                window.animated("card-tilt-y", self.tilt[1], Spring::GENTLE, cx),
            ],
        };
        let drift = match reduce {
            true => 0.,
            false => scroll_value(&self.scroll, [0., 400.], [0., 1.]),
        };
        let width = (f32::from(window.viewport_size().width) - 32.).min(380.);
        let height = width / CARD_ASPECT;
        let pad = width * 0.055;
        let white = palette.on_media;
        let black = Hsla::black();
        // The lift under the card: a warm glow on dark ground (a black shadow would vanish), a grey shadow on light.
        let lift = match cx.theme().appearance {
            Appearance::Dark => palette.accent.opacity(0.3),
            Appearance::Light => black.opacity(0.2),
        };
        let bounds = self.card_bounds.clone();
        let tracked = self.card_bounds.clone();
        // A face-sized layer clipped to the card's corners.
        let layer = || div().absolute().inset_0().rounded(px(CARD_RADIUS));
        let chip_glass = BackdropMaterial::glass()
            .milk(0.1)
            .shadow(0.)
            .light_x(-0.5 + tx * 0.8)
            .light_y(-0.86 + ty * 0.6)
            .fallback(black.opacity(0.22));
        let chip = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(11.))
                .py(px(5.))
                .rounded_full()
                .backdrop(chip_glass)
                .border_1()
                .border_color(white.opacity(0.2))
                .child(
                    Text::caption(label)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(white),
                )
        };
        // The pointer moves the sheen's source round the top edge; scrolling pulls it down the face.
        let sheen_angle = 160. + tx * 45. + drift * 25.;
        let sheen_reach = 0.55 - ty * 0.12;
        let (fx, fy) = (tx * 4., ty * 3.);
        div()
            .px(px(16.))
            .pt(px(24.))
            .pb(px(8.))
            .child(
                div()
                    .id("card")
                    .role(Role::Group)
                    .aria_label("Paraphrase Card ending 4242")
                    .relative()
                    .mx_auto()
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(CARD_RADIUS))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(2.), black.opacity(0.22)).blur_radius(px(6.)),
                        BoxShadow::new(px(0.), px(18.), lift)
                            .blur_radius(px(36.))
                            .spread_radius(px(-10.)),
                    ])
                    .bg(linear_gradient(
                        125. + tx * 6.,
                        linear_color_stop(palette.accent, 0.),
                        linear_color_stop(palette.like, 1.),
                    ))
                    .child(
                        canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    // Depth: the lower face falls into shade, which also seats the type.
                    .child(layer().bg(linear_gradient(
                        180.,
                        linear_color_stop(black.opacity(0.), 0.35),
                        linear_color_stop(black.opacity(0.26), 1.),
                    )))
                    // The specular sheen, toward the pointer.
                    .child(layer().bg(linear_gradient(
                        sheen_angle,
                        linear_color_stop(white.opacity(0.26), 0.),
                        linear_color_stop(white.opacity(0.), sheen_reach),
                    )))
                    // The metal edge: a hairline rim, brighter along the top.
                    .child(
                        layer()
                            .border_1()
                            .border_color(white.opacity(0.14))
                            .shadow(vec![
                                BoxShadow::new(px(0.), px(1.), white.opacity(0.3)).inset(),
                            ]),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .left(px(fx))
                            .top(px(fy))
                            .p(px(pad))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_start()
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(8.))
                                            .child(
                                                chip("view-cards", "View Cards")
                                                    .role(Role::Button)
                                                    .aria_label("View Cards")
                                                    .cursor_pointer()
                                                    .hover(|s| s.opacity(0.85))
                                                    .on_click(cx.listener(|money, _, _, cx| {
                                                        money.list = List::Cards;
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(chip("debit", "Debit")),
                                    )
                                    .child(
                                        img(self.card_mark.clone())
                                            .ml(px(tx * 3.))
                                            .size(px(width * 0.085)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(width * 0.12))
                                            .h(px(width * 0.09))
                                            .rounded(px(width * 0.016))
                                            .overflow_hidden()
                                            .bg(linear_gradient(
                                                135.,
                                                linear_color_stop(rgb(0xF2E3B3), 0.),
                                                linear_color_stop(rgb(0xB8975A), 1.),
                                            ))
                                            .border_1()
                                            .border_color(black.opacity(0.18))
                                            .children(EMV_ROWS.map(|(y, x, w)| {
                                                div()
                                                    .absolute()
                                                    .top(relative(y))
                                                    .left(relative(x))
                                                    .w(relative(w))
                                                    .h(px(1.))
                                                    .bg(black.opacity(0.2))
                                            }))
                                            .children(EMV_COLUMNS.map(|x| {
                                                div()
                                                    .absolute()
                                                    .top_0()
                                                    .left(relative(x))
                                                    .w(px(1.))
                                                    .h_full()
                                                    .bg(black.opacity(0.2))
                                            })),
                                    )
                                    .child(
                                        icon("nfc")
                                            .size(px(width * 0.065))
                                            .color(white.opacity(0.9)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_end()
                                    .child(
                                        Text::caption(holder)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(white.opacity(0.9)),
                                    )
                                    .child(
                                        Text::body("•••• 4242")
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .tabular()
                                            .text_color(white),
                                    ),
                            ),
                    )
                    .on_mouse_move(cx.listener(move |money, event: &MouseMoveEvent, _, cx| {
                        let b = tracked.get();
                        if b.size.width <= px(0.) || b.size.height <= px(0.) {
                            return;
                        }
                        let at = event.position - b.origin;
                        money.tilt = [
                            (at.x / b.size.width * 2. - 1.).clamp(-1., 1.),
                            (at.y / b.size.height * 2. - 1.).clamp(-1., 1.),
                        ];
                        cx.notify();
                    }))
                    .on_hover(cx.listener(|money, hovered: &bool, _, cx| {
                        if !hovered {
                            money.tilt = [0., 0.];
                            cx.notify();
                        }
                    })),
            )
            .into_any_element()
    }

    /// The spending budget: a range ButtonGroup and a LevelBar.
    fn budget(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let (range, spent, limit) = MONEY_BUDGETS[self.range % MONEY_BUDGETS.len()];
        let share = spent as f32 / limit as f32;
        div()
            .mx(px(16.))
            .mt(px(24.))
            .p(px(16.))
            .rounded(px(16.))
            .border_1()
            .border_color(palette.hairline)
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(Text::body("Spending").font_weight(FontWeight::BOLD))
                            .child(Text::caption(format!("This {}", range.to_lowercase()))),
                    )
                    .child(
                        ButtonGroup::new("Budget range")
                            .kind(ButtonGroupKind::Connected)
                            .selection(ButtonGroupSelection::Single(Some(self.range)))
                            .size(ControlSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .items(MONEY_BUDGETS.map(|row| SegmentItem::new(row.0)))
                            .on_select({
                                let money = cx.entity();
                                move |at, _, cx| {
                                    money.update(cx, |money, cx| {
                                        money.range = at.min(MONEY_BUDGETS.len() - 1);
                                        cx.notify();
                                    })
                                }
                            }),
                    ),
            )
            .child(
                LevelBar::new("budget")
                    .range(0., 1.)
                    .value(share.min(1.))
                    .offsets([(0.8, None), (1., None)])
                    .accessibility_label("Budget used"),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        Text::caption(format!("{} of {}", data::money(spent), data::money(limit)))
                            .tabular(),
                    )
                    .child(
                        Text::caption(format!("{:.0}%", share * 100.))
                            .font_weight(FontWeight::BOLD),
                    ),
            )
            .into_any_element()
    }

    /// One line of money: a face or a merchant tile, the name and memo, the amount and when.
    // Each call passes a different row's plain values; a struct for them would be built once per call.
    #[allow(clippy::too_many_arguments)]
    fn line(
        &self,
        id: (&'static str, usize),
        party: Party,
        memo: String,
        cents: i64,
        when: &str,
        trailing: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let (face, name, badge): (AnyElement, SharedString, Badge) = match party {
            Party::Person(user) => {
                let person = store.user(user);
                (
                    Avatar::new()
                        .src(person.avatar.image.clone())
                        .size(AvatarSize::Custom(px(40.)))
                        .into_any_element(),
                    person.name.into(),
                    person.badge,
                )
            }
            Party::Merchant { name, kind } => {
                let (_, glyph, tint) = MERCHANTS
                    .iter()
                    .find(|row| row.0 == kind)
                    .unwrap_or(&MERCHANTS[0]);
                (
                    div()
                        .size(px(40.))
                        .rounded(px(10.))
                        .bg(tint(&palette))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(*glyph).size(px(20.)).color(palette.on_media))
                        .into_any_element(),
                    name.into(),
                    Badge::Gold,
                )
            }
        };
        let amount = match cents > 0 {
            true => Text::body(format!("+{}", data::money(cents))).text_color(palette.repost),
            false => Text::body(data::money(-cents)),
        };
        div()
            .id(id)
            .px(px(16.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .hover(|s| s.bg(palette.raised))
            .child(div().flex_none().child(face))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(Text::body(name).font_weight(FontWeight::BOLD).truncate())
                            .children(post::badge(badge, cx)),
                    )
                    .child(Text::muted(memo).truncate()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .child(amount.font_weight(FontWeight::BOLD).tabular())
                    .child(Text::caption(when.to_string())),
            )
            .children(trailing)
            .into_any_element()
    }

    fn activity(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let store = self.app.read(cx).store.clone();
        let mine = self.sent.iter().enumerate().map(|(i, p)| {
            let memo = match p.note.is_empty() {
                true => "Sent".to_string(),
                false => format!("“{}”", p.note),
            };
            self.line(
                ("sent", i),
                Party::Person(p.to),
                memo,
                -p.cents,
                "Just now",
                None,
                cx,
            )
        });
        let mine: Vec<AnyElement> = mine.collect();
        let past = store
            .activity
            .iter()
            .enumerate()
            .map(|(i, a): (usize, &Activity)| {
                let memo = match a.party {
                    Party::Person(_) => format!("“{}”", a.memo),
                    Party::Merchant { kind, .. } => kind.to_string(),
                };
                self.line(("activity", i), a.party, memo, a.cents, a.when, None, cx)
            });
        let past: Vec<AnyElement> = past.collect();
        mine.into_iter().chain(past).collect()
    }

    fn requests(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let head = div()
            .px(px(16.))
            .py(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .child(Text::muted(format!(
                "{} waiting on you",
                MONEY_REQUESTS.len() - self.paid.len()
            )))
            .child(
                SplitButton::new("request")
                    .label("Request")
                    .variant(ButtonVariant::Primary)
                    .on_click(|_, window, cx| state::toast("Request sent", window, cx))
                    .items([
                        MenuItem::new("Request money")
                            .on_select(|window, cx| state::toast("Request sent", window, cx)),
                        MenuItem::new("Split a bill")
                            .on_select(|window, cx| state::toast("Bill split 4 ways", window, cx)),
                        MenuItem::new("Remind everyone")
                            .on_select(|window, cx| state::toast("Reminders sent", window, cx)),
                    ]),
            )
            .into_any_element();
        let rows = MONEY_REQUESTS
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.paid.contains(i))
            .map(|(i, (from, memo, cents, when))| {
                let (from, cents) = (*from, *cents);
                let pay = generic::Button::new(("pay", i), "Pay")
                    .variant(Variant::Primary)
                    .on_click(cx.listener(move |money, _, window, cx| {
                        money.paid.insert(i);
                        money.send(
                            Payment {
                                to: from,
                                cents,
                                note: "request".into(),
                            },
                            window,
                            cx,
                        );
                    }))
                    .into_any_element();
                self.line(
                    ("request-row", i),
                    Party::Person(from),
                    format!("“{memo}”"),
                    -cents,
                    when,
                    Some(div().pl(px(8.)).child(pay).into_any_element()),
                    cx,
                )
            })
            .collect::<Vec<_>>();
        std::iter::once(head).chain(rows).collect()
    }

    fn cards(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = Palette::of(cx);
        MONEY_CARDS
            .iter()
            .enumerate()
            .map(|(i, (name, last, kind, _))| {
                let frozen = self.frozen.get(i).copied().unwrap_or(false);
                div()
                    .px(px(16.))
                    .py(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(56.))
                            .h(px(36.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .when(frozen, |d| d.opacity(0.4))
                            .child(
                                img(ImageSource::from(self.card_art.image.clone()))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                Text::body(format!("{name} ·· {last}"))
                                    .font_weight(FontWeight::BOLD)
                                    .truncate(),
                            )
                            .child(Text::muted(match frozen {
                                true => "Frozen".to_string(),
                                false => kind.to_string(),
                            })),
                    )
                    .child(Text::caption("Freeze").text_color(palette.muted))
                    .child(
                        super::control(
                            ("freeze", i),
                            format!("Freeze {name} {last}"),
                            palette.ground,
                            Switch::new(frozen).tint_color(palette.accent),
                        )
                        .on_toggled(cx.listener(
                            move |money, on, window, cx| {
                                if let Some(slot) = money.frozen.get_mut(i) {
                                    *slot = *on;
                                }
                                cx.notify();
                                state::toast(
                                    if *on { "Card frozen" } else { "Card unfrozen" },
                                    window,
                                    cx,
                                );
                            },
                        )),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The success burst over the page: the arrow becomes a check, confetti flies, the amount and who.
    fn burst(&self, key: usize, payment: &Payment, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let setting = cx.theme().motion.reduce_motion;
        let reduce = setting.resolve(cx.reduce_motion());
        let check: AnyElement = match reduce {
            true => icon("check")
                .size(px(44.))
                .stroke(3.)
                .color(palette.on_accent)
                .into_any_element(),
            false => {
                let colour = palette.on_accent;
                Icon::morph("arrow-right", "check", 0.)
                    .size(px(44.))
                    .stroke(3.)
                    .color(colour)
                    .with_animation(
                        ("check-morph", key),
                        Animation::new(Duration::from_millis(520))
                            .with_easing(parallax::gpui::ease_out_quint()),
                        move |_, t| {
                            Icon::morph("arrow-right", "check", t)
                                .size(px(44.))
                                .stroke(3.)
                                .color(colour)
                        },
                    )
                    .into_any_element()
            }
        };
        let confetti = CONFETTI.iter().enumerate().map(|(i, (turn, reach, tint))| {
            let angle = turn * std::f32::consts::TAU;
            let to = point(px(angle.cos() * reach), px(angle.sin() * reach + 40.));
            div()
                .absolute()
                .size(px(if i % 2 == 0 { 10. } else { 7. }))
                .rounded(px(2.))
                .bg(tint(&palette))
                .animate(("confetti", key * 100 + i))
                .move_keyframes(keyframes([
                    (0., point(px(0.), px(0.))),
                    (0.55, point(to.x, to.y - px(50.))),
                    (1., to),
                ]))
                .fade_keyframes(keyframes([(0., 0.), (0.08, 1.), (0.7, 1.), (1., 0.)]))
                .scale_keyframes(keyframes([(0., 0.3), (0.3, 1.2), (1., 0.8)]))
                .duration(Duration::from_millis(1400))
                // Reduced, each rests at its end: gone.
                .reduce_motion(setting)
        });
        let confetti: Vec<_> = confetti.collect();
        div()
            .id("money-burst")
            .absolute()
            .inset_0()
            .bg(palette.ground.opacity(0.94))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .child(
                div()
                    .relative()
                    .size(px(104.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(confetti)
                    .child(
                        div()
                            .size(px(104.))
                            .rounded_full()
                            .bg(palette.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(check)
                            .animate(("sent-pop", key))
                            .scale_keyframes(keyframes([
                                (0., 0.2),
                                (0.45, 1.15),
                                (0.7, 0.95),
                                (1., 1.),
                            ]))
                            .duration(Duration::from_millis(600))
                            .reduce_motion(setting),
                    ),
            )
            .child(
                Text::body(data::money(payment.cents))
                    .text_size(px(36.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .tabular(),
            )
            .child(Text::muted(format!(
                "Sent to {}",
                store.user(payment.to).name
            )))
            .into_any_element()
    }
}

impl Render for Money {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        if self.count == Count::Opening {
            // Count up from zero from the next frame on.
            cx.on_next_frame(window, |money, _, cx| {
                money.count = Count::Counted;
                cx.notify();
            });
        }
        if self.send_on_open {
            self.send_on_open = false;
            cx.defer_in(window, |money, window, cx| money.open_send(window, cx));
        }
        let list = match self.list {
            List::Activity => self.activity(cx),
            List::Requests => self.requests(cx),
            List::Cards => self.cards(cx),
        };
        let at = LISTS.iter().position(|(l, _)| *l == self.list).unwrap_or(0);
        let burst = match &self.flow {
            Flow::Idle => None,
            Flow::Sent { key, payment } => Some(self.burst(*key, &payment.clone(), cx)),
        };
        let trailing = icon("menu")
            .size(px(20.))
            .color(palette.text)
            .into_any_element();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .child(super::header(
                &self.app,
                cx.entity_id(),
                "Money",
                None,
                Some(trailing),
                window,
                cx,
            ))
            .child(InlayScrollGroup::new(
                "money-page",
                ScrollView::new("money")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .child(self.balance_block(window, cx))
                    .child(self.pills(cx))
                    .child(self.card(window, cx))
                    .child(self.budget(cx))
                    .child(
                        div()
                            .px(px(16.))
                            .pt(px(24.))
                            .pb(px(8.))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                Text::body("Recent activity")
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::EXTRA_BOLD),
                            )
                            .child(
                                SegmentedControl::new("Lists")
                                    .segments(LISTS.map(|row| SegmentItem::new(row.1)))
                                    .selected(at)
                                    .on_change({
                                        let money = cx.entity();
                                        move |at, _, cx| {
                                            money.update(cx, |money, cx| {
                                                money.list = LISTS[at % LISTS.len()].0;
                                                cx.notify();
                                            })
                                        }
                                    }),
                            ),
                    )
                    .children(list)
                    .child(div().h(px(96.))),
            ))
            .children(burst)
    }
}

/// The send sheet: who, how much (the keypad), what for, then Review.
pub struct SendSheet {
    money: WeakEntity<Money>,
    /// A row of `people`.
    to: Option<usize>,
    /// The amount as typed: digits, at most one dot and two decimals.
    digits: String,
    note: SharedString,
}

/// `digits` after pressing `key`: a digit appends (not a third decimal, not past $99,999), "." once, "<" deletes.
fn press(digits: &str, key: &str) -> String {
    let decimals = digits.split_once('.').map(|(_, d)| d.len());
    let whole_full = decimals.is_none() && digits.len() >= 5;
    let mut next = digits.to_string();
    match (key, decimals) {
        ("<", _) => {
            next.pop();
        }
        (".", None) => next.push_str(if digits.is_empty() { "0." } else { "." }),
        (".", Some(_)) | (_, Some(2..)) => {}
        (_, None) if whole_full => {}
        // A leading zero gives way to the first digit.
        (digit, None) if digits == "0" => next = digit.to_string(),
        (digit, _) => next.push_str(digit),
    }
    next
}

/// The amount typed, in cents.
fn cents(digits: &str) -> i64 {
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let whole: i64 = whole.parse().unwrap_or(0);
    let part: i64 = format!("{part:0<2}")[..2].parse().unwrap_or(0);
    whole * 100 + part
}

impl Render for SendSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let Some(money) = self.money.upgrade() else {
            return div().into_any_element();
        };
        let store = money.read(cx).app.read(cx).store.clone();
        let people: Vec<UserId> = (0..store.users.len())
            .filter(|id| *id != store.me)
            .collect();
        let names = people
            .iter()
            .map(|id| format!("{} @{}", store.user(*id).name, store.user(*id).handle))
            .collect::<Vec<_>>();
        let amount = cents(&self.digits);
        let shown = match self.digits.is_empty() {
            true => "$0".to_string(),
            false => format!("${}", self.digits),
        };
        let ready = self.to.is_some() && amount > 0;
        let rows = KEYS.iter().enumerate().map(|(r, row)| {
            ButtonGroup::new(format!("Keypad row {}", r + 1))
                .kind(ButtonGroupKind::Standard)
                .selection(ButtonGroupSelection::None)
                .variant(ButtonVariant::Ghost)
                .items(row.iter().map(|key| match *key {
                    "<" => SegmentItem::new("Delete").icon(icon("delete").size(px(22.))),
                    key => SegmentItem::new(key),
                }))
                .on_select({
                    let sheet = cx.entity();
                    move |at, _, cx| {
                        sheet.update(cx, |sheet, cx| {
                            sheet.digits = press(&sheet.digits, KEYS[r][at % 3]);
                            cx.notify();
                        })
                    }
                })
        });
        let review = generic::Button::new("review", "Review")
            .variant(Variant::Primary)
            .disabled(!ready)
            .on_click(cx.listener(move |sheet, _, window, cx| {
                let Some(to) = sheet.to.and_then(|row| people.get(row).copied()) else {
                    return;
                };
                let payment = Payment {
                    to,
                    cents: cents(&sheet.digits),
                    note: sheet.note.clone(),
                };
                sheet
                    .money
                    .update(cx, |money, cx| money.confirm(payment, window, cx))
                    .ok();
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .pb(px(8.))
            .child(
                Combobox::new("send-to", self.to, names)
                    // As wide as the sheet's content: the field takes a width, not the parent's.
                    .width((f32::from(window.viewport_size().width) - 32.).min(392.))
                    .label("To")
                    .placeholder("Name or @handle")
                    .on_change(cx.listener(|sheet, to: &Option<usize>, _, cx| {
                        sheet.to = *to;
                        cx.notify();
                    })),
            )
            .child(
                div().py(px(8.)).flex().justify_center().child(
                    Text::body(shown)
                        .text_size(px(52.))
                        .line_height(px(60.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .tabular()
                        .text_color(match amount > 0 {
                            true => palette.text,
                            false => palette.muted,
                        }),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .items_center()
                    .children(rows),
            )
            .child(
                TextField::new("send-note", self.note.clone())
                    .placeholder("What's it for?")
                    .on_change(cx.listener(|sheet, note: &SharedString, _, cx| {
                        sheet.note = note.clone();
                        cx.notify();
                    })),
            )
            .child(review)
            .into_any_element()
    }
}
