//! GHG emissions inventory
//!
//! Encodes the GHG Protocol Corporate Accounting and Reporting
//! Standard (2004; revised 2015). Scope 1 (direct), Scope 2
//! (purchased energy — required dual reporting under location-based
//! AND market-based methods per the GHGP Scope 2 Guidance), and
//! Scope 3 (value-chain — 15 categories from the GHGP Scope 3
//! Standard). Maps to ISSB IFRS S2 §29 (cross-industry disclosure of
//! Scope 1, 2, 3 + Scope 3 by category) and ESRS E1 §51 (GHG
//! disclosure). Required from FY2024 for CSRD Wave 1, FY2025 Wave 2,
//! FY2026 Wave 3.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Emission scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EmissionScope {
    /// Scope 1 — direct GHG from owned/controlled sources.
    Scope1,
    /// Scope 2 — purchased electricity, steam, heat, cooling.
    Scope2,
    /// Scope 3 — all other indirect emissions in the value chain.
    Scope3,
}

/// Scope 2 reporting method (dual-reporting mandate per GHGP Scope 2
/// Guidance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Scope2Method {
    /// Grid-average emission factor.
    LocationBased,
    /// Contract-based (PPAs, RECs, GoOs).
    MarketBased,
}

/// Scope 3 category (GHGP — 15 categories).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Scope3Category {
    /// Cat. 1 — purchased goods and services.
    PurchasedGoodsServices,
    /// Cat. 2 — capital goods.
    CapitalGoods,
    /// Cat. 3 — fuel- and energy-related activities not in S1/S2.
    FuelEnergyActivities,
    /// Cat. 4 — upstream transportation and distribution.
    UpstreamTransport,
    /// Cat. 5 — waste generated in operations.
    WasteOperations,
    /// Cat. 6 — business travel.
    BusinessTravel,
    /// Cat. 7 — employee commuting.
    EmployeeCommuting,
    /// Cat. 8 — upstream leased assets.
    UpstreamLeasedAssets,
    /// Cat. 9 — downstream transportation and distribution.
    DownstreamTransport,
    /// Cat. 10 — processing of sold products.
    ProcessingSoldProducts,
    /// Cat. 11 — use of sold products.
    UseSoldProducts,
    /// Cat. 12 — end-of-life treatment of sold products.
    EndOfLife,
    /// Cat. 13 — downstream leased assets.
    DownstreamLeasedAssets,
    /// Cat. 14 — franchises.
    Franchises,
    /// Cat. 15 — investments.
    Investments,
}

/// Organisational boundary (GHGP §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum OrganisationalBoundary {
    /// Equity-share approach.
    EquityShare,
    /// Operational-control approach (most common).
    OperationalControl,
    /// Financial-control approach.
    FinancialControl,
}

/// Assurance level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AssuranceLevel {
    /// No external assurance.
    None,
    /// Limited assurance (ISAE 3000 / 3410).
    Limited,
    /// Reasonable assurance (ISAE 3000 / 3410).
    Reasonable,
}

/// One emission line item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmissionLine {
    pub scope: EmissionScope,
    /// For Scope 2: which method (None for Scope 1/3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope2_method: Option<Scope2Method>,
    /// For Scope 3: which category (None for Scope 1/2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope3_category: Option<Scope3Category>,
    /// Activity description.
    pub activity: String,
    /// Activity data quantity (e.g. 12_000.0 kWh, 350.0 km).
    pub activity_quantity: f64,
    /// Activity unit (e.g. "kWh", "km", "EUR-spend").
    pub activity_unit: String,
    /// Emission factor (kg CO2e per activity unit).
    pub emission_factor_kg_co2e: f64,
    /// Resulting emissions in tonnes CO2-equivalent.
    pub tco2e: f64,
    /// Emission-factor source (e.g. "DEFRA 2025", "EPA eGRID 2024",
    /// "supplier-specific PPA").
    pub factor_source: String,
}

/// Annual GHG emissions inventory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct EmissionsInventory {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub reporting_period_start: IsoDate,
    pub reporting_period_end: IsoDate,
    pub organisational_boundary: OrganisationalBoundary,
    pub lines: Vec<EmissionLine>,
    pub assurance_level: AssuranceLevel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assurance_provider: Option<String>,
    /// Methodology notes (e.g. "GHGP Corporate Standard + Scope 3
    /// Standard; emissions factors per DEFRA 2025").
    pub methodology: String,
    /// Base year (for trajectory tracking).
    pub base_year: i32,
    /// PathRef to the published inventory report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub published_report: Option<PathRef>,
    pub created_at: IsoDate,
}

impl EmissionsInventory {
    /// Total tCO2e in one scope. For Scope 2 use location-based reporting
    /// when available and otherwise market-based reporting. The two describe
    /// alternative estimates of the same purchases and must never be added.
    /// Call `scope2_total` when a particular basis is required.
    pub fn total_tco2e_scope(&self, scope: EmissionScope) -> f64 {
        if scope == EmissionScope::Scope2 {
            return self
                .scope2_total(Scope2Method::LocationBased)
                .or_else(|| self.scope2_total(Scope2Method::MarketBased))
                .unwrap_or(0.0);
        }
        self.lines
            .iter()
            .filter(|l| l.scope == scope)
            .map(|l| l.tco2e)
            .sum()
    }

    /// Missing method data is distinct from a reported zero.
    pub fn scope2_total(&self, method: Scope2Method) -> Option<f64> {
        self.lines
            .iter()
            .filter(|l| l.scope == EmissionScope::Scope2 && l.scope2_method == Some(method))
            .map(|l| l.tco2e)
            .reduce(|a, b| a + b)
    }

    /// Whether dual Scope 2 reporting (location AND market) is
    /// present.
    pub fn has_dual_scope2_reporting(&self) -> bool {
        let location = self.lines.iter().any(|l| {
            l.scope == EmissionScope::Scope2 && l.scope2_method == Some(Scope2Method::LocationBased)
        });
        let market = self.lines.iter().any(|l| {
            l.scope == EmissionScope::Scope2 && l.scope2_method == Some(Scope2Method::MarketBased)
        });
        location && market
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_inventory() -> EmissionsInventory {
        EmissionsInventory {
            id: PathRef("sustainability/emissions/2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            reporting_period_start: IsoDate("2026-01-01".into()),
            reporting_period_end: IsoDate("2026-12-31".into()),
            organisational_boundary: OrganisationalBoundary::OperationalControl,
            lines: vec![
                EmissionLine {
                    scope: EmissionScope::Scope1,
                    scope2_method: None,
                    scope3_category: None,
                    activity: "Company-car diesel".into(),
                    activity_quantity: 1_200.0,
                    activity_unit: "litres".into(),
                    emission_factor_kg_co2e: 2.51,
                    tco2e: 3.012,
                    factor_source: "DEFRA 2025".into(),
                },
                EmissionLine {
                    scope: EmissionScope::Scope2,
                    scope2_method: Some(Scope2Method::LocationBased),
                    scope3_category: None,
                    activity: "Office electricity (location)".into(),
                    activity_quantity: 8_000.0,
                    activity_unit: "kWh".into(),
                    emission_factor_kg_co2e: 0.38,
                    tco2e: 3.04,
                    factor_source: "EEA 2024 DE grid".into(),
                },
                EmissionLine {
                    scope: EmissionScope::Scope2,
                    scope2_method: Some(Scope2Method::MarketBased),
                    scope3_category: None,
                    activity: "Office electricity (market — 100% green PPA)".into(),
                    activity_quantity: 8_000.0,
                    activity_unit: "kWh".into(),
                    emission_factor_kg_co2e: 0.0,
                    tco2e: 0.0,
                    factor_source: "Supplier GoO".into(),
                },
                EmissionLine {
                    scope: EmissionScope::Scope3,
                    scope2_method: None,
                    scope3_category: Some(Scope3Category::BusinessTravel),
                    activity: "Air travel — economy class".into(),
                    activity_quantity: 18_000.0,
                    activity_unit: "passenger-km".into(),
                    emission_factor_kg_co2e: 0.158,
                    tco2e: 2.844,
                    factor_source: "DEFRA 2025".into(),
                },
            ],
            assurance_level: AssuranceLevel::Limited,
            assurance_provider: Some("Example Auditor".into()),
            methodology: "GHGP Corporate Standard + Scope 3 Standard; DEFRA 2025 factors; OperationalControl boundary".into(),
            base_year: 2025,
            published_report: Some(PathRef(
                "sustainability/reports/2026-ghg-inventory.pdf".into(),
            )),
            created_at: IsoDate("2027-03-01".into()),
        }
    }

    #[test]
    fn total_tco2e_per_scope() {
        let i = sample_inventory();
        assert!((i.total_tco2e_scope(EmissionScope::Scope1) - 3.012).abs() < 1e-9);
        // The compatibility total selects location-based emissions.
        assert!((i.total_tco2e_scope(EmissionScope::Scope2) - 3.04).abs() < 1e-9);
        assert!((i.total_tco2e_scope(EmissionScope::Scope3) - 2.844).abs() < 1e-9);
    }

    #[test]
    fn scope_two_never_adds_alternative_estimates() {
        let mut i = sample_inventory();
        assert_eq!(i.scope2_total(Scope2Method::MarketBased), Some(0.0));
        i.lines[2].emission_factor_kg_co2e = 0.25;
        i.lines[2].tco2e = 2.0;
        assert_eq!(i.scope2_total(Scope2Method::MarketBased), Some(2.0));
        assert_eq!(i.scope2_total(Scope2Method::LocationBased), Some(3.04));
        assert_eq!(i.total_tco2e_scope(EmissionScope::Scope2), 3.04);
        i.lines.remove(1);
        assert_eq!(i.scope2_total(Scope2Method::LocationBased), None);
        assert_eq!(i.total_tco2e_scope(EmissionScope::Scope2), 2.0);
    }

    #[test]
    fn has_dual_scope2_reporting() {
        let i = sample_inventory();
        assert!(i.has_dual_scope2_reporting());
    }

    #[test]
    fn missing_dual_scope2_when_only_one_method() {
        let mut i = sample_inventory();
        i.lines.retain(|l| {
            !(l.scope == EmissionScope::Scope2
                && l.scope2_method == Some(Scope2Method::MarketBased))
        });
        assert!(!i.has_dual_scope2_reporting());
    }
}
