//! The system's search: [`index`] what the app has so Spotlight finds it, and a tapped result arrives as an [`AppOpened`] with
//! [`OpenedBy::SystemSearch`], its [`SearchItem::id`] as the page. iPhone and Mac (Core Spotlight); the other targets answer
//! [`Error::NotAvailable`]. Per target: README.md.

mod bridge;
mod error;
mod events;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(not(target_vendor = "apple"), path = "unsupported.rs")]
mod backend;

use parallax::gpui::{App, SharedString, Task};
use parallax::{AppOpened, OpenedBy, deliver_app_opened};
use serde_json::{Value, json};

pub use error::Error;

/// Something the system's search can find.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchItem {
    /// Yours: indexing it again replaces it, and a tap on it gives it back.
    pub id: SharedString,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub keywords: Vec<SharedString>,
    /// A picture's path.
    pub thumbnail: Option<SharedString>,
}

impl SearchItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            keywords: Vec::new(),
            thumbnail: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn keywords(mut self, keywords: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    pub fn thumbnail(mut self, path: impl Into<SharedString>) -> Self {
        self.thumbnail = Some(path.into());
        self
    }
}

fn call(name: &str, argument: Value, cx: &mut App) -> Task<Result<(), Error>> {
    let done = bridge::call(name, Some(argument.to_string()), None, cx);
    cx.spawn(async move |_| done.await.map(drop))
}

/// Puts `items` in the system's search, replacing any with the same id. Call [`listen`] at launch to hear a tap.
pub fn index(items: &[SearchItem], cx: &mut App) -> Task<Result<(), Error>> {
    let list: Vec<Value> = items
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "title": item.title,
                "description": item.description,
                "keywords": item.keywords,
                "thumbnail": item.thumbnail,
            })
        })
        .collect();
    call("index", Value::Array(list), cx)
}

/// Takes the items with these ids out of the system's search.
pub fn remove(ids: &[&str], cx: &mut App) -> Task<Result<(), Error>> {
    call("remove", json!(ids), cx)
}

/// Takes everything the app put there out.
pub fn remove_all(cx: &mut App) -> Task<Result<(), Error>> {
    call("remove_all", Value::Null, cx)
}

/// Starts hearing results the person taps, also the one that started the app: each is an [`OpenedBy::SystemSearch`] with the item's id as
/// the page. Call it once at launch.
pub fn listen(cx: &mut App) -> Result<(), Error> {
    events::listen(None, cx, |name, json, cx| {
        let id = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|value| value.get("id")?.as_str().map(str::to_owned));
        if let (Some(id), "opened") = (id, name) {
            deliver_app_opened(cx, AppOpened::new(OpenedBy::SystemSearch).page(id));
        }
    })
}
