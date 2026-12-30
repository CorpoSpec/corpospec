//! Report tests use the published examples. PDF tests also require Typst.

use std::path::{Path, PathBuf};

/// Records that a test prerequisite is absent.
///
/// Panics when the `CI` environment variable is set — CI provisions every
/// prerequisite, so absence there is a configuration defect, not a reason to
/// skip. Locally it prints a skip line and returns, leaving the caller to
/// `return` out of the test.
pub(crate) fn missing_prerequisite(what: &str) {
    assert!(
        std::env::var_os("CI").is_none(),
        "test prerequisite missing in CI: {what}. \
         CI must provision it — a skipped e2e report test is a green test that \
         ran nothing."
    );
    eprintln!("Skipping: {what} is not available");
}

pub(crate) fn examples_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace/crates/corpospec-report")
        .join("examples")
}

/// Override the data directory when testing a separate company repository.
pub(crate) fn company_dir() -> PathBuf {
    std::env::var_os("CORPOSPEC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| examples_root().join("acme"))
}
