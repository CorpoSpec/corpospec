use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use colored::Colorize;
use serde_json::Value;

use crate::error::{ReportError, ReportResult as Result};

/// Extract schema paths across branches and nested array items. A recursive
/// reference is expanded once on each path to keep the catalog finite.
pub fn extract_schema_paths(schema: &Value) -> BTreeSet<String> {
    schema_paths(schema).unwrap_or_default()
}

fn schema_paths(schema: &Value) -> Result<BTreeSet<String>> {
    let mut paths = BTreeSet::new();
    let mut nodes = 100_000usize;
    walk_schema(schema, "", schema, &mut Vec::new(), &mut paths, &mut nodes)?;
    Ok(paths)
}

fn walk_schema<'a>(
    node: &'a Value,
    prefix: &str,
    root: &'a Value,
    active: &mut Vec<&'a str>,
    out: &mut BTreeSet<String>,
    nodes: &mut usize,
) -> Result<()> {
    if *nodes == 0 || active.len() > 64 || prefix.len() > 4096 {
        return Err(ReportError::msg("schema exceeds traversal limits"));
    }
    *nodes -= 1;
    let mut nested = false;
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix('#')
            .and_then(|p| root.pointer(p))
            .ok_or_else(|| ReportError::msg("unresolved local schema reference"))?;
        if !active.contains(&reference) {
            active.push(reference);
            walk_schema(target, prefix, root, active, out, nodes)?;
            active.pop();
        }
        nested = true;
    }
    for key in ["oneOf", "anyOf", "allOf", "prefixItems"] {
        if let Some(variants) = node.get(key).and_then(Value::as_array) {
            for variant in variants {
                walk_schema(variant, prefix, root, active, out, nodes)?;
            }
            nested = true;
        }
    }
    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        for (key, sub) in properties {
            let name = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            walk_schema(sub, &name, root, active, out, nodes)?;
        }
        nested = true;
    }
    if let Some(items) = node.get("items") {
        walk_schema(items, prefix, root, active, out, nodes)?;
        nested = true;
    }
    if !nested && !prefix.is_empty() {
        out.insert(prefix.to_owned());
    }
    Ok(())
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
            // Different variants and optional fields can occur in any row.
            for item in arr {
                walk_value(item, prefix, out);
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

        let mut paths = schema_paths(&schema)?;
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

#[derive(Debug, serde::Serialize)]
pub struct Coverage {
    pub passed: bool,
    pub total: usize,
    pub covered: usize,
    pub schemas: BTreeMap<String, SchemaCoverage>,
}

#[derive(Debug, serde::Serialize)]
pub struct SchemaCoverage {
    pub fields: usize,
    pub model: bool,
    pub missing: BTreeSet<String>,
}

/// Compare canonical fields to the compiled registry, independently of
/// company usage or which values an individual template displays.
pub fn inspect(schemas_dir: &Path) -> Result<Coverage> {
    let canonical = load_canonical_schemas(schemas_dir)?;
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
    let mut report = Coverage {
        passed: true,
        total: 0,
        covered: 0,
        schemas: BTreeMap::new(),
    };
    for (slug, (missing, _)) in compare_coverage(&canonical, &model) {
        let fields = canonical[&slug].len();
        let found = model.contains_key(&slug);
        report.passed &= found && missing.is_empty() && fields > 0;
        report.total += fields;
        report.covered += fields - missing.len();
        report.schemas.insert(
            slug,
            SchemaCoverage {
                fields,
                model: found,
                missing,
            },
        );
    }
    Ok(report)
}

pub fn run_coverage_report(schemas_dir: &Path) -> Result<()> {
    println!(
        "{} Loading canonical schemas from {}",
        ">>".cyan(),
        schemas_dir.display()
    );
    let report = inspect(schemas_dir)?;
    for (slug, schema) in report.schemas {
        if schema.model && schema.missing.is_empty() && schema.fields > 0 {
            println!("  {} {} ({} fields)", "ok".green(), slug, schema.fields);
        } else {
            println!(
                "  {} {} ({} fields, {} missing)",
                "MISS".red().bold(),
                slug,
                schema.fields,
                schema.missing.len()
            );
            for path in schema.missing {
                println!("       - {}", path.yellow());
            }
        }
    }
    println!(
        "\nCoverage: {}/{} fields ({:.1}%)",
        report.covered,
        report.total,
        report.covered as f64 / report.total.max(1) as f64 * 100.0
    );
    if !report.passed {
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
    fn resolves_shared_and_recursive_variants_without_dropping_siblings() {
        let schema = serde_json::json!({
            "$defs":{"Node":{"properties":{"name":{"type":"string"},"children":{"items":{"$ref":"#/$defs/Node"}}}}},
            "allOf":[{"properties":{"a":{"$ref":"#/$defs/Node"}}},{"properties":{"b":{"$ref":"#/$defs/Node"}}}],
            "properties":{"c":{"type":"string"}}
        });
        let paths = extract_schema_paths(&schema);
        assert_eq!(
            paths.into_iter().collect::<Vec<_>>(),
            ["a.name", "b.name", "c"]
        );
        assert!(schema_paths(&serde_json::json!({"$ref":"#/$defs/Missing"})).is_err());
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
    fn extract_json_paths_array_includes_later_fields() {
        let value: Value = serde_json::json!({
            "items": [
                { "name": "first", "extra": 1 },
                { "name": "second", "later": true }
            ]
        });
        let paths = extract_json_paths(&value);
        assert!(paths.contains("items.name"));
        assert!(paths.contains("items.extra"));
        assert!(paths.contains("items.later"));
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
