//! Resolve registered files once by their longest matching path. The same
//! checkout can contain several historical prefixes for the same collection.
use super::{ReportError, Result, bail, load_bounded};
use corpospec_validate::yaml::Budget;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub(super) struct Collections {
    paths: BTreeMap<&'static str, Vec<(PathBuf, String)>>,
    budget: Budget,
}

impl Collections {
    pub(super) fn scan(root: &Path) -> Result<Self> {
        // Use the inventory's depth, file-count and symlink guards before any
        // legacy loader can open a directory or expand a pattern under it.
        let root: PathBuf = root.components().collect();
        if !root.symlink_metadata()?.is_dir() {
            return bail("Use a regular company directory.");
        }
        let mut files = Vec::new();
        crate::inventory::discover(&root, 0, &mut files)
            .map_err(|e| ReportError::msg(e.to_string()))?;
        files.sort();
        let mut index = Self {
            paths: BTreeMap::new(),
            budget: Budget::with_limit(128 * 1024 * 1024),
        };
        let mut remaining = 64 * 1024 * 1024_u64;
        for file in files {
            let path = file
                .strip_prefix(&root)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| ReportError::msg("Expected UTF-8 company paths."))?
                .replace('\\', "/");
            if let Some(stem) = path.strip_suffix(".yaml")
                && let Some(spec) = corpospec_types::root_for_path(&path)
            {
                let bytes = file.symlink_metadata()?.len();
                remaining = remaining
                    .checked_sub(bytes)
                    .filter(|_| bytes <= 4 * 1024 * 1024)
                    .ok_or_else(|| {
                        ReportError::msg("Limit records to 4 MiB each and 64 MiB total.")
                    })?;
                index
                    .paths
                    .entry(spec.slug)
                    .or_default()
                    .push((file, stem.to_owned()));
            }
        }
        Ok(index)
    }

    /// Keep a bad or repeated row from producing a deceptively complete
    /// register. Never put source values or sensitive filenames in errors.
    pub(super) fn registered<T: DeserializeOwned>(&mut self, slug: &str) -> Result<Vec<T>> {
        let mut ids = BTreeSet::new();
        let mut rows = Vec::new();
        let invalid =
            || ReportError::msg(format!("Invalid {slug} record. Run corpospec validate."));
        for (path, stem) in self.paths.remove(slug).unwrap_or_default() {
            let value: Value = load_bounded(&path, &mut self.budget).map_err(|_| invalid())?;
            if !ids.insert(stem.clone())
                || value["id"]
                    .as_str()
                    .is_some_and(|id| id != stem && !ids.insert(id.to_owned()))
            {
                return bail(format!(
                    "Ambiguous {slug} ID. Check the collection aliases."
                ));
            }
            rows.push(serde_json::from_value(value).map_err(|_| invalid())?);
        }
        Ok(rows)
    }
}
