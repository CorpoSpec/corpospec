//! Enumerate declared references independently of filesystem resolution.
use crate::schemas::SCHEMA_REF_KEYWORD;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;

/// Visit each populated reference field in a decoded record, including the
/// `self` and `artefact` sentinels. The callback receives the indexed field
/// path, the raw string (possibly an ID alias), and the declared target slugs.
///
/// Supply the record's generated root schema. The visitor selects structural
/// variants, but does not validate the document or resolve any external URI.
/// Run schema validation separately before relying on the resulting graph.
pub fn visit_references(schema: &Value, value: &Value, mut visit: impl FnMut(&str, &str, &[&str])) {
    // Keep one iterator per depth, so neither the path nor the pending
    // schema is copied onto every sibling of a large array or map.
    let mut path = String::new();
    let root = Pending {
        step: Step::Root,
        data: value,
        nodes: vec![schema],
        targets: vec![],
    };
    type Children<'a> = Box<dyn Iterator<Item = Pending<'a>> + 'a>;
    let mut stack: Vec<(usize, Children<'_>)> = vec![(0, Box::new(std::iter::once(root)))];
    while let Some((prefix, children)) = stack.last_mut() {
        let Some(Pending {
            step,
            data,
            nodes,
            mut targets,
        }) = children.next()
        else {
            stack.pop();
            continue;
        };
        if data.is_null() {
            continue;
        }
        path.truncate(*prefix);
        step.append(&mut path);
        let nodes = expand(schema, nodes, Some(data));
        for node in &nodes {
            if let Some(declared) = node[SCHEMA_REF_KEYWORD].as_array() {
                for slug in declared.iter().filter_map(Value::as_str) {
                    if !targets.contains(&slug) {
                        targets.push(slug);
                    }
                }
            }
        }
        match data {
            Value::String(raw) if !targets.is_empty() => visit(&path, raw, &targets),
            Value::Array(values) => {
                let items: Vec<_> = nodes.iter().filter_map(|s| s.get("items")).collect();
                if items.is_empty() {
                    continue;
                }
                let children = values.iter().enumerate().map(move |(i, data)| Pending {
                    step: Step::Item(i),
                    data,
                    nodes: items.clone(),
                    targets: targets.clone(),
                });
                stack.push((path.len(), Box::new(children)));
            }
            Value::Object(map) => {
                let children = map.iter().filter_map(move |(key, data)| {
                    let mut children = Vec::new();
                    let mut inherited = Vec::new();
                    for node in &nodes {
                        if let Some(child) = node["properties"].get(key) {
                            children.push(child);
                        } else if node["additionalProperties"].is_object() {
                            children.push(&node["additionalProperties"]);
                            inherited.clone_from(&targets);
                        }
                    }
                    (!children.is_empty()).then_some(Pending {
                        step: Step::Key(key),
                        data,
                        nodes: children,
                        targets: inherited,
                    })
                });
                stack.push((path.len(), Box::new(children)));
            }
            _ => {}
        }
    }
}

struct Pending<'a> {
    step: Step<'a>,
    data: &'a Value,
    nodes: Vec<&'a Value>,
    targets: Vec<&'a str>,
}

enum Step<'a> {
    Root,
    Item(usize),
    Key(&'a str),
}

impl Step<'_> {
    fn append(self, path: &mut String) {
        match self {
            Self::Root => {}
            Self::Item(i) => write!(path, "[{i}]").unwrap(),
            Self::Key(k)
                if !k.is_empty()
                    && k.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) =>
            {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(k);
            }
            Self::Key(k) => write!(path, "[{}]", serde_json::to_string(k).unwrap()).unwrap(),
        }
    }
}

fn local<'a>(root: &'a Value, node: &Value) -> Option<&'a Value> {
    let pointer = node.get("$ref")?.as_str()?.strip_prefix('#')?;
    root.pointer(pointer)
}

// Follow each schema node just once at a given data location. This terminates
// even for cyclical definitions while allowing the same type at a deeper field.
fn expand<'a>(
    root: &'a Value,
    mut pending: Vec<&'a Value>,
    data: Option<&Value>,
) -> Vec<&'a Value> {
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while let Some(node) = pending.pop() {
        if !node.is_object() || !seen.insert(std::ptr::from_ref(node)) {
            continue;
        }
        result.push(node);
        pending.extend(local(root, node));
        if let Some(rules) = node["allOf"].as_array() {
            pending.extend(rules.iter().rev());
        }
        if let Some(rules) = node["anyOf"].as_array() {
            pending.extend(
                rules
                    .iter()
                    .rev()
                    .filter(|s| data.is_none_or(|value| matches(root, s, value))),
            );
        }
        if let Some(rules) = node["oneOf"].as_array() {
            let Some(data) = data else {
                pending.extend(rules.iter().rev());
                continue;
            };
            let mut active = rules.iter().filter(|s| matches(root, s, data));
            if let Some(only) = active.next()
                && active.next().is_none()
            {
                pending.push(only);
            }
        }
    }
    result
}

/// Remove properties declared only by inactive alternatives from a *copy*
/// used for counting evidence. Returns whether the copy changed. This does
/// not validate documents or sanitize general extensions. Retain the original
/// record for source inspection, content hashing and signed comparisons.
/// Pass the generated schema and a previously validated, depth-bounded value.
pub fn omit_inactive_fields(schema: &Value, copy: &mut Value) -> bool {
    fn walk<'a>(root: &'a Value, nodes: Vec<&'a Value>, v: &mut Value) -> bool {
        if nodes.is_empty() || !(v.is_object() || v.is_array()) {
            return false;
        }
        let active = expand(root, nodes, Some(v));
        let mut changed = false;
        if let Some(items) = v.as_array_mut() {
            let schemas: Vec<_> = active.iter().filter_map(|s| s.get("items")).collect();
            if !schemas.is_empty() {
                for item in items {
                    changed |= walk(root, schemas.clone(), item);
                }
            }
        } else if let Some(map) = v.as_object_mut() {
            let variants = active
                .iter()
                .any(|s| s.get("oneOf").is_some() || s.get("anyOf").is_some());
            let possible = if variants {
                expand(root, active.clone(), None)
            } else {
                Vec::new()
            };
            map.retain(|key, value| {
                let children: Vec<_> = active
                    .iter()
                    .filter_map(|s| s["properties"].get(key))
                    .collect();
                if children.is_empty()
                    && possible.iter().any(|s| s["properties"].get(key).is_some())
                {
                    changed = true;
                    return false;
                }
                changed |= walk(root, children, value);
                true
            });
        }
        changed
    }
    walk(schema, vec![schema], copy)
}

// Generated unions use a scalar type, a required field, or a const/enum tag.
// Extra fields allowed by a different branch must not become references.
fn matches(root: &Value, schema: &Value, value: &Value) -> bool {
    let mut pending = vec![(schema, value)];
    let mut seen = HashSet::new();
    while let Some((node, data)) = pending.pop() {
        if !seen.insert((std::ptr::from_ref(node), std::ptr::from_ref(data))) {
            continue;
        }
        if node == false
            || node.get("const").is_some_and(|c| c != data)
            || node["enum"]
                .as_array()
                .is_some_and(|allowed| !allowed.contains(data))
        {
            return false;
        }
        let fits = |t: &Value| match t.as_str() {
            Some("string") => data.is_string(),
            Some("null") => data.is_null(),
            Some("array") => data.is_array(),
            Some("object") => data.is_object(),
            Some("boolean") => data.is_boolean(),
            Some("number") => data.is_number(),
            Some("integer") => data.as_f64().is_some_and(|n| n.fract() == 0.),
            _ => false,
        };
        if let Some(ty) = node.get("type")
            && !ty
                .as_array()
                .map_or_else(|| fits(ty), |types| types.iter().any(fits))
        {
            return false;
        }
        if let Some(target) = local(root, node) {
            pending.push((target, data));
        }
        if let Some(rules) = node["allOf"].as_array() {
            pending.extend(rules.iter().map(|s| (s, data)));
        }
        if let Some(map) = data.as_object() {
            if node["required"].as_array().is_some_and(|keys| {
                keys.iter()
                    .filter_map(Value::as_str)
                    .any(|k| !map.contains_key(k))
            }) {
                return false;
            }
            for (key, child) in map {
                if let Some(prop) = node["properties"].get(key) {
                    pending.push((prop, child));
                } else if node["additionalProperties"] == false {
                    return false;
                }
            }
        }
    }
    true
}
