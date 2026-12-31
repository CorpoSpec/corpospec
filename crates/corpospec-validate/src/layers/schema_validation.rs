//! Layer 2: JSON Schema validation.
//!
//! Each parsed YAML file is matched to an embedded schema slug via
//! [`crate::schemas::schema_for_path`] and validated against the
//! draft-2020-12 compiled schema. Registry setup and schema compilation
//! failures are emitted as diagnostics, not panics — a broken
//! schema produces one error and other roots still run.

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::schemas::schema_for_path;

/// Layer 2: Validate each YAML file against its embedded JSON Schema.
///
/// `embedded_schemas` maps slug (e.g. "entity") to the serde_json::Value of the schema.
/// `data_root` is the `.corpospec/` directory; file paths are made relative to it
/// for schema resolution via `schema_for_path()`.
///
/// Returns (error_messages, warning_messages).
pub fn layer2_schema_validation(
    parsed: &[(PathBuf, Value)],
    embedded_schemas: &HashMap<String, Value>,
    data_root: &Path,
) -> (Vec<String>, Vec<String>) {
    let mut warnings = Vec::new();
    let errors = evaluate(parsed, embedded_schemas, data_root, Some(&mut warnings))
        .err()
        .unwrap_or_default();
    (errors, warnings)
}

/// Return invalid mapped record positions without formatting private values.
/// A schema compilation failure is fatal, not an empty set of failures.
pub fn invalid_records(
    parsed: &[(PathBuf, Value)],
    embedded_schemas: &HashMap<String, Value>,
    data_root: &Path,
) -> Result<Vec<usize>, Vec<String>> {
    evaluate(parsed, embedded_schemas, data_root, None)
}

fn evaluate(
    parsed: &[(PathBuf, Value)],
    embedded_schemas: &HashMap<String, Value>,
    data_root: &Path,
    mut warnings: Option<&mut Vec<String>>,
) -> Result<Vec<usize>, Vec<String>> {
    let layout = crate::schemas::InputLayout::for_company(parsed, data_root);
    let diagnostics = warnings.is_some();
    let mut errors: Vec<String> = Vec::new();

    // Build a registry from all embedded schemas so $ref across schemas works.
    let mut registry_builder = jsonschema::Registry::new();
    for schema_value in embedded_schemas.values() {
        if let Some(id) = schema_value.get("$id").and_then(|v| v.as_str()) {
            registry_builder = match registry_builder.add(id, schema_value) {
                Ok(b) => b,
                Err(e) => {
                    errors.push(format!("Layer 2: Cannot register schema '{}': {}", id, e));
                    return Err(errors);
                }
            };
        }
    }
    let registry = match registry_builder.prepare() {
        Ok(r) => r,
        Err(e) => {
            errors.push(format!("Layer 2: Cannot prepare schema registry: {}", e));
            return Err(errors);
        }
    };

    // Reuse compiled validators across files of the same type. Cache failures
    // too, so one broken schema causes one diagnostic for the entire run.
    let mut validators = HashMap::new();
    let mut invalid = Vec::new();
    for (index, (file, value)) in parsed.iter().enumerate() {
        let relative = file
            .strip_prefix(data_root)
            .unwrap_or(file)
            .to_string_lossy();
        #[cfg(windows)]
        let relative = relative.replace('\\', "/");

        if layout.is_local_server(&relative, value) {
            if let Some(messages) = &mut warnings {
                messages.push(format!("Layer 2: {relative} is an unregistered local MCP server. Migrate to the mcp-server schema before upgrading the manifest to 0.20."));
            } else {
                // A caller asking for usable mapped records must also exclude
                // local inputs, just as for other paths without a schema.
                invalid.push(index);
            }
            continue;
        }
        let Some(slug) = schema_for_path(&relative) else {
            if !diagnostics {
                invalid.push(index);
            }
            continue;
        };
        let Some(schema) = embedded_schemas.get(slug) else {
            errors.push(format!(
                "Layer 2: No embedded schema for slug '{slug}' (file {relative})"
            ));
            invalid.push(index);
            continue;
        };
        let compiled = validators.entry(slug).or_insert_with(|| {
            jsonschema::draft202012::options()
                .should_validate_formats(true)
                .with_registry(&registry)
                .build(schema)
                .map_err(|e| errors.push(format!("Layer 2: Cannot compile schema '{slug}': {e}")))
                .ok()
        });
        if let Some(validator) = compiled {
            // For operating records also require successful typed deserialization.
            // Legacy lifecycle cohorts accept equivalent spellings such as 1.0.
            // A valid schema alone cannot guarantee usable integer coefficients.
            let readable = || {
                schema.get("x-corpospec-pillar").is_none()
                    || corpospec_types::root_by_slug(slug)
                        .is_some_and(|r| !r.is_operating_record() || r.accepts_document(value))
            };
            if !diagnostics {
                if !validator.is_valid(value) || !readable() {
                    invalid.push(index);
                }
                continue;
            }
            let prior = errors.len();
            for error in validator.iter_errors(value) {
                errors.push(format!(
                    "Layer 2: {relative} -> {}: {error}",
                    error.instance_path()
                ));
            }
            if errors.len() == prior && !readable() {
                errors.push(format!("Layer 2: {relative} cannot be read as {slug}. Check number ranges and use integer notation for whole-number fields."));
            }
        }
    }

    if errors.is_empty() {
        Ok(invalid)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Build an embedded schema map with a single test schema that requires "id" as string.
    /// The data_root is the temp dir itself; files at data_root/entity/... will match
    /// schema_for_path("entity/...") -> "entity".
    fn create_embedded_schemas() -> HashMap<String, Value> {
        let mut map = HashMap::new();
        // Use "entity" slug so schema_for_path("entity/...") resolves.
        let schema = serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://corpospec.com/schemas/0.1.0/entity.schema.json",
            "type": "object",
            "required": ["id"],
            "properties": {
                "id": { "type": "string" }
            },
            "additionalProperties": true
        });
        map.insert("entity".to_string(), schema);
        map
    }

    #[test]
    fn reports_one_compiler_error_per_slug_and_each_invalid_document() {
        let root = Path::new("data");
        let mut schemas = create_embedded_schemas();
        schemas.insert("person".into(), serde_json::json!({ "type": "invalid" }));
        let files = [
            "people/team/a.yaml",
            "entity/company.yaml",
            "people/team/b.yaml",
            "entity/company-second.yaml",
        ];
        let parsed = files.map(|file| (root.join(file), serde_json::json!({})));

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, root);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].contains("Cannot compile schema 'person'"));
        assert!(errors[1].contains("company.yaml"));
        assert!(errors[2].contains("company-second.yaml"));
    }

    #[test]
    fn layer2_validates_conforming_data() {
        let dir = TempDir::new().unwrap();
        let schemas = create_embedded_schemas();

        let data_root = dir.path();
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();
        let file = entity_dir.join("company.yaml");
        fs::write(&file, "id: entity/company").unwrap();

        let value: Value = serde_yaml::from_str("id: entity/company").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, data_root);
        assert!(errors.is_empty());
    }

    #[test]
    fn layer2_reports_schema_violations() {
        let dir = TempDir::new().unwrap();
        let schemas = create_embedded_schemas();

        let data_root = dir.path();
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();
        let file = entity_dir.join("company.yaml");
        // Missing required "id" field.
        fs::write(&file, "name: test").unwrap();

        let value: Value = serde_yaml::from_str("name: test").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, data_root);
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer2_skips_unmapped_files() {
        let dir = TempDir::new().unwrap();
        let schemas = create_embedded_schemas();

        let data_root = dir.path();
        let unmapped_dir = data_root.join("unmapped");
        fs::create_dir_all(&unmapped_dir).unwrap();
        let file = unmapped_dir.join("test.yaml");
        fs::write(&file, "anything: goes").unwrap();

        let value: Value = serde_yaml::from_str("anything: goes").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, data_root);
        assert!(errors.is_empty());
    }

    #[test]
    fn layer2_reports_missing_slug_in_embedded() {
        let dir = TempDir::new().unwrap();
        // Empty embedded schemas — slug "entity" not present.
        let schemas: HashMap<String, Value> = HashMap::new();

        let data_root = dir.path();
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();
        let file = entity_dir.join("company.yaml");
        fs::write(&file, "id: test").unwrap();

        let value: Value = serde_yaml::from_str("id: test").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, data_root);
        assert!(!errors.is_empty());
    }

    #[test]
    fn layer2_handles_empty_parsed_list() {
        let dir = TempDir::new().unwrap();
        let schemas = create_embedded_schemas();

        let (errors, _) = layer2_schema_validation(&[], &schemas, dir.path());
        assert!(errors.is_empty());
    }

    #[test]
    fn layer2_reports_wrong_type() {
        let dir = TempDir::new().unwrap();
        let schemas = create_embedded_schemas();

        let data_root = dir.path();
        let entity_dir = data_root.join("entity");
        fs::create_dir_all(&entity_dir).unwrap();
        let file = entity_dir.join("company.yaml");
        // "id" should be string, not integer.
        fs::write(&file, "id: 42").unwrap();

        let value: Value = serde_yaml::from_str("id: 42").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &schemas, data_root);
        assert!(!errors.is_empty());
    }

    // ---- Coverage gap tests ----

    #[test]
    fn layer2_handles_unknown_schema_specification() {
        // Resource::from_contents treats unknown $schema as Draft::Unknown.
        // Validation should still work (the schema is structurally valid).
        let dir = TempDir::new().unwrap();
        let data_root = dir.path();

        let schema_with_unknown_spec = serde_json::json!({
            "$schema": "http://bogus-specification/not-a-draft",
            "$id": "https://corpospec.com/schemas/0.1.0/manifest.schema.json",
            "type": "object"
        });
        let mut embedded = HashMap::new();
        embedded.insert("manifest".to_string(), schema_with_unknown_spec);

        let file = data_root.join("manifest.yaml");
        fs::write(&file, "spec_version: '0.1.0'").unwrap();
        let value: Value = serde_yaml::from_str("spec_version: '0.1.0'").unwrap();
        let parsed = vec![(file, value)];

        // Should not panic; resource creation succeeds with Draft::Unknown.
        let (_errors, _) = layer2_schema_validation(&parsed, &embedded, data_root);
    }

    #[test]
    fn layer2_reports_schema_compilation_failure() {
        // build() fails when schema references unknown resource.
        let dir = TempDir::new().unwrap();
        let data_root = dir.path();

        // Schema with $ref to a completely non-existent resource.
        // The $id is valid so Resource loads, but build() will fail
        // when it can't resolve the $ref at compile time.
        let broken_ref_schema = serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://corpospec.com/schemas/0.1.0/manifest.schema.json",
            "$ref": "https://nonexistent.example.com/does-not-exist.json"
        });
        let mut embedded = HashMap::new();
        embedded.insert("manifest".to_string(), broken_ref_schema);

        let file = data_root.join("manifest.yaml");
        fs::write(&file, "spec_version: '0.1.0'").unwrap();
        let value: Value = serde_yaml::from_str("spec_version: '0.1.0'").unwrap();
        let parsed = vec![(file, value)];

        let (errors, _) = layer2_schema_validation(&parsed, &embedded, data_root);
        assert!(!errors.is_empty());
    }
}
