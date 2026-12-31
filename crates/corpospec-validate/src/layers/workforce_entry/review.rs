use super::*;

/// A review of effective service dates using the current checkout.
/// Restricted to operational keys, calendar dates and counts.
#[derive(Debug, Serialize)]
pub struct Report {
    pub as_of: NaiveDate,
    pub entity: Option<String>,
    pub passed: bool,
    pub active: usize,
    pub ready: usize,
    pub due: usize,
    pub overdue: usize,
    pub unlinked_contracts: usize,
    pub unmatched_seats: u64,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub entity: String,
    pub role: String,
    pub contract: String,
    pub assignment: String,
    pub plan: String,
    pub route: corpospec_types::onboarding_plan::HiringRoute,
    pub requisition: Option<String>,
    pub seat: u64,
    pub approved_on: NaiveDate,
    pub signed_on: NaiveDate,
    pub starts_on: NaiveDate,
    pub state: Readiness,
    pub completed: usize,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Scheduled,
    NoRequirements,
    Pending,
    Due,
    Overdue,
    Ready,
    Ended,
}

#[derive(Debug, Serialize)]
pub struct Task {
    pub key: String,
    pub due_on: NaiveDate,
    pub completed_on: Option<NaiveDate>,
    pub timing: Timing,
    pub days_late: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    Upcoming,
    Due,
    Overdue,
    Completed,
    CompletedLate,
    IncompleteAtEnd,
}

impl Appointment<'_> {
    fn project(self, as_of: NaiveDate) -> Entry {
        use corpospec_types::onboarding_plan::HiringRoute;
        let terminated = self.term.last < as_of;
        let cutoff = as_of.min(self.term.last);
        let mut tasks = Vec::new();
        let mut completed = 0;
        for milestone in self.tasks {
            let done = milestone.completed.filter(|d| *d <= cutoff);
            let delay = (done.unwrap_or(cutoff) - milestone.due).num_days().max(0);
            let timing = if done.is_some() {
                completed += 1;
                if delay > 0 {
                    Timing::CompletedLate
                } else {
                    Timing::Completed
                }
            } else if terminated {
                Timing::IncompleteAtEnd
            } else if delay > 0 {
                Timing::Overdue
            } else if cutoff == milestone.due {
                Timing::Due
            } else {
                Timing::Upcoming
            };
            tasks.push(Task {
                key: milestone.key.to_owned(),
                due_on: milestone.due,
                completed_on: done,
                timing,
                days_late: delay,
            });
        }
        tasks.sort_by(|a, b| (a.due_on, &a.key).cmp(&(b.due_on, &b.key)));
        let state = if terminated {
            Readiness::Ended
        } else if as_of < self.term.start {
            Readiness::Scheduled
        } else if tasks.is_empty() {
            Readiness::NoRequirements
        } else if completed == tasks.len() {
            Readiness::Ready
        } else if tasks.iter().any(|t| t.timing == Timing::Overdue) {
            Readiness::Overdue
        } else if tasks.iter().any(|t| t.timing == Timing::Due) {
            Readiness::Due
        } else {
            Readiness::Pending
        };
        Entry {
            id: self.key.to_owned(),
            entity: self.entity.to_owned(),
            contract: self.contract.to_owned(),
            assignment: self.assignment.to_owned(),
            plan: self.plan.to_owned(),
            role: self.role.to_owned(),
            route: if self.requisition.is_some() {
                HiringRoute::Requisition
            } else {
                HiringRoute::Direct
            },
            requisition: self.requisition.map(str::to_owned),
            seat: self.seat,
            approved_on: self.approved_on,
            signed_on: self.term.signed,
            starts_on: self.term.start,
            state,
            completed,
            tasks,
        }
    }
}

/// Pass all registered records, including terminations and later task
/// completions, from a validated checkout. Dates are inclusive. An absent
/// task never counts as done and an empty scope never passes.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> ValidationResult<Report> {
    review_with_contracts(records, as_of, entity).map(|(report, _)| report)
}

/// Canonical employment contract IDs visible by the cutoff.
#[derive(Debug, Default)]
pub struct ContractScope<'a> {
    /// Signed, unexpired contracts, including those awaiting their start day.
    pub signed: Vec<&'a str>,
    /// Predecessors with no independent end where a replacement took effect
    /// before it was signed. No details of the later signature are returned.
    pub unconfirmed_ends: Vec<&'a str>,
}

/// Include standalone contracts and scheduled commitments alongside today's
/// active assignments without changing the readiness calculation.
pub fn review_with_contracts<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
) -> ValidationResult<(Report, ContractScope<'a>)> {
    let mut roots = Vec::new();
    for (path, value) in records {
        if roots.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schemas::schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Supply only registered company records."))?;
        roots.push(Record { slug, path, value });
    }
    evaluate(&roots, date(as_of).map_err(ValidationError::msg)?, entity)
        .map_err(ValidationError::msg)
}

fn evaluate<'a>(
    records: &[Record<'a>],
    cutoff: NaiveDate,
    entity: Option<&str>,
) -> Check<(Report, ContractScope<'a>)> {
    let data = Directory::new(records)?;
    let entity = entity.map(|key| id(data.get(key, "entity")?)).transpose()?;
    let mut output = Report {
        as_of: cutoff,
        entity: entity.map(str::to_owned),
        passed: false,
        active: 0,
        ready: 0,
        due: 0,
        overdue: 0,
        unlinked_contracts: 0,
        unmatched_seats: 0,
        entries: Vec::new(),
    };
    let mut claims = Claims::default();
    let mut budget = TASK_LIMIT;
    let mut fills = HashMap::<&str, u64>::new();
    for r in records.iter().filter(|r| r.slug == "workforce-entry") {
        let entry = data.appointment(*r, &mut claims, &mut budget)?;
        if entry.term.signed > cutoff || entity.is_some_and(|e| e != entry.entity) {
            continue;
        }
        if let Some(key) = entry.requisition {
            *fills.entry(key).or_default() += 1;
        }
        let row = entry.project(cutoff);
        if !matches!(row.state, Readiness::Scheduled | Readiness::Ended) {
            output.active += 1;
            output.ready += usize::from(row.state == Readiness::Ready);
            output.due += row.tasks.iter().filter(|t| t.timing == Timing::Due).count();
            output.overdue += row
                .tasks
                .iter()
                .filter(|t| t.timing == Timing::Overdue)
                .count();
        }
        output.entries.push(row);
    }
    let active_contracts: HashSet<_> = output
        .entries
        .iter()
        .filter(|r| !matches!(r.state, Readiness::Scheduled | Readiness::Ended))
        .map(|r| r.contract.as_str())
        .collect();
    // A missing file must not make the remaining appointments appear complete.
    // Count signed appointments by the signature day even if service starts later.
    let mut contracts = ContractScope::default();
    for r in records
        .iter()
        .filter(|r| matches!(r.slug, "employment-contract" | "job-requisition"))
    {
        let v = r.value;
        let employer = data.entity(v)?;
        if entity.is_some_and(|e| e != employer) {
            continue;
        }
        let key = id(v)?;
        need(
            data.get(key, r.slug).is_ok(),
            "use unambiguous contract and requisition IDs",
        )?;
        if r.slug == "employment-contract" {
            if v["status"] == "draft" || day(v, "signed_date")? > cutoff {
                continue;
            }
            if cutoff <= data.last_day(v)? {
                contracts.signed.push(key);
                if day(v, "start_date")? <= cutoff && !active_contracts.contains(key) {
                    output.unlinked_contracts += 1;
                }
            } else if cutoff <= data.stated_end(v)? {
                // Only a successor can shorten the otherwise applicable term.
                let next = data.link(v, "superseded_by", "employment-contract")?;
                if day(next, "signed_date")? > cutoff {
                    contracts.unconfirmed_ends.push(key);
                }
            }
        } else if v["state"] == "filled"
            && day(v, "opened_at")? <= cutoff
            && (v["closed_at"].is_null() || day(v, "closed_at")? <= cutoff)
        {
            let count = v["headcount"].as_u64().ok_or("supply positive headcount")?;
            output.unmatched_seats = output
                .unmatched_seats
                .checked_add(
                    count
                        .checked_sub(fills.get(key).copied().unwrap_or_default())
                        .ok_or("check filled positions")?,
                )
                .ok_or("too many filled positions")?;
        }
    }
    output
        .entries
        .sort_by(|a, b| (a.starts_on, &a.id).cmp(&(b.starts_on, &b.id)));
    output.passed = output.active > 0
        && output.active == output.ready
        && output.unlinked_contracts == 0
        && output.unmatched_seats == 0;
    contracts.signed.sort_unstable();
    contracts.unconfirmed_ends.sort_unstable();
    Ok((output, contracts))
}
