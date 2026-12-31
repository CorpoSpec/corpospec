//! Inspect the whole published vocabulary without serializing company values.
//! Record counts indicate use, not completeness. Optional fields need not exist.
use anyhow::{Context, Result, ensure};
use corpospec_types::{published_roots, root_for_path};
use corpospec_validate::{
    layers::schema_validation::invalid_records, schemas::all_schemas, yaml::Budget,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::coverage::extract_schema_paths;

#[derive(Debug, Serialize)]
pub struct Inventory {
    pub directories: usize,
    pub usage: FieldCounts,
    pub records: usize,
    pub unmapped: usize,
    pub invalid: usize,
    pub roots: BTreeMap<String, Usage>,
}

/// Distinct registered types and canonical paths represented in the input.
#[derive(Debug, Serialize)]
pub struct FieldCounts {
    pub schemas: usize,
    pub schemas_used: usize,
    pub fields: usize,
    pub fields_used: usize,
}

impl FieldCounts {
    fn count(roots: &BTreeMap<String, Usage>) -> Self {
        Self {
            schemas: roots.len(),
            schemas_used: roots.values().filter(|u| u.records > 0).count(),
            fields: roots.values().map(|u| u.fields.len()).sum(),
            fields_used: roots.values().map(Usage::observed).sum(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Usage {
    pub pillar: &'static str,
    pub summary: &'static str,
    pub paths: Vec<&'static str>,
    pub records: usize,
    pub invalid: usize,
    /// Number of documents with a nonempty value, counted once per field path.
    pub fields: BTreeMap<String, usize>,
    pub extensions: usize,
}

impl Usage {
    pub fn observed(&self) -> usize {
        self.fields.values().filter(|n| **n > 0).count()
    }
}

/// A single read of a stable company checkout. Private record data stays in memory.
pub struct Snapshot {
    sources: Vec<Source>,
    /// Unmapped records are boundaries for local tracing. Discard their payloads.
    pub(crate) local_records: BTreeMap<String, Option<String>>,
    paths: Vec<(String, &'static str, usize)>,
    pub(crate) inventory: Inventory,
    pub(crate) documents: BTreeMap<&'static str, Vec<Value>>,
    // Usually empty. Only store separate copies for types where open
    // alternatives actually admitted fields from another branch.
    active: BTreeMap<&'static str, Vec<Value>>,
    pub(crate) ids: BTreeMap<&'static str, BTreeSet<String>>,
}

/// Explicit local audit output. Dynamic field names and filenames can
/// identify real parties. Never include these in the offline explorer.
#[derive(Serialize)]
pub struct Source {
    pub file: String,
    pub schema: Option<&'static str>,
    pub status: &'static str,
    pub fields: BTreeSet<String>,
}

fn index_fields(
    value: &Value,
    path: &str,
    fields: &mut BTreeSet<String>,
    budget: &mut usize,
) -> Result<()> {
    match value {
        Value::Array(values) if !values.is_empty() => {
            for child in values {
                index_fields(child, path, fields, budget)?;
            }
        }
        Value::Object(map) if !map.is_empty() => {
            for (key, child) in map {
                let key = key.replace('~', "~0").replace('/', "~1");
                let field = format!("{path}/{key}");
                ensure!(field.len() <= 4096, "Source field path exceeds 4096 bytes.");
                index_fields(child, &field, fields, budget)?;
            }
        }
        _ => {
            *budget = budget
                .checked_sub(path.len() + 64)
                .context("Field index exceeds 64 MiB.")?;
            fields.insert(path.to_owned());
        }
    }
    Ok(())
}

const MAX_DOCUMENT: u64 = 4 * 1024 * 1024;

// Account for lookalike files before the inventory discards local bodies.
// A .yml file can be a genuine extension, but must never hide an extra
// record under a registered collection or singleton.
fn check_registered_path(path: &str) -> Result<()> {
    let lower = path.to_ascii_lowercase();
    let message = "Use canonical paths and extensions for registered records.";
    if lower.starts_with("governance/decisions/") {
        ensure!(
            path.starts_with("governance/decisions/") && path.ends_with(".md"),
            message
        );
    } else if !lower.ends_with(".md") {
        ensure!(path.ends_with(".yaml") || path.ends_with(".yml"), message);
        let canonical = lower
            .strip_suffix(".yml")
            .map(|stem| format!("{stem}.yaml"));
        if let Some(expected) =
            corpospec_types::root_for_path(canonical.as_deref().unwrap_or(&lower))
        {
            ensure!(
                path.ends_with(".yaml")
                    && corpospec_types::root_for_path(path)
                        .is_some_and(|r| r.slug == expected.slug),
                message
            );
        }
    }
    Ok(())
}

pub(crate) fn discover(root: &Path, depth: usize, files: &mut Vec<PathBuf>) -> Result<()> {
    ensure!(depth <= 48, "Company directory nesting exceeds 48 levels.");
    for entry in fs::read_dir(root).context("Cannot read the company directory.")? {
        let entry = entry?;
        let path = entry.path();
        if depth == 0 && (entry.file_name() == "schemas" || entry.file_name() == ".git") {
            continue;
        }
        ensure!(
            !entry.file_name().to_string_lossy().contains('\\'),
            "Use a regular path component for each record."
        );
        let kind = entry.file_type()?;
        ensure!(
            !kind.is_symlink(),
            "Use a stable checkout without symbolic links in the company directory."
        );
        if kind.is_dir() {
            discover(&path, depth + 1, files)?;
        } else if path
            .extension()
            .and_then(|v| v.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("yaml")
                    || ext.eq_ignore_ascii_case("yml")
                    || ext.eq_ignore_ascii_case("md")
            })
        {
            ensure!(
                kind.is_file() && files.len() < 50_000,
                "Expected at most 50,000 regular source files."
            );
            files.push(path);
        }
    }
    Ok(())
}

fn frontmatter(text: &str) -> Option<&str> {
    let source = text.trim_start();
    let mut lines = source.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut offset = first.len();
    for line in lines {
        if line.trim_end() == "---" {
            return Some(&source[first.len()..offset]);
        }
        offset += line.len();
    }
    None
}

pub(crate) fn populated(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => a.iter().any(populated),
        Value::Object(o) => o.values().any(populated),
        Value::Number(_) | Value::Bool(_) => true,
    }
}

// Return true when a predicate is met for at least one entry, or for every
// entry of every traversed list. Never treat an empty list as evidence.
pub(crate) fn matches_path<F: Fn(&Value) -> bool>(
    value: &Value,
    path: &str,
    every: bool,
    predicate: &F,
) -> bool {
    if let Some(items) = value.as_array() {
        let mut results = items
            .iter()
            .map(|item| matches_path(item, path, every, predicate));
        return if every {
            !items.is_empty() && results.all(|r| r)
        } else {
            results.any(|r| r)
        };
    }
    if path.is_empty() {
        return predicate(value);
    }
    let (key, rest) = path.split_once('.').unwrap_or((path, ""));
    value
        .get(key)
        .is_some_and(|v| matches_path(v, rest, every, predicate))
}

impl Snapshot {
    /// Relative registered paths and their validated values from a single scan.
    pub fn records(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.paths
            .iter()
            .map(|(path, slug, i)| (path.as_str(), &self.documents[slug][*i]))
    }

    /// Same document order and active schema branches as field coverage.
    pub(crate) fn evidence_by_path(&self) -> impl Iterator<Item = (&str, &'static str, &Value)> {
        self.paths
            .iter()
            .map(|(path, slug, i)| (path.as_str(), *slug, &self.evidence(slug)[*i]))
    }

    pub(crate) fn evidence(&self, slug: &str) -> &[Value] {
        self.active
            .get(slug)
            .or_else(|| self.documents.get(slug))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    // Both a file stem and a declared ID can name a metric, its owner or
    // its evidence. Include local names in collision checks even though
    // only registered records can supply coverage.
    pub(crate) fn metric_aliases(&self) -> Result<BTreeMap<&str, &str>> {
        let mut names = BTreeSet::new();
        let mut metrics = BTreeMap::new();
        let ambiguous =
            "Ambiguous record ID or filename in metric coverage. Run corpospec validate.";
        for (path, slug, i) in &self.paths {
            let stem = path
                .rsplit_once('.')
                .context("Missing record extension.")?
                .0;
            let id = self.documents[slug][*i]["id"].as_str();
            for key in [Some(stem), id.filter(|&s| s != stem)]
                .into_iter()
                .flatten()
            {
                ensure!(names.insert(key), ambiguous);
                if *slug == "metric"
                    && let Some(id) = id
                {
                    metrics.insert(key, id);
                }
            }
        }
        for (path, id) in &self.local_records {
            let stem = path
                .rsplit_once('.')
                .context("Missing record extension.")?
                .0;
            ensure!(
                !names.contains(stem) && id.as_deref().is_none_or(|key| !names.contains(key)),
                ambiguous
            );
        }
        Ok(metrics)
    }

    /// Normalize metric references on a review copy. An unknown reference
    /// stays intact so the consistency check can still identify it.
    pub fn resolve_okr_metrics(&self, okrs: &mut [corpospec_types::governance::Okr]) -> Result<()> {
        if okrs.is_empty() {
            return Ok(());
        }
        let aliases = self.metric_aliases()?;
        // A short filename may be repeated across many objectives.
        let mut budget = 64_usize * 1024 * 1024;
        for metric in okrs
            .iter_mut()
            .flat_map(|okr| &mut okr.objectives)
            .flat_map(|objective| &mut objective.key_results)
            .filter_map(|kr| kr.metric.as_mut())
        {
            if let Some(&id) = aliases.get(metric.0.as_str())
                && metric.0 != id
            {
                budget = budget
                    .checked_sub(id.len())
                    .context("Metric aliases exceed 64 MiB.")?;
                metric.0 = id.to_owned();
            }
        }
        Ok(())
    }

    /// A correction replaces the value for its original day. Its contents
    /// only support coverage from the day of the correction. Two batches may
    /// be corrected together but must still have distinct closing dates.
    pub fn consistency_coverage(
        &self,
        rows: &[crate::loader::Reading],
        missing: &[(String, String)],
    ) -> Result<Vec<(String, String)>> {
        let mut coverage = Vec::new();
        let aliases = self.metric_aliases()?;
        if !rows.is_empty() || !missing.is_empty() {
            let mut seen = BTreeSet::new();
            for (metric, closing) in missing {
                let key = aliases.get(metric.as_str()).copied().unwrap_or(metric);
                ensure!(
                    seen.insert((key, closing)),
                    "Duplicate metric observation on the same closing date."
                );
            }
            let mut earliest = BTreeMap::new();
            for row in rows {
                let key = aliases
                    .get(row.metric.as_str())
                    .copied()
                    .unwrap_or(&row.metric);
                ensure!(
                    seen.insert((key, &row.as_of)),
                    "Duplicate metric observation on the same closing date."
                );
                let day = row.restated_on.as_ref().unwrap_or(&row.as_of);
                let first = earliest.entry(key).or_insert(day);
                *first = (*first).min(day);
            }
            coverage.extend(
                earliest
                    .into_iter()
                    .map(|(key, day)| (key.to_owned(), day.clone())),
            );
        }
        self.append_metric_coverage(&mut coverage)?;
        Ok(coverage)
    }

    // Validate linked units and calculation evidence on the same checkout
    // used for rendering. Snapshot-only companies need the same checks.
    pub(crate) fn checked_observation_dates(&self) -> Result<BTreeMap<&str, &str>> {
        // records() omits malformed documents. Check every source of linked
        // measurements before handing its valid subset to the domain checks.
        ensure!(
            [
                "metric",
                "metric-snapshot",
                "metric-observation",
                "publication",
                "impact-observation",
            ]
            .iter()
            .all(|slug| self.inventory.roots[*slug].invalid == 0),
            "Invalid metric evidence. Run corpospec validate."
        );
        corpospec_validate::layers::metric_observation_coverage(self.records())
            .map_err(anyhow::Error::msg)
    }

    /// Resolve legacy aliases and augment coverage with the earliest recorded date per metric.
    /// Measurements from distinct scopes can coexist on the same day.
    /// Preserve all legacy rows so duplicate snapshot detection still runs.
    pub fn append_metric_coverage(&self, snapshots: &mut Vec<(String, String)>) -> Result<()> {
        let mut earliest = self.checked_observation_dates()?;
        if earliest.is_empty() && snapshots.is_empty() {
            return Ok(());
        }
        let aliases = self.metric_aliases()?;
        // A short filename can refer to a long ID across many snapshot dates.
        let mut remaining = 64_usize * 1024 * 1024;
        for (metric, date) in snapshots.iter_mut() {
            if let Some(&id) = aliases.get(metric.as_str())
                && metric != id
            {
                remaining = remaining
                    .checked_sub(id.len())
                    .context("Metric aliases exceed 64 MiB.")?;
                *metric = id.to_owned();
            }
            if earliest
                .get(metric.as_str())
                .is_some_and(|first| date.as_str() <= *first)
            {
                earliest.remove(metric.as_str());
            }
        }
        snapshots.extend(
            earliest
                .into_iter()
                .map(|(id, day)| (id.to_owned(), day.to_owned())),
        );
        Ok(())
    }

    /// Check syntax and the embedded schema of every mapped record, including
    /// decision front matter. Run the seven-layer validator separately for
    /// cross-references, domain consistency and editorial guidance.
    pub fn load(dir: &Path) -> Result<Self> {
        Self::scan(dir, false, |_| Ok(()))
    }

    /// Index every supplied field, including unmapped files, empty fields,
    /// extension names and invalid records. Arrays collapse across all rows.
    pub fn sources(dir: &Path) -> Result<Vec<Source>> {
        Ok(Self::scan(dir, true, |_| Ok(()))?.sources)
    }

    /// Check all YAML-like filenames, including case variants, in the same
    /// traversal as the snapshot. The normal inventory keeps local files local.
    pub(crate) fn load_guarded(dir: &Path, guard: impl Fn(&str) -> Result<()>) -> Result<Self> {
        Self::scan(dir, false, |path| {
            if path
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("md"))
            {
                Ok(())
            } else {
                guard(path)
            }
        })
    }

    /// Reject near-miss filenames when the review depends on an exhaustive
    /// population of registered sources, including decision Markdown.
    pub(crate) fn load_registered(dir: &Path) -> Result<Self> {
        Self::scan(dir, false, check_registered_path)
    }

    fn scan(dir: &Path, local: bool, guard: impl Fn(&str) -> Result<()>) -> Result<Self> {
        let dir: PathBuf = dir.components().collect();
        ensure!(
            dir.symlink_metadata().is_ok_and(|m| m.is_dir()),
            "Supply a company directory with a manifest.yaml file."
        );
        let mut files = Vec::new();
        discover(&dir, 0, &mut files)?;
        files.sort();
        let mut budget = Budget::with_limit(128 * 1024 * 1024);
        let mut parsed = Vec::new();
        let mut unmapped = 0;
        let mut total = 0;
        let mut sources = Vec::new();
        let mut local_records = BTreeMap::new();
        let mut index_budget = 64 * 1024 * 1024;
        let mut seen = BTreeSet::new();
        for path in files {
            let relative = path
                .strip_prefix(&dir)?
                .to_str()
                .context("Expected UTF-8 company paths.")?
                .replace('\\', "/");
            guard(&relative)?;
            let markdown = relative.ends_with(".md");
            if !markdown && !relative.ends_with(".yaml") && !relative.ends_with(".yml") {
                continue;
            }
            if markdown && !relative.starts_with("governance/decisions/") {
                continue;
            }
            let mapped = root_for_path(&relative)
                .filter(|r| !relative.ends_with(".yml") && markdown == (r.slug == "bdr"));
            let mut source = String::new();
            let bytes = File::open(&path)?
                .take(MAX_DOCUMENT + 1)
                .read_to_string(&mut source)?;
            total += bytes;
            ensure!(
                bytes <= MAX_DOCUMENT as usize && total <= 64 * 1024 * 1024,
                "Limit each record to 4 MiB and the company to 64 MiB."
            );
            let data = if markdown {
                frontmatter(&source).context("Expected a decision with YAML front matter.")?
            } else {
                &source
            };
            let doc = budget.parse(data.as_bytes()).with_context(|| {
                format!(
                    "Cannot decode a {} record.",
                    mapped.map_or("local", |r| r.slug)
                )
            })?;
            if let Some(id) = doc.get("id").and_then(Value::as_str) {
                ensure!(
                    seen.insert(id.to_owned()),
                    "Duplicate document ID. Run corpospec validate --layer 3."
                );
            }
            if local {
                let mut fields = BTreeSet::new();
                index_fields(&doc, "", &mut fields, &mut index_budget)?;
                sources.push(Source {
                    file: relative.clone(),
                    schema: mapped.map(|r| r.slug),
                    status: if mapped.is_some() {
                        "valid"
                    } else {
                        "unmapped"
                    },
                    fields,
                });
            }
            if mapped.is_none() {
                unmapped += 1;
                local_records.insert(
                    relative,
                    doc.get("id").and_then(Value::as_str).map(str::to_owned),
                );
                continue;
            }
            parsed.push((path, doc));
        }
        // Classify after decoding the manifest, independent of discovery
        // order. Keep the local identity for collision checks and tracing.
        let layout = corpospec_validate::schemas::InputLayout::for_company(&parsed, &dir);
        if layout.allows_opaque_servers() {
            parsed.retain(|(file, doc)| {
                let relative = file
                    .strip_prefix(&dir)
                    .unwrap_or(file)
                    .to_string_lossy()
                    .replace('\\', "/");
                if !layout.is_local_server(&relative, doc) {
                    return true;
                }
                unmapped += 1;
                local_records.insert(relative, doc["id"].as_str().map(str::to_owned));
                false
            });
            for source in &mut sources {
                if local_records.contains_key(&source.file) {
                    source.schema = None;
                    source.status = "unmapped";
                }
            }
        }
        let schemas = all_schemas();
        let invalid = invalid_records(&parsed, &schemas, &dir)
            .map_err(|_| anyhow::anyhow!("Cannot compile company schemas."))?
            .into_iter()
            .collect::<BTreeSet<_>>();
        for (i, source) in sources
            .iter_mut()
            .filter(|s| s.schema.is_some())
            .enumerate()
        {
            if invalid.contains(&i) {
                source.status = "invalid";
            }
        }
        let mut excluded = BTreeMap::new();
        let mut documents: BTreeMap<&'static str, Vec<Value>> = BTreeMap::new();
        let mut ids: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        let records = parsed.len() - invalid.len();
        let mut paths = Vec::with_capacity(records);
        for (i, (path, doc)) in parsed.into_iter().enumerate() {
            let relative = path
                .strip_prefix(&dir)?
                .to_string_lossy()
                .replace('\\', "/");
            let slug = root_for_path(&relative)
                .context("Unregistered record.")?
                .slug;
            if invalid.contains(&i) {
                *excluded.entry(slug).or_insert(0usize) += 1;
                continue;
            }
            if let Some(id) = doc.get("id").and_then(Value::as_str) {
                ids.entry(slug).or_default().insert(id.to_owned());
            }
            let group = documents.entry(slug).or_default();
            paths.push((relative, slug, group.len()));
            group.push(doc);
        }
        ensure!(
            documents.contains_key("manifest"),
            "Expected manifest.yaml in the selected company directory."
        );
        let mut roots = BTreeMap::new();
        let mut active = BTreeMap::new();
        for root in published_roots() {
            let slug = root.slug;
            let docs = documents.get(slug).map(Vec::as_slice).unwrap_or_default();
            let mut adjusted = None;
            for (i, doc) in docs.iter().enumerate() {
                let mut copy = doc.clone();
                if corpospec_validate::omit_inactive_fields(&schemas[slug], &mut copy) {
                    let rows = adjusted.get_or_insert_with(|| docs.to_vec());
                    rows[i] = copy;
                }
            }
            if let Some(rows) = adjusted {
                active.insert(slug, rows);
            }
            let docs = active.get(slug).map(Vec::as_slice).unwrap_or(docs);
            let fields = extract_schema_paths(&schemas[slug])
                .into_iter()
                .filter(|field| field != "custom")
                .map(|field| {
                    let count = docs
                        .iter()
                        .filter(|v| matches_path(v, &field, false, &populated))
                        .count();
                    (field, count)
                })
                .collect();
            let extensions = docs
                .iter()
                .filter(|v| v.get("custom").is_some_and(populated))
                .count();
            roots.insert(
                slug.to_owned(),
                Usage {
                    invalid: excluded.get(slug).copied().unwrap_or(0),
                    pillar: if slug == "manifest" {
                        "root"
                    } else {
                        root.pillar.directory()
                    },
                    summary: root.summary,
                    paths: root.paths.iter().map(|p| p.prefix()).collect(),
                    records: docs.len(),
                    fields,
                    extensions,
                },
            );
        }
        Ok(Self {
            paths,
            sources,
            local_records,
            inventory: Inventory {
                directories: 1,
                usage: FieldCounts::count(&roots),
                records,
                unmapped,
                invalid: invalid.len(),
                roots,
            },
            documents,
            active,
            ids,
        })
    }
}

impl Inventory {
    /// Combine counts alone. An identity in one checkout cannot resolve a
    /// reference or satisfy a prerequisite in another. Read one tree at a time.
    pub fn collect(first: &Path, also: &[PathBuf]) -> Result<Self> {
        ensure!(
            also.len() < 64,
            "Use at most 64 data directories per inventory."
        );
        let mut dirs = BTreeSet::new();
        for dir in std::iter::once(first).chain(also.iter().map(PathBuf::as_path)) {
            let path = dir.canonicalize()?;
            ensure!(
                !dirs
                    .iter()
                    .any(|other: &PathBuf| other.starts_with(&path) || path.starts_with(other)),
                "Choose distinct data directories without overlaps."
            );
            dirs.insert(path);
        }
        let mut counts = Snapshot::load(first)?.inventory;
        for dir in also {
            let next = Snapshot::load(dir)?.inventory;
            counts.directories += 1;
            counts.records += next.records;
            counts.unmapped += next.unmapped;
            counts.invalid += next.invalid;
            for (slug, src) in next.roots {
                let target = counts
                    .roots
                    .get_mut(&slug)
                    .context("Inconsistent schema registry.")?;
                target.records += src.records;
                target.invalid += src.invalid;
                target.extensions += src.extensions;
                for (field, n) in src.fields {
                    *target
                        .fields
                        .get_mut(&field)
                        .context("Inconsistent field registry.")? += n;
                }
            }
        }
        counts.usage = FieldCounts::count(&counts.roots);
        Ok(counts)
    }

    pub fn render_text(&self, detail: Option<&str>) -> Result<String> {
        use std::fmt::Write;
        let mut out = String::new();
        writeln!(
            out,
            "{} · {} / {} record types · {} / {} fields in use",
            if self.directories == 1 {
                "1 data directory".to_string()
            } else {
                format!("{} data directories", self.directories)
            },
            self.usage.schemas_used,
            self.usage.schemas,
            self.usage.fields_used,
            self.usage.fields
        )?;
        for (slug, u) in self.roots.iter().filter(|(_, r)| r.invalid > 0) {
            writeln!(
                out,
                "Excluded {} invalid {slug} records. Check the source against its schema.",
                u.invalid
            )?;
        }
        if let Some(slug) = detail {
            let usage = self
                .roots
                .get(slug)
                .context("Unknown schema. Use corpospec schema list.")?;
            writeln!(
                out,
                "{slug}   {} records   {}",
                usage.records,
                usage.paths.join(", ")
            )?;
            writeln!(out, "{}\n", usage.summary)?;
            for (field, count) in &usage.fields {
                writeln!(out, "{count:>5}  {field}")?;
            }
            writeln!(out, "{:>5}  custom extensions", usage.extensions)?;
        } else {
            writeln!(
                out,
                "{} registered records · {} unmapped files\n",
                self.records, self.unmapped
            )?;
            writeln!(out, "{:<30} {:>8}   Observed fields", "Schema", "Records")?;
            for (slug, u) in self.roots.iter().filter(|(_, r)| r.records > 0) {
                writeln!(
                    out,
                    "{slug:<30} {:>8}   {} / {}",
                    u.records,
                    u.observed(),
                    u.fields.len()
                )?;
            }
            writeln!(
                out,
                "\nUse --schema NAME for every field or JSON for the complete registry."
            )?;
        }
        writeln!(out, "Counts measure use. Optional fields may be absent.")?;
        Ok(out)
    }
}
