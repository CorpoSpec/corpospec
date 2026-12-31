//! Cross-check reported continuity results against the stated objectives.
//! Company-specific deadlines in free text belong in the scenario, not here.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate};
use corpospec_types::{
    business_continuity_plan::BusinessContinuityPlan,
    common::IsoDate,
    disaster_recovery_plan::{DisasterRecoveryPlan, DrTestOutcome},
    incident::Incident,
    runbook::Runbook,
    service_level_agreement::{ServiceLevelAgreement, SliKind},
};
use serde::de::DeserializeOwned;

use super::foundation::Record;

fn percentage(value: f64) -> bool {
    (0.0..=100.0).contains(&value)
}

fn sla(terms: &ServiceLevelAgreement, fail: &mut dyn FnMut(&str)) {
    if terms
        .effective_to
        .as_ref()
        .is_some_and(|end| end.0 < terms.effective_from.0)
    {
        fail("effective_to precedes effective_from");
    }
    let mut indicators = HashMap::new();
    for (i, sli) in terms.slis.iter().enumerate() {
        if sli.key.trim().is_empty() || indicators.insert(&sli.key, sli.kind).is_some() {
            fail(&format!("slis[{i}].key must be nonempty and unique"));
        }
        if sli.kind == SliKind::Latency
            && (sli.percentile.is_none() || sli.latency_threshold_ms.is_none())
        {
            fail(&format!(
                "slis[{i}] latency needs both percentile and latency_threshold_ms"
            ));
        }
        if sli.percentile.is_some_and(|v| !percentage(v))
            || sli.latency_threshold_ms.is_some_and(|ms| ms < 0.0)
        {
            fail(&format!(
                "slis[{i}] has an invalid percentile or negative latency"
            ));
        }
    }
    let mut objectives = HashSet::new();
    for (i, slo) in terms.slos.iter().enumerate() {
        if slo.key.trim().is_empty() || !objectives.insert(&slo.key) {
            fail(&format!("slos[{i}].key must be nonempty and unique"));
        }
        if !indicators.contains_key(&slo.sli_key) {
            fail(&format!("slos[{i}].sli_key has no matching indicator"));
        }
        if !percentage(slo.target_pct) {
            fail(&format!("slos[{i}].target_pct must be between 0 and 100"));
        }
    }
    if !percentage(terms.credit_cap_pct) {
        fail("credit_cap_pct must be between 0 and 100");
    }
    for (i, tier) in terms.credit_tiers.iter().enumerate() {
        if !percentage(tier.breach_threshold_pct) || !percentage(tier.credit_pct) {
            fail(&format!(
                "credit_tiers[{i}] percentages must be between 0 and 100"
            ));
        }
    }

    // History rows have no objective key. Never map one result arbitrarily
    // to several contractual targets, or infer the direction of an error rate.
    let mut backed = terms.slos.iter().filter(|s| s.backed_by_sla);
    let first = backed.next();
    let availability = first.filter(|s| {
        backed.next().is_none() && indicators.get(&s.sli_key) == Some(&SliKind::Availability)
    });
    if let Some(slo) = availability
        && terms
            .credit_tiers
            .iter()
            .any(|tier| tier.credit_pct > 0.0 && tier.breach_threshold_pct > slo.target_pct)
    {
        fail("credit tier would declare a breach above the backed availability target");
    }
    let mut windows = HashSet::new();
    for (i, period) in terms.period_history.iter().enumerate() {
        let mut issue = |message: &str| fail(&format!("period_history[{i}] {message}"));
        let start = &period.period_start.0;
        let end = &period.period_end.0;
        if start > end {
            issue("ends before its start");
        }
        let owed = period.credit_pct_owed.unwrap_or_default();
        if !percentage(period.actual_pct) || !percentage(owed) {
            issue("percentages must be between 0 and 100");
        }
        if !period.breached && owed > 0.0 {
            issue("claims a credit without a breach");
        }
        // Historical and partial periods can straddle a change of terms.
        if start < &terms.effective_from.0
            || terms.effective_to.as_ref().is_some_and(|d| end > &d.0)
        {
            continue;
        }
        if owed > terms.credit_cap_pct {
            issue("credit exceeds credit_cap_pct");
        }
        if owed > 0.0 && first.is_none() && !terms.slos.is_empty() {
            issue("claims a credit when every recorded objective is unbacked");
        }
        let Some(slo) = availability else { continue };
        if !windows.insert((start, end)) {
            issue("duplicates an availability period");
        }
        // An explicitly inclusive tier applies even at the boundary. Without
        // a tier, falling below the target still records a breach.
        let expected = terms.credit_for(period.actual_pct);
        if period.breached != (period.actual_pct < slo.target_pct || expected > 0.0) {
            issue("breached disagrees with the backed availability objective and credit tiers");
        }
        // An agreement with no published ladder cannot price the breach.
        if !terms.credit_tiers.is_empty() && owed != expected {
            issue("credit_pct_owed disagrees with the capped availability credit");
        }
    }
}

fn recovery(plan: &DisasterRecoveryPlan, fail: &mut dyn FnMut(&str)) {
    if plan.rto_target_hours < 0.0 || plan.rpo_target_minutes < 0.0 {
        fail("recovery targets cannot be negative");
    }
    for (i, test) in plan.tests.iter().enumerate() {
        if test.measured_rto_hours < 0.0 || test.measured_rpo_minutes < 0.0 {
            fail(&format!("tests[{i}] has a negative recovery measurement"));
        }
        // A drill can fail a procedural check even when both targets were met.
        // Do not impose today's objectives on an earlier revision's tests.
        if test.conducted_on.0 >= plan.effective_from.0
            && test.outcome != DrTestOutcome::Failed
            && (test.measured_rto_hours > plan.rto_target_hours
                || test.measured_rpo_minutes > plan.rpo_target_minutes)
        {
            fail(&format!(
                "tests[{i}] reports a pass outside the RTO or RPO target"
            ));
        }
    }
}

// Older records know only the day, without a time zone. Compare precise
// instants by UTC and otherwise require an unambiguous date reversal.
fn reversed(first: &IsoDate, last: &IsoDate) -> bool {
    let a = DateTime::parse_from_rfc3339(&first.0);
    let b = DateTime::parse_from_rfc3339(&last.0);
    match (a, b) {
        (Ok(a), Ok(b)) => a > b,
        (Err(_), Err(_)) => first.0 > last.0,
        (Ok(a), _) => last
            .0
            .parse::<NaiveDate>()
            .is_ok_and(|d| (a.naive_utc().date() - d).num_days() > 1),
        (_, Ok(b)) => first
            .0
            .parse::<NaiveDate>()
            .is_ok_and(|d| (d - b.naive_utc().date()).num_days() > 1),
    }
}

fn incident(event: &Incident, fail: &mut dyn FnMut(&str)) {
    // Post-hoc detection is possible. Only compare actual impact milestones.
    let start = event.impact_started_at.as_ref();
    let mitigated = event.mitigated_at.as_ref();
    let end = event.resolved_at.as_ref();
    if [start.zip(mitigated), start.zip(end), mitigated.zip(end)]
        .into_iter()
        .flatten()
        .any(|(a, b)| reversed(a, b))
    {
        fail("impact_started_at, mitigated_at and resolved_at contradict their chronology");
    }
    if event.affected_customers < 0 {
        fail("affected_customers cannot be negative");
    }
    if event
        .sla_credit_pct
        .is_some_and(|pct| !percentage(pct) || (pct > 0.0 && !event.sla_credit_triggered))
    {
        fail("sla_credit_pct must be between 0 and 100 and positive only for a triggered credit");
    }
    for (i, action) in event.corrective_actions.iter().enumerate() {
        if !action.completed && action.completed_on.is_some() {
            fail(&format!(
                "corrective_actions[{i}] has completed_on but is not complete"
            ));
        }
    }
}

fn inspect<T: DeserializeOwned>(
    record: &Record<'_>,
    errors: &mut Vec<String>,
    check: impl FnOnce(&T, &mut dyn FnMut(&str)),
) {
    let mut fail = |detail: &str| errors.push(format!("Layer 4: {}: {detail}", record.path));
    match T::deserialize(record.value) {
        Ok(value) => check(&value, &mut fail),
        Err(_) => fail(&format!("cannot decode typed {} record", record.slug)),
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    for record in records {
        match record.slug {
            "service-level-agreement" => inspect(record, errors, sla),
            "incident" => inspect(record, errors, incident),
            "disaster-recovery-plan" => inspect(record, errors, recovery),
            "business-continuity-plan" => {
                inspect(record, errors, |plan: &BusinessContinuityPlan, fail| {
                    if plan.rto_hours < 0 || !plan.rto_within_mtpd() {
                        fail("rto_hours must be nonnegative and within mtpd_hours");
                    }
                })
            }
            "runbook" => inspect(record, errors, |run: &Runbook, fail| {
                if !run.steps_strictly_ascending() {
                    fail("step ordinals must be strictly ascending");
                }
                if run
                    .recent_executions
                    .iter()
                    .any(|e| e.mttr_minutes.is_some_and(|m| m < 0.0))
                {
                    fail("mttr_minutes cannot be negative");
                }
            }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn issues(slug: &str, value: &Value) -> String {
        let mut errors = Vec::new();
        validate(
            &[Record {
                path: "test.yaml",
                slug,
                value,
            }],
            &mut errors,
        );
        errors.join("\n")
    }

    fn terms() -> Value {
        json!({
            "id": "operations/slas/year", "name": "Annual", "entity": "entity/co",
            "service": "operations/services/api", "owner": "people/team/operator",
            "effective_from": "2026-01-01", "effective_to": "2026-12-31",
            "slis": [
                {"key":"p99", "kind":"latency", "specification":"p99(ms)",
                 "percentile":99.0, "latency_threshold_ms":500},
                {"key":"ok", "kind":"availability", "specification":"good/total"}
            ],
            "slos": [
                {"key":"speed", "sli_key":"p99", "target_pct":99.0,
                 "window":"calendar_month", "backed_by_sla":false},
                {"key":"uptime", "sli_key":"ok", "target_pct":99.95,
                 "window":"calendar_month", "backed_by_sla":true}
            ],
            "credit_cap_pct":20, "exclusions":[],
            "credit_tiers":[
                {"breach_threshold_pct":99.5, "credit_pct":25},
                {"breach_threshold_pct":99.95, "credit_pct":10}
            ],
            "period_history":[
                {"period_start":"2026-04-01", "period_end":"2026-04-30",
                 "actual_pct":99.92, "breached":true, "credit_pct_owed":10}
            ]
        })
    }

    #[test]
    fn sole_backed_availability_uses_inclusive_bands_and_cap() {
        let slug = "service-level-agreement";
        let mut value = terms();
        assert_eq!(issues(slug, &value), "");
        value["period_history"][0]["credit_pct_owed"] = Value::Null;
        assert!(issues(slug, &value).contains("capped availability credit"));
        value["period_history"][0]["breached"] = json!(false);
        assert!(issues(slug, &value).contains("backed availability"));
        value["period_history"][0]["actual_pct"] = json!(99.96);
        assert_eq!(issues(slug, &value), "");
        value["period_history"][0]["actual_pct"] = json!(99.5);
        value["period_history"][0]["breached"] = json!(true);
        value["period_history"][0]["credit_pct_owed"] = json!(25);
        assert!(issues(slug, &value).contains("exceeds credit_cap_pct"));
        value["period_history"][0]["credit_pct_owed"] = json!(20);
        assert_eq!(issues(slug, &value), "");
    }

    #[test]
    fn histories_do_not_imply_a_single_objective_or_reprice_previous_terms() {
        let slug = "service-level-agreement";
        let mut value = terms();
        value["period_history"][0]["credit_pct_owed"] = json!(15);
        assert!(!issues(slug, &value).is_empty());
        value["slos"][0]["backed_by_sla"] = json!(true);
        assert_eq!(issues(slug, &value), "");
        value["slos"][0]["backed_by_sla"] = json!(false);
        value["effective_from"] = json!("2026-05-01");
        assert_eq!(issues(slug, &value), "");
        value["period_history"][0]["breached"] = json!(false);
        assert!(issues(slug, &value).contains("without a breach"));
    }

    #[test]
    fn a_noncontractual_indicator_cannot_justify_a_service_credit() {
        let slug = "service-level-agreement";
        let mut value = terms();
        value["slos"][1]["backed_by_sla"] = json!(false);
        assert!(issues(slug, &value).contains("unbacked"));
        value["slos"][1]["backed_by_sla"] = json!(true);
        value["slos"][1]["target_pct"] = json!(99.8);
        assert!(issues(slug, &value).contains("above the backed availability target"));
        value["credit_tiers"] = json!([]);
        value["period_history"][0]["credit_pct_owed"] = Value::Null;
        value["period_history"][0]["breached"] = json!(false);
        assert_eq!(issues(slug, &value), "");
    }

    #[test]
    fn inconsistent_keys_percentages_and_windows_are_rejected() {
        let slug = "service-level-agreement";
        let mut value = terms();
        value["period_history"] = json!([value["period_history"][0], value["period_history"][0]]);
        assert!(issues(slug, &value).contains("duplicates an availability period"));
        value["slis"][0]["percentile"] = Value::Null;
        value["slis"][1]["key"] = json!("p99");
        value["period_history"][0]["actual_pct"] = json!(100.01);
        value["period_history"][0]["period_end"] = json!("2026-03-31");
        let errors = issues(slug, &value);
        for expected in [
            "latency needs",
            "unique",
            "no matching indicator",
            "between 0 and 100",
            "before its start",
        ] {
            assert!(errors.contains(expected), "{errors}");
        }
    }

    #[test]
    fn recovery_checks_every_in_term_pass_and_keeps_real_failures() {
        let slug = "disaster-recovery-plan";
        let mut value = json!({
            "id":"operations/dr/backup", "entity":"entity/co", "system":"legal/security/assets/db",
            "rto_target_hours":4, "rpo_target_minutes":15, "standby_strategy":"backup_only",
            "backup_cadence":"hourly", "standby_locations":[], "owner":"people/team/operator",
            "status":"approved", "effective_from":"2026-01-01", "next_review_due":"2027-01-01",
            "control_basis":"contract", "tests":[
                {"conducted_on":"2026-03-01", "measured_rto_hours":4, "measured_rpo_minutes":15,
                 "outcome":"passed_with_observations", "findings":[]},
                {"conducted_on":"2026-04-01", "measured_rto_hours":1.2, "measured_rpo_minutes":7,
                 "outcome":"passed", "findings":[]}
            ]
        });
        assert_eq!(issues(slug, &value), "");
        for (field, overrun) in [("measured_rto_hours", 4.1), ("measured_rpo_minutes", 15.1)] {
            let mut changed = value.clone();
            changed["tests"][0][field] = json!(overrun);
            assert!(issues(slug, &changed).contains("reports a pass"));
            changed["tests"][0]["outcome"] = json!("failed");
            assert_eq!(issues(slug, &changed), "");
            changed["tests"][0]["outcome"] = json!("passed");
            changed["tests"][0]["conducted_on"] = json!("2025-12-01");
            assert_eq!(issues(slug, &changed), "");
            changed["tests"][0][field] = json!(-1);
            assert!(issues(slug, &changed).contains("negative"));
        }
        value["tests"][0]["outcome"] = json!("failed");
        assert_eq!(issues(slug, &value), "");
    }

    #[test]
    fn impact_chronology_respects_offsets_and_uncertain_days() {
        let slug = "incident";
        let mut value = json!({
            "id":"operations/incidents/slow", "entity":"entity/co", "kind":"performance_degradation",
            "severity":"sev2", "status":"resolved", "title":"Slow", "summary":"Delays",
            "detected_at":"2026-04-17", "impact_started_at":"2026-04-16T00:01:00+02:00",
            "resolved_at":"2026-04-15T22:02:00Z", "affected_services":[], "affected_customers":1,
            "customer_facing":true, "status_page_updated":false, "incident_commander":"people/team/oncall",
            "timeline":[], "corrective_actions":[{"description":"Track", "owner":"people/team/oncall",
             "due_date":"2026-04-18", "completed":true, "completed_on":"2026-04-19"}],
            "sla_credit_triggered":false, "created_at":"2026-04-17"
        });
        assert_eq!(issues(slug, &value), "");
        value["resolved_at"] = json!("2026-04-15");
        assert_eq!(issues(slug, &value), "");
        value["resolved_at"] = json!("2026-04-15T22:00:00Z");
        value["sla_credit_pct"] = json!(10);
        value["corrective_actions"][0]["completed"] = json!(false);
        let errors = issues(slug, &value);
        assert!(
            errors.contains("chronology")
                && errors.contains("triggered credit")
                && errors.contains("completed_on"),
            "{errors}"
        );
    }
}
