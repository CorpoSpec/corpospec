//! Cash forecast — 13-week rolling per AFP standard
//!
//! Projected cash positions with explicit drivers, scenarios, and
//! per-period inflow/outflow categorisation. The 13-week rolling
//! forecast is the treasury-canonical artifact for runway management
//! and covenant testing.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Forecast horizon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ForecastHorizon {
    /// AFP-standard 13-week rolling treasury forecast.
    ThirteenWeek,
    Monthly,
    Quarterly,
    Annual,
}

/// Granularity of period cells within the forecast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Granularity {
    Daily,
    Weekly,
    Monthly,
}

/// Category of a forecast cash inflow or outflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CashFlowCategory {
    // Inflows
    CustomerCollections,
    InvestorProceeds,
    DebtDrawdown,
    GrantReceipt,
    InterestIncome,
    AssetSale,
    // Outflows
    Payroll,
    VendorPayment,
    SaasSubscription,
    Rent,
    ProfessionalServicesFees,
    TaxPayment,
    LoanRepayment,
    FxRevaluation,
    IntercompanyTransfer,
    DividendPaid,
    ShareRepurchase,
    InsurancePremium,
    Marketing,
    Travel,
    /// Free-text fall-through. Adopters can add a custom string for
    /// niche categories.
    Custom,
}

/// Driver / assumption confidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Already invoiced / committed / contracted.
    High,
    /// Likely; based on pipeline / signed LOI.
    Medium,
    /// Speculative.
    Low,
}

/// One forecasted cash-flow line within a period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CashFlowLine {
    pub category: CashFlowCategory,
    /// Custom category label when `category: Custom`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_label: Option<String>,
    pub amount: f64,
    pub confidence: Confidence,
    /// PathRef into the driver record (assumption, invoice, contract,
    /// payroll run).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["invoice-issued", "invoice-received", "contract", "payslip"])))]
    pub driver_ref: Option<PathRef>,
}

/// One period cell within the forecast horizon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ForecastPeriod {
    pub date: IsoDate,
    pub opening_cash: f64,
    pub inflows: Vec<CashFlowLine>,
    pub outflows: Vec<CashFlowLine>,
    pub closing_cash: f64,
    /// Cash earmarked / restricted in this period (escrow / tax-reserve
    /// flow-through).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restricted_carve_outs: Option<f64>,
}

impl ForecastPeriod {
    /// Total inflows.
    pub fn total_inflows(&self) -> f64 {
        self.inflows.iter().map(|l| l.amount).sum()
    }

    /// Total outflows.
    pub fn total_outflows(&self) -> f64 {
        self.outflows.iter().map(|l| l.amount).sum()
    }

    /// Whether `opening + inflows - outflows == closing` within 0.01
    /// tolerance.
    pub fn closes_correctly(&self) -> bool {
        let derived = self.opening_cash + self.total_inflows() - self.total_outflows();
        (derived - self.closing_cash).abs() < 0.01
    }
}

/// Confidence band on the forecast envelope (e.g. 80% confidence).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConfidenceBand {
    pub low_pct: f64,
    pub high_pct: f64,
}

/// Forecast scenario (base / downside / upside / custom).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ForecastScenario {
    pub name: String,
    pub probability: f64,
    pub drivers: Vec<String>,
}

/// One named driver / assumption underlying the forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ForecastAssumption {
    pub name: String,
    pub description: String,
    pub value: String,
    /// PathRef into the source supporting the assumption (signed
    /// contract, hiring plan, OKR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["contract", "job-requisition", "okr"])))]
    pub source_ref: Option<PathRef>,
}

/// Projected cash flows by period for one entity, with the assumptions used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CashForecast {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub horizon: ForecastHorizon,
    pub as_of: IsoDate,
    pub currency: IsoCurrency,
    pub granularity: Granularity,
    pub periods: Vec<ForecastPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_interval: Option<ConfidenceBand>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<ForecastScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runway_months: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_cash_breach_date: Option<IsoDate>,
    pub assumptions: Vec<ForecastAssumption>,
    /// PathRef into the CashPosition that anchored the forecast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["cash-position"])))]
    pub source_position_ref: Option<PathRef>,
    /// PathRef into the successor forecast (forecasts are versioned).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["cash-forecast"])))]
    pub superseded_by: Option<PathRef>,
    pub content_hash: String,
}

impl CashForecast {
    /// Whether each period's closing matches opening+inflows-outflows AND
    /// each subsequent period's opening equals the previous closing.
    pub fn periods_chain(&self) -> bool {
        if !self.periods.iter().all(ForecastPeriod::closes_correctly) {
            return false;
        }
        self.periods
            .windows(2)
            .all(|w| (w[1].opening_cash - w[0].closing_cash).abs() < 0.01)
    }

    /// Date of the first period whose closing cash dips below `floor`,
    /// if any.
    pub fn first_breach(&self, floor: f64) -> Option<&IsoDate> {
        self.periods
            .iter()
            .find(|p| p.closing_cash < floor)
            .map(|p| &p.date)
    }

    /// Count of periods.
    pub fn period_count(&self) -> usize {
        self.periods.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_forecast() -> CashForecast {
        CashForecast {
            id: PathRef("financials/forecasts/cash/sample-entity-2026-06-01".into()),
            entity: PathRef("entity/sample-entity".into()),
            horizon: ForecastHorizon::ThirteenWeek,
            as_of: IsoDate("2026-06-01".into()),
            currency: IsoCurrency("EUR".into()),
            granularity: Granularity::Weekly,
            periods: vec![
                ForecastPeriod {
                    date: IsoDate("2026-06-07".into()),
                    opening_cash: 75_000.0,
                    inflows: vec![CashFlowLine {
                        category: CashFlowCategory::CustomerCollections,
                        custom_label: None,
                        amount: 0.0,
                        confidence: Confidence::High,
                        driver_ref: None,
                    }],
                    outflows: vec![
                        CashFlowLine {
                            category: CashFlowCategory::Payroll,
                            custom_label: None,
                            amount: 12_000.0,
                            confidence: Confidence::High,
                            driver_ref: None,
                        },
                        CashFlowLine {
                            category: CashFlowCategory::SaasSubscription,
                            custom_label: None,
                            amount: 800.0,
                            confidence: Confidence::High,
                            driver_ref: None,
                        },
                    ],
                    closing_cash: 62_200.0,
                    restricted_carve_outs: None,
                },
                ForecastPeriod {
                    date: IsoDate("2026-06-14".into()),
                    opening_cash: 62_200.0,
                    inflows: vec![],
                    outflows: vec![CashFlowLine {
                        category: CashFlowCategory::VendorPayment,
                        custom_label: None,
                        amount: 2_500.0,
                        confidence: Confidence::Medium,
                        driver_ref: None,
                    }],
                    closing_cash: 59_700.0,
                    restricted_carve_outs: None,
                },
            ],
            confidence_interval: Some(ConfidenceBand {
                low_pct: 70.0,
                high_pct: 90.0,
            }),
            scenarios: vec![],
            runway_months: Some(5.3),
            minimum_cash_breach_date: Some(IsoDate("2026-11-15".into())),
            assumptions: vec![ForecastAssumption {
                name: "Headcount".into(),
                description: "Founder-only through Sep 2026".into(),
                value: "1 FTE".into(),
                source_ref: None,
            }],
            source_position_ref: Some(PathRef(
                "financials/cash-positions/sample-entity-2026-05-31".into(),
            )),
            superseded_by: None,
            content_hash: "sha256:abcd".into(),
        }
    }

    #[test]
    fn period_closes_correctly() {
        let p = ForecastPeriod {
            date: IsoDate("2026-06-07".into()),
            opening_cash: 100.0,
            inflows: vec![CashFlowLine {
                category: CashFlowCategory::CustomerCollections,
                custom_label: None,
                amount: 50.0,
                confidence: Confidence::High,
                driver_ref: None,
            }],
            outflows: vec![CashFlowLine {
                category: CashFlowCategory::Payroll,
                custom_label: None,
                amount: 30.0,
                confidence: Confidence::High,
                driver_ref: None,
            }],
            closing_cash: 120.0,
            restricted_carve_outs: None,
        };
        assert!(p.closes_correctly());
        assert_eq!(p.total_inflows(), 50.0);
        assert_eq!(p.total_outflows(), 30.0);
    }

    #[test]
    fn forecast_periods_chain() {
        let f = sample_forecast();
        assert!(f.periods_chain());
    }

    #[test]
    fn forecast_periods_chain_false_when_opening_diverges() {
        let mut f = sample_forecast();
        f.periods[1].opening_cash = 50_000.0; // doesn't match prior closing
        assert!(!f.periods_chain());
    }

    #[test]
    fn first_breach_finds_threshold() {
        let f = sample_forecast();
        // No period dips below 50k.
        assert!(f.first_breach(50_000.0).is_none());
        // Both periods are below 70k.
        assert_eq!(
            f.first_breach(70_000.0).map(|d| d.0.as_str()),
            Some("2026-06-07")
        );
    }
}
