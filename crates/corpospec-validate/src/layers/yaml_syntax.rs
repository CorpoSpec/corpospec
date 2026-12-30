//! Layer 1: YAML syntax.
//!
//! Parses every discovered YAML file and emits a diagnostic for each
//! read or parse error. Downstream layers consume the parsed values —
//! files that fail to parse here are silently dropped so later layers
//! never see half-parsed state.

use serde_json::Value;
use std::fs;
use std::path::PathBuf;

/// Layer 1: Parse all YAML files and report syntax errors.
///
/// Returns (parsed_files, error_messages, warning_messages).
pub fn layer1_yaml_syntax(files: &[PathBuf]) -> (Vec<(PathBuf, Value)>, Vec<String>, Vec<String>) {
    let mut parsed: Vec<(PathBuf, Value)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    for file in files {
        let content = match fs::read_to_string(file) {
            Ok(c) => c,
            Err(e) => {
                errors.push(format!("Layer 1: Cannot read {}: {}", file.display(), e));
                continue;
            }
        };

        if content.trim().is_empty() {
            parsed.push((file.clone(), Value::Null));
            continue;
        }
        match crate::yaml::Budget::default().parse(content.as_bytes()) {
            Ok(value) => parsed.push((file.clone(), value)),
            Err(e) => {
                errors.push(format!(
                    "Layer 1: YAML parse error in {}: {}",
                    file.display(),
                    e
                ));
            }
        }
    }

    (parsed, errors, vec![])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn layer1_parses_valid_yaml() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.yaml");
        fs::write(&file, "key: value\nlist:\n  - a\n  - b").unwrap();

        let (parsed, errors, _warnings) = layer1_yaml_syntax(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, file);
    }

    #[test]
    fn rejects_nested_duplicate_keys_without_exposing_values() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("bad.yaml");
        fs::write(&file, "plan: {state: private-value, state: done}").unwrap();
        let (parsed, errors, _) = layer1_yaml_syntax(&[file]);
        assert!(parsed.is_empty());
        assert_eq!(errors.len(), 1);
        assert!(!errors[0].contains("private-value"));
    }

    #[test]
    fn layer1_reports_invalid_yaml() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("bad.yaml");
        fs::write(&file, "key: [invalid\n  yaml: {").unwrap();

        let (parsed, errors, _warnings) = layer1_yaml_syntax(&[file]);
        assert!(!errors.is_empty());
        assert!(parsed.is_empty());
    }

    #[test]
    fn layer1_reports_unreadable_file() {
        let nonexistent = TempDir::new().unwrap().path().join("missing.yaml");
        let (parsed, errors, _warnings) = layer1_yaml_syntax(&[nonexistent]);
        assert_eq!(errors.len(), 1);
        assert!(parsed.is_empty());
    }

    #[test]
    fn layer1_handles_empty_file_list() {
        let (parsed, errors, _warnings) = layer1_yaml_syntax(&[]);
        assert!(errors.is_empty());
        assert!(parsed.is_empty());
    }

    #[test]
    fn layer1_handles_mix_of_valid_and_invalid() {
        let dir = TempDir::new().unwrap();
        let good = dir.path().join("good.yaml");
        let bad = dir.path().join("bad.yaml");
        fs::write(&good, "key: value").unwrap();
        fs::write(&bad, "key: [broken").unwrap();

        let (parsed, errors, _warnings) = layer1_yaml_syntax(&[good.clone(), bad]);
        assert_eq!(errors.len(), 1);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, good);
    }

    #[test]
    fn layer1_parses_empty_yaml_document() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("empty.yaml");
        fs::write(&file, "").unwrap();

        let (parsed, errors, _warnings) = layer1_yaml_syntax(std::slice::from_ref(&file));
        assert!(errors.is_empty());
        assert_eq!(parsed.len(), 1);
        // Empty YAML parses to Null.
        assert_eq!(parsed[0].1, Value::Null);
    }
}
