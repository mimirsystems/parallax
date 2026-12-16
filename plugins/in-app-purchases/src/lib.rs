//! In-app purchases: [`products`], [`purchase`], what the person [`owned`] (and [`restore`]) and [`watch`] for changes, on
//! StoreKit 2 (iPhone, Mac), Google Play Billing (Android) and the Microsoft Store (Windows). Other targets answer [`Error::NotAvailable`]. Per target:
//! README.md.

mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android", windows)),
    path = "unsupported.rs"
)]
mod backend;

use std::sync::Mutex;

use futures_channel::{mpsc, oneshot};
use futures_util::StreamExt;
use parallax::gpui::{App, Task, Window};
use serde_json::Value;

pub use error::Error;

/// A native call's answer: the JSON (or word) it gave.
pub(crate) type Answer = oneshot::Sender<Result<String, Error>>;

/// What a store sells.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Product {
    /// The id the app registered with the store.
    pub id: String,
    /// The store's name for it, in the person's language.
    pub name: String,
    /// The store's description.
    pub description: String,
    /// The price as the store shows it (`$4.99`). A subscription shows its first phase.
    pub price: String,
    /// The price in millionths of the currency.
    pub price_micros: i64,
    /// The currency's ISO 4217 code.
    pub currency: String,
}

/// The one set of states a purchase ends in, on every store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PurchaseState {
    /// Paid, and recorded: the product is owned.
    Purchased,
    /// Waiting on someone else (Ask to Buy, a slow payment method): [`watch`] says when it lands.
    Pending,
    /// The person closed the sheet.
    Cancelled,
}

/// Calls the native side, with the window Android's sheet needs.
fn call(
    name: &str,
    argument: Option<String>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<String, Error>> {
    let (send, answer) = oneshot::channel();
    let open = match backend::call(name, argument.as_deref(), send, window) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the store never answered".into())))
    })
}

fn parse<T>(json: &str, read: impl FnOnce(&Value) -> Option<T>) -> Result<T, Error> {
    let value: Value = serde_json::from_str(json).map_err(|e| Error::Failed(e.to_string()))?;
    read(&value).ok_or_else(|| Error::Failed("the store's answer was not understood".into()))
}

/// The products with these ids; ids the store does not know are left out.
pub fn products(ids: &[&str], window: &Window, cx: &mut App) -> Task<Result<Vec<Product>, Error>> {
    let read = call("products", Some(ids.join("\n")), window, cx);
    cx.spawn(async move |_| {
        parse(&read.await?, |value| {
            let text = |item: &Value, key: &str| {
                item.get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            value
                .as_array()?
                .iter()
                .map(|item| {
                    Some(Product {
                        id: item.get("id")?.as_str()?.to_owned(),
                        name: text(item, "name"),
                        description: text(item, "description"),
                        price: text(item, "price"),
                        price_micros: item
                            .get("micros")
                            .and_then(Value::as_i64)
                            .unwrap_or_default(),
                        currency: text(item, "currency"),
                    })
                })
                .collect()
        })
    })
}

/// Opens the store's sheet to buy `product_id`. `account` ties the purchase to a person for the app's server: a UUID on
/// Apple (`appAccountToken`), any string on Google (`obfuscatedAccountId`).
pub fn purchase(
    product_id: &str,
    account: Option<&str>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<PurchaseState, Error>> {
    let argument = format!("{product_id}\n{}", account.unwrap_or_default());
    let read = call("purchase", Some(argument), window, cx);
    cx.spawn(async move |_| match read.await?.as_str() {
        "purchased" => Ok(PurchaseState::Purchased),
        "pending" => Ok(PurchaseState::Pending),
        "cancelled" => Ok(PurchaseState::Cancelled),
        other => Err(Error::Failed(format!("the store answered {other:?}"))),
    })
}

fn ids(json: &str) -> Result<Vec<String>, Error> {
    parse(json, |value| {
        value
            .as_array()?
            .iter()
            .map(|id| id.as_str().map(str::to_owned))
            .collect()
    })
}

/// The ids of the products the person owns now: verified and paid, not refunded.
pub fn owned(window: &Window, cx: &mut App) -> Task<Result<Vec<String>, Error>> {
    let read = call("owned", None, window, cx);
    cx.spawn(async move |_| ids(&read.await?))
}

/// Like [`owned`], after asking the store to bring purchases from the person's other devices (the App Store may ask for
/// the Apple account's password).
pub fn restore(window: &Window, cx: &mut App) -> Task<Result<Vec<String>, Error>> {
    let read = call("restore", None, window, cx);
    cx.spawn(async move |_| ids(&read.await?))
}

/// The one stream of changes (a native side calls into it from the main thread).
static EVENTS: Mutex<Option<mpsc::UnboundedSender<Vec<String>>>> = Mutex::new(None);

/// What a native side calls with what is owned now (a JSON array of ids).
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "android")),
    allow(dead_code)
)]
pub(crate) fn push_event(json: &str) {
    let (Ok(owned), Ok(events)) = (ids(json), EVENTS.lock()) else {
        return;
    };
    if let Some(events) = events.as_ref() {
        // The handler may be gone with the app.
        events.unbounded_send(owned).ok();
    }
}

/// Calls `on_change` with what the person owns now, at once and whenever it changes: a purchase on another device, a
/// refund, an approved Ask to Buy. One handler for the app; a second call replaces it.
pub fn watch(
    window: &Window,
    cx: &mut App,
    mut on_change: impl FnMut(Vec<String>, &mut App) + 'static,
) -> Result<(), Error> {
    let (send, mut changes) = mpsc::unbounded::<Vec<String>>();
    *EVENTS
        .lock()
        .map_err(|_| Error::Failed("the purchase stream is poisoned".into()))? = Some(send);
    cx.spawn(async move |cx| {
        while let Some(owned) = changes.next().await {
            cx.update(|cx| on_change(owned, cx));
        }
    })
    .detach();
    backend::watch(window)
}
