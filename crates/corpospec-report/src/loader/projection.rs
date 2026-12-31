//! Build the JSON passed to the template, including custom templates. Drop
//! restricted fields before serializing the aggregate. Suppressing text in
//! a Typst section alone would leave it in the temporary data file.
use super::{CompanyData, PrivacyData, ReportError, Result, date, period_to_date_range};
use crate::{
    config::{ReportConfig, SectionId},
    inventory::Snapshot,
};
use chrono::Months;
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn template_data(
    data: &mut CompanyData,
    root: &Path,
    config: &ReportConfig,
) -> Result<Value> {
    let sections = &config.sections;
    let privacy = std::mem::take(&mut data.privacy);
    // No bundled template needs transaction records. The cap table uses
    // positions, without the linked acquisitions and certificate metadata.
    data.equity.transactions.clear();
    let registers = std::mem::take(&mut data.equity.share_registers);
    let mut result = serde_json::to_value(data)?;
    if sections.contains(&SectionId::Privacy) && !privacy.is_empty() {
        result["privacy"] = privacy_summary(&privacy)?;
    }
    if sections.contains(&SectionId::CapTable) && !registers.is_empty() {
        result["equity"]["share_registers"] = Value::Array(
            registers
                .iter()
                .map(|r| {
                    let entries: Vec<_> = r
                        .entries
                        .iter()
                        .map(|e| {
                            json!({
                                "holder": e.holder, "stock_class": e.stock_class,
                                "quantity": e.quantity,
                            })
                        })
                        .collect();
                    json!({"entity": r.entity, "as_of": r.as_of, "entries": entries})
                })
                .collect(),
        );
    }
    if sections.contains(&SectionId::Metrics) && root.join("metrics/cohorts").try_exists()? {
        result["cohorts"] = cohort_summary(root, config.period.as_deref())?;
    }
    Ok(result)
}

// Only the selected privacy section receives these fields. A separate
// data-room retention action may cite its schedule, processing record and
// consent ID. That evidence link never expands to the underlying consent.
fn privacy_summary(privacy: &PrivacyData) -> Result<Value> {
    let names = privacy
        .processing_records
        .iter()
        .map(|r| (&r.id.0, &r.activity_name))
        .collect::<std::collections::BTreeMap<_, _>>();
    // Date wrappers in the interchange model contain strings. Validate
    // before copying them into otherwise restricted request summaries.
    let mut requests = Vec::new();
    for r in &privacy.subject_requests {
        let response = r.outcome.as_ref().and_then(|v| v.responded_on.as_ref());
        requests.push(json!({
            "kind": r.kind, "received_at": date(&r.received_at.0)?,
            "deadline": date(&r.deadline.0)?, "status": r.status,
            "responded_on": response.map(|d| date(&d.0)).transpose()?,
        }));
    }
    Ok(json!({
        "processing_records": privacy.processing_records.iter().map(|r| json!({
            "activity_name": r.activity_name, "purpose": r.purpose,
            "lawful_basis": r.lawful_basis, "role": r.role,
        })).collect::<Vec<_>>(),
        "dpias": privacy.dpias.iter().map(|r| json!({
            "activity": names.get(&r.processing_record.0),
            "status": r.status, "risks": r.identified_risks.len(),
            "last_reviewed": r.last_reviewed, "next_review_due": r.next_review_due,
        })).collect::<Vec<_>>(),
        "subject_requests": requests,
        "consent_count": privacy.consents.len(),
        "dpas": privacy.dpas.iter().map(|r| json!({
            "processor_name": r.processor_name, "subject_matter": r.subject_matter,
            "signed_on": r.signed_on, "status": r.status,
        })).collect::<Vec<_>>(),
        "subprocessors": privacy.subprocessors.iter().map(|r| json!({
            "name": r.name, "purpose": r.purpose,
            "jurisdiction": r.jurisdiction, "transfer_mechanism": r.transfer_mechanism,
        })).collect::<Vec<_>>(),
        "retention_schedules": privacy.retention_schedules.iter().map(|r| json!({
            "name": r.name, "data_category": r.data_category, "citation": r.citation,
            "retention_months": r.retention_months, "trigger": r.trigger, "disposition": r.disposition,
        })).collect::<Vec<_>>(),
    }))
}

fn cohort_summary(root: &Path, period: Option<&str>) -> Result<Value> {
    let invalid = || ReportError::msg("Check cohort evidence and run corpospec validate.");
    let snapshot = Snapshot::load(root).map_err(|_| invalid())?;
    if snapshot.inventory.roots["cohort"].invalid > 0 {
        return Err(invalid());
    }
    let Some(rows) = snapshot.documents.get("cohort") else {
        return Ok(Value::Array(Vec::new()));
    };
    // Product-specific cohorts require a local typed link even though
    // their underlying product references stay in the data room.
    if rows.iter().any(|r| !r["product"].is_null())
        && crate::links::Report::all(&snapshot)
            .map_err(|_| invalid())?
            .boundaries
            .iter()
            .any(|b| {
                b.field == "product"
                    && corpospec_types::root_for_path(&b.source).is_some_and(|s| s.slug == "cohort")
            })
    {
        return Err(invalid());
    }
    let window = period.map(period_to_date_range).transpose()?;
    let mut summary = Vec::new();
    for row in rows {
        corpospec_validate::layers::validate_cohort(row).map_err(|_| invalid())?;
        let start = date(row["period"].as_str().ok_or_else(invalid)?)?;
        if window.is_some_and(|(lo, hi)| !(lo..=hi).contains(&start)) {
            continue;
        }
        let mut history = Vec::new();
        for observation in row["retention"].as_array().ok_or_else(invalid)? {
            let months = observation["period_offset"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(invalid)?;
            let observed = start
                .checked_add_months(Months::new(months))
                .ok_or_else(invalid)?;
            if window.is_some_and(|(_, hi)| observed > hi) {
                continue;
            }
            history.push(json!({
                "period_offset": months, "retained": observation["retained"],
                "retention_rate": observation["retention_rate"],
            }));
        }
        summary.push(json!({
            "name": row["name"], "period": row["period"], "size": row["size"], "retention": history,
        }));
    }
    summary.sort_by(|a, b| {
        (a["period"].as_str(), a["name"].as_str()).cmp(&(b["period"].as_str(), b["name"].as_str()))
    });
    Ok(Value::Array(summary))
}
