use super::{
    Catalog, Doc, Event, Finding, Link, Owner, Record, Report, Timing, day, optional,
    roster::Roster, rows,
};
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use corpospec_validate::layers::stock::visible_label;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const SERVICE: &str = "service-catalog-entry";
const ARTICLE: &str = "knowledge-artefact";
const BCP: &str = "business-continuity-plan";
const DR: &str = "disaster-recovery-plan";
const PROCESS: &str = "process-map";
const ROOTS: [&str; 7] = [SERVICE, ARTICLE, BCP, DR, PROCESS, "sop", "runbook"];

fn live(doc: Doc<'_>) -> bool {
    let status = doc.v["status"].as_str().unwrap_or_default();
    match doc.schema {
        SERVICE => matches!(status, "ga" | "maintenance"),
        ARTICLE => matches!(status, "published" | "stale"),
        BCP | DR | PROCESS | "sop" | "runbook" => {
            matches!(status, "approved" | "in_revision" | "broken")
        }
        _ => false,
    }
}

// JSON Schema permits integral decimals such as 2.0. Comparing an undecodable
// ordinal as None would make it sort before every valid step, hiding duplicates.
fn ordered_steps(steps: &[Value]) -> bool {
    let mut previous = None;
    for step in steps {
        let Some(n) = step["ordinal"].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            return false;
        };
        if previous.is_some_and(|last| last >= n) {
            return false;
        }
        previous = Some(n);
    }
    previous.is_some()
}

// Latest eligible date wins. With day-only records the order of conflicting
// results on a single date is unknown, so retain the less favorable outcome.
fn latest(
    v: &Value,
    start: Option<NaiveDate>,
    today: NaiveDate,
    schema: &str,
) -> Result<Option<Event>> {
    let mut result = None;
    let mut worst = 0;
    for row in rows(v) {
        let date = day(
            row,
            if schema == "runbook" {
                "executed_at"
            } else {
                "conducted_on"
            },
        )?;
        if date > today || start.is_some_and(|s| date < s) {
            continue;
        }
        let (severity, outcome) = match schema {
            DR if row["outcome"] == "passed_with_observations" => (1, "passed_with_observations"),
            DR if row["outcome"] == "passed" => (0, "passed"),
            BCP if row["objectives_met"] == true => (0, "passed"),
            "runbook" if row["successful"] == true => (0, "passed"),
            _ => (2, "failed"),
        };
        if result
            .as_ref()
            .is_none_or(|old: &Event| (date, severity) > (old.date, worst))
        {
            result = Some(Event { date, outcome });
            worst = severity;
        }
    }
    Ok(result)
}

impl Record {
    fn issue(&mut self, code: &'static str, field: impl Into<String>, message: &'static str) {
        self.findings.push(Finding {
            code,
            field: field.into(),
            message,
        });
    }

    fn dates(&mut self, v: &Value, today: NaiveDate) -> Result<()> {
        let start = match self.schema {
            SERVICE => "provisioned_on",
            ARTICLE => "created_at",
            PROCESS => "last_modeled_on",
            "runbook" => "last_drilled",
            _ => "effective_from",
        };
        let begins = day(v, start)?;
        if begins > today {
            self.issue(
                "future",
                start,
                "The first usable date or recorded drill is after the review day.",
            );
        }
        if self.schema == SERVICE {
            if optional(v, "decommission_on")?.is_some_and(|d| d <= today) {
                self.issue(
                    "decommissioned",
                    "decommission_on",
                    "The recorded decommission date has arrived.",
                );
            }
            return Ok(());
        }
        let deadline = if self.schema == "runbook" {
            "next_drill_due"
        } else {
            "next_review_due"
        };
        let due = day(v, deadline)?;
        self.due = Some(due);
        self.timing = match today.cmp(&due) {
            std::cmp::Ordering::Less => Timing::Current,
            std::cmp::Ordering::Equal => Timing::DueToday,
            std::cmp::Ordering::Greater => {
                self.issue("overdue", deadline, "The recorded deadline has passed.");
                Timing::Overdue
            }
        };
        if due < begins {
            self.issue(
                "chronology",
                deadline,
                "The deadline precedes its starting date.",
            );
        }

        match self.schema {
            ARTICLE => {
                let reviewed = day(v, "last_reviewed")?;
                if reviewed < begins || reviewed > due || reviewed > today {
                    self.issue(
                        "review_unconfirmed",
                        "last_reviewed",
                        "No coherent review on or before this day.",
                    );
                } else {
                    self.reviewed = Some(reviewed);
                }
            }
            "runbook" => {
                self.drilled = (begins <= today).then_some(begins);
                self.execution = latest(&v["recent_executions"], None, today, self.schema)?;
                if self
                    .execution
                    .as_ref()
                    .is_some_and(|e| e.outcome == "failed")
                {
                    self.issue(
                        "failed_execution",
                        "recent_executions",
                        "Review the most recent recorded execution failure.",
                    );
                }
            }
            BCP | DR => {
                self.test = latest(&v["tests"], Some(begins), today, self.schema)?;
                match &self.test {
                    None => self.issue(
                        "no_test",
                        "tests",
                        "No test between the effective date and the review day.",
                    ),
                    Some(t) if t.outcome == "failed" => self.issue(
                        "failed_test",
                        "tests",
                        "The latest test day includes a failure.",
                    ),
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
}

struct Review<'a, 'b> {
    c: &'b Catalog<'a>,
    day: NaiveDate,
    roster: Roster<'a>,
    by_service: BTreeMap<&'a str, Vec<Doc<'a>>>,
    replaced: BTreeSet<&'a str>,
    pending: BTreeMap<&'a str, Doc<'a>>,
    seen: BTreeSet<&'a str>,
    links: Vec<Link>,
}

impl<'a> Review<'a, '_> {
    fn enqueue(&mut self, doc: Doc<'a>) -> Result<()> {
        if self.seen.insert(doc.path) {
            ensure!(
                self.seen.len() <= 4096,
                "Review at most 4,096 records. Select a smaller scope with --from."
            );
            ensure!(
                doc.path.len() <= 512 && visible_label(doc.path),
                "Use bounded, printable procedure filenames."
            );
            self.pending.insert(doc.path, doc);
        }
        Ok(())
    }

    fn edge(&mut self, source: &str, field: String, target: &str) -> Result<()> {
        ensure!(
            self.links.len() < 16384,
            "More than 16,384 procedure links. Narrow the scope."
        );
        self.links.push(Link {
            source: source.into(),
            field,
            target: target.into(),
        });
        Ok(())
    }

    fn visit(&mut self, doc: Doc<'a>) -> Result<Record> {
        let v = doc.v;
        let entity = self.c.key(&v["entity"], "entity");
        let mut row = Record {
            path: doc.path.to_owned(),
            schema: doc.schema,
            status: v["status"]
                .as_str()
                .context("Missing operating status.")?
                .to_owned(),
            owner: Owner::Covered,
            due: None,
            timing: Timing::Unscheduled,
            drilled: None,
            reviewed: None,
            test: None,
            execution: None,
            findings: Vec::new(),
        };
        if !(match doc.schema {
            SERVICE => live(doc),
            ARTICLE => row.status == "published" && !self.replaced.contains(doc.path),
            _ => row.status == "approved",
        }) {
            row.issue(
                "status",
                "status",
                "Current use is unconfirmed. Check approval, publication and supersession.",
            );
        }
        row.dates(v, self.day)?;
        let evidence = row
            .reviewed
            .or(row.drilled)
            .or_else(|| row.test.as_ref().map(|t| t.date));
        row.owner = match self.roster.coverage(self.c, entity, &v["owner"]) {
            None => {
                row.issue(
                    "owner",
                    "owner",
                    "Confirm an owner in service for the recorded entity.",
                );
                Owner::Unconfirmed
            }
            Some(first) if evidence.is_some_and(|d| first > d) => Owner::LaterStart,
            Some(_) => Owner::Covered,
        };
        self.check_work(doc, entity, &mut row);
        self.follow(doc, entity, &mut row)?;
        Ok(row)
    }

    fn check_work(&self, doc: Doc<'a>, entity: Option<&str>, row: &mut Record) {
        let staffed = |target: &Value| self.roster.coverage(self.c, entity, target).is_some();
        let v = doc.v;
        if doc.schema == ARTICLE
            && v["body_ref"].as_str().is_none_or(|key| {
                // An opaque document may include a filename extension. Do not
                // read the body or interpret dot segments as evidence.
                !visible_label(key)
                    || !key.contains('/')
                    || key.split('/').any(|s| matches!(s, "" | "." | ".."))
            })
        {
            row.issue(
                "body",
                "body_ref",
                "Identify the document with a valid body reference.",
            );
        }
        if doc.schema == PROCESS {
            let mut lanes = BTreeSet::new();
            for (i, lane) in rows(&v["lanes"]).iter().enumerate() {
                if !lane["id"]
                    .as_str()
                    .is_some_and(|id| id == id.trim() && visible_label(id) && lanes.insert(id))
                {
                    row.issue(
                        "lane_id",
                        format!("lanes[{i}].id"),
                        "Give each process lane a distinct, visible identifier.",
                    );
                }
                if !staffed(&lane["role"]) {
                    row.issue(
                        "lane",
                        format!("lanes[{i}].role"),
                        "Confirm a person for this process lane.",
                    );
                }
            }
            for (i, node) in rows(&v["nodes"]).iter().enumerate() {
                if !node["lane"].as_str().is_some_and(|id| lanes.contains(id)) {
                    row.issue(
                        "node_lane",
                        format!("nodes[{i}].lane"),
                        "Link this node to a declared process lane to check staffing.",
                    );
                }
            }
            if rows(&v["lanes"]).is_empty() || rows(&v["nodes"]).is_empty() {
                row.issue(
                    "empty_process",
                    "nodes",
                    "Check the process lanes and tasks.",
                );
            }
        }
        if !matches!(doc.schema, "sop" | "runbook") {
            return;
        }
        let steps = rows(&v["steps"]);
        if !ordered_steps(steps) {
            row.issue(
                "steps",
                "steps",
                "Use strictly increasing 32-bit integer step numbers.",
            );
        }
        for (i, step) in steps.iter().enumerate() {
            let criterion = if doc.schema == "sop" {
                "acceptance_criterion"
            } else {
                "expected_observable"
            };
            // Instructions can span lines. Check for at least one visible
            // character without printing commands or other private text.
            if ["action", criterion].iter().any(|k| {
                step[*k]
                    .as_str()
                    .is_none_or(|s| !s.chars().any(|c| visible_label(c.encode_utf8(&mut [0; 4]))))
            }) {
                row.issue(
                    "instructions",
                    format!("steps[{i}]"),
                    "Record an action and a way to verify its result.",
                );
            }
            if doc.schema == "sop" {
                let mut accountable = 0;
                let mut active = false;
                for (j, a) in rows(&step["assignments"]).iter().enumerate() {
                    if a["raci"] == "accountable" {
                        accountable += 1;
                    }
                    if a["raci"] == "responsible" || a["raci"] == "accountable" {
                        active = true;
                        if !staffed(&a["role"]) {
                            row.issue(
                                "role",
                                format!("steps[{i}].assignments[{j}].role"),
                                "Confirm a holder for this responsible or accountable role.",
                            );
                        }
                    }
                }
                if !active || accountable > 1 {
                    row.issue(
                        "responsibility",
                        format!("steps[{i}].assignments"),
                        "Identify a responsible or accountable role with at most one accountable assignment.",
                    );
                }
            }
        }
    }

    fn follow(&mut self, doc: Doc<'a>, entity: Option<&str>, row: &mut Record) -> Result<()> {
        let v = doc.v;
        let mut follow = |field: String, key: &Value| -> Result<()> {
            if key.is_null() {
                return Ok(());
            }
            let Some(target) = self.c.resolve(key) else {
                row.issue(
                    "unresolved",
                    field,
                    "The declared reference needs local typed evidence.",
                );
                return Ok(());
            };
            // An artefact can also cite decisions and products. Only explicit
            // SOP/runbook links describe procedures for this review.
            if doc.schema == ARTICLE && !matches!(target.schema, "runbook" | "sop") {
                return Ok(());
            }
            if !ROOTS.contains(&target.schema)
                || self.c.key(&target.v["entity"], "entity") != entity
                || entity.is_none()
            {
                row.issue(
                    "scope",
                    field,
                    "Confirm applicability across the recorded entity boundary.",
                );
                return Ok(());
            }
            self.enqueue(target)?;
            self.edge(doc.path, field, target.path)
        };
        match doc.schema {
            SERVICE => {
                follow("bcp_ref".into(), &v["bcp_ref"])?;
                follow("dr_plan_ref".into(), &v["dr_plan_ref"])?;
                // A shared runbook can cover a declared supporting service.
                // An arbitrary live runbook in the same company is insufficient.
                for (plan, procedure) in [
                    ("bcp_ref", "runbook_ref"),
                    ("dr_plan_ref", "failover_runbook"),
                ] {
                    if let Some(system) = self
                        .c
                        .resolve(&v[plan])
                        .and_then(|p| self.c.resolve(&p.v[procedure]))
                        .and_then(|r| self.c.key(&r.v["system"], SERVICE))
                        && system != doc.path
                        && !rows(&v["depends_on"])
                            .iter()
                            .any(|r| self.c.key(r, SERVICE) == Some(system))
                    {
                        row.issue("applicability", plan, "The plan's runbook covers another service outside the stated dependencies.");
                    }
                }
                let runs = self.by_service.remove(doc.path).unwrap_or_default();
                if v["bcp_ref"].is_null() && v["dr_plan_ref"].is_null() && runs.is_empty() {
                    row.issue(
                        "no_procedure",
                        "system",
                        "No current runbook or continuity plan linked to this service.",
                    );
                }
                for run in runs {
                    if self.c.key(&run.v["entity"], "entity") != entity || entity.is_none() {
                        row.issue(
                            "scope",
                            "system",
                            "Confirm applicability of a runbook from another entity.",
                        );
                        continue;
                    }
                    self.enqueue(run)?;
                    self.edge(run.path, "system".into(), doc.path)?;
                }
            }
            BCP => {
                follow("business_process".into(), &v["business_process"])?;
                follow("runbook_ref".into(), &v["runbook_ref"])?;
            }
            DR => {
                follow("bcp_ref".into(), &v["bcp_ref"])?;
                follow("failover_runbook".into(), &v["failover_runbook"])?;
            }
            PROCESS => {
                for (i, r) in rows(&v["sop_refs"]).iter().enumerate() {
                    follow(format!("sop_refs[{i}]"), r)?;
                }
                for (i, n) in rows(&v["nodes"]).iter().enumerate() {
                    follow(format!("nodes[{i}].procedure_ref"), &n["procedure_ref"])?;
                }
            }
            ARTICLE => {
                for (i, r) in rows(&v["references"]).iter().enumerate() {
                    follow(format!("references[{i}]"), r)?;
                }
            }
            "runbook" => {
                follow("parent_sop".into(), &v["parent_sop"])?;
                // Check its own system without expanding unrelated sibling procedures.
                if !self.c.resolve(&v["system"]).is_some_and(|system| {
                    system.schema == SERVICE
                        && live(system)
                        && self.c.key(&system.v["entity"], "entity") == entity
                        && day(system.v, "provisioned_on").is_ok_and(|d| d <= self.day)
                        && optional(system.v, "decommission_on")
                            .is_ok_and(|d| d.is_none_or(|d| d > self.day))
                }) {
                    row.issue(
                        "system",
                        "system",
                        "Confirm an active local service for this runbook.",
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn inspect(c: &Catalog<'_>, today: NaiveDate, from: Option<&str>) -> Result<Report> {
    let mut review = Review {
        c,
        day: today,
        roster: Roster::build(c, today)?,
        by_service: BTreeMap::new(),
        replaced: BTreeSet::new(),
        seen: BTreeSet::new(),
        pending: BTreeMap::new(),
        links: Vec::new(),
    };
    for &doc in &c.docs {
        if doc.schema == "runbook"
            && live(doc)
            && let Some(service) = c.key(&doc.v["system"], SERVICE)
        {
            review.by_service.entry(service).or_default().push(doc);
        }
        if doc.schema == ARTICLE
            && doc.v["status"] == "published"
            && day(doc.v, "created_at")? <= today
        {
            for r in rows(&doc.v["supersedes"]) {
                if let Some(old) = c.key(r, ARTICLE) {
                    review.replaced.insert(old);
                }
            }
        }
    }
    let from = if let Some(key) = from {
        let doc = c
            .aliases
            .get(key)
            .filter(|d| ROOTS.contains(&d.schema))
            .context(
                "Select a procedure, service, plan or knowledge artefact by local path or ID.",
            )?;
        review.enqueue(*doc)?;
        Some(doc.path.to_owned())
    } else {
        for &doc in &c.docs {
            if !live(doc) {
                continue;
            }
            if doc.schema == SERVICE
                && doc.v["bcp_ref"].is_null()
                && doc.v["dr_plan_ref"].is_null()
                && !review.by_service.contains_key(doc.path)
            {
                continue;
            }
            let effective = match doc.schema {
                SERVICE => "provisioned_on",
                ARTICLE => "created_at",
                PROCESS => "last_modeled_on",
                "runbook" => {
                    review.enqueue(doc)?;
                    continue;
                }
                _ => "effective_from",
            };
            if day(doc.v, effective)? <= today {
                review.enqueue(doc)?;
            }
        }
        None
    };
    let mut records = Vec::new();
    while let Some((_, doc)) = review.pending.pop_first() {
        records.push(review.visit(doc)?);
    }
    let passed = records.iter().any(|r| r.schema != SERVICE)
        && records.iter().all(|r| r.findings.is_empty());
    Ok(Report {
        basis: "Current checkout with dated evidence. No assurance of handover, staff availability, tested versions or recovery.",
        as_of: today,
        from,
        passed,
        records,
        links: review.links,
    })
}
