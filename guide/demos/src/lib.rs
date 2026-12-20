//! The guide's live demos, one function per `demo=<id>` block in guide/*.md, compiled by `cargo check -p guide-demos`.
//! The docs and this file must match exactly: tests/docs_match.rs fails when a block differs from its function here.
//! To add a demo: write the block in a guide page, paste it here as `demo_<id>`, run `cargo test -p guide-demos`.
//! Every demo has the signature in guide/README.md: `fn demo_<id>(window: &mut Window, cx: &mut App) -> impl IntoElement`.
// Each demo is #[rustfmt::skip]: rustfmt would reflow it and break the exact match tests/docs_match.rs checks.
#![allow(unused_imports, clippy::redundant_closure)]

use parallax::prelude::*;

/// The homepage's "Write it once" sample, shown on the page character for character (so rustfmt keeps off it).
#[rustfmt::skip]
pub mod hello;

/// The docs site's live-demo host: the id → demo table and the web bundle's `mount` (docs/docs-site.md).
pub mod host;

/// The homepage's islands (docs/site.md).
pub mod site;

/// The homepage's "Write it once" app (site_once).
#[rustfmt::skip]
pub mod once;

/// The homepage's widget showcase: the generic widgets composed for its device frames.
pub mod showcase;

/// The homepage's own palette, type and corners as one widgets theme (`data-theme="site"`).
pub mod site_theme;

/// The widget gallery's demos: the looks page's widget sections (docs/site.md, `scripts/gallery-preview.sh`) and
/// the homepage's Widgets tab. The 3D viewport only with the `gallery` feature, so the deployed bundle has no wgpu
/// renderer of its own.
pub mod gallery;

#[rustfmt::skip]
pub fn demo_button(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::button::elastic::{ButtonClicked, ElasticButton, ElasticButtonState, Icon, Phase};
    let save = window.use_keyed_state("save", cx, |_, cx| {
        cx.subscribe_self(|save: &mut ElasticButtonState, _: &ButtonClicked, cx| {
            let next = if save.phase() == Phase::Done { Phase::Idle } else { Phase::Done };
            save.set_phase(next, cx);
        }).detach();
        ElasticButtonState::new(Icon::ArrowUp, cx)
    });
    ElasticButton::new(&save, "Save").phase_labels("Saving", "Saved").icon(Icon::ArrowUp)
}

#[rustfmt::skip]
pub fn demo_button_variants(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::button::elastic::{ElasticButton, ElasticButtonState, Icon, Variant};
    let off = window.use_keyed_state("off", cx, |_, cx| {
        let mut state = ElasticButtonState::new(Icon::Plus, cx);
        state.disabled = true;
        state
    });
    let mut state = |key: &'static str| window.use_keyed_state(key, cx, |_, cx| ElasticButtonState::new(Icon::Plus, cx));
    div().flex().flex_wrap().items_center().gap_2()
        .child(ElasticButton::new(&state("primary"), "Primary").variant(Variant::Primary))
        .child(ElasticButton::new(&state("secondary"), "Secondary").variant(Variant::Secondary).icon(Icon::Plus))
        .child(ElasticButton::new(&state("ghost"), "Ghost").variant(Variant::Ghost))
        .child(ElasticButton::new(&state("next"), "Next").trailing_icon(Icon::ArrowRight))
        .child(ElasticButton::new(&state("add"), "Add").icon_only(Icon::Plus))
        .child(ElasticButton::new(&state("info"), "Info").variant(Variant::Ghost).icon_only_named("info"))
        .child(ElasticButton::new(&off, "Disabled"))
}

#[rustfmt::skip]
pub fn demo_controlled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::generic::{Button, RadioGroup, Select, Slider, Switch, TextField};
    #[derive(Clone)]
    struct Prefs { name: SharedString, theme: Option<usize>, wifi: bool, volume: f32, size: Option<usize> }
    let fresh = || Prefs { name: "Ada".into(), theme: None, wifi: true, volume: 40., size: Some(1) };
    let prefs = window.use_keyed_state("prefs", cx, move |_, _| fresh());
    let Prefs { name, theme, wifi, volume, size } = prefs.read(cx).clone();
    div().flex().flex_col().gap_2()
        // The app keeps the name to 12 characters: a longer edit springs back to what it stored.
        .child(TextField::new("name", name).label("Name").on_change(
            window.listener_for(&prefs, |p, text: &SharedString, _, cx| {
                p.name = text.chars().take(12).collect::<String>().into(); cx.notify() })))
        .child(Select::new("theme", theme, ["Light", "Dark", "System"]).label("Theme").placeholder("Pick one")
            .on_change(window.listener_for(&prefs, |p, i: &Option<usize>, _, cx| { p.theme = *i; cx.notify() })))
        .child(Switch::new("wifi", wifi).label("Wi-Fi").on_change(
            window.listener_for(&prefs, |p, on: &bool, _, cx| { p.wifi = *on; cx.notify() })))
        .child(Slider::new("volume", volume).label("Volume").on_change(
            window.listener_for(&prefs, |p, v: &f32, _, cx| { p.volume = *v; cx.notify() })))
        .child(RadioGroup::new("size", size, ["Small", "Medium", "Large"]).on_change(
            window.listener_for(&prefs, |p, i: &usize, _, cx| { p.size = Some(*i); cx.notify() })))
        .child(Button::new("reset", "Reset").on_click(
            window.listener_for(&prefs, move |p, _, _, cx| { *p = fresh(); cx.notify() })))
}

#[rustfmt::skip]
pub fn demo_switch(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let wifi = window.use_keyed_state("wifi", cx, |_, cx| ElasticSwitchState::new(true, cx));
    ElasticSwitch::new(&wifi).label("Wi-Fi")
}

#[rustfmt::skip]
pub fn demo_checkbox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::checkbox::elastic::{Check, CheckboxState, ElasticCheckbox};
    let files = window.use_keyed_state("files", cx, |_, cx| CheckboxState::checkbox(Check::Mixed, cx));
    ElasticCheckbox::new(&files).label("All files")
}

#[rustfmt::skip]
pub fn demo_radio(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::radio::elastic::{ElasticRadioGroup, RadioState};
    let size = window.use_keyed_state("size", cx, |_, cx| RadioState::radio(3, Some(1), cx));
    ElasticRadioGroup::new(&size, vec!["Small".into(), "Medium".into(), "Large".into()])
}

#[rustfmt::skip]
pub fn demo_slider(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let volume = window.use_keyed_state("volume", cx, |_, cx| ElasticSliderState::new(40., cx));
    ElasticSlider::new(&volume).label("Volume")
}

#[rustfmt::skip]
pub fn demo_progress(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::{feedback::Live, progress::elastic::{ElasticProgress, ProgressModel}};
    let upload = window.use_keyed_state("upload", cx, |_, _| Live::new(|t| ProgressModel::new(0.6, t)));
    div().flex().items_center().gap_4()
        .child(ElasticProgress::bar(&upload, 240.).label("Upload"))
        .child(ElasticProgress::ring(&upload).label("Upload"))
}

#[rustfmt::skip]
pub fn demo_spinner(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::{feedback::Live, spinner::elastic::{ElasticSpinner, SpinnerModel}};
    let busy = window.use_keyed_state("busy", cx, |_, _| Live::new(SpinnerModel::new));
    let done = window.use_keyed_state("done", cx, |_, _| Live::new(|t| SpinnerModel::at(true, t)));
    div().flex().items_center().gap_4()
        .child(ElasticSpinner::new(&busy).label("Loading"))
        .child(ElasticSpinner::new(&done).label("Loaded"))
}

#[rustfmt::skip]
pub fn demo_text_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::text_field::{TextField, elastic::{ElasticField, ElasticFieldState}};
    let name = window.use_keyed_state("name", cx, |_, cx| {
        let editor = cx.new(|cx| TextField::new("name", cx).placeholder("Ada"));
        ElasticFieldState::new(editor, cx)
    });
    ElasticField::new(&name).label("Name")
}

#[rustfmt::skip]
pub fn demo_select(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*, widgets::select::elastic::{ElasticSelect, ElasticSelectState}};
    let fruit = window.use_keyed_state("fruit", cx, |_, cx| {
        let items = ["Apple", "Banana", "Cherry"].map(SelectItem::new);
        let select = cx.new(|cx| SelectState::new(items.to_vec(), Some(1), cx));
        ElasticSelectState::new(select, cx)
    });
    // The list opens below the field, so the field sits at the top.
    div().h_full().child(ElasticSelect::new(&fruit).label("Fruit").placeholder("Pick a fruit").width(300.))
}

#[rustfmt::skip]
pub fn demo_combobox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*, widgets::combobox::elastic::{ElasticCombobox, ElasticComboboxState}};
    let language = window.use_keyed_state("language", cx, |window, cx| {
        let items = ["Rust", "Ruby", "Python", "Swift"].map(SelectItem::new);
        let combo = cx.new(|cx| {
            ComboboxState::new(
                items.to_vec(),
                None,
                |cx| text_field::TextField::new("language-field", cx).placeholder("Type to filter"),
                window,
                cx,
            )
        });
        ElasticComboboxState::new(combo, cx)
    });
    div().h_full().child(ElasticCombobox::new(&language).label("Language").width(300.))
}

#[rustfmt::skip]
pub fn demo_menu(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let menu = window.use_keyed_state("accent", cx, |_, cx| OverlayState::new(OverlayKind::Menu, cx));
    ElasticOverlay::new(&menu).label("Accent")
}

#[rustfmt::skip]
pub fn demo_context_menu(_window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{ContextMenu, MenuItem, PreviewOn}};
    let colors = cx.theme().colors;
    let photo = div().size(px(120.)).rounded(px(12.)).bg(colors.primary).flex().items_center().justify_center()
        .text_color(colors.primary_foreground).child("Photo");
    div().size_full().flex().justify_center().pt(px(40.)).child(
        ContextMenu::new("photo").accessibility_label("Photo").preview_on(PreviewOn::TouchAndMouse).child(photo)
            .items([MenuItem::new("Copy"), MenuItem::new("Share"), MenuItem::separator(), MenuItem::new("Delete").danger()]),
    )
}

#[rustfmt::skip]
pub fn demo_popover(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let details = window.use_keyed_state("details", cx, |_, cx| {
        let mut popover = OverlayState::new(OverlayKind::Popover, cx);
        popover.content.title = "Where files go".into();
        popover.content.lines = vec!["Saved files stay".into(), "on this device.".into()];
        popover
    });
    ElasticOverlay::new(&details).label("Details")
}

#[rustfmt::skip]
pub fn demo_tooltip(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{feedback::Live, tooltip::elastic::{ElasticTooltip, TooltipModel}}};
    use parallax::widgets::button::elastic::{ElasticButton, ElasticButtonState, Icon, Variant};
    let bold = window.use_keyed_state("bold", cx, |_, cx| ElasticButtonState::new(Icon::Dot, cx));
    let tip = window.use_keyed_state("bold-tip", cx, |_, _| Live::new(TooltipModel::new));
    let button = ElasticButton::new(&bold, "Bold").icon_only_named("bold").variant(Variant::Secondary);
    ElasticTooltip::new(&tip, button).text("Bold text")
}

#[rustfmt::skip]
pub fn demo_dialog(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let delete = window.use_keyed_state("delete", cx, |_, cx| {
        let mut dialog = OverlayState::new(OverlayKind::Dialog, cx);
        dialog.content.action = "Delete…".into();
        dialog.content.title = "Delete the file?".into();
        dialog.content.lines = vec!["This cannot be undone.".into()];
        dialog.content.items = vec!["Cancel".into(), "Delete".into()];
        dialog
    });
    ElasticOverlay::new(&delete).label("Delete the file?")
}

#[rustfmt::skip]
pub fn demo_sheet(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("filters").child("Filters").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .sheet(Placement::Bottom)
                .detents([Detent::MEDIUM, Detent::LARGE])
                .title("Filters")
                .child("Drag the handle down to close.")
        });
        if let Err(error) = opened {
            log::error!("cannot open the sheet: {error}");
        }
    })
}

#[rustfmt::skip]
pub fn demo_toast(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{feedback::Live, toast::elastic::{ElasticToast, ToastInput, ToastModel}}};
    use parallax::widgets::button::elastic::{ButtonClicked, ElasticButton, ElasticButtonState, Icon, Variant};
    let show = window.use_keyed_state("show-toast", cx, |_, cx| ElasticButtonState::new(Icon::Check, cx));
    let toast = window.use_keyed_state("saved", cx, |_, cx| {
        // A click shows the toast; a swipe or Escape puts it away.
        cx.subscribe(&show, |toast: &mut Live<ToastModel>, _, _: &ButtonClicked, cx| toast.input(ToastInput::Show, cx))
            .detach();
        Live::new(|t| ToastModel::new(false, t))
    });
    div().flex().flex_col().items_center().gap_4()
        .child(ElasticButton::new(&show, "Show toast").variant(Variant::Primary))
        .child(ElasticToast::new(&toast).message("Saved to this device"))
}

#[rustfmt::skip]
pub fn demo_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::ContainerState, list::{ElasticList, ListModel}}};
    let rows = [("Wi-Fi", "Home"), ("Bluetooth", "On"), ("Battery", "82%")];
    let list = window.use_keyed_state("settings", cx, |_, cx| ContainerState::new(ListModel::new(rows.len(), 0, 0.), cx));
    ElasticList::new(&list, rows.map(|(title, detail)| (title.into(), detail.into())).to_vec())
}

#[rustfmt::skip]
pub fn demo_virtual_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::{Base, ContainerState}, scroll::ScrollModel}};
    use parallax::widgets::containers::virtual_list::{ElasticVirtualList, VirtualMetrics};
    let metrics = VirtualMetrics::derive(Base::DEFAULT, 200., 500);
    let inbox = window.use_keyed_state("inbox", cx, |_, cx| ContainerState::new(ScrollModel::new(metrics.scroll, 0.), cx));
    ElasticVirtualList::new(&inbox, metrics, |row, _| {
        div().h_full().px_3().flex().items_center().child(format!("Message {}", row + 1)).into_any_element()
    })
}

#[rustfmt::skip]
pub fn demo_card_avatar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::ContainerState, avatar::{AvatarModel, ElasticAvatar}}};
    use parallax::widgets::containers::card::{CardModel, ElasticCard};
    let card = window.use_keyed_state("trip", cx, |_, cx| ContainerState::new(CardModel::new(0.), cx));
    let avatar = window.use_keyed_state("ada", cx, |_, cx| ContainerState::new(AvatarModel::new(0.), cx));
    div().flex().items_center().gap_4()
        .child(ElasticCard::new(&card).width(240.).pressable(true).child("Lisbon").child("Three days by the sea"))
        .child(ElasticAvatar::new(&avatar, "Ada Lovelace"))
}

#[rustfmt::skip]
pub fn demo_zoom(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::sync::Arc;
    use parallax::{gpui::{Image, ImageFormat, ObjectFit, img}, prelude::*, widgets::ZoomView};
    let bytes = include_bytes!("../../../site/web/og.png");
    let photo = window.use_keyed_state("photo", cx, |_, _| Arc::new(Image::from_bytes(ImageFormat::PNG, bytes.to_vec())));
    let scale = window.use_keyed_state("scale", cx, |_, _| 1f32);
    let shown = format!("{:.0}%", *scale.read(cx) * 100.);
    div().flex().flex_col().gap_2().w(px(360.))
        .child(div().h(px(190.)).rounded_lg().overflow_hidden().child(
            ZoomView::new("photo", img(photo.read(cx).clone()).size_full().object_fit(ObjectFit::Cover))
                .on_change(window.listener_for(&scale, |scale, now: &f32, _, cx| { *scale = *now; cx.notify() }))))
        .child(shown)
}

#[rustfmt::skip]
pub fn demo_zoom_in_scroll(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::sync::Arc;
    use parallax::{gpui::{Image, ImageFormat, ObjectFit, img}, prelude::*, widgets::{ScrollView, ZoomView}};
    let bytes = include_bytes!("../../../site/web/og.png");
    let photo = window.use_keyed_state("photo", cx, |_, _| Arc::new(Image::from_bytes(ImageFormat::PNG, bytes.to_vec())));
    let photo = photo.read(cx).clone();
    div().w(px(360.)).h(px(320.)).child(ScrollView::new("feed").child(
        div().flex().flex_col().gap_3().children((0..4usize).map(|n| {
            div().flex_none().h(px(180.)).rounded_lg().overflow_hidden()
                .child(ZoomView::new(("post", n), img(photo.clone()).size_full().object_fit(ObjectFit::Cover)))
        }))))
}

#[rustfmt::skip]
pub fn demo_tabs(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let sections = window.use_keyed_state("sections", cx, |_, cx| {
        let mut tabs = OverlayState::new(OverlayKind::Tabs, cx);
        tabs.content.items = vec!["Overview".into(), "Specs".into(), "Reviews".into()];
        tabs.content.lines = vec!["A light, fast laptop".into(), "16 GB, 1 TB".into(), "Loved by its owners".into()];
        tabs
    });
    ElasticOverlay::new(&sections).label("Sections")
}

#[rustfmt::skip]
pub fn demo_segmented(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::choice_kit::ChoiceState};
    use parallax::widgets::segmented::elastic::{ElasticSegmented, SegmentedModel};
    let view = window.use_keyed_state("view", cx, |_, cx| ChoiceState::new(|t| SegmentedModel::new(3, 0, t), cx));
    ElasticSegmented::new(&view, ["Day", "Week", "Month"].map(SharedString::from).to_vec())
}

#[rustfmt::skip]
pub fn demo_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let tabs = window.use_keyed_state("tabs", cx, |_, cx| OverlayState::new(OverlayKind::TabBar, cx));
    ElasticOverlay::new(&tabs).label("Sections")
}

#[rustfmt::skip]
pub fn demo_app_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let bar = window.use_keyed_state("inbox-bar", cx, |_, cx| OverlayState::new(OverlayKind::AppBar, cx));
    ElasticOverlay::new(&bar).label("Inbox")
}

#[rustfmt::skip]
pub fn demo_calendar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::calendar::elastic::{CalendarModel, CalendarTuning};
    let calendar = window.use_keyed_state("calendar", cx, |_, cx| {
        PickerState::new(CalendarModel::new(CalendarTuning::default(), 0.), cx)
    });
    Picker::new(&calendar, 308.).label("Calendar")
}

#[rustfmt::skip]
pub fn demo_date_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::date_picker::elastic::{DatePickerModel, DatePickerTuning};
    let picker = window.use_keyed_state("picker", cx, |_, cx| {
        PickerState::new(DatePickerModel::new(DatePickerTuning::default(), 0.), cx)
    });
    Picker::new(&picker, 316.).label("Pick a date")
}

#[rustfmt::skip]
pub fn demo_time_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::time_field::elastic::{FieldModel, FieldTuning};
    let time = window.use_keyed_state("time", cx, |_, cx| PickerState::new(FieldModel::time(FieldTuning::default(), 0.), cx));
    Picker::new(&time, 160.).label("Start time")
}

#[rustfmt::skip]
pub fn demo_color_picker(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::pickers::{Picker, PickerState}};
    use parallax::widgets::color_picker::elastic::{ColourModel, ColourTuning};
    let picker = window.use_keyed_state("color", cx, |_, cx| PickerState::new(ColourModel::new(ColourTuning::default(), 0.), cx));
    Picker::new(&picker, 256.).label("Colour")
}

#[rustfmt::skip]
pub fn demo_animated(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let wide = window.use_keyed_state("wide", cx, |_, _| false);
    let width = window.animated("width", px(if *wide.read(cx) { 300. } else { 80. }), Spring::GENTLE, cx);
    div().flex().flex_col().gap_2()
        .child(div().h(px(24.)).w(width).bg(rgb(0xff4a1c)))
        .child(Button::new("toggle").child("Toggle").on_click(move |_, _, cx| {
            wide.update(cx, |wide, cx| { *wide = !*wide; cx.notify(); })
        }))
}

#[rustfmt::skip]
pub fn demo_animated_layout(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let cards = window.use_keyed_state("cards", cx, |_, _| vec![1_usize, 2, 3]);
    let (add, flip) = (cards.clone(), cards.clone());
    let shown = cards.read(cx).clone();
    div().flex().flex_col().gap_2().w(px(260.))
        .child(div().flex().gap_2()
            .child(Button::new("add").child("Add").on_click(move |_, _, cx| {
                add.update(cx, |cards, cx| { let next = cards.iter().max().map_or(1, |n| n + 1); cards.insert(0, next); cx.notify(); })
            }))
            .child(Button::new("flip").child("Reverse").on_click(move |_, _, cx| {
                flip.update(cx, |cards, cx| { cards.reverse(); cx.notify(); })
            })))
        .child(div().flex().flex_col().gap_2()
            .animated_layout("cards", Spring::GENTLE)
            .keyed_children(shown.into_iter().map(|n| {
                let cards = cards.clone();
                let card = div().id(n).h(px(36.)).px_3().flex().items_center().rounded_md()
                    .bg(rgb(0xff4a1c)).text_color(rgb(0xffffff)).child(format!("Card {n}: tap to remove"))
                    .on_click(move |_, _, cx| cards.update(cx, |cards, cx| { cards.retain(|c| *c != n); cx.notify(); }));
                (n, card)
            })))
}

#[rustfmt::skip]
pub fn demo_list_layout(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let people = window.use_keyed_state("people", cx, |_, _| vec!["Ada", "Grace", "Alan", "Edsger", "Barbara"]);
    let rotate = people.clone();
    let shown = people.read(cx).clone();
    div().flex().flex_col().gap_2().w(px(280.))
        .child(Button::new("rotate").child("Move the last to the top").on_click(move |_, _, cx| {
            rotate.update(cx, |people, cx| { people.rotate_right(1); cx.notify(); })
        }))
        .child(List::new("people").animated_layout(true).section(ListSection::new("all").rows(
            shown.into_iter().map(|name| {
                let people = people.clone();
                ListRow::new(name).title(name).on_click(move |_, _, cx| {
                    people.update(cx, |people, cx| { people.retain(|p| *p != name); cx.notify(); })
                })
            }),
        )))
}

#[rustfmt::skip]
pub fn demo_flexible_title(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::ScrollHandle, prelude::*, widgets::*};
    let scroll = window.use_keyed_state("mail-scroll", cx, |_, _| ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    div().w(px(320.)).h(px(320.)).flex().flex_col().overflow_hidden()
        .child(AppBar::new("mail").title("Mail").flexible_title(FlexibleTitle::default()).scroll(&scroll).safe_area(false))
        .child(div().id("mail-list").flex_1().overflow_y_scroll().track_scroll(&scroll)
            .children((1..=30).map(|n| div().h(px(44.)).px_3().flex().items_center().child(format!("Message {n}")))))
}

#[rustfmt::skip]
pub fn demo_chain(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*};
    use std::time::Duration;
    div().size(px(48.)).bg(rgb(0xff4a1c))
        .animate("chip")
        .fade_in().duration(Duration::from_millis(300))
        .then().scale(0.6, 1.)
}

#[rustfmt::skip]
pub fn demo_hold_button(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::{rc::Rc, time::Duration};
    use parallax::{gpui::{CustomMaterial, KeyDownEvent, MouseButton, Role, ShaderId, TouchPhase, relative}, motion::*, prelude::*, widgets::{Text, space::Space}};
    use parallax_style::transition::{Props, TransitionExt};

    const HOLD: Duration = Duration::from_millis(900);
    // params[0] is the colour, params[1].x how far it has filled: it brightens towards that edge.
    const GLOW: &str = "// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let glow = exp(-abs(i.local.x - i.size.x * i.params[1].x) / 18.0) * 0.6;
    return vec4<f32>(mix(i.params[0].rgb, vec3<f32>(1.0), glow), i.params[0].a);
}";

    // 1. State: one enum. Dropping the task cancels the hold.
    enum Hold { Idle, Holding { _confirm: Task<()> } }
    struct HoldState { hold: Hold, glow: Option<ShaderId> }

    // 2. The widget: its data, and what it reports.
    type Confirm = Rc<dyn Fn(&mut Window, &mut App)>;
    #[derive(IntoElement)]
    struct HoldButton { id: ElementId, label: SharedString, on_confirm: Confirm }

    impl HoldState {
        fn press(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
            if let Hold::Holding { .. } = self.hold { return }
            let task = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(HOLD).await;
                this.update_in(cx, |this, window, cx| { this.release(cx); confirm(window, cx) }).ok();
            });
            self.hold = Hold::Holding { _confirm: task };
            cx.notify();
        }
        fn release(&mut self, cx: &mut Context<Self>) { self.hold = Hold::Idle; cx.notify() }
    }

    impl RenderOnce for HoldButton {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| HoldState {
                hold: Hold::Idle,
                glow: cx.register_material_shader(GLOW).ok(),
            });
            let (holding, glow) = { let s = state.read(cx); (matches!(s.hold, Hold::Holding { .. }), s.glow) };

            // 3. Motion: it shows the state and never decides it. The timer confirms, not the animation.
            let (target, transition): (f32, Transition) = match holding {
                true => (1., Timing::new(HOLD, Curves::LINEAR).into()),
                false => (0., Spring::SNAPPY.into()),
            };
            let filled = window.animated("fill", target, transition, cx).clamp(0., 1.);

            // 4. Theme: every colour and size is a token.
            let theme = cx.theme().clone();
            let (danger, radius) = (theme.colors.danger.opacity(0.45), theme.radius.full);
            let rgba = parallax::gpui::Rgba::from(danger);

            // 5. Surface: your shader, with a plain colour where it can't run. A full-size pill behind a growing window.
            let pill = div().h_full().w(relative(1. / filled.max(0.001))).rounded(radius);
            let pill = match glow {
                Some(id) => pill.backdrop(CustomMaterial::new(id, danger)
                    .param(0, [rgba.r, rgba.g, rgba.b, rgba.a]).param(1, [filled, 0., 0., 0.])),
                None => pill.bg(danger),
            };
            let fill = div().absolute().left_0().top_0().bottom_0().w(relative(filled)).overflow_hidden().child(pill);

            // 6. Input: mouse, finger, keys and screen readers all reach the same two calls.
            let press = { let (state, confirm) = (state.clone(), self.on_confirm.clone());
                Rc::new(move |window: &mut Window, cx: &mut App| state.update(cx, |s, cx| s.press(confirm.clone(), window, cx))) };
            let release = Rc::new(move |cx: &mut App| state.update(cx, |s, cx| s.release(cx)));
            let confirm = self.on_confirm;

            div().id(self.id).relative().overflow_hidden().flex().items_center().justify_center()
                .h(theme.size.min_touch_target).px(Space::Group.px(window, cx)).rounded(radius)
                .bg(theme.colors.muted).border_2().border_color(theme.colors.border)
                .child(fill)
                .child(div().relative().child(Text::body(self.label.clone())))
                .on_mouse_down(MouseButton::Left, { let press = press.clone(); move |_, window, cx| press(window, cx) })
                .on_mouse_up(MouseButton::Left, { let release = release.clone(); move |_, _, cx| release(cx) })
                .on_mouse_up_out(MouseButton::Left, { let release = release.clone(); move |_, _, cx| release(cx) })
                .on_touch({ let (press, release) = (press.clone(), release.clone()); move |touch, window, cx| match touch.phase {
                    TouchPhase::Started => press(window, cx),
                    TouchPhase::Moved => {}
                    TouchPhase::Ended | TouchPhase::Cancelled => release(cx),
                } })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") { press(window, cx); cx.stop_propagation() }
                })
                .on_key_up(move |_, _, cx| release(cx))
                .tab_index(0).focus_visible(|s| s.border_color(theme.colors.ring))
                .role(Role::Button).aria_label(self.label).aria_description("Hold to confirm")
                .on_a11y_action(parallax::gpui::accesskit::Action::Click, move |_, window, cx| confirm(window, cx))
                .scale(if holding { 0.97 } else { 1. })
                .transition(Props::TRANSFORM, Spring::SNAPPY)
        }
    }

    let deleted = window.use_keyed_state("deleted", cx, |_, _| 0);
    let label = match *deleted.read(cx) { 0 => "Hold to delete".into(), n => format!("Deleted {n}. Again?") };
    HoldButton {
        id: "delete".into(), label: label.into(),
        on_confirm: Rc::new(move |_, cx| deleted.update(cx, |n, cx| { *n += 1; cx.notify() })),
    }
}

#[rustfmt::skip]
pub fn demo_glass(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::BackdropMaterial, prelude::*};
    div().relative().p_6()
        .child(div().absolute().inset_0().flex().children(
            [0xef4444, 0x22c55e, 0x3366cc, 0xeab308].map(|color| div().flex_1().h_full().bg(rgb(color))),
        ))
        .child(div().rounded(px(16.)).p_4().backdrop(BackdropMaterial::glass()).child("Glass"))
}

#[rustfmt::skip]
pub fn demo_hdr(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::{solid_background, white}, prelude::*};
    div().size(px(96.)).bg(solid_background(white()).brightness(2.0))
}

#[rustfmt::skip]
pub fn demo_looks(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    use parallax_looks::LOOKS;
    div().flex().flex_wrap().gap_2().children(LOOKS.map(|(name, look)| {
        Button::new(name).variant(ButtonVariant::Secondary).child(name).on_click(move |_, _, cx| {
            match parallax::platform::behaviour::current_behaviour() {
                Ok(row) => look.theme(Appearance::Dark, &row).set(cx),
                Err(error) => log::error!("no behaviour row: {error}"),
            }
        })
    }))
}
