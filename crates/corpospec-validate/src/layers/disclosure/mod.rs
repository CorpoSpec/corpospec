//! Scope and availability of reported estimates. A complete period of
//! reported lines says nothing about omitted sources or external assurance.
mod impact;
mod totals;
use super::{demand, foundation::Record, stock::visible_label};
use crate::{ValidationError, ValidationResult, schemas};
use chrono::NaiveDate;
use corpospec_types::{
    emissions_inventory::{AssuranceLevel, EmissionsInventory},
    sustainability_disclosure::SustainabilityDisclosure,
};
pub use impact::{Impact, Part};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub use totals::{Inventory, Sheet, Totals};

type Check<T> = Result<T, &'static str>;
const DISCLOSURE: &str = "sustainability-disclosure";
const INVENTORY: &str = "emissions-inventory";

// Unlike labels, descriptions can contain line breaks and joining characters.
// Require at least one visible character without disclosing any of the text.
fn has_text(s: &str) -> bool {
    s.chars().any(|c| visible_label(c.encode_utf8(&mut [0; 4])))
}

// The PathRef schema permits document extensions. These are opaque keys, not
// local record IDs. Never treat a dot segment as evidence or open a file.
fn artefact(s: &str) -> bool {
    visible_label(s)
        && s.contains('/')
        && !s.contains(char::is_whitespace)
        && s.split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

fn day(s: &str) -> Check<NaiveDate> {
    s.parse::<NaiveDate>()
        .ok()
        .filter(|d| s.len() == 10 && !s.starts_with("0000") && d.to_string() == s)
        .ok_or("Expected a date in YYYY-MM-DD format.")
}

struct Register<'a>(BTreeMap<&'a str, Option<Record<'a>>>);
impl<'a> Register<'a> {
    fn lookup(&self, key: &str, slug: &str) -> Check<&'a Value> {
        self.0
            .get(key)
            .copied()
            .flatten()
            .filter(|r| r.slug == slug && !key.contains(':'))
            .map(|r| r.value)
            .ok_or("Expected an unambiguous local record of the specified type.")
    }

    fn id(&self, key: &str, slug: &str) -> Check<&'a str> {
        let v = self.lookup(key, slug)?;
        let id = v["id"]
            .as_str()
            .filter(|id| id.len() <= 1024 && visible_label(id))
            .ok_or("Use a readable local ID.")?;
        if !std::ptr::eq(v, self.lookup(id, slug)?) {
            return Err("Ambiguous disclosure source ID.");
        }
        Ok(id)
    }

    // Shared by validation and both report commands. Reject contradictory
    // assertions even when the operator chooses an earlier report cutoff.
    fn sources(&self, d: &SustainabilityDisclosure) -> Check<Vec<&'a Value>> {
        let owner = self.id(&d.entity.0, "entity")?;
        self.id(&d.id.0, DISCLOSURE)?;
        if d.reporting_period_start.0 > d.reporting_period_end.0 {
            return Err("Reversed disclosure period.");
        }
        if let Some(filed) = &d.filed_at
            && (filed.0 < d.created_at.0 || filed.0 < d.reporting_period_end.0)
        {
            return Err("Filing predates disclosure creation or the end of the reporting period.");
        }
        let mut seen = BTreeSet::new();
        let mut values = Vec::new();
        for key in &d.emission_inventory_refs {
            let id = self.id(&key.0, INVENTORY)?;
            if !seen.insert(id) {
                return Err("List each emissions inventory once, including aliases.");
            }
            let v = self.lookup(id, INVENTORY)?;
            let entity = v["entity"].as_str().ok_or("Missing inventory owner.")?;
            if self.id(entity, "entity")? != owner {
                return Err("Emissions inventory belongs to another entity.");
            }
            let start = v["reporting_period_start"]
                .as_str()
                .ok_or("Missing inventory start.")?;
            let end = v["reporting_period_end"]
                .as_str()
                .ok_or("Missing inventory end.")?;
            if start < d.reporting_period_start.0.as_str()
                || start > end
                || end > d.reporting_period_end.0.as_str()
            {
                return Err("Inventory falls outside the disclosure period.");
            }
            if let Some(filed) = &d.filed_at
                && v["created_at"]
                    .as_str()
                    .is_none_or(|day| day > filed.0.as_str())
            {
                return Err("Inventory was unavailable when the disclosure was filed.");
            }
            values.push(v);
        }
        Ok(values)
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if !records.iter().any(|r| r.slug == DISCLOSURE) {
        return;
    }
    let register = Register(demand::index(records));
    for r in records.iter().filter(|r| r.slug == DISCLOSURE) {
        if let Err(why) = SustainabilityDisclosure::deserialize(r.value)
            .map_err(|_| "Cannot read typed sustainability disclosure.")
            .and_then(|d| register.sources(&d))
        {
            errors.push(format!("Layer 4: {}: {why}", r.path));
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Assurance {
    pub level: AssuranceLevel,
    pub provider_named: bool,
    /// Inventory records have no opinion field.
    pub opinion_referenced: Option<bool>,
}

impl Assurance {
    fn complete(&self) -> bool {
        if self.level == AssuranceLevel::None {
            self.opinion_referenced != Some(true)
        } else {
            self.provider_named && self.opinion_referenced != Some(false)
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub as_of: NaiveDate,
    pub basis: &'static str,
    pub disclosures: Vec<Sheet>,
    pub impact: Option<Impact>,
    pub findings: Vec<&'static str>,
    pub passed: bool,
}

/// Pass a validated company snapshot with registered paths and their values.
/// Dates filter completed periods and created sources. Undated edits to the
/// current checkout cannot be rolled back to reconstruct a previous revision.
pub fn review<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
    entity: Option<&str>,
    disclosure: Option<&str>,
    sum_impact: Option<&str>,
) -> ValidationResult<Review> {
    let mut rows = Vec::new();
    for (path, value) in records {
        if rows.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schemas::schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Supply only registered company records."))?;
        rows.push(Record { slug, path, value });
    }
    project(&rows, as_of, entity, disclosure, sum_impact).map_err(ValidationError::msg)
}

fn project(
    rows: &[Record<'_>],
    as_of: &str,
    entity: Option<&str>,
    disclosure: Option<&str>,
    sum_impact: Option<&str>,
) -> Check<Review> {
    let date = day(as_of)?;
    let names = Register(demand::index(rows));
    let entity = entity.map(|key| names.id(key, "entity")).transpose()?;
    let selected = disclosure
        .map(|key| names.id(key, DISCLOSURE))
        .transpose()?;
    let mut disclosures = Vec::new();
    for row in rows.iter().filter(|r| r.slug == DISCLOSURE) {
        let d = SustainabilityDisclosure::deserialize(row.value)
            .map_err(|_| "Cannot read typed sustainability disclosure.")?;
        let owner = names.id(&d.entity.0, "entity")?;
        if selected.is_some_and(|id| id != d.id.0)
            || entity.is_some_and(|id| id != owner)
            || day(&d.created_at.0)? > date
            || day(&d.reporting_period_end.0)? > date
        {
            continue;
        }
        let sources = names.sources(&d)?;
        disclosures.push(totals::sheet(d, owner, &sources, date)?);
    }
    disclosures.sort_by(|a, b| a.id.cmp(&b.id));
    let mut findings = Vec::new();
    if disclosures.is_empty() {
        findings.push("No selected disclosure was created with a closed period by this date.");
    }
    let impact = if let Some(key) = sum_impact {
        if let [sheet] = disclosures.as_slice() {
            impact::compare(rows, &names, sheet, key, date, &mut findings)?
        } else {
            findings.push("Select a single available disclosure for the impact comparison.");
            None
        }
    } else {
        None
    };
    let passed = findings.is_empty() && disclosures.iter().all(|d| d.findings.is_empty());
    Ok(Review {
        as_of: date,
        basis: "Selected activities in the current checkout. Dates limit period ends and recorded availability. Assurance metadata is declarative. Coverage checks do not establish completeness, independent confirmation or compliance.",
        disclosures,
        impact,
        findings,
        passed,
    })
}
