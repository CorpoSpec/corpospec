//! Cross-record rules for ownership, work, spending authority and exact settlements.
use super::commerce::{decimal, divisor};
use super::foundation::Record;

use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn number(v: &Value, key: &str) -> i128 {
    i128::from(v[key].as_i64().unwrap_or_default())
}

fn through<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or("9999-12-31")
}

fn in_window(day: &str, v: &Value, first: &str, last: &str) -> bool {
    text(v, first) <= day && day <= through(v, last)
}

fn same_unit(a: &Value, b: &Value) -> bool {
    a["currency"] == b["currency"] && a["scale"] == b["scale"]
}

/// Resolve both declared ids and physical paths, with ids taking precedence as in layer 3.
/// Canonicalization prevents counting aliases as distinct voters or accounts.
pub(super) struct Index<'a>(HashMap<&'a str, (&'a str, &'a Value)>);

impl<'a> Index<'a> {
    pub(super) fn new(records: &[Record<'a>]) -> Self {
        let mut index = HashMap::new();
        for record in records {
            if let Some(stem) = record
                .path
                .strip_suffix(".yaml")
                .or_else(|| record.path.strip_suffix(".md"))
            {
                index.insert(stem, (record.slug, record.value));
            }
        }
        for record in records {
            if let Some(id) = record.value["id"].as_str() {
                index.insert(id, (record.slug, record.value));
            }
        }
        Self(index)
    }

    pub(super) fn canonical(&self, v: &'a Value, field: &str) -> &'a str {
        self.identity(&v[field])
    }

    pub(super) fn identity(&self, value: &'a Value) -> &'a str {
        let key = value.as_str().unwrap_or_default();
        self.0
            .get(key)
            .and_then(|(_, target)| target["id"].as_str())
            .unwrap_or(key)
    }

    pub(super) fn target(&self, v: &Value, field: &str, slug: &str) -> Option<&'a Value> {
        self.by_ref(&v[field], slug)
    }

    pub(super) fn by_ref(&self, value: &Value, slug: &str) -> Option<&'a Value> {
        self.0
            .get(value.as_str()?)
            .filter(|(kind, _)| *kind == slug)
            .map(|(_, target)| *target)
    }

    pub(super) fn same_entity(&self, a: &'a Value, b: &'a Value) -> bool {
        self.canonical(a, "entity") == self.canonical(b, "entity")
    }

    fn eligible(&self, v: &'a Value, field: &str, day: &str) -> bool {
        self.target(v, field, "person").is_some_and(|person| {
            person["status"] != "planned"
                && (person["status"] != "departed" || !person["end_date"].is_null())
                && in_window(day, person, "start_date", "end_date")
                && (person["employer"].is_null()
                    || self.canonical(person, "employer") == self.canonical(v, "entity"))
        })
    }

    fn valid_scope(&self, mandate: &'a Value) -> bool {
        let outflow = mandate["action"] == "disbursement";
        (mandate["account"].is_null()
            || (outflow
                && self
                    .target(mandate, "account", "cash-account")
                    .is_some_and(|account| {
                        self.same_entity(account, mandate) && same_unit(account, &mandate["limit"])
                    })))
            && (mandate["obligation"].is_null()
                || (outflow
                    && self
                        .target(mandate, "obligation", "agreement-obligation")
                        .is_some_and(|obligation| {
                            self.same_entity(obligation, mandate)
                                && same_unit(&obligation["spending_limit"], &mandate["limit"])
                        })))
    }

    fn decision_matches(&self, v: &'a Value) -> bool {
        let Some(mandate) = self.target(v, "delegation", "delegation") else {
            return false;
        };
        let Some(&(kind, subject)) = self.0.get(text(v, "subject")) else {
            return false;
        };
        let (action, total, execution) = match kind {
            "payroll-batch" => (
                "payroll",
                &subject["employer_cost"],
                text(subject, "pay_date"),
            ),
            "settlement" if subject["direction"] == "outflow" => (
                "disbursement",
                &subject["amount"],
                text(subject, "value_date"),
            ),
            _ => return false,
        };
        let day = text(v, "decided_on");
        let approved = v["outcome"] == "approved";
        self.same_entity(mandate, v)
            && self.same_entity(subject, v)
            && self.canonical(v, "decided_by") == self.canonical(mandate, "delegate")
            && self.canonical(v, "requested_by") != self.canonical(v, "decided_by")
            && self.eligible(v, "requested_by", day)
            && self.eligible(v, "decided_by", day)
            && in_window(day, mandate, "effective_from", "effective_through")
            && (mandate["revoked_on"].is_null() || day < text(mandate, "revoked_on"))
            && ["account", "obligation"].iter().all(|key| {
                mandate[*key].is_null()
                    || self.canonical(mandate, key) == self.canonical(subject, key)
            })
            && mandate["action"] == action
            && day <= execution
            && v["amount"] == *total
            && same_unit(&mandate["limit"], total)
            && number(total, "minor") > 0
            && (!approved
                || (self.canonical(subject, "approval") == text(v, "id")
                    && number(total, "minor") <= number(&mandate["limit"], "minor")))
    }

    fn approved(&self, v: &Value) -> bool {
        self.target(v, "approval", "approval-decision")
            .is_some_and(|d| {
                d["outcome"] == "approved" && self.canonical(d, "subject") == text(v, "id")
            })
    }

    fn covers_obligation(&self, obligation: &Value) -> bool {
        let Some(agreement) = self.target(obligation, "agreement", "contract") else {
            return false;
        };
        let start = text(obligation, "effective_from");
        if agreement["status"] == "draft" || start < text(agreement, "effective_date") {
            return false;
        }
        let limit = &obligation["spending_limit"];
        // Reporting or return duties can survive expiration. Restricted spending
        // needs a positive cap and a documented grant term.
        if limit.is_null() {
            return true;
        }
        // Only a single, unamended total can be compared with an individual
        // spending ceiling. A periodic fee is not a contract lifetime value.
        let face = &agreement["value"];
        if face["frequency"] == "one-time"
            && face["currency"] == limit["currency"]
            && !agreement["amendments"]
                .as_array()
                .is_some_and(|items| items.iter().any(|a| !a["value_change"].is_null()))
        {
            // A common scale keeps sub-minor differences visible and avoids
            // binary rounding when the legacy field is a decimal.
            let factor = 1_000_000_000;
            let ceiling = number(limit, "minor") * (factor / divisor(limit));
            if decimal(&face["amount"], factor).is_none_or(|amount| amount < ceiling) {
                return false;
            }
        }
        number(limit, "minor") > 0
            && (agreement["value"]["currency"].is_null()
                || agreement["value"]["currency"] == limit["currency"])
            && (agreement["status"] == "active"
                || (matches!(text(agreement, "status"), "expired" | "terminated")
                    && !agreement["expiration_date"].is_null()))
            && text(obligation, "due_on") <= through(agreement, "expiration_date")
    }

    fn evidence_matches(&self, obligation: &'a Value) -> bool {
        let mut unique = HashSet::new();
        obligation["evidence"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|item| {
                let Some(key) = item.as_str() else {
                    return false;
                };
                let Some((kind, doc)) = self.0.get(key) else {
                    // Markdown decisions are outside the parsed YAML index.
                    // Layer 3 checks the local file and Layer 5 its contents.
                    return crate::refs::validate_path_ref_shape(key).is_ok()
                        && key
                            .strip_prefix("governance/decisions/")
                            .is_some_and(|name| !name.contains('/'))
                        && unique.insert(key);
                };
                matches!(
                    *kind,
                    "invoice-issued"
                        | "invoice-received"
                        | "bdr"
                        | "resolution"
                        | "audit-evidence"
                        | "regulatory-filing"
                ) && unique.insert(text(doc, "id"))
                    && (doc["entity"].is_null() || self.same_entity(obligation, doc))
            })
    }

    fn matches_bank_transaction(&self, v: &'a Value) -> bool {
        let Some(account) = self.target(v, "account", "cash-account") else {
            return false;
        };
        let Some(posted) = self.target(v, "bank_transaction", "bank-transaction") else {
            return false;
        };
        let amount = &v["amount"];
        let sign = if v["direction"] == "inflow" { 1 } else { -1 };
        !account["registry"].is_null()
            && self.canonical(account, "registry") == self.canonical(posted, "bank_account")
            && account["account_key"] == posted["account_key"]
            && posted["value_date"] == v["value_date"]
            && posted["currency"] == amount["currency"]
            && posted["reference"] == v["statement_reference"]
            && decimal(&posted["amount"], divisor(amount)) == Some(sign * number(amount, "minor"))
    }

    fn registry_matches(&self, v: &'a Value) -> bool {
        if v["registry"].is_null() {
            return true;
        }
        let Some(registry) = self.target(v, "registry", "bank-account") else {
            return false;
        };
        let mut matching = registry["accounts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| {
                if v["account_key"].is_null() {
                    a["name"] == v["name"]
                } else {
                    a["key"] == v["account_key"]
                }
            });
        let Some(account) = matching.next() else {
            return false;
        };
        self.same_entity(v, registry)
            && matching.next().is_none()
            && account["currency"] == v["currency"]
            && (account["opened"].is_null() || account["opened"] == v["opened"])
            && account["closed"] == v["closed"]
            && if v["closed"].is_null() {
                account["status"] == "active"
            } else {
                account["status"] == "inactive"
            }
    }
}

fn payroll_totals(v: &Value) -> bool {
    let gross = number(&v["gross"], "minor");
    number(v, "recipient_count") > 0
        && gross > 0
        && [
            "deductions",
            "net",
            "employer_contributions",
            "employer_cost",
        ]
        .iter()
        .all(|field| same_unit(&v["gross"], &v[*field]) && number(&v[*field], "minor") >= 0)
        && gross - number(&v["deductions"], "minor") == number(&v["net"], "minor")
        && gross + number(&v["employer_contributions"], "minor")
            == number(&v["employer_cost"], "minor")
}

/// Only direct interests active on the same day participate in cycle checks.
/// Iterative traversal avoids recursion through user-supplied ownership graphs.
fn reaches<'a>(edges: &HashMap<&'a str, HashSet<&'a str>>, start: &'a str, target: &str) -> bool {
    let mut pending = vec![start];
    let mut visited = HashSet::new();
    while let Some(next) = pending.pop() {
        if next == target {
            return true;
        }
        if visited.insert(next)
            && let Some(owners) = edges.get(next)
        {
            pending.extend(owners.iter().copied());
        }
    }
    false
}

fn windows<'a>(records: &[Record<'a>], index: &Index<'a>, errors: &mut Vec<String>) {
    let mut events = Vec::new();
    for (i, record) in records.iter().enumerate() {
        if !matches!(record.slug, "ownership-link" | "work-assignment") {
            continue;
        }
        let start = text(record.value, "effective_from");
        let end = through(record.value, "effective_through");
        if start <= end {
            events.push((start, false, i));
            events.push((end, true, i));
        }
    }
    // Starts sort before ends. A transition on the same day would overlap.
    events.sort_unstable();
    let mut interests = HashMap::<_, (i128, i128)>::new();
    let mut edges = HashMap::<_, HashSet<_>>::new();
    let mut assigned = HashMap::<_, i128>::new();
    for (_, ended, i) in events {
        let r = &records[i];
        let v = r.value;
        let entity = index.canonical(v, "entity");
        let sign = if ended { -1 } else { 1 };
        if r.slug == "work-assignment" {
            let person = index.canonical(v, "person");
            let allocation = assigned.entry((entity, person)).or_default();
            *allocation += sign * number(v, "allocation_bps");
            if !ended && *allocation > 10000 {
                errors.push(format!(
                    "Layer 4: {} work allocation exceeds 100% for the person and entity.",
                    r.path
                ));
            }
            continue;
        }
        let holder = index.canonical(v, "holder");
        let (economic, voting) = interests.entry(entity).or_default();
        *economic += sign * number(v, "economic_bps");
        *voting += sign * number(v, "voting_bps");
        if ended {
            if let Some(owners) = edges.get_mut(entity) {
                owners.remove(holder);
            }
            continue;
        }
        if *economic > 10000 || *voting > 10000 {
            errors.push(format!(
                "Layer 4: {} concurrent voting or economic interests exceed 100%.",
                r.path
            ));
        }
        if reaches(&edges, holder, entity) {
            errors.push(format!(
                "Layer 4: {} creates a concurrent ownership cycle.",
                r.path
            ));
        }
        if !edges.entry(entity).or_default().insert(holder) {
            errors.push(format!(
                "Layer 4: {} ownership periods overlap for this holder and entity.",
                r.path
            ));
        }
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    // Keep both ledger names even when a policy ID shadows a ledger's filename.
    let ledger_names: HashSet<_> = records
        .iter()
        .filter(|r| r.slug == "leave")
        .flat_map(|r| [r.path.strip_suffix(".yaml"), r.value["id"].as_str()])
        .flatten()
        .collect();
    let mut accounts = HashSet::new();
    let mut statements = HashSet::new();
    let mut bank_links = HashSet::new();
    let mut spending = HashMap::<_, i128>::new();
    windows(records, &index, errors);
    for record in records {
        let v = record.value;
        let mut problem =
            |message: &str| errors.push(format!("Layer 4: {} {message}.", record.path));
        let start = text(v, "effective_from");
        if matches!(
            record.slug,
            "ownership-link" | "work-assignment" | "leave-policy" | "delegation"
        ) && start > through(v, "effective_through")
        {
            problem("effective date range is reversed");
        }
        match record.slug {
            "ownership-link" => {
                if number(v, "economic_bps") == 0 && number(v, "voting_bps") == 0 {
                    problem("ownership must grant economic or voting rights");
                }
            }
            "work-assignment" => {
                if !v["manager"].is_null()
                    && index.canonical(v, "manager") == index.canonical(v, "person")
                {
                    problem("work assignment cannot name a person as their own manager");
                }
                if let Some(person) = index.target(v, "person", "person")
                    && (!index.eligible(v, "person", start)
                        || through(v, "effective_through") > through(person, "end_date"))
                {
                    problem("work assignment falls outside the person's employment");
                }
            }
            "leave" => {
                // Requests retain their duration when cancelled. A ledger balance
                // can be negative, but a request cannot reverse another entry.
                let entries = v["entries"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                if entries.iter().any(|entry| {
                    super::workforce_entry::day(entry, "date").is_err()
                        || entry["days"].as_f64().is_none_or(|days| days <= 0.0)
                }) {
                    problem(
                        "each leave entry needs a valid start date and a positive duration in days",
                    );
                }
                if ledger_names.contains(text(v, "policy")) {
                    problem(
                        "leave ledger cannot serve as a policy. Reference a leave policy instead",
                    );
                    continue;
                }
                // Older company-defined policies remain possible. Only new, mapped policies
                // carry a machine-checkable period and leave type.
                if let Some(policy) = index.target(v, "policy", "leave-policy")
                    && (entries.iter().any(|entry| {
                        entry["leave_type"] != policy["leave_type"]
                            || !in_window(
                                text(entry, "date"),
                                policy,
                                "effective_from",
                                "effective_through",
                            )
                    }) || index.target(v, "person", "person").is_some_and(|person| {
                        !person["employer"].is_null()
                            && index.canonical(person, "employer")
                                != index.canonical(policy, "entity")
                    }))
                {
                    problem("leave policy does not cover the person, date or type");
                }
            }
            "payroll-batch" => {
                if !payroll_totals(v) {
                    problem(
                        "payroll totals require one unit, gross less deductions equals net and gross plus contributions equals cost",
                    );
                }
                if text(v, "period_start") > text(v, "period_end")
                    || text(v, "pay_date") < text(v, "period_start")
                {
                    problem("payroll period or pay date is out of order");
                }
                if (v["status"] == "draft" && !v["approval"].is_null())
                    || (v["status"] != "draft" && !index.approved(v))
                {
                    problem("payroll approval must match the batch and its status");
                }
            }
            "delegation" => {
                if index.canonical(v, "grantor") == index.canonical(v, "delegate")
                    || !index.valid_scope(v)
                    || !index.eligible(v, "grantor", start)
                    || !index.eligible(v, "delegate", start)
                    || number(&v["limit"], "minor") <= 0
                    || (!v["revoked_on"].is_null()
                        && !in_window(
                            text(v, "revoked_on"),
                            v,
                            "effective_from",
                            "effective_through",
                        ))
                {
                    problem("invalid delegation members, limit or revocation date");
                }
            }
            "approval-decision" => {
                if !index.decision_matches(v) {
                    problem(
                        "approval decision must match a current independent mandate, subject, unit and amount",
                    );
                }
            }
            "cash-account" => {
                let name = text(v, "name");
                if name.trim().is_empty()
                    || name.trim() != name
                    || !accounts.insert((index.canonical(v, "entity"), name))
                {
                    problem("cash account name must be nonblank, trimmed and unique per entity");
                }
                if text(v, "opened") > through(v, "closed") || !index.registry_matches(v) {
                    problem("cash account dates or registry match are invalid");
                }
            }
            "settlement" => {
                let amount = &v["amount"];
                let day = text(v, "value_date");
                let reference = text(v, "statement_reference");
                if reference.trim().is_empty()
                    || reference.trim() != reference
                    || !statements.insert((index.canonical(v, "account"), reference))
                {
                    problem(
                        "statement reference must be nonblank, trimmed and unique within the account",
                    );
                }
                if number(amount, "minor") <= 0
                    || !index.target(v, "account", "cash-account").is_some_and(|a| {
                        index.same_entity(a, v)
                            && same_unit(a, amount)
                            && in_window(day, a, "opened", "closed")
                    })
                {
                    problem(
                        "settlement requires a positive amount and an open account with matching entity and unit",
                    );
                }
                if !v["bank_transaction"].is_null()
                    && (!bank_links.insert(index.canonical(v, "bank_transaction"))
                        || !index.matches_bank_transaction(v))
                {
                    problem(
                        "linked bank transaction must be unique and match registry, reference, value date, currency and signed amount",
                    );
                }
                if v["direction"] == "inflow" {
                    if !v["approval"].is_null() || !v["obligation"].is_null() {
                        problem("an inflow cannot use an outflow mandate or spending limit");
                    }
                } else if !index.approved(v) {
                    problem("outflow requires approval of this settlement");
                }
                if !v["obligation"].is_null() {
                    let Some(obligation) = index.target(v, "obligation", "agreement-obligation")
                    else {
                        problem("missing spending limit");
                        continue;
                    };
                    let limit = &obligation["spending_limit"];
                    let charged = spending.entry(text(obligation, "id")).or_default();
                    *charged += number(amount, "minor");
                    if !index.same_entity(v, obligation)
                        || !same_unit(limit, amount)
                        || !in_window(day, obligation, "effective_from", "due_on")
                        || day > through(obligation, "closed_on")
                        || *charged > number(limit, "minor")
                    {
                        problem(
                            "settlement outside the contractual period, entity, unit or cumulative spending limit",
                        );
                    }
                }
            }
            "agreement-obligation" => {
                if text(v, "requirement").trim().is_empty()
                    || start > text(v, "due_on")
                    || !index.covers_obligation(v)
                {
                    problem(
                        "obligation requires an effective agreement, valid dates and a positive limit within any comparable one-time contract value",
                    );
                }
                if !index.evidence_matches(v) {
                    problem(
                        "obligation evidence must resolve to distinct records for the same entity",
                    );
                }
                let closed = text(v, "closed_on");
                if (v["status"] == "open" && !closed.is_empty())
                    || (v["status"] != "open"
                        && (closed < start
                            || !v["evidence"]
                                .as_array()
                                .is_some_and(|items| !items.is_empty())))
                {
                    problem(
                        "closed obligations require a closure date and evidence, open ones cannot have a closure date",
                    );
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn problems(rows: &[(&str, Value)]) -> Vec<String> {
        let records: Vec<_> = rows
            .iter()
            .map(|(slug, value)| Record {
                slug,
                path: "example.yaml",
                value,
            })
            .collect();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    fn check(rows: &[(&str, Value)]) {
        let issues = problems(rows);
        assert!(issues.is_empty(), "{issues:?}");
    }

    fn fails(rows: &[(&str, Value)], fragment: &str) {
        let issues = problems(rows);
        assert!(
            issues.iter().any(|message| message.contains(fragment)),
            "{issues:?}"
        );
    }

    fn link(company: &str, owner: &str, first: &str, last: &str, share: u16) -> Value {
        json!({"id": format!("{company}-{owner}"), "entity": company, "holder": owner,
            "economic_bps": share, "voting_bps": share, "effective_from":first, "effective_through":last})
    }

    #[test]
    fn ownership_checks_concurrent_interests_and_cycles_only_when_active() {
        let mut rows = [
            (
                "ownership-link",
                link("a", "b", "2025-01-01", "2025-06-30", 8000),
            ),
            (
                "ownership-link",
                link("b", "c", "2025-01-01", "2025-12-31", 9000),
            ),
            (
                "ownership-link",
                link("c", "a", "2025-07-01", "2025-12-31", 8000),
            ),
            (
                "ownership-link",
                link("a", "d", "2025-04-01", "2025-09-30", 2000),
            ),
        ];
        check(&rows);
        rows[2].1["effective_from"] = json!("2025-06-30");
        fails(&rows, "ownership cycle");
        rows[3].1["voting_bps"] = json!(2001);
        fails(&rows, "100%");
        rows[3].1["holder"] = json!("b");
        fails(&rows, "overlap");
    }

    #[test]
    fn extension_records_match_real_assignments_and_leave_dates() {
        let mut rows = [
            (
                "work-assignment",
                json!({"id":"x","entity":"a","person":"p","role":"r","allocation_bps":6000,
                                        "effective_from":"2026-01-01","effective_through":"2026-06-30"}),
            ),
            (
                "work-assignment",
                json!({"id":"y","entity":"a","person":"p","role":"s","allocation_bps":4000,
                                        "effective_from":"2026-05-01"}),
            ),
            (
                "leave-policy",
                json!({"id":"l","entity":"a","leave_type":"vacation","effective_from":"2026-02-01",
                                    "paid_bps":10000,"annual_minutes":9600}),
            ),
            (
                "leave",
                json!({"person":"p","policy":"l","entries":[{"date":"2026-03-01","leave_type":"vacation","days":1}]}),
            ),
        ];
        check(&rows);
        rows[1].1["allocation_bps"] = json!(4001);
        fails(&rows, "allocation");
        rows[3].1["entries"][0]["date"] = json!("2026-01-30");
        fails(&rows, "leave policy");
    }

    #[test]
    fn leave_entries_need_positive_days_and_real_dates_with_or_without_typed_policy() {
        for policy in ["people/policies/flexible", "people/leave/policies/paid"] {
            let mut rows = [
                (
                    "leave-policy",
                    json!({
                        "id":"people/leave/policies/paid","leave_type":"vacation",
                        "effective_from":"2024-02-29","effective_through":"2024-02-29"
                    }),
                ),
                (
                    "leave",
                    json!({
                        "policy":policy,"balance_days":-0.5,
                        "entries":[
                            {"date":"2024-02-29","days":0.5,"leave_type":"vacation","status":"taken"},
                            {"date":"2024-02-29","days":0.5,"leave_type":"vacation","status":"cancelled"}
                        ]
                    }),
                ),
            ];
            check(&rows);
            for days in [0.0, -0.5] {
                rows[1].1["entries"][1]["days"] = json!(days);
                fails(&rows, "positive duration");
            }
            rows[1].1["entries"][1]["days"] = json!(0.5);
            for date in ["0000-01-01", "2025-02-29", "2024-2-29"] {
                rows[1].1["entries"][1]["date"] = json!(date);
                fails(&rows, "valid start date");
            }
        }
    }

    #[test]
    fn leave_ledgers_cannot_supply_a_policy() {
        let mut rows = [
            (
                "leave",
                json!({"id":"ledger/first", "policy":"people/policies/flexible"}),
            ),
            (
                "leave",
                json!({"id":"ledger/second", "policy":"people/policies/flexible"}),
            ),
        ];
        check(&rows);
        for target in ["ledger/first", "ledger/second"] {
            rows[0].1["policy"] = json!(target);
            fails(&rows, "leave ledger cannot serve as a policy");
        }
        rows[1].1["policy"] = json!("ledger/first");
        assert_eq!(problems(&rows).len(), 2);
    }

    #[test]
    fn leave_policy_id_cannot_shadow_a_ledger_filename() {
        let ledger = json!({"id":"ledger/first", "policy":"people/leave/first"});
        let policy = json!({"id":"people/leave/first", "effective_from":"2026-01-01"});
        let records = [
            Record {
                slug: "leave",
                path: "people/leave/first.yaml",
                value: &ledger,
            },
            Record {
                slug: "leave-policy",
                path: "people/leave/policies/paid.yaml",
                value: &policy,
            },
        ];
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("leave ledger cannot serve as a policy"));
    }

    #[test]
    fn payroll_uses_widened_integer_arithmetic_and_shared_unit() {
        let mut rows = [(
            "payroll-batch",
            json!({
              "id":"x","entity":"a","period_start":"2026-03-01","period_end":"2026-03-31",
              "pay_date":"2026-03-31","recipient_count":2,"status":"draft",
              "gross":money(10000),"deductions":money(4000),"net":money(6000),
              "employer_contributions":money(3000),"employer_cost":money(13000)
            }),
        )];
        check(&rows);
        rows[0].1["employer_cost"]["scale"] = json!(3);
        fails(&rows, "payroll totals");
        rows[0].1["employer_cost"] = money(i64::MAX);
        rows[0].1["employer_contributions"] = money(i64::MAX);
        fails(&rows, "payroll totals");
        rows[0].1["status"] = json!("paid");
        fails(&rows, "approval");
    }

    fn money(n: i64) -> Value {
        json!({"currency":"USD","minor":n,"scale":2})
    }

    fn payment() -> Vec<(&'static str, Value)> {
        vec![
            (
                "cash-account",
                json!({"id":"account","entity":"a","opened":"2025-01-01","currency":"USD","scale":2,"name":"Checking","registry":"registry"}),
            ),
            (
                "delegation",
                json!({"id":"mandate","entity":"a","grantor":"owner","delegate":"reviewer","action":"disbursement","account":"account","obligation":"survey",
                "effective_from":"2026-01-01","effective_through":"2026-03-31","limit":money(100)}),
            ),
            (
                "settlement",
                json!({"id":"payment","entity":"a","account":"account","statement_reference":"R1","value_date":"2026-03-10",
                "direction":"outflow","amount":money(100),"approval":"decision","obligation":"survey"}),
            ),
            (
                "approval-decision",
                json!({"id":"decision","entity":"a","subject":"payment","outcome":"approved","delegation":"mandate",
                "amount":money(100),"requested_by":"requester","decided_by":"reviewer","decided_on":"2026-03-08"}),
            ),
            (
                "agreement-obligation",
                json!({"id":"survey","agreement":"contract","entity":"a","owner":"owner","requirement":"Survey",
                "effective_from":"2026-01-01","due_on":"2026-12-31","status":"open","spending_limit":money(150)}),
            ),
            (
                "contract",
                json!({"id":"contract","status":"active","effective_date":"2026-01-01","expiration_date":"2026-12-31"}),
            ),
            (
                "bank-account",
                json!({"id":"registry","entity":"a","accounts":[{"name":"Checking","currency":"USD","status":"active","opened":"2025-01-01"}]}),
            ),
            ("person", json!({"id":"owner"})),
            ("person", json!({"id":"reviewer"})),
            ("person", json!({"id":"requester"})),
        ]
    }

    #[test]
    fn settlement_needs_an_independent_current_approval_of_that_outflow() {
        check(&payment());
        for (index, field, change) in [
            (1, "action", json!("payroll")),
            (1, "grantor", json!("reviewer")),
            (1, "limit", money(99)),
            (1, "revoked_on", json!("2026-03-08")),
            (1, "effective_through", json!("2026-03-07")),
            (1, "entity", json!("b")),
            (2, "approval", Value::Null),
            (2, "obligation", Value::Null),
            (2, "direction", json!("inflow")),
            (3, "decided_by", json!("requester")),
            (3, "requested_by", json!("reviewer")),
            (3, "outcome", json!("rejected")),
            (3, "subject", json!("survey")),
            (3, "decided_on", json!("2026-03-11")),
            (3, "amount", money(101)),
            (8, "end_date", json!("2026-02-28")),
            (8, "status", json!("planned")),
        ] {
            let mut rows = payment();
            rows[index].1[field] = change;
            assert!(!problems(&rows).is_empty(), "accepted {index}.{field}");
        }
    }

    #[test]
    fn a_second_valid_account_does_not_inherit_spending_authority() {
        let mut rows = payment();
        rows.push((
            "cash-account",
            json!({"id":"other","entity":"a","opened":"2025-01-01",
            "currency":"USD","scale":2,"name":"Reserve"}),
        ));
        check(&rows);
        rows[2].1["account"] = json!("other");
        fails(&rows, "approval decision");
        rows[1].1["account"] = json!("other");
        check(&rows);
    }

    #[test]
    fn a_rejected_request_cannot_authorize_a_paid_batch() {
        let mut rows = payment();
        rows[1].1["action"] = json!("payroll");
        rows[1].1["account"] = Value::Null;
        rows[1].1["obligation"] = Value::Null;
        rows[2] = (
            "payroll-batch",
            json!({
                "id":"payment","entity":"a","status":"draft","recipient_count":1,
                "period_start":"2026-03-01","period_end":"2026-03-15","pay_date":"2026-03-16",
                "gross":money(80),"deductions":money(30),"net":money(50),
                "employer_contributions":money(20),"employer_cost":money(100)
            }),
        );
        rows[3].1["outcome"] = json!("rejected");
        check(&rows);
        rows[2].1["status"] = json!("paid");
        rows[2].1["approval"] = json!("decision");
        fails(&rows, "payroll approval");
        rows[3].1["outcome"] = json!("approved");
        check(&rows);
        rows[3].1["amount"] = money(50);
        fails(&rows, "approval decision");
    }

    #[test]
    fn scope_of_account_and_obligation_is_checked() {
        for (index, field, change) in [
            (0, "opened", json!("2026-03-11")),
            (0, "closed", json!("2026-03-09")),
            (0, "currency", json!("CAD")),
            (0, "scale", json!(0)),
            (0, "name", json!("Unknown")),
            (2, "statement_reference", json!(" ")),
            (4, "status", json!("waived")),
            (4, "effective_from", json!("2026-03-11")),
            (4, "due_on", json!("2026-03-09")),
            (4, "spending_limit", money(99)),
            (4, "entity", json!("b")),
            (6, "entity", json!("b")),
        ] {
            let mut rows = payment();
            rows[index].1[field] = change;
            assert!(!problems(&rows).is_empty(), "accepted {index}.{field}");
        }
        let mut rows = payment();
        rows[6].1["accounts"] = json!([rows[6].1["accounts"][0], rows[6].1["accounts"][0]]);
        fails(&rows, "registry");
    }

    #[test]
    fn spending_stays_in_term_even_if_reporting_outlives_the_agreement() {
        let mut rows = payment();
        rows[5].1["status"] = json!("draft");
        fails(&rows, "effective agreement");
        rows[5].1["status"] = json!("expired");
        rows[5].1["expiration_date"] = json!("2026-03-09");
        fails(&rows, "effective agreement");
        rows[5].1["expiration_date"] = json!("2026-03-10");
        rows[4].1["due_on"] = json!("2026-03-10");
        check(&rows);
        rows.push((
            "agreement-obligation",
            json!({
                "id":"report","entity":"a","agreement":"contract","owner":"owner",
                "requirement":"Submit a final survey map","status":"satisfied",
                "effective_from":"2026-03-11","due_on":"2026-03-20","closed_on":"2026-03-15",
                "evidence":["invoice"]
            }),
        ));
        rows.push(("invoice-received", json!({"id":"invoice","entity":"a"})));
        check(&rows);
        rows[11].1["entity"] = json!("b");
        fails(&rows, "obligation evidence");
        rows[10].1["evidence"] = json!([]);
        fails(&rows, "closure date");
    }

    #[test]
    fn inbound_receipts_do_not_require_or_consume_spending_authority() {
        let mut rows = payment();
        rows[2].1["direction"] = json!("inflow");
        rows[2].1["approval"] = Value::Null;
        rows[2].1["obligation"] = Value::Null;
        rows.remove(3);
        check(&rows);
        rows[2].1["amount"] = money(-1);
        fails(&rows, "positive amount");
    }

    #[test]
    fn markdown_decisions_are_admissible_distinct_evidence() {
        let mut rows = payment();
        let key = "governance/decisions/0001-marsh-award";
        rows[4].1["evidence"] = json!([key]);
        check(&rows);
        rows[4].1["evidence"] = json!([key, key]);
        fails(&rows, "obligation evidence");
        for wrong in [
            "local/decision",
            "governance/decisions/../other",
            "governance/decisions/sub/decision",
        ] {
            rows[4].1["evidence"] = json!([wrong]);
            fails(&rows, "obligation evidence");
        }
    }

    #[test]
    fn single_contract_value_caps_each_unamended_spending_limit() {
        let mut rows = payment();
        rows[5].1["value"] = json!({"frequency":"one-time", "amount":1.50, "currency":"USD"});
        check(&rows);
        for value in [1.49, 1.499, -1.5] {
            rows[5].1["value"]["amount"] = json!(value);
            fails(&rows, "one-time contract value");
        }
        rows[5].1["value"]["amount"] = json!(1.49);
        rows[5].1["value"]["frequency"] = json!("monthly");
        check(&rows);
        rows[5].1["value"]["frequency"] = json!("one-time");
        rows[5].1["amendments"] = json!([{"date":"2026-01-15","value_change":0.25}]);
        check(&rows);
    }

    #[test]
    fn bank_keys_distinguish_same_name_accounts_and_survive_renames() {
        let mut rows = payment();
        rows[0].1["account_key"] = json!("primary");
        rows[0].1["name"] = json!("Checking for payroll");
        rows[6].1["accounts"][0]["key"] = json!("primary");
        let mut other = rows[6].1["accounts"][0].clone();
        other["key"] = json!("backup");
        rows[6].1["accounts"].as_array_mut().unwrap().push(other);
        rows[2].1["bank_transaction"] = json!("entry");
        rows.push((
            "bank-transaction",
            json!({"id":"entry","bank_account":"registry","account_key":"primary","currency":"USD",
            "reference":"R1","amount":-1.00,"value_date":"2026-03-10"}),
        ));
        check(&rows);
        rows[10].1["account_key"] = json!("backup");
        fails(&rows, "linked bank transaction");
    }

    #[test]
    fn explicit_bank_link_checks_exact_signed_amount_and_statement_identity() {
        let mut rows = payment();
        rows[2].1["bank_transaction"] = json!("entry");
        rows.push((
            "bank-transaction",
            json!({"id":"entry","bank_account":"registry","currency":"USD",
            "reference":"R1","amount":-1.00,"value_date":"2026-03-10"}),
        ));
        check(&rows);
        for (key, value) in [
            ("amount", json!(-1.01)),
            ("amount", json!(-1.001)),
            ("amount", json!(1)),
            ("currency", json!("CAD")),
            ("value_date", json!("2026-03-09")),
            ("bank_account", json!("other")),
            ("reference", json!("other")),
        ] {
            let mut copy = rows.clone();
            copy[10].1[key] = value;
            fails(&copy, "linked bank transaction");
        }
        rows[2].1["direction"] = json!("inflow");
        rows[2].1["approval"] = Value::Null;
        rows[2].1["obligation"] = Value::Null;
        rows[10].1["amount"] = json!(1.00);
        rows.remove(3);
        check(&rows);
        rows.push(rows[2].clone());
        rows[10].1["id"] = json!("another-payment");
        fails(&rows, "linked bank transaction");
    }

    #[test]
    fn separate_authorizations_do_not_override_a_shared_ceiling() {
        let mut rows = payment();
        for i in [2, 3] {
            rows.push(rows[i].clone());
        }
        rows[10].1["id"] = json!("payment2");
        rows[10].1["approval"] = json!("decision2");
        rows[11].1["id"] = json!("decision2");
        rows[11].1["subject"] = json!("payment2");
        fails(&rows, "statement reference");
        rows[10].1["statement_reference"] = json!("R2");
        fails(&rows, "spending limit");
        rows[4].1["spending_limit"] = money(200);
        check(&rows);
    }
}
