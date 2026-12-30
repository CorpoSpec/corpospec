//! Service-Level Agreement + Service-Level Objective
//!
//! Encodes the customer-facing SLA (contractual) AND internal SLO
//! (engineering target) — both reference the same SLI (Service Level
//! Indicator) metric. Google SRE workbook + Atlassian SRE handbook
//! conventions. Error budget = 1 − SLO target. Burn rate per the
//! Google SRE multi-window multi-burn-rate alerting model.
//!
//! Per-tier SLA bands (typical):
//! - 99.0%  ("two nines")        — 7h 18min downtime/month
//! - 99.5%                       — 3h 39min/month
//! - 99.9%  ("three nines")      — 43m 50s/month
//! - 99.95%                      — 21m 54s/month
//! - 99.99% ("four nines")       — 4m 22s/month
//! - 99.999% ("five nines")      — 26s/month

use serde::{Deserialize, Serialize};

use crate::common::*;

/// SLI kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SliKind {
    /// Availability — fraction of successful requests.
    Availability,
    /// Latency at a percentile (must specify percentile + threshold).
    Latency,
    /// Throughput / capacity.
    Throughput,
    /// Error rate (% of requests).
    ErrorRate,
    /// Freshness — data staleness.
    Freshness,
    /// Durability — data loss rate.
    Durability,
    /// Correctness — fraction of correct results.
    Correctness,
}

/// Compliance window (rolling vs calendar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ComplianceWindow {
    /// Rolling 28-day.
    Rolling28d,
    /// Rolling 30-day.
    Rolling30d,
    /// Rolling 90-day.
    Rolling90d,
    /// Calendar month.
    CalendarMonth,
    /// Calendar quarter.
    CalendarQuarter,
    /// Calendar year.
    CalendarYear,
}

/// One SLI definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Sli {
    pub key: String,
    pub kind: SliKind,
    /// Free-form query / formula (e.g. PromQL, log query).
    pub specification: String,
    /// Percentile when kind == Latency (e.g. 99.0 = p99).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percentile: Option<f64>,
    /// Latency threshold ms when kind == Latency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_threshold_ms: Option<f64>,
}

/// One SLO target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct Slo {
    pub key: String,
    /// SLI it targets.
    pub sli_key: String,
    /// Target value (0.0-100.0). For availability: % of good requests.
    pub target_pct: f64,
    pub window: ComplianceWindow,
    /// Whether SLO breach triggers a customer credit (SLA-backed).
    pub backed_by_sla: bool,
}

/// SLA credit tier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SlaCreditTier {
    /// SLO breach floor (e.g. 99.0 means "actual ≤ 99.0%").
    pub breach_threshold_pct: f64,
    /// Credit as % of monthly fees.
    pub credit_pct: f64,
}

/// Period result (for last-window report).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SlaPeriodResult {
    pub period_start: IsoDate,
    pub period_end: IsoDate,
    pub actual_pct: f64,
    pub breached: bool,
    /// Credit owed (if any) as % of monthly fees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_pct_owed: Option<f64>,
}

/// SLA + SLO record (one per service).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ServiceLevelAgreement {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// PathRef to the customer (None ⇒ default SLA for all tiers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["customer"])))]
    pub customer: Option<PathRef>,
    /// PathRef to the underlying contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract"])))]
    pub contract_ref: Option<PathRef>,
    /// PathRef to the service / product / product-feature the SLA covers.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "product-feature", "service-catalog-entry"])))]
    pub service: PathRef,
    pub name: String,
    pub slis: Vec<Sli>,
    pub slos: Vec<Slo>,
    /// SLA credit bands (sorted ascending by breach_threshold_pct).
    pub credit_tiers: Vec<SlaCreditTier>,
    /// Maximum credit per period (% of monthly fee).
    pub credit_cap_pct: f64,
    /// Exclusions (planned maintenance, force majeure).
    pub exclusions: Vec<String>,
    /// Last period results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub period_history: Vec<SlaPeriodResult>,
    pub effective_from: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_to: Option<IsoDate>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
}

impl ServiceLevelAgreement {
    /// Compute the credit owed for an actual measurement using the
    /// tier ladder.
    pub fn credit_for(&self, actual_pct: f64) -> f64 {
        let owed = self
            .credit_tiers
            .iter()
            .filter(|t| actual_pct <= t.breach_threshold_pct)
            .map(|t| t.credit_pct)
            .fold(0.0_f64, f64::max);
        owed.min(self.credit_cap_pct)
    }

    /// Whether the most recent period breached the SLA.
    pub fn last_period_breached(&self) -> Option<bool> {
        self.period_history.last().map(|p| p.breached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sla() -> ServiceLevelAgreement {
        ServiceLevelAgreement {
            id: PathRef("product/slas/portal-annual-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            customer: None,
            contract_ref: None,
            service: PathRef("product/portal".into()),
            name: "Portal Business — 99.9% SLA 2026".into(),
            slis: vec![
                Sli {
                    key: "availability".into(),
                    kind: SliKind::Availability,
                    specification: "sum(rate(http_requests_total{status!~\"5..\"}[1m])) / sum(rate(http_requests_total[1m]))".into(),
                    percentile: None,
                    latency_threshold_ms: None,
                },
                Sli {
                    key: "latency_p99".into(),
                    kind: SliKind::Latency,
                    specification: "histogram_quantile(0.99, rate(http_request_duration_ms_bucket[1m]))".into(),
                    percentile: Some(99.0),
                    latency_threshold_ms: Some(500.0),
                },
            ],
            slos: vec![Slo {
                key: "availability-99.9".into(),
                sli_key: "availability".into(),
                target_pct: 99.9,
                window: ComplianceWindow::CalendarMonth,
                backed_by_sla: true,
            }],
            credit_tiers: vec![
                SlaCreditTier {
                    breach_threshold_pct: 99.9,
                    credit_pct: 10.0,
                },
                SlaCreditTier {
                    breach_threshold_pct: 99.0,
                    credit_pct: 25.0,
                },
                SlaCreditTier {
                    breach_threshold_pct: 95.0,
                    credit_pct: 50.0,
                },
            ],
            credit_cap_pct: 50.0,
            exclusions: vec![
                "Scheduled maintenance with ≥48h notice".into(),
                "Force majeure".into(),
            ],
            period_history: vec![SlaPeriodResult {
                period_start: IsoDate("2026-04-01".into()),
                period_end: IsoDate("2026-04-30".into()),
                actual_pct: 99.95,
                breached: false,
                credit_pct_owed: None,
            }],
            effective_from: IsoDate("2026-01-01".into()),
            effective_to: None,
            owner: PathRef("people/team/sre".into()),
        }
    }

    #[test]
    fn credit_for_no_breach() {
        let s = sample_sla();
        assert_eq!(s.credit_for(99.95), 0.0);
    }

    #[test]
    fn credit_for_breach_tier_1() {
        let s = sample_sla();
        // 99.5 ≤ 99.9 → 10% credit
        assert_eq!(s.credit_for(99.5), 10.0);
    }

    #[test]
    fn credit_for_breach_tier_2() {
        let s = sample_sla();
        // 98 ≤ 99.0 → 25% credit (and tier-1 also applies → max = 25)
        assert_eq!(s.credit_for(98.0), 25.0);
    }

    #[test]
    fn credit_capped() {
        let s = sample_sla();
        // 90.0 ≤ 95.0 → 50% but cap is 50%, returns 50.
        assert_eq!(s.credit_for(90.0), 50.0);
    }

    #[test]
    fn last_period_breached_false_when_in_compliance() {
        let s = sample_sla();
        assert_eq!(s.last_period_breached(), Some(false));
    }
}
