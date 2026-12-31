//! Effective training policy, private receipts and dated staff assignments.
//! Structural errors are invalid records. Coverage gaps are review results.
use super::{
    foundation::Record,
    sessions,
    workforce::serves,
    workforce_entry::{Check, Directory, day, id, need, through},
};
use chrono::{Months, NaiveDate};
use corpospec_types::{
    common::PiiClass,
    training_module::{TrainingCompletion, TrainingCompletionStatus as Status, TrainingModule},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod review;
pub use review::{Coverage, Report, review};

#[cfg(test)]
mod tests;

struct Policy<'a> {
    entity: &'a str,
    roles: BTreeSet<&'a str>,
    first: NaiveDate,
    last: NaiveDate,
    mandatory: bool,
    months: Option<Months>,
}

impl Policy<'_> {
    fn effective(&self, date: NaiveDate) -> bool {
        self.first <= date && date <= self.last
    }
}

struct Position<'a> {
    entity: &'a str,
    role: &'a str,
    first: NaiveDate,
    last: NaiveDate,
    contract: bool,
}

#[derive(Default)]
struct Scope<'a> {
    roles: BTreeSet<&'a str>,
    // A directory role without an employer cannot be assigned arbitrarily
    // when several employers have concurrent roles on this date.
    unplaced_role: Option<&'a str>,
    dated_position: bool,
    contract_known: bool,
    in_contract: bool,
    active: bool,
}

impl Scope<'_> {
    fn supported(&self) -> bool {
        self.active && (!self.contract_known || self.in_contract)
    }
}

struct Assignment {
    assigned: NaiveDate,
    due: NaiveDate,
    done: Option<NaiveDate>,
    last: NaiveDate,
    waiver: bool,
}

struct Register<'a> {
    directory: Directory<'a>,
    policies: BTreeMap<&'a str, Policy<'a>>,
    positions: BTreeMap<&'a str, Vec<Position<'a>>>,
    assignments: BTreeMap<(&'a str, &'a str), Vec<Assignment>>,
}

// Bound expansion of long sessions, concurrent roles and renewals. Never
// silently truncate a review or count a partial day as covered.
struct Budget(usize);

impl Budget {
    fn new() -> Self {
        Self(2_000_000)
    }

    fn spend(&mut self, n: usize) -> Check<()> {
        self.0 = self
            .0
            .checked_sub(n)
            .ok_or("training review is too large")?;
        Ok(())
    }
}

impl<'a> Register<'a> {
    fn new(records: &[Record<'a>], budget: &mut Budget) -> Check<Self> {
        budget.spend(records.len())?;
        let directory = Directory::new(records)?;
        let mut policies = BTreeMap::new();
        let mut positions = BTreeMap::<_, Vec<_>>::new();
        let mut proofs = BTreeSet::new();
        for r in records {
            let v = r.value;
            match r.slug {
                "person" => {
                    let last = through(v, "end_date")?;
                    if !v["start_date"].is_null() {
                        need(
                            day(v, "start_date")? <= last,
                            "order each person's service start and end dates",
                        )?;
                    }
                }
                "training-module" => {
                    let module = TrainingModule::deserialize(v)
                        .map_err(|_| "check training module field types")?;
                    let key = id(v)?;
                    directory.get(key, "training-module")?;
                    let mut roles = BTreeSet::new();
                    for role in &module.mandatory_for_roles {
                        need(
                            roles.insert(id(directory.get(&role.0, "role")?)?),
                            "list each required role once per training module",
                        )?;
                    }
                    let policy = Policy {
                        entity: directory.entity(v)?,
                        roles,
                        first: day(v, "effective_from")?,
                        last: through(v, "effective_to")?,
                        mandatory: module.mandatory,
                        months: module.recertification_months.map(|m| Months::new(m as u32)),
                    };
                    need(
                        policy.first <= policy.last
                            && module.duration_minutes > 0
                            && module.recertification_months.is_none_or(|m| m > 0),
                        "use ordered training policy dates, positive duration and positive refresher months",
                    )?;
                    policies.insert(key, policy);
                }
                "work-assignment" | "employment-contract" => {
                    let contract = r.slug == "employment-contract";
                    let (first, last) = if contract {
                        if let Some(docs) = v["signed_documents"].as_array() {
                            proofs.extend(docs.iter().filter_map(Value::as_str));
                        }
                        if v["status"] == "draft" {
                            continue;
                        }
                        (day(v, "start_date")?, directory.last_day(v)?)
                    } else {
                        (day(v, "effective_from")?, through(v, "effective_through")?)
                    };
                    positions
                        .entry(directory.ref_id(v, "person", "person")?)
                        .or_default()
                        .push(Position {
                            entity: directory.entity(v)?,
                            role: directory.ref_id(v, "role", "role")?,
                            first,
                            last,
                            contract,
                        });
                }
                // A service register is not also the operator's training receipt.
                "service-series" => {
                    if let Some(rows) = v["sessions"].as_array() {
                        proofs.extend(rows.iter().flat_map(|s| {
                            [
                                s["delivery"]["evidence"].as_str(),
                                s["cancellation"]["evidence"].as_str(),
                            ]
                            .into_iter()
                            .flatten()
                        }));
                    }
                }
                _ => {}
            }
        }
        let mut register = Self {
            directory,
            policies,
            positions,
            assignments: BTreeMap::new(),
        };
        let mut starts = BTreeSet::new();
        let mut completions = BTreeSet::new();
        let mut trainees = BTreeMap::new();
        for r in records.iter().filter(|r| r.slug == "training-completion") {
            let v = r.value;
            let completion = TrainingCompletion::deserialize(v)
                .map_err(|_| "check training completion field types")?;
            need(
                r.path.strip_suffix(".yaml") == Some(id(v)?)
                    && completion.pii_class != PiiClass::None,
                "match the training completion ID to its file and classify it as personal data",
            )?;
            register.directory.get(id(v)?, r.slug)?;
            let who = register.directory.get(&completion.person.0, "person")?;
            let key = (
                id(who)?,
                register.directory.ref_id(v, "module", "training-module")?,
            );
            let policy = register
                .policies
                .get(key.1)
                .ok_or("identify a local training module")?;
            let record = register.assignment(v, who, &completion, policy, budget)?;
            need(
                starts.insert((key, record.assigned)),
                "use a distinct assignment date for each renewal of a person's module",
            )?;
            if let Some(done) = record.done {
                need(
                    completions.insert((key, done)),
                    "record a person's module completion only once per day",
                )?;
            }
            if let Some(proof) = v["certificate_ref"].as_str() {
                need(
                    register.directory.task_receipt(proof) && proofs.insert(proof),
                    "cite a distinct private evidence/ receipt for each training outcome",
                )?;
                trainees.insert(
                    proof,
                    (key.0, policy.entity, record.done.unwrap_or(record.assigned)),
                );
            }
            register.assignments.entry(key).or_default().push(record);
        }
        // A hire may show the certificate to the task owner on the day
        // of completion or later. Compare the beneficiary, not the owner.
        for r in records.iter().filter(|r| r.slug == "workforce-entry") {
            for task in r.value["tasks"].as_array().into_iter().flatten() {
                if task["status"] == "completed"
                    && let Some(&(person, entity, outcome)) = task["evidence_ref"]
                        .as_str()
                        .and_then(|key| trainees.get(key))
                {
                    let assignment = register.directory.get(
                        r.value["assignment"]
                            .as_str()
                            .ok_or("link the initial work assignment")?,
                        "work-assignment",
                    )?;
                    need(
                        register.directory.ref_id(assignment, "person", "person")? == person
                            && register.directory.entity(assignment)? == entity
                            && register.directory.entity(r.value)? == entity
                            && day(task, "completed_at")? >= outcome,
                        "use the trainee's own receipt for the same employer, no earlier than its training outcome",
                    )?;
                }
            }
        }
        Ok(register)
    }

    // An undated directory role is the current assertion. Include all dated
    // roles in force as well. Deduplicate a requirement shared by many roles.
    fn scopes(
        &self,
        person: &Value,
        date: NaiveDate,
        budget: &mut Budget,
    ) -> Check<BTreeMap<&'a str, Scope<'a>>> {
        let mut scopes = BTreeMap::<_, Scope>::new();
        if !person["employer"].is_null() {
            let owner = self.directory.ref_id(person, "employer", "entity")?;
            let scope = scopes.entry(owner).or_default();
            scope.active = true;
            if !person["role"].is_null() {
                scope
                    .roles
                    .insert(self.directory.ref_id(person, "role", "role")?);
            }
        }
        if let Some(positions) = self.positions.get(id(person)?) {
            budget.spend(positions.len())?;
            for p in positions {
                let scope = scopes.entry(p.entity).or_default();
                scope.contract_known |= p.contract;
                if p.first <= date && date <= p.last {
                    scope.in_contract |= p.contract;
                    scope.dated_position = true;
                    scope.active = true;
                    scope.roles.insert(p.role);
                }
            }
        }
        scopes.retain(|_, scope| scope.active);
        if person["employer"].is_null() && !person["role"].is_null() {
            let role = self.directory.ref_id(person, "role", "role")?;
            // One dated employer supplies the missing context. Preserve both
            // the directory role and every concurrent assignment. With more
            // than one employer, defer any requirement specific to this role.
            let unique = scopes.len() == 1;
            for scope in scopes.values_mut() {
                if unique {
                    scope.roles.insert(role);
                } else {
                    scope.unplaced_role = Some(role);
                }
            }
        }
        Ok(scopes)
    }

    fn assignment(
        &self,
        v: &Value,
        who: &Value,
        c: &TrainingCompletion,
        policy: &Policy<'_>,
        budget: &mut Budget,
    ) -> Check<Assignment> {
        let assigned = day(v, "assigned_on")?;
        let due = day(v, "due_date")?;
        let mut last = through(v, "expires_on")?;
        let done = c
            .completed_on
            .as_ref()
            .map(|_| day(v, "completed_on"))
            .transpose()?;
        let waiver = c.status == Status::Waived;
        need(
            assigned <= due && assigned <= last,
            "order assignment, due and expiry dates",
        )?;
        match c.status {
            Status::Assigned | Status::Started => need(
                done.is_none()
                    && c.expires_on.is_none()
                    && c.certificate_ref.is_none()
                    && c.score_pct.is_none(),
                "omit outcome fields on an open training assignment",
            )?,
            Status::Waived => need(
                done.is_none()
                    && c.score_pct.is_none()
                    && c.expires_on.is_some()
                    && c.certificate_ref.is_some(),
                "supply a waiver receipt and last day without a score or completion",
            )?,
            Status::Expired | Status::Completed => {
                let date = done.ok_or("supply the training completion day")?;
                need(
                    date >= assigned
                        && date <= last
                        && c.certificate_ref.is_some()
                        && (c.status != Status::Expired || c.expires_on.is_some())
                        && c.score_pct
                            .is_none_or(|score| (0.0..=100.0).contains(&score)),
                    "supply ordered completion dates, a private receipt, a score in range if present and an explicit end for expired records",
                )?;
                if let Some(months) = policy.months {
                    last = last.min(
                        date.checked_add_months(months)
                            .ok_or("training refresher interval overflows the calendar")?,
                    );
                }
            }
        }
        for date in std::iter::once(assigned).chain(done) {
            need(
                policy.effective(date)
                    && day(who, "start_date")? <= date
                    && serves(who, &date.to_string())
                    && self
                        .scopes(who, date, budget)?
                        .get(policy.entity)
                        .is_some_and(Scope::supported),
                "require an effective module and service with its employer on assignment and completion",
            )?;
        }
        Ok(Assignment {
            assigned,
            due,
            done,
            last,
            waiver,
        })
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    // Module-only repositories predate the optional credentials register.
    if records.iter().any(|r| r.slug == "training-completion")
        && let Err(why) = Register::new(records, &mut Budget::new())
    {
        errors.push(format!("Layer 4: Training register. {why}."));
    }
}
