//! `map_view` on MapLibre GL JS (docs/inlay-media-web.md), which the app brings: the page's own `<script>`, or the files
//! in its assets. Nothing is fetched from anyone else's server for it.
//!
//! Markers kept by id and telling only the person's moves are ported from expo/exact packages/maps/web/index.js
//! @ dab9715. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use js_sys::{JSON, Promise};
use parallax::gpui::{App, Edges, Hsla, Rgba, SharedString, Window};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    TakePictureForGlass,
};
use serde_json::{Value as Json, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Event, HtmlElement};

use crate::{MapCamera, MapCoordinate, MapMarker, MapViewCommand, MapViewEvent, MapViewProps};
use parallax_inlay::web::{self as dom, DrawnCanvasForGlass, Listener};

#[wasm_bindgen]
extern "C" {
    /// Both resolve when called, which is after [`library`].
    #[wasm_bindgen(js_namespace = maplibregl, js_name = Map)]
    type GlMap;
    #[wasm_bindgen(constructor, catch, js_namespace = maplibregl, js_class = "Map")]
    fn new(options: &JsValue) -> Result<GlMap, JsValue>;

    #[wasm_bindgen(js_namespace = maplibregl, js_name = Marker)]
    type GlMarker;
    #[wasm_bindgen(constructor, catch, js_namespace = maplibregl, js_class = "Marker")]
    fn new(options: &JsValue) -> Result<GlMarker, JsValue>;
}

/// Where an app puts MapLibre when its page has no `<script>` for it: next to `index.html`, as `cargo parallax build
/// web` lays assets out.
const SCRIPT: &str = "assets/maplibre-gl.js";
const SHEET: &str = "assets/maplibre-gl.css";

/// The spec's zoom is the web's, of 256 px tiles; MapLibre's are 512 px wide (as in map.rs).
const ZOOM: f64 = 1.;

/// How far MapLibre tilts by itself, in degrees.
const STEEPEST: f64 = 60.;

/// The props MapLibre's handlers are turned on and off by.
const GESTURES: u64 = MapViewProps::SCROLL_GESTURE_ENABLED
    | MapViewProps::ZOOM_GESTURE_ENABLED
    | MapViewProps::ROTATE_GESTURE_ENABLED
    | MapViewProps::PITCH_GESTURE_ENABLED;

pub fn map_view(
    event_sender: InlayEventSender,
    _: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let place = dom::element("map_view", "div", &[("style", dom::FILL)])?;
    let view = Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        place,
        props: RefCell::default(),
        map: RefCell::default(),
        flying: Cell::new(false),
        markers: RefCell::default(),
        person: RefCell::default(),
        on: RefCell::default(),
        glass: OnceCell::new(),
    });
    let this = Rc::downgrade(&view);
    spawn_local(async move {
        let library = library().await;
        let Some(view) = this.upgrade() else { return };
        if let Err(error) = library.and_then(|()| view.start()) {
            let why = format!(
                "no map: {} (docs/inlay-media-web.md says how an app brings MapLibre)",
                dom::message(&error)
            );
            log::error!("inlay-map: {why}");
            view.event_sender.view_failed(why);
        }
    });
    Ok(view)
}

/// Waits for MapLibre: the page's, or the assets', asked for once by whichever map is first.
async fn library() -> Result<(), JsValue> {
    let global: JsValue = js_sys::global().into();
    if !dom::get(&global, "maplibregl").is_undefined() {
        return Ok(());
    }
    let document = dom::document().ok_or("no document")?;
    let script = match document.get_element_by_id(SCRIPT) {
        Some(script) => script,
        None => {
            let sheet = document.create_element("link")?;
            sheet.set_attribute("rel", "stylesheet")?;
            sheet.set_attribute("href", SHEET)?;
            let script = document.create_element("script")?;
            script.set_id(SCRIPT);
            script.set_attribute("src", SCRIPT)?;
            let head = document.head().ok_or("no <head>")?;
            head.append_child(&sheet)?;
            head.append_child(&script)?;
            script
        }
    };
    let loaded = Promise::new(&mut |resolve, reject| {
        for (event, then) in [("load", resolve), ("error", reject)] {
            script
                .add_event_listener_with_callback(event, &then)
                .unwrap_or_else(|error| log::error!("inlay-map: {}", dom::message(&error)));
        }
    });
    JsFuture::from(loaded).await.map_err(|_| {
        // So that the next map asks again, here and below.
        script.remove();
        JsValue::from(format!("{SCRIPT} did not load"))
    })?;
    if dom::get(&global, "maplibregl").is_undefined() {
        script.remove();
        return Err(format!("{SCRIPT} is not MapLibre GL JS").into());
    }
    Ok(())
}

struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    place: HtmlElement,
    props: RefCell<MapViewProps>,
    map: RefCell<Map>,
    /// On the way to a `fly_to`, with the tilt free until it is there.
    flying: Cell<bool>,
    markers: RefCell<HashMap<SharedString, Pin>>,
    /// The person's dot, while the app wants one.
    person: RefCell<Option<Person>>,
    /// What the map calls, kept for as long as it may.
    on: RefCell<Vec<Call>>,
    /// Its pictures for the glass over it, once the view is in a window.
    glass: OnceCell<Rc<DrawnCanvasForGlass>>,
}

#[derive(Default)]
enum Map {
    /// Until MapLibre is there.
    #[default]
    None,
    /// Its style is on the way.
    Loading(JsValue),
    /// The style has come: the map takes the app's lines and areas.
    Styled(JsValue),
}

struct Pin {
    marker: MapMarker,
    shown: JsValue,
    _tapped: Listener,
}

struct Person {
    watch: i32,
    geolocation: JsValue,
    /// On the map since the first place came.
    dot: Rc<RefCell<Option<JsValue>>>,
    _moved: Call,
}

impl Drop for Person {
    fn drop(&mut self) {
        dom::call(&self.geolocation, "clearWatch", &[&self.watch.into()]).ok();
        if let Some(dot) = self.dot.take() {
            dom::call(&dot, "remove", &[]).ok();
        }
    }
}

type Call = Closure<dyn Fn(JsValue)>;
type Does = fn(&View, JsValue);

/// What the map's events do. Extend with a row per event.
const EVENTS: [(&str, Does); 6] = [
    ("moveend", View::moved),
    ("click", |view, event| {
        if let Some(at) = place(&dom::get(&event, "lngLat")) {
            MapViewEvent::MapTapped(at).send_to_app(&view.event_sender);
        }
    }),
    ("style.load", |view, _| {
        view.turn(Map::Styled);
        view.draw();
    }),
    ("render", |view, _| {
        let canvas = view.call("getCanvas", &[]).map(JsValue::dyn_into);
        if let (Some(glass), Some(Ok(canvas))) = (view.glass.get(), canvas) {
            glass.drawn(&canvas);
        }
    }),
    // Everything in sight is there.
    ("load", |view, _| view.event_sender.first_frame_drawn()),
    ("error", |view, event| {
        let why = dom::message(&dom::get(&event, "error"));
        log::warn!("inlay-map: {why}");
        if view.is_styled() {
            // A tile that did not come: the map shows without, as an OS's map without a network does.
            view.event_sender.first_frame_drawn();
        } else if dom::get(&event, "sourceId").is_undefined() {
            // The style; only a tile of the style before has a source.
            MapViewEvent::LoadingFailed(why.into()).send_to_app(&view.event_sender);
        }
    }),
];

impl View {
    fn start(&self) -> Result<(), JsValue> {
        let props = self.props.borrow().clone();
        let mut options = camera(&props.camera);
        options["style"] = json!(props.maplibre_style_url.as_ref());
        options["maxPitch"] = json!(STEEPEST);
        // After any drag it would turn a map that is nearly north, also one that may not turn.
        options["bearingSnap"] = json!(0);
        let options = js(&options)?;
        dom::set(&options, "container", &self.place);
        let map: JsValue = GlMap::new(&options)?.into();
        let on = EVENTS
            .iter()
            .map(|(event, does)| {
                let (this, does) = (self.this.clone(), *does);
                let call = Call::new(move |event| {
                    if let Some(view) = this.upgrade() {
                        does(&view, event);
                    }
                });
                dom::call(&map, "on", &[&(*event).into(), call.as_ref()])?;
                Ok(call)
            })
            .collect::<Result<_, JsValue>>()?;
        self.on.replace(on);
        self.map.replace(Map::Loading(map));
        self.set(!MapViewProps::MAPLIBRE_STYLE_URL);
        Ok(())
    }

    fn map(&self) -> Option<JsValue> {
        match &*self.map.borrow() {
            Map::None => None,
            Map::Loading(map) | Map::Styled(map) => Some(map.clone()),
        }
    }

    fn is_styled(&self) -> bool {
        matches!(*self.map.borrow(), Map::Styled(_))
    }

    /// The map there is, with its style now on the way or come.
    fn turn(&self, to: fn(JsValue) -> Map) {
        if let Some(map) = self.map() {
            self.map.replace(to(map));
        }
    }

    /// Calls the map's method, once there is a map.
    fn call(&self, name: &str, arguments: &[&JsValue]) -> Option<JsValue> {
        dom::call(&self.map()?, name, arguments)
            .inspect_err(|error| log::error!("inlay-map: {name}: {}", dom::message(error)))
            .ok()
    }

    fn set(&self, mask: u64) {
        let props = self.props.borrow().clone();
        let has = |bits| mask & bits != 0;
        if has(MapViewProps::MAPLIBRE_STYLE_URL) {
            self.turn(Map::Loading);
            // Made anew: a difference would drop the app's lines and areas and say no `style.load`.
            self.with(&json!({"diff": false}), |options| {
                self.call(
                    "setStyle",
                    &[&props.maplibre_style_url.as_ref().into(), options],
                )
            });
        }
        if has(MapViewProps::CONTENT_INSETS) {
            let Edges {
                top,
                right,
                bottom,
                left,
            } = props.content_insets;
            let padding = json!({"top": top, "right": right, "bottom": bottom, "left": left});
            self.with(&padding, |padding| self.call("setPadding", &[padding]));
        }
        // After the padding, which moves the centre.
        if has(MapViewProps::CAMERA | MapViewProps::CONTENT_INSETS) {
            // Free to tilt for the app's move.
            self.pitched([0., STEEPEST]);
            self.with(&camera(&props.camera), |to| self.call("jumpTo", &[to]));
        }
        if has(GESTURES | MapViewProps::CAMERA | MapViewProps::CONTENT_INSETS) {
            self.gestures(&props);
        }
        if has(MapViewProps::LINES | MapViewProps::AREAS) {
            self.draw();
        }
        if has(MapViewProps::MARKERS) {
            self.pin(&props.markers);
        }
        if has(MapViewProps::SHOW_USER_LOCATION) {
            self.person.take();
            if props.show_user_location {
                self.person.replace(self.follow());
            }
        }
    }

    fn with(&self, value: &Json, then: impl FnOnce(&JsValue) -> Option<JsValue>) {
        if let Ok(value) = js(value) {
            then(&value);
        }
    }

    fn pitched(&self, [least, most]: [f64; 2]) {
        self.call("setMinPitch", &[&least.into()]);
        self.call("setMaxPitch", &[&most.into()]);
    }

    fn gestures(&self, props: &MapViewProps) {
        let Some(map) = self.map() else {
            return;
        };
        // MapLibre's handler → the prop that has it. Extend with a row per handler.
        let handlers = [
            ("dragPan", props.scroll_gesture_enabled),
            // Its arrows move the map, its + and - zoom.
            (
                "keyboard",
                props.scroll_gesture_enabled && props.zoom_gesture_enabled,
            ),
            ("scrollZoom", props.zoom_gesture_enabled),
            ("boxZoom", props.zoom_gesture_enabled),
            ("doubleClickZoom", props.zoom_gesture_enabled),
            // These turn the map too, or tilt it: what they may not is taken from them below.
            ("touchZoomRotate", props.zoom_gesture_enabled),
            ("dragRotate", props.rotate_gesture_enabled),
            ("touchPitch", props.pitch_gesture_enabled),
        ];
        for (handler, on) in handlers {
            let ask = if on { "enable" } else { "disable" };
            dom::call(&dom::get(&map, handler), ask, &[]).ok();
        }
        let turn = if props.rotate_gesture_enabled {
            "enableRotation"
        } else {
            "disableRotation"
        };
        for handler in ["touchZoomRotate", "keyboard"] {
            dom::call(&dom::get(&map, handler), turn, &[]).ok();
        }
        self.hold(props);
    }

    /// A drag with the right button turns and tilts at once: a tilt it may not change is held where the app put it.
    fn hold(&self, props: &MapViewProps) {
        self.pitched([0., STEEPEST]);
        if !props.pitch_gesture_enabled {
            self.pitched([props.camera.pitch_degrees.clamp(0., STEEPEST); 2]);
        }
    }

    fn moved(&self, event: JsValue) {
        // The app's own moves have none.
        if dom::get(&event, "originalEvent").is_undefined() {
            if self.flying.replace(false) {
                let props = self.props.borrow().clone();
                self.hold(&props);
            }
            return;
        }
        let number = |name| self.call(name, &[]).and_then(|value| value.as_f64());
        let center = self.call("getCenter", &[]).as_ref().and_then(place);
        let (Some(center), Some(zoom), Some(bearing), Some(pitch)) = (
            center,
            number("getZoom"),
            number("getBearing"),
            number("getPitch"),
        ) else {
            return;
        };
        let camera = MapCamera {
            center,
            zoom_level: zoom + ZOOM,
            bearing_degrees: bearing,
            pitch_degrees: pitch,
        };
        self.props.borrow_mut().camera = camera;
        MapViewEvent::CameraMovedByUser(camera).send_to_app(&self.event_sender);
    }

    /// The lines and areas: a source each, styled by what every shape brings.
    fn draw(&self) {
        if !self.is_styled() {
            return;
        }
        let props = self.props.borrow().clone();
        let areas = props.areas.iter().map(|area| {
            let mut ring = points(&area.points);
            // A ring ends where it began.
            ring.extend(ring.first().cloned());
            feature(
                json!({"type": "Polygon", "coordinates": [ring]}),
                json!({"fill": css(area.fill_color), "stroke": css(area.stroke_color), "width": area.stroke_width}),
            )
        });
        let lines = props.lines.iter().map(|line| {
            feature(
                json!({"type": "LineString", "coordinates": points(&line.points)}),
                json!({"stroke": css(line.color), "width": line.width}),
            )
        });
        self.source("parallax-areas", areas.collect());
        self.source("parallax-lines", lines.collect());
        let stroke = json!({"line-color": ["get", "stroke"], "line-width": ["get", "width"]});
        // Bottom to top.
        let layers = [
            (
                "parallax-fills",
                "fill",
                "parallax-areas",
                json!({"fill-color": ["get", "fill"]}),
            ),
            ("parallax-strokes", "line", "parallax-areas", stroke.clone()),
            ("parallax-lines", "line", "parallax-lines", stroke),
        ];
        for (id, kind, source, paint) in layers {
            if self
                .call("getLayer", &[&id.into()])
                .is_some_and(|layer| !layer.is_undefined())
            {
                continue;
            }
            let mut layer = json!({"id": id, "type": kind, "source": source, "paint": paint});
            if kind == "line" {
                layer["layout"] = json!({"line-cap": "round", "line-join": "round"});
            }
            self.with(&layer, |layer| self.call("addLayer", &[layer]));
        }
    }

    fn source(&self, id: &str, features: Vec<Json>) {
        let data = json!({"type": "FeatureCollection", "features": features});
        let there = self
            .call("getSource", &[&id.into()])
            .filter(|source| !source.is_undefined());
        match there {
            Some(source) => self.with(&data, |data| dom::call(&source, "setData", &[data]).ok()),
            None => self.with(&json!({"type": "geojson", "data": data}), |source| {
                self.call("addSource", &[&id.into(), source])
            }),
        }
    }

    /// Only the markers that differ are made again.
    fn pin(&self, markers: &[MapMarker]) {
        let Some(map) = self.map() else {
            return;
        };
        let mut pins = self.markers.borrow_mut();
        pins.retain(|id, pin| {
            let stays = markers
                .iter()
                .any(|marker| marker.id == *id && *marker == pin.marker);
            if !stays {
                dom::call(&pin.shown, "remove", &[]).ok();
            }
            stays
        });
        for marker in markers {
            if pins.contains_key(&marker.id) {
                continue;
            }
            match self.make(&map, marker) {
                Ok(pin) => drop(pins.insert(marker.id.clone(), pin)),
                Err(error) => log::error!("inlay-map: a marker: {}", dom::message(&error)),
            }
        }
    }

    fn make(&self, map: &JsValue, marker: &MapMarker) -> Result<Pin, JsValue> {
        let options = match marker.color {
            Some(color) => json!({"color": css(color)}),
            None => json!({}),
        };
        let shown: JsValue = GlMarker::new(&js(&options)?)?.into();
        dom::call(&shown, "setLngLat", &[&js(&lng_lat(&marker.coordinate))?])?;
        dom::call(&shown, "addTo", &[map])?;
        let element: HtmlElement = dom::call(&shown, "getElement", &[])?.dyn_into()?;
        element.set_attribute("role", "button")?;
        element.set_attribute("aria-label", &marker.title)?;
        element.set_title(&marker.title);
        element.style().set_property("cursor", "pointer")?;
        let (this, id) = (self.this.clone(), marker.id.clone());
        let tapped = Listener::new(&element, "click", move |event: Event| {
            // Not a tap on the map under it.
            event.stop_propagation();
            if let Some(view) = this.upgrade() {
                MapViewEvent::MarkerTapped(id.clone()).send_to_app(&view.event_sender);
            }
        });
        Ok(Pin {
            marker: marker.clone(),
            shown,
            _tapped: tapped,
        })
    }

    /// A dot at the person's place. MapLibre's own control would take the camera there.
    fn follow(&self) -> Option<Person> {
        let map = self.map()?;
        let navigator = web_sys::window()?.navigator();
        // Undefined on a page that did not come over HTTPS.
        let geolocation = Some(dom::get(&navigator, "geolocation")).filter(JsValue::is_object)?;
        let dot = Rc::<RefCell<Option<JsValue>>>::default();
        let shown = dot.clone();
        let moved = Call::new(move |position: JsValue| {
            let coords = dom::get(&position, "coords");
            let side = |name| dom::get(&coords, name).as_f64();
            let (Some(latitude), Some(longitude)) = (side("latitude"), side("longitude")) else {
                return;
            };
            let at = lng_lat(&MapCoordinate {
                latitude,
                longitude,
            });
            if let Err(error) = put(&map, &shown, &at) {
                log::error!("inlay-map: the person's place: {}", dom::message(&error));
            }
        });
        // Refused, it says nothing: the app asked for the permission, or the browser asks now.
        let watch = dom::call(&geolocation, "watchPosition", &[moved.as_ref()]).ok()?;
        Some(Person {
            watch: watch.as_f64()? as i32,
            geolocation,
            dot,
            _moved: moved,
        })
    }
}

/// Moves the person's dot, made at its first place.
fn put(map: &JsValue, dot: &RefCell<Option<JsValue>>, at: &Json) -> Result<(), JsValue> {
    let at = js(at)?;
    if let Some(dot) = &*dot.borrow() {
        dom::call(dot, "setLngLat", &[&at])?;
        return Ok(());
    }
    let element = dom::document()
        .ok_or("no document")?
        .create_element("div")?;
    // MapLibre's stylesheet draws it.
    element.set_class_name("maplibregl-user-location-dot");
    let options = js(&json!({}))?;
    dom::set(&options, "element", &element);
    let made: JsValue = GlMarker::new(&options)?.into();
    dom::call(&made, "setLngLat", &[&at])?;
    dom::call(&made, "addTo", &[map])?;
    dot.replace(Some(made));
    Ok(())
}

fn js(value: &Json) -> Result<JsValue, JsValue> {
    JSON::parse(&value.to_string())
}

fn camera(camera: &MapCamera) -> Json {
    json!({
        "center": lng_lat(&camera.center),
        "zoom": camera.zoom_level - ZOOM,
        "bearing": camera.bearing_degrees,
        "pitch": camera.pitch_degrees.clamp(0., STEEPEST),
    })
}

/// MapLibre's order, as GeoJSON's.
fn lng_lat(place: &MapCoordinate) -> Json {
    json!([place.longitude, place.latitude])
}

fn place(lng_lat: &JsValue) -> Option<MapCoordinate> {
    Some(MapCoordinate {
        latitude: dom::get(lng_lat, "lat").as_f64()?,
        longitude: dom::get(lng_lat, "lng").as_f64()?,
    })
}

fn points(places: &[MapCoordinate]) -> Vec<Json> {
    places.iter().map(lng_lat).collect()
}

fn feature(geometry: Json, properties: Json) -> Json {
    json!({"type": "Feature", "geometry": geometry, "properties": properties})
}

fn css(color: Hsla) -> String {
    format!("#{:08x}", u32::from(Rgba::from(color)))
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        dom::pointer(&self.place)
    }

    /// The markers are elements of the page over the map's canvas, which the pictures don't have.
    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        let glass = self.glass.get_or_init(|| DrawnCanvasForGlass::new(changed));
        let (this, glass) = (self.this.clone(), glass.clone());
        Some(Box::new(move |wanted| {
            let (this, glass) = (this.clone(), glass.clone());
            Box::pin(async move {
                let view = this.upgrade()?;
                view.map()?;
                glass
                    .take(wanted, || drop(view.call("triggerRepaint", &[])))
                    .await
            })
        }))
    }

    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        // Until there is a map, its start reads them all.
        if self.map().is_some() {
            self.set(mask);
        }
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let MapViewCommand::AnimateCameraTo(to) = MapViewCommand::read_from(index, from)?;
        // Until there is a map, its start goes there.
        self.props.borrow_mut().camera = to;
        // Ends the flight before, if any.
        self.call("stop", &[]);
        self.flying.set(self.map().is_some());
        self.pitched([0., STEEPEST]);
        self.with(&camera(&to), |to| self.call("flyTo", &[to]));
        Some(())
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.person.take();
        // Frees the WebGL context, of which a page has few.
        self.call("remove", &[]);
    }
}
