use super::*;
use crate::{ValidationError, ValidationResult, schemas::schema_for_path};
use corpospec_types::service_series::ServiceSeries;
use serde::Serialize;

/// Subject counts and requirement counts have different denominators.
/// One subject is a person/employer today or one operator/session/UTC day.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub subjects: usize,
    pub unassessed: usize,
    pub outside_scope: usize,
    pub required: usize,
    pub completed: usize,
    pub waived: usize,
    pub expired: usize,
    pub overdue: usize,
    pub pending: usize,
    pub missing: usize,
}

impl Coverage {
    fn covered(&self) -> bool {
        self.unassessed == 0 && self.required == self.completed
    }

    fn include(&mut self, other: &Self) {
        self.subjects += other.subjects;
        self.unassessed += other.unassessed;
        self.outside_scope += other.outside_scope;
        self.required += other.required;
        self.completed += other.completed;
        self.waived += other.waived;
        self.expired += other.expired;
        self.overdue += other.overdue;
        self.pending += other.pending;
        self.missing += other.missing;
    }

    fn unknown(&mut self) {
        self.subjects += 1;
        self.unassessed += 1;
    }

    // An open renewal never erases a valid earlier completion. A failed
    // check has one reason, even when several assignments are on file.
    fn assess(&mut self, records: &[Assignment], date: NaiveDate) {
        self.required += 1;
        let (mut waiver, mut expired, mut overdue, mut pending) = (false, false, false, false);
        for r in records.iter().filter(|r| r.assigned <= date) {
            if r.waiver {
                waiver |= date <= r.last;
            } else if r.done.is_some_and(|done| done <= date) {
                if date <= r.last {
                    self.completed += 1;
                    return;
                }
                expired = true;
            } else {
                overdue |= date > r.due;
                pending = true;
            }
        }
        if waiver {
            self.waived += 1;
        } else if expired {
            self.expired += 1;
        } else if overdue {
            self.overdue += 1;
        } else if pending {
            self.pending += 1;
        } else {
            self.missing += 1;
        }
    }
}

/// Aggregate only. A complete report checks recorded credentials against
/// the supplied policies. It cannot certify attendance or verify a receipt.
#[derive(Debug, Serialize)]
pub struct Report {
    pub basis: &'static str,
    pub receipts_verified: bool,
    pub as_of: String,
    pub single_entity: bool,
    pub current: Coverage,
    pub delivered_sessions: u64,
    pub delivered: Coverage,
    pub days: BTreeMap<String, Coverage>,
    pub passed: bool,
}

impl Register<'_> {
    fn assess(
        &self,
        person: &str,
        owner: &str,
        scope: &Scope<'_>,
        date: NaiveDate,
        operator: bool,
        budget: &mut Budget,
    ) -> Check<Coverage> {
        let mut result = Coverage::default();
        if !scope.supported() {
            result.unknown();
            return Ok(result);
        }
        result.subjects = 1;
        let mut policies = false;
        budget.spend(self.policies.len())?;
        for (&module, policy) in &self.policies {
            if policy.entity != owner || !policy.mandatory || !policy.effective(date) {
                continue;
            }
            policies = true;
            if !policy.roles.is_empty() {
                if scope.roles.is_empty() {
                    result.unassessed = 1;
                    continue;
                }
                budget.spend(policy.roles.len().min(scope.roles.len()))?;
                if scope.roles.is_disjoint(&policy.roles) {
                    if scope
                        .unplaced_role
                        .is_some_and(|role| policy.roles.contains(role))
                    {
                        result.unassessed = 1;
                    }
                    continue;
                }
            }
            let records = self
                .assignments
                .get(&(person, module))
                .map(Vec::as_slice)
                .unwrap_or_default();
            budget.spend(records.len())?;
            result.assess(records, date);
        }
        if !policies || (operator && result.required == 0) {
            // Changing an operator to a role outside the written policy
            // cannot turn a gap in delivery coverage into a pass.
            result.unassessed = 1;
        } else if result.unassessed == 0 && result.required == 0 {
            result.outside_scope = 1;
        }
        Ok(result)
    }

    fn current(
        &self,
        records: &[Record<'_>],
        cutoff: NaiveDate,
        selected: Option<&str>,
        budget: &mut Budget,
    ) -> Check<Coverage> {
        let mut result = Coverage::default();
        let as_of = cutoff.to_string();
        for r in records.iter().filter(|r| r.slug == "person") {
            let person = r.value;
            let name = id(person)?;
            self.directory.get(name, "person")?;
            let in_window = person["start_date"]
                .as_str()
                .is_none_or(|first| first <= as_of.as_str())
                && person["end_date"]
                    .as_str()
                    .is_none_or(|last| last >= as_of.as_str());
            // A future hire or past departure may have a conflicting dated
            // job. Check that evidence before excluding the person.
            if !in_window && !self.positions.contains_key(name) {
                continue;
            }
            let unclear = !serves(person, &as_of) || person["start_date"].is_null();
            let scopes = self.scopes(person, cutoff, budget)?;
            if scopes.is_empty() && in_window {
                // A missing employer cannot silently remove somebody from
                // an entity-filtered review.
                result.unknown();
            }
            for (owner, scope) in scopes {
                if (!in_window && !scope.dated_position)
                    || selected.is_some_and(|entity| entity != owner)
                {
                    continue;
                }
                if unclear {
                    result.unknown();
                    continue;
                }
                result.include(&self.assess(name, owner, &scope, cutoff, false, budget)?);
            }
        }
        Ok(result)
    }

    fn delivered(
        &self,
        series: &sessions::Series,
        days: &mut BTreeMap<String, Coverage>,
        budget: &mut Budget,
    ) -> Check<()> {
        let visible = series
            .sessions
            .iter()
            .filter(|s| s.state == sessions::State::Delivered)
            .map(|s| s.key)
            .collect::<BTreeSet<_>>();
        let source = self.directory.get(&series.id, "service-series")?;
        let input =
            ServiceSeries::deserialize(source).map_err(|_| "check service series fields")?;
        for session in input.sessions.iter().filter(|s| visible.contains(&s.key)) {
            let person = self.directory.get(&session.operator.0, "person")?;
            let (start, end) = sessions::work_days(session)?;
            budget.spend((end - start).num_days() as usize + 1)?;
            for date in start.iter_days().take_while(|day| *day <= end) {
                need(
                    days.len() < 100_000 || days.contains_key(&date.to_string()),
                    "limit the training timeline to 100,000 distinct work days",
                )?;
                let row = days.entry(date.to_string()).or_default();
                let scopes = self.scopes(person, date, budget)?;
                match scopes.get(series.entity.as_str()) {
                    Some(scope) if person["start_date"].is_string() => {
                        row.include(&self.assess(
                            id(person)?,
                            &series.entity,
                            scope,
                            date,
                            true,
                            budget,
                        )?);
                    }
                    _ => row.unknown(),
                }
            }
        }
        Ok(())
    }
}

/// Pass the complete schema-valid snapshot, including the booking sources.
/// Session controls run across the full snapshot before selecting an entity.
/// Use a calendar cutoff. Historical results reflect the current register,
/// since training records have no independent recording timestamp.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> ValidationResult<Report> {
    let cutoff = sessions::day(as_of).map_err(ValidationError::msg)?;
    let mut roots = Vec::new();
    for (path, value) in records {
        if roots.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Supply only registered company records."))?;
        roots.push(Record { slug, path, value });
    }
    let mut budget = Budget::new();
    let register = Register::new(&roots, &mut budget).map_err(ValidationError::msg)?;
    let delivery = sessions::replay(&roots, cutoff, entity).map_err(|_| {
        ValidationError::msg("Check the selected entity and the service series register.")
    })?;
    let current = register
        .current(&roots, cutoff, delivery.entity.as_deref(), &mut budget)
        .map_err(ValidationError::msg)?;
    let mut days = BTreeMap::new();
    for series in &delivery.series {
        register
            .delivered(series, &mut days, &mut budget)
            .map_err(ValidationError::msg)?;
    }
    let mut delivered = Coverage::default();
    for row in days.values() {
        delivered.include(row);
    }
    let passed =
        current.required + delivered.required > 0 && current.covered() && delivered.covered();
    Ok(Report {
        basis: "recorded_training_coverage",
        receipts_verified: false,
        as_of: cutoff.to_string(),
        single_entity: entity.is_some(),
        current,
        delivered,
        delivered_sessions: delivery.totals.delivered_sessions,
        days,
        passed,
    })
}
