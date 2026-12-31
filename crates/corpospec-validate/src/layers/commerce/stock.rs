//! End-of-day quantities from the same ordered postings used by Layer 4.
use super::{NANO, Record, evaluate, text};
use crate::{
    ValidationError, ValidationResult, refs::validate_path_ref_shape, schemas, visit_references,
};
use chrono::NaiveDate;
use regex::Regex;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

#[cfg(test)]
mod tests;

/// Number of integer subunits per whole unit. No unit conversions are applied.
pub const SCALE: i128 = NANO;

/// Stock identifiers must be distinguishable on a count sheet. Reject hidden
/// formatting or direction changes and labels made solely of spaces or marks.
/// Never normalize distinct lot names into a shared balance.
pub fn visible_label(label: &str) -> bool {
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}\u{2800}]|\A[\p{Z}\p{M}]*\z",
        )
        .expect("stock label character classes")
    });
    !HIDDEN.is_match(label)
}

/// One touched location for a specific revision and lot. A position can be zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    pub entity: String,
    pub item: String,
    pub lot: String,
    pub location: String,
    pub unit: String,
    /// End-of-day quantity at [`SCALE`].
    pub quantity: i128,
    pub movements: Vec<Movement>,
}

/// One side of a movement. A transfer has opposing deltas at two locations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Movement {
    pub id: String,
    pub date: String,
    pub kind: String,
    pub sequence: i64,
    /// Signed quantity at [`SCALE`].
    pub delta: i128,
    /// Quantity after applying this side, at [`SCALE`].
    pub balance: i128,
}

/// Reconstruct recorded balances through `as_of` (inclusive, YYYY-MM-DD).
///
/// Pass the complete validated snapshot as company-relative filenames including
/// extensions and decoded records. Do not remove later records: executions and
/// their component consumption may cross the cutoff. The entire commerce
/// ledger must be consistent. The result is sorted by canonical entity ID,
/// item revision ID, lot and location ID. A missing physical count or opening
/// outside the supplied history cannot be inferred from these balances.
pub fn reconstruct<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
) -> ValidationResult<Vec<Position>> {
    if as_of.len() != 10
        || !as_of
            .parse::<NaiveDate>()
            .is_ok_and(|d| d.to_string() == as_of)
    {
        return Err(ValidationError::msg(
            "Supply a real stock date in YYYY-MM-DD form.",
        ));
    }
    let mut roots = Vec::new();
    for (path, value) in records {
        if roots.len() >= 50_000 {
            return Err(ValidationError::msg("Limit the company to 50,000 records."));
        }
        let slug = schemas::schema_for_path(path)
            .ok_or_else(|| ValidationError::msg("Supply only registered company records."))?;
        roots.push(Record { slug, path, value });
    }
    check_inputs(&roots)?;
    let mut trace = Trace {
        as_of: as_of.to_owned(),
        positions: BTreeMap::new(),
        remaining: Some(64 * 1024 * 1024),
    };
    let mut errors = Vec::new();
    evaluate(&roots, &mut errors, Some(&mut trace));
    if !errors.is_empty() {
        return Err(ValidationError::msg(
            "Check movement chronology, executions and related company records with corpospec validate.",
        ));
    }
    if trace.remaining.is_none() {
        return Err(ValidationError::msg(
            "Stock history exceeds the 64 MiB trace budget.",
        ));
    }
    Ok(trace.positions.into_values().collect())
}

// Guard the SDK boundary as well as the CLI. Never infer the target type
// from an alias. Recheck stock inputs before using Layer 4's arithmetic,
// which expects bounded integer coefficients and previously validated dates.
fn check_inputs(records: &[Record<'_>]) -> ValidationResult<()> {
    let local = |s: &str| !s.contains(':') && validate_path_ref_shape(s).is_ok();
    let mut aliases = BTreeMap::new();
    for r in records {
        let path = r
            .path
            .strip_suffix(if r.slug == "bdr" { ".md" } else { ".yaml" })
            .ok_or_else(|| {
                ValidationError::msg("Expected registered company filenames with extensions.")
            })?;
        let id = r.value["id"].as_str();
        if r.slug == "entity" && !id.is_some_and(local) {
            return Err(ValidationError::msg(
                "Expected a local, canonical entity ID.",
            ));
        }
        for key in [Some(path), id.filter(|&s| s != path)]
            .into_iter()
            .flatten()
        {
            if aliases.insert(key, r.slug).is_some() {
                return Err(ValidationError::msg(
                    "Ambiguous record ID or filename in stock inputs.",
                ));
            }
        }
    }
    let schemas = schemas::all_schemas();
    let mut compiled = BTreeMap::new();
    for r in records.iter().filter(|r| {
        matches!(
            r.slug,
            "stock-movement" | "execution" | "item-revision" | "location"
        )
    }) {
        let schema = &schemas[r.slug];
        let validator = compiled.entry(r.slug).or_insert_with(|| {
            jsonschema::draft202012::options()
                .should_validate_formats(true)
                .build(schema)
                .ok()
        });
        if !validator.as_ref().is_some_and(|s| s.is_valid(r.value))
            || !corpospec_types::root_by_slug(r.slug).is_some_and(|s| s.accepts_document(r.value))
            || r.value["id"].as_str() != r.path.strip_suffix(".yaml")
        {
            return Err(ValidationError::msg(
                "Invalid stock record shape, date, identity or quantity.",
            ));
        }
        let mut valid = true;
        visit_references(schema, r.value, |_, key, targets| {
            valid &= local(key)
                && aliases.get(key).is_some_and(|slug| {
                    targets.contains(slug) || targets.contains(&schemas::SCHEMA_REF_SELF)
                });
        });
        if !valid {
            return Err(ValidationError::msg(
                "Stock references must resolve to the declared local record types.",
            ));
        }
    }
    Ok(())
}

type Key<'a> = (&'a str, &'a str, &'a str, &'a str);

pub(super) struct Trace<'a> {
    as_of: String,
    positions: BTreeMap<Key<'a>, Position>,
    remaining: Option<usize>,
}

impl<'a> Trace<'a> {
    pub(super) fn post(&mut self, key: Key<'a>, v: &Value, delta: i128, balance: i128) {
        let date = text(&v["date"]);
        if date > self.as_of.as_str() {
            return;
        }
        let (entity, item, lot, location) = key;
        let unit = text(&v["quantity"]["unit"]);
        let id = text(&v["id"]);
        let kind = text(&v["kind"]);
        // Charge aliases before copying them into the result. A long canonical
        // entity name can be shared by thousands of small movement records.
        let mut cost = 192 + id.len() + date.len() + kind.len();
        if !self.positions.contains_key(&key) {
            cost += 256 + entity.len() + item.len() + lot.len() + location.len() + unit.len();
        }
        self.remaining = self.remaining.and_then(|n| n.checked_sub(cost));
        if self.remaining.is_none() {
            return;
        }
        let position = self.positions.entry(key).or_insert_with(|| Position {
            entity: entity.to_owned(),
            item: item.to_owned(),
            lot: lot.to_owned(),
            location: location.to_owned(),
            unit: unit.to_owned(),
            quantity: 0,
            movements: Vec::new(),
        });
        position.quantity = balance;
        position.movements.push(Movement {
            id: id.to_owned(),
            date: date.to_owned(),
            kind: kind.to_owned(),
            sequence: v["sequence"].as_i64().expect("checked u32 sequence"),
            delta,
            balance,
        });
    }
}
