// Ported from:
// - flutter/packages packages/file_selector/file_selector_web/lib/src/utils.dart (`acceptedTypesToString`,
//   `_normalizeExtension`) and lib/src/dom_helper.dart (`getFiles`: the input, `change`, `cancel`, `error`) @
//   file_selector_web-v0.9.5. Copyright 2013 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.
// - fluttercommunity/plus_plugins packages/share_plus/share_plus/lib/src/share_plus_web.dart (`share`: `canShare`
//   first, AbortError is a dismissal, anything else falls back) @ share_plus-v13.3.1. Copyright 2017, the Flutter
//   project authors. BSD-3-Clause, see third_party/plus-plugins/LICENSE.
// - PolyMeilex/rfd src/backend/wasm.rs (`set_download_link`: a Blob, its object URL, an `<a download>`) @ 0.18.0.
//   Copyright (c) 2022 Bartłomiej Maryńczak. MIT, see third_party/rfd/LICENSE.
//
// Dropped: file_selector's XFile conversion (a `PickedFile` keeps the browser `File`), its type group validation
// (a filter with neither extensions nor MIME types offers every file, as an empty group does); share_plus's file
// conversion (a `Share`'s files are paths, which a page has none of), its mailto and download fallbacks (the
// widgets share sheet is the fallback); rfd's overlay card and its OK and Cancel buttons (the call runs inside the
// app's own input handler, so the browser's picker opens at once). Added (glue): `showPicker()` on date, time and
// colour inputs (MDN; no port source exists), `showSaveFilePicker` where the browser has it, the user-activation
// check, and a picker with no `cancel` event ends at the page's next pointer or key press.

//! The web's own pickers and share sheet (docs/system-web.md): a file input, `<a download>` or
//! `showSaveFilePicker`, `showPicker()` on date, time and colour inputs, and `navigator.share`. The browser opens
//! them only inside an input handler: each is called synchronously from the item's call, and a refusal answers
//! [`Error::NeedsUserActivation`](crate::Error::NeedsUserActivation).

// The pure rules below decide for the DOM shell (web only) and its tests.
#[cfg(any(target_family = "wasm", test))]
use parallax::gpui::PathFilter;
#[cfg(any(target_family = "wasm", test))]
use parallax::widgets::jiff::civil::{Date, DateTime, Time};

#[cfg(any(target_family = "wasm", test))]
use crate::DateMode;

/// file_selector_web's `acceptedTypesToString`: an input's `accept` attribute for `filters`. Extensions get their
/// dot, MIME types and wildcards (`image/*`) pass as they are; a filter with neither offers every file (`""`).
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn accept(filters: &[PathFilter]) -> String {
    let mut all = Vec::new();
    for filter in filters {
        // If any group allows everything, no filtering should be done.
        if filter.extensions.is_empty() && filter.mime.is_empty() {
            return String::new();
        }
        all.extend(
            filter
                .extensions
                .iter()
                .map(|ext| match ext.starts_with('.') {
                    true => ext.to_string(),
                    false => format!(".{ext}"),
                }),
        );
        all.extend(filter.mime.iter().map(|mime| mime.to_string()));
    }
    all.join(",")
}

/// Date mode → the input's `type` (HTML's date and time inputs). Exhaustive: a new mode is a compile error here.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn input_type(mode: DateMode) -> &'static str {
    match mode {
        DateMode::Date => "date",
        DateMode::Time => "time",
        DateMode::DateTime => "datetime-local",
    }
}

/// `at` as the input's value (and its `min` and `max`): HTML's date, time (`HH:MM`) and local date-time strings.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn input_value(mode: DateMode, at: DateTime) -> String {
    match mode {
        DateMode::Date => at.date().to_string(),
        DateMode::Time => at.strftime("%H:%M").to_string(),
        DateMode::DateTime => at.strftime("%Y-%m-%dT%H:%M").to_string(),
    }
}

/// The value the input answered, merged with `initial` (`DateMode::merge`). `None` for an empty or malformed value.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn picked(mode: DateMode, initial: DateTime, value: &str) -> Option<DateTime> {
    let at = match mode {
        DateMode::Date => value.parse::<Date>().ok()?.to_datetime(Time::midnight()),
        DateMode::Time => initial.date().to_datetime(value.parse::<Time>().ok()?),
        DateMode::DateTime => value.parse::<DateTime>().ok()?,
    };
    Some(mode.merge(initial, at))
}

/// When an input's pick is final. Every picker also ends when it closes (its `cancel` event, or the page's next
/// pointer or key press where a browser has no `cancel`), answering the value then if it changed.
#[cfg(any(target_family = "wasm", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ends {
    /// At its `change` event: files, a date, a colour.
    OnChange,
    /// Only when it closes: Chromium fires `change` on each column of a time (the hour before the minutes).
    OnClose,
}

/// Date mode → when its input's pick is final. Exhaustive, as `input_type`.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn date_ends(mode: DateMode) -> Ends {
    match mode {
        DateMode::Date => Ends::OnChange,
        DateMode::Time | DateMode::DateTime => Ends::OnClose,
    }
}

/// What a closing picker answers: the input's value when it differs from the one written (a colour dragged but
/// not committed when the press outside arrived first), else a dismissal.
#[cfg(any(target_family = "wasm", test))]
pub(crate) fn closed_with(written: &str, value: &str) -> Option<String> {
    (value != written && !value.is_empty()).then(|| value.to_string())
}

#[cfg(target_family = "wasm")]
pub(crate) use dom::*;

/// The DOM shell: every browser call, decided by the pure functions above.
#[cfg(target_family = "wasm")]
mod dom {
    use std::{cell::RefCell, rc::Rc};

    use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
    use parallax::gpui::{App, Window};
    use parallax::widgets::color8;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{
        Blob, BlobPropertyBag, Document, Event, HtmlAnchorElement, HtmlElement, HtmlInputElement,
        Url,
    };

    use super::{Ends, accept, closed_with, date_ends, input_type, input_value, picked};
    use crate::files::media_filters;
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{
        ColourPick, DatePick, Error, FilePick, FileSource, ImagePick, PickedFile, SaveFile,
        SavedFile, Share,
    };

    fn document() -> Result<Document, Error> {
        web_sys::window()
            .and_then(|window| window.document())
            .ok_or(Error::NoWindow)
    }

    fn error_name(error: &JsValue) -> Option<String> {
        Reflect::get(error, &"name".into())
            .ok()
            .and_then(|name| name.as_string())
    }

    /// A browser error as this crate's: `NotAllowedError` and `SecurityError` mean no user activation only when
    /// the page has none (a permissions policy refuses with the same name while the page is active).
    fn js_error(error: JsValue) -> Error {
        match (error_name(&error).as_deref(), user_activation()) {
            (Some("NotAllowedError" | "SecurityError"), Some(false) | None) => {
                Error::NeedsUserActivation
            }
            _ => Error::Os(format!("{error:?}")),
        }
    }

    /// `navigator.userActivation.isActive`, where the browser has it.
    fn user_activation() -> Option<bool> {
        let navigator = web_sys::window().map(|window| JsValue::from(window.navigator()))?;
        Reflect::get(&navigator, &"userActivation".into())
            .ok()
            .filter(|activation| !activation.is_undefined())
            .and_then(|activation| Reflect::get(&activation, &"isActive".into()).ok())
            .and_then(|active| active.as_bool())
    }

    /// A file input's `click()` outside an input handler does nothing at all, so the call answers the refusal itself.
    fn activation_required() -> Result<(), Error> {
        match user_activation() {
            Some(false) => Err(Error::NeedsUserActivation),
            Some(true) | None => Ok(()),
        }
    }

    /// The route probes: whether the browser has `HTMLInputElement.prototype.showPicker` and `navigator.share`.
    pub(crate) fn has_show_picker() -> bool {
        let prototype = Reflect::get(&js_sys::global(), &"HTMLInputElement".into())
            .and_then(|class| Reflect::get(&class, &"prototype".into()));
        prototype
            .is_ok_and(|prototype| Reflect::has(&prototype, &"showPicker".into()).unwrap_or(false))
    }

    pub(crate) fn has_share() -> bool {
        web_sys::window().is_some_and(|window| {
            Reflect::get(&window.navigator(), &"share".into())
                .is_ok_and(|share| share.is_function())
        })
    }

    /// The listeners an input added (target, event, function): its answer removes them all. Their closures are
    /// forgotten, as a closure may not be freed while it runs (the answer runs inside one).
    type Listeners = Rc<RefCell<Vec<(web_sys::EventTarget, String, Function)>>>;

    /// Ends an input's presentation: removes it and its listeners, then answers. A second end finds the token stale.
    type End = Rc<dyn Fn(Outcome)>;

    /// A hidden input in the page holding `written`, that answers `token` once: `read` turns its value into the
    /// answer at its `change` (`Ends::OnChange`) or when it closes (`closed_with`); `error` fails it.
    fn answering_input(
        token: Token,
        kind: &str,
        written: &str,
        read: impl Fn(&HtmlInputElement) -> Outcome + 'static,
        ends: Ends,
    ) -> Result<(HtmlInputElement, End), Error> {
        let document = document()?;
        let input: HtmlInputElement = document
            .create_element("input")
            .and_then(|element| element.dyn_into().map_err(JsValue::from))
            .map_err(js_error)?;
        input.set_type(kind);
        input.set_value(written);
        let style = HtmlElement::style(&input);
        for (property, value) in [
            ("position", "fixed"),
            ("left", "0"),
            ("top", "0"),
            ("opacity", "0"),
            ("pointer-events", "none"),
        ] {
            style.set_property(property, value).map_err(js_error)?;
        }
        let body = document.body().ok_or(Error::NoWindow)?;
        body.append_child(&input).map_err(js_error)?;

        let listeners: Listeners = Rc::default();
        let end: End = {
            let input = input.clone();
            let listeners = listeners.clone();
            Rc::new(move |outcome: Outcome| {
                input.remove();
                for (target, name, function) in listeners.take() {
                    let _ =
                        target.remove_event_listener_with_callback_and_bool(&name, &function, true);
                }
                pending::finish(token, outcome);
            })
        };
        let read = Rc::new(read);
        let close = {
            let (end, read, input, written) = (
                end.clone(),
                read.clone(),
                input.clone(),
                written.to_string(),
            );
            Rc::new(move || {
                let outcome = match closed_with(&written, &input.value()) {
                    Some(_) => read(&input),
                    None => Outcome::Cancelled,
                };
                end(outcome)
            })
        };
        let listen = |target: &web_sys::EventTarget, name: &str, f: Box<dyn FnMut(Event)>| {
            let function: Function = Closure::wrap(f).into_js_value().unchecked_into();
            listeners
                .borrow_mut()
                .push((target.clone(), name.to_string(), function.clone()));
            target
                .add_event_listener_with_callback_and_bool(name, &function, true)
                .map_err(js_error)
        };
        match ends {
            Ends::OnChange => {
                let (end, read, input) = (end.clone(), read.clone(), input.clone());
                listen(
                    &input.clone(),
                    "change",
                    Box::new(move |_| end(read(&input))),
                )?;
            }
            Ends::OnClose => {}
        }
        {
            let close = close.clone();
            listen(&input, "cancel", Box::new(move |_| close()))?;
        }
        {
            let end = end.clone();
            listen(
                &input,
                "error",
                // The event's type is the literal "error": say what happened instead.
                Box::new(move |_| {
                    end(Outcome::Failed(Error::Os(
                        "the browser's file/date/colour input reported an error".into(),
                    )))
                }),
            )?;
        }
        // A browser without the `cancel` event (Safari < 16.4, Chrome < 113) never says a picker closed: the page's
        // next press ends it (a pick's `change` arrives before it).
        let window = web_sys::window().ok_or(Error::NoWindow)?;
        for name in ["pointerdown", "keydown"] {
            let close = close.clone();
            listen(&window, name, Box::new(move |_| close()))?;
        }
        Ok((input, end))
    }

    /// file_selector_web's `getFiles`: a file input with `accept` and `multiple`, clicked.
    fn open_files(
        token: Token,
        multiple: bool,
        filters: &[parallax::gpui::PathFilter],
    ) -> Result<(), Error> {
        activation_required()?;
        let (input, _) = answering_input(
            token,
            "file",
            "",
            |input| {
                let files = input.files();
                let picked = (0..files.as_ref().map_or(0, |files| files.length()))
                    .filter_map(|ix| files.as_ref()?.item(ix))
                    .map(|file| PickedFile {
                        name: file.name(),
                        mime: Some(file.type_()).filter(|mime| !mime.is_empty()),
                        source: FileSource::Web(file),
                    })
                    .collect();
                Outcome::Done(Answer::Files(picked))
            },
            Ends::OnChange,
        )?;
        input.set_accept(&accept(filters));
        input.set_multiple(multiple);
        input.click();
        Ok(())
    }

    pub(crate) fn pick_files(
        token: Token,
        _: &mut Window,
        _: &mut App,
        pick: FilePick,
    ) -> Result<(), Error> {
        open_files(token, pick.multiple, &pick.filters)
    }

    pub(crate) fn pick_images(
        token: Token,
        _: &mut Window,
        _: &mut App,
        pick: ImagePick,
    ) -> Result<(), Error> {
        open_files(token, pick.limit != Some(1), &media_filters(pick.kinds))
    }

    /// `showPicker()` on a date, time or date-and-time input holding the pick's value and bounds.
    pub(crate) fn pick_date(
        token: Token,
        _: &mut Window,
        _: &mut App,
        pick: DatePick,
    ) -> Result<(), Error> {
        let (mode, initial) = (pick.mode, pick.initial);
        let (input, end) = answering_input(
            token,
            input_type(mode),
            &input_value(mode, initial),
            move |input| {
                let date = picked(mode, initial, &input.value());
                Outcome::chosen(date.map(Answer::Date))
            },
            date_ends(mode),
        )?;
        if let Some(min) = pick.min {
            input.set_min(&input_value(mode, min));
        }
        if let Some(max) = pick.max {
            input.set_max(&input_value(mode, max));
        }
        if mode != crate::DateMode::Date {
            input.set_step(&(u32::from(pick.minute_interval) * 60).to_string());
        }
        show_picker(&input, &end)
    }

    /// `showPicker()` on a colour input: `#rrggbb`, opaque (the input has no alpha).
    pub(crate) fn pick_colour(
        token: Token,
        _: &mut Window,
        _: &mut App,
        pick: ColourPick,
    ) -> Result<(), Error> {
        let opaque = parallax::gpui::Hsla {
            a: 1.,
            ..pick.initial
        };
        let (input, end) = answering_input(
            token,
            "color",
            &color8::to_hex(opaque).to_lowercase(),
            |input| Outcome::chosen(color8::from_hex(&input.value()).map(Answer::Colour)),
            Ends::OnChange,
        )?;
        show_picker(&input, &end)
    }

    /// `showPicker()`; a browser without it, or one that throws, ends the presentation with listeners and input
    /// removed.
    fn show_picker(input: &HtmlInputElement, end: &End) -> Result<(), Error> {
        let show = Reflect::get(input, &"showPicker".into())
            .ok()
            .and_then(|show| show.dyn_into::<Function>().ok());
        let failed = match show {
            Some(show) => show.call0(input).err().map(js_error),
            None => Some(Error::Unavailable {
                reason: "no showPicker() on this browser's inputs".into(),
            }),
        };
        if let Some(error) = failed {
            end(Outcome::Failed(error));
        }
        Ok(())
    }

    /// share_plus_web's `share`: `canShare` first (no: the widgets sheet), then `navigator.share`; AbortError is a
    /// dismissal.
    pub(crate) fn share(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        share: Share,
    ) -> Result<(), Error> {
        if !share.files.is_empty() {
            return Err(Error::Unavailable {
                reason: "a page has no file paths to share".into(),
            });
        }
        let browser = web_sys::window().ok_or(Error::NoWindow)?;
        let navigator = JsValue::from(browser.navigator());
        let data = Object::new();
        for (key, value) in [("text", &share.text), ("url", &share.url)] {
            if let Some(value) = value {
                Reflect::set(&data, &key.into(), &value.as_ref().into()).map_err(js_error)?;
            }
        }
        let can_share = Reflect::get(&navigator, &"canShare".into())
            .ok()
            .and_then(|can| can.dyn_into::<Function>().ok())
            .map(|can| {
                can.call1(&navigator, &data)
                    .ok()
                    .and_then(|ok| ok.as_bool())
            });
        if let Some(Some(false)) | Some(None) = can_share {
            return crate::fallback::share(window, cx, token, share);
        }
        let share_fn = Reflect::get(&navigator, &"share".into())
            .ok()
            .and_then(|share| share.dyn_into::<Function>().ok())
            .ok_or_else(|| Error::Unavailable {
                reason: "no navigator.share".into(),
            })?;
        let promise: Promise = share_fn
            .call1(&navigator, &data)
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = match wasm_bindgen_futures::JsFuture::from(promise).await {
                Ok(_) => Outcome::Done(Answer::Share(crate::ShareOutcome::Shared { target: None })),
                Err(error) => match error_name(&error).as_deref() {
                    Some("AbortError") => Outcome::Cancelled,
                    _ => Outcome::Failed(js_error(error)),
                },
            };
            pending::finish(token, outcome);
        });
        Ok(())
    }

    /// `showSaveFilePicker` where the browser has it (the person picks the place), else rfd's `<a download>` of a
    /// Blob (the browser's downloads take it; the page never learns where).
    pub(crate) fn save_file(
        token: Token,
        _: &mut Window,
        _: &mut App,
        save: SaveFile,
    ) -> Result<(), Error> {
        let window = web_sys::window().ok_or(Error::NoWindow)?;
        let picker = Reflect::get(&window, &"showSaveFilePicker".into())
            .ok()
            .and_then(|picker| picker.dyn_into::<Function>().ok());
        let name = save.suggested_name.clone();
        let bytes = Uint8Array::from(save.contents.as_slice());
        let Some(picker) = picker else {
            download(&name, &bytes)?;
            pending::finish(
                token,
                Outcome::Done(Answer::Saved(SavedFile { name, path: None })),
            );
            return Ok(());
        };
        let options = Object::new();
        Reflect::set(&options, &"suggestedName".into(), &name.as_str().into()).map_err(js_error)?;
        let types = Array::new();
        for filter in &save.filters {
            let extensions: Array = filter
                .extensions
                .iter()
                .map(|ext| JsValue::from(format!(".{}", ext.trim_start_matches('.'))))
                .collect();
            let mime = filter
                .mime
                .first()
                .map_or("application/octet-stream", |m| m.as_ref());
            let accept = Object::new();
            Reflect::set(&accept, &mime.into(), &extensions).map_err(js_error)?;
            let kind = Object::new();
            Reflect::set(&kind, &"description".into(), &filter.name.as_ref().into())
                .map_err(js_error)?;
            Reflect::set(&kind, &"accept".into(), &accept).map_err(js_error)?;
            types.push(&kind);
        }
        if types.length() > 0 {
            Reflect::set(&options, &"types".into(), &types).map_err(js_error)?;
        }
        let promise: Promise = picker
            .call1(&window, &options)
            .map_err(js_error)?
            .dyn_into()
            .map_err(js_error)?;
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = match write(promise, bytes).await {
                Ok(Some(name)) => Outcome::Done(Answer::Saved(SavedFile { name, path: None })),
                Ok(None) => Outcome::Cancelled,
                Err(error) => Outcome::Failed(error),
            };
            pending::finish(token, outcome);
        });
        Ok(())
    }

    /// The picked handle's `createWritable`, `write`, `close`; `None` when the person dismissed the picker.
    async fn write(picked: Promise, bytes: Uint8Array) -> Result<Option<String>, Error> {
        use wasm_bindgen_futures::JsFuture;
        let handle = match JsFuture::from(picked).await {
            Ok(handle) => handle,
            Err(error) => {
                return match error_name(&error).as_deref() {
                    Some("AbortError") => Ok(None),
                    _ => Err(js_error(error)),
                };
            }
        };
        let call =
            |target: &JsValue, method: &str, arg: Option<&JsValue>| -> Result<Promise, Error> {
                let f: Function = Reflect::get(target, &method.into())
                    .map_err(js_error)?
                    .dyn_into()
                    .map_err(js_error)?;
                let result = match arg {
                    Some(arg) => f.call1(target, arg),
                    None => f.call0(target),
                };
                result.map_err(js_error)?.dyn_into().map_err(js_error)
            };
        let writable = JsFuture::from(call(&handle, "createWritable", None)?)
            .await
            .map_err(js_error)?;
        JsFuture::from(call(&writable, "write", Some(&bytes))?)
            .await
            .map_err(js_error)?;
        JsFuture::from(call(&writable, "close", None)?)
            .await
            .map_err(js_error)?;
        Ok(Reflect::get(&handle, &"name".into())
            .ok()
            .and_then(|name| name.as_string()))
    }

    /// rfd's `set_download_link`, clicked: a Blob of the bytes behind an `<a download>`. The object URL is revoked
    /// on the next turn, once the click has started the download (it would hold the bytes for the page's life).
    fn download(name: &str, bytes: &Uint8Array) -> Result<(), Error> {
        let document = document()?;
        let parts = Array::of1(bytes);
        let options = BlobPropertyBag::new();
        options.set_type("application/octet-stream");
        let blob =
            Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(js_error)?;
        let url = Url::create_object_url_with_blob(&blob).map_err(js_error)?;
        let anchor: HtmlAnchorElement = document
            .create_element("a")
            .and_then(|element| element.dyn_into().map_err(JsValue::from))
            .map_err(js_error)?;
        anchor.set_href(&url);
        anchor.set_download(name);
        let body = document.body().ok_or(Error::NoWindow)?;
        body.append_child(&anchor).map_err(js_error)?;
        anchor.click();
        anchor.remove();
        let revoke = Closure::once_into_js(move || {
            let _ = Url::revoke_object_url(&url);
        });
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback(revoke.unchecked_ref());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use parallax::widgets::jiff::civil::date;

    use super::*;

    /// file_selector_web's utils_test.dart `acceptedTypesToString` group: (test name, filters, accept). Its
    /// `throws for a type group that does not support web` row becomes "a filter with neither offers every file".
    #[test]
    fn accepted_types_to_string() {
        let ext = |name: &str, exts: &[&str]| {
            PathFilter::new(name.to_string()).extensions(exts.iter().copied())
        };
        let mime = |name: &str, mimes: &[&str]| {
            PathFilter::new(name.to_string()).mime(mimes.iter().copied())
        };
        let rows: [(&str, Vec<PathFilter>, &str); 6] = [
            (
                "works",
                vec![
                    mime("images", &["images/*"]),
                    ext("jpgs", &["jpg", "jpeg"]),
                    mime("pngs", &["image/png"]),
                ],
                "images/*,.jpg,.jpeg,image/png",
            ),
            ("works with an empty list", vec![], ""),
            (
                "works with extensions",
                vec![ext("jpgs", &["jpeg", "jpg"]), ext("pngs", &["png"])],
                ".jpeg,.jpg,.png",
            ),
            (
                "works with mime types",
                vec![
                    mime("jpgs", &["image/jpeg", "image/jpg"]),
                    mime("pngs", &["image/png"]),
                ],
                "image/jpeg,image/jpg,image/png",
            ),
            (
                "works with web wild cards",
                vec![
                    mime("images", &["image/*"]),
                    mime("audios", &["audio/*"]),
                    mime("videos", &["video/*"]),
                ],
                "image/*,audio/*,video/*",
            ),
            (
                "a filter with neither offers every file",
                vec![ext("jpgs", &["jpg"]), PathFilter::new("all")],
                "",
            ),
        ];
        for (name, filters, want) in rows {
            assert_eq!(accept(&filters), want, "{name}");
        }
    }

    /// The input's type and value per mode, and the answer read back with the initial value's other half.
    #[test]
    fn date_input_rows() {
        let initial = date(2026, 12, 3).at(9, 30, 0, 0);
        // (mode, type, value written, value answered, picked)
        let rows = [
            (
                DateMode::Date,
                "date",
                "2026-12-03",
                "2026-12-24",
                Some(date(2026, 12, 24).at(9, 30, 0, 0)),
            ),
            (
                DateMode::Time,
                "time",
                "09:30",
                "13:45",
                Some(date(2026, 12, 3).at(13, 45, 0, 0)),
            ),
            (
                DateMode::DateTime,
                "datetime-local",
                "2026-12-03T09:30",
                "2027-01-02T08:05",
                Some(date(2027, 1, 2).at(8, 5, 0, 0)),
            ),
            (DateMode::Date, "date", "2026-12-03", "", None),
        ];
        for (mode, kind, written, answered, want) in rows {
            assert_eq!(input_type(mode), kind, "{mode:?}");
            assert_eq!(input_value(mode, initial), written, "{mode:?}");
            assert_eq!(
                picked(mode, initial, answered),
                want,
                "{mode:?} {answered:?}"
            );
        }
    }

    /// A time's `change` comes per column in Chromium: a time ends only when its picker closes, answering the value
    /// then; a press outside that beats a colour's `change` still answers the colour.
    #[test]
    fn closing_rows() {
        let ends = [
            (DateMode::Date, Ends::OnChange),
            (DateMode::Time, Ends::OnClose),
            (DateMode::DateTime, Ends::OnClose),
        ];
        for (mode, want) in ends {
            assert_eq!(date_ends(mode), want, "{mode:?}");
        }
        // (name, value written, value when the picker closed, answer)
        let rows = [
            ("unchanged is a dismissal", "#3b82f6", "#3b82f6", None),
            (
                "a colour dragged, not committed",
                "#3b82f6",
                "#ff0000",
                Some("#ff0000"),
            ),
            ("a time picked", "09:30", "13:45", Some("13:45")),
            ("a file input never picked", "", "", None),
        ];
        for (name, written, value, want) in rows {
            assert_eq!(closed_with(written, value).as_deref(), want, "{name}");
        }
    }
}
