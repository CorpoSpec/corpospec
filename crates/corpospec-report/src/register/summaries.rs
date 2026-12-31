//! Aggregate in one pass. No untrusted scalar text is copied to the report.
use super::policy::{Rule, Treatment};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, NaiveDate};
use serde_json::Value;
use std::collections::BTreeMap;

fn visit(value: &Value, path: &str, add: &mut impl FnMut(&Value) -> Result<()>) -> Result<()> {
    if let Some(items) = value.as_array() {
        for child in items {
            visit(child, path, add)?
        }
    } else if path.is_empty() {
        if crate::inventory::populated(value) {
            add(value)?;
        }
    } else {
        let (key, next) = path.split_once('.').unwrap_or((path, ""));
        if let Some(member) = value.get(key) {
            visit(member, next, add)?
        }
    }
    Ok(())
}

#[derive(Default)]
struct Span<T>(Option<(T, T)>);
impl<T: PartialOrd + Copy + std::fmt::Display> Span<T> {
    fn add(&mut self, value: T) {
        let (lo, hi) = self.0.get_or_insert((value, value));
        if value < *lo {
            *lo = value
        }
        if value > *hi {
            *hi = value
        }
    }
    fn text(self) -> Option<String> {
        self.0.map(|(lo, hi)| {
            if lo == hi {
                lo.to_string()
            } else {
                format!("{lo} – {hi}")
            }
        })
    }
}

pub(super) fn summarize(
    docs: &[Value],
    path: &str,
    rule: Rule<'_>,
) -> Result<(usize, Option<String>)> {
    use Treatment::*;
    if matches!(rule.kind, Withhold | Presence) {
        return Ok((0, None));
    }
    let mut days = Span::<NaiveDate>::default();
    let mut numbers = Span::<f64>::default();
    let mut categories = BTreeMap::<&str, usize>::new();
    let mut samples = 0;
    for doc in docs {
        visit(doc, path, &mut |value| {
            samples += 1;
            match rule.kind {
                Withhold | Presence => bail!("Unexpected scalar treatment."),
                Choices => {
                    let allowed = rule
                        .literals
                        .split(',')
                        .find(|s| Some(*s) == value.as_str())
                        .context("Review an unlisted register label.")?;
                    *categories.entry(allowed).or_default() += 1;
                }
                Flags => {
                    let flag = value
                        .as_bool()
                        .context("Expected a boolean register field.")?;
                    *categories
                        .entry(if flag { "yes" } else { "no" })
                        .or_default() += 1;
                }
                Days => {
                    let raw = value.as_str().context("Expected a calendar date.")?;
                    // Preserve the supplied local calendar day, including offsets.
                    let day = if raw.len() == 10 {
                        NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                            .ok()
                            .filter(|d| d.to_string() == raw)
                    } else {
                        DateTime::parse_from_rfc3339(raw)
                            .ok()
                            .map(|d| d.date_naive())
                    };
                    days.add(day.context("Invalid register date.")?);
                }
                Range => {
                    let n = value
                        .as_f64()
                        .filter(|x| x.is_finite())
                        .context("Expected a numeric register field.")?;
                    ensure!(
                        n.abs() <= 9_007_199_254_740_991.0,
                        "Outside the register's safe numeric range."
                    );
                    numbers.add(n);
                }
            }
            Ok(())
        })?;
    }
    let summary = match rule.kind {
        Days => days.text(),
        Range => numbers.text(),
        _ if !categories.is_empty() => Some(
            categories
                .iter()
                .map(|(key, n)| format!("{key} × {n}"))
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        _ => None,
    };
    Ok((samples, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn nested_fields_use_every_row_and_never_promote_unknown_labels() {
        use Treatment::*;
        let docs = [
            json!({"rows":[{"v":false},{"v":null},{"v":true},{"v":false}]}),
            json!({"rows":[]}),
        ];
        let rule = |kind| Rule {
            kind,
            literals: "done,waiting",
        };
        assert_eq!(
            summarize(&docs, "rows.v", rule(Flags)).unwrap(),
            (3, Some("no × 2 · yes × 1".into()))
        );
        assert_eq!(
            summarize(&docs, "rows.v", rule(Withhold)).unwrap(),
            (0, None)
        );
        let bad = [json!({"v":"private_marker"})];
        for kind in [Flags, Range, Days, Choices] {
            let error = summarize(&bad, "v", rule(kind)).unwrap_err();
            assert!(!format!("{error:#}").contains("private_marker"));
        }
        let statuses = [json!({"v":["done","waiting","done"]})];
        assert_eq!(
            summarize(&statuses, "v", rule(Choices)).unwrap(),
            (3, Some("done × 2 · waiting × 1".into()))
        );
        let metrics = [json!({"v":[-2.5,0,1.25]})];
        assert_eq!(
            summarize(&metrics, "v", rule(Range)).unwrap(),
            (3, Some("-2.5 – 1.25".into()))
        );
        assert!(summarize(&[json!({"v":9_007_199_254_740_993_i64})], "v", rule(Range)).is_err());
    }
    #[test]
    fn a_day_is_a_calendar_label_and_never_an_event_cutoff() {
        let rule = Rule {
            kind: Treatment::Days,
            literals: "",
        };
        let days = [json!({"days":["2026-03-01T00:01:00+09:00","2026-03-31"]})];
        assert_eq!(
            summarize(&days, "days", rule).unwrap(),
            (2, Some("2026-03-01 – 2026-03-31".into()))
        );
        assert!(summarize(&[json!({"d":"2026-02-29"})], "d", rule).is_err());
    }
}
