//! The inlay cards (docs/inlay.md): a web page, a map, the OS's controls, its glass, a thousand switches, the camera
//! and a PDF. Where the target, a key or a permission is missing, the card says so in the view's place.
//!
//! `parallax-inlay-pay-button` has no card: a pay button needs a merchant account with Apple and Google.

use std::ops::Range;

use parallax::gpui::{
    AnyElement, App, Bounds, Context, Hsla, ImageSource, IntoElement, ObjectFit,
    ParentElement as _, Pixels, SharedString, Styled as _, StyledImage as _, WeakEntity, Window,
    canvas, div, img, px, uniform_list,
};
use parallax::icons::icon;
use parallax::widgets::{Button, HStack, Space, Spacer, Text, VStack};
use parallax_inlay::{
    Error, Inlay, InlayIcon, InlayScrollGroup, NativeObject, bundled_asset_address,
};
use parallax_inlay_app_bars::{
    self as chrome, FloatingActionButtonInlayExt as _, ToolbarInlayExt as _,
};
use parallax_inlay_camera::{
    BarcodeFormat, CameraFacing, CameraPreview, CameraSession, CameraSessionEvent,
};
use parallax_inlay_controls::{self as controls, *};
use parallax_inlay_map::{MapCamera, MapCoordinate, MapMarker, MapView, MapViewInlayExt as _};
use parallax_inlay_pdf::{PdfView, PdfViewInlayExt as _};
use parallax_inlay_web_view::{
    WebPageState, WebSession, WebSessionCommand, WebSessionEvent, WebView,
};

use super::Labs;
use crate::screens::control;
use crate::theme::Palette;

const PAGE: &str = "https://parallaxrs.dev/";
/// The web card's buttons: (icon, label, what it asks of the page). To add one: a row.
const PAGE_BUTTONS: [(&str, &str, WebSessionCommand); 3] = [
    ("arrow-left", "Back", WebSessionCommand::GoBack),
    ("arrow-right", "Forward", WebSessionCommand::GoForward),
    ("rotate-cw", "Reload", WebSessionCommand::Reload),
];
/// The map card's places: (name, latitude, longitude). To add one: a row.
const PLACES: [(&str, f64, f64); 3] = [
    ("Lisbon", 38.7223, -9.1393),
    ("Tokyo", 35.6762, 139.6503),
    ("Nairobi", -1.2921, 36.8219),
];
/// What stands in the map's place until it has drawn. Google's map needs a key of the app's own.
const NO_MAP: &str = cfg_select! {
    target_os = "android" => "Google Maps needs an API key, and this build has none.",
    _ => "Waiting for the map. Not every target has one yet.",
};
/// The glass bar's groups, the last one filled with the accent: (id and label, Apple's symbol, Parallax's icon).
const GLASS: [&[(&str, &str, &str)]; 2] = [
    &[
        ("Filter", "line.3.horizontal.decrease", "list-filter"),
        ("Sort", "arrow.up.arrow.down", "arrow-up-down"),
    ],
    &[("Done", "checkmark", "check")],
];
const ROWS: usize = 1_000;
/// The camera card's line until the camera has said anything.
const ASKS_FOR_A_CODE: &str = "Show it a QR code.";

/// What the cards hold between frames. A view comes and goes with its card; its value is the app's.
pub struct State {
    /// Made on the card's first draw (it needs the window), and kept: the page outlives its view.
    page: Option<Result<NativeObject<WebSession>, Error>>,
    page_state: WebPageState,
    place: usize,
    /// Where the map looks: the chosen place, then wherever the person moves it.
    view: MapCamera,
    presses: usize,
    tint: Option<Hsla>,
    sort: SharedString,
    glass: SharedString,
    rows: Vec<bool>,
    /// Made when the person opens it: the OS asks for the camera then.
    camera: Option<Result<NativeObject<CameraSession>, Error>>,
    /// What the camera last said: a code it read, or why it doesn't run.
    seen: SharedString,
    paper: SharedString,
    paper_page: i32,
}

/// A place of `PLACES`.
fn at(place: usize) -> MapCoordinate {
    let (_, latitude, longitude) = PLACES[place];
    MapCoordinate::new(latitude, longitude)
}

/// The map's camera over a place.
fn over(place: usize) -> MapCamera {
    MapCamera::new(at(place), 10.)
}

impl Default for State {
    fn default() -> Self {
        Self {
            page: None,
            page_state: WebPageState::default(),
            place: 0,
            view: over(0),
            presses: 0,
            tint: None,
            sort: "Newest".into(),
            glass: "Press a button on the glass.".into(),
            // Every third on, so a view the engine reuses has to take its new row's value.
            rows: (0..ROWS).map(|row| row % 3 == 0).collect(),
            camera: None,
            seen: ASKS_FOR_A_CODE.into(),
            paper: SharedString::default(),
            paper_page: 0,
        }
    }
}

/// What stands in a view's place: a sentence.
fn placeholder(palette: &Palette, why: impl Into<SharedString>) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(16.))
        .bg(palette.raised)
        .child(div().text_center().child(Text::caption(why)))
        .into_any_element()
}

/// A card's view, at the cards' height.
fn frame(view: impl IntoElement) -> impl IntoElement {
    div()
        .h(px(260.))
        .rounded(px(12.))
        .overflow_hidden()
        .child(view)
}

/// An object's event, for the card that holds it.
fn hear<E: 'static>(
    labs: WeakEntity<Labs>,
    on: impl Fn(&mut State, &E) + 'static,
) -> impl Fn(&E, &mut App) + 'static {
    move |event, cx| {
        // Labs may have closed since: then nobody is left to tell.
        labs.update(cx, |labs, cx| {
            on(&mut labs.inlays, event);
            cx.notify();
        })
        .ok();
    }
}

pub fn web(labs: &mut Labs, window: &mut Window, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let me = cx.weak_entity();
    let page = labs.inlays.page.get_or_insert_with(|| {
        let page = NativeObject::new(WebSession::new(PAGE), window, cx)?;
        page.on_event(hear(me, |state, event| match event {
            WebSessionEvent::PageStateChanged(now) => state.page_state = now.clone(),
            WebSessionEvent::LoadingFailed(why) => state.page_state.title = why.clone(),
            _ => {}
        }));
        Ok(page)
    });
    let page = match page {
        Ok(page) => page.clone(),
        Err(why) => return frame(placeholder(&palette, why.to_string())).into_any_element(),
    };
    let buttons = PAGE_BUTTONS.map(|(glyph, label, command)| {
        let page = page.clone();
        Button::new(label)
            .icon(icon(glyph).size(px(16.)))
            .accessibility_label(label)
            .on_click(move |_, _, cx| page.send_command(command.clone(), cx))
    });
    VStack::new(Space::Related)
        .child(frame(
            Inlay::new("labs-page", WebView::new(page))
                .accessibility_label("Parallax's site")
                .placeholder(placeholder(&palette, "Loading the page."))
                .size_full(),
        ))
        .child(
            HStack::new(Space::Tight)
                .children(buttons)
                .child(Text::caption(labs.inlays.page_state.title.clone())),
        )
        .into_any_element()
}

pub fn map(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let markers = PLACES.iter().enumerate().map(|(i, row)| {
        MapMarker::new(row.0, at(i))
            .title(row.0)
            .color(palette.accent)
    });
    VStack::new(Space::Related)
        .child(frame(
            Inlay::new("labs-map", MapView::new(labs.inlays.view).markers(markers))
                .accessibility_label("Map")
                .placeholder(placeholder(&palette, NO_MAP))
                .on_camera_moved_by_user(cx.listener(|labs, view, _, cx| {
                    labs.inlays.view = *view;
                    cx.notify();
                }))
                .on_marker_tapped(cx.listener(|labs, id: &SharedString, _, cx| {
                    if let Some(place) = PLACES.iter().position(|row| row.0 == id.as_ref()) {
                        labs.inlays.place = place;
                    }
                    cx.notify();
                }))
                .size_full(),
        ))
        .child(
            control(
                "labs-map-place",
                "Place",
                palette.ground,
                SegmentedControl::new(PLACES.map(|row| row.0), labs.inlays.place as i32),
            )
            .on_selected_index_changed(cx.listener(|labs, place, _, cx| {
                labs.inlays.place = *place as usize;
                labs.inlays.view = over(labs.inlays.place);
                cx.notify();
            }))
            .w_full(),
        )
        .into_any_element()
}

/// One of each but the date picker, which is on Edit profile. The values are the elastic cards' where they have one, so
/// the two looks move together.
pub fn stock(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let ground = palette.ground;
    let state = &labs.inlays;
    let tint = state.tint.unwrap_or(palette.accent);
    let sorts = ["Newest", "Loudest", "Kindest"]
        .map(|title| controls::MenuItem::new(title, title).checked(state.sort == title));
    // Their names for a screen reader say what they show.
    let pressed = format!("Pressed {}", state.presses);
    let sorted = format!("Sort: {}", state.sort);
    let press = controls::Button::new(pressed.clone()).tint_color(tint);
    let menu = MenuButton::new(state.sort.clone(), sorts);
    let sizes = SegmentedControl::new(super::SEGMENTS, labs.segment as i32);
    let level = Slider::new(f64::from(labs.level))
        .max_value(100.)
        .tint_color(tint);
    let rows = [
        (
            "Button",
            control("labs-os-button", pressed, ground, press)
                .on_pressed(cx.listener(|labs, _, _, cx| {
                    labs.inlays.presses += 1;
                    cx.notify();
                }))
                .into_any_element(),
        ),
        (
            "Menu",
            control("labs-os-menu", sorted, ground, menu)
                .on_item_chosen(cx.listener(|labs, id: &SharedString, _, cx| {
                    labs.inlays.sort = id.clone();
                    cx.notify();
                }))
                .into_any_element(),
        ),
        (
            "Segments",
            control("labs-os-segments", "Span", ground, sizes)
                .on_selected_index_changed(cx.listener(|labs, at, _, cx| {
                    labs.segment = *at as usize;
                    cx.notify();
                }))
                .into_any_element(),
        ),
        (
            "Stepper",
            control(
                "labs-os-stepper",
                "Guests",
                ground,
                Stepper::new(labs.count.into()).max_value(12.),
            )
            .on_value_changed(cx.listener(|labs, count, _, cx| {
                labs.count = *count as i32;
                cx.notify();
            }))
            .into_any_element(),
        ),
        (
            "Slider",
            control("labs-os-slider", "Level", ground, level)
                .on_value_changed(cx.listener(|labs, level, _, cx| {
                    labs.level = *level as f32;
                    cx.notify();
                }))
                .w(px(160.))
                .into_any_element(),
        ),
        (
            "Switch",
            control(
                "labs-os-switch",
                "On",
                ground,
                Switch::new(labs.on).tint_color(tint),
            )
            .on_toggled(cx.listener(|labs, on, _, cx| {
                labs.on = *on;
                cx.notify();
            }))
            .into_any_element(),
        ),
        (
            "Colour",
            control(
                "labs-os-colour",
                "Tint",
                ground,
                ColorPickerButton::new(tint),
            )
            .on_color_changed(cx.listener(|labs, tint, _, cx| {
                labs.inlays.tint = Some(*tint);
                cx.notify();
            }))
            .into_any_element(),
        ),
    ];
    VStack::new(Space::Related)
        .children(rows.map(|(name, control)| {
            HStack::new(Space::Related)
                .child(Text::body(name))
                .child(Spacer::new())
                .child(control)
        }))
        .into_any_element()
}

/// The OS's glass over a picture GPUI draws: it bends what is under it on iOS and macOS 26 and later.
pub fn glass(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let groups = GLASS.iter().enumerate().map(|(i, items)| {
        let items = items.iter().map(|(label, symbol, path)| {
            chrome::BarItem::new(*label, *label).icon(InlayIcon::new(*symbol, path))
        });
        chrome::BarItemGroup::new(items).accent_filled(i + 1 == GLASS.len())
    });
    let plus = InlayIcon::new("plus", "plus");
    VStack::new(Space::Related)
        .child(frame(
            div()
                .relative()
                .size_full()
                .child(
                    img(ImageSource::from(labs.art[0].clone()))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    Inlay::new("labs-toolbar", chrome::Toolbar::new(groups))
                        .absolute()
                        .top(px(12.))
                        .right(px(12.))
                        .on_item_pressed(cx.listener(|labs, label: &SharedString, _, cx| {
                            labs.inlays.glass = format!("{label} pressed.").into();
                            cx.notify();
                        })),
                )
                .child(
                    Inlay::new(
                        "labs-floating",
                        chrome::FloatingActionButton::new(plus).accessibility_label("New"),
                    )
                    .absolute()
                    .bottom(px(12.))
                    .right(px(12.))
                    .on_pressed(cx.listener(|labs, _, _, cx| {
                        labs.inlays.glass = "New pressed.".into();
                        cx.notify();
                    })),
                ),
        ))
        .child(Text::caption(labs.inlays.glass.clone()))
        .into_any_element()
}

/// A virtual list whose rows each hold a switch: only those on screen have a view, and they scroll as one.
pub fn rows(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let on = labs.inlays.rows.iter().filter(|on| **on).count();
    let list = uniform_list(
        "labs-rows",
        ROWS,
        cx.processor(move |labs: &mut Labs, range: Range<usize>, _, cx| {
            range
                .map(|row| {
                    HStack::new(Space::Related)
                        .h(px(52.))
                        .child(Text::body(format!("Row {}", row + 1)))
                        .child(Spacer::new())
                        .child(
                            control(
                                ("labs-row", row),
                                format!("Row {}", row + 1),
                                palette.ground,
                                Switch::new(labs.inlays.rows[row]).tint_color(palette.accent),
                            )
                            .on_toggled(cx.listener(
                                move |labs, on, _, cx| {
                                    labs.inlays.rows[row] = *on;
                                    cx.notify();
                                },
                            )),
                        )
                })
                .collect()
        }),
    );
    VStack::new(Space::Related)
        .child(frame(InlayScrollGroup::new(
            "labs-switches",
            list.size_full(),
        )))
        .child(Text::caption(format!("{on} of {ROWS} are on.")))
        .into_any_element()
}

pub fn camera(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let state = &labs.inlays;
    let (view, button) = match &state.camera {
        Some(Ok(camera)) => (
            div()
                .size_full()
                .child(
                    Inlay::new("labs-camera", CameraPreview::new(camera.clone()))
                        .accessibility_label("Camera")
                        .placeholder(placeholder(&palette, "Waiting for the camera."))
                        .size_full(),
                )
                // The camera runs only while some of its card shows (its clip by every scroll container and the window).
                // A card that isn't drawn (another section, tab or page) loses its element state, whose release stops
                // the camera.
                .child({
                    let camera = camera.clone();
                    canvas(
                        move |bounds: Bounds<Pixels>, window, cx| {
                            window.use_keyed_state("labs-camera-drawn", cx, |_, cx| {
                                let camera = camera.clone();
                                cx.on_release(move |_, cx| {
                                    camera.update_props(cx, |props| props.running = false);
                                })
                                .detach();
                            });
                            let shown = bounds.intersect(&window.content_mask().bounds);
                            let on = shown.size.width > px(0.) && shown.size.height > px(0.);
                            if camera.props().running != on {
                                camera.update_props(cx, |props| props.running = on);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                })
                .into_any_element(),
            Button::new("labs-camera-close")
                .label("Close the camera")
                .on_click(cx.listener(|labs, _, _, cx| {
                    labs.inlays.camera = None;
                    cx.notify();
                })),
        ),
        closed => (
            placeholder(
                &palette,
                match closed {
                    Some(Err(why)) => why.to_string().into(),
                    _ => SharedString::from("The OS asks for the camera when you open it."),
                },
            ),
            Button::new("labs-camera-open")
                .label("Open the camera")
                .on_click(cx.listener(|labs, _, window, cx| {
                    let camera = NativeObject::new(
                        CameraSession::new(CameraFacing::Back)
                            .scanned_barcode_formats([BarcodeFormat::Qr]),
                        window,
                        cx,
                    );
                    if let Ok(camera) = &camera {
                        camera.on_event(hear(cx.weak_entity(), |state, event| match event {
                            CameraSessionEvent::BarcodeScanned(code) => {
                                state.seen = code.text.clone()
                            }
                            CameraSessionEvent::CameraFailed(why) => state.seen = why.clone(),
                            _ => {}
                        }));
                    }
                    labs.inlays.camera = Some(camera);
                    // The last one may have failed.
                    labs.inlays.seen = ASKS_FOR_A_CODE.into();
                    cx.notify();
                })),
        ),
    };
    VStack::new(Space::Related)
        .child(frame(view))
        .child(
            HStack::new(Space::Related)
                .child(button)
                .child(Text::caption(state.seen.clone())),
        )
        .into_any_element()
}

pub fn pdf(labs: &mut Labs, cx: &mut Context<Labs>) -> AnyElement {
    let palette = Palette::of(cx);
    let state = &labs.inlays;
    VStack::new(Space::Related)
        .child(frame(
            Inlay::new(
                "labs-pdf",
                PdfView::new(bundled_asset_address("paper.pdf")).page_index(state.paper_page),
            )
            .accessibility_label("A two-page document")
            .placeholder(placeholder(
                &palette,
                "Waiting for the document. Not every target shows PDFs yet.",
            ))
            .on_document_opened(cx.listener(|labs, pages, _, cx| {
                labs.inlays.paper = format!("{pages} pages.").into();
                cx.notify();
            }))
            .on_page_index_changed(cx.listener(|labs, page, _, cx| {
                labs.inlays.paper_page = *page;
                labs.inlays.paper = format!("On page {}.", page + 1).into();
                cx.notify();
            }))
            .on_loading_failed(cx.listener(|labs, why: &SharedString, _, cx| {
                labs.inlays.paper = why.clone();
                cx.notify();
            }))
            .size_full(),
        ))
        .child(Text::caption(state.paper.clone()))
        .into_any_element()
}
