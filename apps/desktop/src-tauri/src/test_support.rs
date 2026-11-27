//! A scratch folder for the tests that need a vault file. The folder is removed when the value is dropped, so a test
//! that fails still cleans up. Nothing here is compiled outside the tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A new, empty folder under the system temporary folder, removed on drop.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    /// A new folder whose name holds `label`, the process id and a counter, so no two tests share one.
    #[allow(clippy::expect_used)]
    pub(crate) fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "betterm-desktop-{label}-{}-{count}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    /// The folder.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
