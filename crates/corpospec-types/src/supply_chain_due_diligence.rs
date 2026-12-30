//! Supply-chain due-diligence
//!
//! Encodes the structured DD regime under:
//!  - **DE Lieferkettensorgfaltspflichtengesetz (LkSG)**, in force
//!    2023-01-01 for ≥3000 FTE and 2024-01-01 for ≥1000 FTE. §3
//!    mandates seven obligations (risk-management system, responsible
//!    person, regular risk analysis, policy statement, preventive
//!    measures, remedial actions, complaints procedure).
//!  - **EU Corporate Sustainability Due Diligence Directive (CSDDD,
//!    Directive (EU) 2024/1760)** phased 2027–2029 by FTE/turnover
//!    thresholds. Art. 5–15 detail the DD steps.
//!  - **UN Guiding Principles on Business and Human Rights (UNGP)**
//!    + OECD Due Diligence Guidance.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// DD regime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DueDiligenceRegime {
    /// DE Lieferkettensorgfaltspflichtengesetz.
    DeLksg,
    /// EU Corporate Sustainability Due Diligence Directive.
    EuCsddd,
    /// UN Guiding Principles on Business and Human Rights.
    UnGuidingPrinciples,
    /// OECD Due Diligence Guidance for Responsible Business Conduct.
    OecdDueDiligence,
    /// California Transparency in Supply Chains Act.
    UsCaCtsca,
    /// UK Modern Slavery Act 2015.
    UkModernSlaveryAct,
    /// Voluntary internal regime.
    Voluntary,
}

/// Risk domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RiskDomain {
    /// Forced labour / modern slavery.
    ForcedLabour,
    /// Child labour.
    ChildLabour,
    /// Wages / working hours.
    WagesWorkingHours,
    /// Health and safety.
    HealthSafety,
    /// Freedom of association.
    FreedomAssociation,
    /// Discrimination / harassment.
    Discrimination,
    /// Indigenous rights / land grabbing.
    LandRights,
    /// Environment — emissions.
    Emissions,
    /// Environment — waste / hazardous materials.
    Waste,
    /// Environment — biodiversity.
    Biodiversity,
    /// Environment — water.
    Water,
    /// Conflict minerals (3TG: tantalum, tin, tungsten, gold).
    ConflictMinerals,
    /// Anti-bribery / corruption.
    AntiBribery,
    /// Data privacy.
    DataPrivacy,
}

/// Inherent + residual risk scoring (qualitative).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SupplyChainRiskLevel {
    Negligible,
    Low,
    Medium,
    High,
    Severe,
}

/// One risk assessment for a (vendor × domain) pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SupplyChainRisk {
    /// PathRef to the vendor record.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["vendor"])))]
    pub vendor: PathRef,
    /// Tier (1 = direct supplier; 2+ = upstream).
    pub tier: i32,
    pub domain: RiskDomain,
    pub inherent_risk: SupplyChainRiskLevel,
    pub residual_risk: SupplyChainRiskLevel,
    /// Preventive measures (LkSG §6).
    pub preventive_measures: Vec<String>,
    /// Remedial actions (LkSG §7) if risk materialised.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remedial_actions: Vec<String>,
    /// Country-of-operation risk source (e.g. BAFA risk index).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_risk_index: Option<String>,
}

/// Complaints-mechanism / grievance channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ComplaintsMechanism {
    /// Description (e.g. "Multilingual whistleblower portal + email").
    pub description: String,
    /// URL or PathRef to the policy.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["policy-doc"])))]
    pub policy_ref: PathRef,
    /// Languages supported.
    pub languages: Vec<String>,
    /// Whether anonymous reporting is possible.
    pub allows_anonymous: bool,
    /// Whether complaints are tracked in a register.
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["whistleblower-report"])))]
    pub complaints_register_ref: Option<PathRef>,
}

/// DD lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum DueDiligenceStatus {
    Draft,
    Approved,
    Filed,
    UnderRevision,
    /// Closed for the current reporting period.
    Closed,
}

/// Supply-chain DD record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SupplyChainDueDiligence {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub regimes: Vec<DueDiligenceRegime>,
    pub reporting_period_start: IsoDate,
    pub reporting_period_end: IsoDate,
    /// Policy statement (LkSG §6 Abs. 2 / CSDDD Art. 7).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["policy-doc"])))]
    pub policy_statement_ref: PathRef,
    /// PathRef to the appointed responsible person (LkSG §4 Abs. 3 —
    /// "Menschenrechtsbeauftragte:r").
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub responsible_person: PathRef,
    /// Risk register (per vendor × domain).
    pub risks: Vec<SupplyChainRisk>,
    /// Complaints / grievance mechanism (LkSG §8 / CSDDD Art. 13).
    pub complaints_mechanism: ComplaintsMechanism,
    /// Whether the annual report has been filed with BAFA (LkSG) /
    /// equivalent.
    pub annual_report_filed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub annual_report_ref: Option<PathRef>,
    pub status: DueDiligenceStatus,
    pub created_at: IsoDate,
    pub next_review_due: IsoDate,
}

impl SupplyChainDueDiligence {
    /// Maximum residual risk across the register.
    pub fn max_residual_risk(&self) -> SupplyChainRiskLevel {
        self.risks
            .iter()
            .map(|r| r.residual_risk)
            .max()
            .unwrap_or(SupplyChainRiskLevel::Negligible)
    }

    /// Count of risks at each level.
    pub fn risk_count_at(&self, level: SupplyChainRiskLevel) -> usize {
        self.risks
            .iter()
            .filter(|r| r.residual_risk == level)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dd() -> SupplyChainDueDiligence {
        SupplyChainDueDiligence {
            id: PathRef("sustainability/supply_chain/2026".into()),
            entity: PathRef("entity/sample-entity".into()),
            regimes: vec![
                DueDiligenceRegime::EuCsddd,
                DueDiligenceRegime::UnGuidingPrinciples,
            ],
            reporting_period_start: IsoDate("2026-01-01".into()),
            reporting_period_end: IsoDate("2026-12-31".into()),
            policy_statement_ref: PathRef("legal/policies/supply-chain-conduct-2026".into()),
            responsible_person: PathRef("people/team/sustainability-lead".into()),
            risks: vec![
                SupplyChainRisk {
                    vendor: PathRef("vendors/provider-a".into()),
                    tier: 1,
                    domain: RiskDomain::DataPrivacy,
                    inherent_risk: SupplyChainRiskLevel::Medium,
                    residual_risk: SupplyChainRiskLevel::Low,
                    preventive_measures: vec![
                        "GDPR Art. 28 DPA signed".into(),
                        "Annual TPRM with evidence review".into(),
                    ],
                    remedial_actions: vec![],
                    country_risk_index: Some("US — moderate (Adequacy DPF)".into()),
                },
                SupplyChainRisk {
                    vendor: PathRef("vendors/cloud".into()),
                    tier: 2,
                    domain: RiskDomain::Emissions,
                    inherent_risk: SupplyChainRiskLevel::High,
                    residual_risk: SupplyChainRiskLevel::Medium,
                    preventive_measures: vec![
                        "Region selection (eu-central-1, 100% renewable PPA)".into(),
                    ],
                    remedial_actions: vec![],
                    country_risk_index: None,
                },
            ],
            complaints_mechanism: ComplaintsMechanism {
                description: "Multilingual whistleblower portal hosted by a service provider"
                    .into(),
                policy_ref: PathRef("legal/policies/whistleblower-2026".into()),
                languages: vec!["en".into(), "de".into(), "fr".into()],
                allows_anonymous: true,
                complaints_register_ref: Some(PathRef("legal/whistleblower/register-2026".into())),
            },
            annual_report_filed: false,
            annual_report_ref: None,
            status: DueDiligenceStatus::Approved,
            created_at: IsoDate("2026-04-01".into()),
            next_review_due: IsoDate("2027-04-01".into()),
        }
    }

    #[test]
    fn risk_level_orderable() {
        assert!(SupplyChainRiskLevel::Severe > SupplyChainRiskLevel::High);
        assert!(SupplyChainRiskLevel::High > SupplyChainRiskLevel::Medium);
    }

    #[test]
    fn max_residual_risk_is_medium() {
        let d = sample_dd();
        assert_eq!(d.max_residual_risk(), SupplyChainRiskLevel::Medium);
    }

    #[test]
    fn risk_count_at_level() {
        let d = sample_dd();
        assert_eq!(d.risk_count_at(SupplyChainRiskLevel::Low), 1);
        assert_eq!(d.risk_count_at(SupplyChainRiskLevel::Medium), 1);
        assert_eq!(d.risk_count_at(SupplyChainRiskLevel::Severe), 0);
    }
}
