//! Enterprise risk register — ISO 31000:2018 +
//! COSO ERM 2017.
//!
//! Top-level catalogue of every risk the entity tracks. Distinct from
//! the per-pillar risk lists (gdpr_dpia.IdentifiedRisk, supply_chain
//! _due_diligence.SupplyChainRisk, vendor_risk_assessment.findings,
//! penetration_test.findings). Those feed *into* this register; the
//! register provides the executive view. ISO 31000:2018 Cl. 6.5
//! mandates a risk-treatment plan + review cycle for each entry.

use serde::{Deserialize, Serialize};

use crate::common::*;

/// Risk category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RiskCategory {
    /// Strategic — competitive position, market shifts.
    Strategic,
    /// Operational — process / people / system failure.
    Operational,
    /// Financial — liquidity, FX, credit.
    Financial,
    /// Compliance — regulatory enforcement, fines.
    Compliance,
    /// Reputational — brand / trust damage.
    Reputational,
    /// Cybersecurity.
    Cyber,
    /// Privacy / data protection.
    Privacy,
    /// Third-party / supply-chain.
    SupplyChain,
    /// Climate / environmental (per IFRS S2 / TCFD).
    Climate,
    /// Talent / people / culture.
    People,
    /// Legal / litigation.
    Legal,
    /// Product / quality.
    Product,
    /// Technology / system.
    Technology,
    /// Geopolitical / macro.
    Geopolitical,
    /// AI / model / autonomous-system.
    Ai,
}

/// Likelihood / impact scale (1–5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RiskScale {
    Rare,
    Unlikely,
    Possible,
    Likely,
    AlmostCertain,
}

/// Risk-treatment strategy (ISO 31000 §6.5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TreatmentStrategy {
    /// Avoid the activity creating the risk.
    Avoid,
    /// Reduce likelihood or impact via mitigations.
    Mitigate,
    /// Share / transfer (insurance, contracts).
    Transfer,
    /// Accept (within risk appetite).
    Accept,
    /// Pursue — take a calculated upside bet.
    Pursue,
}

/// Lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(rename_all = "snake_case")]
pub enum RiskRegisterStatus {
    /// Initial identification.
    Identified,
    /// Treatment under way.
    Treating,
    /// Treated to residual; ongoing monitoring.
    Monitoring,
    /// Accepted at residual level.
    Accepted,
    /// No longer relevant.
    Closed,
}

/// Mitigation reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RiskMitigation {
    pub description: String,
    /// PathRef to the underlying control / SOP / runbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["security-control", "sop", "runbook"])))]
    pub control_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    pub effective_from: IsoDate,
}

/// Enterprise risk entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct RiskRegisterEntry {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["entity"])))]
    pub entity: PathRef,
    pub category: RiskCategory,
    pub status: RiskRegisterStatus,
    pub title: String,
    pub description: String,
    /// Inherent (pre-mitigation) likelihood + impact.
    pub inherent_likelihood: RiskScale,
    pub inherent_impact: RiskScale,
    /// Residual (post-mitigation) likelihood + impact.
    pub residual_likelihood: RiskScale,
    pub residual_impact: RiskScale,
    pub treatment_strategy: TreatmentStrategy,
    pub mitigations: Vec<RiskMitigation>,
    /// Risk owner (single accountable).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person"])))]
    pub owner: PathRef,
    /// PathRefs to upstream risk entries (e.g. DPIA risks, TPRM
    /// findings) feeding this aggregate.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["gdpr-dpia", "vendor-risk-assessment", "penetration-test"])))]
    pub upstream_refs: Vec<PathRef>,
    /// PathRef to the BDR that ratified the appetite for this risk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub appetite_ref: Option<PathRef>,
    pub identified_on: IsoDate,
    pub last_reviewed: IsoDate,
    pub next_review_due: IsoDate,
    /// Whether the residual risk exceeds the entity's risk appetite.
    pub exceeds_appetite: bool,
}

impl RiskRegisterEntry {
    /// Composite inherent-risk score (likelihood × impact, 1–25).
    pub fn inherent_score(&self) -> i32 {
        (self.inherent_likelihood as i32 + 1) * (self.inherent_impact as i32 + 1)
    }

    /// Composite residual-risk score (likelihood × impact, 1–25).
    pub fn residual_score(&self) -> i32 {
        (self.residual_likelihood as i32 + 1) * (self.residual_impact as i32 + 1)
    }

    /// Whether the risk needs immediate executive escalation —
    /// residual ≥ 16 (e.g. likely × major OR almost-certain ×
    /// moderate).
    pub fn needs_executive_escalation(&self) -> bool {
        self.residual_score() >= 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_risk() -> RiskRegisterEntry {
        RiskRegisterEntry {
            id: PathRef("governance/risks/llm-vendor-concentration".into()),
            entity: PathRef("entity/sample-entity".into()),
            category: RiskCategory::SupplyChain,
            status: RiskRegisterStatus::Treating,
            title: "Single printer failure interrupts shipping".into(),
            description: "All inference today goes through one vendor; service outage or terms change disrupts product.".into(),
            inherent_likelihood: RiskScale::Likely,
            inherent_impact: RiskScale::AlmostCertain,
            residual_likelihood: RiskScale::Possible,
            residual_impact: RiskScale::Likely,
            treatment_strategy: TreatmentStrategy::Mitigate,
            mitigations: vec![RiskMitigation {
                description: "Keep a spare printer available".into(),
                control_ref: Some(PathRef("operations/sops/multi-vendor-llm".into())),
                owner: PathRef("people/team/cto".into()),
                effective_from: IsoDate("2026-06-01".into()),
            }],
            owner: PathRef("people/team/cto".into()),
            upstream_refs: vec![PathRef("vendors/risk_assessments/provider-a-2026".into())],
            appetite_ref: Some(PathRef("governance/decisions/0001-sample".into())),
            identified_on: IsoDate("2026-04-01".into()),
            last_reviewed: IsoDate("2026-05-15".into()),
            next_review_due: IsoDate("2026-08-15".into()),
            exceeds_appetite: false,
        }
    }

    #[test]
    fn scale_orderable() {
        assert!(RiskScale::AlmostCertain > RiskScale::Likely);
    }

    #[test]
    fn inherent_score_computes() {
        let r = sample_risk();
        // Likely (3+1) × AlmostCertain (4+1) = 4 × 5 = 20.
        assert_eq!(r.inherent_score(), 20);
    }

    #[test]
    fn residual_score_computes() {
        let r = sample_risk();
        // Possible (2+1) × Likely (3+1) = 3 × 4 = 12.
        assert_eq!(r.residual_score(), 12);
    }

    #[test]
    fn needs_executive_escalation_at_16() {
        let mut r = sample_risk();
        r.residual_likelihood = RiskScale::Likely;
        r.residual_impact = RiskScale::Likely;
        // 4 × 4 = 16.
        assert!(r.needs_executive_escalation());
    }
}
