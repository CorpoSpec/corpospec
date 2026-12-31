//! End-of-day quantities from the same ordered postings used by Layer 4.
use super::{Index, NANO, Record, evaluate, returns, text, units};
use crate::{
    ValidationError, ValidationResult, refs::validate_path_ref_shape, schemas, visit_references,
};
use chrono::NaiveDate;
use corpospec_types::customer_return::ReturnClaim;
use regex::Regex;
use serde::Deserialize;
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
    /// Physical quantity including held units, at [`SCALE`].
    pub quantity: i128,
    /// Received customer returns awaiting disposition at this bin.
    pub held: i128,
    pub movements: Vec<Movement>,
}

impl Position {
    /// Physical units available to issue or move, before any separate reservations.
    pub fn usable(&self) -> i128 {
        self.quantity - self.held
    }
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
    /// Units held after this event. A release only changes the hold.
    pub held: i128,
}

/// Physical inventory and its customer return cases through the same day.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inventory {
    pub positions: Vec<Position>,
    pub returns: Vec<ReturnCase>,
}

/// Cumulative quantities for one shipment authorization at [`SCALE`].
/// A claim records a request only. No accounting or payment is inferred.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnCase {
    pub id: String,
    pub entity: String,
    pub customer: String,
    pub order: String,
    pub shipment: String,
    pub item: String,
    pub lot: String,
    pub location: String,
    pub unit: String,
    pub opened_on: String,
    pub closed_on: Option<String>,
    pub authorized: i128,
    pub received: i128,
    pub held: i128,
    pub released: i128,
    pub written_off: i128,
    pub claim: Option<ReturnClaim>,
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
    Ok(inventory(records, as_of)?.positions)
}

/// Like [`reconstruct`], including authorizations without a receipt and
/// dated requests. Never return later claims, closures or dispositions.
pub fn inventory<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a Value)>,
    as_of: &str,
) -> ValidationResult<Inventory> {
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
        returns: Vec::new(),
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
    trace.returns.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Inventory {
        positions: trace.positions.into_values().collect(),
        returns: trace.returns,
    })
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
            "stock-movement" | "customer-return" | "execution" | "item-revision" | "location"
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
                && (targets == [schemas::SCHEMA_REF_ARTEFACT]
                    || aliases.get(key).is_some_and(|slug| {
                        targets.contains(slug) || targets.contains(&schemas::SCHEMA_REF_SELF)
                    }));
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
    returns: Vec<ReturnCase>,
    remaining: Option<usize>,
}

impl<'a> Trace<'a> {
    pub(super) fn includes(&self, day: &str) -> bool {
        day <= self.as_of.as_str()
    }

    pub(super) fn case(&mut self, index: &Index<'a>, v: &'a Value, amounts: returns::Amounts) {
        let opened = text(&v["opened_on"]);
        if !self.includes(opened) {
            return;
        }
        let entity = index.entity(v);
        let id = text(&v["id"]);
        let customer = index.id(&v["customer"]);
        let order = index.id(&v["order"]);
        let shipment = index.id(&v["shipment"]);
        let item = index.id(&v["item"]);
        let lot = text(&v["lot"]);
        let location = index.id(&v["location"]);
        let unit = text(&v["quantity"]["unit"]);
        let proof = text(&v["claim"]["evidence"]);
        let cost = 576
            + [
                entity, id, customer, order, shipment, item, lot, location, unit, proof,
            ]
            .iter()
            .map(|s| s.len())
            .sum::<usize>();
        self.remaining = self.remaining.and_then(|n| n.checked_sub(cost));
        if self.remaining.is_none() {
            return;
        }
        let claim = &v["claim"];
        self.returns.push(ReturnCase {
            id: id.to_owned(),
            entity: entity.to_owned(),
            customer: customer.to_owned(),
            order: order.to_owned(),
            shipment: shipment.to_owned(),
            item: item.to_owned(),
            lot: lot.to_owned(),
            location: location.to_owned(),
            unit: unit.to_owned(),
            opened_on: opened.to_owned(),
            closed_on: v["closed_on"]
                .as_str()
                .filter(|day| self.includes(day))
                .map(str::to_owned),
            authorized: units(&v["quantity"]),
            received: amounts.received,
            held: amounts.held(),
            released: amounts.released,
            written_off: amounts.written_off,
            claim: claim["requested_on"]
                .as_str()
                .filter(|day| self.includes(day))
                .map(|_| ReturnClaim::deserialize(claim).expect("checked return request")),
        });
    }

    pub(super) fn post(
        &mut self,
        key: Key<'a>,
        root: &Value,
        v: &Value,
        delta: i128,
        balance: i128,
        held: i128,
    ) {
        let date = text(&v["date"]);
        if !self.includes(date) {
            return;
        }
        let (entity, item, lot, location) = key;
        let unit = text(&v["quantity"]["unit"]);
        let id = text(&root["id"]);
        let kind = match (root["shipment"].is_null(), text(&v["kind"])) {
            (false, "receive") => "return_receive",
            (false, "release") => "return_release",
            (false, "write_off") => "return_write_off",
            (_, kind) => kind,
        };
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
            held: 0,
            movements: Vec::new(),
        });
        position.quantity = balance;
        position.held = held;
        position.movements.push(Movement {
            id: id.to_owned(),
            date: date.to_owned(),
            kind: kind.to_owned(),
            sequence: v["sequence"].as_i64().expect("checked u32 sequence"),
            delta,
            balance,
            held,
        });
    }
}
