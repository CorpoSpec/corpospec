//! Cap-table snapshot + liquidation waterfall
//!
//! CapTableSnapshot is a derived point-in-time view typically generated
//! by `corpospec-report cap-table-snapshot` and persisted at each round
//! close. LiquidationWaterfall is computed per exit scenario; both are
//! audit-grade outputs of the underlying EquityTransaction log.

use serde::{Deserialize, Serialize};

use crate::common::*;

// ---------------------------------------------------------------------------
// CapTableSnapshot
// ---------------------------------------------------------------------------

/// Snapshot of one stock class at the snapshot date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ClassSnapshot {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    pub authorized: i64,
    pub issued_basic: i64,
    pub issued_fd: f64,
    pub percent_basic: f64,
    pub percent_fd: f64,
}

/// Outstanding convertible (SAFE / Note / Wandeldarlehen) at the
/// snapshot date with projected conversion mechanics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConvertibleSnapshot {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["convertible-instrument-doc"])))]
    pub instrument: PathRef,
    pub principal_outstanding: MonetaryAmount,
    pub accrued_interest: MonetaryAmount,
    /// Number of shares projected to be issued on conversion at a
    /// reference next-round valuation. Decimal allowed for fractional
    /// share calculations.
    pub projected_shares_on_conversion: f64,
}

/// Per-stakeholder position at the snapshot date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderPosition {
    /// The holder of this position. May be a `stakeholder` (founder, employee,
    /// investor) or a corporate `shareholder` record (e.g. a parent holding
    /// company that owns the shares directly).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub stakeholder: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    pub shares_basic: i64,
    pub shares_fd: f64,
    pub pct_basic: f64,
    pub pct_fd: f64,
}

/// Share classes and stakeholder positions for one entity on a given date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CapTableSnapshot {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub as_of: IsoDate,
    pub classes: Vec<ClassSnapshot>,
    pub total_basic: i64,
    pub total_fd: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub convertibles_outstanding: Vec<ConvertibleSnapshot>,
    pub option_pool_unallocated_pct: f64,
    pub option_pool_unallocated_shares: i64,
    pub stakeholder_positions: Vec<StakeholderPosition>,
    /// EquityTransaction PathRef whose posting triggered the snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["equity-transaction"])))]
    pub triggering_event: Option<PathRef>,
    pub content_hash: String,
    pub generated_at: IsoDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl CapTableSnapshot {
    /// Whether class totals sum to total_basic and total_fd within
    /// rounding tolerance.
    pub fn totals_reconcile(&self) -> bool {
        let basic_sum: i128 = self
            .classes
            .iter()
            .map(|c| i128::from(c.issued_basic))
            .sum();
        let fd_sum: f64 = self.classes.iter().map(|c| c.issued_fd).sum();
        basic_sum == i128::from(self.total_basic) && (fd_sum - self.total_fd).abs() < 0.01
    }

    /// Whether percent_basic across classes sums to 100% within
    /// tolerance.
    pub fn percent_basic_sums_to_100(&self) -> bool {
        let sum: f64 = self.classes.iter().map(|c| c.percent_basic).sum();
        (sum - 100.0).abs() < 0.05
    }
}

// ---------------------------------------------------------------------------
// LiquidationWaterfall
// ---------------------------------------------------------------------------

/// One seniority layer in the waterfall stack. Layers process in order
/// (lower `seniority` number = senior priority).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SeniorityLayer {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    pub preference_multiple: f64,
    pub participating: bool,
    /// Cap multiple on participation (when participating + capped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_multiple: Option<f64>,
    /// Seniority rank — 1 = most senior.
    pub seniority: i32,
}

/// Whether a stakeholder elects to convert preferred to common (foregoing
/// preference) when conversion would yield more than the preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConversionElection {
    /// Stakeholder takes the preference (no conversion).
    Preference,
    /// Stakeholder converts to common.
    Converted,
    /// Stakeholder is participating-preferred (no election needed; gets
    /// preference AND share of remainder).
    Participating,
    /// Common-shareholder line; no election applicable.
    NotApplicable,
}

/// Per-stakeholder payout in the scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StakeholderPayout {
    /// The holder receiving this payout. May be a `stakeholder` or a corporate
    /// `shareholder` record (a parent holding company holding the shares).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stakeholder", "shareholder"])))]
    pub stakeholder: PathRef,
    pub payout: MonetaryAmount,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub source_class: PathRef,
    pub conversion_election: ConversionElection,
}

/// Exit price at which a preferred class is indifferent between
/// preference and conversion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BreakevenPoint {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["stock-class"])))]
    pub stock_class: PathRef,
    pub exit_price: MonetaryAmount,
    /// Brief rationale (e.g. "1x preference of €6M ÷ 25% as-converted").
    pub rationale: String,
}

/// Computed liquidation waterfall for a single exit scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LiquidationWaterfall {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub as_of: IsoDate,
    /// PathRef into the CapTableSnapshot underlying the calculation.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["cap-table"])))]
    pub cap_table_snapshot_ref: PathRef,
    /// Total exit proceeds available for distribution.
    pub exit_proceeds: MonetaryAmount,
    /// Scenario name (e.g. "$50M acquisition (low)", "$500M IPO").
    pub scenario_name: String,
    pub seniority_stack: Vec<SeniorityLayer>,
    pub per_stakeholder_payouts: Vec<StakeholderPayout>,
    pub breakeven_per_class: Vec<BreakevenPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl LiquidationWaterfall {
    /// Sum of stakeholder payouts. Should equal `exit_proceeds` within
    /// rounding tolerance for a well-formed waterfall.
    pub fn total_payouts(&self) -> f64 {
        self.per_stakeholder_payouts
            .iter()
            .map(|p| p.payout.amount)
            .sum()
    }

    /// Whether the per-stakeholder payouts sum to the exit proceeds
    /// within 0.01 tolerance.
    pub fn reconciles_to_exit(&self) -> bool {
        (self.total_payouts() - self.exit_proceeds.amount).abs() < 0.01
    }

    /// Whether the seniority stack is well-ordered (no duplicate
    /// seniority numbers; monotonically increasing).
    pub fn seniority_well_ordered(&self) -> bool {
        let mut ranks: Vec<i32> = self.seniority_stack.iter().map(|s| s.seniority).collect();
        ranks.sort();
        ranks.windows(2).all(|w| w[0] < w[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> CapTableSnapshot {
        CapTableSnapshot {
            id: PathRef("entity/equity/snapshots/sample-entity-2026-05-25".into()),
            entity: PathRef("entity/sample-entity".into()),
            as_of: IsoDate("2026-05-25".into()),
            classes: vec![ClassSnapshot {
                stock_class: PathRef(
                    "entity/equity/stock-classes/sample-entity-stammkapital".into(),
                ),
                authorized: 25_000,
                issued_basic: 25_000,
                issued_fd: 25_000.0,
                percent_basic: 100.0,
                percent_fd: 100.0,
            }],
            total_basic: 25_000,
            total_fd: 25_000.0,
            convertibles_outstanding: vec![],
            option_pool_unallocated_pct: 0.0,
            option_pool_unallocated_shares: 0,
            stakeholder_positions: vec![StakeholderPosition {
                stakeholder: PathRef("entity/equity/stakeholders/sample-entity".into()),
                stock_class: PathRef(
                    "entity/equity/stock-classes/sample-entity-stammkapital".into(),
                ),
                shares_basic: 25_000,
                shares_fd: 25_000.0,
                pct_basic: 100.0,
                pct_fd: 100.0,
            }],
            triggering_event: Some(PathRef(
                "entity/equity/transactions/sample-entity-001".into(),
            )),
            content_hash: "sha256:beef".into(),
            generated_at: IsoDate("2026-05-25".into()),
            note: None,
        }
    }

    #[test]
    fn snapshot_roundtrip_and_reconciles() {
        let s = sample_snapshot();
        let json = serde_json::to_string(&s).unwrap();
        let parsed: CapTableSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(s, parsed);
        assert!(s.totals_reconcile());
        assert!(s.percent_basic_sums_to_100());
    }

    #[test]
    fn inconsistent_class_totals_cannot_overflow() {
        let mut s = sample_snapshot();
        let mut extra = s.classes[0].clone();
        extra.issued_basic = i64::MAX;
        s.classes.push(extra);
        assert!(!s.totals_reconcile());
    }

    #[test]
    fn snapshot_reconcile_false_when_totals_dont_match() {
        let mut s = sample_snapshot();
        s.total_basic = 30_000; // doesn't match class sums
        assert!(!s.totals_reconcile());
    }

    #[test]
    fn waterfall_reconciles_to_exit() {
        let w = LiquidationWaterfall {
            id: PathRef("entity/equity/waterfalls/series-a-acquisition-50m".into()),
            entity: PathRef("entity/sample-entity".into()),
            as_of: IsoDate("2028-06-01".into()),
            cap_table_snapshot_ref: PathRef(
                "entity/equity/snapshots/sample-entity-2028-06-01".into(),
            ),
            exit_proceeds: MonetaryAmount {
                amount: 50_000_000.0,
                currency: IsoCurrency("EUR".into()),
            },
            scenario_name: "$50M acquisition (low)".into(),
            seniority_stack: vec![
                SeniorityLayer {
                    stock_class: PathRef("entity/equity/stock-classes/series-a-preferred".into()),
                    preference_multiple: 1.0,
                    participating: false,
                    cap_multiple: None,
                    seniority: 1,
                },
                SeniorityLayer {
                    stock_class: PathRef("entity/equity/stock-classes/common".into()),
                    preference_multiple: 0.0,
                    participating: false,
                    cap_multiple: None,
                    seniority: 2,
                },
            ],
            per_stakeholder_payouts: vec![
                StakeholderPayout {
                    stakeholder: PathRef("entity/equity/stakeholders/series-a-lead".into()),
                    payout: MonetaryAmount {
                        amount: 12_500_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    source_class: PathRef("entity/equity/stock-classes/series-a-preferred".into()),
                    conversion_election: ConversionElection::Converted,
                },
                StakeholderPayout {
                    stakeholder: PathRef("entity/equity/stakeholders/sample-entity".into()),
                    payout: MonetaryAmount {
                        amount: 37_500_000.0,
                        currency: IsoCurrency("EUR".into()),
                    },
                    source_class: PathRef("entity/equity/stock-classes/common".into()),
                    conversion_election: ConversionElection::NotApplicable,
                },
            ],
            breakeven_per_class: vec![BreakevenPoint {
                stock_class: PathRef("entity/equity/stock-classes/series-a-preferred".into()),
                exit_price: MonetaryAmount {
                    amount: 24_000_000.0,
                    currency: IsoCurrency("EUR".into()),
                },
                rationale: "1x preference of €6M ÷ 25% as-converted".into(),
            }],
            note: None,
        };
        assert!(w.reconciles_to_exit());
        assert!(w.seniority_well_ordered());
        assert_eq!(w.total_payouts(), 50_000_000.0);
        let json = serde_json::to_string(&w).unwrap();
        let parsed: LiquidationWaterfall = serde_json::from_str(&json).unwrap();
        assert_eq!(w, parsed);
    }

    #[test]
    fn waterfall_reconcile_false_when_payouts_short() {
        let w = LiquidationWaterfall {
            id: PathRef("entity/equity/waterfalls/short".into()),
            entity: PathRef("entity/x".into()),
            as_of: IsoDate("2028-06-01".into()),
            cap_table_snapshot_ref: PathRef("entity/equity/snapshots/x".into()),
            exit_proceeds: MonetaryAmount {
                amount: 100.0,
                currency: IsoCurrency("EUR".into()),
            },
            scenario_name: "test".into(),
            seniority_stack: vec![],
            per_stakeholder_payouts: vec![StakeholderPayout {
                stakeholder: PathRef("entity/equity/stakeholders/x".into()),
                payout: MonetaryAmount {
                    amount: 50.0,
                    currency: IsoCurrency("EUR".into()),
                },
                source_class: PathRef("entity/equity/stock-classes/common".into()),
                conversion_election: ConversionElection::NotApplicable,
            }],
            breakeven_per_class: vec![],
            note: None,
        };
        assert!(!w.reconciles_to_exit());
    }

    #[test]
    fn seniority_well_ordered_detects_duplicates() {
        let w = LiquidationWaterfall {
            id: PathRef("entity/equity/waterfalls/dup".into()),
            entity: PathRef("entity/x".into()),
            as_of: IsoDate("2028-06-01".into()),
            cap_table_snapshot_ref: PathRef("entity/equity/snapshots/x".into()),
            exit_proceeds: MonetaryAmount {
                amount: 0.0,
                currency: IsoCurrency("EUR".into()),
            },
            scenario_name: "test".into(),
            seniority_stack: vec![
                SeniorityLayer {
                    stock_class: PathRef("entity/equity/stock-classes/a".into()),
                    preference_multiple: 1.0,
                    participating: false,
                    cap_multiple: None,
                    seniority: 1,
                },
                SeniorityLayer {
                    stock_class: PathRef("entity/equity/stock-classes/b".into()),
                    preference_multiple: 1.0,
                    participating: false,
                    cap_multiple: None,
                    seniority: 1, // duplicate
                },
            ],
            per_stakeholder_payouts: vec![],
            breakeven_per_class: vec![],
            note: None,
        };
        assert!(!w.seniority_well_ordered());
    }
}
