//! Resolve decision references against declared IDs and extensionless filenames.
//! Never join a user-controlled reference to the filesystem.
use crate::refs::validate_path_ref_shape;
use chrono::NaiveDate;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Decision = (String, Value);

// Older decisions use single-segment IDs such as BDR-0001. They resolve
// only when explicitly declared. No guessing from a prefix or sequence.
fn local_name(name: &str) -> bool {
    if name.contains('/') {
        return !name.contains(':') && validate_path_ref_shape(name).is_ok();
    }
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn date(value: &Value) -> Option<NaiveDate> {
    let raw = value.as_str()?;
    let day = raw.parse::<NaiveDate>().ok()?;
    (raw.len() == 10 && !raw.starts_with("0000") && day.to_string() == raw).then_some(day)
}

fn names<'a>(
    records: &'a [Decision],
    root: &Path,
    yaml: &[(PathBuf, Value)],
    errors: &mut Vec<String>,
) -> BTreeMap<&'a str, Option<usize>> {
    let mut names = BTreeMap::new();
    for (i, (path, metadata)) in records.iter().enumerate() {
        let stem = path.strip_suffix(".md");
        let id = metadata["id"].as_str().filter(|s| local_name(s));
        if id.is_none() && metadata.get("id").is_some() {
            errors.push(format!(
                "Layer 5: {path} id must be a local PathRef or single decision identifier."
            ));
        }
        for key in [stem, id.filter(|_| id != stem)].into_iter().flatten() {
            if let Some(first) = names.insert(key, Some(i)) {
                if let Some(first) = first {
                    errors.push(format!("Layer 5: {path} and {} share a decision name. Remove the duplicate id or path shadow.",records[first].0));
                }
                names.insert(key, None);
            }
        }
    }
    for (file, value) in yaml {
        let path = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let stem = path.strip_suffix(".yaml");
        let id = value["id"].as_str();
        for name in [stem, id.filter(|_| id != stem)].into_iter().flatten() {
            if let Some(i) = names.get_mut(name).and_then(Option::take) {
                errors.push(format!("Layer 5: {path} and {} share an id or path. Give the YAML record and decision distinct names.",records[i].0));
            }
        }
    }
    names
}

pub(super) fn validate(
    records: &[Decision],
    root: &Path,
    yaml: &[(PathBuf, Value)],
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    if records.is_empty() {
        return;
    }
    let names = names(records, root, yaml, errors);
    let days: Vec<_> = records.iter().map(|(_, m)| date(&m["date"])).collect();
    let mut edges = vec![Vec::new(); records.len()];
    for (i, (file, metadata)) in records.iter().enumerate() {
        if days[i].is_none() && metadata.get("date").is_some() {
            errors.push(format!(
                "Layer 5: {file} date must be a calendar date in YYYY-MM-DD format."
            ));
        }
        for field in ["related", "supersedes"] {
            let Some(list) = metadata.get(field) else {
                continue;
            };
            let Some(list) = list.as_array() else {
                errors.push(format!(
                    "Layer 5: {file} {field} must be a list of decision references."
                ));
                continue;
            };
            let mut seen = BTreeSet::new();
            for (position, reference) in list.iter().enumerate() {
                let mut fail = |reason: &str| {
                    errors.push(format!("Layer 5: {file} {field}[{position}] {reason}"))
                };
                let raw = reference.as_str().unwrap_or_default();
                if raw.contains(':') && validate_path_ref_shape(raw).is_ok() {
                    // A connected repository has a separate decision history.
                    continue;
                }
                if !local_name(raw) {
                    fail("must be a decision ID or a valid PathRef.");
                    continue;
                }
                // Append-only histories can cite a background decision
                // whose filename later changed. Never infer identity from
                // a number. The strict link audit reports the broken edge.
                if field == "related" && !names.contains_key(raw) {
                    warnings.push(format!(
                        "Layer 5: {file} related[{position}] is unresolved. Review the historical citation with report links --check."
                    ));
                    continue;
                }
                let Some(&Some(target)) = names.get(raw) else {
                    fail(
                        "is unresolved or ambiguous. Use a unique decision ID or its path without .md.",
                    );
                    continue;
                };
                if i == target {
                    fail("links the decision to itself.");
                } else if !seen.insert(target) {
                    fail("is a duplicate link to the same decision.");
                } else if field == "supersedes" {
                    // A related link has no ordering constraint. A predecessor
                    // can be from the same day, provided there is no cycle.
                    if days[i]
                        .zip(days[target])
                        .is_some_and(|(current, prior)| prior > current)
                    {
                        fail(&format!(
                            "cannot supersede a later decision ({}).",
                            records[target].0
                        ));
                    }
                    edges[i].push((position, target));
                }
            }
        }
    }
    cycles(records, &edges, errors);
}

/// Iterative depth-first search reports the edge closing each cycle, even
/// when a long history contains several revisions on the same day.
fn cycles(records: &[Decision], edges: &[Vec<(usize, usize)>], errors: &mut Vec<String>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Visit {
        New,
        Active,
        Done,
    }
    let mut state = vec![Visit::New; records.len()];
    for start in 0..records.len() {
        if state[start] != Visit::New {
            continue;
        }
        state[start] = Visit::Active;
        let mut stack = vec![(start, edges[start].iter())];
        while let Some((from, remaining)) = stack.last_mut() {
            let Some(&(position, to)) = remaining.next() else {
                state[*from] = Visit::Done;
                stack.pop();
                continue;
            };
            match state[to] {
                Visit::New => {
                    state[to] = Visit::Active;
                    stack.push((to, edges[to].iter()));
                }
                Visit::Active => errors.push(format!(
                    "Layer 5: {} supersedes[{position}] closes a supersession cycle through {}.",
                    records[*from].0, records[to].0
                )),
                Visit::Done => {}
            }
        }
    }
}
