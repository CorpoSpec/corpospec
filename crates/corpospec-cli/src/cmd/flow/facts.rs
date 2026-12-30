//! Read only the documents explicitly referenced by one flow in a stable checkout.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_validate::refs::validate_path_ref_shape;
use serde_json::Value;

use crate::cmd::yaml::Budget;

const MAX_SOURCE_BYTES: u64 = 256 * 1024;
const MAX_SOURCES: usize = 256;

pub(crate) struct Repository {
    dir: PathBuf,
    documents: BTreeMap<String, Value>,
    remaining: u64,
    budget: Budget,
}

impl Repository {
    pub(crate) fn new(dir: &Path) -> Self {
        Self {
            // A trailing slash or "/." makes lstat follow a terminal symlink.
            dir: dir.components().collect(),
            documents: BTreeMap::new(),
            remaining: 4 * 1024 * 1024,
            budget: Budget::default(),
        }
    }

    pub(crate) fn resolve(&mut self, document: &str, pointer: &str) -> Result<u64> {
        ensure!(
            !document.contains(':') && validate_path_ref_shape(document).is_ok(),
            "Use a local PathRef for each fact source."
        );
        // Value::pointer accepts invalid tilde escapes as literal keys.
        ensure!(
            pointer.starts_with('/')
                && pointer
                    .split('~')
                    .skip(1)
                    .all(|s| s.starts_with(['0', '1'])),
            "Use a JSON Pointer to a field in the source."
        );
        if !self.documents.contains_key(document) {
            let value = self.load(document)?;
            self.documents.insert(document.to_owned(), value);
        }
        self.documents[document]
            .pointer(pointer)
            .and_then(Value::as_u64)
            .context("The field must exist and contain a nonnegative integer.")
    }

    fn load(&mut self, document: &str) -> Result<Value> {
        ensure!(self.documents.len() < MAX_SOURCES, "Too many fact sources.");
        // Check the root and every intermediate directory before descending.
        let mut path = self.dir.clone();
        for part in document.split('/') {
            ensure!(
                fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()),
                "Use a local source directory without symbolic links."
            );
            path.push(part);
        }
        path.set_extension("yaml");
        ensure!(
            fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()),
            "The fact source must be a regular YAML file."
        );
        let limit = self.remaining.min(MAX_SOURCE_BYTES);
        let mut bytes = Vec::new();
        let read = File::open(path)
            .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
            .map_err(|_| anyhow!("Cannot read the fact source."))?;
        let size = u64::try_from(read)?;
        ensure!(size <= limit, "Fact sources exceed the byte limit.");
        self.remaining -= size;
        let value = self.budget.parse(&bytes)?;
        ensure!(
            value.get("id").and_then(Value::as_str) == Some(document),
            "The source id must match its PathRef."
        );
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    const SOURCE: &str = "operations/orders";

    fn company(yaml: &str) -> TempDir {
        let dir = tempdir().expect("company");
        fs::create_dir(dir.path().join("operations")).expect("pillar");
        fs::write(dir.path().join("operations/orders.yaml"), yaml).expect("document");
        dir
    }

    #[test]
    fn snapshot_preserves_zero_arrays_escaped_keys_and_exact_integers() -> Result<()> {
        let dir = company("id: operations/orders\nitems: [0, {'a~/b': 18446744073709551615}]");
        let mut repo = Repository::new(dir.path());
        assert_eq!(repo.resolve(SOURCE, "/items/0")?, 0);
        fs::write(dir.path().join("operations/orders.yaml"), "id: changed")?;
        assert_eq!(repo.resolve(SOURCE, "/items/1/a~0~1b")?, u64::MAX);
        assert!(
            Repository::new(dir.path())
                .resolve(SOURCE, "/items/0")
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn rejects_missing_or_inexact_facts_and_invalid_pointers() {
        let dir = company("id: operations/orders\nitems: [-1, 1.0, '1', null, true, 6]\na~b: 9");
        let mut repo = Repository::new(dir.path());
        for pointer in [
            "",
            "items/5",
            "/missing",
            "/items",
            "/items/0",
            "/items/1",
            "/items/2",
            "/items/3",
            "/items/4",
            "/items/05",
            "/items/+5",
            "/items/6",
            "/a~b",
        ] {
            assert!(repo.resolve(SOURCE, pointer).is_err(), "{pointer}");
        }
    }

    #[test]
    fn invalid_or_ambiguous_documents_never_echo_content_or_paths() {
        for yaml in [
            "private: 3",
            "id: operations/private\nprivate: 3",
            "id: operations/orders\nprivate: 3\nprivate: 4",
            "id: operations/orders\nprivate: 3\n---\nprivate: 4",
            "id: operations/orders\nprivate: [3",
            "id: operations/orders\nprivate: 3\n0: 2\n'0': 4",
            "id: operations/orders\nprivate: 3\nother: .nan",
        ] {
            let dir = company(yaml);
            let error = Repository::new(dir.path())
                .resolve(SOURCE, "/private")
                .expect_err("invalid");
            let message = format!("{error:#}");
            assert!(!message.contains("private"));
            assert!(!message.contains(&dir.path().to_string_lossy()[..]));
        }
    }

    #[test]
    fn rejects_cross_company_references_and_nonfiles() -> Result<()> {
        let dir = company("id: operations/orders\ncount: 1");
        fs::create_dir(dir.path().join("operations/folder.yaml"))?;
        let mut repo = Repository::new(dir.path());
        for document in [
            "operations/../operations/orders",
            "other:operations/orders",
            "/operations/orders",
            "operations/orders.yaml",
            "operations/missing",
            "operations/folder",
        ] {
            assert!(repo.resolve(document, "/count").is_err());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_at_each_level() -> Result<()> {
        use std::os::unix::fs::symlink;

        let dir = company("id: operations/orders\ncount: 1");
        let linked = tempdir()?;
        let link = linked.path().join("company");
        symlink(dir.path(), &link)?;
        assert!(Repository::new(&link).resolve(SOURCE, "/count").is_err());
        assert!(
            Repository::new(&link.join("."))
                .resolve(SOURCE, "/count")
                .is_err()
        );
        let pillar = tempdir()?;
        symlink(
            dir.path().join("operations"),
            pillar.path().join("operations"),
        )?;
        assert!(
            Repository::new(pillar.path())
                .resolve(SOURCE, "/count")
                .is_err()
        );
        let file = tempdir()?;
        fs::create_dir(file.path().join("operations"))?;
        symlink(
            dir.path().join("operations/orders.yaml"),
            file.path().join("operations/orders.yaml"),
        )?;
        assert!(
            Repository::new(file.path())
                .resolve(SOURCE, "/count")
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn caps_per_source_and_total_reads() {
        let yaml = "id: operations/orders\ncount: 5\n";
        let dir = company(&format!("{yaml}#{}", "x".repeat(256 * 1024)));
        assert!(
            Repository::new(dir.path())
                .resolve(SOURCE, "/count")
                .is_err()
        );
        let dir = company(yaml);
        let mut repo = Repository::new(dir.path());
        repo.remaining = 8;
        assert!(repo.resolve(SOURCE, "/count").is_err());
    }
}
