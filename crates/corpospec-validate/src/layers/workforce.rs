//! Personnel controls use the employing entity at the time of service. A
//! person's current employer alone cannot describe transfers or concurrent jobs.
use super::{
    commerce::{decimal, divisor},
    foundation::Record,
    organization::Index,
    stock::visible_label,
};
use corpospec_types::performance_review::PerformanceRating;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn number(v: &Value, field: &str) -> i64 {
    v[field].as_i64().unwrap_or_default()
}

fn through<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or("9999-12-31")
}

/// Inclusive directory service window for an action on a recorded day.
/// An employer reference, when required, is checked by the caller.
pub(super) fn serves(person: &Value, day: &str) -> bool {
    let serving = match text(person, "status") {
        "active" | "on-leave" => true,
        "departed" => person["end_date"].is_string(),
        _ => false,
    };
    serving && text(person, "start_date") <= day && day <= through(person, "end_date")
}

struct Span<'a> {
    first: &'a str,
    last: &'a str,
    // A stated last day is inclusive. A successor takes over on its first
    // day, including in a chain of same-day amendments.
    replaced_on: Option<&'a str>,
}

type Spans<'a> = HashMap<(&'a str, &'a str), Vec<Span<'a>>>;

struct Service<'a> {
    spans: Spans<'a>,
    sole_entity: Option<&'a str>,
}

fn service<'a>(records: &[Record<'a>], index: &Index<'a>, errors: &mut Vec<String>) -> Service<'a> {
    let mut entities = records
        .iter()
        .filter(|r| r.slug == "entity")
        .map(|r| text(r.value, "id"));
    let sole_entity = entities.next().filter(|_| entities.next().is_none());
    let mut ends = HashMap::new();
    let mut replacements = HashMap::new();
    for r in records {
        let v = r.value;
        if r.slug == "termination"
            && ends
                .insert(index.canonical(v, "contract"), text(v, "effective_date"))
                .is_some()
        {
            errors.push(format!(
                "Layer 4: {} record only one termination per contract.",
                r.path
            ));
        }
        if r.slug == "employment-contract" && !v["superseded_by"].is_null() {
            replacements.insert(text(v, "id"), index.canonical(v, "superseded_by"));
        }
    }

    let mut spans = Spans::new();
    for r in records {
        let v = r.value;
        let span = match r.slug {
            "employment-contract" => {
                // Consume each edge once, including chains of same-day amendments.
                let id = text(v, "id");
                let mut next = id;
                let mut chain = HashSet::from([id]);
                while let Some(successor) = replacements.remove(next) {
                    if !chain.insert(successor) {
                        errors.push(format!(
                            "Layer 4: {} break the contract successor cycle.",
                            r.path
                        ));
                        break;
                    }
                    next = successor;
                }
                if v["status"] == "draft" {
                    continue;
                }
                let end = ends
                    .get(id)
                    .copied()
                    .unwrap_or("9999-12-31")
                    .min(through(v, "end_date"));
                let replaced_on = index
                    .target(v, "superseded_by", "employment-contract")
                    .filter(|next| next["status"] != "draft")
                    .and_then(|next| next["start_date"].as_str());
                if !ends.contains_key(id)
                    && v["end_date"].is_null()
                    && (v["status"] == "terminated"
                        || (v["status"] == "superseded" && replaced_on.is_none()))
                {
                    errors.push(format!(
                        "Layer 4: {} supply a last day or termination, or link a non-draft successor for a superseded contract.",
                        r.path
                    ));
                }
                Span {
                    first: text(v, "start_date"),
                    last: end,
                    replaced_on,
                }
            }
            "work-assignment" => Span {
                first: text(v, "effective_from"),
                last: through(v, "effective_through"),
                replaced_on: None,
            },
            _ => continue,
        };
        spans
            .entry((index.canonical(v, "person"), index.canonical(v, "entity")))
            .or_default()
            .push(span);
    }
    Service { spans, sole_entity }
}

// An existing directory record can be sufficient for a small employer. A
// historical contract or assignment can independently establish service.
fn eligible<'a>(
    index: &Index<'a>,
    service: &Service<'a>,
    row: &'a Value,
    period: &'a Value,
) -> bool {
    let Some(person) = index.target(row, "person", "person") else {
        return false;
    };
    let entity = index.canonical(period, "entity");
    let limit = text(period, "period_end").min(through(row, "completed_at"));
    let overlaps = |span: &Span<'_>| {
        let day = span.first.max(text(period, "period_start"));
        day <= limit.min(span.last) && span.replaced_on.is_none_or(|next| day < next)
    };
    if let Some(spans) = service.spans.get(&(index.canonical(row, "person"), entity)) {
        return spans.iter().any(overlaps);
    }
    let employer = if person["employer"].is_null() {
        service.sole_entity
    } else {
        Some(index.canonical(person, "employer"))
    };
    person["status"] != "planned"
        && (person["status"] != "departed" || !person["end_date"].is_null())
        && employer == Some(entity)
        && overlaps(&Span {
            first: text(person, "start_date"),
            last: through(person, "end_date"),
            replaced_on: None,
        })
}

fn calibrated(v: &Value) -> bool {
    let rating = |field: &str| serde_json::from_value::<PerformanceRating>(v[field].clone());
    let (Ok(before), Ok(after)) = (rating("manager_rating"), rating("final_rating")) else {
        return false;
    };
    match text(v, "calibration_outcome") {
        "confirmed" | "no_calibration" => after == before,
        "raised_in_calibration" => after > before,
        "lowered_in_calibration" => after < before,
        _ => false,
    }
}

fn cycle<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if text(v, "name").trim().is_empty() || text(v, "period_start") > text(v, "period_end") {
        fail("supply a cycle name and an ordered assessment period");
    }
    // Deadlines are targets. Recording a late review is legitimate.
    let deadlines = [
        "period_start",
        "self_review_deadline",
        "manager_review_deadline",
        "calibration_deadline",
    ];
    if deadlines.windows(2).any(|p| text(v, p[0]) > text(v, p[1])) {
        fail("order the self, manager and calibration deadlines");
    }
    if !v["comp_pool_ref"].is_null()
        && !index
            .target(v, "comp_pool_ref", "compensation-history")
            .is_some_and(|pool| index.same_entity(pool, v))
    {
        fail("the compensation record must belong to this cycle's entity");
    }
}

fn review<'a>(
    index: &Index<'a>,
    service: &Service<'a>,
    v: &'a Value,
    seen: &mut HashSet<(&'a str, &'a str)>,
    fail: &mut impl FnMut(&str),
) {
    let Some(parent) = index.target(v, "cycle", "performance-review-cycle") else {
        return fail("link a registered review cycle");
    };
    if !matches!(
        text(parent, "status"),
        "open" | "calibration_in_progress" | "closed"
    ) {
        fail("the cycle status must allow completed reviews");
    }
    if text(v, "completed_at") < text(parent, "period_start") {
        fail("completion cannot precede the review period or service");
    }
    if text(v, "retention_until") < text(v, "completed_at") {
        fail("retention cannot end before completion");
    }
    if !eligible(index, service, v, parent) {
        fail("confirm employment in the cycle entity during the assessment period");
    }
    let person = index.canonical(v, "person");
    if !seen.insert((index.canonical(v, "cycle"), person)) {
        fail("record at most one review per person and cycle");
    }
    let mut participants = HashSet::from([person]);
    if !participants.insert(index.canonical(v, "manager"))
        || index.target(v, "manager", "person").is_none()
        || rows(&v["peer_inputs"]).iter().any(|peer| {
            !participants.insert(index.canonical(peer, "reviewer"))
                || index.target(peer, "reviewer", "person").is_none()
                || text(peer, "relationship").trim().is_empty()
                || text(peer, "feedback_summary").trim().is_empty()
        })
    {
        fail("use distinct people for the subject, manager and each documented peer input");
    }
    if !calibrated(v) {
        fail("calibration outcome contradicts the manager and final ratings");
    }
}

fn termination<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    let Some(contract) = index.target(v, "contract", "employment-contract") else {
        return fail("link a registered employment contract");
    };
    let end = text(v, "effective_date");
    if !index.same_entity(v, contract)
        || index.canonical(v, "person") != index.canonical(contract, "person")
        || contract["status"] == "draft"
        || end < text(contract, "start_date")
        || end > through(contract, "end_date")
    {
        fail("match the contract's entity, person and service dates");
    }
    if text(v, "notice_date") > end || text(v, "retention_until") < end {
        fail("issue notice by the last day and retain the record through that day");
    }
    if v["kind"] == "fixed_term_end"
        && (contract["term"] != "fixed_term" || text(contract, "end_date") != end)
    {
        fail("a fixed-term expiry must match the end of the fixed-term contract");
    }
    if !v["works_council_record"].is_null()
        && !index
            .target(v, "works_council_record", "works-council")
            .is_some_and(|c| index.same_entity(c, v) && text(c, "elected_on") <= end)
    {
        fail("link a council elected for this entity by the employee's last day");
    }
}

fn contract<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    let start = text(v, "start_date");
    let end = through(v, "end_date");
    if (v["term"] == "fixed_term" && v["end_date"].is_null())
        || end < start
        || v["probation_end"]
            .as_str()
            .is_some_and(|day| day < start || day > end)
    {
        fail("check the contract term and probation dates, including a fixed end where required");
    }
    if through(v, "retention_until") < start
        || v["end_date"]
            .as_str()
            .is_some_and(|day| through(v, "retention_until") < day)
    {
        fail("retention must cover the stated contract term");
    }
    if !v["weekly_hours"]
        .as_f64()
        .is_some_and(|h| (0.0..=168.0).contains(&h))
    {
        fail("weekly hours must fit within a seven-day week");
    }
    if !v["superseded_by"].is_null()
        && !index
            .target(v, "superseded_by", "employment-contract")
            .is_some_and(|next| {
                next["id"] != v["id"]
                    && index.canonical(v, "person") == index.canonical(next, "person")
                    && text(next, "start_date") >= start
            })
    {
        fail("a successor contract must be distinct and continue the same person's service");
    }
}

// Convert the legacy decimal monetary amounts exactly at the batch's
// declared scale. No epsilon tolerance, rounding or floating point sums.
fn statement(v: &Value, batch: &Value) -> Option<[i128; 5]> {
    let unit = &batch["gross"];
    let amount = |m: &Value| {
        let n = decimal(&m["amount"], divisor(unit))?;
        (m["currency"] == unit["currency"] && n >= 0).then_some(n)
    };
    let sum = |field: &str| {
        v[field]
            .as_array()?
            .iter()
            .try_fold(0i128, |acc, line| acc.checked_add(amount(&line["amount"])?))
    };
    let gross = amount(&v["gross"])?;
    let deductions = sum("deductions")?;
    let net = amount(&v["net"])?;
    let contributions = sum("employer_contributions")?;
    let cost = amount(&v["total_employer_cost"])?;
    (gross - deductions == net && gross.checked_add(contributions)? == cost).then_some([
        gross,
        deductions,
        net,
        contributions,
        cost,
    ])
}

#[derive(Default)]
struct Statements<'a> {
    people: HashSet<&'a str>,
    totals: [i128; 5],
}

fn payslip<'a>(
    index: &Index<'a>,
    service: &Service<'a>,
    v: &'a Value,
    batches: &mut HashMap<&'a str, Statements<'a>>,
    fail: &mut impl FnMut(&str),
) {
    let Some(batch) = index.target(v, "run", "payroll-batch") else {
        return fail("link a registered payroll batch");
    };
    if !eligible(index, service, v, batch) {
        fail("confirm employment in the payroll entity during the pay period");
    }
    if text(v, "retention_until") < text(batch, "pay_date") {
        fail("retain the statement through its pay date");
    }
    let group = batches.entry(index.canonical(v, "run")).or_default();
    if !group.people.insert(index.canonical(v, "person")) {
        return fail("supply only one payslip per person and batch");
    }
    let count = group.people.len() as i64;
    let recipients = number(batch, "recipient_count");
    if count > recipients {
        return fail("more statements than batch recipients");
    }
    let Some(amounts) = statement(v, batch) else {
        return fail("reconcile net and employer cost at the payroll batch currency and scale");
    };
    // A company may keep only a sample of statements. Subsets cannot exceed
    // any control total. When all recipients are present require exact equality.
    let fields = [
        "gross",
        "deductions",
        "net",
        "employer_contributions",
        "employer_cost",
    ];
    for ((total, n), field) in group.totals.iter_mut().zip(amounts).zip(fields) {
        let expected = i128::from(number(&batch[field], "minor"));
        if n > expected - *total || (count == recipients && n != expected - *total) {
            return fail("payslips conflict with payroll batch totals");
        }
        *total += n;
    }
}

// Cohorts can overlap (e.g. location and tenure). Check each reported
// statistic against its own respondents instead of adding groups together.
pub(super) fn survey(v: &Value) -> bool {
    let floor = number(v, "anonymity_floor");
    let population = number(v, "population_size");
    let responses = number(v, "response_count");
    let mut labels = HashSet::new();
    let valid_score = |score: &Value| {
        score.is_null()
            || score
                .as_f64()
                .is_some_and(|s| (-100.0..=100.0).contains(&s))
    };
    floor > 0
        && (0..=population).contains(&responses)
        && text(v, "open_at") <= text(v, "close_at")
        && text(v, "close_at") <= through(v, "retention_until")
        && (v["enps"].is_null()
            || (v["kind"] == "enps" && responses >= floor && valid_score(&v["enps"])))
        && rows(&v["cohort_results"]).iter().all(|cohort| {
            let n = number(cohort, "response_count");
            let size = number(cohort, "size");
            let label = text(cohort, "cohort");
            let mut questions = HashSet::new();
            visible_label(label)
                && labels.insert(label.trim())
                && size <= population
                && (floor..=size.min(responses)).contains(&n)
                // Every response outside this cohort needs a distinct invitee
                // outside it, even when two reported cohorts overlap.
                && responses - n <= population - size
                && valid_score(&cohort["enps"])
                && rows(&cohort["question_rollups"]).iter().all(|q| {
                    let key = text(q, "key");
                    visible_label(key)
                        && questions.insert(key.trim())
                        && (floor..=n).contains(&number(q, "n"))
                        && q["stddev"].as_f64().is_some_and(|x| x >= 0.0)
                })
        })
}

fn band(v: &Value, low: &str, high: &str, limit: f64) -> bool {
    v.is_null()
        || v[low]
            .as_f64()
            .zip(v[high].as_f64())
            .is_some_and(|(lo, hi)| 0.0 <= lo && lo <= hi && hi <= limit)
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let spans = service(records, &index, errors);
    let mut reviews = HashSet::new();
    let mut batches = HashMap::new();
    for r in records {
        let v = r.value;
        let mut fail = |why: &str| errors.push(format!("Layer 4: {} {why}.", r.path));
        match r.slug {
            "engagement-survey" if !survey(v) => fail(
                "check survey dates, scores, feasible response counts, the anonymity floor, unique cohort labels and unique question keys within each cohort",
            ),
            "job-requisition"
                if number(v, "headcount") <= 0
                    || text(v, "opened_at") > through(v, "closed_at")
                    || !band(&v["salary_disclosed_band"], "low", "high", f64::MAX)
                    || !band(&v["equity_disclosed_band"], "low_pct", "high_pct", 100.0) =>
            {
                fail("supply positive headcount, ordered dates and valid salary and equity bands")
            }
            "benefit-plan"
                if text(v, "effective_from") > through(v, "effective_to")
                    || number(v, "waiting_period_months") < 0
                    || v["employer_cap_per_period"]
                        .as_f64()
                        .is_some_and(|n| n < 0.0)
                    || v["employer_share_pct"]
                        .as_f64()
                        .is_some_and(|n| !(0.0..=100.0).contains(&n)) =>
            {
                fail("check benefit plan dates, waiting period, cap and employer share")
            }
            "onboarding-plan" => {
                let mut keys = HashSet::new();
                if text(v, "effective_from") > through(v, "effective_to")
                    || rows(&v["tasks"]).iter().any(|task| {
                        let key = text(task, "key").trim();
                        key.is_empty() || !keys.insert(key)
                    })
                {
                    fail("use ordered onboarding dates and distinct task keys");
                }
            }
            "skill-profile"
                if rows(&v["proficiencies"])
                    .iter()
                    .any(|p| text(p, "attested_on") > text(v, "last_reviewed")) =>
            {
                fail("review the skill profile on or after the listed attestations")
            }
            "performance-review-cycle" => cycle(&index, v, &mut fail),
            "performance-review" => review(&index, &spans, v, &mut reviews, &mut fail),
            "employment-contract" => contract(&index, v, &mut fail),
            "termination" => termination(&index, v, &mut fail),
            "payslip" => payslip(&index, &spans, v, &mut batches, &mut fail),
            "compensation-history" => {
                for event in rows(&v["events"]) {
                    if let Some(review) = index.target(event, "decision_ref", "performance-review")
                        && (index.canonical(v, "person") != index.canonical(review, "person")
                            || !index
                                .target(review, "cycle", "performance-review-cycle")
                                .is_some_and(|cycle| index.same_entity(v, cycle)))
                    {
                        fail("the compensation decision must review this person for this entity");
                    }
                }
            }
            "works-council" => {
                let roster = rows(&v["members"]);
                let members: HashSet<_> =
                    roster.iter().map(|member| index.identity(member)).collect();
                let seats = number(v, "seats");
                if seats <= 0
                    || seats > number(v, "headcount_at_election")
                    || number(v, "term_years") <= 0
                    || members.len() as i64 > seats
                    || members.len() != roster.len()
                    || !members.contains(index.canonical(v, "chair"))
                {
                    fail(
                        "list distinct council members including the chair within the available seats and term",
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

    type Row = (&'static str, &'static str, Value);
    fn errors(rows: &[Row]) -> Vec<String> {
        let records = rows
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }
    fn rejects(rows: &[Row], reason: &str) {
        let out = errors(rows);
        assert!(
            out.iter().any(|e| e.contains(reason)),
            "expected {reason} in {out:?}"
        );
        assert!(!out.iter().any(|e| e.contains("private-note")));
    }

    fn team() -> Vec<Row> {
        vec![
            ("entity", "entity/company.yaml", json!({"id":"entity/main"})),
            (
                "person",
                "people/team/a.yaml",
                json!({"id":"people/team/alex","employer":"entity/main","start_date":"2026-01-05"}),
            ),
            (
                "person",
                "people/team/b.yaml",
                json!({"id":"people/team/beth"}),
            ),
            (
                "person",
                "people/team/c.yaml",
                json!({"id":"people/team/chris"}),
            ),
        ]
    }
    fn reviews() -> Vec<Row> {
        let mut rows = team();
        rows.push(("performance-review-cycle","people/review-cycles/q1.yaml", json!({
            "id":"people/review-cycles/spring","entity":"entity/company","name":"Engineering",
            "period_start":"2026-01-01","period_end":"2026-03-31","self_review_deadline":"2026-04-04",
            "manager_review_deadline":"2026-04-12","calibration_deadline":"2026-04-20","status":"closed"
        })));
        rows.push(("performance-review","people/reviews/one.yaml", json!({
            "id":"people/reviews/one","cycle":"people/review-cycles/spring","person":"people/team/a",
            "manager":"people/team/b","manager_rating":"meets","final_rating":"exceeds",
            "calibration_outcome":"raised_in_calibration","retention_until":"2029-04-19",
            "completed_at":"2026-04-19","peer_inputs":[{"reviewer":"people/team/chris","feedback_summary":"private-note","relationship":"peer"}]
        })));
        rows
    }

    #[test]
    fn published_cycle_and_payslip_targets_are_unambiguous() {
        let schemas = crate::schemas::all_schemas();
        assert_eq!(
            crate::schemas::schema_for_path("people/review-cycles/q1.yaml"),
            Some("performance-review-cycle")
        );
        for (root, field, target) in [
            ("performance-review", "cycle", "performance-review-cycle"),
            ("payslip", "run", "payroll-batch"),
        ] {
            assert_eq!(
                schemas[root]["properties"][field]["x-corpospec-ref"],
                json!([target])
            );
        }
    }

    #[test]
    fn reviews_resolve_aliases_and_protect_role_separation() {
        let rows = reviews();
        assert_eq!(errors(&rows), Vec::<String>::new());
        for (i, key, value, reason) in [
            (4, "manager_review_deadline", "2026-03-02", "deadline"),
            (4, "period_end", "2025-03-02", "period"),
            (4, "status", "cancelled", "cycle status"),
            (5, "manager", "people/team/alex", "distinct"),
            (5, "completed_at", "2025-12-19", "completion"),
            (5, "retention_until", "2026-04-18", "retention"),
            (5, "cycle", "people/reviews/one", "review cycle"),
            (1, "start_date", "2026-04-01", "employment"),
            (1, "employer", "entity/sub", "employment"),
            (5, "final_rating", "meets", "calibration"),
            (5, "calibration_outcome", "confirmed", "calibration"),
            (
                5,
                "calibration_outcome",
                "lowered_in_calibration",
                "calibration",
            ),
        ] {
            let mut mutated = rows.clone();
            mutated[i].2[key] = json!(value);
            rejects(&mutated, reason);
        }
        let mut peer = rows.clone();
        peer[5].2["peer_inputs"][0]["reviewer"] = json!("people/team/alex");
        rejects(&peer, "distinct");
        let mut duplicate = rows.clone();
        let mut copy = rows[5].2.clone();
        copy["cycle"] = json!("people/review-cycles/q1");
        copy["person"] = json!("people/team/alex");
        duplicate.push(("performance-review", "people/reviews/two.yaml", copy));
        rejects(&duplicate, "one review");
    }

    #[test]
    fn concurrent_employment_and_transfer_can_support_a_review() {
        let mut rows = reviews();
        rows[1].2["employer"] = json!("entity/sub");
        rows.push((
            "employment-contract",
            "people/contracts/old.yaml",
            json!({
                "id":"people/contracts/old","person":"people/team/alex","entity":"entity/main",
                "start_date":"2025-12-01","end_date":"2026-02-01","term":"fixed_term",
                "weekly_hours":20,"status":"terminated","retention_until":"2028-09-10"
            }),
        ));
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows.push(("compensation-history","people/compensation/old.yaml",json!({
            "person":"people/team/alex","entity":"entity/main","events":[{"decision_ref":"people/reviews/one"}]
        })));
        assert!(errors(&rows).is_empty());
        rows[7].2["person"] = json!("people/team/b");
        rejects(&rows, "compensation");
        rows[6].2["end_date"] = json!("2025-12-31");
        rejects(&rows, "employment");
    }

    #[test]
    fn employment_evidence_must_cover_the_assessed_entity_and_period() {
        let mut rows = reviews();
        rows[1].2["employer"] = Value::Null;
        rows.push((
            "entity",
            "entity/company-sub.yaml",
            json!({"id":"entity/sub"}),
        ));
        rejects(&rows, "employment");
        rows.push(("employment-contract","people/contracts/early.yaml",json!({
            "id":"people/contracts/winter","person":"people/team/alex","entity":"entity/main",
            "start_date":"2025-11-01","term":"indefinite","weekly_hours":30,"status":"terminated",
            "retention_until":"2029-01-01"
        })));
        rows.push(("termination","people/terminations/early.yaml",json!({
            "contract":"people/contracts/early","person":"people/team/a","entity":"entity/company",
            "effective_date":"2025-12-31","notice_date":"2025-12-15","retention_until":"2029-01-01"
        })));
        rejects(&rows, "employment");
        rows[8].2["effective_date"] = json!("2026-02-01");
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        let mut other = rows[8].2.clone();
        other["contract"] = json!("people/contracts/winter");
        rows.push(("termination", "people/terminations/other.yaml", other));
        rejects(&rows, "one termination");
        rows.pop();
        let mut renewal = rows[7].2.clone();
        renewal["id"] = json!("people/contracts/replacement");
        renewal["superseded_by"] = json!("people/contracts/early");
        rows.push((
            "employment-contract",
            "people/contracts/replacement.yaml",
            renewal,
        ));
        rows[7].2["superseded_by"] = json!("people/contracts/replacement");
        rejects(&rows, "successor cycle");
    }

    #[test]
    fn an_undated_departure_needs_independent_evidence_of_service() {
        let mut rows = reviews();
        rows[1].2["status"] = json!("departed");
        rejects(&rows, "employment");
        rows[1].2["end_date"] = json!("2026-01-20");
        assert!(errors(&rows).is_empty());
        rows[1].2["end_date"] = Value::Null;
        rows.push((
            "work-assignment",
            "people/assignments/temporary.yaml",
            json!({
                "entity":"entity/main","person":"people/team/alex","effective_from":"2026-01-05",
                "effective_through":"2026-01-20"
            }),
        ));
        assert!(errors(&rows).is_empty());
    }

    #[test]
    fn a_transfer_stops_predecessor_service_when_the_successor_starts() {
        let mut rows = reviews();
        rows.push(("entity", "entity/sub.yaml", json!({"id":"entity/sub"})));
        rows.push(("employment-contract","people/contracts/old.yaml",json!({
            "id":"people/contracts/old","person":"people/team/alex","entity":"entity/main",
            "start_date":"2025-11-01","term":"indefinite","weekly_hours":30,"status":"superseded",
            "superseded_by":"people/contracts/next"
        })));
        rows.push((
            "employment-contract",
            "people/contracts/next.yaml",
            json!({
                "id":"people/contracts/transfer","person":"people/team/a","entity":"entity/sub",
                "start_date":"2026-02-01","term":"indefinite","weekly_hours":30,"status":"signed"
            }),
        ));
        // The review includes January service, even after the transfer.
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows[4].2["period_start"] = json!("2026-02-01");
        rejects(&rows, "employment");
        rows[4].2["entity"] = json!("entity/sub");
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows[4].2["entity"] = json!("entity/main");
        // An independent concurrent assignment can still support service.
        rows.push((
            "work-assignment",
            "people/assignments/temporary.yaml",
            json!({
                "entity":"entity/main","person":"people/team/alex","effective_from":"2026-02-01",
                "effective_through":"2026-02-10"
            }),
        ));
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows.pop();
        rows[4].2["period_start"] = json!("2026-01-01");
        rows[8].2["status"] = json!("draft");
        rejects(&rows, "successor");
        rows[7].2["superseded_by"] = Value::Null;
        rejects(&rows, "successor");
        rows[7].2["end_date"] = json!("2026-01-31");
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
    }

    #[test]
    fn termination_checks_the_specific_contract_and_council() {
        let mut rows = team();
        rows.push(("employment-contract","people/contracts/temp.yaml",json!({
            "id":"people/contracts/temp","person":"people/team/alex","entity":"entity/main","term":"fixed_term",
            "weekly_hours":24,"start_date":"2026-02-05","end_date":"2026-05-04","status":"terminated",
            "retention_until":"2029-12-31"
        })));
        rows.push(("works-council","people/works-council/one.yaml",json!({
            "entity":"entity/main","elected_on":"2025-08-03","id":"people/works-council/one",
            "headcount_at_election":6,"seats":1,"term_years":4,"chair":"people/team/b","members":["people/team/beth"]
        })));
        rows.push(("termination","people/terminations/temp.yaml",json!({
            "person":"people/team/a","entity":"entity/company","contract":"people/contracts/temp","kind":"fixed_term_end",
            "effective_date":"2026-05-04","notice_date":"2026-04-04","retention_until":"2029-12-31",
            "works_council_consulted":true,"works_council_record":"people/works-council/one"
        })));
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        for (i, key, value, reason) in [
            (4, "end_date", Value::Null, "fixed"),
            (4, "end_date", json!("2026-02-03"), "term"),
            (4, "weekly_hours", json!(-1), "weekly"),
            (5, "chair", json!("people/team/a"), "chair"),
            (5, "entity", json!("entity/sub"), "council"),
            (6, "person", json!("people/team/b"), "contract"),
            (6, "effective_date", json!("2026-05-03"), "fixed"),
            (6, "notice_date", json!("2026-05-05"), "notice"),
            (6, "entity", json!("entity/sub"), "contract"),
        ] {
            let mut bad = rows.clone();
            bad[i].2[key] = value;
            rejects(&bad, reason);
        }
    }

    #[test]
    fn survey_checks_actual_response_counts_including_each_question() {
        let rows = [(
            "engagement-survey",
            "people/engagement/pulse.yaml",
            json!({
                "kind":"enps","open_at":"2026-03-01","close_at":"2026-03-03","retention_until":"2028-03-03",
                "anonymity_floor":5,"response_count":8,"population_size":10,"enps":50,
                "cohort_results":[{"cohort":"onsite","size":9,"response_count":7,
                    "question_rollups":[{"key":"recommend","n":5,"stddev":0}]}]
            }),
        )];
        assert!(errors(&rows).is_empty());
        for (path, n) in [
            ("/cohort_results/0/question_rollups/0/n", 4),
            ("/cohort_results/0/question_rollups/0/n", 8),
            ("/cohort_results/0/response_count", 4),
            ("/cohort_results/0/response_count", 6),
            ("/cohort_results/0/size", 6),
            ("/cohort_results/0/size", 10),
            ("/response_count", 11),
            ("/anonymity_floor", 0),
            ("/enps", 101),
        ] {
            let mut bad = rows.clone();
            *bad[0].2.pointer_mut(path).unwrap() = json!(n);
            rejects(&bad, "survey");
        }
    }

    #[test]
    fn overlapping_survey_groups_can_share_questions_but_not_repeat_an_identity() {
        let rows = [(
            "engagement-survey",
            "people/engagement/pulse.yaml",
            json!({
                "kind":"pulse","open_at":"2026-03-01","close_at":"2026-03-03",
                "anonymity_floor":5,"response_count":8,"population_size":10,
                "cohort_results":[
                    {"cohort":"onsite","size":9,"response_count":7,
                        "question_rollups":[{"key":"team","n":7,"stddev":0}]},
                    {"cohort":"tenure_2y","size":8,"response_count":6,
                        "question_rollups":[{"key":"team","n":5,"stddev":1}]}
                ]
            }),
        )];
        assert!(errors(&rows).is_empty(), "each cohort can overlap another");
        for label in ["onsite", " onsite ", "  ", "\u{200b}"] {
            let mut bad = rows.clone();
            bad[0].2["cohort_results"][1]["cohort"] = json!(label);
            rejects(&bad, "cohort");
        }
        for key in ["team", "team ", " ", "\u{feff}"] {
            let mut bad = rows.clone();
            bad[0].2["cohort_results"][0]["question_rollups"]
                .as_array_mut()
                .unwrap()
                .push(json!({"key":key,"n":5,"stddev":1}));
            rejects(&bad, "question");
        }
    }

    #[test]
    fn hiring_inputs_need_feasible_bands_and_task_keys() {
        for (slug, row) in [
            (
                "job-requisition",
                json!({"headcount":1,"salary_disclosed_band":{"low":10,"high":9}}),
            ),
            (
                "job-requisition",
                json!({"headcount":1,"equity_disclosed_band":{"low_pct":0,"high_pct":110}}),
            ),
            ("benefit-plan", json!({"waiting_period_months":-1})),
            (
                "skill-profile",
                json!({"last_reviewed":"2026-03-10","proficiencies":[{"attested_on":"2026-03-11"}]}),
            ),
            (
                "onboarding-plan",
                json!({"tasks":[{"key":"return"},{"key":"return"}]}),
            ),
        ] {
            assert!(
                !errors(&[(slug, "people/entry.yaml", row)]).is_empty(),
                "{slug}"
            );
        }
    }

    #[test]
    fn partial_payroll_and_complete_reconciliation_are_distinct() {
        let mut rows = team();
        let money = |minor: i64| json!({"minor":minor,"currency":"EUR","scale":2});
        rows.push(("payroll-batch","people/payroll/batches/spring.yaml",json!({
            "id":"people/payroll/batches/march","entity":"entity/company","period_start":"2026-03-01",
            "period_end":"2026-03-31","pay_date":"2026-03-31","recipient_count":2,"gross":money(242),
            "deductions":money(40),"net":money(202),"employer_contributions":money(20),"employer_cost":money(262)
        })));
        rows.push(("payslip","people/payroll/payslips/one.yaml",json!({
            "person":"people/team/a","run":"people/payroll/batches/spring",
            "gross":{"amount":1.21,"currency":"EUR"},"net":{"amount":1.01,"currency":"EUR"},
            "deductions":[{"amount":{"amount":0.2,"currency":"EUR"}}],
            "employer_contributions":[{"amount":{"amount":0.1,"currency":"EUR"}}],
            "total_employer_cost":{"amount":1.31,"currency":"EUR"},"retention_until":"2027-03-31"
        })));
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        let mut second = rows[5].2.clone();
        second["person"] = json!("people/team/b");
        second["run"] = json!("people/payroll/batches/march");
        rows.push(("payslip", "people/payroll/payslips/two.yaml", second));
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        for (i, key, value, reason) in [
            (4, "/recipient_count", json!(1), "recipient"),
            (6, "/person", json!("people/team/alex"), "one payslip"),
            (6, "/net/amount", json!(1), "reconcile"),
            (6, "/gross/amount", json!(1.211), "reconcile"),
            (6, "/gross/amount", json!(1e100), "reconcile"),
            (
                6,
                "/deductions/0/amount/currency",
                json!("USD"),
                "reconcile",
            ),
            (6, "/total_employer_cost/amount", json!(1.30), "reconcile"),
            (
                6,
                "/run",
                json!("people/payroll/payslips/one"),
                "payroll batch",
            ),
            (4, "/employer_cost/minor", json!(263), "batch totals"),
        ] {
            let mut bad = rows.clone();
            *bad[i].2.pointer_mut(key).unwrap() = value;
            rejects(&bad, reason);
        }
        rows.pop();
        rows[4].2["gross"] = money(120);
        rejects(&rows, "batch totals");
    }
}
