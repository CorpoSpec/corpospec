//! Root-aware Layer 4 rules. Resolve types by the registered document path,
//! never by guessing a type from a user-supplied ID.
use crate::schemas::{all_schemas, fields::schema_paths};
use corpospec_types::{
    foundation::{CompanyModel, PillarMode},
    root_by_slug,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub(super) struct Record<'a> {
    pub slug: &'a str,
    pub path: &'a str,
    pub value: &'a Value,
}

/// Verify the model definition without disclosing owner names, free text
/// or provider paths. Assess record minima separately in the pillar report.
pub fn model_errors(model: &CompanyModel, declared: &BTreeSet<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let schemas = all_schemas();
    let mut seen = BTreeSet::new();
    for plan in &model.pillars {
        let pillar = plan.pillar.directory();
        let mut fail =
            |why: &str| out.push(format!("Layer 4: governance/model.yaml [{pillar}] {why}"));
        if !seen.insert(pillar) {
            fail("assign a pillar only once.");
        }
        if plan.rationale.trim().is_empty() {
            fail("explain the scope decision.");
        }
        match plan.mode {
            PillarMode::Maintained => {
                if !declared.contains(pillar) {
                    fail("declare the maintained pillar in the manifest.");
                }
                if plan.owner.is_none() || plan.requirements.is_empty() {
                    fail("name an owner and at least one record requirement.");
                }
            }
            PillarMode::Outsourced => {
                if !plan.requirements.is_empty() && !declared.contains(pillar) {
                    fail("declare the pillar when requiring locally maintained records.");
                }
                if plan.owner.is_none() || plan.provider.is_none() {
                    fail("identify both an internal owner and an external provider.");
                }
            }
            PillarMode::NotApplicable => {
                if declared.contains(pillar) {
                    fail("a declared pillar cannot be marked not applicable.");
                }
            }
            PillarMode::Planned => {}
        }
        if plan.mode != PillarMode::Outsourced && plan.provider.is_some() {
            fail("only outsourced work names a provider.");
        }
        if matches!(plan.mode, PillarMode::NotApplicable | PillarMode::Planned)
            && !plan.requirements.is_empty()
        {
            fail("attach requirements to maintained or outsourced work.");
        }
        let mut required = BTreeSet::new();
        for rule in &plan.requirements {
            let slug = rule.schema.as_str();
            if !required.insert((slug, rule.entity.as_ref().map(|id| &id.0)))
                || matches!(slug, "manifest" | "company-model")
                || !root_by_slug(slug)
                    .is_some_and(|r| r.is_published() && r.pillar.directory() == pillar)
            {
                fail(
                    "each schema must belong to this pillar and occur once per scope. Metadata cannot satisfy a requirement.",
                );
                continue;
            }
            if rule.entity.is_some()
                && slug != "entity"
                && !schemas
                    .get(slug)
                    .and_then(|s| s.pointer("/properties/entity/x-corpospec-ref"))
                    .and_then(Value::as_array)
                    .is_some_and(|kinds| kinds.iter().any(|kind| kind == "entity"))
            {
                fail(
                    "only entity documents and records with a typed entity field support entity scope.",
                );
            }
            let Some(fields) = schemas
                .get(slug)
                .and_then(|schema| schema_paths(schema).ok())
            else {
                fail("schema field list unavailable.");
                continue;
            };
            let mut names = BTreeSet::new();
            if rule.minimum == 0
                || rule
                    .fields
                    .iter()
                    .any(|f| !names.insert(f) || f == "custom" || !fields.contains(f))
            {
                fail("use a positive minimum and distinct, registered field paths.");
            }
        }
    }
    out
}

fn fraction(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.is_f64(),
        Value::Array(arr) => arr.iter().any(fraction),
        Value::Object(obj) => obj.iter().any(|(k, v)| k != "custom" && fraction(v)),
        _ => false,
    }
}
pub(super) fn blank(value: &Value) -> bool {
    match value {
        Value::String(s) => s.trim().is_empty(),
        Value::Array(arr) => arr.iter().any(blank),
        Value::Object(obj) => obj.iter().any(|(k, v)| k != "custom" && blank(v)),
        _ => false,
    }
}

pub(crate) fn validate(parsed: &[(PathBuf, Value)], dir: &Path, errors: &mut Vec<String>) {
    let layout = crate::schemas::InputLayout::for_company(parsed, dir);
    let mapped: Vec<_> = parsed
        .iter()
        .filter_map(|(path, value)| {
            let path = path
                .strip_prefix(dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            Some((layout.schema(&path, value)?, path, value))
        })
        .collect();
    let records: Vec<_> = mapped
        .iter()
        .map(|(slug, path, value)| Record { slug, path, value })
        .collect();
    let declared = records
        .iter()
        .find(|r| r.slug == "manifest")
        .and_then(|r| r.value["pillars"].as_array());
    let pillars: BTreeSet<_> = declared
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if declared.is_some_and(|a| a.len() != pillars.len()) {
        errors.push("Layer 4: manifest.yaml must list each pillar at most once.".into());
    }
    for r in &records {
        if matches!(
            r.slug,
            "cap-table"
                | "equity-transaction"
                | "journal"
                | "trial-balance"
                | "cash-position"
                | "cash-forecast"
        ) && !crate::integrity::matches(r.value)
        {
            errors.push(format!("Layer 4: {} content_hash disagrees with the payload. Review the change and compare with corpospec content-hash.", r.path));
        }
        if r.slug == "company-model" {
            match serde_json::from_value::<CompanyModel>(r.value.clone()) {
                Ok(model) => {
                    if records
                        .iter()
                        .find(|r| r.slug == "manifest")
                        .and_then(|r| r.value["created"].as_str())
                        .is_some_and(|created| created > model.as_of.0.as_str())
                    {
                        errors.push("Layer 4: governance/model.yaml scope review cannot predate repository creation.".into());
                    }
                    let ids: BTreeSet<_> = records
                        .iter()
                        .filter(|r| r.slug == "entity")
                        .filter_map(|r| r.value["id"].as_str())
                        .collect();
                    if model
                        .pillars
                        .iter()
                        .flat_map(|p| &p.requirements)
                        .filter_map(|r| r.entity.as_ref())
                        .any(|e| !ids.contains(e.0.as_str()))
                    {
                        errors.push(
                            "Layer 4: governance/model.yaml must use the exact declared entity ID."
                                .into(),
                        );
                    }
                    errors.extend(model_errors(&model, &pillars));
                }
                Err(_) => errors
                    .push("Layer 4: cannot read governance/model.yaml. Check its schema.".into()),
            }
        }
        if root_by_slug(r.slug).is_some_and(|root| root.is_operating_record()) {
            if r.slug != "metric-snapshot" && fraction(r.value) {
                errors.push(format!("Layer 4: {} expects whole-number coefficients. Use the scale field for fractional quantities.",r.path));
            }
            if blank(r.value) {
                errors.push(format!("Layer 4: {} contains a blank value. Supply a value or omit the optional field.",r.path));
            }
            if let Some(id) = r.value["id"].as_str()
                && id != r.path.trim_end_matches(".yaml")
            {
                errors.push(format!(
                    "Layer 4: {} must use its own path without the file extension as id.",
                    r.path
                ));
            }
        }
    }
    // Cross-record rules.
    super::associations::validate(&records, errors);
    super::capital::validate(&records, errors);
    super::commerce::validate(&records, errors);
    super::sessions::validate(&records, errors);
    super::training::validate(&records, errors);
    super::delivery::validate(&records, errors);
    super::demand::validate(&records, errors);
    super::disclosure::validate(&records, errors);
    super::distributions::validate(&records, errors);
    super::organization::validate(&records, errors);
    super::stewardship::validate(&records, errors);
    super::transition::validate(&records, errors);
    super::continuity::validate(&records, errors);
    super::workforce::validate(&records, errors);
    super::workforce_entry::validate(&records, errors);
    super::ledger::validate(&records, errors);
    super::subscriptions::validate(&records, errors);
    super::legal::validate(&records, errors);
    super::meetings::validate(&records, errors);
    super::portfolio::validate(&records, errors);
    super::privacy::validate(&records, errors);
}
