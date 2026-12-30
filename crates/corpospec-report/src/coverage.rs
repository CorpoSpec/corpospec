use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use colored::Colorize;
use serde_json::Value;

use crate::error::{ReportError, ReportResult as Result};

/// Extract all leaf property paths from a JSON Schema, resolving $ref via $defs.
pub fn extract_schema_paths(schema: &Value) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    let defs = schema.get("$defs").unwrap_or(&Value::Null);
    walk_schema(schema, "", defs, &mut paths);
    paths
}

fn walk_schema(node: &Value, prefix: &str, defs: &Value, out: &mut BTreeSet<String>) {
    // Handle $ref
    if let Some(ref_str) = node.get("$ref").and_then(|v| v.as_str()) {
        if let Some(def_name) = ref_str.strip_prefix("#/$defs/")
            && let Some(def) = defs.get(def_name)
        {
            walk_schema(def, prefix, defs, out);
        }
        return;
    }

    // Handle oneOf / anyOf (pick each variant)
    for combiner in &["oneOf", "anyOf"] {
        if let Some(variants) = node.get(combiner).and_then(|v| v.as_array()) {
            for variant in variants {
                walk_schema(variant, prefix, defs, out);
            }
            return;
        }
    }

    // Handle object with properties
    if let Some(props) = node.get("properties").and_then(|v| v.as_object()) {
        for (key, sub) in props {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{}.{}", prefix, key)
            };
            walk_schema(sub, &path, defs, out);
        }
        return;
    }

    // Handle array with items
    if let Some(items) = node.get("items") {
        walk_schema(items, prefix, defs, out);
        return;
    }

    // Leaf node (string, number, boolean, enum, etc.)
    if !prefix.is_empty() {
        out.insert(prefix.to_string());
    }
}

/// Extract all leaf paths from a serde_json::Value.
pub fn extract_json_paths(value: &Value) -> BTreeSet<String> {
    let mut paths = BTreeSet::new();
    walk_value(value, "", &mut paths);
    paths
}

fn walk_value(node: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match node {
        Value::Object(map) => {
            for (key, sub) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{}.{}", prefix, key)
                };
                walk_value(sub, &path, out);
            }
        }
        Value::Array(arr) => {
            // For arrays, walk the first element to get the shape
            if let Some(first) = arr.first() {
                walk_value(first, prefix, out);
            }
        }
        _ => {
            if !prefix.is_empty() {
                out.insert(prefix.to_string());
            }
        }
    }
}

/// Load all canonical JSON schemas and return (schema_slug, field_paths).
pub fn load_canonical_schemas(schemas_dir: &Path) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut result = BTreeMap::new();

    for entry in std::fs::read_dir(schemas_dir)
        .map_err(|source| ReportError::io("reading", schemas_dir, source))?
    {
        let entry = entry?;
        let path = entry.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if !name.ends_with(".schema.json") {
            continue;
        }

        let slug = name.trim_end_matches(".schema.json").to_string();
        let content = std::fs::read_to_string(&path)
            .map_err(|source| ReportError::io("reading", &path, source))?;
        let schema: Value = serde_json::from_str(&content)?;

        let mut paths = extract_schema_paths(&schema);
        // The `custom` property is a CorpoSpec-wide extension mechanism (boolean
        // schema `true` = accepts any value).  It does not need dedicated Rust
        // model coverage because it carries arbitrary user data.
        paths.remove("custom");
        result.insert(slug, paths);
    }

    Ok(result)
}

/// Generate model schemas from the same typed roots used by the validator.
/// Coverage compares them against the canonical files on disk.
pub fn model_schemas() -> BTreeMap<String, Value> {
    corpospec_types::roots::published_schemas(schemars::generate::SchemaSettings::default())
        .map(|(root, schema)| (root.slug.to_owned(), schema.to_value()))
        .collect()
}

/// Scan Typst template files for field access patterns matching data paths.
///
/// Typst templates access data in two ways:
///   - dot notation:  `data.entities`
///   - at-method:     `data.at("entities", default: ...)`
///
/// Both patterns are matched to build the set of accessed top-level keys.
pub fn scan_template_coverage(template_dir: &Path) -> Result<BTreeSet<String>> {
    let mut accessed = BTreeSet::new();
    let re_dot = regex::Regex::new(r#"data\.([a-z][a-z0-9_.]*)"#)?;
    let re_at = regex::Regex::new(r#"data\.at\("([a-z][a-z0-9_]*)""#)?;

    for entry in walkdir(template_dir)? {
        let content = std::fs::read_to_string(&entry)?;
        for cap in re_dot.captures_iter(&content) {
            if let Some(m) = cap.get(1) {
                // Skip the `at(` part if the dot-regex accidentally matched `data.at(`
                let val = m.as_str();
                if val != "at" && !val.starts_with("at(") {
                    accessed.insert(val.to_string());
                }
            }
        }
        for cap in re_at.captures_iter(&content) {
            if let Some(m) = cap.get(1) {
                accessed.insert(m.as_str().to_string());
            }
        }
    }

    Ok(accessed)
}

/// Scan all Typst template files for deep field access patterns.
///
/// Detects `.at("field_name"` patterns in .typ files (skipping comment lines).
/// Returns a set of all field names referenced across all templates.
pub fn scan_template_field_paths(template_dir: &Path) -> Result<BTreeSet<String>> {
    let re_at = regex::Regex::new(r#"\.at\("([a-z][a-z0-9_]*)""#)?;
    let mut fields = BTreeSet::new();

    for entry in walkdir(template_dir)? {
        let content = std::fs::read_to_string(&entry)?;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            for cap in re_at.captures_iter(line) {
                if let Some(m) = cap.get(1) {
                    fields.insert(m.as_str().to_string());
                }
            }
        }
    }

    Ok(fields)
}

fn walkdir(dir: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut files = Vec::new();
    if !dir.exists() {
        return Ok(files);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            files.extend(walkdir(&path)?);
        } else if path.extension().is_some_and(|e| e == "typ") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Compare canonical schema paths against model schema paths.
/// Returns (missing_in_model, extra_in_model) for each schema slug.
pub fn compare_coverage(
    canonical: &BTreeMap<String, BTreeSet<String>>,
    model: &BTreeMap<String, Value>,
) -> BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> {
    let mut results = BTreeMap::new();

    for (slug, canonical_paths) in canonical {
        let model_paths = model
            .get(slug)
            .map(extract_schema_paths)
            .unwrap_or_default();

        // Normalize: strip "type" → also accept "entity_type", "period_type", etc.
        // The Rust model uses serde(rename = "type") so the serialized JSON uses "type".
        // The coverage comparison should work on the serialized field names.

        let missing: BTreeSet<String> = canonical_paths.difference(&model_paths).cloned().collect();
        let extra: BTreeSet<String> = model_paths.difference(canonical_paths).cloned().collect();

        results.insert(slug.clone(), (missing, extra));
    }

    results
}

/// Run the canonical-vs-model schema coverage check against `schemas_dir`,
/// rendering progress and per-slug results to stdout.
///
/// Loads the canonical schemas, generates the model schemas from the Rust
/// types, compares every field path, and prints an `ok`/`MISS` line per slug
/// plus a coverage summary. Returns [`ReportError::Message`] (Display:
/// `"coverage check failed"`) when any field is uncovered, so callers can
/// surface a non-zero exit. Shared by the `corpospec-report` binary and the
/// unified `corpospec` CLI so the two cannot drift.
pub fn run_coverage_report(schemas_dir: &Path) -> Result<()> {
    println!(
        "{} Loading canonical schemas from {}",
        ">>".cyan(),
        schemas_dir.display()
    );

    let canonical = load_canonical_schemas(schemas_dir)?;

    println!("{} Generating model schemas from Rust types", ">>".cyan());
    let model = model_schemas();
    let absent: Vec<_> = model
        .keys()
        .filter(|slug| !canonical.contains_key(*slug))
        .map(String::as_str)
        .collect();
    if !absent.is_empty() {
        return Err(ReportError::msg(format!(
            "missing canonical schemas for {}",
            absent.join(", ")
        )));
    }
    let coverage = compare_coverage(&canonical, &model);

    let mut total_canonical = 0usize;
    let mut total_covered = 0usize;
    let mut total_missing = 0usize;
    let mut has_errors = false;

    for (slug, canonical_paths) in &canonical {
        let (missing, _) = &coverage[slug];
        let count = canonical_paths.len();
        total_canonical += count;

        if model.contains_key(slug) {
            let covered = count - missing.len();
            total_covered += covered;
            total_missing += missing.len();

            if missing.is_empty() {
                println!("  {} {} ({} fields)", "ok".green(), slug, count);
            } else {
                has_errors = true;
                println!(
                    "  {} {} ({}/{} fields covered, {} missing)",
                    "MISS".red().bold(),
                    slug,
                    covered,
                    count,
                    missing.len()
                );
                for path in missing {
                    println!("       - {}", path.yellow());
                }
            }
        } else {
            has_errors = true;
            total_missing += count;
            println!(
                "  {} {} (no model type, {} fields uncovered)",
                "MISS".red().bold(),
                slug,
                count
            );
        }
    }

    println!();
    println!(
        "Coverage: {}/{} fields ({:.1}%)",
        total_covered,
        total_canonical,
        if total_canonical > 0 {
            total_covered as f64 / total_canonical as f64 * 100.0
        } else {
            100.0
        }
    );

    if has_errors {
        println!(
            "{} Schema coverage incomplete. {} fields missing.",
            "FAIL".red().bold(),
            total_missing
        );
        return Err(ReportError::msg("coverage check failed"));
    }

    println!("{} All schema fields covered.", "ok".green().bold());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_rejects_missing_canonical_documents() {
        let dir = tempfile::tempdir().unwrap();
        assert!(run_coverage_report(dir.path()).is_err());
        std::fs::write(
            dir.path().join("manifest.schema.json"),
            r#"{"properties":{"company_id":{"type":"string"}}}"#,
        )
        .unwrap();
        let error = run_coverage_report(dir.path()).unwrap_err();
        assert!(error.to_string().contains("missing canonical schema"));
    }

    #[test]
    fn extract_schema_paths_flat_object() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "age": { "type": "integer" }
            }
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.contains("name"));
        assert!(paths.contains("age"));
        assert_eq!(paths.len(), 2);
    }

    #[test]
    fn extract_schema_paths_nested_object() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "outer": {
                    "type": "object",
                    "properties": {
                        "inner": { "type": "string" }
                    }
                }
            }
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.contains("outer.inner"));
        assert_eq!(paths.len(), 1);
    }

    #[test]
    fn extract_schema_paths_array_items() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "value": { "type": "number" }
                        }
                    }
                }
            }
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.contains("items.value"));
    }

    #[test]
    fn extract_schema_paths_with_ref() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "address": { "$ref": "#/$defs/Address" }
            },
            "$defs": {
                "Address": {
                    "type": "object",
                    "properties": {
                        "city": { "type": "string" },
                        "zip": { "type": "string" }
                    }
                }
            }
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.contains("address.city"));
        assert!(paths.contains("address.zip"));
    }

    #[test]
    fn extract_schema_paths_with_oneof() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "value": {
                    "oneOf": [
                        { "type": "string" },
                        { "type": "number" }
                    ]
                }
            }
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.contains("value"));
    }

    #[test]
    fn extract_schema_paths_empty_object() {
        let schema: Value = serde_json::json!({
            "type": "object",
            "properties": {}
        });
        let paths = extract_schema_paths(&schema);
        assert!(paths.is_empty());
    }

    #[test]
    fn extract_json_paths_flat() {
        let value: Value = serde_json::json!({
            "name": "test",
            "count": 42
        });
        let paths = extract_json_paths(&value);
        assert!(paths.contains("name"));
        assert!(paths.contains("count"));
    }

    #[test]
    fn extract_json_paths_nested() {
        let value: Value = serde_json::json!({
            "outer": { "inner": "value" }
        });
        let paths = extract_json_paths(&value);
        assert!(paths.contains("outer.inner"));
    }

    #[test]
    fn extract_json_paths_array_uses_first_element() {
        let value: Value = serde_json::json!({
            "items": [
                { "name": "first", "extra": 1 },
                { "name": "second" }
            ]
        });
        let paths = extract_json_paths(&value);
        assert!(paths.contains("items.name"));
        assert!(paths.contains("items.extra"));
    }

    #[test]
    fn extract_json_paths_empty_array() {
        let value: Value = serde_json::json!({
            "items": []
        });
        let paths = extract_json_paths(&value);
        assert!(!paths.contains("items"));
    }

    #[test]
    fn compare_coverage_detects_missing_fields() {
        let mut canonical = BTreeMap::new();
        let mut canonical_paths = BTreeSet::new();
        canonical_paths.insert("name".to_string());
        canonical_paths.insert("age".to_string());
        canonical_paths.insert("email".to_string());
        canonical.insert("person".to_string(), canonical_paths);

        let mut model = BTreeMap::new();
        let model_schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "age": { "type": "integer" }
            }
        });
        model.insert("person".to_string(), model_schema);

        let result = compare_coverage(&canonical, &model);
        let (missing, _extra) = result.get("person").unwrap();
        assert!(missing.contains("email"));
        assert_eq!(missing.len(), 1);
    }

    #[test]
    fn compare_coverage_detects_extra_fields() {
        let mut canonical = BTreeMap::new();
        let mut canonical_paths = BTreeSet::new();
        canonical_paths.insert("name".to_string());
        canonical.insert("person".to_string(), canonical_paths);

        let mut model = BTreeMap::new();
        let model_schema: Value = serde_json::json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "extra_field": { "type": "string" }
            }
        });
        model.insert("person".to_string(), model_schema);

        let result = compare_coverage(&canonical, &model);
        let (_missing, extra) = result.get("person").unwrap();
        assert!(extra.contains("extra_field"));
    }

    #[test]
    fn compare_coverage_handles_missing_model_slug() {
        let mut canonical = BTreeMap::new();
        let mut paths = BTreeSet::new();
        paths.insert("field".to_string());
        canonical.insert("missing-type".to_string(), paths);

        let model = BTreeMap::new();

        let result = compare_coverage(&canonical, &model);
        let (missing, _) = result.get("missing-type").unwrap();
        assert!(missing.contains("field"));
    }

    #[test]
    fn model_schemas_returns_nonempty_schemas() {
        let schemas = model_schemas();
        assert!(!schemas.is_empty());
        for (slug, schema) in &schemas {
            let paths = extract_schema_paths(schema);
            assert!(
                !paths.is_empty(),
                "model schema for '{}' has no extractable paths",
                slug
            );
        }
    }

    /// Model schemas and published roots must have exactly the same slugs.
    #[test]
    fn model_schemas_covers_every_published_root() {
        let schemas = model_schemas();
        let published: BTreeSet<_> = corpospec_types::published_roots()
            .map(|root| root.slug)
            .collect();
        assert_eq!(
            schemas.keys().map(String::as_str).collect::<BTreeSet<_>>(),
            published
        );
    }
}
