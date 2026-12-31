use super::{Attempt, Expected, Issue, Manifest, Receipt, Report};
use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use corpospec_validate::integrity::content_hash;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Key = [String];

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && s.trim() == s
        && !s.chars().any(|c| {
            crate::private_html::unsafe_char(c)
                || matches!(
                    c,
                    '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'
                )
        })
}
fn day(date: &str) -> bool {
    date.len() == 10
        && !date.starts_with("0000")
        && NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok_and(|d| d.to_string() == date)
}
fn digest(s: &str) -> bool {
    s.strip_prefix("sha256:")
        .is_some_and(|v| v.len() == 64 && v.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f')))
}
fn text<'a>(v: &'a Value, field: &str) -> Result<&'a str> {
    v[field]
        .as_str()
        .filter(|s| identifier(s))
        .context("Check the identifier or date on each imported record and receipt.")
}

/// The manifest names canonical IDs only. Local PathRefs can also name
/// extensionless paths. Aliases never create additional records.
struct Index<'a>(BTreeMap<&'a str, (&'static str, &'a Value)>);
impl<'a> Index<'a> {
    fn new(snapshot: &'a Snapshot) -> Result<Self> {
        let mut map = BTreeMap::new();
        for (path, v) in snapshot.records() {
            let slug = corpospec_types::root_for_path(path)
                .context("Unknown record path.")?
                .slug;
            let stem = path.rsplit_once('.').context("Missing file extension.")?.0;
            let id = v["id"].as_str().unwrap_or(stem);
            for name in [Some(stem), (id != stem).then_some(id)]
                .into_iter()
                .flatten()
            {
                ensure!(
                    map.insert(name, (slug, v)).is_none(),
                    "Record identities must resolve uniquely."
                );
            }
        }
        Ok(Self(map))
    }
    fn lookup(&self, name: &str, slug: &str) -> Result<&'a Value> {
        self.0
            .get(name)
            .filter(|(s, _)| *s == slug)
            .map(|(_, v)| *v)
            .context("Check the import binding, source and referenced record types.")
    }
}

fn one_scope<'a>(snapshot: &'a Snapshot, index: &Index<'a>, m: &Manifest) -> Result<&'a Value> {
    let b = index.lookup(&m.binding, "integration-binding")?;
    ensure!(
        text(b, "id")? == m.binding && b["direction"] == "import",
        "Select one import binding by its declared ID."
    );
    let provider = index.lookup(text(b, "integration")?, "integration")?;
    ensure!(
        content_hash(b).as_deref() == Some(m.binding_hash.as_str())
            && content_hash(provider).as_deref() == Some(m.integration_hash.as_str()),
        "The binding or source revision differs from the manifest."
    );
    let owner = index.lookup(text(b, "entity")?, "entity")?;
    text(b, "account")?;
    text(b, "dataset")?;
    // Duplicating the same route under a new ID must not move receipts
    // out of the selected population. Other accounts remain independent.
    for other in snapshot.evidence("integration-binding") {
        if other["id"] != b["id"]
            && other["direction"] == "import"
            && other["target_schema"] == b["target_schema"]
            && index.lookup(text(other, "entity")?, "entity")? == owner
            && index.lookup(text(other, "integration")?, "integration")? == provider
            && text(other, "account")? == b["account"]
            && text(other, "dataset")? == b["dataset"]
        {
            anyhow::bail!(
                "Resolve duplicate import bindings for one entity, provider, account, dataset and target type."
            );
        }
    }
    Ok(b)
}

/// Unknown connectors can still supply opaque strings without a contract.
/// Declared key fields use exact, canonical forms. Do not silently coerce
/// "001" to the same integer as "1", or lose precision on long integers.
struct Component<'a> {
    kind: &'a str,
    choices: BTreeSet<&'a str>,
}
impl Component<'_> {
    fn matches(&self, s: &str) -> bool {
        identifier(s)
            && (self.choices.is_empty() || self.choices.contains(s))
            && match self.kind {
                "string" => true,
                "date" => day(s),
                "integer" => {
                    s == "0" || {
                        let digits = s.strip_prefix('-').unwrap_or(s);
                        !digits.is_empty()
                            && !digits.starts_with('0')
                            && digits.bytes().all(|b| b.is_ascii_digit())
                    }
                }
                "boolean" => matches!(s, "true" | "false"),
                _ => false,
            }
    }
}

fn contract<'a>(fields: &[Value], provider: &'a Value) -> Result<Vec<Component<'a>>> {
    let contract = &provider["data_contract"];
    fields
        .iter()
        .map(|name| {
            if contract.is_null() {
                return Ok(Component {
                    kind: "string",
                    choices: BTreeSet::new(),
                });
            }
            let mut found = contract["schema"]["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|f| f["name"] == *name);
            let source = found
                .next()
                .context("Specify each key field in the source contract.")?;
            ensure!(
                found.next().is_none(),
                "Resolve duplicate key field definitions in the source contract."
            );
            let choices = source["enum"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let kind = text(source, "type")?;
            ensure!(
                matches!(kind, "string" | "date" | "integer" | "boolean"),
                "Use string, date, integer or boolean source keys in the import manifest."
            );
            Ok(Component { kind, choices })
        })
        .collect()
}

fn visible(record: &Value, slug: &str, as_of: &str) -> bool {
    match slug {
        "metric-observation" => record["recorded_on"]
            .as_str()
            .is_some_and(|s| day(s) && s <= as_of),
        "channel" | "audience-snapshot" => {
            let Some(s) = record["provenance"]["synced_at"].as_str() else {
                return false;
            };
            let Ok(instant) = chrono::DateTime::parse_from_rfc3339(s) else {
                return false;
            };
            let sync = instant.naive_utc().date().to_string();
            let field = if slug == "channel" {
                "first_synced_at"
            } else {
                "date"
            };
            day(&sync)
                && sync.as_str() <= as_of
                && record[field]
                    .as_str()
                    .is_some_and(|start| start <= sync.as_str())
        }
        _ => true,
    }
}

struct Plan<'a> {
    rows: BTreeMap<&'a Key, &'a Expected>,
    attempts: BTreeMap<&'a str, &'a Attempt>,
}

fn plan<'a>(m: &'a Manifest, binding: &Value, index: &Index<'_>) -> Result<Plan<'a>> {
    ensure!(
        day(&m.from) && day(&m.as_of) && m.from <= m.as_of,
        "Use an ordered, inclusive YYYY-MM-DD finish window."
    );
    let fields = binding["key_fields"]
        .as_array()
        .context("Specify source key fields.")?;
    ensure!(
        (1..=32).contains(&fields.len())
            && fields.iter().all(|s| s.as_str().is_some_and(identifier)),
        "Use one to 32 nonblank key fields."
    );
    let specs = contract(
        fields,
        index.lookup(text(binding, "integration")?, "integration")?,
    )?;
    let mut rows = BTreeMap::new();
    let mut records = BTreeSet::new();
    for row in &m.expected {
        ensure!(
            row.key.len() == fields.len()
                && row
                    .key
                    .iter()
                    .zip(&specs)
                    .all(|(value, spec)| spec.matches(value))
                && identifier(&row.record)
                && digest(&row.content_hash),
            "Check each key against the binding, the target ID and the expected revision."
        );
        ensure!(
            records.insert(&row.record) && rows.insert(row.key.as_slice(), row).is_none(),
            "Expected keys and record IDs must each be unique."
        );
        if let Some((slug, v)) = index.0.get(row.record.as_str()) {
            ensure!(
                *slug == binding["target_schema"] && text(v, "id")? == row.record,
                "Use the declared target ID and the binding's target type."
            );
        }
    }
    let mut attempts = BTreeMap::new();
    for a in &m.attempts {
        ensure!(
            identifier(&a.run_key)
                && digest(&a.receipt_hash)
                && attempts.insert(a.run_key.as_str(), a).is_none(),
            "Name each attempt once with its receipt hash."
        );
        let mut keys = BTreeSet::new();
        for key in a.accepted.iter().chain(&a.rejected) {
            ensure!(
                rows.contains_key(key.as_slice()) && keys.insert(key),
                "Each attempt needs distinct keys from the expected population."
            );
        }
    }
    Ok(Plan { rows, attempts })
}

#[derive(Default)]
struct History<'a> {
    accepted: BTreeSet<&'a Key>,
    rejected: BTreeMap<&'a Key, &'a str>,
    revisions: BTreeMap<&'a str, String>,
}

fn check_attempt<'a>(
    history: &mut History<'a>,
    plan: &Plan<'a>,
    a: &'a Attempt,
    targets: &BTreeMap<&str, &'a Value>,
    receipt: &mut Receipt,
    issues: &mut BTreeSet<&'static str>,
) -> Result<()> {
    for key in &a.rejected {
        if history.accepted.contains(key.as_slice()) {
            issues.insert("A rejected key also has an earlier or same-day acceptance.");
        }
    }
    for key in &a.accepted {
        let expected = plan.rows[key.as_slice()];
        let Some(record) = targets.get(expected.record.as_str()) else {
            issues.insert("A declared key does not match the record accepted by this attempt.");
            continue;
        };
        let revision = history.revisions.entry(&expected.record);
        let hash = match revision {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(content_hash(record).context("Cannot fingerprint an imported record.")?)
            }
        };
        if *hash != expected.content_hash {
            issues.insert("The accepted record differs from its expected revision.");
            continue;
        }
        if !history.accepted.insert(key.as_slice()) {
            issues.insert("A source key was accepted more than once.");
        } else if let Some(last) = history.rejected.get(key.as_slice()) {
            if *last < receipt.started_on.as_str() {
                receipt.recovered += 1;
            } else {
                issues.insert("Rejection and retry dates overlap. Their order is unconfirmed.");
            }
        }
    }
    Ok(())
}

pub(super) fn reconcile(snapshot: &Snapshot, m: &Manifest) -> Result<Report> {
    let index = Index::new(snapshot)?;
    let b = one_scope(snapshot, &index, m)?;
    let schema = text(b, "target_schema")?;
    let mut plan = plan(m, b, &index)?;
    let mut runs = Vec::new();
    for run in snapshot.evidence("integration-run") {
        if index.lookup(text(run, "binding")?, "integration-binding")?["id"] != b["id"] {
            continue;
        }
        let finish = text(run, "finished_on")?;
        let start = text(run, "started_on")?;
        ensure!(
            day(finish) && day(start) && start <= finish,
            "Use valid, ordered receipt dates."
        );
        if (m.from.as_str()..=m.as_of.as_str()).contains(&finish) {
            runs.push((finish, start, text(run, "run_key")?, run));
        }
    }
    ensure!(
        runs.len() <= 1024,
        "Review at most 1,024 attempts in a window."
    );
    // Day precision cannot order two overlapping runs for the same key.
    // The tie-breaker only determines display order.
    runs.sort_unstable_by_key(|&(end, start, key, _)| (end, start, key));
    let mut history = History::default();
    let mut attempts = Vec::new();
    let mut issues = Vec::new();
    let mut rejections = 0;
    let mut recovered = 0;
    for (finish, start, key, run) in runs {
        let number = attempts.len() + 1;
        let mut problems = BTreeSet::new();
        let mut targets = BTreeMap::new();
        for r in run["records"].as_array().into_iter().flatten() {
            let v = index.lookup(r.as_str().context("Check receipt references.")?, schema)?;
            ensure!(
                targets.insert(text(v, "id")?, v).is_none(),
                "An attempt counted one target twice."
            );
        }
        let mut receipt = Receipt {
            number,
            started_on: start.into(),
            finished_on: finish.into(),
            outcome: text(run, "outcome")?.into(),
            rows: run["rows"].as_u64().context("Check attempted row count.")?,
            accepted: targets.len(),
            rejected: run["rejected"]
                .as_u64()
                .context("Check rejected row count.")?,
            recovered: 0,
        };
        rejections += receipt.rejected;
        if receipt.outcome == "failed" && receipt.rows == 0 {
            problems.insert("The failed attempt has no row identities to reconcile.");
        }
        if let Some(a) = plan.attempts.remove(key) {
            if content_hash(run).as_deref() != Some(a.receipt_hash.as_str()) {
                problems.insert("The receipt has changed since the manifest was prepared.");
            } else if a.accepted.len() != receipt.accepted
                || a.rejected.len() as u64 != receipt.rejected
            {
                problems.insert("The receipt counts differ from the declared attempt.");
            } else if targets.values().any(|v| !visible(v, schema, &m.as_of)) {
                problems.insert("A target revision is not supported by the review date.");
            } else if a
                .accepted
                .iter()
                .any(|key| !targets.contains_key(plan.rows[key.as_slice()].record.as_str()))
            {
                problems.insert("The accepted rows do not match the declared records.");
            } else {
                check_attempt(
                    &mut history,
                    &plan,
                    a,
                    &targets,
                    &mut receipt,
                    &mut problems,
                )?;
                for key in &a.rejected {
                    history.rejected.insert(key, finish);
                }
            }
        } else {
            problems.insert("This receipt is missing from the manifest.");
        }
        issues.extend(problems.into_iter().map(|reason| Issue {
            attempt: Some(number),
            reason,
        }));
        recovered += receipt.recovered;
        attempts.push(receipt);
    }
    if !plan.attempts.is_empty() {
        issues.push(Issue {
            attempt: None,
            reason: "One or more declared attempts have no receipt in the window.",
        });
    }
    let accepted = history.accepted.len();
    let expected = plan.rows.len();
    let missing = expected - accepted;
    if missing > 0 {
        issues.push(Issue {
            attempt: None,
            reason: "Some expected rows have no matching acceptance in the window.",
        });
    }
    Ok(Report {
        passed: issues.is_empty(),
        from: m.from.clone(),
        as_of: m.as_of.clone(),
        target_schema: schema.into(),
        expected,
        accepted,
        missing,
        recovered,
        rejections,
        attempts,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_keys_keep_identity_without_numeric_coercions() {
        for (kind, good, bad) in [
            ("integer", "-100000000000000000000000000000001", "01"),
            ("integer", "0", "-0"),
            ("integer", "12", "+12"),
            ("string", "001", " \t"),
            ("string", "main-account", "main\u{200b}-account"),
            ("date", "2024-02-29", "2026-02-29"),
            ("boolean", "false", "0"),
        ] {
            let spec = Component {
                kind,
                choices: BTreeSet::new(),
            };
            assert!(spec.matches(good));
            assert!(!spec.matches(bad));
        }
        let fields = json!(["category"]);
        let source = json!({"data_contract":{"schema":{"fields":[{"name":"category","type":"string","enum":["north","south"]}]}}});
        let specs = contract(fields.as_array().unwrap(), &source).unwrap();
        assert!(specs[0].matches("south"));
        assert!(!specs[0].matches("east"));
        let mut repeated = source.clone();
        repeated["data_contract"]["schema"]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"category","type":"integer"}));
        assert!(contract(fields.as_array().unwrap(), &repeated).is_err());
    }

    #[test]
    fn current_revisions_need_evidence_by_the_review_day() {
        let review = "2026-03-31";
        let earlier = json!({"recorded_on":review});
        let later = json!({"recorded_on":"2026-04-01"});
        assert!(visible(&earlier, "metric-observation", review));
        assert!(!visible(&later, "metric-observation", review));
        for (slug, field) in [
            ("audience-snapshot", "date"),
            ("channel", "first_synced_at"),
        ] {
            for (at, allowed) in [
                ("2026-04-01T00:30:00+02:00", true),
                ("2026-03-31T23:30:00-03:00", false),
                ("2026-03-30T00:00:00Z", false),
                ("2026-03-31", false),
            ] {
                let target = json!({field:review,"provenance":{"synced_at":at}});
                assert_eq!(visible(&target, slug, review), allowed);
            }
        }
    }
}
