//! Fixed-asset register with depreciation schedule
//!
//! IAS 16 / IFRS 16 right-of-use / ASC 360 / EStG §7 depreciation
//! handling. Each `FixedAsset` carries acquisition cost + useful life +
//! depreciation method, and a per-period schedule capturing depreciation
//! expense / accumulated depreciation / net book value plus the
//! JournalEntry PathRef that posted that period's depreciation.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Top-level asset category. Drives default useful-life expectations and
/// statutory disclosures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssetCategory {
    Machinery,
    ItHardware,
    SoftwareLicence,
    Furniture,
    Vehicle,
    Building,
    Land,
    /// IFRS 16 / ASC 842 right-of-use asset (operating lease).
    RightOfUse,
    Goodwill,
    Patent,
    Trademark,
    OtherIntangible,
}

/// Depreciation method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DepreciationMethod {
    /// Equal expense per period across the useful life.
    StraightLine,
    /// Faster front-loaded depreciation (DE: geometrisch-degressiv,
    /// suspended 2008-2025 in DE; allowed 2024-2025 transitionally).
    DecliningBalance,
    /// Depreciation tracks units produced / hours used.
    UnitsOfProduction,
    /// US sum-of-years-digits method (rare; preserved for legacy).
    SumOfYearsDigits,
}

/// GWG (Geringwertige Wirtschaftsgüter) treatment per §6 Abs. 2 EStG.
/// DE-specific tax acceleration for low-value assets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum GwgTreatment {
    /// Sofortabschreibung — fully expensed in year of acquisition (≤€800
    /// net 2024+; ≤€1000 net 2018-2023).
    Sofort,
    /// Sammelposten / Pool — collected in a pool and depreciated over 5
    /// years (€250 < net ≤ €1000).
    Pool,
    /// Normal depreciation per AfA table.
    Normal,
}

/// One period's depreciation slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DepreciationPeriod {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["accounting-period"])))]
    pub period: PathRef,
    pub depreciation: MonetaryAmount,
    pub accumulated: MonetaryAmount,
    pub net_book_value: MonetaryAmount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub gl_entry: Option<PathRef>,
}

/// Impairment event under IAS 36 / ASC 360.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ImpairmentEvent {
    pub date: IsoDate,
    pub amount: MonetaryAmount,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["journal"])))]
    pub gl_entry: Option<PathRef>,
}

/// Fixed-asset record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FixedAsset {
    /// PathRef identifier, conventionally
    /// `financials/fixed-assets/<entity>/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// Subject entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Human-readable description.
    pub description: String,
    /// Category.
    pub category: AssetCategory,
    /// Acquisition date.
    pub acquired_at: IsoDate,
    /// Original cost.
    pub acquisition_cost: MonetaryAmount,
    /// Disposal date (rare).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposed_at: Option<IsoDate>,
    /// Disposal proceeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposal_proceeds: Option<MonetaryAmount>,
    /// Useful life in months.
    pub useful_life_months: i32,
    /// Salvage / residual value (defaults to 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salvage_value: Option<MonetaryAmount>,
    /// Depreciation method.
    pub depreciation_method: DepreciationMethod,
    /// GWG treatment for DE assets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gwg_treatment: Option<GwgTreatment>,
    /// Per-period schedule.
    pub schedule: Vec<DepreciationPeriod>,
    /// Impairment events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub impairment_events: Vec<ImpairmentEvent>,
    /// Book-vs-tax basis divergence (deferred tax driver).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_basis_diff: Option<MonetaryAmount>,
    /// CoA account for the asset itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub gl_account_asset: Option<PathRef>,
    /// CoA account for accumulated depreciation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["coa"])))]
    pub gl_account_depreciation: Option<PathRef>,
    /// Free-form note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl FixedAsset {
    /// Whether the asset is currently in service (not yet disposed).
    pub fn is_in_service(&self) -> bool {
        self.disposed_at.is_none()
    }

    /// Total accumulated depreciation across the schedule.
    pub fn total_depreciation(&self) -> f64 {
        self.schedule
            .last()
            .map(|p| p.accumulated.amount)
            .unwrap_or(0.0)
    }

    /// Current net book value (last period's NBV).
    pub fn current_nbv(&self) -> f64 {
        self.schedule
            .last()
            .map(|p| p.net_book_value.amount)
            .unwrap_or(self.acquisition_cost.amount)
    }

    /// Whether accumulated depreciation stays bounded by acquisition_cost
    /// - salvage_value (L4-FA-1 invariant).
    pub fn depreciation_bounded(&self) -> bool {
        let max_depr = self.acquisition_cost.amount
            - self.salvage_value.as_ref().map(|s| s.amount).unwrap_or(0.0);
        self.total_depreciation() <= max_depr + 0.01
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_asset() -> FixedAsset {
        FixedAsset {
            id: PathRef("financials/fixed-assets/sample-entity/macbook-2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            description: "Laptop assigned to the founder".into(),
            category: AssetCategory::ItHardware,
            acquired_at: IsoDate("2026-06-01".into()),
            acquisition_cost: MonetaryAmount {
                amount: 3600.0,
                currency: IsoCurrency("EUR".into()),
            },
            disposed_at: None,
            disposal_proceeds: None,
            useful_life_months: 36,
            salvage_value: Some(MonetaryAmount {
                amount: 0.0,
                currency: IsoCurrency("EUR".into()),
            }),
            depreciation_method: DepreciationMethod::StraightLine,
            gwg_treatment: Some(GwgTreatment::Normal),
            schedule: vec![DepreciationPeriod {
                period: PathRef("financials/periods/sample-entity-2026-06".into()),
                depreciation: MonetaryAmount {
                    amount: 100.0,
                    currency: IsoCurrency("EUR".into()),
                },
                accumulated: MonetaryAmount {
                    amount: 100.0,
                    currency: IsoCurrency("EUR".into()),
                },
                net_book_value: MonetaryAmount {
                    amount: 3500.0,
                    currency: IsoCurrency("EUR".into()),
                },
                gl_entry: None,
            }],
            impairment_events: vec![],
            tax_basis_diff: None,
            gl_account_asset: Some(PathRef(
                "financials/chart-of-accounts/sample-entity-skr04#0670".into(),
            )),
            gl_account_depreciation: Some(PathRef(
                "financials/chart-of-accounts/sample-entity-skr04#4830".into(),
            )),
            note: None,
        }
    }

    #[test]
    fn is_in_service_true_when_not_disposed() {
        let a = sample_asset();
        assert!(a.is_in_service());
    }

    #[test]
    fn is_in_service_false_when_disposed() {
        let mut a = sample_asset();
        a.disposed_at = Some(IsoDate("2029-06-01".into()));
        assert!(!a.is_in_service());
    }

    #[test]
    fn total_depreciation_matches_last_accumulated() {
        let a = sample_asset();
        assert_eq!(a.total_depreciation(), 100.0);
    }

    #[test]
    fn current_nbv_matches_last_period() {
        let a = sample_asset();
        assert_eq!(a.current_nbv(), 3500.0);
    }

    #[test]
    fn current_nbv_falls_back_to_cost_when_no_schedule() {
        let mut a = sample_asset();
        a.schedule.clear();
        assert_eq!(a.current_nbv(), 3600.0);
    }

    #[test]
    fn depreciation_bounded_true_within_cost() {
        let a = sample_asset();
        assert!(a.depreciation_bounded());
    }

    #[test]
    fn depreciation_bounded_false_when_over_cost() {
        let mut a = sample_asset();
        a.schedule[0].accumulated = MonetaryAmount {
            amount: 4000.0,
            currency: IsoCurrency("EUR".into()),
        };
        assert!(!a.depreciation_bounded());
    }
}
