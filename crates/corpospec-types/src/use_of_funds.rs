//! Use of funds — per-round budget
//!
//! Investor-deck-shape allocation: category breakdown with planned hires,
//! infrastructure milestones, vendor commitments, and KPI targets to
//! the next round. Sequoia / a16z / YC standard pre-seed and seed deck
//! slide.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Top-level allocation category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UofCategory {
    Hiring,
    Product,
    Gtm,
    Infra,
    Legal,
    Reserves,
    /// Custom category — caller supplies a label.
    Other,
}

/// One planned hire allocated against this round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PlannedHire {
    /// PathRef into `people/roles/<slug>` when the role is defined.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["role"])))]
    pub role: PathRef,
    pub headcount: i32,
    pub expected_start: IsoDate,
    pub annual_comp_total: MonetaryAmount,
}

/// Milestone the round is expected to deliver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct MilestoneTarget {
    pub label: String,
    pub achieve_by: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// One allocation row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UofAllocation {
    pub category: UofCategory,
    /// Free-form label when `category: Other`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_label: Option<String>,
    pub amount: MonetaryAmount,
    pub pct: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hires: Vec<PlannedHire>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub milestones: Vec<MilestoneTarget>,
    /// References to vendors for committed spending.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub vendors: Vec<PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// KPI target the round aims to deliver before the next round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct KpiTarget {
    /// PathRef into a MetricDefinition.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["metric"])))]
    pub metric_ref: PathRef,
    pub target: f64,
    pub achieve_by: IsoDate,
}

/// Named assumption underlying the budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UofAssumption {
    pub name: String,
    pub value: String,
    pub description: String,
}

/// Sensitivity scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UofScenario {
    pub name: String,
    pub description: String,
    /// Adjustment to runway in months relative to base case.
    pub runway_delta_months: f64,
}

/// Allocation of funds from a financing round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UseOfFunds {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Reference to the financing round.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["round"])))]
    pub round_ref: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub total_funds: MonetaryAmount,
    pub currency: IsoCurrency,
    pub runway_months: f64,
    pub categories: Vec<UofAllocation>,
    pub kpis_to_next_round: Vec<KpiTarget>,
    pub assumptions: Vec<UofAssumption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sensitivity_scenarios: Vec<UofScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl UseOfFunds {
    /// Sum of allocation amounts across categories.
    pub fn allocated_total(&self) -> f64 {
        self.categories.iter().map(|c| c.amount.amount).sum()
    }

    /// Whether category amounts reconcile to total_funds within 0.01.
    pub fn amounts_reconcile(&self) -> bool {
        (self.allocated_total() - self.total_funds.amount).abs() < 0.01
    }

    /// Whether category percentages sum to 100% within 0.05.
    pub fn pct_sums_to_100(&self) -> bool {
        let sum: f64 = self.categories.iter().map(|c| c.pct).sum();
        (sum - 100.0).abs() < 0.05
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_uof() -> UseOfFunds {
        UseOfFunds {
            id: PathRef("financials/use-of-funds/pre-seed-2026".into()),
            round_ref: PathRef("entity/equity/rounds/pre-seed-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            total_funds: MonetaryAmount {
                amount: 2_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            currency: IsoCurrency("EUR".into()),
            runway_months: 18.0,
            categories: vec![
                UofAllocation {
                    category: UofCategory::Hiring,
                    custom_label: None,
                    amount: MonetaryAmount {
                        amount: 1_100_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    pct: 55.0,
                    hires: vec![PlannedHire {
                        role: PathRef("people/roles/qa".into()),
                        headcount: 1,
                        expected_start: IsoDate("2026-09-01".into()),
                        annual_comp_total: MonetaryAmount {
                            amount: 150_000.0,
                            currency: IsoCurrency("EUR".into()),
                        },
                    }],
                    milestones: vec![],
                    vendors: vec![],
                    note: None,
                },
                UofAllocation {
                    category: UofCategory::Gtm,
                    custom_label: None,
                    amount: MonetaryAmount {
                        amount: 300_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    pct: 15.0,
                    hires: vec![],
                    milestones: vec![MilestoneTarget {
                        label: "Complete the pilot".into(),
                        achieve_by: IsoDate("2027-03-31".into()),
                        description: None,
                    }],
                    vendors: vec![],
                    note: None,
                },
                UofAllocation {
                    category: UofCategory::Infra,
                    custom_label: None,
                    amount: MonetaryAmount {
                        amount: 200_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    pct: 10.0,
                    hires: vec![],
                    milestones: vec![],
                    vendors: vec![],
                    note: None,
                },
                UofAllocation {
                    category: UofCategory::Legal,
                    custom_label: None,
                    amount: MonetaryAmount {
                        amount: 100_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    pct: 5.0,
                    hires: vec![],
                    milestones: vec![],
                    vendors: vec![],
                    note: None,
                },
                UofAllocation {
                    category: UofCategory::Reserves,
                    custom_label: None,
                    amount: MonetaryAmount {
                        amount: 300_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    pct: 15.0,
                    hires: vec![],
                    milestones: vec![],
                    vendors: vec![],
                    note: None,
                },
            ],
            kpis_to_next_round: vec![KpiTarget {
                metric_ref: PathRef("metrics/definitions/mrr".into()),
                target: 30_000.0,
                achieve_by: IsoDate("2027-09-30".into()),
            }],
            assumptions: vec![UofAssumption {
                name: "New hire start date".into(),
                value: "2026-09-01".into(),
                description: "A new team member joined the project".into(),
            }],
            sensitivity_scenarios: vec![],
            note: None,
        }
    }

    #[test]
    fn uof_roundtrip_and_reconcile() {
        let u = sample_uof();
        assert!(u.amounts_reconcile());
        assert!(u.pct_sums_to_100());
        assert_eq!(u.allocated_total(), 2_000_000.0);
        let json = serde_json::to_string(&u).unwrap();
        let parsed: UseOfFunds = serde_json::from_str(&json).unwrap();
        assert_eq!(u, parsed);
    }

    #[test]
    fn amounts_dont_reconcile_when_off() {
        let mut u = sample_uof();
        u.categories[0].amount.amount = 1_050_000.0; // sums to 1.95M not 2M
        assert!(!u.amounts_reconcile());
    }

    #[test]
    fn pct_dont_sum_when_off() {
        let mut u = sample_uof();
        u.categories[0].pct = 50.0; // sums to 95 not 100
        assert!(!u.pct_sums_to_100());
    }
}
