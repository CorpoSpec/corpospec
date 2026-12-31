//! Funded positions and initial work assignments. Match typed identities
//! before applying dates. Missing task records remain on the checklist.
use super::{foundation::Record, stock::visible_label};
use crate::{ValidationError, ValidationResult, refs::validate_path_ref_shape, schemas};
use chrono::{Datelike, NaiveDate, TimeDelta};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

mod review;
pub use review::{
    ContractScope, Entry, Readiness, Report, Task, Timing, review, review_with_contracts,
};

#[cfg(test)]
mod tests;

pub(super) type Check<T> = Result<T, &'static str>;

pub(super) fn need(ok: bool, message: &'static str) -> Check<()> {
    ok.then_some(()).ok_or(message)
}

fn text<'a>(v: &'a Value, key: &str) -> Check<&'a str> {
    v[key]
        .as_str()
        .ok_or("supply the required workforce fields")
}

fn label<'a>(v: &'a Value, key: &str) -> Check<&'a str> {
    let value = text(v, key)?;
    need(
        value.len() <= 256 && value.trim() == value && visible_label(value),
        "use short, visible identifiers without surrounding spaces",
    )?;
    Ok(value)
}

fn date(raw: &str) -> Check<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| d.year() > 0 && raw.len() == 10 && raw == d.to_string())
        .ok_or("use a calendar date in YYYY-MM-DD format")
}

pub(super) fn day(v: &Value, key: &str) -> Check<NaiveDate> {
    date(text(v, key)?)
}

pub(super) fn through(v: &Value, key: &str) -> Check<NaiveDate> {
    if v[key].is_null() {
        Ok(NaiveDate::MAX)
    } else {
        day(v, key)
    }
}

// These are opaque locators, not paths to read. A pointer to a salary
// statement or contract record is not a task receipt.
fn evidence(s: &str) -> bool {
    s.starts_with("evidence/")
        && s.len() <= 1024
        && visible_label(s)
        && !s.contains(['\\', ':'])
        && !s.contains(char::is_whitespace)
        && s.split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

pub(super) fn id(v: &Value) -> Check<&str> {
    let key = label(v, "id")?;
    need(
        !key.contains(':') && validate_path_ref_shape(key).is_ok(),
        "use canonical local workforce IDs",
    )?;
    Ok(key)
}

pub(super) struct Directory<'a> {
    keys: HashMap<&'a str, Option<Record<'a>>>,
    ends: HashMap<&'a str, NaiveDate>,
    pay_statements: HashSet<&'a str>,
    signed_documents: HashSet<&'a str>,
    funding: HashSet<&'a str>,
}

impl<'a> Directory<'a> {
    pub(super) fn new(records: &[Record<'a>]) -> Check<Self> {
        let mut data = Self {
            keys: HashMap::new(),
            ends: HashMap::new(),
            pay_statements: HashSet::new(),
            signed_documents: HashSet::new(),
            funding: HashSet::new(),
        };
        for r in records {
            let path = r.path.rsplit_once('.').map(|(stem, _)| stem);
            let name = r.value["id"].as_str();
            // A statement may be cited by its own ID, by its file or by the
            // exact private receipt locator. Do not rely on filename patterns.
            if r.slug == "payslip" {
                data.pay_statements.extend(
                    [path, name, r.value["document"].as_str()]
                        .into_iter()
                        .flatten(),
                );
            }
            // Index all documents before matching any entry. A receipt can
            // otherwise be borrowed from another employer or a later hire.
            if r.slug == "employment-contract" {
                data.signed_documents.extend(
                    r.value["signed_documents"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str),
                );
            }
            if r.slug == "workforce-entry" {
                data.funding.extend(r.value["funding_ref"].as_str());
            }
            for key in [path, name.filter(|_| name != path)].into_iter().flatten() {
                data.keys
                    .entry(key)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(*r));
            }
        }
        for r in records.iter().filter(|r| r.slug == "termination") {
            let c = data.link(r.value, "contract", "employment-contract")?;
            need(
                data.ends
                    .insert(id(c)?, day(r.value, "effective_date")?)
                    .is_none(),
                "use one termination per employment contract",
            )?;
        }
        Ok(data)
    }

    fn separate_receipt(&self, key: &str) -> bool {
        evidence(key)
            && !self.keys.contains_key(key)
            && !self.pay_statements.contains(key)
            && !self.signed_documents.contains(key)
    }

    pub(super) fn task_receipt(&self, proof: &str) -> bool {
        self.separate_receipt(proof) && !self.funding.contains(proof)
    }

    pub(super) fn get(&self, key: &str, slug: &str) -> Check<&'a Value> {
        self.keys
            .get(key)
            .copied()
            .flatten()
            .filter(|r| r.slug == slug)
            // A valid filename must not disambiguate a conflicting declared ID.
            .filter(|r| {
                r.value["id"]
                    .as_str()
                    .and_then(|name| self.keys.get(name))
                    .copied()
                    .flatten()
                    .is_some_and(|other| std::ptr::eq(other.value, r.value))
            })
            .map(|r| r.value)
            .ok_or("resolve each workforce reference to a unique local record of its declared type")
    }

    fn link(&self, v: &Value, key: &str, slug: &str) -> Check<&'a Value> {
        self.get(text(v, key)?, slug)
    }

    pub(super) fn ref_id(&self, v: &Value, key: &str, slug: &str) -> Check<&'a str> {
        id(self.link(v, key, slug)?)
    }

    pub(super) fn entity(&self, v: &Value) -> Check<&'a str> {
        self.ref_id(v, "entity", "entity")
    }

    fn stated_end(&self, contract: &Value) -> Check<NaiveDate> {
        let mut last = through(contract, "end_date")?;
        if let Some(end) = self.ends.get(id(contract)?) {
            last = last.min(*end);
        }
        Ok(last)
    }

    pub(super) fn last_day(&self, contract: &Value) -> Check<NaiveDate> {
        let mut last = self.stated_end(contract)?;
        if !contract["superseded_by"].is_null() {
            let next = self.link(contract, "superseded_by", "employment-contract")?;
            if next["status"] != "draft" {
                last = last.min(
                    day(next, "start_date")?
                        .pred_opt()
                        .ok_or("invalid successor date")?,
                );
            }
        }
        Ok(last)
    }

    // A group approver or task owner can work for a different entity.
    // Their role in the current directory is not historical proof of authority.
    fn actor(&self, v: &Value, field: &str, when: NaiveDate) -> Check<()> {
        let p = self.link(v, field, "person")?;
        need(
            p["status"] != "planned"
                && (p["status"] != "departed" || !p["end_date"].is_null())
                && day(p, "start_date")? <= when
                && when <= through(p, "end_date")?,
            "the approver or task owner must have service on the recorded day",
        )
    }
}

#[derive(Default)]
struct Claims<'a> {
    seats: HashSet<(&'a str, u64)>,
    funding: HashSet<(&'a str, &'a str, u64)>,
    contracts: HashSet<&'a str>,
    assignments: HashSet<&'a str>,
    completions: HashSet<&'a str>,
    receipts: HashMap<&'a str, &'a str>,
}

impl<'a> Directory<'a> {
    fn position(
        &self,
        v: &'a Value,
        entity: &'a str,
        role: &str,
        signed: NaiveDate,
        claims: &mut Claims<'a>,
    ) -> Check<Option<&'a str>> {
        let seat = v["seat"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("use a positive seat number")?;
        let source = text(v, "funding_ref")?;
        let authorized = day(v, "approved_on")?;
        need(
            authorized <= signed && self.separate_receipt(source),
            "approve the position by signature and cite separate funding evidence",
        )?;
        self.actor(v, "approved_by", authorized)?;
        let req = match text(v, "route")? {
            "direct" if seat == 1 && v["requisition"].is_null() => None,
            "requisition" => {
                let q = self.link(v, "requisition", "job-requisition")?;
                let key = id(q)?;
                need(
                    self.entity(q)? == entity && self.ref_id(q, "role", "role")? == role,
                    "the requisition must cover the employing entity and role",
                )?;
                need(
                    q["state"] != "draft"
                        && day(q, "opened_at")? <= signed
                        && signed <= through(q, "closed_at")?,
                    "the contract must be signed within the non-draft requisition window",
                )?;
                need(
                    q["headcount"].as_u64().is_some_and(|count| seat <= count)
                        && claims.seats.insert((key, seat)),
                    "claim each requisition seat once within the approved headcount",
                )?;
                Some(key)
            }
            _ => return Err("select a requisition and seat, or a direct appointment with seat 1"),
        };
        need(
            claims.funding.insert((entity, source, seat)),
            "a funded position cannot support two appointments",
        )?;
        Ok(req)
    }

    fn appointment(
        &self,
        r: Record<'a>,
        claims: &mut Claims<'a>,
        budget: &mut usize,
    ) -> Check<Appointment<'a>> {
        let v = r.value;
        let key = id(v)?;
        need(
            Some(key) == r.path.strip_suffix(".yaml") && self.get(key, "workforce-entry").is_ok(),
            "use the workforce entry path as its unambiguous ID",
        )?;
        need(
            text(v, "pii_class")? != "none",
            "classify personal data for the appointment and task owners",
        )?;
        let entity = self.entity(v)?;
        let c = self.link(v, "contract", "employment-contract")?;
        let assignment = self.link(v, "assignment", "work-assignment")?;
        let plan = self.link(v, "plan", "onboarding-plan")?;
        let role = self.ref_id(c, "role", "role")?;
        let person = self.ref_id(c, "person", "person")?;
        need(
            self.entity(c)? == entity
                && self.entity(assignment)? == entity
                && self.entity(plan)? == entity
                && self.ref_id(assignment, "person", "person")? == person
                && self.ref_id(assignment, "role", "role")? == role,
            "match the employer, person and role across contract, assignment and plan",
        )?;
        let signed = day(c, "signed_date")?;
        let start = day(c, "start_date")?;
        let last = self.last_day(c)?;
        let end = through(assignment, "effective_through")?;
        need(
            matches!(
                c["status"].as_str(),
                Some("signed" | "active" | "terminated" | "superseded")
            ) && c["signed_documents"].as_array().is_some_and(|docs| {
                docs.iter()
                    .filter_map(Value::as_str)
                    .any(|s| visible_label(s) && !self.pay_statements.contains(s))
            }) && signed <= last
                && day(assignment, "effective_from")? == start
                && start <= last.min(end)
                && (end == NaiveDate::MAX || end <= last)
                && assignment["allocation_bps"]
                    .as_u64()
                    .is_some_and(|n| (1..=10000).contains(&n)),
            "use a signed contract and an initial assignment within its service dates",
        )?;
        need(
            day(plan, "effective_from")? <= start
                && start <= through(plan, "effective_to")?
                && plan["applies_to_roles"].as_array().is_none_or(|roles| {
                    roles.is_empty()
                        || roles.iter().any(|k| {
                            k.as_str()
                                .and_then(|s| self.get(s, "role").ok())
                                .and_then(|v| v["id"].as_str())
                                == Some(role)
                        })
                }),
            "use a plan in force for the role on its start date",
        )?;
        let requisition = self.position(v, entity, role, signed, claims)?;
        let contract = id(c)?;
        let assignment = id(assignment)?;
        need(
            claims.contracts.insert(contract) && claims.assignments.insert(assignment),
            "link each employment contract and initial assignment to one entry",
        )?;
        let term = Term {
            start,
            signed,
            last: last.min(end),
        };
        let tasks = self.tasks(v, plan, &term, claims, budget, person)?;
        Ok(Appointment {
            key,
            entity,
            contract,
            assignment,
            plan: id(plan)?,
            role,
            requisition,
            seat: v["seat"].as_u64().unwrap_or_default(),
            approved_on: day(v, "approved_on")?,
            term,
            tasks,
        })
    }
}

struct Term {
    start: NaiveDate,
    signed: NaiveDate,
    last: NaiveDate,
}

struct Milestone<'a> {
    key: &'a str,
    due: NaiveDate,
    completed: Option<NaiveDate>,
}

struct Appointment<'a> {
    key: &'a str,
    entity: &'a str,
    contract: &'a str,
    assignment: &'a str,
    plan: &'a str,
    role: &'a str,
    requisition: Option<&'a str>,
    seat: u64,
    approved_on: NaiveDate,
    term: Term,
    tasks: Vec<Milestone<'a>>,
}

impl<'a> Directory<'a> {
    fn tasks(
        &self,
        v: &'a Value,
        plan: &'a Value,
        term: &Term,
        claims: &mut Claims<'a>,
        budget: &mut usize,
        person: &'a str,
    ) -> Check<Vec<Milestone<'a>>> {
        let templates = plan["tasks"]
            .as_array()
            .ok_or("supply an onboarding checklist")?;
        *budget = budget
            .checked_sub(templates.len())
            .ok_or("reduce the number of expanded onboarding tasks")?;
        let mut recorded = HashMap::new();
        for row in v["tasks"].as_array().into_iter().flatten() {
            need(
                recorded.insert(label(row, "key")?, row).is_none(),
                "record each onboarding task at most once",
            )?;
        }
        let mut required = Vec::new();
        let mut keys = HashSet::new();
        for task in templates {
            let key = label(task, "key")?;
            need(keys.insert(key), "use unique plan task keys")?;
            let offset = task["due_offset_days"]
                .as_i64()
                .and_then(TimeDelta::try_days)
                .ok_or("supply a valid task deadline offset")?;
            let due = term
                .start
                .checked_add_signed(offset)
                .filter(|d| (1..=9999).contains(&d.year()))
                .ok_or("the task deadline is outside the calendar")?;
            let mut completed = None;
            if let Some(row) = recorded.remove(key) {
                need(
                    day(row, "due_date")? == due,
                    "calculate each due date from the hire date and plan offset",
                )?;
                self.link(row, "owner", "person")?;
                let done = row["status"] == "completed";
                need(
                    done == row["completed_at"].is_string(),
                    "only completed tasks have a completion date",
                )?;
                if done || !row["evidence_ref"].is_null() {
                    let proof = text(row, "evidence_ref").unwrap_or_default();
                    need(
                        *claims.receipts.entry(proof).or_insert(person) == person,
                        "use distinct onboarding receipts for different people",
                    )?;
                    need(
                        self.task_receipt(proof) && (!done || claims.completions.insert(proof)),
                        "use a separate private receipt for task evidence and a distinct reference for each completion",
                    )?;
                }
                if done {
                    let when = day(row, "completed_at")?;
                    need(
                        term.signed <= when && when <= term.last,
                        "complete tasks between signature and the last assignment day",
                    )?;
                    self.actor(row, "owner", when)?;
                    completed = Some(when);
                }
            }
            if task["mandatory"] == true {
                required.push(Milestone {
                    key,
                    due,
                    completed,
                });
            }
        }
        need(
            recorded.is_empty(),
            "match recorded tasks to the selected plan",
        )?;
        Ok(required)
    }
}

// One small template linked repeatedly can otherwise expand quadratically.
const TASK_LIMIT: usize = 100_000;

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let mut entries = records
        .iter()
        .filter(|r| r.slug == "workforce-entry")
        .peekable();
    if entries.peek().is_none() {
        return;
    }
    let Ok(data) = Directory::new(records) else {
        errors.push(
            "Layer 4: resolve the employment contracts and terminations for workforce entries."
                .into(),
        );
        return;
    };
    let mut claims = Claims::default();
    let mut budget = TASK_LIMIT;
    for r in entries {
        if let Err(message) = data.appointment(*r, &mut claims, &mut budget) {
            errors.push(format!("Layer 4: {}: {message}.", r.path));
        }
    }
}
