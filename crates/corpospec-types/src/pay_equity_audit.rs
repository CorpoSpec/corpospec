//! Pay-equity audit — implementing EU 2023/970 Art. 9
//! mandatory pay-gap reporting.
//!
//! EU 2023/970 Pay Transparency Directive applies to employers ≥100
//! FTE in any EU member state. Phased deadlines (Art. 9 §2):
//!  - ≥250 FTE: first report by 2027-06-07, annually thereafter.
//!  - 150–249 FTE: first report by 2027-06-07, every 3 years.
//!  - 100–149 FTE: first report by 2031-06-07, every 3 years.
//!
//! Required content:
//!  1. Overall gender pay gap (mean + median, base + total comp).
//!  2. Gender pay gap by quartile (Q1–Q4).
//!  3. Gender pay gap by job category — work-of-equal-value comparison.
//!  4. Variable-pay (bonus/equity) gap.
//!  5. Unjustified gaps ≥5% trigger Art. 10 joint pay assessment +
//!     corrective action plan.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Comparison axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PayAxis {
    Gender,
    Age,
    Ethnicity,
    Disability,
}

/// Pay component scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PayComponent {
    BaseSalary,
    /// All variable cash compensation.
    VariableCash,
    /// Equity grants at fair value.
    Equity,
    /// All-in: base + variable + equity FV + benefits.
    TotalCompensation,
}

/// One pay-gap measurement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PayGapMeasurement {
    pub axis: PayAxis,
    pub component: PayComponent,
    /// Mean gap pct (positive: reference group earns more).
    pub mean_gap_pct: f64,
    pub median_gap_pct: f64,
    pub reference_group: String,
    pub comparator_group: String,
    pub population_size: i32,
}

/// Per-job-category breakdown for "work of equal value" analysis
/// (EU 2023/970 Art. 9 §1c).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct JobCategoryGap {
    /// Internal category label (Hay-grade, internal level, etc. — must
    /// be objective and gender-neutral per Art. 9 §3).
    pub category: String,
    pub mean_gap_pct: f64,
    pub median_gap_pct: f64,
    pub population_size: i32,
    /// Whether this category exceeds the 5% Art. 10 trigger.
    pub crosses_art10_threshold: bool,
}

/// Quartile breakdown (Q1 lowest pay → Q4 highest).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct QuartileGap {
    pub quartile: i32,
    pub female_share_pct: f64,
    pub male_share_pct: f64,
    pub other_share_pct: f64,
    pub mean_gap_pct: f64,
}

/// Audit report lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PayAuditStatus {
    Draft,
    Validated,
    /// Filed with the supervisory authority.
    Filed,
    /// Joint pay assessment in progress (Art. 10).
    JointAssessmentInProgress,
    Closed,
}

/// Pay-equity audit record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PayEquityAudit {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub reporting_period_start: IsoDate,
    pub reporting_period_end: IsoDate,
    pub headcount_fte: i32,
    pub jurisdiction: IsoCountry,
    pub measurements: Vec<PayGapMeasurement>,
    pub quartiles: Vec<QuartileGap>,
    pub job_category_breakdown: Vec<JobCategoryGap>,
    /// Whether any unjustified gap ≥5% triggers Art. 10.
    pub triggers_art10_joint_assessment: bool,
    /// PathRef into the joint pay assessment record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["pay-equity-audit"])))]
    pub joint_assessment_ref: Option<PathRef>,
    /// PathRef into the corrective action plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["roadmap-initiative"])))]
    pub corrective_plan: Option<PathRef>,
    pub status: PayAuditStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed_at: Option<IsoDate>,
    /// PathRef into the published report (Art. 9 §6 publication duty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub published_report: Option<PathRef>,
    /// 10-year retention (HGB §257 + audit-trail convention).
    pub retention_until: IsoDate,
}

impl PayEquityAudit {
    /// Whether the EU 2023/970 reporting threshold applies.
    pub fn subject_to_eu_2023_970(&self) -> bool {
        self.headcount_fte >= 100
    }

    /// Largest gap pct across all measurements.
    pub fn max_gap_pct(&self) -> f64 {
        self.measurements
            .iter()
            .map(|m| m.mean_gap_pct.max(m.median_gap_pct))
            .fold(f64::MIN, f64::max)
    }

    /// Whether Art. 10 should trigger (>5% gap in any measurement, or
    /// any job category flagged).
    pub fn should_trigger_art10(&self) -> bool {
        self.max_gap_pct() > 5.0
            || self
                .job_category_breakdown
                .iter()
                .any(|c| c.crosses_art10_threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_audit() -> PayEquityAudit {
        PayEquityAudit {
            id: PathRef("people/pay_equity/audits/2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            reporting_period_start: IsoDate("2026-01-01".into()),
            reporting_period_end: IsoDate("2026-12-31".into()),
            headcount_fte: 150,
            jurisdiction: IsoCountry("DE".into()),
            measurements: vec![
                PayGapMeasurement {
                    axis: PayAxis::Gender,
                    component: PayComponent::TotalCompensation,
                    mean_gap_pct: 3.2,
                    median_gap_pct: 2.8,
                    reference_group: "male".into(),
                    comparator_group: "female".into(),
                    population_size: 150,
                },
                PayGapMeasurement {
                    axis: PayAxis::Gender,
                    component: PayComponent::Equity,
                    mean_gap_pct: 6.1,
                    median_gap_pct: 4.5,
                    reference_group: "male".into(),
                    comparator_group: "female".into(),
                    population_size: 150,
                },
            ],
            quartiles: vec![QuartileGap {
                quartile: 4,
                female_share_pct: 30.0,
                male_share_pct: 65.0,
                other_share_pct: 5.0,
                mean_gap_pct: 8.0,
            }],
            job_category_breakdown: vec![JobCategoryGap {
                category: "Level 5 — Senior IC".into(),
                mean_gap_pct: 6.5,
                median_gap_pct: 5.5,
                population_size: 40,
                crosses_art10_threshold: true,
            }],
            triggers_art10_joint_assessment: true,
            joint_assessment_ref: Some(PathRef("people/pay_equity/joint_assessments/2026".into())),
            corrective_plan: Some(PathRef("people/pay_equity/corrective/2026".into())),
            status: PayAuditStatus::JointAssessmentInProgress,
            filed_at: Some(IsoDate("2027-03-31".into())),
            published_report: Some(PathRef("public/reports/pay-gap-2026".into())),
            retention_until: IsoDate("2036-12-31".into()),
        }
    }

    #[test]
    fn subject_to_eu_2023_970_true_at_100() {
        let mut a = sample_audit();
        a.headcount_fte = 100;
        assert!(a.subject_to_eu_2023_970());
    }

    #[test]
    fn subject_to_eu_2023_970_false_below() {
        let mut a = sample_audit();
        a.headcount_fte = 99;
        assert!(!a.subject_to_eu_2023_970());
    }

    #[test]
    fn detects_art10_trigger_via_measurement_gap() {
        let a = sample_audit();
        assert!(a.should_trigger_art10());
    }

    #[test]
    fn detects_art10_trigger_via_category_only() {
        let mut a = sample_audit();
        a.measurements = vec![PayGapMeasurement {
            axis: PayAxis::Gender,
            component: PayComponent::BaseSalary,
            mean_gap_pct: 2.0,
            median_gap_pct: 1.5,
            reference_group: "male".into(),
            comparator_group: "female".into(),
            population_size: 150,
        }];
        // category still has crosses_art10_threshold: true.
        assert!(a.should_trigger_art10());
    }

    #[test]
    fn max_gap_pct_returns_largest() {
        let a = sample_audit();
        assert!((a.max_gap_pct() - 6.1).abs() < 1e-9);
    }
}
