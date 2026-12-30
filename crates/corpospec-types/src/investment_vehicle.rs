//! Investment vehicle — fund / SPV / holding-company
//! structures.
//!
//! Captures the economic + governance terms of a PE / VC / family-
//! office vehicle. Models the GP / LP split, capital commitment +
//! draw-down cycle, management-fee schedule, carry waterfall, and
//! reporting cadence. Aligned with **ILPA Principles 3.0** (2019)
//! and **ILPA Reporting Template** (capital activity, fees, carried
//! interest). For a group with a Holding-UG above one or more
//! operating companies, this pillar records the holding
//! relationship and any future external vehicle (e.g. Investment-KG).

use serde::{Deserialize, Serialize};

use crate::common::*;
use crate::vehicle_kind::VehicleKind;

/// Capital-call status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VehicleStatus {
    /// Pre-launch (forming, raising).
    Forming,
    /// First close passed; raising additional.
    PartiallyClosed,
    /// Final close; investment period running.
    Investing,
    /// Investment period ended; harvesting (portfolio management +
    /// exits).
    Harvesting,
    /// In wind-down.
    WindingDown,
    /// Fully wound up / dissolved.
    Closed,
}

/// Management-fee assessment basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ManagementFeeBasis {
    /// Pct of committed capital.
    CommittedCapital,
    /// Pct of called (drawn) capital.
    CalledCapital,
    /// Pct of NAV.
    Nav,
    /// Step-down (e.g. on committed during investment period, on
    /// invested-cost after).
    StepDown,
    /// Custom (free-form basis_text).
    Custom,
}

/// Carry waterfall model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum WaterfallModel {
    /// European / whole-fund (carry only after entire-fund hurdle).
    EuropeanWholeFund,
    /// American / deal-by-deal (carry per realised deal).
    AmericanDealByDeal,
    /// Modified / hybrid.
    Hybrid,
    /// No carry (e.g. family-office holding).
    None,
}

/// One LP commitment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LpCommitment {
    /// PathRef to LP entity (could be a person, family office,
    /// pension fund).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub lp: PathRef,
    pub committed_amount: f64,
    pub called_amount: f64,
    pub distributed_amount: f64,
    /// LP's share of total commitments (informational; derived).
    pub commitment_pct: f64,
    /// Side-letter terms summary (free-form; signed artefacts
    /// elsewhere).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_letter_summary: Option<String>,
}

/// Portfolio-company entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PortfolioCompany {
    /// PathRef to the portfolio entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub invested_amount: f64,
    pub current_fair_value: f64,
    /// Multiple of invested capital (MOIC).
    pub moic: f64,
    /// Internal Rate of Return %.
    pub irr_pct: f64,
    /// Whether the position has been realised.
    pub realised: bool,
}

/// Investment-vehicle record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct InvestmentVehicle {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    pub kind: VehicleKind,
    pub status: VehicleStatus,
    pub jurisdiction: IsoCountry,
    pub currency: IsoCurrency,
    /// PathRef to the entity acting as General Partner / manager.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub gp_entity: Option<PathRef>,
    /// LP commitments.
    pub lp_commitments: Vec<LpCommitment>,
    pub vintage_year: i32,
    /// Total committed capital (sum of commitments).
    pub committed_capital: f64,
    /// Total called capital (drawn down so far).
    pub called_capital: f64,
    /// Total distributed capital (returned to LPs).
    pub distributed_capital: f64,
    /// Current NAV (net asset value).
    pub nav: f64,
    /// Carry rate (e.g. 20.0 = 20%).
    pub carry_rate_pct: f64,
    /// Preferred return / hurdle (e.g. 8.0).
    pub hurdle_rate_pct: f64,
    /// Whether GP catch-up applies after hurdle.
    pub gp_catch_up: bool,
    /// GP catch-up rate (e.g. 100% catch-up to 80/20 split).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catch_up_rate_pct: Option<f64>,
    pub waterfall: WaterfallModel,
    /// Management-fee pct (annual).
    pub management_fee_pct: f64,
    pub management_fee_basis: ManagementFeeBasis,
    /// Free-form fee narrative for Custom basis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub management_fee_basis_text: Option<String>,
    /// Investment-period length (years).
    pub investment_period_years: i32,
    /// Total fund term (years).
    pub fund_term_years: i32,
    /// Number of one-year extensions available.
    pub extensions_available: i32,
    pub portfolio: Vec<PortfolioCompany>,
    /// Whether the LPA aligns with ILPA Principles 3.0.
    pub ilpa_aligned: bool,
    pub launched_on: IsoDate,
    /// Final close date (None if still open).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_close: Option<IsoDate>,
    /// Investment-period end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub investment_period_end: Option<IsoDate>,
    /// Fund expiry (term end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fund_expiry: Option<IsoDate>,
    pub confidentiality: Confidentiality,
}

impl InvestmentVehicle {
    /// DPI — Distribution to Paid-In (returned / called).
    pub fn dpi(&self) -> f64 {
        if self.called_capital == 0.0 {
            0.0
        } else {
            self.distributed_capital / self.called_capital
        }
    }

    /// TVPI — Total Value to Paid-In ((distributed + NAV) / called).
    pub fn tvpi(&self) -> f64 {
        if self.called_capital == 0.0 {
            0.0
        } else {
            (self.distributed_capital + self.nav) / self.called_capital
        }
    }

    /// Whether commitments reconcile against `committed_capital`.
    pub fn commitments_reconcile(&self) -> bool {
        let sum: f64 = self.lp_commitments.iter().map(|c| c.committed_amount).sum();
        (sum - self.committed_capital).abs() < 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vehicle() -> InvestmentVehicle {
        InvestmentVehicle {
            id: PathRef("entity/vehicles/seed-fund-2026".into()),
            name: "Example Seed Fund I".into(),
            kind: VehicleKind::FundLp,
            status: VehicleStatus::Investing,
            jurisdiction: IsoCountry("DE".into()),
            currency: IsoCurrency("EUR".into()),
            gp_entity: Some(PathRef("entity/sample-entity".into())),
            lp_commitments: vec![
                LpCommitment {
                    lp: PathRef("people/team/member".into()),
                    committed_amount: 2_000_000.0,
                    called_amount: 800_000.0,
                    distributed_amount: 0.0,
                    commitment_pct: 40.0,
                    side_letter_summary: None,
                },
                LpCommitment {
                    lp: PathRef("entity/family-office-x".into()),
                    committed_amount: 3_000_000.0,
                    called_amount: 1_200_000.0,
                    distributed_amount: 0.0,
                    commitment_pct: 60.0,
                    side_letter_summary: Some("MFN + co-invest rights".into()),
                },
            ],
            vintage_year: 2026,
            committed_capital: 5_000_000.0,
            called_capital: 2_000_000.0,
            distributed_capital: 0.0,
            nav: 2_500_000.0,
            carry_rate_pct: 20.0,
            hurdle_rate_pct: 8.0,
            gp_catch_up: true,
            catch_up_rate_pct: Some(100.0),
            waterfall: WaterfallModel::EuropeanWholeFund,
            management_fee_pct: 2.0,
            management_fee_basis: ManagementFeeBasis::CommittedCapital,
            management_fee_basis_text: None,
            investment_period_years: 5,
            fund_term_years: 10,
            extensions_available: 2,
            portfolio: vec![PortfolioCompany {
                entity: PathRef("entity/sample-entity".into()),
                invested_amount: 2_000_000.0,
                current_fair_value: 2_500_000.0,
                moic: 1.25,
                irr_pct: 18.0,
                realised: false,
            }],
            ilpa_aligned: true,
            launched_on: IsoDate("2026-03-01".into()),
            final_close: Some(IsoDate("2026-09-01".into())),
            investment_period_end: Some(IsoDate("2031-09-01".into())),
            fund_expiry: Some(IsoDate("2036-09-01".into())),
            confidentiality: Confidentiality::Restricted,
        }
    }

    #[test]
    fn dpi_pre_distribution() {
        let v = sample_vehicle();
        assert!((v.dpi() - 0.0).abs() < 1e-9);
    }

    #[test]
    fn tvpi_after_investment() {
        let v = sample_vehicle();
        // (0 + 2_500_000) / 2_000_000 = 1.25
        assert!((v.tvpi() - 1.25).abs() < 1e-9);
    }

    #[test]
    fn commitments_reconcile_true() {
        let v = sample_vehicle();
        assert!(v.commitments_reconcile());
    }

    #[test]
    fn commitments_break_when_tampered() {
        let mut v = sample_vehicle();
        v.lp_commitments[0].committed_amount = 1_999_999.0;
        assert!(!v.commitments_reconcile());
    }
}
