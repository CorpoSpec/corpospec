//! Generate anonymous documents solely to exercise the published schemas
//! and inventory. Business consistency and authorization require separate tests.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use corpospec_report::{coverage::load_canonical_schemas, inventory::Snapshot};
use corpospec_types::{RootSpec, published_roots, root_for_path};
use corpospec_validate::layers::schema_validation::layer2_schema_validation;
use regex::Regex;
use serde_json::{Value, json};

fn string_sample(schema: &Value) -> Value {
    if let Some(pattern) = schema["pattern"].as_str() {
        let regex = Regex::new(pattern).unwrap();
        // Representatives of the string constraints used by the registry.
        let sample = [
            "sample",
            "sample/item",
            "US",
            "US-CA",
            "USD",
            "Q1",
            "#123456",
            "1.0.0",
            "01234567890123456789",
            "2024",
            "02-29",
            "12345678",
            "10",
        ]
        .into_iter()
        .find(|s| regex.is_match(s))
        .unwrap_or_else(|| panic!("Add a witness for {pattern}"));
        return json!(sample);
    }
    json!(match schema["format"].as_str() {
        Some("date") => "2024-02-29",
        Some("date-time") => "2024-02-29T12:35:11Z",
        Some("uri") => "https://example.org/",
        Some("email") => "sample@example.org",
        _ => "sample",
    })
}

/// Fill all fields. Exercise variants separately, avoiding a Cartesian
/// product of unrelated alternatives. One value suffices for scalar enums.
fn witnesses(root: &Value, schema: &Value, depth: u8) -> Vec<Value> {
    assert!(depth < 64, "unexpected recursive schema");
    let child = |sub: &Value| witnesses(root, sub, depth + 1);
    if let Some(props) = schema["properties"].as_object() {
        let mut base = json!({});
        let mut alternatives = Vec::new();
        for (name, property) in props {
            let mut values = child(property).into_iter();
            base[name] = values.next().unwrap();
            alternatives.extend(values.map(|value| (name, value)));
        }
        let mut docs = vec![base.clone()];
        for (name, value) in alternatives {
            let mut doc = base.clone();
            doc[name] = value;
            docs.push(doc);
        }
        // Historical and current spellings describe one optional fact.
        // Generate a separate witness for each without supplying both.
        if let Some(keys) = schema["not"]["required"].as_array() {
            assert_eq!(keys.len(), 2);
            let mut variants = Vec::new();
            for doc in docs {
                for key in keys {
                    let mut sample = doc.clone();
                    sample
                        .as_object_mut()
                        .unwrap()
                        .remove(key.as_str().unwrap())
                        .unwrap();
                    variants.push(sample);
                }
            }
            return variants;
        }
        // Draft 2020-12 applies sibling properties alongside $ref and oneOf.
        // Include both the shared fields and each tagged variant's fields.
        if schema.get("$ref").is_some() || schema.get("oneOf").is_some() {
            let mut other = schema.clone();
            other.as_object_mut().unwrap().remove("properties");
            let variants = child(&other);
            // Branches can constrain existing optional fields. Retain the
            // original witness (e.g. a valid PathRef) for the selected key
            // and omit competing selectors to satisfy exactly one branch.
            let selectors: BTreeSet<_> = other["oneOf"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|case| case["required"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .filter(|key| props.contains_key(*key))
                .collect();
            let selectors = &selectors;
            return docs
                .into_iter()
                .flat_map(|doc| {
                    variants.iter().map(move |variant| {
                        let mut merged = doc.clone();
                        let map = merged.as_object_mut().unwrap();
                        for &selector in selectors {
                            if variant.get(selector).is_none() {
                                map.remove(selector);
                            }
                        }
                        for (name, value) in variant.as_object().unwrap() {
                            if !selectors.contains(name.as_str()) {
                                map.insert(name.clone(), value.clone());
                            }
                        }
                        merged
                    })
                })
                .collect();
        }
        return docs;
    }
    if let Some(reference) = schema["$ref"].as_str() {
        return child(root.pointer(reference.strip_prefix('#').unwrap()).unwrap());
    }
    if let Some(value) = schema.get("const") {
        return vec![value.clone()];
    }
    if let Some(values) = schema["enum"].as_array() {
        return vec![values.iter().find(|v| !v.is_null()).unwrap().clone()];
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(choices) = schema[key].as_array() {
            if choices.iter().all(|v| v["type"] == "string") {
                return child(&choices[0]);
            }
            return choices
                .iter()
                .filter(|v| v["type"] != "null")
                .flat_map(child)
                .collect();
        }
    }
    if let Some(item) = schema.get("items") {
        // Every variant in a separate row. Inventory should count each
        // field once for this document, including fields only in later rows.
        return vec![Value::Array(child(item))];
    }
    let ty = &schema["type"];
    let ty = ty
        .as_str()
        .or_else(|| ty.as_array()?.iter().find_map(Value::as_str));
    let value = match ty {
        Some("integer" | "number") => json!(schema["minimum"].as_i64().unwrap_or(0)),
        Some("boolean") => json!(false),
        Some("object") => json!({"sample":child(&schema["additionalProperties"]).remove(0)}),
        Some("string") | None => string_sample(schema),
        _ => panic!("unsupported schema {schema}"),
    };
    vec![value]
}

fn record_path(root: &RootSpec) -> PathBuf {
    let prefix = root.paths[0].prefix();
    let name = if prefix.ends_with('/') { "sample" } else { "" };
    let ext = if root.slug == "bdr" { "md" } else { "yaml" };
    let path = format!("{prefix}{name}.{ext}");
    assert_eq!(root_for_path(&path).unwrap().slug, root.slug);
    PathBuf::from(path)
}

#[test]
fn every_canonical_field_has_schema_valid_inventory_evidence() {
    let schemas_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let canonical = load_canonical_schemas(&schemas_dir).unwrap();
    // Generate from the checked-in contracts, independently of Rust types.
    let schemas = canonical
        .keys()
        .map(|slug| {
            let file = schemas_dir.join(format!("{slug}.schema.json"));
            let schema: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            (slug.clone(), schema)
        })
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(canonical.len(), 198);
    assert_eq!(canonical.values().map(BTreeSet::len).sum::<usize>(), 4826);
    let mut batches: Vec<Vec<(PathBuf, Value)>> = vec![];
    for root in published_roots() {
        let schema = &schemas[root.slug];
        let path = record_path(root);
        for (index, mut doc) in witnesses(schema, schema, 0).into_iter().enumerate() {
            if doc.get("id").is_some() {
                doc["id"] = json!(format!("probe/{}", root.slug));
            }
            if batches.len() <= index {
                batches.push(Vec::new());
            }
            batches[index].push((path.clone(), doc));
        }
    }
    let mut observed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut count = 0;
    for batch in batches {
        count += batch.len();
        let (errors, _) = layer2_schema_validation(&batch, &schemas, Path::new(""));
        assert!(errors.is_empty(), "{errors:#?}");
        // Snapshot validates against the independently generated embedded
        // schemas. Keep batches separate for singleton records with variants.
        let dir = tempfile::tempdir().unwrap();
        for (relative, doc) in &batch {
            let file = dir.path().join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            let text = if file.extension().unwrap() == "md" {
                format!("---\n{doc}\n---\n")
            } else {
                doc.to_string()
            };
            fs::write(file, text).unwrap();
        }
        let manifest = dir.path().join("manifest.yaml");
        let add_manifest = !manifest.exists();
        if add_manifest {
            let schema = &schemas["manifest"];
            fs::write(manifest, witnesses(schema, schema, 0)[0].to_string()).unwrap();
        }
        let snapshot = Snapshot::load(dir.path()).unwrap();
        let inventory = snapshot.inventory();
        assert_eq!((inventory.invalid, inventory.unmapped), (0, 0));
        assert_eq!(inventory.records, batch.len() + usize::from(add_manifest));
        for (slug, usage) in &inventory.roots {
            for (field, &n) in &usage.fields {
                assert!(n <= 1, "{slug}.{field} counted more than once");
                if n == 1 {
                    observed
                        .entry(slug.clone())
                        .or_default()
                        .insert(field.clone());
                }
            }
        }
    }
    for (slug, paths) in &canonical {
        let seen = &observed[slug];
        let missing: Vec<_> = paths.difference(seen).collect();
        assert!(missing.is_empty(), "{slug} missing {missing:?}");
    }
    assert_eq!(observed, canonical);
    println!(
        "{} roots, {} validated documents, {} fields",
        canonical.len(),
        count,
        observed.values().map(BTreeSet::len).sum::<usize>()
    );
}
