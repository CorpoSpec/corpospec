//! Fetch inputs by typed identity, without treating plan strings as filenames.
//! Conditions and numeric values are always read from the same document.
use super::{Input, Plan, Reading, Scalar, Source, math::Measure};
use crate::inventory::Snapshot;
use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use corpospec_types::foundation::MAX_EXACT;
use corpospec_validate::{
    layers::stock,
    schemas::{all_schemas, fields::schema_paths},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod dimensions;
mod period;

#[derive(Clone, Copy)]
struct Document<'a> {
    path: &'a str,
    slug: &'static str,
    data: &'a Value,
}

impl Document<'_> {
    fn id(&self) -> Result<&str> {
        self.data["id"]
            .as_str()
            .context("Expected a declared document ID.")
    }
}

pub(super) fn day(text: &str) -> Result<NaiveDate> {
    let date = text
        .parse::<NaiveDate>()
        .ok()
        .filter(|d| text.len() == 10 && !text.starts_with("0000-") && d.to_string() == text);
    date.context("Use a calendar date in YYYY-MM-DD format.")
}

// A return document can contain several postings in the same position.
type MovementInputs<'a> = BTreeMap<&'a str, BTreeMap<(&'a str, i64), u128>>;

pub(super) struct Catalog<'a> {
    plan: &'a Plan,
    docs: BTreeMap<&'a str, Document<'a>>,
    paths: BTreeMap<&'static str, BTreeSet<String>>,
    positions: Vec<stock::Position>,
    seen: BTreeSet<(&'a str, String)>,
    counted: BTreeSet<usize>,
    movement_inputs: MovementInputs<'a>,
}

fn date_bound(v: &Value, start: &str, end: &str) -> Result<()> {
    let raw = v
        .as_str()
        .context("Expected a date at the selected pointer.")?;
    day(raw)?;
    ensure!(
        (start..=end).contains(&raw),
        "The selected date falls outside the measurement interval."
    );
    Ok(())
}

fn date_context(plan: &Plan, doc: Document<'_>) -> Result<()> {
    let v = doc.data;
    let (a, b) = (plan.start.as_str(), plan.end.as_str());
    match doc.slug {
        "financial-model" => {
            ensure!(
                v["period"]["start"] == a && v["period"]["end"] == b,
                "The statement must describe exactly this interval."
            );
        }
        "metric-observation" => {
            date_bound(&v["start"], a, b)?;
            date_bound(&v["end"], a, b)?;
        }
        "impact-observation" => {
            date_bound(&v["period_start"], a, b)?;
            date_bound(&v["period_end"], a, b)?;
        }
        "reconciliation" => ensure!(
            v["as_of"] == b,
            "Use the reconciliation for the closing date."
        ),
        _ => {}
    }
    for key in [
        "recorded_on",
        "booked_on",
        "prepared_at",
        "reviewed_at",
        "booking_date",
        "received_at",
        "issued_at",
        "ordered_on",
        "held_on",
        "completed_on",
        "collected_on",
        "filed_on",
        "as_of",
        "finished_on",
    ] {
        if let Some(raw) = v[key].as_str() {
            // Some other schemas carry timestamps. Validate their date
            // component instead of guessing that a future event has occurred.
            let date = raw.split_once('T').map_or(raw, |(d, _)| d);
            day(date)?;
            ensure!(
                date <= plan.as_of.as_str(),
                "The report predates its source evidence."
            );
        }
    }
    if doc.slug == "stock-movement" {
        date_bound(&v["date"], a, b)?;
    }
    Ok(())
}

fn non_monetary_unit(unit: &str) -> bool {
    !unit.contains(['*', '/']) && !(unit.len() == 3 && unit.bytes().all(|c| c.is_ascii_uppercase()))
}

fn currency(v: &Value) -> Result<&str> {
    let code = v.as_str().context("Expected a currency code.")?;
    ensure!(
        code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()),
        "Expected a three-letter currency."
    );
    Ok(code)
}

fn coefficient(v: &Value) -> Result<i128> {
    let n = v
        .as_i64()
        .filter(|x| x.unsigned_abs() <= MAX_EXACT as u64)
        .context("Expected an exact integer coefficient.")?;
    Ok(i128::from(n))
}

fn structured(v: &Value, parent: &Value) -> Result<Measure> {
    if let Some(amount) = v.get("amount") {
        ensure!(
            v.get("minor").is_none() && v.get("units").is_none(),
            "Ambiguous amount representation."
        );
        return Measure::decimal(amount, currency(&v["currency"])?);
    }
    let scale = v["scale"]
        .as_u64()
        .filter(|s| *s <= 9)
        .context("Expected a quantity or money scale.")? as u8;
    let (raw, unit) = if let Some(minor) = v.get("minor") {
        ensure!(v.get("units").is_none(), "Ambiguous amount representation.");
        (minor, currency(&v["currency"])?)
    } else {
        let token = v["unit"].as_str().context("Expected a quantity unit.")?;
        let native = if token == "currency" {
            currency(&parent["currency"])?
        } else {
            ensure!(
                non_monetary_unit(token),
                "Expected a single, non-monetary quantity unit."
            );
            token
        };
        (&v["units"], native)
    };
    Measure::scaled(coefficient(raw)?, scale, unit)
}

impl<'a> Catalog<'a> {
    pub(super) fn build(plan: &'a Plan, snapshot: &'a Snapshot) -> Result<Self> {
        let mut docs = BTreeMap::new();
        let mut paths = BTreeMap::new();
        let schemas = all_schemas();
        for (path, data) in snapshot.records() {
            let slug = corpospec_types::root_for_path(path)
                .context("Unregistered record.")?
                .slug;
            let stem = path
                .rsplit_once('.')
                .context("Expected a record extension.")?
                .0;
            let doc = Document { path, slug, data };
            for key in [Some(stem), data["id"].as_str()].into_iter().flatten() {
                ensure!(
                    docs.insert(key, doc).is_none_or(|old| old.path == path),
                    "Ambiguous document ID or filename."
                );
            }
            if let std::collections::btree_map::Entry::Vacant(slot) = paths.entry(slug) {
                slot.insert(schema_paths(&schemas[slug]).map_err(anyhow::Error::msg)?);
            }
        }
        let positions = if plan
            .inputs
            .iter()
            .any(|i| matches!(i.source, Source::Stock { .. }))
        {
            stock::reconstruct(snapshot.records(), &plan.end)
                .context("Unable to measure closing stock.")?
        } else {
            Vec::new()
        };
        // Resolve all direct quantity readings before evaluating the first
        // stock input. Declaring the stock first must not mask a duplicate.
        let mut movement_inputs = MovementInputs::new();
        for (i, input) in plan.inputs.iter().enumerate() {
            if let Source::Field {
                schema,
                pointer,
                record,
                ..
            } = &input.source
                && let Some(movement) = docs.get(record.as_str())
            {
                let posting = match schema.as_str() {
                    "stock-movement" if pointer == "/quantity" => movement.data,
                    "customer-return"
                        if pointer.starts_with("/events/") && pointer.ends_with("/quantity") =>
                    {
                        let event = movement
                            .data
                            .pointer(pointer.trim_end_matches("/quantity"))
                            .context("Missing return posting.")?;
                        if event["kind"] == "release" {
                            continue;
                        }
                        event
                    }
                    _ => continue,
                };
                let bit = 1u128.checked_shl(i as u32).context("Too many inputs.")?;
                let id = movement.data["id"]
                    .as_str()
                    .context("Expected a movement ID.")?;
                let date = posting["date"]
                    .as_str()
                    .context("Expected a posting date.")?;
                let seq = posting["sequence"]
                    .as_i64()
                    .context("Expected a posting sequence.")?;
                movement_inputs
                    .entry(id)
                    .or_default()
                    .insert((date, seq), bit);
            }
        }
        let result = Self {
            plan,
            docs,
            paths,
            positions,
            seen: BTreeSet::new(),
            counted: BTreeSet::new(),
            movement_inputs,
        };
        let company = result.record(&plan.entity, "entity")?;
        ensure!(
            company.id()? == plan.entity,
            "Use the exact entity ID in a measure plan."
        );
        Ok(result)
    }

    fn record(&self, key: &str, slug: &str) -> Result<Document<'a>> {
        ensure!(
            key.len() <= 512
                && !key.contains(':')
                && key.trim() == key
                && stock::visible_label(key),
            "Use a bounded local ID or extensionless record path."
        );
        let doc = *self
            .docs
            .get(key)
            .context("No registered record for this input.")?;
        ensure!(
            doc.slug == slug && doc.path.len() <= 1024,
            "Source type or filename does not match the requested record."
        );
        Ok(doc)
    }

    fn owner(&self, doc: Document<'a>, company_scope: bool) -> Result<()> {
        let v = doc.data;
        let owner = match doc.slug {
            "entity" => Some(doc.id()?),
            "bank-transaction" => {
                let ledger = self.record(
                    v["bank_account"]
                        .as_str()
                        .context("Missing bank register.")?,
                    "bank-account",
                )?;
                Some(
                    ledger.data["entity"]
                        .as_str()
                        .context("Missing account owner.")?,
                )
            }
            _ => v["entity"]
                .as_str()
                .or_else(|| v["entity_id"].as_str())
                .or_else(|| v["owning_entity_id"].as_str()),
        };
        if let Some(id) = owner {
            ensure!(
                self.record(id, "entity")?.id()? == self.plan.entity,
                "The input belongs to another entity."
            );
            ensure!(
                !company_scope || v["entity"].is_null(),
                "Use the declared entity on this input."
            );
        } else {
            ensure!(
                company_scope,
                "An input without entity ownership requires explicit company_scope."
            );
        }
        // Company-level scope may fill a missing direct owner. It cannot
        // override the identified owner of a channel, deal or product.
        let via = |field: &str, slug: &str| -> Result<()> {
            let key = v[field].as_str().context("Missing ownership reference.")?;
            self.owner(self.record(key, slug)?, true)
        };
        match doc.slug {
            "video" | "sponsorship" | "audience-snapshot" => via("channel", "channel")?,
            "revenue-stream" => {
                for (field, slug) in [
                    ("channel", "channel"),
                    ("sponsorship", "sponsorship"),
                    ("digital_product", "digital-product"),
                ] {
                    if !v[field].is_null() {
                        via(field, slug)?;
                    }
                }
            }
            _ => {}
        }
        date_context(self.plan, doc)
    }

    fn select(&self, doc: Document<'a>, pointer: &str) -> Result<&'a Value> {
        ensure!(
            pointer.len() <= 512 && pointer.starts_with('/'),
            "Expected a bounded absolute source pointer."
        );
        let mut v = doc.data;
        let mut path = String::new();
        for segment in pointer[1..].split('/') {
            ensure!(
                !segment.is_empty()
                    && segment != "custom"
                    && segment
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
                "Use registered fields and explicit array indexes."
            );
            match v {
                Value::Array(values) => {
                    let i = segment
                        .parse::<usize>()
                        .ok()
                        .filter(|i| i.to_string() == segment)
                        .context("Use a canonical numeric array index.")?;
                    v = values.get(i).context("No such array entry.")?;
                }
                Value::Object(object) => {
                    if !path.is_empty() {
                        path.push('.');
                    }
                    path.push_str(segment);
                    v = object
                        .get(segment)
                        .context("Missing field on the selected source.")?;
                }
                _ => bail!("A source pointer cannot traverse a scalar."),
            }
        }
        let fields = &self.paths[doc.slug];
        ensure!(
            fields.contains(&path)
                || (v.is_object()
                    && fields
                        .iter()
                        .any(|p| p.strip_prefix(&path).is_some_and(|s| s.starts_with('.')))),
            "Only registered schema fields can supply a value."
        );
        ensure!(
            !v.is_null(),
            "The source value is absent. A missing value cannot stand for zero."
        );
        Ok(v)
    }

    pub(super) fn read(&mut self, input: &Input, bit: u128) -> Result<(Measure, Reading, u128)> {
        let mut dependencies = bit;
        let mut row = Reading {
            id: input.id.clone(),
            label: input.label.clone(),
            value: String::new(),
            unit: String::new(),
            kind: "field",
            inputs: Vec::new(),
            record: None,
            pointer: None,
            detail: String::new(),
            company_scope: false,
            round_to: None,
        };
        let value = match &input.source {
            Source::Assumption { units, scale, unit } => {
                ensure!(
                    units.unsigned_abs() <= MAX_EXACT as u64 && *scale <= 9,
                    "Assumption exceeds the exact range."
                );
                row.kind = "assumption";
                row.detail = "Declared in the plan".into();
                Measure::scaled(i128::from(*units), *scale, unit)?
            }
            Source::Stock {
                item,
                location,
                lot,
            } => {
                let revision = self.record(item, "item-revision")?;
                self.owner(revision, false)?;
                let item_id = revision.id()?;
                let bin = location
                    .as_deref()
                    .map(|loc| self.record(loc, "location"))
                    .transpose()?;
                if let Some(b) = bin {
                    self.owner(b, false)?;
                }
                let location_id = bin.as_ref().map(Document::id).transpose()?;
                if let Some(lot) = lot {
                    ensure!(
                        lot.len() <= 256 && stock::visible_label(lot),
                        "Choose a visible lot name."
                    );
                }
                let unit = revision.data["unit"]
                    .as_str()
                    .context("Missing stock unit.")?;
                ensure!(
                    unit != "currency" && non_monetary_unit(unit),
                    "Stock needs a physical unit."
                );
                let mut total = 0_i128;
                let mut count = 0;
                dependencies = 0;
                for (i, p) in self.positions.iter().enumerate() {
                    if p.entity != self.plan.entity
                        || p.item != item_id
                        || location_id.is_some_and(|id| p.location != id)
                        || lot.as_ref().is_some_and(|id| &p.lot != id)
                    {
                        continue;
                    }
                    ensure!(
                        self.counted.insert(i),
                        "Stock inputs include the same position twice."
                    );
                    ensure!(p.unit == unit, "Incompatible units in stock records.");
                    total = total
                        .checked_add(p.quantity)
                        .context("Stock sum exceeds exact range.")?;
                    // A ledger position inherits the movements that
                    // construct it. Keep a distinct bit for other postings.
                    for movement in p.movements.iter().filter(|m| m.delta != 0) {
                        dependencies |= self
                            .movement_inputs
                            .get(movement.id.as_str())
                            .and_then(|events| {
                                events.get(&(movement.date.as_str(), movement.sequence))
                            })
                            .copied()
                            .unwrap_or(bit);
                    }
                    count += 1;
                }
                ensure!(
                    count > 0,
                    "No stock history for this selection. A missing position cannot stand for zero."
                );
                row.kind = "stock";
                row.record = Some(revision.path.to_owned());
                row.detail = format!(
                    "{} · {count} positions · {} · {}",
                    self.plan.end,
                    location.as_deref().unwrap_or("All locations"),
                    lot.as_deref().unwrap_or("All lots")
                );
                Measure::scaled(total, 9, unit)?
            }
            Source::Field {
                record,
                schema,
                pointer,
                unit,
                currency: currency_path,
                per,
                during,
                company_scope,
                require,
            } => {
                let doc = self.record(record, schema)?;
                self.owner(doc, *company_scope)?;
                let mut fields = BTreeSet::new();
                ensure!(require.len() <= 12, "Too many conditions on one value.");
                for condition in require {
                    ensure!(
                        fields.insert(&condition.pointer),
                        "Use at most one condition on each field."
                    );
                    let actual = self.select(doc, &condition.pointer)?;
                    // A condition can change the outcome as much as the
                    // selected value. Check its own row and linked evidence.
                    period::check(self.plan, doc.slug, doc.data, &condition.pointer)?;
                    period::linked(self, doc, &condition.pointer)?;
                    let matched = match &condition.equals {
                        Scalar::Text(s) => actual.as_str() == Some(s),
                        Scalar::Boolean(b) => actual.as_bool() == Some(*b),
                        Scalar::Integer(n) => actual.as_i64() == Some(*n),
                    };
                    ensure!(matched, "A required context field disagrees with the plan.");
                }
                if let Some(p) = during {
                    period::same_row(pointer, p)?;
                    date_bound(self.select(doc, p)?, &self.plan.start, &self.plan.end)?;
                }
                let v = self.select(doc, pointer)?;
                period::check(self.plan, doc.slug, doc.data, pointer)?;
                period::linked(self, doc, pointer)?;
                dimensions::rate(self, doc, pointer, per.as_deref())?;
                let mut value = if v.is_object() {
                    dimensions::object(self, doc, pointer, v)?;
                    ensure!(
                        currency_path.is_none(),
                        "Structured inputs already declare their own currency or unit."
                    );
                    let parent = pointer
                        .rsplit_once('/')
                        .and_then(|(p, _)| doc.data.pointer(p))
                        .context("Missing parent for a structured measurement.")?;
                    let quantity = structured(v, parent)?;
                    if doc.slug == "revenue-stream" {
                        ensure!(
                            doc.data["currency"] == v["currency"],
                            "The monthly amount and revenue stream use different currencies."
                        );
                    }
                    ensure!(
                        unit.as_ref().is_none_or(|u| *u == quantity.unit()),
                        "The input unit differs from its record."
                    );
                    quantity
                } else {
                    dimensions::scalar(
                        self,
                        doc,
                        pointer,
                        v,
                        unit.as_deref(),
                        currency_path.as_deref(),
                    )?
                };
                if let Some(denom) = per {
                    ensure!(
                        denom != "1" && denom != "currency" && non_monetary_unit(denom),
                        "Supply one denominator unit."
                    );
                    value = value.div(&Measure::scaled(1, 0, denom)?)?;
                }
                let identity = pointer
                    .strip_suffix("/amount")
                    .filter(|p| {
                        doc.data
                            .pointer(p)
                            .is_some_and(|v| v.get("currency").is_some())
                    })
                    .unwrap_or(pointer);
                ensure!(
                    self.seen.insert((doc.path, identity.into())),
                    "The same amount is already bound. Use the existing input ID."
                );
                row.record = Some(doc.path.into());
                row.pointer = Some(pointer.clone());
                row.company_scope = *company_scope;
                row.detail = doc.slug.into();
                if let Some(p) = currency_path {
                    row.detail.push_str(&format!(" · currency {p}"));
                }
                if let Some(key) = during {
                    row.detail.push_str(&format!(" · date {key}"));
                }
                if let Some(unit) = per {
                    if matches!(
                        doc.slug,
                        "pricing-plan" | "digital-product" | "invoice-issued" | "invoice-received"
                    ) {
                        row.detail.push_str(&format!(" · assumed per {unit}"));
                    } else {
                        row.detail.push_str(&format!(" · per {unit}"));
                    }
                }
                if !require.is_empty() {
                    row.detail
                        .push_str(&format!(" · {} context checks", require.len()));
                }
                value
            }
        };
        row.value = value.display();
        row.unit = value.unit();
        Ok((value, row, dependencies))
    }
}
