//! Count typed relationships between business records without disclosing
//! paths, identifiers, dynamic field names, evidence locators or values.
use super::selection::{Condition, Selection};
use crate::{inventory::Snapshot, links};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Slug = &'static str;

fn business(slug: &str) -> bool {
    !matches!(slug, "manifest" | "company-model")
}

#[derive(Debug, Serialize)]
pub struct Connections {
    pub all: Summary,
    pub without_entity: Summary,
    pub without_directory: Summary,
    /// Broken typed references anywhere in the checkout, including background citations.
    pub broken: usize,
    pub types: BTreeMap<Slug, RecordType>,
    pub pairs: Vec<Pair>,
    pub requirements: Vec<Requirement>,
}

#[derive(Debug, Serialize, Default)]
pub struct Summary {
    pub records: usize,
    pub types: usize,
    pub pairs: usize,
    pub type_pairs: usize,
    pub fields: usize,
    pub components: usize,
    pub largest: usize,
    pub isolated: usize,
}

#[derive(Debug, Serialize, Default)]
pub struct RecordType {
    pub pillar: Slug,
    pub records: usize,
    pub isolated: usize,
    /// Omitted for the directory records removed in this projection.
    pub isolated_without_entity: Option<usize>,
    pub isolated_without_directory: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct Pair {
    pub source: Slug,
    pub target: Slug,
    pub sources: usize,
    pub targets: usize,
    pub pairs: usize,
    pub fields: usize,
}

#[derive(Debug, Serialize)]
pub struct Requirement {
    pub source: Slug,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub target: Slug,
    pub records: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection: Option<Selection>,
    pub qualifying: usize,
    pub passed: bool,
}

#[derive(Default)]
struct Counts {
    sources: BTreeSet<usize>,
    targets: BTreeSet<usize>,
    pairs: usize,
    fields: usize,
}

fn registered(s: &str) -> Result<Slug> {
    corpospec_types::root_by_slug(s)
        .filter(|root| root.is_published() && business(root.slug))
        .map(|root| root.slug)
        .ok_or_else(|| {
            anyhow::anyhow!("Choose a registered business record type. See corpospec schema list.")
        })
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Rule {
    source: Slug,
    field: Option<String>,
    target: Slug,
    condition: Option<Condition>,
}

type Rules = BTreeSet<Rule>;

struct Fields<'a> {
    resolved: BTreeMap<(&'a str, &'a str), Slug>,
    remaining: usize,
}

impl Fields<'_> {
    // Check the exact indexed leaf against the typed resolver, without
    // flattening away a missing value or sampling the first list element.
    fn covered(
        &mut self,
        source: &str,
        target: Slug,
        record: &serde_json::Value,
        field: &str,
        prefix: &mut String,
    ) -> Result<bool> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or_else(|| anyhow::anyhow!("Too many field checks."))?;
        let len = prefix.len();
        if let Some(items) = record.as_array() {
            if items.is_empty() {
                return Ok(false);
            }
            for (i, item) in items.iter().enumerate() {
                use std::fmt::Write as _;
                write!(prefix, "[{i}]")?;
                let ok = self.covered(source, target, item, field, prefix)?;
                prefix.truncate(len);
                if !ok {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if field.is_empty() {
            return Ok(record.is_string()
                && self.resolved.get(&(source, prefix.as_str())) == Some(&target));
        }
        let (key, rest) = field.split_once('.').unwrap_or((field, ""));
        let Some(next) = record.get(key) else {
            return Ok(false);
        };
        if len > 0 {
            prefix.push('.')
        }
        prefix.push_str(key);
        let ok = self.covered(source, target, next, rest, prefix)?;
        prefix.truncate(len);
        Ok(ok)
    }
}

pub(super) fn parse(snap: &Snapshot, rules: &[String]) -> Result<Rules> {
    ensure!(
        rules.len() <= 128,
        "Use at most 128 direct link requirements."
    );
    let mut parsed = BTreeSet::new();
    let schemas = std::cell::OnceCell::new();
    for rule in rules {
        let (left, target) = rule.rsplit_once('=').ok_or_else(|| {
            anyhow::anyhow!("Use --require-link SOURCE=TARGET with two schema names.")
        })?;
        let source = registered(left.split(['[', '.']).next().unwrap_or_default())?;
        let mut suffix = &left[source.len()..];
        let condition = if let Some(tail) = suffix.strip_prefix('[') {
            let (selector, rest) = tail.split_once(']').ok_or_else(|| {
                anyhow::anyhow!("Close the source condition with a right bracket.")
            })?;
            suffix = rest;
            let schema = schemas
                .get_or_init(corpospec_validate::schemas::all_schemas)
                .get(source)
                .ok_or_else(|| anyhow::anyhow!("Missing source schema."))?;
            Some(Condition::parse(schema, selector)?)
        } else {
            None
        };
        let field = if suffix.is_empty() {
            None
        } else {
            let field = suffix.strip_prefix('.').unwrap_or_default();
            ensure!(
                snap.inventory().roots[source].fields.contains_key(field)
                    && field.split('.').all(|part| !part.is_empty()
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))),
                "Use a canonical field path from report fields, without list indexes."
            );
            Some(field.to_owned())
        };
        ensure!(
            parsed.insert(Rule {
                source,
                field,
                target: registered(target)?,
                condition
            }),
            "Specify a link requirement only once."
        );
    }
    Ok(parsed)
}

struct Graph<'a> {
    records: &'a [links::Record],
    // Each ordered file pair has been grouped by the reference walker.
    edges: Vec<(usize, usize, usize)>,
}

fn directory(slug: &str) -> bool {
    matches!(slug, "entity" | "person" | "role")
}

impl Graph<'_> {
    /// Measure weak components after removing vertices and all incident
    /// edges. Use iterative traversal so a long chain has bounded stack use.
    fn summary(&self, keep: impl Fn(&str) -> bool) -> (Summary, BTreeMap<Slug, usize>) {
        let mut result = Summary::default();
        let mut isolates = BTreeMap::new();
        let mut seen: Vec<_> = self
            .records
            .iter()
            .map(|r| !business(r.schema) || !keep(r.schema))
            .collect();
        let mut neighbours = vec![Vec::<usize>::new(); seen.len()];
        let mut pairs = BTreeSet::new();
        let mut types = BTreeSet::new();
        for &(from, to, n) in &self.edges {
            if seen[from] || seen[to] {
                continue;
            }
            neighbours[from].push(to);
            neighbours[to].push(from);
            pairs.insert((self.records[from].schema, self.records[to].schema));
            result.fields += n;
            result.pairs += 1;
        }
        let mut pending = Vec::new();
        for node in 0..seen.len() {
            if seen[node] {
                continue;
            }
            result.components += 1;
            seen[node] = true;
            pending.push(node);
            let mut size = 0;
            while let Some(i) = pending.pop() {
                let schema = self.records[i].schema;
                types.insert(schema);
                size += 1;
                if neighbours[i].is_empty() {
                    result.isolated += 1;
                    *isolates.entry(schema).or_default() += 1;
                }
                for &j in &neighbours[i] {
                    if !seen[j] {
                        seen[j] = true;
                        pending.push(j);
                    }
                }
            }
            result.largest = result.largest.max(size);
            result.records += size;
        }
        result.type_pairs = pairs.len();
        result.types = types.len();
        (result, isolates)
    }
}

impl Connections {
    pub(super) fn read(snap: &Snapshot, rules: Rules) -> Result<Self> {
        let report = &links::Report::all(snap)?;
        let mut fields = Fields {
            resolved: BTreeMap::new(),
            remaining: 2_000_000,
        };
        let check_fields = rules.iter().any(|r| r.field.is_some());
        let mut index = BTreeMap::new();
        let mut types: BTreeMap<Slug, RecordType> = BTreeMap::new();
        let mut graph = Graph {
            records: &report.records,
            edges: Vec::new(),
        };
        for (i, r) in report.records.iter().enumerate() {
            if !business(r.schema) {
                continue;
            }
            index.insert(r.path.as_str(), i);
            let row = types.entry(r.schema).or_default();
            row.pillar = corpospec_types::root_by_slug(r.schema)
                .ok_or_else(|| anyhow::anyhow!("Unknown schema in reference graph."))?
                .pillar
                .directory();
            row.records += 1;
        }
        let mut counts = BTreeMap::<(Slug, Slug), Counts>::new();
        for link in &report.links {
            let (Some(&i), Some(&j)) = (
                index.get(link.source.as_str()),
                index.get(link.target.as_str()),
            ) else {
                continue;
            };
            if i == j {
                continue;
            }
            let row = counts
                .entry((graph.records[i].schema, graph.records[j].schema))
                .or_default();
            row.sources.insert(i);
            row.targets.insert(j);
            row.pairs += 1;
            row.fields += link.fields.len();
            if check_fields {
                for field in &link.fields {
                    fields
                        .resolved
                        .insert((&link.source, field), graph.records[j].schema);
                }
            }
            graph.edges.push((i, j, link.fields.len()));
        }
        let (all, isolated) = graph.summary(|_| true);
        let (without_entity, non_entity) = graph.summary(|s| s != "entity");
        let (without_directory, remaining) = graph.summary(|s| !directory(s));
        for (slug, row) in &mut types {
            row.isolated = isolated.get(slug).copied().unwrap_or_default();
            row.isolated_without_entity =
                (*slug != "entity").then(|| non_entity.get(slug).copied().unwrap_or_default());
            row.isolated_without_directory =
                (!directory(slug)).then(|| remaining.get(slug).copied().unwrap_or_default());
        }
        let mut requirements = Vec::new();
        for Rule {
            source,
            field,
            target,
            condition,
        } in rules
        {
            let total = types.get(source).map_or(0, |t| t.records);
            let mut selection = condition.map(|c| c.selection(total));
            let (mut records, mut qualifying) = (0, 0);
            let mut buffer = String::new();
            let pair = counts.get(&(source, target));
            if selection.is_none() && field.is_none() {
                records = total;
                qualifying = pair.map_or(0, |c| c.sources.len());
            } else {
                let mut seen = 0;
                for (file, slug, value) in snap
                    .evidence_by_path()
                    .filter(|(_, slug, _)| *slug == source)
                {
                    let i = *index
                        .get(file)
                        .ok_or_else(|| anyhow::anyhow!("Missing source in reference graph."))?;
                    ensure!(
                        graph.records[i].schema == slug,
                        "Unexpected source in reference graph."
                    );
                    seen += 1;
                    if selection.as_mut().is_some_and(|s| !s.includes(value)) {
                        continue;
                    }
                    records += 1;
                    let connected = if let Some(path) = field.as_deref() {
                        fields.covered(file, target, value, path, &mut buffer)?
                    } else {
                        pair.is_some_and(|c| c.sources.contains(&i))
                    };
                    qualifying += usize::from(connected);
                }
                ensure!(
                    seen == total,
                    "Incomplete source population in reference graph."
                );
            }
            requirements.push(Requirement {
                source,
                field,
                target,
                records,
                selection,
                qualifying,
                passed: records > 0 && records == qualifying,
            });
        }
        let pairs = counts
            .into_iter()
            .map(|((source, target), c)| Pair {
                source,
                target,
                sources: c.sources.len(),
                targets: c.targets.len(),
                pairs: c.pairs,
                fields: c.fields,
            })
            .collect();
        Ok(Self {
            all,
            without_entity,
            without_directory,
            broken: report.broken,
            types,
            pairs,
            requirements,
        })
    }

    pub(super) fn met(&self) -> bool {
        self.broken == 0 && self.requirements.iter().all(|r| r.passed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn coverage_requires_resolved_leaves_across_all_lists() {
        let mut fields = Fields {
            resolved: BTreeMap::from([
                (("first", "legs[0].targets[0]"), "role"),
                (("first", "legs[0].targets[1]"), "role"),
                (("first", "legs[1].targets[0]"), "role"),
                (("other", "legs[1].targets[1]"), "role"),
                (("first", "legs[1].owner"), "role"),
                (("first", "legs[1].targets[1]"), "person"),
            ]),
            remaining: 500,
        };
        let mut scratch = String::new();
        for (second, expected) in [
            (json!({"targets":["c"]}), true),
            (json!({"targets":["c","d"]}), false),
            (json!({"owner":"c"}), false),
            (json!({"targets":[]}), false),
            (json!({"targets":[null]}), false),
            (json!({"targets":["c","d","e"]}), false),
        ] {
            let record = json!({"legs":[{"targets":["a","b"]},second]});
            assert_eq!(
                fields
                    .covered("first", "role", &record, "legs.targets", &mut scratch)
                    .unwrap(),
                expected
            );
            assert!(scratch.is_empty());
        }
        fields.remaining = 1;
        assert!(
            fields
                .covered(
                    "first",
                    "role",
                    &json!({"legs":[{"targets":["a"]}]}),
                    "legs.targets",
                    &mut scratch
                )
                .is_err()
        );
    }
}
