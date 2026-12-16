// Ported from 0xtlt/prismsdk crates/prism-cli/src/temp_dir.rs @ d8dad48. Copyright (c) 2026 Prism contributors. MIT OR
// Apache-2.0, see third_party/prism/LICENSE-MIT. Ledger: third_party/prism/PORTED.md. Parallax changes: none.
//! Folders that tests make in the system's temp directory. The guard removes
//! its folder when dropped, also when the test fails (a panic unwinds through
//! it), so test runs leave nothing behind (`%TEMP%` on Windows). The unit
//! tests and the integration tests (`tests/*.rs`, through `#[path]`) share it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder in the temp directory, named after `tag`, removed with all it
/// holds when dropped. It is not created: the code under test makes it.
/// Bind it before what writes into it, so that is dropped first.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "parallax-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        TempDir(dir)
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
