use super::{
    Assurance, Check, EmissionsInventory, SustainabilityDisclosure, artefact, day, has_text,
    visible_label,
};
use crate::layers::{commerce::decimal, stock::SCALE};
use chrono::NaiveDate;
use corpospec_types::emissions_inventory::{EmissionScope, OrganisationalBoundary, Scope2Method};
use corpospec_types::sustainability_disclosure::DisclosureStatus;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Serialize)]
pub struct Sheet {
    pub id: String,
    pub entity: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub created: NaiveDate,
    pub filed: Option<NaiveDate>,
    /// Current record label. Suppress it if a later filing is known.
    pub declared_status: Option<DisclosureStatus>,
    pub assurance: Assurance,
    pub inventories: Vec<Inventory>,
    pub totals: Totals,
    pub location_total: Option<String>,
    pub market_total: Option<String>,
    pub findings: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Inventory {
    pub id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub created: NaiveDate,
    pub boundary: OrganisationalBoundary,
    pub lines: usize,
    pub assurance: Assurance,
    pub totals: Totals,
}

#[derive(Debug, Serialize)]
pub struct Totals {
    pub scope1: Option<String>,
    pub location: Option<String>,
    pub market: Option<String>,
    pub scope3: Option<String>,
}

impl From<[Option<i128>; 4]> for Totals {
    fn from(values: [Option<i128>; 4]) -> Self {
        let [scope1, location, market, scope3] = values.map(|n| n.map(display));
        Self {
            scope1,
            location,
            market,
            scope3,
        }
    }
}

pub(super) fn display(value: i128) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let n = value.unsigned_abs();
    let unit = SCALE as u128;
    format!("{sign}{}.{:09}", n / unit, n % unit)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

fn add(a: i128, b: i128) -> Check<i128> {
    a.checked_add(b)
        .ok_or("Emissions total exceeds supported range.")
}

fn number(v: &Value) -> Check<i128> {
    decimal(v, SCALE)
        .filter(|n| *n >= 0)
        .ok_or("Use nonnegative reported amounts with at most nine decimal places.")
}

#[derive(Default)]
struct Coverage {
    periods: Vec<(NaiveDate, NaiveDate, i128)>,
    // Match alternative estimates by interval and unit. Equal annual
    // totals can conceal conflicting monthly activity.
    energy: BTreeMap<(NaiveDate, NaiveDate, String), i128>,
}

impl Coverage {
    fn total(&mut self, start: NaiveDate, end: NaiveDate) -> Check<Option<i128>> {
        self.periods.sort_unstable();
        let mut next = Some(start);
        let mut sum = 0;
        for &(from, to, amount) in &self.periods {
            if Some(from) != next {
                return Ok(None);
            }
            sum = add(sum, amount)?;
            next = to.succ_opt();
        }
        Ok((next == end.succ_opt()).then_some(sum))
    }
}

fn inventory(
    value: &Value,
    coverage: &mut [Coverage; 4],
    findings: &mut Vec<&'static str>,
) -> Check<Inventory> {
    let i =
        EmissionsInventory::deserialize(value).map_err(|_| "Cannot read emissions inventory.")?;
    let (start, end) = (
        day(&i.reporting_period_start.0)?,
        day(&i.reporting_period_end.0)?,
    );
    let mut parts = [None; 4];
    let mut activities = HashSet::new();
    let mut repeated = [false; 4];
    for (n, line) in i.lines.iter().enumerate() {
        let bucket = match (line.scope, line.scope2_method, line.scope3_category) {
            (EmissionScope::Scope1, None, None) => 0,
            (EmissionScope::Scope2, Some(Scope2Method::LocationBased), None) => 1,
            (EmissionScope::Scope2, Some(Scope2Method::MarketBased), None) => 2,
            (EmissionScope::Scope3, None, Some(_)) => 3,
            _ => return Err("Invalid scope, method or category."),
        };
        let row = &value["lines"][n];
        if !visible_label(&line.activity_unit)
            || !has_text(&line.factor_source)
            || !has_text(&line.activity)
        {
            return Err("Supply activity, unit and factor source for each inventory line.");
        }
        // These legacy lines have no transaction ID. Compare the declared
        // inputs within this inventory only, not the derived (rounded) tonnes.
        // Identical quantities for different activities or methods are valid.
        let bits = |n: f64| if n == 0.0 { 0 } else { n.to_bits() };
        if !activities.insert((
            bucket,
            line.scope3_category,
            line.activity.trim(),
            bits(line.activity_quantity),
            line.activity_unit.trim(),
            bits(line.emission_factor_kg_co2e),
            line.factor_source.trim(),
        )) {
            repeated[bucket] = true;
        }
        if line.scope == EmissionScope::Scope2 {
            let item = coverage[bucket]
                .energy
                .entry((start, end, line.activity_unit.clone()))
                .or_default();
            *item = add(*item, number(&row["activity_quantity"])?)?;
        }
        parts[bucket] = Some(add(
            parts[bucket].unwrap_or_default(),
            number(&row["tco2e"])?,
        )?);
    }
    if repeated.contains(&true) {
        const REPEATED: &str = "Review repeated activity inputs within an inventory. Distinguish separate sources or purposes before adding them.";
        if !findings.contains(&REPEATED) {
            findings.push(REPEATED);
        }
        for (total, ambiguous) in parts.iter_mut().zip(repeated) {
            if ambiguous {
                *total = None;
            }
        }
    }
    for (scope, value) in coverage.iter_mut().zip(parts) {
        if let Some(value) = value {
            scope.periods.push((start, end, value));
        }
    }
    Ok(Inventory {
        id: i.id.0,
        start,
        end,
        created: day(&i.created_at.0)?,
        boundary: i.organisational_boundary,
        lines: i.lines.len(),
        assurance: Assurance {
            level: i.assurance_level,
            provider_named: i.assurance_provider.as_deref().is_some_and(visible_label),
            opinion_referenced: None,
        },
        totals: parts.into(),
    })
}

pub(super) fn sheet(
    d: SustainabilityDisclosure,
    owner: &str,
    sources: &[&Value],
    date: NaiveDate,
) -> Check<Sheet> {
    let start = day(&d.reporting_period_start.0)?;
    let end = day(&d.reporting_period_end.0)?;
    let mut inventories = Vec::new();
    let mut coverage: [Coverage; 4] = Default::default();
    let mut findings = Vec::new();
    for &source in sources {
        if day(source["created_at"]
            .as_str()
            .ok_or("Missing inventory creation date.")?)?
            <= date
        {
            inventories.push(inventory(source, &mut coverage, &mut findings)?);
        }
    }
    inventories.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
    if inventories.len() != sources.len() {
        findings.push("Some linked inventories were unavailable at the cutoff.");
    }
    if inventories.iter().any(|i| i.lines == 0) {
        findings.push("An inventory has no measured lines.");
    }
    if inventories
        .windows(2)
        .any(|p| p[0].boundary != p[1].boundary)
    {
        findings.push("Organisational boundaries differ across inventories.");
    }
    let mut values = [None; 4];
    if findings.is_empty() {
        for (n, scope) in coverage.iter_mut().enumerate() {
            values[n] = scope.total(start, end)?;
            if values[n].is_none() && !scope.periods.is_empty() {
                findings.push(
                    [
                        "Scope 1 periods overlap or have gaps.",
                        "Location-based periods overlap or have gaps.",
                        "Market-based periods overlap or have gaps.",
                        "Scope 3 periods overlap or have gaps.",
                    ][n],
                );
            }
        }
        if values[1].is_some() && values[2].is_some() && coverage[1].energy != coverage[2].energy {
            findings.push("Scope 2 alternatives use different activity totals, periods or units.");
        }
    }
    let [one, location, market, three] = values;
    if findings.is_empty()
        && (one.is_none() || three.is_none() || (location.is_none() && market.is_none()))
    {
        findings
            .push("Require reported lines for Scope 1, at least one Scope 2 method and Scope 3.");
    }
    let (location_total, market_total) = match (one, three) {
        (Some(a), Some(b)) if findings.is_empty() => {
            let both = add(a, b)?;
            (
                location.map(|n| add(n, both)).transpose()?.map(display),
                market.map(|n| add(n, both)).transpose()?.map(display),
            )
        }
        _ => (None, None),
    };
    if d.assurance_opinion_ref
        .as_ref()
        .is_some_and(|p| !artefact(&p.0))
    {
        return Err("Use a well-formed opaque reference for the assurance opinion.");
    }
    let assurance = Assurance {
        level: d.assurance_level,
        provider_named: d.assurance_provider.as_deref().is_some_and(visible_label),
        opinion_referenced: Some(d.assurance_opinion_ref.is_some()),
    };
    if !assurance.complete() || inventories.iter().any(|i| !i.assurance.complete()) {
        findings.push("Review assurance level, provider and disclosure opinion metadata.");
    }
    let filed = d.filed_at.map(|f| day(&f.0)).transpose()?;
    if d.status == DisclosureStatus::Filed && filed.is_none() {
        findings.push("Record a filing date for a disclosure marked filed.");
    }
    if d.status == DisclosureStatus::Draft && filed.is_some_and(|day| day <= date) {
        findings.push("Reconcile the draft status with the recorded filing date.");
    }
    Ok(Sheet {
        id: d.id.0,
        entity: owner.into(),
        start,
        end,
        created: day(&d.created_at.0)?,
        declared_status: filed.is_none_or(|day| day <= date).then_some(d.status),
        filed: filed.filter(|f| *f <= date),
        assurance,
        inventories,
        totals: values.into(),
        location_total,
        market_total,
        findings,
    })
}
