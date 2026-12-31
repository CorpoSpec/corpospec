//! One v1 Activity means one observed reading. Quantity is a count of
//! readings, not an encoding of the measured number. Bind the complete
//! record and its metric definition, including exact scale and zero.
use super::{Reading, Snapshot, supported};
use anyhow::{Context, Result, ensure};
use corpospec_ontology::evidence::{Event, Policy};
use corpospec_validate::integrity::content_hash;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Records<'a> = BTreeMap<&'a str, Option<(&'a str, &'a Value)>>;

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.chars().any(crate::private_html::unsafe_char))
        .context("Check the reading identity, owner, interval and unit.")
}
pub(super) fn display(v: &Value) -> Result<String> {
    let units = v["units"].as_i64().context("Expected an exact reading.")?;
    let scale = v["scale"]
        .as_u64()
        .filter(|n| *n <= 9)
        .context("Check the reading scale.")? as usize;
    if scale == 0 {
        return Ok(units.to_string());
    }
    let mut digits = format!("{:0width$}", units.unsigned_abs(), width = scale + 1);
    digits.insert(digits.len() - scale, '.');
    if units < 0 {
        digits.insert(0, '-');
    }
    Ok(digits)
}

fn metric<'a>(docs: &Records<'a>, v: &Value) -> Result<Option<&'a Value>> {
    if v["metric"].is_null() {
        return Ok(None);
    }
    let (path, m) = docs
        .get(field(v, "metric")?)
        .copied()
        .flatten()
        .context("Select a unique metric definition.")?;
    ensure!(
        corpospec_types::root_for_path(path)
            .is_some_and(|s| matches!(s.slug, "metric" | "kpi-definition")),
        "Check the declared type of the metric definition."
    );
    Ok(Some(m))
}

pub(super) fn build(
    snapshot: &Snapshot,
    ids: &BTreeSet<String>,
    policy: &Policy,
    as_of: &str,
) -> Result<(Vec<Event>, BTreeMap<String, Reading>)> {
    ensure!(
        (1..=128).contains(&ids.len()),
        "Select 1 to 128 metric or impact readings with recorded values."
    );
    let mut docs = Records::new();
    for (path, v) in snapshot.records() {
        let stem = path
            .rsplit_once('.')
            .context("Expected registered files.")?
            .0;
        for key in [Some(stem), v["id"].as_str().filter(|id| *id != stem)]
            .into_iter()
            .flatten()
        {
            docs.entry(key)
                .and_modify(|r| *r = None)
                .or_insert(Some((path, v)));
        }
    }
    let mut events = vec![];
    let mut rows = BTreeMap::new();
    for key in ids {
        let (path, v) = docs
            .get(key.as_str())
            .copied()
            .flatten()
            .context("Select a unique local reading by canonical ID.")?;
        ensure!(
            supported(path)
                && field(v, "id")? == key
                && path.strip_suffix(".yaml") == Some(key.as_str()),
            "Use the declared observation ID matching the registered document."
        );
        let entity = field(v, "entity")?;
        ensure!(
            docs.get(entity)
                .copied()
                .flatten()
                .is_some_and(|(path, e)| e["id"] == entity
                    && corpospec_types::root_for_path(path)
                        .is_some_and(|root| root.slug == "entity")),
            "Use a canonical entity ID for the measurement."
        );
        let slug = corpospec_types::root_for_path(path)
            .context("Unknown observation.")?
            .slug;
        let (start, end, recorded_on) = if slug == "impact-observation" {
            (field(v, "period_start")?, field(v, "period_end")?, None)
        } else {
            (
                field(v, "start")?,
                field(v, "end")?,
                Some(field(v, "recorded_on")?),
            )
        };
        ensure!(
            policy.start.as_str() <= start
                && start <= end
                && end <= policy.end.as_str()
                && recorded_on.is_none_or(|d| end <= d && d <= as_of),
            "Require completed readings inside the trust window, recorded by the review date when dated."
        );
        // Stable identity across corrections. A changed value generates
        // disagreement for this event, instead of creating a new identity.
        let id_hash = content_hash(&json!({"version":"corpospec.reading-id/v1","record":key}))
            .context("Check the reading identity.")?;
        let id = format!(
            "reading-{}",
            id_hash
                .strip_prefix("sha256:")
                .context("Unsupported reading identity format.")?
        );
        let definition = metric(&docs, v)?;
        let digest = content_hash(&json!({"version":"corpospec.reading/v1","schema":slug,
            "record":v,"definition":definition}))
        .context("Cannot encode this reading.")?;
        let value = display(&v["value"])?;
        let unit = if let Some(currency) = v["currency"].as_str() {
            currency
        } else {
            field(&v["value"], "unit")?
        };
        events.push(Event::Activity {
            id: id.clone(),
            entity: entity.to_owned(),
            date: end.to_owned(),
            action: "observe-reading".into(),
            subject: format!("reading/v1/{digest}"),
            quantity: 1,
            unit: "record".into(),
        });
        let reading = Reading {
            id: id.clone(),
            record: key.clone(),
            entity: entity.to_owned(),
            start: start.to_owned(),
            end: end.to_owned(),
            recorded_on: recorded_on.map(str::to_owned),
            value,
            unit: unit.to_owned(),
            state: "unconfirmed",
            confirmed_by: vec![],
            contradicted_by: vec![],
        };
        ensure!(
            rows.insert(id, reading).is_none(),
            "Expected distinct reading IDs."
        );
    }
    Ok((events, rows))
}
