//! Consolidation group — IFRS 10 / HGB §271 / IAS 28 / ASC 810 reporting
//! scope for a group of entities.
//!
//! Declares the reporting parent, the framework, and the
//! per-subsidiary consolidation method (full / proportional / equity /
//! fair-value / not-consolidated). Uses
//! `BusinessType::InvestmentVehicle` for the IFRS 10.27 investment-entity
//! exception (which permits fair-value treatment of investee positions).

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Financial-reporting framework under which the consolidation runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReportingFramework {
    /// IFRS as issued by the IASB.
    Ifrs,
    /// US Generally Accepted Accounting Principles (FASB ASC).
    UsGaap,
    /// German Handelsgesetzbuch.
    Hgb,
    /// Luxembourg Lux GAAP.
    LuxGaap,
    /// UK FRS 102.
    Frs102,
    /// Swiss GAAP FER.
    SwissGaapFer,
    /// Dutch GAAP (RJ).
    DutchGaap,
    /// Japan GAAP (J-GAAP).
    JpGaap,
}

/// Consolidation method per subsidiary edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsolidationMethod {
    /// Line-by-line consolidation (IFRS 10 / HGB §301). Subsidiary's
    /// revenues, expenses, assets, liabilities flow into the parent's
    /// consolidated statements.
    Full,
    /// Proportional consolidation (IFRS 11 / HGB §310 for jointly-controlled
    /// operations).
    Proportional,
    /// Equity method (IAS 28 / HGB §312). Investment carried at cost plus
    /// share of post-acquisition profits.
    Equity,
    /// Fair-value through profit or loss (IFRS 10.27 investment-entity
    /// exception). Only available when parent is an `InvestmentVehicle`
    /// per BDR 0053.
    FairValue,
    /// Outside the consolidation scope. Disclosure-only per IFRS 12.
    NotConsolidated,
}

/// Basis for excluding a subsidiary from consolidation under HGB §296 / IFRS 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ConsolidationExemption {
    /// HGB §291 EU-Schutzklausel — parent is itself a subsidiary of a
    /// higher EU/EEA parent that publishes consolidated FS.
    HgbEuShield,
    /// HGB §292 — parent qualifies for the small-group size-test exemption.
    HgbSmallGroup,
    /// HGB §293 — group is below the size-test thresholds.
    HgbSizeTest,
    /// IFRS 10 paragraph 4 — sub-consolidation rule.
    Ifrs10P4SubConsolidation,
    /// IFRS 10.27 — investment-entity exception. Coupled to
    /// `BusinessType::InvestmentVehicle`.
    Ifrs10P27InvestmentEntity,
    /// Other documented exemption.
    Other,
}

/// One subsidiary's entry within a ConsolidationGroup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConsolidationMember {
    /// PathRef into `entity/<slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    /// Method applied to this member.
    pub method: ConsolidationMethod,
    /// Date this member was first included in the consolidation.
    pub inclusion_date: IsoDate,
    /// Direct parent interest on the inclusion date, where that one interest
    /// describes the parent's entire stake. Omit for indirect or mixed ownership.
    /// An explicit minority percentage then describes the remaining economics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["ownership-link"])))]
    pub direct_ownership: Option<PathRef>,
    /// Date this member was removed from the consolidation (divestiture,
    /// liquidation, control loss).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusion_date: Option<IsoDate>,
    /// Minority interest percentage (non-controlling interest under IFRS
    /// 10) when consolidation is full but ownership < 100%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 100.0)))]
    pub minority_interest_pct: Option<f64>,
    /// `true` when the member is included for IFRS 12 disclosure but not
    /// consolidated (`method: not_consolidated`). Forces explicit
    /// disclosure of the structured-entity relationship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disclosed_unconsolidated: Option<bool>,
    /// Free-form note (e.g. "Acquired 2026-05; control transferred
    /// 2026-07").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Fiscal year-end as `MM-DD` (e.g. `12-31`, `06-30`, `03-31`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(extend("pattern" = "^(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$")))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FiscalYearEnd(pub String);

/// Consolidation group — reporting scope for a parent entity.
///
/// One record per consolidation parent. Subsidiaries are linked by PathRef
/// in `members[]`. Only explicitly linked direct interests are checked.
/// A reporting scope cannot establish control or prove journal eliminations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ConsolidationGroup {
    /// PathRef identifier, conventionally
    /// `entity/consolidation/<parent-slug>`.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    /// The reporting parent entity.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub parent: PathRef,
    /// Framework under which the consolidation runs.
    pub reporting_framework: ReportingFramework,
    /// Fiscal year-end as `MM-DD`.
    pub fiscal_year_end: FiscalYearEnd,
    /// Reporting currency of the consolidated financial statements.
    pub consolidated_currency: IsoCurrency,
    /// One entry per subsidiary / associate / JV in scope.
    pub members: Vec<ConsolidationMember>,
    /// When the parent is exempt from preparing consolidated FS, the basis
    /// for the exemption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exemption_basis: Option<ConsolidationExemption>,
    /// Whether the consolidated FS is subject to statutory audit (HGB §316).
    pub audited: bool,
    /// PathRef into `legal/parties/<slug>` for the audit firm when audited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity", "person"])))]
    pub auditor: Option<PathRef>,
    /// Date of last Bundesanzeiger / Companies House / SEC EDGAR filing of
    /// the consolidated FS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_filed: Option<IsoDate>,
    /// Free-form note (e.g. acquisition rationale, fiscal-year change).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl ConsolidationGroup {
    /// Members currently in scope (no exclusion_date set).
    pub fn active_members(&self) -> impl Iterator<Item = &ConsolidationMember> {
        self.members.iter().filter(|m| m.exclusion_date.is_none())
    }

    /// Members consolidated by full method.
    pub fn fully_consolidated_count(&self) -> usize {
        self.active_members()
            .filter(|m| m.method == ConsolidationMethod::Full)
            .count()
    }

    /// Whether this group claims the IFRS 10.27 investment-entity
    /// exception on at least one member.
    pub fn claims_investment_entity_exception(&self) -> bool {
        self.active_members()
            .any(|m| m.method == ConsolidationMethod::FairValue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_group() -> ConsolidationGroup {
        ConsolidationGroup {
            id: PathRef("entity/consolidation/sample-group".into()),
            parent: PathRef("entity/sample-entity".into()),
            reporting_framework: ReportingFramework::Hgb,
            fiscal_year_end: FiscalYearEnd("12-31".into()),
            consolidated_currency: IsoCurrency("EUR".into()),
            members: vec![ConsolidationMember {
                entity: PathRef("entity/sample-entity".into()),
                method: ConsolidationMethod::Full,
                inclusion_date: IsoDate("2026-05-25".into()),
                direct_ownership: None,
                exclusion_date: None,
                minority_interest_pct: Some(0.0),
                disclosed_unconsolidated: None,
                note: None,
            }],
            exemption_basis: Some(ConsolidationExemption::HgbSizeTest),
            audited: false,
            auditor: None,
            last_filed: None,
            note: None,
        }
    }

    #[test]
    fn active_members_excludes_disposed() {
        let mut group = sample_group();
        group.members.push(ConsolidationMember {
            entity: PathRef("entity/disposed-sub".into()),
            method: ConsolidationMethod::Full,
            inclusion_date: IsoDate("2024-01-01".into()),
            direct_ownership: None,
            exclusion_date: Some(IsoDate("2026-01-01".into())),
            minority_interest_pct: None,
            disclosed_unconsolidated: None,
            note: None,
        });

        let active: Vec<_> = group.active_members().collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].entity.0, "entity/sample-entity");
    }

    #[test]
    fn fully_consolidated_count_matches() {
        let group = sample_group();
        assert_eq!(group.fully_consolidated_count(), 1);
    }

    #[test]
    fn investment_entity_exception_detection() {
        let mut group = sample_group();
        assert!(!group.claims_investment_entity_exception());

        group.members[0].method = ConsolidationMethod::FairValue;
        assert!(group.claims_investment_entity_exception());
    }

    #[test]
    fn fiscal_year_end_format() {
        let fye = FiscalYearEnd("12-31".into());
        let json = serde_json::to_string(&fye).unwrap();
        assert_eq!(json, "\"12-31\"");
    }
}
