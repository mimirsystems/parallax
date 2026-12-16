//! Browsers: `localStorage`, each key under the app id.

use crate::Error;

#[derive(Clone)]
pub(crate) struct Files {
    prefix: String,
}

fn storage() -> Result<web_sys::Storage, Error> {
    web_sys::window()
        .ok_or(Error::NotAvailable)?
        .local_storage()
        .map_err(|_| Error::Failed("localStorage is refused".into()))?
        .ok_or(Error::NotAvailable)
}

fn refused<T>(_: T) -> Error {
    Error::Failed("localStorage refused".into())
}

impl Files {
    pub(crate) fn open(app_id: &str) -> Result<Self, Error> {
        Ok(Files {
            prefix: format!("{app_id}/"),
        })
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<String>, Error> {
        storage()?
            .get_item(&format!("{}{key}", self.prefix))
            .map_err(refused)
    }

    pub(crate) fn set(&self, key: &str, value: &str) -> Result<(), Error> {
        storage()?
            .set_item(&format!("{}{key}", self.prefix), value)
            .map_err(refused)
    }

    pub(crate) fn remove(&self, key: &str) -> Result<(), Error> {
        storage()?
            .remove_item(&format!("{}{key}", self.prefix))
            .map_err(refused)
    }

    pub(crate) fn keys(&self) -> Result<Vec<String>, Error> {
        let storage = storage()?;
        let length = storage.length().map_err(refused)?;
        let mut keys = Vec::new();
        for index in 0..length {
            if let Some(key) = storage.key(index).map_err(refused)? {
                keys.extend(key.strip_prefix(&self.prefix).map(String::from));
            }
        }
        Ok(keys)
    }
}
