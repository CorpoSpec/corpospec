//! Check the experiment record, not the business merit of its decision.
//! Guardrails, stopping rules and the decision date can require external data.
use super::{Check, Index};
use corpospec_types::ab_experiment::{AbExperiment, ExperimentDecision, ExperimentStatus};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

fn unique<'a>(mut keys: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    keys.all(|key| !key.trim().is_empty() && seen.insert(key))
}

fn probability(n: f64) -> bool {
    (0.0..=1.0).contains(&n)
}

pub(super) fn check(v: &Value, index: &Index<'_>) -> Check {
    let study = AbExperiment::deserialize(v).map_err(|_| "cannot decode ab-experiment")?;
    if study.start_date.0 > study.end_date.0 {
        return Err("experiment ends before its start");
    }
    if !study.variants.is_empty()
        && (!study.allocations_sum_100()
            || !unique(study.variants.iter().map(|arm| arm.key.as_str()))
            || study
                .variants
                .iter()
                .any(|arm| !(0.0..=100.0).contains(&arm.allocation_pct)))
    {
        return Err(
            "experiment variants need distinct keys and allocations between 0 and 100 that total 100 percent",
        );
    }
    if study.target_sample_size_per_variant < 0
        || study
            .observed_sample_size_per_variant
            .is_some_and(|n| n < 0)
    {
        return Err("experiment sample sizes must be nonnegative");
    }
    if !probability(study.alpha) || !probability(study.power) {
        return Err("experiment alpha and power must be between 0 and 1");
    }
    if !unique(study.metrics.iter().map(|m| m.key.as_str())) {
        return Err("experiment metrics need distinct keys");
    }
    for metric in &study.metrics {
        if metric.p_value.is_some_and(|p| !probability(p)) {
            return Err("experiment p_value must be between 0 and 1");
        }
        if metric
            .ci_lower_pct
            .zip(metric.ci_upper_pct)
            .is_some_and(|(lo, hi)| lo > hi)
        {
            return Err("experiment confidence interval has reversed bounds");
        }
    }
    if study.status == ExperimentStatus::Decided && study.decision == ExperimentDecision::Pending {
        return Err("decided experiment still has a pending decision");
    }

    // A flag can be reused or retired. Neither its current rollout nor its
    // latest decision reference reconstructs a historical traffic split.
    if let Some(flag) = index.target(v, "feature_flag_ref", "feature-flag")
        && flag["created_at"]
            .as_str()
            .is_some_and(|day| day > study.end_date.0.as_str())
    {
        return Err("feature_flag_ref was created after the experiment ended");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::issues;
    use serde_json::{Value, json};

    fn study() -> Value {
        json!({
            "id":"experiments/modal", "entity":"entity/company", "name":"New modal",
            "hypothesis":"More checkouts", "analysis_plan":"Two arms", "status":"concluded",
            "start_date":"2026-01-15", "end_date":"2026-02-28",
            "owner":"people/team/team", "decision":"ship_treatment",
            "variants":[{"key":"control","description":"Four steps","allocation_pct":50},
                        {"key":"treatment","description":"Two steps","allocation_pct":50}],
            "metrics":[{"key":"completion","primary":true,"guardrail":false,
                        "direction":"increase","minimum_detectable_effect_pct":10,
                        "p_value":0.008,"ci_lower_pct":4.1,"ci_upper_pct":20.5}],
            "target_sample_size_per_variant":4000,"observed_sample_size_per_variant":4183,
            "alpha":0.05, "power":0.8, "feature_flag_ref":"flags/modal"
        })
    }

    #[test]
    fn inconsistent_experiment_numbers_do_not_support_a_decision() {
        let run = |value| issues(&[("ab-experiment", "experiments/modal.yaml", value)]);
        assert_eq!(run(study()), "");
        for (field, bad, reason) in [
            ("/variants/1/allocation_pct", json!(75), "allocations"),
            ("/variants/1/key", json!("control"), "distinct keys"),
            ("/metrics/0/p_value", json!(1.008), "p_value"),
            ("/metrics/0/ci_lower_pct", json!(22), "confidence interval"),
            ("/power", json!(-1), "power"),
            (
                "/observed_sample_size_per_variant",
                json!(-1),
                "sample sizes",
            ),
            ("/end_date", json!("2026-01-01"), "ends before"),
        ] {
            let mut value = study();
            *value.pointer_mut(field).unwrap() = bad;
            assert!(run(value).contains(reason), "{field}");
        }
        let mut value = study();
        value["variants"][0]["allocation_pct"] = json!(-10);
        value["variants"][1]["allocation_pct"] = json!(110);
        assert!(run(value).contains("allocations"));
    }

    #[test]
    fn allow_early_stops_partial_readings_and_flag_reuse_but_not_future_flags() {
        let mut rows = [
            ("ab-experiment", "experiments/modal.yaml", study()),
            (
                "feature-flag",
                "flags/modal.yaml",
                json!({
                    "id":"operations/flags/modal","created_at":"2026-01-15","state":"removed",
                    "decision_ref":"experiments/newer"
                }),
            ),
        ];
        rows[0].2["status"] = json!("stopped_early");
        rows[0].2["observed_sample_size_per_variant"] = json!(1000);
        rows[0].2["metrics"][0]["p_value"] = Value::Null;
        rows[0].2["metrics"][0]["ci_upper_pct"] = Value::Null;
        assert_eq!(issues(&rows), "");
        rows[1].2["created_at"] = json!("2026-03-28");
        assert!(issues(&rows).contains("created after"));
        rows[0].2["feature_flag_ref"] = json!("partner:flags/modal");
        assert_eq!(issues(&rows), "");
        rows[0].2["feature_flag_ref"] = Value::Null;
        rows[0].2["decision"] = json!("pending");
        rows[0].2["status"] = json!("running");
        assert_eq!(issues(&rows), "");
        rows[0].2["status"] = json!("decided");
        assert!(issues(&rows).contains("pending"));
    }
}
