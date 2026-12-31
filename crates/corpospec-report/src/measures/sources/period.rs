//! A measurement period is distinct from the review date. Later receipts and
//! earlier agreements can corroborate an outcome. They cannot come from after
//! the review, and a schedule entry must describe the selected interval.
use super::{Catalog, Document, Plan, date_bound, day};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, Months};
use serde_json::Value;

// Array indexes must agree through the last index of the date selector.
// A document-level date can still scope any of its rows.
pub(super) fn same_row(pointer: &str, during: &str) -> Result<()> {
    let mut fields = pointer.split('/');
    let mut shared = true;
    for key in during.split('/') {
        shared &= fields.next() == Some(key);
        ensure!(
            shared || !key.starts_with(|c: char| c.is_ascii_digit()),
            "The selected date must apply to the same source row."
        );
    }
    Ok(())
}

fn date(v: &Value) -> Result<&str> {
    let text = v.as_str().context("Expected an evidence date.")?;
    // Keep the source's calendar day, including for non-UTC source offsets.
    let date = if let Some((date, _)) = text.split_once('T') {
        DateTime::parse_from_rfc3339(text).context("Expected an RFC 3339 timestamp.")?;
        date
    } else {
        text
    };
    day(date)?;
    Ok(date)
}

fn available(plan: &Plan, v: &Value) -> Result<()> {
    ensure!(
        date(v)? <= plan.as_of.as_str(),
        "The report predates its source evidence."
    );
    Ok(())
}

fn overlap(plan: &Plan, from: &Value, through: &Value) -> Result<()> {
    let from = date(from)?;
    ensure!(
        from <= plan.end.as_str(),
        "The source starts after the measurement interval."
    );
    if !through.is_null() {
        let through = date(through)?;
        ensure!(
            through >= plan.start.as_str() && through >= from,
            "The source does not cover the measurement interval."
        );
    }
    Ok(())
}

fn contained(plan: &Plan, a: &Value, b: &Value) -> Result<()> {
    date_bound(a, &plan.start, &plan.end)?;
    date_bound(b, &plan.start, &plan.end)?;
    ensure!(a.as_str() <= b.as_str(), "The source interval is reversed.");
    Ok(())
}

fn selected_row<'a>(v: &'a Value, pointer: &str) -> Result<&'a Value> {
    let mut segments = pointer.split('/').skip(1);
    let key = segments.next().context("Expected a schedule.")?;
    let i = segments
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .context("Expected a schedule index.")?;
    v[key].get(i).context("Missing selected row.")
}

// A cohort's period is its acquisition date. Offsets are measured in
// calendar months from that anchor (including end-of-month clamping).
fn cohort(plan: &Plan, data: &Value, pointer: &str) -> Result<()> {
    let acquired = day(date(&data["period"])?)?;
    let end = day(&plan.end)?;
    ensure!(
        acquired <= end,
        "The cohort was acquired after the measurement interval."
    );
    if pointer.starts_with("/retention/") {
        let offset = selected_row(data, pointer)?["period_offset"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .context("Missing cohort offset.")?;
        let when = acquired
            .checked_add_months(Months::new(offset))
            .context("Cohort observation date is out of range.")?;
        ensure!(
            day(&plan.start)? <= when && when <= end,
            "The selected cohort observation is outside the measurement interval."
        );
    }
    Ok(())
}

fn month(plan: &Plan, data: &Value, pointer: &str) -> Result<()> {
    let row = selected_row(data, pointer)?;
    let first = day(date(&row["month"])?)?;
    let last = first
        .checked_add_months(Months::new(1))
        .and_then(|d| d.pred_opt())
        .context("Invalid source month.")?;
    ensure!(
        first.day() == 1 && day(&plan.start)? <= first && last <= day(&plan.end)?,
        "Include the complete revenue month in the measurement interval."
    );
    let rows = data["monthly_amounts"]
        .as_array()
        .context("Missing revenue history.")?;
    ensure!(
        rows.iter()
            .filter(|r| r["month"] == row["month"])
            .nth(1)
            .is_none(),
        "The selected revenue month is ambiguous."
    );
    Ok(())
}

pub(super) fn check(plan: &Plan, slug: &str, data: &Value, pointer: &str) -> Result<()> {
    // Follow only the chosen row. Another installment, forecast or milestone
    // may lie in the future without invalidating evidence already on file.
    let mut v = data;
    for segment in pointer.split('/').skip(1) {
        if v.is_object() {
            for key in [
                "date",
                "recorded_at",
                "restated_on",
                "generated_at",
                "posted_at",
                "created_at",
                "closed_at",
                "paid_on",
                "paid_date",
                "value_date",
                "acquired_at",
                "captured_at",
                "published_at",
                "first_synced_at",
                "effective_date",
                "actual_date",
                "decided_on",
                "as_of_instant",
                "recognised_on",
                "pay_date",
                "acquisition_date",
                "as_of",
            ] {
                if !v[key].is_null() {
                    available(plan, &v[key])?;
                }
            }
            if !v["period_start"].is_null() && !v["period_end"].is_null() {
                contained(plan, &v["period_start"], &v["period_end"])?;
            }
        }
        v = if v.is_array() {
            &v[segment
                .parse::<usize>()
                .context("Expected an array index.")?]
        } else {
            &v[segment]
        };
    }
    let during = |v| date_bound(v, &plan.start, &plan.end);
    match slug {
        "journal" => during(&data["effective_date"])?,
        "execution" => during(&data["completed_on"])?,
        "customer-return" => {
            available(plan, &data["opened_on"])?;
            if pointer.starts_with("/events/") {
                during(&selected_row(data, pointer)?["date"])?;
            } else if pointer.starts_with("/claim/") {
                during(&data["claim"]["requested_on"])?;
            } else if pointer == "/closed_on" {
                during(&data["closed_on"])?;
            } else if pointer == "/quantity" || pointer.starts_with("/quantity/") {
                during(&data["opened_on"])?;
            }
        }
        "settlement" => during(&data["value_date"])?,
        "cash-position" | "trial-balance" => during(&data["as_of"])?,
        "metric-snapshot" if data["values"].is_array() => during(&data["recorded_at"])?,
        "metric-snapshot" => during(&data["date"])?,
        "emissions-inventory"
        | "sustainability-disclosure"
        | "supply-chain-due-diligence"
        | "pay-equity-audit" => {
            contained(
                plan,
                &data["reporting_period_start"],
                &data["reporting_period_end"],
            )?;
        }
        "revenue-stream" if pointer.starts_with("/monthly_amounts/") => month(plan, data, pointer)?,
        "cohort" => cohort(plan, data, pointer)?,
        "video" | "channel" | "audience-snapshot" => {
            available(plan, &data["provenance"]["synced_at"])?;
            if slug == "audience-snapshot" {
                during(&data["date"])?;
            }
        }
        "pricing-plan" | "item-revision" => {
            overlap(plan, &data["effective_from"], &data["effective_to"])?
        }
        "offer" => overlap(plan, &data["valid_from"], &data["valid_to"])?,
        // A live quarterly objective can have an update in the current month.
        "okr" => overlap(plan, &data["period"]["start"], &data["period"]["end"])?,
        "digital-product" if !data["launch_date"].is_null() => {
            available(plan, &data["launch_date"])?
        }
        "roadmap-initiative" => {
            available(plan, &data["start_date"])?;
            if pointer == "/actual_spend" && !data["actual_end_date"].is_null() {
                available(plan, &data["actual_end_date"])?;
            }
        }
        "sponsorship" => available(plan, &data["period"]["start"])?,
        "accrual-schedule" => available(plan, &data["start"])?,
        "fixed-asset" if pointer.starts_with("/disposal_proceeds") || pointer == "/disposed_at" => {
            available(plan, &data["disposed_at"])?
        }
        "statutory-contribution" => {
            let year = data["effective_year"]
                .as_i64()
                .context("Missing rule year.")?;
            ensure!(
                (day(&plan.start)?.year() as i64..=day(&plan.end)?.year() as i64).contains(&year),
                "The rule year does not overlap the measurement interval."
            );
        }
        _ => {}
    }
    Ok(())
}

fn receipt(catalog: &Catalog<'_>, payment: &Value) -> Result<()> {
    let id = payment["bank_transaction"]
        .as_str()
        .context("Missing payment evidence.")?;
    let trx = catalog.record(id, "bank-transaction")?;
    catalog.owner(trx, false)?;
    available(catalog.plan, &trx.data["booking_date"])?;
    available(catalog.plan, &trx.data["value_date"])
}

// Resolve period IDs using the same alias and owner checks as other inputs.
// A filename, even one containing a calendar month, is never date evidence.
pub(super) fn linked(catalog: &Catalog<'_>, doc: Document<'_>, pointer: &str) -> Result<()> {
    let v = doc.data;
    let plan = catalog.plan;
    let source = match doc.slug {
        "fixed-asset" if pointer.starts_with("/schedule/") => selected_row(v, pointer)?,
        "accrual-schedule" if pointer.starts_with("/release_periods/") => selected_row(v, pointer)?,
        "journal" | "trial-balance" | "reconciliation" => v,
        "invoice-issued" | "invoice-received" if pointer.starts_with("/payments/") => {
            return receipt(catalog, selected_row(v, pointer)?);
        }
        "invoice-issued" | "invoice-received" if pointer == "/status" && v["status"] == "paid" => {
            let payments = v["payments"]
                .as_array()
                .filter(|p| !p.is_empty())
                .context("A paid status needs dated payment evidence.")?;
            for payment in payments {
                receipt(catalog, payment)?;
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    let id = source["period"]
        .as_str()
        .context("Missing accounting period.")?;
    let period = catalog.record(id, "accounting-period")?;
    catalog.owner(period, false)?;
    let (a, b) = (&period.data["start"], &period.data["end"]);
    match doc.slug {
        "fixed-asset" => {
            contained(plan, a, b)?;
            ensure!(
                date(&v["acquired_at"])? <= date(b)?
                    && (v["disposed_at"].is_null() || date(&v["disposed_at"])? >= date(a)?),
                "The schedule period does not overlap the asset's lifetime."
            );
            let mut selected = false;
            for row in v["schedule"]
                .as_array()
                .context("Invalid asset schedule.")?
            {
                let key = row["period"].as_str().context("Missing schedule period.")?;
                if catalog.record(key, "accounting-period")?.path == period.path {
                    ensure!(!selected, "Duplicate period in the asset schedule.");
                    selected = true;
                }
            }
        }
        "journal" => date_bound(&v["effective_date"], date(a)?, date(b)?)?,
        "trial-balance" | "reconciliation" => date_bound(&v["as_of"], date(a)?, date(b)?)?,
        _ => contained(plan, a, b)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measures::{Plan, Version};
    use serde_json::json;

    fn plan() -> Plan {
        Plan {
            version: Version::V1,
            title: "Test".into(),
            entity: "entity/test".into(),
            start: "2028-02-01".into(),
            end: "2028-02-29".into(),
            as_of: "2028-03-02".into(),
            inputs: vec![],
            steps: vec![],
            checks: vec![],
        }
    }

    #[test]
    fn return_quantities_and_requests_use_their_own_dates() {
        let p = plan();
        let data = json!({"opened_on":"2028-01-30","closed_on":"2028-03-01",
            "events":[{"date":"2028-02-20"},{"date":"2028-03-01"}],
            "claim":{"requested_on":"2028-03-01"}});
        assert!(check(&p, "customer-return", &data, "/events/0/quantity").is_ok());
        for pointer in [
            "/quantity",
            "/events/1/quantity",
            "/claim/amount",
            "/closed_on",
        ] {
            assert!(check(&p, "customer-return", &data, pointer).is_err());
        }
    }

    #[test]
    fn dates_bind_to_the_selected_row_and_complete_month() {
        let mut p = plan();
        let mut rows = json!({"monthly_amounts":[
            {"month":"2028-02-01","amount":{"amount":2}},
            {"month":"2028-03-01","amount":{"amount":4}}
        ]});
        let pointer = "/monthly_amounts/0/amount/amount";
        assert!(same_row(pointer, "/monthly_amounts/0/month").is_ok());
        assert!(same_row(pointer, "/period/start").is_ok());
        assert!(same_row(pointer, "/monthly_amounts/1/month").is_err());
        assert!(same_row("/total", "/monthly_amounts/0/month").is_err());
        assert!(check(&p, "revenue-stream", &rows, pointer).is_ok());
        assert!(check(&p, "revenue-stream", &rows, "/monthly_amounts/1/amount").is_err());
        p.end = "2028-02-28".into();
        assert!(check(&p, "revenue-stream", &rows, pointer).is_err());
        p.end = "2028-02-29".into();
        rows["monthly_amounts"][1]["month"] = json!("2028-02-01");
        assert!(check(&p, "revenue-stream", &rows, pointer).is_err());
    }

    #[test]
    fn schedule_uses_the_linked_period_and_payment_uses_the_booking() {
        use crate::{inventory::Snapshot, testenv::examples_root};
        for (company, entity, schema, id, pointer, start, end) in [
            (
                "forge",
                "entity/company",
                "fixed-asset",
                "financials/fixed-assets/turning-center",
                "/schedule/0/depreciation",
                "2026-05-01",
                "2026-05-31",
            ),
            (
                "creator-acme",
                "entity/creator-acme",
                "invoice-issued",
                "financials/subledger/invoices-issued/pipelineco-q3",
                "/payments/0/amount",
                "2026-10-01",
                "2026-10-31",
            ),
        ] {
            let snapshot = Snapshot::load(&examples_root().join(company)).unwrap();
            let selected = |period: &Plan| {
                let catalog = Catalog::build(period, &snapshot).unwrap();
                let doc = catalog.record(id, schema).unwrap();
                linked(&catalog, doc, pointer)
            };
            let mut p = plan();
            p.entity = entity.into();
            p.start = start.into();
            p.end = end.into();
            p.as_of = end.into();
            assert!(selected(&p).is_ok(), "{schema}");
            p.start = "2026-04-01".into();
            p.end = "2026-04-30".into();
            p.as_of = "2026-05-05".into();
            assert!(selected(&p).is_err(), "{schema}");
        }
    }

    #[test]
    fn evidence_availability_is_distinct_from_the_measurement_window() {
        let p = plan();
        for (slug, key) in [
            ("journal", "posted_at"),
            ("cash-position", "generated_at"),
            ("metric-snapshot", "restated_on"),
            ("fixed-asset", "acquired_at"),
            ("bank-transaction", "value_date"),
            ("opportunity", "closed_at"),
            ("emissions-inventory", "created_at"),
        ] {
            let mut v = json!({"effective_date":"2028-02-01", "as_of":"2028-02-29",
                "date":"2028-02-29","reporting_period_start":"2028-02-01",
                "reporting_period_end":"2028-02-29","amount":7});
            v[key] = json!("2028-02-29");
            assert!(check(&p, slug, &v, "/amount").is_ok(), "{slug}");
            v[key] = json!("2028-03-03");
            assert!(check(&p, slug, &v, "/amount").is_err(), "{slug}");
        }
        let relay = json!({"booking_date":"2028-03-02","value_date":"2028-03-02","amount":7});
        assert!(check(&p, "bank-transaction", &relay, "/amount").is_ok());
        let invoice = json!({"issued_at":"2028-01-31","due_at":"2028-05-01","total_net":7});
        assert!(check(&p, "invoice-issued", &invoice, "/total_net").is_ok());
    }

    #[test]
    fn actual_observations_and_scheduled_dates_are_different() {
        let p = plan();
        let mut v = json!({"statistics":{"view_count":12},"provenance":{"synced_at":"2028-03-02T03:14:00Z"}});
        let pointer = "/statistics/view_count";
        assert!(check(&p, "video", &v, pointer).is_ok());
        for bad in [
            "2028-03-03T03:14:00Z",
            "2028-02-30T03:14:00Z",
            "2028-02-29Tbogus",
        ] {
            v["provenance"]["synced_at"] = json!(bad);
            assert!(check(&p, "video", &v, pointer).is_err());
        }
        let mut goal = json!({"period":{"start":"2028-01-01","end":"2028-03-31"},"value":7});
        assert!(check(&p, "okr", &goal, "/value").is_ok());
        goal["period"]["start"] = json!("2028-03-01");
        assert!(check(&p, "okr", &goal, "/value").is_err());
        let mut terms = json!({"valid_from":"2028-02-01","valid_to":"2029-01-01","unit_price":7});
        assert!(check(&p, "offer", &terms, "/unit_price").is_ok());
        terms["valid_from"] = json!("2028-03-01");
        assert!(check(&p, "offer", &terms, "/unit_price").is_err());
    }
}
