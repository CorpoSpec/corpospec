//! Canonical field paths shared by coverage and company-specific rules.
use serde_json::Value;
use std::collections::BTreeSet;

pub fn schema_paths(schema: &Value) -> Result<BTreeSet<String>, &'static str> {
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
) -> Result<(), &'static str> {
    if *nodes == 0 || active.len() > 64 || prefix.len() > 4096 {
        return Err("schema exceeds traversal limits");
    }
    *nodes -= 1;
    let mut nested = false;
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix('#')
            .and_then(|p| root.pointer(p))
            .ok_or("unresolved local schema reference")?;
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
