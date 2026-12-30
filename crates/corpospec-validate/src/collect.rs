use glob::{Paths, Pattern, PatternError, glob};
use std::path::{Path, PathBuf};

use crate::error::{ValidationError, ValidationResult as Result};

/// Only the relative pattern may contain wildcards. Directory names such
/// as `company[1]` must never redirect discovery to a different directory.
pub(crate) fn data_glob(root: &Path, pattern: &str) -> std::result::Result<Paths, PatternError> {
    let literal = Pattern::escape(&root.to_string_lossy());
    glob(&Path::new(&literal).join(pattern).to_string_lossy())
}

/// Collect all .yaml files inside the `.corpospec/` data directory,
/// excluding the `schemas/` subdirectory.
pub fn collect_yaml_files(data_root: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in data_glob(data_root, "**/*.yaml")? {
        let path = entry.map_err(|e| ValidationError::Other(format!("glob entry: {e}")))?;
        let relative = path.strip_prefix(data_root).unwrap_or(&path);
        let rel_str = relative.to_string_lossy();
        if rel_str.starts_with("schemas/") || rel_str.starts_with("schemas\\") {
            continue;
        }
        files.push(path);
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Build a `.corpospec/` tree inside the temp dir and return the data_root path.
    fn setup_data_root(dir: &TempDir) -> PathBuf {
        let data_root = dir.path().join(".corpospec");

        // Data files that should be collected.
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();
        fs::write(entity_dir.join("company.yaml"), "id: entity/company").unwrap();

        let metrics_dir = data_root.join("metrics").join("definitions");
        fs::create_dir_all(&metrics_dir).unwrap();
        fs::write(metrics_dir.join("arr.yaml"), "id: metrics/definitions/arr").unwrap();

        // Schema files that should be excluded.
        let schema_dir = data_root.join("schemas");
        fs::create_dir_all(&schema_dir).unwrap();
        fs::write(schema_dir.join("entity.schema.json"), "{}").unwrap();
        // Also add a .yaml in schemas/ to confirm exclusion.
        fs::write(schema_dir.join("test.yaml"), "should: be-excluded").unwrap();

        data_root
    }

    #[test]
    fn collects_data_files() {
        let dir = TempDir::new().unwrap();
        let data_root = setup_data_root(&dir);
        let files = collect_yaml_files(&data_root).unwrap();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn excludes_schema_files() {
        let dir = TempDir::new().unwrap();
        let data_root = setup_data_root(&dir);
        let files = collect_yaml_files(&data_root).unwrap();
        for f in &files {
            let rel = f.strip_prefix(&data_root).unwrap().to_string_lossy();
            assert!(
                !rel.starts_with("schemas/"),
                "should exclude schemas/ but found: {}",
                rel
            );
        }
    }

    #[test]
    fn returns_sorted_paths() {
        let dir = TempDir::new().unwrap();
        let data_root = setup_data_root(&dir);
        let files = collect_yaml_files(&data_root).unwrap();
        let sorted: Vec<PathBuf> = {
            let mut s = files.clone();
            s.sort();
            s
        };
        assert_eq!(files, sorted);
    }

    #[test]
    fn returns_empty_for_empty_dir() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();
        let files = collect_yaml_files(&data_root).unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn collects_manifest_yaml() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        fs::create_dir_all(&data_root).unwrap();
        fs::write(data_root.join("manifest.yaml"), "spec_version: 0.1.0").unwrap();
        let files = collect_yaml_files(&data_root).unwrap();
        assert_eq!(files.len(), 1);
        let rel = files[0].strip_prefix(&data_root).unwrap().to_string_lossy();
        assert_eq!(rel, "manifest.yaml");
    }

    #[test]
    fn collects_nested_files() {
        let dir = TempDir::new().unwrap();
        let data_root = dir.path().join(".corpospec");
        let deep = data_root.join("people").join("team");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("member.yaml"), "id: people/team/member").unwrap();
        let files = collect_yaml_files(&data_root).unwrap();
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn error_on_nonexistent_dir() {
        // glob on a nonexistent path returns empty, not an error.
        let data_root = TempDir::new().unwrap().path().join("missing");
        let files = collect_yaml_files(&data_root).unwrap();
        assert!(files.is_empty());
    }
}
