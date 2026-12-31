//! Eligibility is a dated record check, never proof of skill, presence or access.
//! Keep names and even person identifiers out of the report.
use super::{Catalog, NaiveDate, Result, day, optional};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Key<'a> = (&'a str, &'a str);

#[derive(Default)]
pub(crate) struct Roster<'a>(BTreeMap<Key<'a>, NaiveDate>);

impl<'a> Roster<'a> {
    fn cover(&mut self, entity: &'a str, who: &'a str, start: NaiveDate) {
        self.0
            .entry((entity, who))
            .and_modify(|d| *d = (*d).min(start))
            .or_insert(start);
    }

    pub(crate) fn coverage(
        &self,
        catalog: &Catalog<'a>,
        entity: Option<&str>,
        reference: &Value,
    ) -> Option<NaiveDate> {
        let entity = entity?;
        let target = catalog.resolve(reference)?;
        // A current holder alone cannot establish that the role is available
        // to an entity other than its explicitly recorded employer.
        if target.schema == "role" {
            let employer = &target.v["custom"]["employment_entity"];
            if !employer.is_null() && catalog.key(employer, "entity") != Some(entity) {
                return None;
            }
        }
        self.0.get(&(entity, target.path)).copied()
    }

    pub(crate) fn build(c: &Catalog<'a>, today: NaiveDate) -> Result<Self> {
        let mut result = Self::default();
        let mut entities = c.docs.iter().filter(|d| d.schema == "entity");
        let sole = entities
            .next()
            .filter(|_| entities.next().is_none())
            .map(|d| d.path);
        let mut departures = BTreeMap::new();
        let mut active = BTreeMap::new();
        for doc in &c.docs {
            let v = doc.v;
            match doc.schema {
                "termination" => {
                    if let Some(contract) = c.key(&v["contract"], "employment-contract") {
                        departures.insert(contract, day(v, "effective_date")?);
                    }
                }
                "person" => {
                    let start = optional(v, "start_date")?;
                    let end = optional(v, "end_date")?;
                    if (v["status"] == "active" || (v["status"] == "departed" && end.is_some()))
                        && start.is_none_or(|d| d <= today)
                        && end.is_none_or(|d| today <= d)
                    {
                        active.insert(doc.path, start);
                    }
                }
                _ => {}
            }
        }

        // Expired contracts and assignments must not silently fall back to
        // a stale directory role. Date ranges include each stated last day.
        let mut assigned = BTreeSet::new();
        let mut contracted = BTreeSet::new();
        let mut current_contracts = BTreeMap::<Key<'a>, NaiveDate>::new();
        let mut contracts = Vec::new();
        let mut assignments = Vec::new();
        for doc in &c.docs {
            let v = doc.v;
            if !matches!(doc.schema, "employment-contract" | "work-assignment")
                || v["status"] == "draft"
            {
                continue;
            }
            let (Some(entity), Some(person)) =
                (c.key(&v["entity"], "entity"), c.key(&v["person"], "person"))
            else {
                continue;
            };
            let Some(&entry) = active.get(person) else {
                continue;
            };
            let key = (entity, person);
            let role = c.key(&v["role"], "role");
            if doc.schema == "work-assignment" {
                assigned.insert(key);
                let first = day(v, "effective_from")?;
                if first <= today
                    && optional(v, "effective_through")?.is_none_or(|last| last >= today)
                {
                    assignments.push((key, role, first.max(entry.unwrap_or(first))));
                }
                continue;
            }

            contracted.insert(key);
            let first = day(v, "start_date")?;
            let next = c
                .resolve(&v["superseded_by"])
                .filter(|n| n.schema == "employment-contract" && n.v["status"] != "draft")
                .map(|n| day(n.v, "start_date"))
                .transpose()?;
            // A backdated start does not make a future signature available
            // today. Keep the contract in the history to prevent fallback.
            if first > today
                || day(v, "signed_date")? > today
                || optional(v, "end_date")?.is_some_and(|last| last < today)
                || departures.get(doc.path).is_some_and(|last| *last < today)
                || next.is_some_and(|replacement| replacement <= today)
            {
                continue;
            }
            let start = first.max(entry.unwrap_or(first));
            result.cover(entity, person, start);
            current_contracts
                .entry(key)
                .and_modify(|d| *d = (*d).min(start))
                .or_insert(start);
            contracts.push((key, role, start));
        }
        for (key, role, start) in assignments {
            let since = match current_contracts.get(&key) {
                Some(first) => start.max(*first),
                None if contracted.contains(&key) => continue,
                None => start,
            };
            result.cover(key.0, key.1, since);
            if let Some(role) = role {
                result.cover(key.0, role, since);
            }
        }
        for (key, role, start) in contracts {
            if !assigned.contains(&key)
                && let Some(role) = role
            {
                result.cover(key.0, role, start);
            }
        }
        for p in c.docs.iter().filter(|p| p.schema == "person") {
            let Some(&Some(start)) = active.get(p.path) else {
                continue;
            };
            let Some(entity) = (if p.v["employer"].is_null() {
                sole
            } else {
                c.key(&p.v["employer"], "entity")
            }) else {
                continue;
            };
            let key = (entity, p.path);
            if !assigned.contains(&key) && !contracted.contains(&key) {
                result.cover(entity, p.path, start);
                if let Some(role) = c.key(&p.v["role"], "role") {
                    result.cover(entity, role, start);
                }
            }
        }
        Ok(result)
    }
}
