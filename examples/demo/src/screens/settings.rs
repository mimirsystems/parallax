//! Settings and privacy, as X lays it out: a list of pages, each pushed as its own route (`Route::Setting(page)`).
//!
//! - Display: appearance (Light / Dark / System), the look (Paraphrase's own or an OS look from parallax-looks),
//!   the accent (X's swatches, a ColorPicker, the OS colour panel), text size with a live sample post, reduce motion.
//!   Every change re-themes the whole app at once through `Paraphrase::set_theme`.
//! - Notifications: a Checkbox per kind. Data usage: data saver. Your data: an archive's date range (DatePicker with
//!   presets) saved through the OS's save panel, an import through its file picker, the birthday through its date
//!   picker (parallax-system). Accessibility: what the OS asks for, and the touch feel (a platform's row of the
//!   behaviour table, applied with `parallax::set_gesture_tuning`). About Parallax: version, licences, links.

use parallax::gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use parallax::icons::icon;
use parallax::motion::ReduceMotion;
use parallax::platform::behaviour::behaviour;
use parallax::platform::{CURRENT_TARGET, Target};
use parallax::widgets::jiff::{ToSpan as _, civil};
use parallax::widgets::{
    ActiveTheme as _, Avatar, AvatarSize, Button, ButtonVariant, Checkbox, CheckboxState,
    ColorPicker, ColorPickerEvent, ColorPickerState, DatePicker, DatePickerState, DateRangePreset,
    List, ListRow, ListSection, ScrollView, SegmentItem, SegmentedControl, Select, SelectEvent,
    SelectItem, SelectState, Text,
};
use parallax_inlay::InlayScrollGroup;
use parallax_inlay_controls::{Slider, SliderInlayExt as _, Switch, SwitchInlayExt as _};
use parallax_looks::Look;
use parallax_system::{
    ColourPick, DateMode, DatePick, FilePick, Item, Route as NativeRoute, SaveFile,
};

use crate::nav::{self, Route};
use crate::state::{self, Paraphrase, TEXT_SCALES};
use crate::theme::{self, ACCENTS, Mode, Palette, ThemeChoice};

/// A settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Display,
    Notifications,
    Data,
    Archive,
    Accessibility,
    About,
}

/// The pages in the list's order: (page, its name in `--route setting:<name>`, title, subtitle, icon). To add a
/// page: a variant, a row and its arm in `Settings::page_body`.
pub const PAGES: [(Page, &str, &str, &str, &str); 6] = [
    (
        Page::Display,
        "display",
        "Display",
        "Appearance, look, colour and text size.",
        "sun-moon",
    ),
    (
        Page::Notifications,
        "notifications",
        "Notifications",
        "Choose what Paraphrase tells you about.",
        "bell",
    ),
    (
        Page::Data,
        "data",
        "Data usage",
        "Data saver and how media load.",
        "chart-no-axes-column",
    ),
    (
        Page::Archive,
        "archive",
        "Your data",
        "Download an archive, import posts, your birthday.",
        "download",
    ),
    (
        Page::Accessibility,
        "accessibility",
        "Accessibility",
        "Text size, motion and screen readers.",
        "accessibility",
    ),
    (
        Page::About,
        "about",
        "About Parallax",
        "Version, licences and links.",
        "info",
    ),
];

impl Page {
    /// The page named `name` in `PAGES`.
    pub fn named(name: &str) -> Option<Page> {
        PAGES.iter().find(|row| row.1 == name).map(|row| row.0)
    }

    fn title(self) -> &'static str {
        PAGES
            .iter()
            .find(|row| row.0 == self)
            .map_or("Settings", |row| row.2)
    }
}

/// The look's names on the Select, in `Look`'s own words. To add a look: a row.
const LOOKS: [(Look, &str, &str); 6] = [
    (Look::Neutral, "Paraphrase", "The brand: black, Tube, Geist"),
    (Look::Matter, "Matter", "Android's newest design"),
    (Look::Liquid27, "Liquid 27", "iOS 27's glass"),
    (Look::LaptopLiquid27, "Laptop Liquid 27", "macOS 27's glass"),
    (Look::Doors11, "Doors 11", "Windows 11's Fluent"),
    (Look::Donux, "Donux", "GNOME's Adwaita"),
];

/// The touch feels to try: (label, the platform whose row of the behaviour table it takes; `None`: this device's).
/// To add one: a row.
const FEELS: [(&str, Option<Target>); 3] = [
    ("This device", None),
    ("iPhone", Some(Target::Ios)),
    ("Android", Some(Target::Android)),
];

/// The appearance segments: (mode, label, icon). To add a mode: a row.
const APPEARANCES: [(Mode, &str, &str); 3] = [
    (Mode::Light, "Light", "sun"),
    (Mode::Dark, "Dark", "moon"),
    (Mode::System, "System", "monitor-smartphone"),
];

/// The kinds of notification a person can turn off, by name (`Prefs::notify_off`). To add one: a row.
const NOTIFY: [(&str, &str); 7] = [
    ("likes", "Likes"),
    ("reposts", "Reposts"),
    ("replies", "Replies"),
    ("mentions", "Mentions and tags"),
    ("follows", "New followers"),
    ("spaces", "Spaces you might like"),
    ("messages", "Direct messages"),
];

/// The licences Paraphrase ships under or credits: (what, licence). To add one: a row.
const LICENCES: [(&str, &str); 6] = [
    ("Parallax", "Apache-2.0"),
    ("GPUI (Zed Industries)", "Apache-2.0"),
    ("Code ported from Flutter", "BSD-3-Clause"),
    ("Lucide icons", "ISC"),
    ("Geist and Geist Mono", "SIL OFL 1.1"),
    ("AccessKit", "Apache-2.0 / MIT"),
];

/// Where About Parallax links: (label, URL). To add one: a row.
const LINKS: [(&str, &str); 3] = [
    ("Website", "https://parallaxrs.dev/"),
    ("Source", "https://github.com/xuckless/parallax"),
    (
        "Report an issue",
        "https://github.com/xuckless/parallax/issues",
    ),
];

/// The display page's controls, made on its first draw (a date picker needs the window).
struct Controls {
    look: Entity<SelectState>,
    accent: Entity<ColorPickerState>,
    range: Entity<DatePickerState>,
    _subscriptions: Vec<Subscription>,
}

pub struct Settings {
    pub app: Entity<Paraphrase>,
    /// The list (`None`) or one page.
    page: Option<Page>,
    controls: Option<Controls>,
    /// The font size under a finger on its slider. Re-theming lays out every text again, so the app gets it on release.
    sizing: Option<f64>,
    /// How many files the import picker last answered, shown on the Your data page.
    imported: Option<usize>,
}

impl Settings {
    pub fn new(app: Entity<Paraphrase>, cx: &mut Context<Self>) -> Self {
        Self::page(app, None, cx)
    }

    /// The list (`None`) or `page`.
    pub fn page(app: Entity<Paraphrase>, page: Option<Page>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Settings {
            app,
            page,
            controls: None,
            sizing: None,
            imported: None,
        }
    }

    fn controls(&mut self, window: &mut Window, cx: &mut Context<Self>) -> &Controls {
        let choice = self.app.read(cx).theme;
        let palette = Palette::of(cx);
        self.controls.get_or_insert_with(|| {
            let items = LOOKS
                .iter()
                .map(|(_, name, about)| SelectItem::new(*name).description(*about))
                .collect();
            let at = LOOKS.iter().position(|row| row.0 == choice.look);
            let look = cx.new(|cx| SelectState::new(items, at, cx));
            let accent =
                cx.new(|cx| ColorPickerState::new("accent", cx).default_value(palette.accent));
            let range = cx.new(|cx| DatePickerState::range(window, cx));
            let app = self.app.clone();
            let subscriptions = vec![
                cx.subscribe_in(&look, window, {
                    let app = app.clone();
                    move |_, _, event: &SelectEvent, window, cx| {
                        let SelectEvent::Change(Some(ix)) = event else {
                            return;
                        };
                        let look = LOOKS[*ix].0;
                        app.update(cx, |app, cx| {
                            app.set_theme(ThemeChoice { look, ..app.theme }, window, cx)
                        });
                    }
                }),
                cx.subscribe_in(&accent, window, {
                    let app = app.clone();
                    move |_, _, event: &ColorPickerEvent, window, cx| {
                        if let ColorPickerEvent::Release(colour) = event {
                            let colour = *colour;
                            app.update(cx, |app, cx| app.set_accent(Some(colour), window, cx));
                        }
                    }
                }),
            ];
            Controls {
                look,
                accent,
                range,
                _subscriptions: subscriptions,
            }
        })
    }

    /// The list of pages: X's "Settings and privacy".
    fn list(&self) -> AnyElement {
        let rows = PAGES.iter().map(|(page, name, title, subtitle, glyph)| {
            let (app, page) = (self.app.clone(), *page);
            ListRow::new(*name)
                .leading(icon(*glyph).size(px(22.)))
                .title(*title)
                .subtitle(*subtitle)
                .on_click(move |_, window, cx| nav::push(&app, Route::Setting(page), window, cx))
        });
        List::new("settings")
            .accessibility_label("Settings")
            .section(ListSection::new("pages").rows(rows))
            .into_any_element()
    }

    fn page_body(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match page {
            Page::Display => self.display(window, cx),
            Page::Notifications => self.notifications(cx),
            Page::Data => self.data(cx),
            Page::Archive => self.archive(window, cx),
            Page::Accessibility => self.accessibility(window, cx),
            Page::About => self.about(cx),
        }
    }

    fn display(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let choice = self.app.read(cx).theme;
        let (look, accent) = {
            let c = self.controls(window, cx);
            (c.look.clone(), c.accent.clone())
        };
        let text = super::control(
            "font-size",
            "Font size",
            palette.ground,
            Slider::new(self.sizing.unwrap_or(f64::from(choice.text_scale)))
                .min_value(f64::from(TEXT_SCALES.0))
                .max_value(f64::from(TEXT_SCALES.1))
                .step(0.05)
                .tint_color(palette.accent),
        )
        .on_value_changed(cx.listener(|page, scale, _, _| page.sizing = Some(*scale)))
        .on_value_change_finished(cx.listener(|page, scale, window, cx| {
            page.sizing = None;
            page.app
                .update(cx, |app, cx| app.set_text_scale(*scale as f32, window, cx));
        }));
        let mode_at = APPEARANCES
            .iter()
            .position(|(mode, _, _)| *mode == choice.mode);
        let modes = {
            let app = self.app.clone();
            SegmentedControl::new("appearance")
                .accessibility_label("Appearance")
                .segments(APPEARANCES.iter().map(|(_, label, glyph)| {
                    SegmentItem::new(*label).icon(icon(*glyph).size(px(16.)))
                }))
                .selected(mode_at)
                .on_change(move |ix, window, cx| {
                    let mode = APPEARANCES[ix].0;
                    app.update(cx, |app, cx| {
                        app.set_theme(ThemeChoice { mode, ..app.theme }, window, cx)
                    });
                })
        };
        let swatches = ACCENTS.iter().enumerate().map(|(i, (name, value))| {
            let colour = theme::accent(*value);
            let on = palette.accent == colour;
            let app = self.app.clone();
            let accent = accent.clone();
            div()
                .id(("swatch", i))
                .role(Role::RadioButton)
                .aria_label(*name)
                .aria_selected(on)
                .size(px(40.))
                .rounded_full()
                .bg(colour)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(on, |s| {
                    s.child(
                        icon("check")
                            .size(px(20.))
                            .stroke(3.)
                            .color(palette.on_accent),
                    )
                })
                .on_click(move |_, window, cx| {
                    accent.update(cx, |state, cx| state.set_value(colour, cx));
                    // Tube is the brand's own: back to the look's primary.
                    let pick = (i > 0).then_some(colour);
                    app.update(cx, |app, cx| app.set_accent(pick, window, cx));
                })
        });
        let os_colour = (parallax_system::route(Item::PickColour) != NativeRoute::Unsupported)
            .then(|| {
                let app = self.app.clone();
                Button::new("os-colour")
                    .label("Pick from the system")
                    .icon(icon("pipette").size(px(16.)))
                    .variant(ButtonVariant::Outline)
                    .on_click(move |_, window, cx| {
                        let current = Palette::of(cx).accent;
                        let task =
                            parallax_system::pick_colour(window, cx, ColourPick::new(current));
                        let app = app.clone();
                        window
                            .spawn(cx, async move |cx| {
                                if let Ok(Some(colour)) = task.await {
                                    cx.update(|window, cx| {
                                        app.update(cx, |app, cx| {
                                            app.set_accent(Some(colour), window, cx)
                                        })
                                    })
                                    .ok();
                                }
                            })
                            .detach();
                    })
            });
        let reduce = {
            let app = self.app.clone();
            super::control(
                "reduce-motion",
                "Reduce motion",
                palette.ground,
                Switch::new(choice.reduce_motion == ReduceMotion::Always)
                    .tint_color(palette.accent),
            )
            .on_toggled(move |on, window, cx| {
                let reduce_motion = if *on {
                    ReduceMotion::Always
                } else {
                    ReduceMotion::System
                };
                app.update(cx, |app, cx| {
                    app.set_theme(
                        ThemeChoice {
                            reduce_motion,
                            ..app.theme
                        },
                        window,
                        cx,
                    )
                });
            })
        };
        page_column()
            .child(note(
                "These settings affect every Paraphrase account on this device. The whole app re-themes live.",
            ))
            .child(sample_post(&self.app, cx))
            .child(section("Font size"))
            .child(
                div()
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(Text::caption("Aa"))
                    .child(
                        text.flex_1(),
                    )
                    .child(Text::body("Aa").text_size(px(22.)).font_weight(FontWeight::BOLD)),
            )
            .child(section("Colour"))
            .child(
                div()
                    .px(px(16.))
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(8.))
                    .children(swatches),
            )
            .child(
                div()
                    .px(px(16.))
                    .pt(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        // X's swatches sit above, so the picker keeps only its own field and sliders.
                        ColorPicker::new(&accent)
                            .accessibility_label("Custom accent colour")
                            .swatches([]),
                    )
                    .children(os_colour),
            )
            .child(section("Appearance"))
            .child(div().px(px(16.)).child(modes))
            .child(section("Look"))
            .child(
                div().px(px(16.)).child(
                    Select::new("look", &look)
                        .label("Look")
                        .description("Paraphrase's own brand, or an OS look from parallax-looks"),
                ),
            )
            .child(section("Motion"))
            .child(row_with(
                "Reduce motion",
                "Fewer moving parts: transitions fade instead of slide.",
                reduce,
            ))
            .into_any_element()
    }

    fn notifications(&self, cx: &mut Context<Self>) -> AnyElement {
        let off = &self.app.read(cx).prefs.notify_off;
        let rows = NOTIFY.iter().enumerate().map(|(i, (name, label))| {
            let (app, name) = (self.app.clone(), *name);
            let on = !off.contains(name);
            div().px(px(16.)).py(px(2.)).child(
                Checkbox::new(("notify", i))
                    .checked(on)
                    .accessibility_label(*label)
                    .child(Text::body(*label))
                    .on_change(move |state, _, _, cx| {
                        app.update(cx, |app, cx| {
                            match state {
                                CheckboxState::Checked => app.prefs.notify_off.remove(name),
                                CheckboxState::Unchecked | CheckboxState::Indeterminate => {
                                    app.prefs.notify_off.insert(name)
                                }
                            };
                            cx.notify();
                        })
                    }),
            )
        });
        page_column()
            .child(note(
                "Get push notifications to find out what's going on when you're not on Paraphrase.",
            ))
            .child(section("Tell me about"))
            .children(rows)
            .into_any_element()
    }

    fn data(&self, cx: &mut Context<Self>) -> AnyElement {
        let saver = {
            let app = self.app.clone();
            let palette = Palette::of(cx);
            super::control(
                "data-saver",
                "Data saver",
                palette.ground,
                Switch::new(self.app.read(cx).prefs.data_saver).tint_color(palette.accent),
            )
            .on_toggled(move |on, _, cx| {
                app.update(cx, |app, cx| {
                    app.prefs.data_saver = *on;
                    cx.notify();
                })
            })
        };
        page_column()
            .child(row_with(
                "Data saver",
                "Pictures load at their smallest size and videos don't play by themselves.",
                saver,
            ))
            .child(note(
                "Paraphrase serves pictures as AVIF with a WebP fallback and videos as AV1, HEVC or H.264, like real \
                 social apps; the data saver picks the smallest rendition.",
            ))
            .into_any_element()
    }

    fn archive(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let range = self.controls(window, cx).range.clone();
        let today = range.read(cx).calendar().read(cx).today();
        let presets = [
            ("Last 7 days", 7),
            ("Last 30 days", 30),
            ("Last 90 days", 90),
            ("Last year", 365),
        ]
        .map(|(label, days)| {
            DateRangePreset::range(label, today.saturating_sub(days.days()), today)
        });
        let download = {
            let (app, range) = (self.app.clone(), range.clone());
            Button::new("download")
                .label("Request archive")
                .icon(icon("download").size(px(16.)))
                .variant(ButtonVariant::Primary)
                .on_click(move |_, window, cx| {
                    let picked = range.read(cx).date();
                    let (from, to) = (picked.start(), picked.end());
                    let store = app.read(cx).store.clone();
                    let mine: Vec<String> = store
                        .posts
                        .iter()
                        .filter(|post| post.author == store.me)
                        .map(|post| format!("  {{\"id\": {}, \"text\": {:?}}}", post.id, post.text))
                        .collect();
                    let range_line = match (from, to) {
                        (Some(from), Some(to)) => format!("{from} to {to}"),
                        (Some(day), None) | (None, Some(day)) => day.to_string(),
                        (None, None) => "everything".into(),
                    };
                    let json = format!(
                        "{{\n \"range\": {range_line:?},\n \"posts\": [\n{}\n ]\n}}\n",
                        mine.join(",\n")
                    );
                    let task = parallax_system::save_file(
                        window,
                        cx,
                        SaveFile::new("paraphrase-archive.json", json.into_bytes()),
                    );
                    window
                        .spawn(cx, async move |cx| {
                            let text = match task.await {
                                Ok(Some(saved)) => format!("Saved {}", saved.name),
                                Ok(None) => return,
                                Err(error) => format!("Couldn't save: {error}"),
                            };
                            cx.update(|window, cx| state::toast(text, window, cx)).ok();
                        })
                        .detach();
                })
        };
        let import = Button::new("import")
            .label("Import posts")
            .icon(icon("upload").size(px(16.)))
            .variant(ButtonVariant::Outline)
            .on_click(cx.listener(|_, _, window, cx| {
                let task = parallax_system::pick_files(window, cx, FilePick::new().multiple(true));
                cx.spawn_in(window, async move |this, cx| {
                    let Ok(files) = task.await else {
                        return;
                    };
                    let count = files.len();
                    this.update_in(cx, |this, window, cx| {
                        this.imported = Some(count);
                        state::toast(format!("{count} files ready to import"), window, cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }));
        let birthday = Button::new("birthday")
            .label(match self.app.read(cx).birthday {
                Some(day) => format!("Birthday: {}", day.strftime("%B %-d, %Y")),
                None => "Add your birthday".into(),
            })
            .icon(icon("cake").size(px(16.)))
            .variant(ButtonVariant::Outline)
            .on_click(cx.listener(|this, _, window, cx| {
                let start = this
                    .app
                    .read(cx)
                    .birthday
                    .unwrap_or(civil::date(1995, 6, 15));
                let task = parallax_system::pick_date(
                    window,
                    cx,
                    DatePick::new(DateMode::Date, start.to_datetime(civil::Time::midnight())),
                );
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Some(picked)) = task.await {
                        this.update(cx, |this, cx| {
                            this.app.update(cx, |app, cx| {
                                app.birthday = Some(picked.date());
                                cx.notify();
                            })
                        })
                        .ok();
                    }
                })
                .detach();
            }));
        page_column()
            .child(section("Download an archive of your data"))
            .child(note(
                "Pick the dates to include. Paraphrase writes your posts as JSON where you choose to save them.",
            ))
            .child(
                div().px(px(16.)).child(
                    DatePicker::new("archive-range", &range)
                        .label("Dates")
                        .placeholder("Choose a range")
                        .presets(presets),
                ),
            )
            .child(div().px(px(16.)).pt(px(12.)).child(download))
            .child(section("Import"))
            .child(note(match self.imported {
                Some(n) => format!("{n} files picked. Paraphrase is a demo, so nothing is uploaded."),
                None => "Bring posts from an export file.".into(),
            }))
            .child(div().px(px(16.)).child(import))
            .child(section("Birthday"))
            .child(note("Shown on your profile. Picked with the OS's own date picker."))
            .child(div().px(px(16.)).child(birthday))
            .into_any_element()
    }

    fn accessibility(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let os_scale = cx.text_scale_factor();
        // The feel shown is the row whose tuning the window runs with now.
        let now = window.gesture_tuning();
        let feel_at = FEELS.iter().position(|(_, target)| {
            behaviour(target.or(CURRENT_TARGET)).is_ok_and(|row| row.gesture_tuning(None) == now)
        });
        let feel = SegmentedControl::new("touch-feel")
            .accessibility_label("Touch feel")
            .segments(FEELS.iter().map(|(label, _)| SegmentItem::new(*label)))
            .selected(feel_at)
            .on_change(|ix, window, cx| {
                let tuning = match FEELS[ix].1 {
                    // Back to the platform's own, with the slop the device reports.
                    None => {
                        if let Err(error) = parallax::set_platform_gesture_tuning(cx) {
                            log::warn!("paraphrase: keeping the touch feel: {error}");
                        }
                        cx.gesture_tuning()
                    }
                    Some(target) => match behaviour(Some(target)) {
                        Ok(row) => {
                            let tuning = row.gesture_tuning(None);
                            parallax::set_gesture_tuning(cx, tuning);
                            tuning
                        }
                        Err(error) => {
                            log::warn!("paraphrase: no touch feel for {target:?}: {error}");
                            return;
                        }
                    },
                };
                // The app's tuning covers windows opened later; this one takes it now.
                window.set_gesture_tuning(tuning);
                window.refresh();
            });
        let os_reduce = cx.reduce_motion();
        let inspector = cfg!(debug_assertions).then(|| {
            note("Debug builds: Ctrl+Shift+I (Cmd+Shift+I on a Mac) shows the layout inspector over any screen.")
        });
        page_column()
            .child(section("From your device"))
            .child(row_with(
                "Text size",
                "Your OS's text scale; Paraphrase multiplies every type role by it.",
                Text::body(format!("{:.0}%", os_scale * 100.)),
            ))
            .child(row_with(
                "Reduce motion",
                "When your OS asks, transitions fade instead of slide.",
                Text::body(if os_reduce { "On" } else { "Off" }),
            ))
            .child(section("Touch and scrolling"))
            .child(note(
                "How far a finger moves before a tap becomes a drag, how long a long press takes and how a fling \
                 coasts: this device's own, or another platform's, from Parallax's behaviour table.",
            ))
            .child(div().px(px(16.)).py(px(8.)).child(feel))
            .child(section("Screen readers"))
            .child(note(
                "Every control has a name and a role for VoiceOver, TalkBack, Narrator, Orca and browser screen \
                 readers (AccessKit, and a semantics DOM on the web). Posts read as one item: author, text, \
                 counts; their actions are buttons.",
            ))
            .children(inspector)
            .into_any_element()
    }

    fn about(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let store = self.app.read(cx).store.clone();
        let links = LINKS.iter().enumerate().map(|(i, (label, url))| {
            let url = *url;
            div()
                .id(("link", i))
                .role(Role::Link)
                .aria_label(*label)
                .px(px(16.))
                .py(px(12.))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(|s| s.bg(palette.raised_hover))
                .child(Text::body(*label).text_color(palette.accent))
                .child(icon("external-link").size(px(16.)).color(palette.muted))
                .on_click(move |_, _, cx| cx.open_url(url))
        });
        let licences = LICENCES.iter().map(|(what, licence)| {
            div()
                .px(px(16.))
                .py(px(8.))
                .flex()
                .justify_between()
                .child(Text::body(*what))
                .child(Text::muted(*licence))
        });
        page_column()
            .child(
                div()
                    .px(px(16.))
                    .py(px(32.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .gap(px(12.))
                    .child(super::mark(&store, px(56.), cx))
                    .child(Text::body("Parallax").text_size(px(28.)).font_weight(FontWeight::EXTRA_BOLD))
                    .child(Text::muted(format!(
                        "Paraphrase {} · one Rust codebase on iOS, Android, the web, macOS, Windows and Linux",
                        env!("CARGO_PKG_VERSION")
                    )))
                    .child(Text::caption("Built on GPUI by Zed Industries")),
            )
            .child(section("Links"))
            .children(links)
            .child(section("Licences"))
            .children(licences)
            .into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page;
        let title = page.map_or("Settings", Page::title);
        let body = match page {
            None => self.list(),
            Some(page) => self.page_body(page, window, cx),
        };
        let header = super::header(&self.app, cx.entity_id(), title, None, None, window, cx);
        let body = ScrollView::new(SharedString::from(format!("settings-{title}")))
            .flex_1()
            .child(body);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(InlayScrollGroup::new("settings-page", body))
    }
}

/// A page's column of sections.
fn page_column() -> parallax::gpui::Div {
    div().flex().flex_col().pb(px(48.))
}

/// A section's heading, X's 20 px bold over the rows.
fn section(title: &'static str) -> impl IntoElement {
    div().px(px(16.)).pt(px(24.)).pb(px(12.)).child(
        Text::body(title)
            .text_size(px(20.))
            .font_weight(FontWeight::EXTRA_BOLD),
    )
}

/// Muted explanatory text under a heading.
fn note(text: impl Into<SharedString>) -> impl IntoElement {
    div().px(px(16.)).py(px(4.)).child(Text::muted(text))
}

/// A row: title and explanation on the left, a control on the right.
fn row_with(
    title: &'static str,
    about: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(Text::body(title))
                .child(Text::caption(about)),
        )
        .child(control)
}

/// X's display preview: a post by Paraphrase, drawn in the current theme, text size and accent.
fn sample_post(app: &Entity<Paraphrase>, cx: &App) -> impl IntoElement {
    let palette = Palette::of(cx);
    let store = app.read(cx).store.clone();
    let me = store.user(store.me);
    let body = cx.theme().text.body;
    div()
        .mx(px(16.))
        .my(px(12.))
        .p(px(16.))
        .rounded(px(16.))
        .border_1()
        .border_color(palette.hairline)
        .flex()
        .gap(px(12.))
        .child(
            Avatar::new()
                .src(me.avatar.image.clone())
                .size(AvatarSize::Custom(px(40.)))
                .accessibility_label(me.name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(Text::body("Paraphrase").font_weight(FontWeight::BOLD))
                        .child(icon("badge-check").size(px(18.)).color(palette.accent))
                        .child(Text::muted("@paraphrase · 1m")),
                )
                .child(theme::typeset(
                    div().child(
                        "At the heart of Paraphrase are short messages called posts, just like this one, which can \
                         include photos, videos, links, text, hashtags and mentions like ",
                    ),
                    body,
                    cx,
                ))
                .child(Text::body("@parallax").text_color(palette.accent)),
        )
}
