//! One file per key in a folder; writes are atomic (a temp file, then a rename).
//!
//! Ported from 0xtlt/prismsdk crates/prism-core/src/storage.rs (`FileStorage`) @ d8dad48. MIT OR Apache-2.0, used under
//! MIT, see third_party/prism/LICENSE. Copyright (c) 2026 Prism contributors. Dropped: the `Storage` trait, the memory
//! and synced stores. Changed: failures are returned, not printed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::Error;

#[derive(Clone)]
pub(crate) struct Files {
    dir: PathBuf,
}

/// A key's file name: anything not a safe file-name character is `%` and two hex digits.
fn file_name(key: &str) -> String {
    let mut name = String::new();
    for byte in key.bytes() {
        match byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            true => name.push(byte as char),
            false => name.push_str(&format!("%{byte:02X}")),
        }
    }
    name
}

fn percent_decode(name: &str) -> String {
    let bytes = name.as_bytes();
    let hex = |byte: u8| (byte as char).to_digit(16);
    let (mut out, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        // Only `%` and two hex digits; other file names in the folder are listed as they are.
        if bytes[at] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(at + 1).copied().and_then(hex),
                bytes.get(at + 2).copied().and_then(hex),
            )
        {
            out.push((high * 16 + low) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Files {
    pub(crate) fn open(app_id: &str) -> Result<Self, Error> {
        Ok(Files {
            dir: crate::app_folders(app_id)?.config.join("settings"),
        })
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(file_name(key))
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<String>, Error> {
        match std::fs::read_to_string(self.path(key)) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::failed(error)),
        }
    }

    pub(crate) fn set(&self, key: &str, value: &str) -> Result<(), Error> {
        std::fs::create_dir_all(&self.dir).map_err(Error::failed)?;
        let path = self.path(key);
        // A temp file of this write alone: two writers of one key, or `a.b` and `a.c`, must not share one.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut temp = path.clone().into_os_string();
        temp.push(format!(
            ".{}-{}.tmp~",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let temp = PathBuf::from(temp);
        // Synced before and after the rename, so a power loss cannot lose the new value or resurrect the old.
        use std::io::Write;
        let written = (|| {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(value.as_bytes())?;
            file.sync_all()?;
            std::fs::rename(&temp, &path)?;
            #[cfg(unix)]
            std::fs::File::open(&self.dir)?.sync_all()?;
            Ok::<(), std::io::Error>(())
        })();
        written.map_err(|error| {
            std::fs::remove_file(&temp).ok();
            Error::failed(error)
        })
    }

    pub(crate) fn remove(&self, key: &str) -> Result<(), Error> {
        match std::fs::remove_file(self.path(key)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::failed(error)),
        }
    }

    pub(crate) fn keys(&self) -> Result<Vec<String>, Error> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(Error::failed(error)),
        };
        Ok(entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !name.ends_with(".tmp~"))
            .map(|name| percent_decode(&name))
            .collect())
    }
}
