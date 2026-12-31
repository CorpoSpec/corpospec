//! Market evidence is dated at the decision it supports. Retention uses
//! the original cohort size as its denominator at every observation.
use super::{commerce::decimal, foundation::Record};
use crate::refs::validate_path_ref_shape;
use chrono::NaiveDate;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn date(value: &Value) -> Option<NaiveDate> {
    let raw = value.as_str()?;
    let day = raw.parse::<NaiveDate>().ok()?;
    (raw.len() == 10 && day.to_string() == raw).then_some(day)
}

/// A file stem and an id can be two names for one record. Refuse ambiguous
/// evidence if a different record claims the same name.
pub(super) fn index<'a>(records: &[Record<'a>]) -> BTreeMap<&'a str, Option<Record<'a>>> {
    let mut keys = BTreeMap::new();
    for &record in records {
        let stem = record
            .path
            .strip_suffix(".yaml")
            .or_else(|| record.path.strip_suffix(".md"));
        let id = record.value["id"].as_str().filter(|id| Some(*id) != stem);
        for key in [stem, id].into_iter().flatten() {
            keys.entry(key)
                .and_modify(|r| *r = None)
                .or_insert(Some(record));
        }
    }
    keys
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let keys = index(records);
    for &record in records {
        let v = record.value;
        let mut check = |field: &str, slug: &str, many: bool| {
            let mut fail =
                |reason: &str| errors.push(format!("Layer 4: {} {field} {reason}", record.path));
            let refs = match v.get(field) {
                None => return,
                Some(value) if many => {
                    let Some(list) = value.as_array() else {
                        return fail("must be a list of distinct references.");
                    };
                    list.as_slice()
                }
                Some(Value::Null) => return,
                Some(value) => std::slice::from_ref(value),
            };
            let mut seen = BTreeSet::new();
            let as_of = date(&v["as_of"]);
            for reference in refs {
                let Some(target) = reference
                    .as_str()
                    .filter(|s| !s.contains(':') && validate_path_ref_shape(s).is_ok())
                    .and_then(|key| keys.get(key).copied().flatten())
                    .filter(|r| r.slug == slug)
                else {
                    return fail(&format!(
                        "must resolve unambiguously to local {slug} records."
                    ));
                };
                if !seen.insert(target.path) {
                    return fail("names the same record more than once.");
                }
                if record.slug != "cohort"
                    && date(&target.value["as_of"])
                        .zip(as_of)
                        .is_none_or(|(source, decision)| source > decision)
                {
                    return fail(
                        "requires valid as_of dates. Evidence cannot postdate the record using it.",
                    );
                }
            }
        };
        match record.slug {
            "market-sizing" => check("icps", "icp", true),
            "gtm-strategy" => {
                check("market_sizing", "market-sizing", false);
                check("competitive_landscape", "competitor", true);
            }
            "cohort" => {
                check("product", "product", false);
                if let Err(why) = cohort(v) {
                    errors.push(format!("Layer 4: {} {why}", record.path));
                }
            }
            _ => {}
        }
    }
}

/// Check the date, offsets, counts and published rates of a cohort.
/// Check schema conformance and product references separately.
pub fn cohort(v: &Value) -> Result<(), String> {
    if date(&v["period"]).is_none() {
        return Err("period must be a calendar date in YYYY-MM-DD format.".into());
    }
    let size = v["size"]
        .as_u64()
        .ok_or("size must be a nonnegative integer.")?;
    let decimals = match &v["retention_decimals"] {
        Value::Null => None,
        n => Some(
            n.as_u64()
                .filter(|d| *d <= 9)
                .ok_or("retention_decimals must be an integer from 0 to 9.")? as u32,
        ),
    };
    let rows = v["retention"]
        .as_array()
        .ok_or("retention must be a list.")?;
    if size == 0 && !rows.is_empty() {
        return Err("retention observations require a positive original size.".into());
    }
    let mut previous = None;
    for (i, row) in rows.iter().enumerate() {
        let offset = row["period_offset"]
            .as_u64()
            .filter(|n| *n <= u64::from(u32::MAX));
        if offset <= previous {
            return Err(format!(
                "retention[{i}].period_offset must be a strictly increasing nonnegative integer."
            ));
        }
        previous = offset;
        let Some(count) = row["retained"].as_u64().filter(|n| *n <= size) else {
            return Err(format!(
                "retention[{i}].retained must be a count within the original size."
            ));
        };
        let rate = &row["retention_rate"];
        // Even the largest u64 scaled by 10^9 is well within i128. Compute
        // half-up rounding before dividing so ties are independent of floats.
        let rounded = |places| {
            let scale = 10_i128.pow(places);
            let total = i128::from(size);
            let expected = (i128::from(count) * scale + total / 2) / total;
            decimal(rate, scale) == Some(expected)
        };
        let agrees = match decimals {
            Some(places) => rounded(places),
            // Legacy rows may publish full fractions or differing precision.
            None => rate.as_f64() == Some(count as f64 / size as f64) || (1..=9).any(rounded),
        };
        if !agrees {
            return Err(format!(
                "retention[{i}].retention_rate must equal retained / size at the reported precision."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{super::foundation::Record, validate};
    use serde_json::{Value, json};

    fn errors(input: &[(&str, &str, Value)]) -> Vec<String> {
        let records = input
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    #[test]
    fn strategy_uses_distinct_local_profiles_and_a_dated_model_by_id_or_path() {
        let linked = [
            (
                "gtm-strategy",
                "market/gtm-strategy.yaml",
                json!({
                    "as_of":"2026-03-01",
                    "competitive_landscape":["market/competitors/api"],
                    "market_sizing":"market/estimate"
                }),
            ),
            (
                "competitor",
                "market/competitors/api.yaml",
                json!({"id":"market/rival","as_of":"2026-02-28"}),
            ),
            (
                "market-sizing",
                "market/tam-sam-som.yaml",
                json!({
                    "id":"market/estimate","as_of":"2026-03-01","icps":["market/buyer"]
                }),
            ),
            (
                "icp",
                "market/icp/depot.yaml",
                json!({"id":"market/buyer","as_of":"2026-03-01"}),
            ),
        ];
        assert!(errors(&linked).is_empty());
        for (i, key, invalid) in [
            (0, "as_of", Value::Null),
            (0, "market_sizing", json!("market/rival")),
            (
                0,
                "competitive_landscape",
                json!(["market/competitors/api", "market/rival"]),
            ),
            (0, "competitive_landscape", json!(["partner:market/rival"])),
            (1, "as_of", json!("2026-03-02")),
            (1, "as_of", json!("2026-02-29")),
            (2, "as_of", Value::Null),
            (2, "as_of", json!("2026-04-01")),
            (2, "icps", json!(["market/buyer", "market/icp/depot"])),
            (2, "icps", json!(["market/unknown"])),
            (3, "as_of", json!("2026-03-02")),
            (3, "id", json!("market/competitors/api")),
        ] {
            let mut bad = linked.clone();
            bad[i].2[key] = invalid;
            assert!(!errors(&bad).is_empty(), "{i}: {key}");
        }
        let mut shadowed = linked.to_vec();
        shadowed.push((
            "competitor",
            "market/competitors/web.yaml",
            json!({
                "id":"market/competitors/api","as_of":"2026-03-01"
            }),
        ));
        assert!(!errors(&shadowed).is_empty());
        shadowed.reverse();
        assert!(!errors(&shadowed).is_empty());
        assert!(
            errors(&[
                ("market-sizing", "market/tam-sam-som.yaml", json!({})),
                ("gtm-strategy", "market/gtm-strategy.yaml", json!({}))
            ])
            .is_empty()
        );
    }

    #[test]
    fn cohorts_support_sparse_observations_and_reactivation_with_exact_rounding() {
        let sample = [
            (
                "cohort",
                "metrics/cohorts/test.yaml",
                json!({
                    "product":"product/service","size":8,"period":"2024-02-29","retention_decimals":2,
                    "retention":[
                        {"period_offset":0,"retained":8,"retention_rate":1.0},
                        {"period_offset":4,"retained":1,"retention_rate":0.13},
                        {"period_offset":7,"retained":4,"retention_rate":0.5}
                    ]
                }),
            ),
            (
                "product",
                "product/overview.yaml",
                json!({"id":"product/service"}),
            ),
        ];
        assert!(errors(&sample).is_empty());
        for (field, invalid) in [
            ("/product", json!("product/missing")),
            ("/period", json!("2026-02-29")),
            ("/period", json!("2024-2-29")),
            ("/size", json!(0)),
            ("/retention_decimals", json!(10)),
            ("/retention/1/retained", json!(9)),
            ("/retention/1/retention_rate", json!(0.12)),
            ("/retention/1/retention_rate", json!(0.125)),
            ("/retention/2/retention_rate", json!(50)),
            ("/retention/2/period_offset", json!(4)),
            ("/retention/2/period_offset", json!(3)),
        ] {
            let mut bad = sample.clone();
            *bad[0].2.pointer_mut(field).unwrap() = invalid;
            assert!(!errors(&bad).is_empty(), "{field}");
        }
        let mut wrong_kind = sample.clone();
        wrong_kind[1].0 = "product-feature";
        assert!(!errors(&wrong_kind).is_empty());
    }

    #[test]
    fn legacy_fraction_precision_and_large_integer_counts_are_supported() {
        let mut input = [(
            "cohort",
            "metrics/cohorts/test.yaml",
            json!({
                "period":"2026-02-28","size":3,
                "retention":[
                    {"period_offset":1,"retained":2,"retention_rate":0.67},
                    {"period_offset":2,"retained":1,"retention_rate":1.0/3.0}
                ]
            }),
        )];
        assert!(errors(&input).is_empty());
        input[0].2["retention"][0]["retention_rate"] = json!(0.6);
        assert!(!errors(&input).is_empty());
        input[0].2["size"] = json!(u64::MAX);
        input[0].2["retention_decimals"] = json!(9);
        input[0].2["retention"] =
            json!([{"period_offset":1,"retained":u64::MAX,"retention_rate":1.0}]);
        assert!(errors(&input).is_empty());
    }
}
