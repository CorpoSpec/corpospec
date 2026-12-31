//! Count typed relationships between business records without disclosing
//! paths, identifiers, dynamic field names, evidence locators or values.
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
    pub target: Slug,
    pub records: usize,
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
        .filter(|root| business(root.slug))
        .map(|root| root.slug)
        .ok_or_else(|| {
            anyhow::anyhow!("Choose a registered business record type. See corpospec schema list.")
        })
}

pub(super) fn parse(rules: &[String]) -> Result<BTreeSet<(Slug, Slug)>> {
    ensure!(
        rules.len() <= 128,
        "Use at most 128 direct link requirements."
    );
    let mut parsed = BTreeSet::new();
    for rule in rules {
        let (source, target) = rule.split_once('=').ok_or_else(|| {
            anyhow::anyhow!("Use --require-link SOURCE=TARGET with two schema names.")
        })?;
        ensure!(
            parsed.insert((registered(source)?, registered(target)?)),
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
    pub(super) fn read(snap: &Snapshot, rules: BTreeSet<(Slug, Slug)>) -> Result<Self> {
        Self::from_report(&links::Report::all(snap)?, rules)
    }

    fn from_report(report: &links::Report, rules: BTreeSet<(Slug, Slug)>) -> Result<Self> {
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
        let requirements = rules
            .into_iter()
            .map(|(source, target)| {
                let records = types.get(source).map_or(0, |t| t.records);
                let qualifying = counts.get(&(source, target)).map_or(0, |c| c.sources.len());
                Requirement {
                    source,
                    target,
                    records,
                    qualifying,
                    passed: records > 0 && records == qualifying,
                }
            })
            .collect();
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
