use super::{Cell, Comparison, Control, Plan, Population, Report, Sample, Scope, Snapshot, Totals};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Document<'a> = (&'a str, &'a Value);
type Directory<'a> = BTreeMap<&'static str, Vec<Document<'a>>>;
const MAX_INTEGER: u64 = 9_007_199_254_740_991;

fn visible(s: &str, max: usize) -> bool {
    s.len() <= max && corpospec_validate::layers::stock::visible_label(s)
}

fn pointer(s: &str) -> bool {
    s.starts_with('/')
        && visible(s, 512)
        && s.split('/').skip(1).all(|part| {
            !part.is_empty()
                && part
                    .split('~')
                    .skip(1)
                    .all(|suffix| suffix.starts_with(['0', '1']))
        })
}

fn selector(s: &str, lines: bool) -> bool {
    s == "$file"
        || s.strip_prefix('$').is_some_and(pointer)
        || (lines && (s == "@" || s.strip_prefix('@').is_some_and(pointer)))
}

impl Cell {
    fn valid(&self) -> bool {
        match self {
            Self::Text(s) => visible(s, 4096),
            Self::Integer(n) => n.unsigned_abs() <= MAX_INTEGER,
            Self::Boolean(_) => true,
        }
    }

    fn from_column(column: &str, (path, doc): Document<'_>, row: Option<&Value>) -> Option<Self> {
        if column == "$file" {
            return visible(path, 4096).then(|| Self::Text(path.to_owned()));
        }
        let base = if column.starts_with('$') { doc } else { row? };
        match base.pointer(&column[1..])? {
            Value::String(s) if visible(s, 4096) => Some(Self::Text(s.clone())),
            Value::Number(n) => n
                .as_i64()
                .filter(|n| n.unsigned_abs() <= MAX_INTEGER)
                .map(Self::Integer),
            Value::Bool(v) => Some(Self::Boolean(*v)),
            _ => None,
        }
    }
}

// One document can be referenced by many columns in many collections.
// Bound the expanded work independently of the size of the two inputs.
struct Budget {
    rows: usize,
    bytes: usize,
}

impl Budget {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self
            .bytes
            .checked_sub(n)
            .context("Expanded population exceeds 64 MiB.")?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Position {
    document: usize,
    line: Option<usize>,
}

impl Comparison {
    fn note(
        &mut self,
        issue: &'static str,
        expected: Option<usize>,
        pos: Option<Position>,
        column: Option<usize>,
    ) {
        if self.samples.len() < 16 {
            self.samples.push(Sample {
                issue,
                expected,
                document: pos.map(|p| p.document),
                line: pos.and_then(|p| p.line),
                column,
            });
        }
    }

    fn passed(&self) -> bool {
        self.expected == self.matched
            && self.actual == self.matched
            && self.incomplete == 0
            && self.empty_expected == self.empty_confirmed
            && self.control.as_ref().is_none_or(Totals::passed)
    }
}

impl Totals {
    fn passed(&self) -> bool {
        self.groups > 0
            && [self.invalid, self.short, self.excess, self.unassigned]
                .iter()
                .all(|n| *n == 0)
    }

    fn reconcile(
        control: &Control,
        directory: &Directory<'_>,
        children: &BTreeSet<Vec<Cell>>,
        budget: &mut Budget,
    ) -> Result<Self> {
        let root = corpospec_types::published_roots()
            .find(|r| r.slug == control.schema)
            .context("Unknown control type.")?;
        let width = control.keys.len();
        let columns = control.keys.iter().chain([&control.count]);
        ensure!(
            columns.clone().all(|c| selector(c, false))
                && columns.collect::<BTreeSet<_>>().len() == width + 1,
            "Use distinct document selectors for the group and count."
        );
        let mut counts = BTreeMap::new();
        for key in children {
            *counts.entry(&key[..width]).or_insert(0usize) += 1;
        }
        let mut result = Self {
            schema: root.slug,
            ..Default::default()
        };
        let mut seen = BTreeSet::new();
        for &doc in directory.get(root.slug).into_iter().flatten() {
            budget.charge(128 + control.count.len())?;
            let mut key = Vec::new();
            for c in &control.keys {
                budget.charge(96 + c.len())?;
                let Some(cell) = Cell::from_column(c, doc, None) else {
                    break;
                };
                if let Cell::Text(s) = &cell {
                    budget.charge(s.len())?;
                }
                key.push(cell);
            }
            let count = match Cell::from_column(&control.count, doc, None) {
                Some(Cell::Integer(n @ 0..=100_000)) => n as usize,
                _ => {
                    result.invalid += 1;
                    continue;
                }
            };
            if key.len() != width || seen.contains(&key) {
                result.invalid += 1;
                continue;
            }
            let n = counts.remove(key.as_slice()).unwrap_or_default();
            seen.insert(key);
            result.groups += 1;
            result.short = result
                .short
                .checked_add(count.saturating_sub(n))
                .context("Combined count is too large.")?;
            result.excess += n.saturating_sub(count);
        }
        result.unassigned = counts.values().sum();
        Ok(result)
    }
}

fn compare(
    schema: &'static str,
    pillar: &'static str,
    directory: &Directory<'_>,
    pop: &Population,
    budget: &mut Budget,
) -> Result<Comparison> {
    let docs = directory.get(schema).map_or(&[][..], Vec::as_slice);
    let mut result = Comparison {
        schema,
        pillar,
        lines: pop.rows.is_some(),
        expected: pop.expected.len(),
        empty_expected: pop.empty_for.len(),
        ..Default::default()
    };
    let columns: Vec<_> = pop.keys.iter().chain(&pop.values).collect();
    ensure!(
        pop.rows.as_deref().is_none_or(pointer)
            && columns.iter().all(|c| selector(c, result.lines))
            && columns.iter().collect::<BTreeSet<_>>().len() == columns.len(),
        "Use distinct document and line selectors."
    );
    if result.lines {
        ensure!(
            pop.keys.iter().any(|c| c.starts_with('@')),
            "Include a line field in the line key."
        );
    }
    let mut empty = BTreeSet::new();
    if !pop.empty_for.is_empty() {
        ensure!(
            pop.rows.as_deref().is_some_and(|p| !p[1..].contains('/')),
            "Name a top-level collection when confirming empty documents."
        );
        for id in &pop.empty_for {
            ensure!(
                visible(id, 4096) && empty.insert(id.as_str()),
                "Use unique IDs for expected empty collections."
            );
        }
    }
    let mut expected = BTreeMap::new();
    for (i, tuple) in pop.expected.iter().enumerate() {
        ensure!(
            tuple.len() == columns.len() && tuple.iter().all(Cell::valid),
            "Check the number and contents of cells in expected row {}.",
            i + 1
        );
        let (key, values) = tuple.split_at(pop.keys.len());
        ensure!(
            expected.insert(key, (i + 1, values)).is_none(),
            "Repeated key in expected row {}.",
            i + 1
        );
    }
    let mut seen = BTreeSet::new();
    for (i, &doc) in docs.iter().enumerate() {
        let mut pos = Position {
            document: i + 1,
            line: None,
        };
        let lines = if let Some(path) = &pop.rows {
            budget.charge(path.len() + 64)?;
            let collection = doc.1.pointer(path);
            if doc.1["id"].as_str().is_some_and(|id| empty.remove(id)) {
                if collection.is_none_or(|v| v.as_array().is_some_and(Vec::is_empty)) {
                    result.empty_confirmed += 1;
                    continue;
                }
                // Compare unexpected lines too. An exception cannot hide a populated document.
                result.incomplete += 1;
                result.note("Expected an empty collection", None, Some(pos), None);
                if !collection.is_some_and(Value::is_array) {
                    continue;
                }
            }
            match collection
                .and_then(Value::as_array)
                .filter(|v| !v.is_empty())
            {
                Some(items) => Some(items.as_slice()),
                None => {
                    result.incomplete += 1;
                    result.note("Missing or empty collection", None, Some(pos), None);
                    continue;
                }
            }
        } else {
            None
        };
        for j in 0..lines.map_or(1, <[_]>::len) {
            budget.rows = budget
                .rows
                .checked_sub(1)
                .context("More than 100,000 rows to compare.")?;
            let row = lines.map(|items| &items[j]);
            pos.line = row.map(|_| j + 1);
            result.actual += 1;
            let mut cells = Vec::with_capacity(columns.len());
            for column in &columns {
                budget.charge(96 + column.len())?;
                let Some(cell) = Cell::from_column(column, doc, row) else {
                    break;
                };
                if let Cell::Text(s) = &cell {
                    budget.charge(s.len())?;
                }
                cells.push(cell);
            }
            if cells.len() < pop.keys.len() {
                result.incomplete += 1;
                result.note("Incomplete key", None, Some(pos), Some(cells.len() + 1));
                continue;
            }
            let values = cells.split_off(pop.keys.len());
            let pair = expected.remove(cells.as_slice());
            if !seen.insert(cells) {
                result.duplicates += 1;
                result.note("Duplicate key", None, Some(pos), None);
            } else if let Some((n, wanted)) = pair {
                if values.len() < wanted.len() {
                    result.incomplete += 1;
                    result.note(
                        "Incomplete value",
                        Some(n),
                        Some(pos),
                        Some(pop.keys.len() + values.len() + 1),
                    );
                } else if let Some(k) = wanted.iter().zip(&values).position(|(a, b)| a != b) {
                    result.changed += 1;
                    result.note(
                        "Changed value",
                        Some(n),
                        Some(pos),
                        Some(pop.keys.len() + k + 1),
                    );
                } else {
                    result.matched += 1;
                }
            } else {
                result.unexpected += 1;
                result.note("Unexpected key", None, Some(pos), None);
            }
        }
    }
    if !empty.is_empty() {
        result.incomplete += empty.len();
        result.note("Missing document for empty collection", None, None, None);
    }
    if let Some(control) = &pop.control {
        ensure!(
            !control.keys.is_empty() && control.keys.len() < pop.keys.len(),
            "The control must group by a proper prefix of the row key."
        );
        result.control = Some(Totals::reconcile(control, directory, &seen, budget)?);
    }
    result.missing = expected.len();
    for (n, _) in expected.values() {
        result.note("Missing key", Some(*n), None, None);
    }
    result.passed = result.passed();
    Ok(result)
}

pub(super) fn reconcile(snapshot: &Snapshot, plan: &Plan, scope: Scope<'_>) -> Result<Report> {
    ensure!(
        visible(&plan.company_id, 256)
            && snapshot.documents["manifest"][0]["company_id"].as_str() == Some(&plan.company_id),
        "The plan must identify this company."
    );
    let roots = &snapshot.inventory().roots;
    let mut docs: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, slug, doc) in snapshot.evidence_by_path() {
        docs.entry(slug).or_default().push((file, doc));
    }
    let mut required = BTreeSet::new();
    for name in scope.required {
        let root = corpospec_types::published_roots()
            .find(|r| r.slug == name)
            .context("Unknown required type. Use a published schema slug.")?;
        required.insert(root.slug);
    }
    if scope.all {
        required.extend(docs.keys().copied());
    }
    let mut budget = Budget {
        rows: 100_000,
        bytes: 64 * 1024 * 1024,
    };
    let mut selected = BTreeSet::new();
    let mut comparisons = Vec::new();
    let mut compared = 0;
    for (i, pop) in plan.populations.iter().enumerate() {
        let root = corpospec_types::published_roots()
            .find(|r| r.slug == pop.schema)
            .context("Unknown type in plan. Use a published schema slug.")?;
        ensure!(
            selected.insert((root.slug, pop.rows.as_deref())),
            "Compare each document type or collection once."
        );
        let records = docs.get(root.slug).map_or(&[][..], Vec::as_slice);
        if pop.rows.is_none() {
            required.remove(root.slug);
            compared += records.len();
        }
        comparisons.push(
            compare(root.slug, roots[root.slug].pillar, &docs, pop, &mut budget)
                .with_context(|| format!("Check comparison {}.", i + 1))?,
        );
    }
    let local = snapshot.inventory().unmapped;
    let local_blocking = scope.mapped && local != 0;
    Ok(Report {
        passed: !local_blocking && required.is_empty() && comparisons.iter().all(|c| c.passed),
        registered: snapshot.inventory().records,
        compared,
        local,
        local_blocking,
        missing_schemas: required.into_iter().collect(),
        comparisons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lines() -> Population {
        serde_json::from_value(json!({
            "schema":"integration-run", "rows":"/lines", "keys":["$/batch","@/number"],
            "values":["@/paid","@/net","@/a~1b~0c"],
            "expected":[["pay",1,false,0,"USD"],["pay",2,true,-7,"USD"]]
        }))
        .unwrap()
    }

    fn result(pop: &Population, document: &Value) -> Result<Comparison> {
        let docs = BTreeMap::from([("integration-run", vec![("record.yaml", document)])]);
        compare(
            "integration-run",
            "integrations",
            &docs,
            pop,
            &mut Budget {
                rows: 12,
                bytes: 32_000,
            },
        )
    }

    #[test]
    fn exact_scalars_and_line_identity_survive_reordering() {
        let mut doc = json!({"batch":"pay","lines":[
            {"number":2,"paid":true,"net":-7,"a/b~c":"USD"},
            {"number":1,"paid":false,"net":0,"a/b~c":"USD"}
        ]});
        let pop = lines();
        assert!(result(&pop, &doc).unwrap().passed());
        doc["lines"][0]["net"] = json!(0);
        doc["lines"][1]["net"] = json!(-7);
        let swapped = result(&pop, &doc).unwrap();
        assert_eq!(swapped.changed, 2);
        assert_eq!(swapped.samples[0].expected, Some(2));
        assert_eq!(swapped.samples[0].column, Some(4));
        assert!(!swapped.passed());
        doc["lines"][1]["number"] = json!(2);
        let duplicate = result(&pop, &doc).unwrap();
        assert_eq!((duplicate.duplicates, duplicate.missing), (1, 1));
        assert!(!duplicate.passed());
    }

    #[test]
    fn missing_arrays_and_unusable_values_are_visible() {
        let pop = lines();
        for v in [Value::Null, json!([]), json!({"0":"a"})] {
            let row = result(&pop, &json!({"lines":v})).unwrap();
            assert_eq!((row.incomplete, row.missing), (1, 2));
            assert!(!row.passed());
        }
        for v in [
            Value::Null,
            json!(0.0),
            json!(true),
            json!("0"),
            json!(" "),
            json!([]),
            json!({"n":0}),
            json!(9_007_199_254_740_992_i64),
        ] {
            let doc =
                json!({"batch":"pay","lines":[{"number":1,"paid":false,"net":v,"a/b~c":"USD"}]});
            let row = result(&pop, &doc).unwrap();
            assert_eq!(row.changed + row.incomplete, 1);
            assert_eq!(row.matched, 0);
        }
    }

    #[test]
    fn identity_columns_and_expectations_must_be_unambiguous() {
        for bad in [
            "", "$/", "@/x~", "@/a~3b", "/value", "a.b", "@/a\nb", "@/a//b", "@/paid",
        ] {
            let mut p = lines();
            p.keys[1] = bad.to_string();
            assert!(result(&p, &json!({})).is_err());
        }
        let mut p = lines();
        p.expected.push(p.expected[0].clone());
        assert!(result(&p, &json!({})).is_err());
        p.expected[2].pop();
        assert!(result(&p, &json!({})).is_err());
        let docs = BTreeMap::from([("integration-run", vec![("file.yaml", &Value::Null)])]);
        assert!(
            compare(
                "integration-run",
                "integrations",
                &docs,
                &lines(),
                &mut Budget {
                    rows: 100,
                    bytes: 1
                }
            )
            .is_err()
        );
    }

    #[test]
    fn labels_must_be_visible_in_expectations_and_records() {
        for s in [
            "",
            " ",
            "\u{200b}",
            "\u{feff}",
            "\u{2800}",
            "\u{0301}",
            "a\u{2060}b",
        ] {
            let mut plan = lines();
            plan.expected[0][0] = Cell::Text(s.to_string());
            assert!(result(&plan, &json!({})).is_err());
            let document = json!({"batch":s,"lines":[{"number":1}]});
            let actual = result(&lines(), &document).unwrap();
            assert_eq!(actual.samples[0].issue, "Incomplete key");
        }
        assert!(visible("Ēmile 東京", 64));
    }

    #[test]
    fn explicit_empty_collections_cannot_hide_documents_or_lines() {
        let mut p = lines();
        p.empty_for.push("company/group".into());
        let present = json!({"batch":"pay","lines":[
            {"number":1,"paid":false,"net":0,"a/b~c":"USD"},
            {"number":2,"paid":true,"net":-7,"a/b~c":"USD"}
        ]});
        let run = |other: &Value| {
            let docs = BTreeMap::from([("integration-run", vec![("a", &present), ("b", other)])]);
            compare(
                "integration-run",
                "integrations",
                &docs,
                &p,
                &mut Budget {
                    rows: 12,
                    bytes: 32000,
                },
            )
            .unwrap()
        };
        assert!(run(&json!({"id":"company/group"})).passed);
        assert!(run(&json!({"id":"company/group","lines":[]})).passed);
        for other in [
            json!({"id":"another"}),
            json!({"id":"company/group","lines":null}),
            json!({"id":"company/group","lines":[{}]}),
        ] {
            assert!(!run(&other).passed);
        }
        assert!(!result(&p, &present).unwrap().passed);
        p.empty_for.push("company/group".into());
        assert!(result(&p, &present).is_err());
    }

    #[test]
    fn equal_grand_totals_cannot_offset_a_group_shortfall() {
        let a = json!({"id":"a","count":1});
        let b = json!({"id":"b","count":1});
        let mut docs = BTreeMap::from([("payroll-batch", vec![("a", &a), ("b", &b)])]);
        let control = Control {
            schema: "payroll-batch".to_string(),
            keys: vec!["$/id".to_string()],
            count: "$/count".to_string(),
        };
        let row = |s: &str, i| vec![Cell::Text(s.to_owned()), Cell::Integer(i)];
        let mut budget = Budget {
            rows: 10,
            bytes: 100_000,
        };
        let both = BTreeSet::from([row("a", 1), row("b", 2)]);
        assert!(
            Totals::reconcile(&control, &docs, &both, &mut budget)
                .unwrap()
                .passed()
        );
        let moved = BTreeSet::from([row("a", 1), row("a", 2)]);
        let t = Totals::reconcile(&control, &docs, &moved, &mut budget).unwrap();
        assert_eq!((t.short, t.excess), (1, 1));
        assert!(!t.passed());
        let invalid = json!({"id":"b","count":-1});
        docs.insert(
            "payroll-batch",
            vec![("a", &a), ("dup", &a), ("bad", &invalid)],
        );
        let t = Totals::reconcile(&control, &docs, &both, &mut budget).unwrap();
        assert_eq!((t.invalid, t.unassigned), (2, 1));
        assert!(!t.passed());
    }
}
