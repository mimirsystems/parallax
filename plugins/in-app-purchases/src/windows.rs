// Ported from Choochmeque/tauri-plugin-iap src/windows.rs (`get_store_context`, `query_associated_products`,
// `convert_store_product_to_product`, `purchase`, `restore_purchases`, `app_product_id`, `formatted_price_to_micros`)
// @ 51f529c. Copyright Choochmeque. MIT, see LICENSE-TAURI-PLUGIN-IAP.
//
// Dropped (the ledger says more): Tauri's plugin and events, subscription offers and trial phases, the Store ID key
// (`GetCustomerPurchaseIdAsync`), consuming, the purchase-token envelope, product status. Changed: answers are the crate's
// JSON; each call blocks on its own thread.

//! Windows: the Microsoft Store's `StoreContext` (`Windows.Services.Store`), for an app packaged for the Store (MSIX). Each
//! call blocks on WinRT's async result, so each runs on its own thread.

use std::sync::Mutex;

use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{Value, json};
use windows::Foundation::TypedEventHandler;
use windows::Services::Store::{StoreContext, StoreProduct, StorePurchaseStatus};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::core::{HSTRING, IInspectable, Interface};
use windows_collections::IIterable;

use crate::{Answer, Error};

/// Nothing to close: the Store's sheet answers.
pub(crate) struct Open;

/// The add-on kinds the Store lists (Microsoft files subscriptions under `Durable` in practice).
const KINDS: [&str; 4] = [
    "Consumable",
    "UnmanagedConsumable",
    "Durable",
    "Subscription",
];

fn failed(error: windows::core::Error) -> Error {
    Error::Failed(error.message())
}

/// The Store of the current person, whose sheets open over `window`.
fn context(window: &Window) -> Result<StoreContext, Error> {
    let Ok(RawWindowHandle::Win32(handle)) =
        HasWindowHandle::window_handle(window).map(|handle| handle.as_raw())
    else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let context = StoreContext::GetDefault().map_err(failed)?;
    // SAFETY: the window's handle is live while `window` is borrowed, and the Store only keeps it as an owner for its sheets.
    unsafe {
        context
            .cast::<IInitializeWithWindow>()
            .and_then(|init| init.Initialize(HWND(handle.hwnd.get() as *mut _)))
            .map_err(failed)?;
    }
    Ok(context)
}

/// The id the app gave the add-on in Partner Center.
fn app_product_id(product: &StoreProduct) -> Result<String, Error> {
    let id = product.InAppOfferToken().map_err(failed)?.to_string();
    match id.trim().is_empty() {
        true => Err(Error::Failed(
            "a Store product has no InAppOfferToken".into(),
        )),
        false => Ok(id),
    }
}

/// Every add-on of this app that the Store lists, with the id the app gave it.
fn associated(context: &StoreContext) -> Result<Vec<(String, StoreProduct)>, Error> {
    let kinds: IIterable<HSTRING> = KINDS.map(HSTRING::from).to_vec().into();
    let found = context
        .GetAssociatedStoreProductsAsync(&kinds)
        .and_then(|operation| operation.join())
        .map_err(failed)?;
    if let Err(error) = found.ExtendedError().map_err(failed)?.ok() {
        return Err(Error::Network(error.message()));
    }
    let mut products = Vec::new();
    for entry in found.Products().map_err(failed)? {
        let product = entry.Value().map_err(failed)?;
        products.push((app_product_id(&product)?, product));
    }
    Ok(products)
}

/// ISO 4217 currencies whose minor unit is not two digits: (code, digits after the point).
/// Every other code has two.
const MINOR_UNITS: &[(&str, usize)] = &[
    ("BIF", 0),
    ("CLP", 0),
    ("DJF", 0),
    ("GNF", 0),
    ("ISK", 0),
    ("JPY", 0),
    ("KMF", 0),
    ("KRW", 0),
    ("PYG", 0),
    ("RWF", 0),
    ("UGX", 0),
    ("UYI", 0),
    ("VND", 0),
    ("VUV", 0),
    ("XAF", 0),
    ("XOF", 0),
    ("XPF", 0),
    ("BHD", 3),
    ("IQD", 3),
    ("JOD", 3),
    ("KWD", 3),
    ("LYD", 3),
    ("OMR", 3),
    ("TND", 3),
];

/// A formatted price in millionths. The Store formats per locale (`$4.99`, `4,99 €`,
/// `1.299,99 €`, `¥1,299`): the last `.` or `,` is the decimal point only when the
/// currency has a minor unit and that many digits or fewer follow it; every other
/// separator groups thousands. No digits (a free product's word) is 0, and so is a
/// price too large for an `i64` of millionths.
fn micros(formatted: &str, currency: &str) -> i64 {
    let minor = MINOR_UNITS
        .iter()
        .find(|(code, _)| currency.eq_ignore_ascii_case(code))
        .map_or(2, |(_, digits)| *digits);
    let kept: Vec<char> = formatted
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    let digits =
        |range: &[char]| -> String { range.iter().filter(|c| c.is_ascii_digit()).collect() };
    let split = kept
        .iter()
        .rposition(|c| *c == '.' || *c == ',')
        .filter(|at| (1..=minor).contains(&digits(&kept[at + 1..]).len()))
        .unwrap_or(kept.len());
    let whole: i64 = digits(&kept[..split]).parse().unwrap_or(0);
    let mut fraction = digits(&kept[split..]);
    fraction.truncate(6);
    while fraction.len() < 6 {
        fraction.push('0');
    }
    whole
        .checked_mul(1_000_000)
        .and_then(|whole| whole.checked_add(fraction.parse::<i64>().unwrap_or(0)))
        .unwrap_or(0)
}

fn products(context: &StoreContext, ids: &str) -> Result<String, Error> {
    let mut found = Vec::new();
    for id in ids.lines() {
        let Some((_, product)) = associated(context)?
            .into_iter()
            .find(|(known, _)| known == id)
        else {
            continue;
        };
        let price = product.Price().map_err(failed)?;
        let formatted = price.FormattedBasePrice().map_err(failed)?.to_string();
        let currency = price.CurrencyCode().map_err(failed)?.to_string();
        found.push(json!({
            "id": id,
            "name": product.Title().map_err(failed)?.to_string(),
            "description": product.Description().map_err(failed)?.to_string(),
            "micros": micros(&formatted, &currency),
            "price": formatted,
            "currency": currency,
        }));
    }
    Ok(Value::Array(found).to_string())
}

fn purchase(context: &StoreContext, argument: &str) -> Result<String, Error> {
    // The account line is Apple's and Google's; the Store has no such field.
    let id = argument.lines().next().unwrap_or_default();
    let (_, product) = associated(context)?
        .into_iter()
        .find(|(known, _)| known == id)
        .ok_or_else(|| Error::NoSuchProduct(id.to_owned()))?;
    let result = context
        .RequestPurchaseAsync(&product.StoreId().map_err(failed)?)
        .and_then(|operation| operation.join())
        .map_err(failed)?;
    match result.Status().map_err(failed)? {
        StorePurchaseStatus::Succeeded | StorePurchaseStatus::AlreadyPurchased => Ok("purchased"),
        StorePurchaseStatus::NotPurchased => Ok("cancelled"),
        StorePurchaseStatus::NetworkError => {
            Err(Error::Network("the Store is not reachable".into()))
        }
        _ => Err(Error::Failed("the purchase failed".into())),
    }
    .map(str::to_owned)
}

/// The ids of the add-ons whose license is active, as a JSON array.
fn owned(context: &StoreContext) -> Result<String, Error> {
    let license = context
        .GetAppLicenseAsync()
        .and_then(|operation| operation.join())
        .map_err(failed)?;
    let mut ids = Vec::new();
    for entry in license.AddOnLicenses().map_err(failed)? {
        let license = entry.Value().map_err(failed)?;
        if license.IsActive().map_err(failed)? {
            ids.push(license.InAppOfferToken().map_err(failed)?.to_string());
        }
    }
    Ok(json!(ids).to_string())
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: &Window,
) -> Result<Open, Error> {
    let context = context(window)?;
    let argument = argument.unwrap_or_default().to_owned();
    let name = match name {
        "products" | "purchase" | "owned" | "restore" => name.to_owned(),
        _ => return Err(Error::NotAvailable),
    };
    std::thread::spawn(move || {
        let answer = match name.as_str() {
            "products" => products(&context, &argument),
            "purchase" => purchase(&context, &argument),
            // The Store gives a person's licenses back from its own cache and servers: there is nothing more to restore.
            _ => owned(&context),
        };
        send.send(answer).ok();
    });
    Ok(Open)
}

/// Calls `push_event` with what is owned whenever the Store says the licenses changed.
/// Once per process however often called: each call would otherwise leak another
/// `StoreContext` and stack another handler, firing the event per call forever.
pub(crate) fn watch(window: &Window) -> Result<(), Error> {
    static WATCHED: Mutex<bool> = Mutex::new(false);
    let mut watched = WATCHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *watched {
        return Ok(());
    }
    let context = context(window)?;
    let handler = TypedEventHandler::<StoreContext, IInspectable>::new(|context, _| {
        if let Some(context) = context.as_ref()
            && let Ok(json) = owned(context)
        {
            crate::push_event(&json);
        }
        Ok(())
    });
    context.OfflineLicensesChanged(&handler).map_err(failed)?;
    *watched = true;
    // The subscription lives as long as the context, which the Store keeps for the app.
    std::mem::forget(context);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::micros;

    const CASES: &[(&str, &str, i64)] = &[
        ("$4.99", "USD", 4_990_000),
        ("4,99 €", "EUR", 4_990_000),
        ("1.299,99 €", "EUR", 1_299_990_000),
        ("$1,299.99", "USD", 1_299_990_000),
        ("5", "USD", 5_000_000),
        ("Free", "USD", 0),
        ("", "USD", 0),
    ];

    #[test]
    fn formatted_prices_in_micros() {
        for (formatted, currency, want) in CASES {
            assert_eq!(micros(formatted, currency), *want, "{formatted}");
        }
    }
}
