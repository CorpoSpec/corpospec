//! Check that each YAML document survives a read, write and second read.
//! Errors identify the file and operation without printing document values.
use std::path::Path;

use serde::{Serialize, de::DeserializeOwned};

/// Compare the typed values before and after serialization.
pub fn check<T: DeserializeOwned + Serialize + PartialEq>(yaml: &str) -> Result<(), &'static str> {
    let first: T = serde_yaml::from_str(yaml).map_err(|_| "cannot decode YAML")?;
    let encoded = serde_yaml::to_string(&first).map_err(|_| "cannot encode YAML")?;
    let second: T = serde_yaml::from_str(&encoded).map_err(|_| "cannot decode serialized YAML")?;
    if first != second {
        return Err("typed value changed during serialization");
    }
    Ok(())
}

type Check = fn(&str) -> Result<(), &'static str>;
macro_rules! register_roots {
    ($(($slug:literal, $module:ident::$model:ident, $($metadata:tt)*)),+ $(,)?) => {
        /// Every registered model, including pending models, has a typed check.
        pub const CHECKS: &[(&str, Check)] = &[$(($slug, check::<crate::$module::$model>)),+];
    };
}
include!("roots/registry.rs");

/// Document counts and extension paths relative to the data directory.
#[derive(Debug, Default)]
pub struct Summary {
    pub typed: usize,
    pub unclaimed: Vec<String>,
}

impl Summary {
    /// Match the exact set of extensions. A stale entry also fails.
    pub fn require(&self, allowed: &str, minimum: usize) -> Result<(), String> {
        let mut expected = allowed
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect::<Vec<_>>();
        expected.sort_unstable();
        if self.unclaimed != expected {
            return Err("The unclaimed YAML paths differ from the expected list.".into());
        }
        if self.typed < minimum {
            return Err(format!(
                "Found {} typed YAML documents. Expected at least {minimum}.",
                self.typed
            ));
        }
        Ok(())
    }
}

/// Walk regular YAML files in deterministic order. Never follow links out of
/// the data directory or silently skip a directory that could not be read.
pub fn inspect(root: &Path) -> Result<Summary, String> {
    let mut summary = Summary::default();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let mut entries = dir
            .read_dir()
            .and_then(|it| it.collect::<std::io::Result<Vec<_>>>())
            .map_err(|_| "Cannot read the YAML directory.")?;
        entries.sort_by_key(|file| file.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|_| "Cannot inspect a directory entry.")?;
            if kind.is_symlink() {
                return Err("YAML round-trip requires a tree without symbolic links.".into());
            }
            if kind.is_dir() {
                pending.push(path);
                continue;
            }
            if !kind.is_file() || path.extension().is_none_or(|ext| ext != "yaml") {
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|_| "Invalid YAML path.")?
                .to_str()
                .ok_or("Expected a UTF-8 YAML path.")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let checker = if let Some(spec) = crate::root_for_path(&relative) {
                summary.typed += 1;
                CHECKS
                    .iter()
                    .find(|(slug, _)| *slug == spec.slug)
                    .ok_or("Missing round-trip check for registered YAML type.")?
                    .1
            } else {
                summary.unclaimed.push(relative.clone());
                check::<serde_yaml::Value>
            };
            let yaml =
                std::fs::read_to_string(path).map_err(|_| format!("Cannot read {relative}."))?;
            checker(&yaml)
                .map_err(|reason| format!("YAML round-trip failed for {relative}. {reason}."))?;
        }
    }
    summary.unclaimed.sort_unstable();
    Ok(summary)
}
