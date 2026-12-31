use serde::{Deserialize, Serialize};

/// Check a legacy model's balance sheet in major currency units. A difference
/// of up to and including 0.01 is allowed, independent of currency. Ledger
/// reconciliation has separate exact rules and never uses this allowance.
///
/// Each decoded number must be finite, have magnitude at most 2^53 - 1 and
/// fit nine decimal places after allowing for floating-point evaluation noise.
/// The original precision of a value already rounded to f64 cannot be recovered.
pub fn check_balance_sheet(assets: f64, liabilities: f64, equity: f64) -> Result<(), &'static str> {
    const INVALID: &str = "Use finite balance sheet amounts within ±9007199254740991 with at most nine decimal places.";
    const TOLERANCE: u128 = 10_000_000; // 0.01 in billionths of a currency unit

    fn billionths(value: f64) -> Option<i128> {
        if !value.is_finite() || value.abs() > 9_007_199_254_740_991.0 {
            return None;
        }
        // Use the shortest round-tripping decimal. Scaling a large float
        // directly, or printing it to nine places, can invent extra digits.
        let decimal = value.to_string();
        let places = decimal.split_once('.').map_or(0, |(_, tail)| tail.len());
        if places > 9 {
            // Accommodate computed values like 0.1 + 0.2. Never allow the
            // error budget to grow to a full billionth on large operands.
            let rounded = format!("{value:.9}");
            let noise = (2.0 * f64::EPSILON * value.abs().max(1.0)).min(1e-12);
            if (value - rounded.parse::<f64>().ok()?).abs() > noise {
                return None;
            }
            return rounded.replace('.', "").parse().ok();
        }
        decimal
            .replace('.', "")
            .parse::<i128>()
            .ok()?
            .checked_mul(10_i128.pow(9 - places as u32))
    }

    let assets = billionths(assets).ok_or(INVALID)?;
    let liabilities = billionths(liabilities).ok_or(INVALID)?;
    let equity = billionths(equity).ok_or(INVALID)?;
    let expected = liabilities.checked_add(equity).ok_or(INVALID)?;
    if assets.abs_diff(expected) > TOLERANCE {
        return Err("Balance sheet imbalance exceeds 0.01 in the model currency.");
    }
    Ok(())
}

/// A cross-pillar consistency violation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConsistencyViolation {
    pub check: String,
    pub pillars: Vec<String>,
    pub description: String,
    pub severity: ViolationSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ViolationSeverity {
    Error,
    Warning,
}

/// Overall status of a consistency check run.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ConsistencyStatus {
    /// No violations found.
    Healthy,
    /// Warnings found, no errors.
    Attention,
    /// At least one error found.
    Critical,
}

/// Report of all consistency check results.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConsistencyReport {
    pub violations: Vec<ConsistencyViolation>,
    pub checks_run: usize,
    pub errors: usize,
    pub warnings: usize,
    pub status: ConsistencyStatus,
}

impl ConsistencyReport {
    /// Combine reports for separate classes or financial statements.
    pub fn include(&mut self, source: &str, mut other: Self) {
        self.checks_run += other.checks_run;
        self.warnings += other.warnings;
        self.errors += other.errors;
        for violation in &mut other.violations {
            violation.description = format!("{} · {}", source, violation.description);
        }
        self.violations.extend(other.violations);
        self.status = if self.errors > 0 {
            ConsistencyStatus::Critical
        } else if self.warnings > 0 || self.checks_run == 0 {
            ConsistencyStatus::Attention
        } else {
            ConsistencyStatus::Healthy
        };
    }
    pub fn is_clean(&self) -> bool {
        self.checks_run > 0 && self.violations.is_empty()
    }

    pub fn has_errors(&self) -> bool {
        self.errors > 0
    }
}

/// Validates cross-pillar consistency in a CorpoSpec repository.
pub struct ConsistencyCheck;

impl ConsistencyCheck {
    /// Check all cross-pillar consistency rules.
    pub fn check(data: &ConsistencyData) -> ConsistencyReport {
        Self::check_with_private_metrics(data, |_| false)
    }

    /// Keep exact IDs for matching while omitting sensitive definitions
    /// from missing-reading messages. No checks are suppressed.
    pub fn check_with_private_metrics(
        data: &ConsistencyData,
        private: impl Fn(&str) -> bool,
    ) -> ConsistencyReport {
        let mut violations = Vec::new();
        let mut checks_run = 0;

        // Check 1: Headcount matches payroll
        checks_run += usize::from(data.org_headcount.is_some() && data.payroll_headcount.is_some());
        if let (Some(headcount), Some(payroll_count)) = (data.org_headcount, data.payroll_headcount)
            && headcount != payroll_count
        {
            violations.push(ConsistencyViolation {
                check: "headcount_payroll_match".to_string(),
                pillars: vec!["people".to_string(), "financials".to_string()],
                description: format!(
                    "{} people in org chart but payroll shows {} entries",
                    headcount, payroll_count
                ),
                severity: ViolationSeverity::Error,
            });
        }

        // Check 2: Equity sums to <= 100% (authorized)
        checks_run +=
            usize::from(data.shares_outstanding.is_some() && data.shares_authorized.is_some());
        if let (Some(outstanding), Some(authorized)) =
            (data.shares_outstanding, data.shares_authorized)
            && outstanding > authorized
        {
            violations.push(ConsistencyViolation {
                check: "equity_authorized_shares".to_string(),
                pillars: vec!["entity".to_string()],
                description: format!(
                    "Outstanding shares ({}) exceed authorized shares ({})",
                    outstanding, authorized
                ),
                severity: ViolationSeverity::Error,
            });
        }

        // Check 3: Metric definitions have a snapshot or a scoped observation.
        checks_run += usize::from(!data.defined_metrics.is_empty());
        for metric_id in &data.defined_metrics {
            if !data.metrics_with_snapshots.contains(metric_id) {
                let label = if private(metric_id) {
                    "A restricted metric".to_owned()
                } else {
                    format!("Metric '{metric_id}'")
                };
                violations.push(ConsistencyViolation {
                    check: "metric_snapshot_coverage".to_string(),
                    pillars: vec!["metrics".to_string()],
                    description: match &data.current_date {
                        Some(day) => {
                            format!("{label} has no reading available by {day}")
                        }
                        None => {
                            format!("{label} has no recorded snapshot or observation")
                        }
                    },
                    severity: ViolationSeverity::Warning,
                });
            }
        }

        // Check 4: Contract expiration dates
        checks_run += usize::from(
            data.current_date.is_some()
                && data
                    .contracts
                    .iter()
                    .any(|c| c.status == "active" && c.expiration_date.is_some()),
        );
        for contract in &data.contracts {
            if let Some(ref expiry) = contract.expiration_date
                && let Some(ref current_date) = data.current_date
                && expiry < current_date
                && contract.status == "active"
            {
                violations.push(ConsistencyViolation {
                    check: "contract_expiration".to_string(),
                    pillars: vec!["legal".to_string()],
                    description: format!(
                        "Contract '{}' expired on {} but status is still active",
                        contract.id, expiry
                    ),
                    severity: ViolationSeverity::Error,
                });
            }
        }

        // Check 5: OKR key results reference existing metrics
        checks_run += usize::from(!data.okr_metric_refs.is_empty());
        for kr_metric in &data.okr_metric_refs {
            if !data.defined_metrics.contains(kr_metric) {
                violations.push(ConsistencyViolation {
                    check: "okr_metric_reference".to_string(),
                    pillars: vec!["governance".to_string(), "metrics".to_string()],
                    description: format!(
                        "OKR key result references metric '{}' which doesn't exist",
                        kr_metric
                    ),
                    severity: ViolationSeverity::Error,
                });
            }
        }

        // Check 6: Balance sheet equation (A = L + E)
        checks_run += usize::from(
            data.total_assets.is_some()
                && data.total_liabilities.is_some()
                && data.total_equity.is_some(),
        );
        if let (Some(assets), Some(liabilities), Some(equity)) =
            (data.total_assets, data.total_liabilities, data.total_equity)
            && let Err(reason) = check_balance_sheet(assets, liabilities, equity)
        {
            violations.push(ConsistencyViolation {
                check: "balance_sheet_equation".to_string(),
                pillars: vec!["financials".to_string()],
                description: format!(
                    "{reason} Assets {assets}, liabilities {liabilities}, equity {equity}."
                ),
                severity: ViolationSeverity::Error,
            });
        }

        let errors = violations
            .iter()
            .filter(|v| v.severity == ViolationSeverity::Error)
            .count();
        let warnings = violations
            .iter()
            .filter(|v| v.severity == ViolationSeverity::Warning)
            .count();
        let status = if errors > 0 {
            ConsistencyStatus::Critical
        } else if warnings > 0 || checks_run == 0 {
            ConsistencyStatus::Attention
        } else {
            ConsistencyStatus::Healthy
        };

        ConsistencyReport {
            violations,
            checks_run,
            errors,
            warnings,
            status,
        }
    }
}

/// Aggregated data needed for consistency checks.
/// Constructed from CorpoSpec repository data before passing to `ConsistencyCheck::check()`.
#[derive(Debug, Clone, Default)]
pub struct ConsistencyData {
    pub current_date: Option<String>,
    pub org_headcount: Option<u32>,
    pub payroll_headcount: Option<u32>,
    pub shares_outstanding: Option<u64>,
    pub shares_authorized: Option<u64>,
    pub defined_metrics: Vec<String>,
    pub metrics_with_snapshots: Vec<String>,
    pub contracts: Vec<ContractSummary>,
    pub okr_metric_refs: Vec<String>,
    pub total_assets: Option<f64>,
    pub total_liabilities: Option<f64>,
    pub total_equity: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ContractSummary {
    pub id: String,
    pub status: String,
    pub expiration_date: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_data_produces_clean_report() {
        let data = ConsistencyData {
            current_date: Some("2026-03-06".to_string()),
            org_headcount: Some(5),
            payroll_headcount: Some(5),
            shares_outstanding: Some(10_000_000),
            shares_authorized: Some(15_000_000),
            defined_metrics: vec!["metrics/definitions/mrr".to_string()],
            metrics_with_snapshots: vec!["metrics/definitions/mrr".to_string()],
            contracts: vec![],
            okr_metric_refs: vec!["metrics/definitions/mrr".to_string()],
            total_assets: Some(10000.0),
            total_liabilities: Some(0.0),
            total_equity: Some(10000.0),
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.is_clean());
        assert!(!report.has_errors());
        assert_eq!(report.status, ConsistencyStatus::Healthy);
        assert_eq!(report.errors, 0);
        assert_eq!(report.warnings, 0);
    }

    #[test]
    fn headcount_mismatch_detected() {
        let data = ConsistencyData {
            org_headcount: Some(5),
            payroll_headcount: Some(4),
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.has_errors());
        assert_eq!(report.status, ConsistencyStatus::Critical);
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.check == "headcount_payroll_match")
        );
    }

    #[test]
    fn shares_exceeding_authorized_detected() {
        let data = ConsistencyData {
            shares_outstanding: Some(15_000_000),
            shares_authorized: Some(10_000_000),
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.has_errors());
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.check == "equity_authorized_shares")
        );
    }

    #[test]
    fn expired_active_contract_detected() {
        let data = ConsistencyData {
            current_date: Some("2026-03-06".to_string()),
            contracts: vec![ContractSummary {
                id: "legal/contracts/vendor-a".to_string(),
                status: "active".to_string(),
                expiration_date: Some("2026-01-15".to_string()),
            }],
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.has_errors());
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.check == "contract_expiration")
        );
    }

    #[test]
    fn missing_metric_snapshot_is_warning() {
        let data = ConsistencyData {
            defined_metrics: vec!["metrics/definitions/mrr".to_string()],
            metrics_with_snapshots: vec![],
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(!report.is_clean());
        assert_eq!(report.status, ConsistencyStatus::Attention);
        assert_eq!(report.errors, 0);
        assert_eq!(report.warnings, 1);
        let violation = report
            .violations
            .iter()
            .find(|v| v.check == "metric_snapshot_coverage")
            .unwrap();
        assert_eq!(violation.severity, ViolationSeverity::Warning);
    }

    #[test]
    fn balance_sheet_tolerance_is_inclusive_for_both_signs() {
        for expected in [10.0, 100.0, 45_314.0, 75_386.0, 7_700_000.0, 100_000_000.0] {
            for drift in [-0.02_f64, -0.01, 0.0, 0.01, 0.02] {
                let report = ConsistencyCheck::check(&ConsistencyData {
                    total_assets: Some(expected + drift),
                    total_liabilities: Some(expected + 50.0),
                    total_equity: Some(-50.0),
                    ..Default::default()
                });
                assert_eq!(report.is_clean(), drift.abs() <= 0.01, "{expected} {drift}");
            }
        }
        // Adding in binary first would erase the final billionth.
        assert!(check_balance_sheet(100_000_000.01, 100_000_000.0, 0.0).is_ok());
        assert!(check_balance_sheet(100_000_000.01, 100_000_000.0, -1e-9).is_err());
        assert!(check_balance_sheet(0.1 + 0.2, 0.1, 0.19).is_ok());
        assert!(check_balance_sheet(0.3, 0.1, 0.210000001).is_err());
    }

    #[test]
    fn unsupported_balance_sheet_precision_cannot_pass_by_cancellation() {
        for invalid in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            1e16,
            1e-10,
        ] {
            assert!(check_balance_sheet(invalid, invalid, 0.0).is_err());
            assert!(check_balance_sheet(0.0, invalid, -invalid).is_err());
        }
    }

    #[test]
    fn balance_sheet_imbalance_detected() {
        let data = ConsistencyData {
            total_assets: Some(10000.0),
            total_liabilities: Some(0.0),
            total_equity: Some(8000.0), // Should be 10000 to balance
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.has_errors());
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.check == "balance_sheet_equation")
        );
    }

    #[test]
    fn okr_referencing_nonexistent_metric() {
        let data = ConsistencyData {
            defined_metrics: vec!["metrics/definitions/mrr".to_string()],
            okr_metric_refs: vec!["metrics/definitions/nonexistent".to_string()],
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert!(report.has_errors());
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.check == "okr_metric_reference")
        );
    }

    #[test]
    fn warnings_only_produces_attention_status() {
        let data = ConsistencyData {
            defined_metrics: vec![
                "metrics/definitions/mrr".to_string(),
                "metrics/definitions/arr".to_string(),
            ],
            metrics_with_snapshots: vec![],
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert_eq!(report.status, ConsistencyStatus::Attention);
        assert_eq!(report.errors, 0);
        assert_eq!(report.warnings, 2);
    }

    #[test]
    fn mixed_errors_and_warnings_produces_critical() {
        let data = ConsistencyData {
            org_headcount: Some(5),
            payroll_headcount: Some(4), // error
            defined_metrics: vec!["metrics/definitions/mrr".to_string()],
            metrics_with_snapshots: vec![], // warning
            ..Default::default()
        };

        let report = ConsistencyCheck::check(&data);
        assert_eq!(report.status, ConsistencyStatus::Critical);
        assert_eq!(report.errors, 1);
        assert_eq!(report.warnings, 1);
    }
}
